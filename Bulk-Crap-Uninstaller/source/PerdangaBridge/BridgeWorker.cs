using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Xml.Linq;
using UninstallTools;
using UninstallTools.Factory;
using UninstallTools.Junk;
using UninstallTools.Junk.Confidence;
using UninstallTools.Junk.Containers;
using UninstallTools.Uninstaller;

namespace PerdangaBridge
{
    internal sealed class BridgeWorker
    {
        private readonly Action<string, string, object> _emit;
        private readonly Dictionary<string, ApplicationUninstallerEntry> _appsById = new(StringComparer.Ordinal);
        private readonly List<ApplicationUninstallerEntry> _allApps = new();
        private readonly Dictionary<string, IJunkResult> _junkById = new(StringComparer.Ordinal);
        private readonly HashSet<string> _scannedFsDirs = new(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _scannedFsFiles = new(StringComparer.OrdinalIgnoreCase);
        private readonly object _activeLock = new();
        private BulkUninstallTask _activeTask;
        private ManualResetEventSlim _activeDoneEvent;
        private volatile bool _shouldShutdown;

        public BridgeWorker(Action<string, string, object> emit)
        {
            _emit = emit;
            ConfigureUninstallTools();
        }

        public bool ShouldShutdown => _shouldShutdown;

        public void RequestShutdown()
        {
            _shouldShutdown = true;
            CancelCurrent();
        }

        public void CancelCurrent()
        {
            lock (_activeLock)
            {
                if (_activeTask != null)
                    _activeTask.Aborted = true;
                _activeDoneEvent?.Set();
            }
        }

        public object HandleCommand(BridgeRequest request)
        {
            return request.Cmd switch
            {
                "ping" => new { pong = true },
                "shutdown" => HandleShutdown(),
                "list_apps" => HandleListApps(request.Id),
                "uninstall_and_wait" => HandleUninstallAndWait(request.Id, request.Payload),
                "scan_leftovers" => HandleScanLeftovers(request.Id, request.Payload),
                "delete_leftovers" => HandleDeleteLeftovers(request.Payload),
                _ => throw new InvalidOperationException($"Unknown command: {request.Cmd}")
            };
        }

        private object HandleShutdown()
        {
            RequestShutdown();
            return new { ok = true };
        }

        private object HandleListApps(string requestId)
        {
            _appsById.Clear();
            _allApps.Clear();
            _junkById.Clear();

            var lastStage = string.Empty;
            var entries = ApplicationUninstallerFactory.GetUninstallerEntries(report =>
            {
                if (report == null || report.Message == lastStage)
                    return;

                lastStage = report.Message;
                _emit(requestId, "progress", new
                {
                    stage = report.Message,
                    current = report.CurrentCount,
                    total = report.TotalCount
                });
            });

            var allOrdered = entries.OrderBy(e => e.DisplayName, StringComparer.CurrentCultureIgnoreCase).ToList();
            _allApps.AddRange(allOrdered);

            var visible = allOrdered.Where(ShouldIncludeInUi).ToList();
            var result = new AppItemDto[visible.Count];

            Parallel.For(0, visible.Count, i =>
            {
                var entry = visible[i];
                var id = Guid.NewGuid().ToString("N");
                result[i] = new AppItemDto
                {
                    Id = id,
                    Name = entry.DisplayName ?? string.Empty,
                    Publisher = entry.Publisher ?? string.Empty,
                    Version = entry.DisplayVersion ?? string.Empty,
                    SizeKb = entry.EstimatedSize.GetKbSize(),
                    InstallDate = entry.InstallDate != default ? entry.InstallDate.ToString("yyyy-MM-dd") : string.Empty,
                    InstallLocation = entry.InstallLocation ?? string.Empty,
                    UninstallPossible = entry.UninstallPossible,
                    QuietUninstallPossible = entry.QuietUninstallPossible,
                    Category = ClassifyAppCategory(entry),
                    CertStatus = GetCertStatus(entry),
                    CertInfo = GetCertInfo(entry),
                    IsStoreApp = entry.UninstallerKind == UninstallerType.StoreApp,
                    IsRegistered = entry.IsRegistered,
                    RegistryPath = entry.RegistryPath ?? string.Empty,
                    UninstallString = entry.UninstallString ?? string.Empty,
                    QuietUninstallString = entry.QuietUninstallString ?? string.Empty,
                    Arch = FormatMachineType(entry.Is64Bit),
                    IconBase64 = ExtractIconBase64(entry)
                };
            });

            for (int i = 0; i < visible.Count; i++)
            {
                _appsById[result[i].Id] = visible[i];
            }

            return new { apps = result };
        }

        private object HandleUninstallAndWait(string requestId, JsonElement? payload)
        {
            var appIds = GetAppIds(payload);
            var entries = new List<(string id, ApplicationUninstallerEntry entry)>(appIds.Count);
            foreach (var id in appIds)
            {
                if (!_appsById.TryGetValue(id, out var entry))
                    throw new InvalidOperationException($"Application not found: {id}");
                entries.Add((id, entry));
            }

            var requestedQuiet = GetOptionalBool(payload, "quiet", false);
            var createRestorePoint = GetOptionalBool(payload, "createRestorePoint", false);
            var timeoutSeconds = GetOptionalInt(payload, "timeoutSeconds", 1800);

            if (createRestorePoint && !_shouldShutdown)
            {
                _emit(requestId, "progress", new
                {
                    appId = entries[0].id,
                    status = "CreatingRestorePoint",
                    stage = "Creating Windows System Restore Point...",
                    completed = 0,
                    total = entries.Count,
                    finished = false
                });

                if (!TryCreateSystemRestorePoint(entries, out var restoreWarning))
                {
                    _emit(requestId, "progress", new
                    {
                        appId = entries[0].id,
                        status = "RestorePointSkipped",
                        stage = $"Restore point skipped ({restoreWarning}). Starting uninstaller...",
                        completed = 0,
                        total = entries.Count,
                        finished = false
                    });
                }
            }

            var bulkEntries = new List<BulkUninstallEntry>(entries.Count);
            foreach (var (_, entry) in entries)
            {
                var useQuiet = requestedQuiet && entry.QuietUninstallPossible;
                bulkEntries.Add(new BulkUninstallEntry(entry, useQuiet, UninstallStatus.Waiting));
            }

            var config = new BulkUninstallConfiguration(false, requestedQuiet, false, true, true);
            using var task = UninstallManager.CreateBulkUninstallTask(bulkEntries, config);
            using var doneEvent = new ManualResetEventSlim(false);

            lock (_activeLock)
            {
                _activeTask = task;
                _activeDoneEvent = doneEvent;
            }

            void EmitTaskProgress()
            {
                var total = bulkEntries.Count;
                var completed = bulkEntries.Count(e => e.Finished);
                var running = bulkEntries.FirstOrDefault(e => e.IsRunning) ?? bulkEntries.LastOrDefault();
                var name = running?.UninstallerEntry?.DisplayName ?? string.Empty;
                var status = running?.CurrentStatus.ToString() ?? string.Empty;
                var stage = total > 1
                    ? $"Uninstalling {name} ({Math.Min(completed + 1, total)}/{total}) — {status}"
                    : $"Uninstalling {name} — {status}";

                _emit(requestId, "progress", new
                {
                    appId = entries[0].id,
                    status,
                    stage,
                    completed,
                    total,
                    finished = task.Finished
                });

                if (task.Finished)
                    doneEvent.Set();
            }

            task.OnStatusChanged += (_, _) => EmitTaskProgress();

            try
            {
                task.Start();
                if (task.Finished)
                    doneEvent.Set();

                var waited = doneEvent.Wait(TimeSpan.FromSeconds(Math.Max(10, timeoutSeconds)));
                if (!waited && !task.Finished)
                {
                    task.Aborted = true;
                }
            }
            finally
            {
                lock (_activeLock)
                {
                    _activeTask = null;
                    _activeDoneEvent = null;
                }
            }

            var itemResults = new List<UninstallResultDto>(entries.Count);
            for (int i = 0; i < entries.Count; i++)
            {
                var bulk = bulkEntries[i];
                var err = bulk.CurrentError?.Message;
                if (string.IsNullOrEmpty(err) && bulk.CurrentStatus != UninstallStatus.Completed)
                {
                    err = bulk.CurrentStatus switch
                    {
                        UninstallStatus.Skipped => "Uninstallation was skipped or cancelled.",
                        UninstallStatus.Failed => "Uninstaller exited with an error.",
                        UninstallStatus.Invalid => "Uninstaller entry is invalid.",
                        _ => $"Uninstallation did not complete ({bulk.CurrentStatus})."
                    };
                }

                itemResults.Add(new UninstallResultDto
                {
                    AppId = entries[i].id,
                    AppName = entries[i].entry.DisplayName ?? string.Empty,
                    Status = bulk.CurrentStatus.ToString(),
                    Success = bulk.CurrentStatus == UninstallStatus.Completed,
                    Error = err
                });
            }

            var allSucceeded = itemResults.All(r => r.Success);
            if (allSucceeded)
            {
                // Allow background child processes (e.g. NSIS Au_.exe) to finish removing install dir
                Thread.Sleep(1200);
            }

            var firstFailure = itemResults.FirstOrDefault(r => !r.Success);
            var first = itemResults[0];

            return new UninstallResultDto
            {
                AppId = first.AppId,
                AppName = first.AppName,
                Status = allSucceeded ? UninstallStatus.Completed.ToString() : (firstFailure?.Status ?? first.Status),
                Success = allSucceeded,
                Error = allSucceeded ? null : firstFailure?.Error,
                Items = itemResults
            };
        }

        private static bool TryCreateSystemRestorePoint(
            List<(string id, ApplicationUninstallerEntry entry)> entries,
            out string warning)
        {
            warning = string.Empty;
            var label = entries.Count == 1
                ? (entries[0].entry.DisplayName ?? "Application")
                : $"{entries.Count} applications";
            var description = $"Perdanga Uninstaller: {label}".Replace("'", "''");
            if (description.Length > 120)
                description = description[..120];

            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = "powershell.exe",
                    Arguments = $"-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"Checkpoint-Computer -Description '{description}' -RestorePointType APPLICATION_UNINSTALL -ErrorAction Stop\"",
                    CreateNoWindow = true,
                    UseShellExecute = false,
                    RedirectStandardError = true,
                    RedirectStandardOutput = true
                };

                using var proc = Process.Start(psi);
                if (proc == null)
                {
                    warning = "failed to launch powershell";
                    return false;
                }

                if (!proc.WaitForExit(60000))
                {
                    try { proc.Kill(); } catch { }
                    warning = "timed out";
                    return false;
                }

                if (proc.ExitCode == 0)
                    return true;

                var err = proc.StandardError.ReadToEnd().Trim();
                warning = string.IsNullOrEmpty(err)
                    ? "System Protection disabled or 24h frequency limit"
                    : err.Split('\n')[0].Trim();
                return false;
            }
            catch (Exception ex)
            {
                warning = ex.Message;
                return false;
            }
        }

        private object HandleScanLeftovers(string requestId, JsonElement? payload)
        {
            var appIds = GetAppIds(payload);
            var targets = new List<ApplicationUninstallerEntry>(appIds.Count);
            foreach (var id in appIds)
            {
                if (!_appsById.TryGetValue(id, out var target))
                    throw new InvalidOperationException($"Application not found: {id}");
                targets.Add(target);
            }

            var minConfidence = ConfidenceLevel.Questionable;
            var confidenceText = GetOptionalString(payload, "minConfidence");
            if (!string.IsNullOrEmpty(confidenceText) && Enum.TryParse<ConfidenceLevel>(confidenceText, true, out var parsed))
                minConfidence = parsed;

            _junkById.Clear();
            _scannedFsDirs.Clear();
            _scannedFsFiles.Clear();

            var lastStage = string.Empty;
            var found = JunkManager.FindJunk(targets, _allApps, report =>
            {
                if (report == null || report.Message == lastStage)
                    return;

                lastStage = report.Message;
                _emit(requestId, "progress", new
                {
                    stage = report.Message,
                    current = report.CurrentCount,
                    total = report.TotalCount
                });
            }).Where(j => j.Confidence.GetConfidence() >= minConfidence).ToList();

            _emit(requestId, "progress", new { stage = "Running deep registry & AppData scan..." });
            var extra = DeepLeftoverScanner.ScanAdditionalLeftovers(targets, _allApps, found);
            found.AddRange(extra);

            var scanResult = new ScanLeftoversResultDto();
            var seenFsPaths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            const int MaxVisibleFsItems = 8000;
            const int MaxTotalFsEntries = 30000;
            int visibleFsCount = 0;
            int totalFsEntries = 0;

            void RegisterFsItem(FileSystemJunk fsJunk, string confText)
            {
                if (fsJunk.Path == null || totalFsEntries >= MaxTotalFsEntries)
                    return;
                var fullPath = fsJunk.Path.FullName.TrimEnd('\\');
                if (!seenFsPaths.Add(fullPath))
                    return;
                totalFsEntries++;

                var isDir = fsJunk.Path is DirectoryInfo;
                if (isDir)
                {
                    _scannedFsDirs.Add(fullPath);
                    scanResult.TotalFolders++;
                }
                else
                {
                    _scannedFsFiles.Add(fullPath);
                    scanResult.TotalFiles++;
                    try
                    {
                        if (fsJunk.Path is FileInfo fi && fi.Exists)
                            scanResult.TotalFileBytes += fi.Length;
                    }
                    catch { }
                }

                if (visibleFsCount >= MaxVisibleFsItems)
                    return;
                visibleFsCount++;

                var id = Guid.NewGuid().ToString("N");
                _junkById[id] = fsJunk;
                var (sizeBytes, modifiedDate) = ExtractFileMetadata(fsJunk);
                scanResult.Items.Add(new LeftoverItemDto
                {
                    Id = id,
                    Category = "filesystem",
                    Kind = isDir ? "directory" : "file",
                    Path = fullPath,
                    Confidence = confText,
                    SizeBytes = sizeBytes,
                    ModifiedDate = modifiedDate
                });
            }

            void ExpandDirectoryRecursive(DirectoryInfo dir, ApplicationUninstallerEntry owner, string confText, int depth)
            {
                if (depth > 32 || totalFsEntries >= MaxTotalFsEntries)
                    return;
                FileSystemInfo[] entries;
                try
                {
                    if ((dir.Attributes & FileAttributes.ReparsePoint) != 0)
                        return;
                    entries = dir.GetFileSystemInfos();
                }
                catch
                {
                    return;
                }

                foreach (var entry in entries)
                {
                    if (totalFsEntries >= MaxTotalFsEntries)
                        break;
                    try
                    {
                        if ((entry.Attributes & FileAttributes.ReparsePoint) != 0)
                            continue;
                        if (entry is DirectoryInfo subDir)
                        {
                            RegisterFsItem(new FileSystemJunk(subDir, owner, null), confText);
                            ExpandDirectoryRecursive(subDir, owner, confText, depth + 1);
                        }
                        else if (entry is FileInfo subFile)
                        {
                            RegisterFsItem(new FileSystemJunk(subFile, owner, null), confText);
                        }
                    }
                    catch { }
                }
            }

            var fsJunks = found.OfType<FileSystemJunk>()
                .Where(f => f.Path != null)
                .OrderBy(f => f.Path.FullName.Length)
                .ToList();

            foreach (var fsJunk in fsJunks)
            {
                var confLevel = fsJunk.Confidence.GetConfidence();
                var confText = confLevel == ConfidenceLevel.Unknown ? ConfidenceLevel.Good.ToString() : confLevel.ToString();
                RegisterFsItem(fsJunk, confText);
                if (fsJunk.Path is DirectoryInfo di && di.Exists)
                {
                    ExpandDirectoryRecursive(di, fsJunk.Application, confText, 0);
                }
            }

            foreach (var junk in found)
            {
                if (junk is FileSystemJunk)
                    continue;

                var id = Guid.NewGuid().ToString("N");
                _junkById[id] = junk;

                var (category, kind) = ClassifyJunk(junk);
                string path;
                string valueName = string.Empty;
                string valueData = string.Empty;
                List<RegistryPreviewNodeDto> children = null;

                if (junk is RegistryValueJunk rv)
                {
                    path = rv.FullRegKeyPath;
                    valueName = string.IsNullOrEmpty(rv.ValueName) ? "(Default)" : rv.ValueName;
                    valueData = DeepLeftoverScanner.ReadRegistryValueData(rv.FullRegKeyPath, rv.ValueName);
                }
                else if (junk is RegistryKeyJunk rk)
                {
                    path = rk.FullRegKeyPath;
                    children = DeepLeftoverScanner.ReadRegistryKeyPreview(rk.FullRegKeyPath);
                }
                else if (junk is StartupJunkNode && category == "registry")
                {
                    var disp = junk.GetDisplayName() ?? string.Empty;
                    var sep = disp.IndexOf(" - ", StringComparison.Ordinal);
                    var rawReg = sep > 0 ? disp[..sep].Trim() : disp.Trim();
                    var lastSlash = rawReg.LastIndexOf('\\');
                    if (lastSlash > 0)
                    {
                        path = rawReg[..lastSlash];
                        valueName = rawReg[(lastSlash + 1)..];
                        valueData = DeepLeftoverScanner.ReadRegistryValueData(path, valueName);
                    }
                    else
                    {
                        path = rawReg;
                    }
                }
                else
                {
                    path = junk.GetDisplayName() ?? string.Empty;
                }

                var confLevel = junk.Confidence.GetConfidence();
                var confText = confLevel == ConfidenceLevel.Unknown ? ConfidenceLevel.Good.ToString() : confLevel.ToString();

                scanResult.Items.Add(new LeftoverItemDto
                {
                    Id = id,
                    Category = category,
                    Kind = kind,
                    Path = path,
                    ValueName = valueName,
                    ValueData = valueData,
                    Confidence = confText,
                    Children = children
                });
            }

            return scanResult;
        }

        private static (long sizeBytes, string modifiedDate) ExtractFileMetadata(IJunkResult junk)
        {
            if (junk is not FileSystemJunk fs || fs.Path == null)
                return (0, string.Empty);

            try
            {
                if (fs.Path is FileInfo fi && fi.Exists)
                {
                    return (fi.Length, fi.LastWriteTime.ToString("yyyy-MM-dd HH:mm"));
                }
                if (fs.Path is DirectoryInfo di && di.Exists)
                {
                    return (0, di.LastWriteTime.ToString("yyyy-MM-dd HH:mm"));
                }
            }
            catch
            {
                // Ignore inaccessible metadata
            }
            return (0, string.Empty);
        }

        private object HandleDeleteLeftovers(JsonElement? payload)
        {
            if (!payload.HasValue || !payload.Value.TryGetProperty("junkIds", out var idsElement) || idsElement.ValueKind != JsonValueKind.Array)
                throw new InvalidOperationException("Missing junkIds array.");

            var backupRoot = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "PerdangaUninstaller",
                "Backups",
                DateTime.Now.ToString("yyyy-MM-dd_HH-mm-ss"));

            var selectedFsByPath = new Dictionary<string, (string id, FileSystemJunk junk)>(StringComparer.OrdinalIgnoreCase);
            var nonFsItems = new List<(string id, IJunkResult junk)>();

            foreach (var item in idsElement.EnumerateArray())
            {
                var junkId = item.GetString();
                if (string.IsNullOrEmpty(junkId) || !_junkById.TryGetValue(junkId, out var junk))
                    continue;

                if (junk is FileSystemJunk fs && fs.Path != null)
                {
                    selectedFsByPath[fs.Path.FullName.TrimEnd('\\')] = (junkId, fs);
                }
                else
                {
                    nonFsItems.Add((junkId, junk));
                }
            }

            var result = new DeleteLeftoversResultDto();

            var plan = PlanFileSystemDeletions(_scannedFsDirs, _scannedFsFiles, selectedFsByPath.Keys);

            foreach (var dirPath in plan.WholeDirs)
            {
                if (!selectedFsByPath.TryGetValue(dirPath, out var entry))
                    continue;

                if (IsJunkAlreadyGone(entry.junk))
                {
                    _junkById.Remove(entry.id);
                    result.AlreadyGoneCount++;
                    continue;
                }

                try
                {
                    entry.junk.Delete();
                    _junkById.Remove(entry.id);
                    result.DeletedCount++;

                    var prefix = dirPath + "\\";
                    foreach (var kv in selectedFsByPath)
                    {
                        if (kv.Key.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
                        {
                            _junkById.Remove(kv.Value.id);
                            result.DeletedCount++;
                        }
                    }
                }
                catch (Exception ex) when (IsNotFoundException(ex) || IsJunkAlreadyGone(entry.junk))
                {
                    _junkById.Remove(entry.id);
                    result.AlreadyGoneCount++;
                }
                catch (Exception ex)
                {
                    result.Failed.Add(new DeleteFailureDto
                    {
                        Id = entry.id,
                        Path = dirPath,
                        Error = ex.Message
                    });
                }
            }

            foreach (var filePath in plan.IndividualFiles)
            {
                if (!selectedFsByPath.TryGetValue(filePath, out var entry) || !_junkById.ContainsKey(entry.id))
                    continue;

                if (IsJunkAlreadyGone(entry.junk))
                {
                    _junkById.Remove(entry.id);
                    result.AlreadyGoneCount++;
                    continue;
                }

                try
                {
                    entry.junk.Delete();
                    _junkById.Remove(entry.id);
                    result.DeletedCount++;
                }
                catch (Exception ex) when (IsNotFoundException(ex) || IsJunkAlreadyGone(entry.junk))
                {
                    _junkById.Remove(entry.id);
                    result.AlreadyGoneCount++;
                }
                catch (Exception ex)
                {
                    result.Failed.Add(new DeleteFailureDto
                    {
                        Id = entry.id,
                        Path = filePath,
                        Error = ex.Message
                    });
                }
            }

            foreach (var partialDir in plan.PartialDirsBottomUp)
            {
                if (!selectedFsByPath.TryGetValue(partialDir, out var entry) || !_junkById.ContainsKey(entry.id))
                    continue;

                try
                {
                    if (Directory.Exists(partialDir) && !Directory.EnumerateFileSystemEntries(partialDir).Any())
                    {
                        entry.junk.Delete();
                        _junkById.Remove(entry.id);
                        result.DeletedCount++;
                    }
                }
                catch { }
            }

            foreach (var (junkId, junk) in nonFsItems)
            {
                try
                {
                    if (junk is RegistryKeyJunk || junk is RegistryValueJunk || junk is StartupJunkNode)
                    {
                        junk.Backup(backupRoot);
                    }

                    junk.Delete();
                    _junkById.Remove(junkId);
                    result.DeletedCount++;
                }
                catch (Exception ex) when (IsNotFoundException(ex))
                {
                    _junkById.Remove(junkId);
                    result.AlreadyGoneCount++;
                }
                catch (Exception ex)
                {
                    result.Failed.Add(new DeleteFailureDto
                    {
                        Id = junkId,
                        Path = junk.GetDisplayName() ?? string.Empty,
                        Error = ex.Message
                    });
                }
            }

            if (Directory.Exists(backupRoot) && Directory.EnumerateFileSystemEntries(backupRoot).Any())
            {
                result.BackupDir = backupRoot;
            }

            return result;
        }

        internal static (List<string> WholeDirs, List<string> IndividualFiles, List<string> PartialDirsBottomUp) PlanFileSystemDeletions(
            IReadOnlyCollection<string> allScannedDirs,
            IReadOnlyCollection<string> allScannedFiles,
            IReadOnlyCollection<string> selectedPaths)
        {
            var selectedSet = new HashSet<string>(selectedPaths, StringComparer.OrdinalIgnoreCase);
            var dirSet = new HashSet<string>(allScannedDirs, StringComparer.OrdinalIgnoreCase);

            var fullySelectedDirs = new List<string>();
            var partialDirs = new List<string>();

            foreach (var dir in selectedSet.Where(dirSet.Contains).OrderBy(d => d.Length))
            {
                var prefix = dir + "\\";
                var hasUnselectedChild =
                    allScannedFiles.Any(f => f.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && !selectedSet.Contains(f))
                    || allScannedDirs.Any(d => d.Length > dir.Length && d.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && !selectedSet.Contains(d));

                if (hasUnselectedChild)
                {
                    partialDirs.Add(dir);
                }
                else
                {
                    fullySelectedDirs.Add(dir);
                }
            }

            var topWholeDirs = new List<string>();
            foreach (var dir in fullySelectedDirs)
            {
                if (!topWholeDirs.Any(parent => dir.StartsWith(parent + "\\", StringComparison.OrdinalIgnoreCase)))
                {
                    topWholeDirs.Add(dir);
                }
            }

            var individualFiles = selectedSet
                .Where(p => !dirSet.Contains(p))
                .Where(p => !topWholeDirs.Any(parent => p.StartsWith(parent + "\\", StringComparison.OrdinalIgnoreCase)))
                .ToList();

            var partialBottomUp = partialDirs
                .Where(d => !topWholeDirs.Any(parent => d.StartsWith(parent + "\\", StringComparison.OrdinalIgnoreCase)))
                .OrderByDescending(d => d.Length)
                .ToList();

            return (topWholeDirs, individualFiles, partialBottomUp);
        }

        private static bool IsJunkAlreadyGone(IJunkResult junk)
        {
            if (junk is FileSystemJunk fs)
            {
                var full = fs.Path?.FullName;
                if (string.IsNullOrEmpty(full))
                    return true;
                return !Directory.Exists(full) && !File.Exists(full);
            }
            return false;
        }

        private static bool IsNotFoundException(Exception ex)
        {
            return ex is DirectoryNotFoundException
                || ex is FileNotFoundException
                || (ex is ArgumentException && ex.Message.Contains("does not exist", StringComparison.OrdinalIgnoreCase))
                || (ex is IOException && ex.Message.Contains("Could not find", StringComparison.OrdinalIgnoreCase));
        }

        private static (string category, string kind) ClassifyJunk(IJunkResult junk)
        {
            return junk switch
            {
                RegistryValueJunk => ("registry", "registry_value"),
                RegistryKeyJunk => ("registry", "registry_key"),
                StartupJunkNode sj when (sj.GetDisplayName() ?? string.Empty).StartsWith("HKEY_", StringComparison.OrdinalIgnoreCase) => ("registry", "registry_value"),
                StartupJunkNode => ("filesystem", "file"),
                FileSystemJunk fs when fs.Path is DirectoryInfo => ("filesystem", "directory"),
                FileSystemJunk => ("filesystem", "file"),
                _ => ("other", "other")
            };
        }

        private static string ExtractIconBase64(ApplicationUninstallerEntry entry)
        {
            try
            {
                if (entry.UninstallerKind == UninstallerType.StoreApp)
                {
                    var storePng = TryExtractStoreAppPng(entry);
                    if (!string.IsNullOrEmpty(storePng))
                        return storePng;
                }

                using var icon = TryGetBestIcon(entry);
                if (icon == null)
                    return string.Empty;

                using var bitmap = icon.ToBitmap();
                return EncodeResizedPng(bitmap, 48);
            }
            catch
            {
                return string.Empty;
            }
        }

        private static string TryExtractStoreAppPng(ApplicationUninstallerEntry entry)
        {
            var location = entry.InstallLocation;
            if (string.IsNullOrWhiteSpace(location) || !Directory.Exists(location))
                return string.Empty;

            var manifestPath = Path.Combine(location, "AppxManifest.xml");
            if (!File.Exists(manifestPath))
                return string.Empty;

            try
            {
                var doc = XDocument.Load(manifestPath);
                var candidates = new List<string>();

                foreach (var el in doc.Descendants())
                {
                    if (el.Name.LocalName == "VisualElements")
                    {
                        var sq44 = el.Attribute("Square44x44Logo")?.Value;
                        var sq150 = el.Attribute("Square150x150Logo")?.Value;
                        var logoAttr = el.Attribute("Logo")?.Value;
                        if (!string.IsNullOrWhiteSpace(sq44)) candidates.Add(sq44);
                        if (!string.IsNullOrWhiteSpace(sq150)) candidates.Add(sq150);
                        if (!string.IsNullOrWhiteSpace(logoAttr)) candidates.Add(logoAttr);
                    }
                    else if (el.Name.LocalName == "Logo" && !string.IsNullOrWhiteSpace(el.Value))
                    {
                        candidates.Add(el.Value.Trim());
                    }
                }

                foreach (var rel in candidates)
                {
                    var resolved = ResolveBestAppxAsset(location, rel);
                    if (resolved == null)
                        continue;

                    using var img = Image.FromFile(resolved);
                    using var bmp = new Bitmap(img);
                    return EncodeResizedPng(bmp, 48);
                }
            }
            catch
            {
                // Fall back to default BCU icon extraction
            }

            return string.Empty;
        }

        private static string ResolveBestAppxAsset(string installDir, string relativeLogo)
        {
            var full = Path.Combine(installDir, relativeLogo.Replace('/', Path.DirectorySeparatorChar));
            var dir = Path.GetDirectoryName(full);
            var stem = Path.GetFileNameWithoutExtension(full);
            var ext = Path.GetExtension(full);
            if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir) || string.IsNullOrEmpty(stem))
                return File.Exists(full) ? full : null;

            if (string.IsNullOrEmpty(ext))
                ext = ".png";

            var matches = Directory.GetFiles(dir, $"{stem}*{ext}", SearchOption.TopDirectoryOnly)
                .Where(f => !f.Contains("contrast-white", StringComparison.OrdinalIgnoreCase)
                         && !f.Contains("contrast-black", StringComparison.OrdinalIgnoreCase))
                .ToList();

            if (matches.Count == 0)
                return File.Exists(full) ? full : null;

            int ScoreAsset(string path)
            {
                var name = Path.GetFileName(path);
                int score = 0;
                if (name.Contains("altform-unplated", StringComparison.OrdinalIgnoreCase)) score += 100;
                if (name.Contains("targetsize-48", StringComparison.OrdinalIgnoreCase)) score += 60;
                else if (name.Contains("targetsize-64", StringComparison.OrdinalIgnoreCase)) score += 55;
                else if (name.Contains("targetsize-32", StringComparison.OrdinalIgnoreCase)) score += 50;
                else if (name.Contains("scale-200", StringComparison.OrdinalIgnoreCase)) score += 45;
                else if (name.Contains("scale-150", StringComparison.OrdinalIgnoreCase)) score += 40;
                else if (name.Contains("scale-125", StringComparison.OrdinalIgnoreCase)) score += 35;
                else if (name.Contains("scale-100", StringComparison.OrdinalIgnoreCase)) score += 30;
                if (name.Contains("theme-dark", StringComparison.OrdinalIgnoreCase)) score += 20;
                if (name.Contains("theme-light", StringComparison.OrdinalIgnoreCase)) score -= 15;
                return score;
            }

            return matches.OrderByDescending(ScoreAsset).FirstOrDefault();
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        private static extern uint ExtractIconEx(
            string lpszFile,
            int nIconIndex,
            IntPtr[] phiconLarge,
            IntPtr[] phiconSmall,
            uint nIcons);

        private static bool IsSystemHostExecutable(string path)
        {
            var name = Path.GetFileName(path);
            return string.Equals(name, "msiexec.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "cmd.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "powershell.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "pwsh.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "conhost.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "rundll32.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "wscript.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "cscript.exe", StringComparison.OrdinalIgnoreCase)
                || string.Equals(name, "regsvr32.exe", StringComparison.OrdinalIgnoreCase);
        }

        private static bool HasEmbeddedIcon(string rawPath)
        {
            var clean = CleanIconPath(rawPath);
            if (string.IsNullOrEmpty(clean) || !File.Exists(clean) || IsSystemHostExecutable(clean))
                return false;

            if (clean.EndsWith(".ico", StringComparison.OrdinalIgnoreCase))
                return true;

            try
            {
                return ExtractIconEx(clean, -1, null, null, 0) > 0;
            }
            catch
            {
                return false;
            }
        }

        private static Icon TryGetBestIcon(ApplicationUninstallerEntry entry)
        {
            if (entry.UninstallerKind == UninstallerType.StoreApp)
            {
                try
                {
                    var bcuIcon = entry.GetIcon();
                    if (bcuIcon != null)
                        return (Icon)bcuIcon.Clone();
                }
                catch { }
                return null;
            }

            if (HasEmbeddedIcon(entry.DisplayIcon))
            {
                var displayIcon = CleanIconPath(entry.DisplayIcon);
                try
                {
                    if (displayIcon.EndsWith(".ico", StringComparison.OrdinalIgnoreCase))
                        return new Icon(displayIcon, 48, 48);
                    var bcuIcon = entry.GetIcon();
                    if (bcuIcon != null)
                        return (Icon)bcuIcon.Clone();
                    return Icon.ExtractAssociatedIcon(displayIcon);
                }
                catch { }
            }

            var location = entry.InstallLocation;
            if (!string.IsNullOrWhiteSpace(location) && Directory.Exists(location))
            {
                try
                {
                    var exePath = FindMainExecutable(location, entry.DisplayName);
                    if (!string.IsNullOrEmpty(exePath))
                        return Icon.ExtractAssociatedIcon(exePath);
                }
                catch { }
            }

            if (HasEmbeddedIcon(entry.UninstallerFullFilename))
            {
                try
                {
                    return Icon.ExtractAssociatedIcon(entry.UninstallerFullFilename);
                }
                catch { }
            }

            return null;
        }

        private static string CleanIconPath(string raw)
        {
            if (string.IsNullOrWhiteSpace(raw))
                return string.Empty;
            var s = raw.Trim().Trim('"');
            var commaIdx = s.LastIndexOf(',');
            if (commaIdx > 0 && int.TryParse(s[(commaIdx + 1)..].Trim(), out _))
                s = s[..commaIdx].Trim().Trim('"');
            return s;
        }

        private static string FindMainExecutable(string installDir, string displayName)
        {
            var exes = Directory.GetFiles(installDir, "*.exe", SearchOption.TopDirectoryOnly)
                .Where(f =>
                {
                    var n = Path.GetFileName(f);
                    return !ContainsAny(n, "unins", "uninstall", "setup", "update", "crash", "helper", "redist")
                        && HasEmbeddedIcon(f);
                })
                .ToList();

            if (exes.Count == 0)
                return string.Empty;

            if (!string.IsNullOrWhiteSpace(displayName))
            {
                var firstWord = displayName.Split(new[] { ' ', '-', '_' }, StringSplitOptions.RemoveEmptyEntries).FirstOrDefault();
                if (!string.IsNullOrEmpty(firstWord) && firstWord.Length >= 3)
                {
                    var matched = exes.FirstOrDefault(f => Path.GetFileNameWithoutExtension(f).Contains(firstWord, StringComparison.OrdinalIgnoreCase));
                    if (matched != null)
                        return matched;
                }
            }

            return exes.OrderByDescending(f => new FileInfo(f).Length).FirstOrDefault() ?? string.Empty;
        }

        private static string EncodeResizedPng(Bitmap source, int targetSize)
        {
            using var resized = ResizeHighQualityContain(source, targetSize);
            using var stream = new MemoryStream();
            resized.Save(stream, ImageFormat.Png);
            return Convert.ToBase64String(stream.ToArray());
        }

        private static Bitmap ResizeHighQualityContain(Bitmap source, int targetSize)
        {
            var dest = new Bitmap(targetSize, targetSize, PixelFormat.Format32bppArgb);
            using var g = Graphics.FromImage(dest);
            g.Clear(Color.Transparent);
            g.CompositingQuality = CompositingQuality.HighQuality;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.SmoothingMode = SmoothingMode.HighQuality;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;

            float scale = Math.Min((float)targetSize / source.Width, (float)targetSize / source.Height);
            int drawW = Math.Max(1, (int)Math.Round(source.Width * scale));
            int drawH = Math.Max(1, (int)Math.Round(source.Height * scale));
            int offsetX = (targetSize - drawW) / 2;
            int offsetY = (targetSize - drawH) / 2;

            g.DrawImage(source, offsetX, offsetY, drawW, drawH);
            return dest;
        }

        private static List<string> GetAppIds(JsonElement? payload)
        {
            var ids = new List<string>();
            if (payload.HasValue && payload.Value.TryGetProperty("appIds", out var arrayProp) && arrayProp.ValueKind == JsonValueKind.Array)
            {
                foreach (var el in arrayProp.EnumerateArray())
                {
                    if (el.ValueKind == JsonValueKind.String)
                    {
                        var val = el.GetString();
                        if (!string.IsNullOrEmpty(val))
                            ids.Add(val);
                    }
                }
            }

            if (ids.Count == 0)
            {
                var single = GetOptionalString(payload, "appId");
                if (!string.IsNullOrEmpty(single))
                    ids.Add(single);
            }

            if (ids.Count == 0)
                throw new InvalidOperationException("Missing required property: appId or appIds");

            return ids;
        }

        private static string GetOptionalString(JsonElement? payload, string propertyName)
        {
            if (payload.HasValue && payload.Value.TryGetProperty(propertyName, out var prop) && prop.ValueKind == JsonValueKind.String)
                return prop.GetString();
            return null;
        }

        private static bool GetOptionalBool(JsonElement? payload, string propertyName, bool defaultValue)
        {
            if (payload.HasValue && payload.Value.TryGetProperty(propertyName, out var prop) &&
                (prop.ValueKind == JsonValueKind.True || prop.ValueKind == JsonValueKind.False))
                return prop.GetBoolean();
            return defaultValue;
        }

        private static int GetOptionalInt(JsonElement? payload, string propertyName, int defaultValue)
        {
            if (payload.HasValue && payload.Value.TryGetProperty(propertyName, out var prop) && prop.ValueKind == JsonValueKind.Number &&
                prop.TryGetInt32(out var value))
                return value;
            return defaultValue;
        }

        private static readonly Regex AdobeInternalComponentRegex = new(
            @"^[A-Z0-9]{2,10}_\d+(_\d+)+(_(32|64|x86|x64|arm64))?$",
            RegexOptions.Compiled);

        private static readonly Regex DotNetTokenRegex = new(
            @"(^|[\s\-_/\\])(\.NET|ASP\.NET)($|[\s\-_/\\0-9])",
            RegexOptions.Compiled | RegexOptions.IgnoreCase);

        private static readonly string[] HardwareVendors =
        {
            "Intel", "NVIDIA", "Advanced Micro Devices", "AMD", "Realtek",
            "Qualcomm", "Broadcom", "MediaTek", "Synaptics", "ELAN",
            "DisplayLink", "Rivet Networks", "Killer", "Nahimic", "DTS",
            "Logitech", "Razer", "Corsair", "SteelSeries", "ASUSTeK",
            "Gigabyte", "Micro-Star", "Hewlett-Packard", "HP Inc.",
            "Dell", "Lenovo", "Brother", "Canon", "Epson", "Wacom"
        };

        private static bool IsMicrosoftPublisher(string publisher) =>
            ContainsAny(publisher, "Microsoft", "Корпорация Майкрософт");

        private static string NormalizeDisplayName(string name) =>
            name.Replace("®", string.Empty).Replace("™", string.Empty).Trim();

        internal static string GetCertStatus(ApplicationUninstallerEntry entry)
        {
            try
            {
                return entry.IsCertificateValid(false) switch
                {
                    true => "verified",
                    false => "unverified",
                    null => "none"
                };
            }
            catch
            {
                return "none";
            }
        }

        internal static string GetCertInfo(ApplicationUninstallerEntry entry)
        {
            try
            {
                var cert = entry.GetCertificate();
                if (cert == null)
                    return string.Empty;
                var subject = cert.GetNameInfo(System.Security.Cryptography.X509Certificates.X509NameType.SimpleName, false);
                var expiry = cert.NotAfter.ToString("yyyy-MM-dd");
                return string.IsNullOrWhiteSpace(subject) ? $"Expires {expiry}" : $"{subject} (exp. {expiry})";
            }
            catch
            {
                return string.Empty;
            }
        }

        internal static string FormatMachineType(Klocman.Tools.MachineType machineType)
        {
            return machineType switch
            {
                Klocman.Tools.MachineType.X64 => "64-bit",
                Klocman.Tools.MachineType.X86 => "32-bit",
                _ => string.Empty
            };
        }

        internal static bool ShouldIncludeInUi(ApplicationUninstallerEntry entry)
        {
            return ShouldIncludeInUi(
                entry.DisplayName ?? string.Empty,
                entry.Publisher ?? string.Empty,
                entry.UninstallerKind,
                entry.SystemComponent,
                entry.IsUpdate,
                entry.IsProtected);
        }

        internal static bool ShouldIncludeInUi(
            string name,
            string publisher,
            UninstallerType kind,
            bool systemComponent,
            bool isUpdate,
            bool isProtected)
        {
            if (string.IsNullOrWhiteSpace(name))
                return false;

            if (systemComponent || isUpdate || isProtected)
                return false;

            if (kind == UninstallerType.WindowsFeature
                || kind == UninstallerType.WindowsUpdate
                || kind == UninstallerType.SdbInst)
                return false;

            var normalizedName = NormalizeDisplayName(name);

            if (ContainsAny(publisher, "Adobe") && AdobeInternalComponentRegex.IsMatch(normalizedName))
                return false;

            if (kind == UninstallerType.StoreApp)
            {
                if (ContainsAny(normalizedName,
                        "VCLibs", "UI.Xaml", "NET.Native", "WindowsAppRuntime", "WinAppRuntime",
                        "Services.Store.Engagement", "DirectXRuntime", "Advertising.Xaml",
                        "Widgets Platform Runtime", "Store Experience Host", "Start Experiences App",
                        "Xbox Identity Provider", "Xbox TCUI",
                        "Windows Application Compatibility Enhancements",
                        "Windows Package Manager Source", "Ink Handwriting Recognition",
                        "Local Experience Pack", "Пакет локализованного интерфейса",
                        "ShellEx Package"))
                    return false;

                if (string.Equals(normalizedName, "WinRAR", StringComparison.OrdinalIgnoreCase))
                    return false;
            }

            if (string.Equals(normalizedName, "Microsoft Windows Operating System", StringComparison.OrdinalIgnoreCase))
                return false;

            return true;
        }

        internal static string ClassifyAppCategory(ApplicationUninstallerEntry entry)
        {
            return ClassifyAppCategory(
                entry.DisplayName ?? string.Empty,
                entry.Publisher ?? string.Empty,
                entry.InstallLocation ?? string.Empty,
                entry.UninstallString ?? string.Empty,
                entry.UninstallerKind,
                entry.SystemComponent,
                entry.IsUpdate,
                entry.IsProtected);
        }

        internal static string ClassifyAppCategory(
            string name,
            string publisher,
            string location,
            string uninstall,
            UninstallerType kind,
            bool systemComponent,
            bool isUpdate,
            bool isProtected)
        {
            var normalizedName = NormalizeDisplayName(name);

            if (ContainsAny(publisher, "Adobe") && AdobeInternalComponentRegex.IsMatch(normalizedName))
            {
                return "components";
            }

            if (kind != UninstallerType.Steam
                && kind != UninstallerType.Oculus
                && kind != UninstallerType.WindowsFeature
                && kind != UninstallerType.WindowsUpdate)
            {
                var isOdbcOrDbDriver = ContainsAny(normalizedName, "ODBC", "JDBC", "OLE DB", "Driver Booster", "Driver Easy", "DriverPack", "Driver Genius");
                if (!isOdbcOrDbDriver)
                {
                    var hasDriverPathOrTool = ContainsAny(location, "DriverStore", "\\drivers\\", "\\Driver\\")
                        || ContainsAny(uninstall, "DriverStore", "pnputil", "dpinst", "setupdrv");

                    var hasHardwareDriverName = ContainsAny(normalizedName,
                        "Chipset", "HD Audio", "PhysX", "Management Engine",
                        "Rapid Storage", "Ethernet Controller", "LAN Driver",
                        "Wireless Bluetooth", "Audio Driver", "Graphics Driver",
                        "Display Driver", "Vulkan Run Time", "Touchpad Driver",
                        "Fingerprint Driver", "Card Reader Driver", "Wi-Fi Driver",
                        "AMD Software", "AMD Install Manager", "Radeon Software",
                        "NVIDIA Control Panel",
                        "Audio Control", "Sound Unbound", "Device Control Service");

                    var isHardwareVendorDriver = ContainsAny(publisher, HardwareVendors)
                        && ContainsAny(normalizedName, "Driver", "Драйвер", "Touchpad", "Fingerprint", "Card Reader", "Audio", "Bluetooth", "Wireless");

                    if (hasDriverPathOrTool || hasHardwareDriverName || isHardwareVendorDriver)
                    {
                        return "drivers";
                    }
                }
            }

            if (kind == UninstallerType.StoreApp && IsMicrosoftPublisher(publisher))
            {
                return "windows";
            }

            if (IsMicrosoftPublisher(publisher)
                && (normalizedName.StartsWith("vs_", StringComparison.OrdinalIgnoreCase)
                    || normalizedName.StartsWith("vcpp_", StringComparison.OrdinalIgnoreCase)
                    || normalizedName.StartsWith("icecap_", StringComparison.OrdinalIgnoreCase)))
            {
                return "components";
            }

            if (ContainsAny(publisher, "Gigabyte", "GIGA-BYTE")
                && (normalizedName.StartsWith("GBT_", StringComparison.OrdinalIgnoreCase)
                    || ContainsAny(normalizedName, "Library", "Installer", "Firmware Update Tool")))
            {
                return "components";
            }

            if (DotNetTokenRegex.IsMatch(normalizedName)
                || ContainsAny(normalizedName,
                    "Visual C++", "Windows Desktop Runtime", "Desktop Runtime",
                    "WebView", "DirectX", "Windows SDK", "Software Development Kit", "SDK",
                    "Windows App Runtime", "XNA", "Silverlight",
                    "GameInput", "Update for", "Windows Subsystem", "App Installer",
                    "Maintenance Service", "Xbox Service"))
            {
                return "components";
            }

            return "apps";
        }

        private static bool ContainsAny(string source, params string[] needles)
        {
            if (string.IsNullOrEmpty(source))
                return false;
            foreach (var needle in needles)
            {
                if (source.Contains(needle, StringComparison.OrdinalIgnoreCase))
                    return true;
            }
            return false;
        }

        private static void ConfigureUninstallTools()
        {
            UninstallToolsGlobalConfig.ScanWinUpdates = false;
            UninstallToolsGlobalConfig.ScanDrives = false;
            UninstallToolsGlobalConfig.QuietAutomatizationKillStuck = true;
            UninstallToolsGlobalConfig.QuietAutomatization = true;
            UninstallToolsGlobalConfig.UseQuietUninstallDaemon = false;
            UninstallToolsGlobalConfig.AutoDetectCustomProgramFiles = false;
            UninstallToolsGlobalConfig.EnableAppInfoCache = true;
        }
    }
}
