using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using Microsoft.Win32;
using UninstallTools;
using UninstallTools.Junk.Containers;

namespace PerdangaBridge
{
    internal static class DeepLeftoverScanner
    {
        private static readonly Regex VersionSuffixRegex = new(
            @"\s+(version|ver\.?|v\.?)\s*\d+(\.\d+)*.*$|\s+v?\d+(\.\d+)+\s*$|\s+(19|20)\d{2}\s*$|\s*[\(\[][^\)\]]*(x64|x86|64-bit|32-bit|arm64|en-US|ru-RU)[^\)\]]*[\)\]]\s*$",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        private static readonly Regex EditionSuffixRegex = new(
            @"\s+(Standalone|Desktop|Client|Launcher|Updater|Player|App|Edition|Community|Installer|Setup|Runtime|Plugin|Plugins|Bundle|Professional|Pro|Lite|Free|Portable)\s*$",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        private static readonly Regex PublisherCorpSuffixRegex = new(
            @"[\s,]+(Inc\.?|Incorporated|LLC|L\.L\.C\.?|Corp\.?|Corporation|Ltd\.?|Limited|GmbH|AG|S\.A\.?|B\.V\.?|Pty\.?|Co\.?|Software|Studios|Studio|Team|Technologies|Technology|Systems|Group|Interactive|Entertainment|Network|Project|Labs|Digital)\s*$",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        private static readonly Regex DiskPathRegex = new(
            @"[A-Za-z]:\\(?:[^""<>|\r\n\t*?:/]+\\)*[^""<>|\r\n\t*?:/]+",
            RegexOptions.Compiled);

        private static readonly HashSet<string> GenericFolderNames = new(StringComparer.OrdinalIgnoreCase)
        {
            "Windows", "System32", "SysWOW64", "Program Files", "Program Files (x86)",
            "ProgramData", "Common Files", "Users", "AppData", "Roaming", "Local",
            "LocalLow", "Temp", "Microsoft", "WindowsApps", "Packages", "Drivers",
            "Documents", "My Documents", "Desktop", "Downloads", "Music", "Pictures",
            "Videos", "Saved Games", "Favorites", "Links", "Contacts", "Searches",
            "Start Menu", "Programs", "Startup", "Public", "Default", "All Users",
            "bin", "app", "apps", "application", "applications", "program", "programs",
            "software", "install", "installer", "setup", "data", "games", "game",
            "steam", "steamapps", "common", "utils", "tools", "client", "desktop",
            "launcher", "standalone", "player", "updater", "update", "helper", "service",
            "classes", "shell", "open", "command", "defaulticon", "protocol", "cache",
            "logs", "config", "settings", "temp", "tmp", "crashdumps", "squirreltemp",
            "windows defender", "internet explorer", "windows nt", "windows mail",
            "windows media player", "windows photo viewer", "windows powershell",
            "google", "mozilla", "adobe", "apple", "nvidia", "nvidia corporation",
            "amd", "advanced micro devices", "intel", "realtek", "valve", "epic games",
            "python", "jetbrains", "oracle", "sun", "mozilla corporation"
        };

        private static readonly string[] ShellSubkeys =
        {
            @"SOFTWARE\Classes\*\shell",
            @"SOFTWARE\Classes\Directory\shell",
            @"SOFTWARE\Classes\Directory\Background\shell",
            @"SOFTWARE\Classes\Folder\shell",
            @"SOFTWARE\Classes\Drive\shell",
            @"SOFTWARE\Classes\exefile\shell",
            @"SOFTWARE\Classes\lnkfile\shell"
        };

        private static readonly (string SubPath, bool MatchName, bool MatchData)[] ValueContainersHkcu =
        {
            (@"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache", true, false),
            (@"SOFTWARE\Microsoft\Windows\CurrentVersion\UFH\SHC", false, true),
            (@"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store", true, false),
            (@"SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers", true, false),
            (@"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\AppSwitched", true, false),
            (@"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FeatureUsage\ShowJumpView", true, false),
            (@"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", true, false)
        };

        public static List<IJunkResult> ScanAdditionalLeftovers(
            IReadOnlyList<ApplicationUninstallerEntry> targets,
            IReadOnlyList<ApplicationUninstallerEntry> allApps,
            IEnumerable<IJunkResult> existing)
        {
            var existingPaths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (var j in existing)
            {
                var disp = j.GetDisplayName();
                if (!string.IsNullOrEmpty(disp))
                    existingPaths.Add(disp);
                if (j is FileSystemJunk fs && fs.Path != null)
                    existingPaths.Add(fs.Path.FullName.TrimEnd('\\'));
                if (j is RegistryKeyJunk rk)
                    existingPaths.Add(rk.FullRegKeyPath.TrimEnd('\\'));
                if (j is RegistryValueJunk rv)
                    existingPaths.Add($"{rv.FullRegKeyPath.TrimEnd('\\')}::{rv.ValueName}");
            }

            var targetSet = new HashSet<ApplicationUninstallerEntry>(targets);
            var otherAppNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var otherPublishers = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var otherInstallDirs = new List<string>();

            foreach (var app in allApps)
            {
                if (targetSet.Contains(app))
                    continue;
                foreach (var t in ExtractSearchTokens(app))
                    otherAppNames.Add(t);
                foreach (var p in ExtractPublisherTokens(app.Publisher))
                    otherPublishers.Add(p);
                var loc = (app.InstallLocation ?? string.Empty).Trim().TrimEnd('\\');
                if (loc.Length >= 6 && !GenericFolderNames.Contains(Path.GetFileName(loc)))
                    otherInstallDirs.Add(loc);
            }

            var results = new List<IJunkResult>();

            foreach (var target in targets)
            {
                var tokens = ExtractSearchTokens(target)
                    .Where(t => !otherAppNames.Contains(t))
                    .ToList();
                var exeStems = ExtractExeStems(target)
                    .Where(s => !otherAppNames.Contains(s))
                    .ToList();
                var publisherTokens = ExtractPublisherTokens(target.Publisher);
                var isUniquePublisher = publisherTokens.Any()
                    && !publisherTokens.Any(p => otherPublishers.Contains(p) || GenericFolderNames.Contains(p));

                var installLoc = (target.InstallLocation ?? string.Empty).Trim().TrimEnd('\\');
                var hasInstallLoc = installLoc.Length >= 6 && !GenericFolderNames.Contains(Path.GetFileName(installLoc));

                if (tokens.Count == 0 && !hasInstallLoc)
                    continue;

                ScanUserAndProgramDirectories(
                    target,
                    tokens,
                    publisherTokens,
                    isUniquePublisher,
                    otherAppNames,
                    otherInstallDirs,
                    existingPaths,
                    results);

                ScanShortcutsAndSpecialFiles(
                    target,
                    tokens,
                    exeStems,
                    installLoc,
                    hasInstallLoc,
                    existingPaths,
                    results);

                ScanClassesRootKeys(target, Registry.CurrentUser, "HKEY_CURRENT_USER", tokens, hasInstallLoc, existingPaths, results);
                ScanClassesRootKeys(target, Registry.LocalMachine, "HKEY_LOCAL_MACHINE", tokens, hasInstallLoc, existingPaths, results);

                ScanClassesApplications(target, Registry.CurrentUser, "HKEY_CURRENT_USER", tokens, exeStems, existingPaths, results);
                ScanClassesApplications(target, Registry.LocalMachine, "HKEY_LOCAL_MACHINE", tokens, exeStems, existingPaths, results);

                ScanShellContextMenus(target, Registry.CurrentUser, "HKEY_CURRENT_USER", tokens, installLoc, hasInstallLoc, existingPaths, results);
                ScanShellContextMenus(target, Registry.LocalMachine, "HKEY_LOCAL_MACHINE", tokens, installLoc, hasInstallLoc, existingPaths, results);

                foreach (var (subPath, matchName, matchData) in ValueContainersHkcu)
                {
                    ScanRegistryValueContainer(
                        target,
                        Registry.CurrentUser,
                        subPath,
                        "HKEY_CURRENT_USER",
                        tokens,
                        installLoc,
                        hasInstallLoc,
                        matchName,
                        matchData,
                        existingPaths,
                        results);
                }

                ScanSoftwareKeys(target, Registry.CurrentUser, "HKEY_CURRENT_USER", @"SOFTWARE", tokens, publisherTokens, isUniquePublisher, otherAppNames, existingPaths, results);
                ScanSoftwareKeys(target, Registry.LocalMachine, "HKEY_LOCAL_MACHINE", @"SOFTWARE", tokens, publisherTokens, isUniquePublisher, otherAppNames, existingPaths, results);
                ScanSoftwareKeys(target, Registry.LocalMachine, "HKEY_LOCAL_MACHINE", @"SOFTWARE\WOW6432Node", tokens, publisherTokens, isUniquePublisher, otherAppNames, existingPaths, results);

                // Extract real file-system locations referenced inside found registry keys/values
                var combinedForPathScan = existing.Concat(results).ToList();
                ScanPathsReferencedInRegistry(
                    target,
                    combinedForPathScan,
                    otherInstallDirs,
                    existingPaths,
                    results);
            }

            return results;
        }

        internal static List<string> ExtractSearchTokens(ApplicationUninstallerEntry entry)
        {
            var set = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            void AddVariants(string candidate)
            {
                if (!IsStrongToken(candidate))
                    return;
                var trimmed = candidate.Trim();
                set.Add(trimmed);

                var slug = Regex.Replace(trimmed.ToLowerInvariant(), @"[\s_]+", "-");
                if (IsStrongToken(slug))
                    set.Add(slug);

                var compact = Regex.Replace(trimmed, @"[\s_-]+", "");
                if (IsStrongToken(compact))
                    set.Add(compact);

                var stripped = StripEditionSuffix(trimmed);
                if (stripped != trimmed && IsStrongToken(stripped))
                {
                    set.Add(stripped);
                    var strippedSlug = Regex.Replace(stripped.ToLowerInvariant(), @"[\s_]+", "-");
                    if (IsStrongToken(strippedSlug))
                        set.Add(strippedSlug);
                    var strippedCompact = Regex.Replace(stripped, @"[\s_-]+", "");
                    if (IsStrongToken(strippedCompact))
                        set.Add(strippedCompact);
                }
            }

            var rawName = (entry.DisplayName ?? string.Empty).Trim();
            if (!string.IsNullOrEmpty(rawName))
            {
                AddVariants(rawName);
                AddVariants(CleanAppName(rawName));
            }

            var loc = (entry.InstallLocation ?? string.Empty).Trim().TrimEnd('\\');
            if (!string.IsNullOrEmpty(loc))
            {
                AddVariants(Path.GetFileName(loc));
            }

            foreach (var stem in ExtractExeStems(entry))
                AddVariants(stem);

            return set.ToList();
        }

        internal static List<string> ExtractPublisherTokens(string rawPublisher)
        {
            var list = new List<string>();
            if (string.IsNullOrWhiteSpace(rawPublisher))
                return list;

            var clean = CleanAppName(rawPublisher.Trim());
            if (IsStrongToken(clean))
                list.Add(clean);

            var noCorp = CleanPublisherName(clean);
            if (!string.IsNullOrEmpty(noCorp) && IsStrongToken(noCorp) && !list.Contains(noCorp, StringComparer.OrdinalIgnoreCase))
                list.Add(noCorp);

            return list;
        }

        internal static string CleanPublisherName(string raw)
        {
            var current = (raw ?? string.Empty).Trim();
            for (int i = 0; i < 3; i++)
            {
                var next = PublisherCorpSuffixRegex.Replace(current, string.Empty).Trim().TrimEnd(',');
                if (next == current)
                    break;
                current = next;
            }
            return current;
        }

        internal static string CleanAppName(string name)
        {
            var current = (name ?? string.Empty).Trim();
            for (int i = 0; i < 4; i++)
            {
                var next = VersionSuffixRegex.Replace(current, string.Empty).Trim();
                if (next == current)
                    break;
                current = next;
            }
            return current;
        }

        internal static string StripEditionSuffix(string name)
        {
            var current = (name ?? string.Empty).Trim();
            for (int i = 0; i < 2; i++)
            {
                var next = EditionSuffixRegex.Replace(current, string.Empty).Trim();
                if (next == current)
                    break;
                current = next;
            }
            return current;
        }

        private static List<string> ExtractExeStems(ApplicationUninstallerEntry entry)
        {
            var stems = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (var raw in new[] { entry.DisplayIcon, entry.UninstallString })
            {
                var s = ExtractExeStem(raw);
                if (!string.IsNullOrEmpty(s))
                    stems.Add(s);
            }
            return stems.ToList();
        }

        private static string ExtractExeStem(string rawPath)
        {
            if (string.IsNullOrWhiteSpace(rawPath))
                return string.Empty;
            var s = rawPath.Trim().Trim('"');
            var exeIdx = s.IndexOf(".exe", StringComparison.OrdinalIgnoreCase);
            if (exeIdx <= 0)
                return string.Empty;
            s = s[..(exeIdx + 4)].Trim('"');
            var stem = Path.GetFileNameWithoutExtension(s);
            if (string.IsNullOrEmpty(stem))
                return string.Empty;
            var lower = stem.ToLowerInvariant();
            if (lower.StartsWith("unins") || lower.Contains("setup") || lower == "msiexec" || lower == "helper" || lower == "cmd" || lower == "powershell")
                return string.Empty;
            return stem;
        }

        private static bool IsStrongToken(string token)
        {
            if (string.IsNullOrWhiteSpace(token))
                return false;
            var t = token.Trim();
            if (t.Length < 4)
                return false;
            return !GenericFolderNames.Contains(t);
        }

        private static void ScanUserAndProgramDirectories(
            ApplicationUninstallerEntry target,
            List<string> tokens,
            List<string> publisherTokens,
            bool isUniquePublisher,
            HashSet<string> otherAppNames,
            List<string> otherInstallDirs,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            var userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var roamingAppData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            var localLow = Path.Combine(userProfile, "AppData", "LocalLow");
            var programData = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
            var pf64 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            var pf86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
            var common64 = Environment.GetFolderPath(Environment.SpecialFolder.CommonProgramFiles);
            var common86 = Environment.GetFolderPath(Environment.SpecialFolder.CommonProgramFilesX86);
            var docs = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
            var commonDocs = Environment.GetFolderPath(Environment.SpecialFolder.CommonDocuments);
            var savedGames = Path.Combine(userProfile, "Saved Games");
            var startUser = Path.Combine(roamingAppData, "Microsoft", "Windows", "Start Menu", "Programs");
            var startCommon = Path.Combine(programData, "Microsoft", "Windows", "Start Menu", "Programs");
            var tempDir = Path.GetTempPath().TrimEnd('\\');

            var searchRoots = new (string Root, bool AllowBoundaryMatch, bool AllowUniquePublisherRoot)[]
            {
                (roamingAppData, true, true),
                (localAppData, true, true),
                (Path.Combine(localAppData, "Programs"), true, true),
                (localLow, true, true),
                (programData, true, true),
                (pf64, false, true),
                (pf86, false, true),
                (common64, false, true),
                (common86, false, true),
                (docs, false, true),
                (commonDocs, false, true),
                (savedGames, false, true),
                (startUser, false, false),
                (startCommon, false, false),
                (tempDir, false, false)
            };

            foreach (var (root, allowBoundary, allowUniquePub) in searchRoots)
            {
                if (string.IsNullOrEmpty(root) || !Directory.Exists(root))
                    continue;

                string[] subDirs;
                try
                {
                    subDirs = Directory.GetDirectories(root);
                }
                catch
                {
                    continue;
                }

                foreach (var dirPath in subDirs)
                {
                    var dirName = Path.GetFileName(dirPath);
                    if (string.IsNullOrEmpty(dirName) || GenericFolderNames.Contains(dirName) || otherAppNames.Contains(dirName))
                        continue;

                    var normalized = dirPath.TrimEnd('\\');
                    if (BelongsToOtherInstall(normalized, otherInstallDirs))
                        continue;

                    var directMatch = tokens.Any(t =>
                        string.Equals(dirName, t, StringComparison.OrdinalIgnoreCase)
                        || string.Equals(dirName, t + "-updater", StringComparison.OrdinalIgnoreCase)
                        || string.Equals(dirName, t + "_updater", StringComparison.OrdinalIgnoreCase)
                        || string.Equals(dirName, "." + t, StringComparison.OrdinalIgnoreCase)
                        || (allowBoundary && t.Length >= 5 && MatchesTokenBoundary(dirName, t)));

                    if (directMatch)
                    {
                        if (!IsAlreadyCoveredByParent(normalized, existingPaths) && existingPaths.Add(normalized))
                            results.Add(new FileSystemJunk(new DirectoryInfo(dirPath), target, null));
                        continue;
                    }

                    var matchesPublisher = publisherTokens.Any(p => string.Equals(dirName, p, StringComparison.OrdinalIgnoreCase));
                    if (!matchesPublisher)
                        continue;

                    if (isUniquePublisher && allowUniquePub && dirName.Length >= 5)
                    {
                        if (!IsAlreadyCoveredByParent(normalized, existingPaths) && existingPaths.Add(normalized))
                            results.Add(new FileSystemJunk(new DirectoryInfo(dirPath), target, null));
                        continue;
                    }

                    try
                    {
                        foreach (var nestedDir in Directory.GetDirectories(dirPath))
                        {
                            var nestedName = Path.GetFileName(nestedDir);
                            if (string.IsNullOrEmpty(nestedName) || otherAppNames.Contains(nestedName))
                                continue;

                            if (tokens.Any(t => string.Equals(nestedName, t, StringComparison.OrdinalIgnoreCase)
                                             || (allowBoundary && t.Length >= 5 && MatchesTokenBoundary(nestedName, t))))
                            {
                                var normNested = nestedDir.TrimEnd('\\');
                                if (!IsAlreadyCoveredByParent(normNested, existingPaths) && existingPaths.Add(normNested))
                                    results.Add(new FileSystemJunk(new DirectoryInfo(nestedDir), target, null));
                            }
                        }
                    }
                    catch { }
                }
            }

            if (!string.IsNullOrEmpty(userProfile) && Directory.Exists(userProfile))
            {
                foreach (var token in tokens)
                {
                    if (token.Length < 4)
                        continue;
                    var dotDir = Path.Combine(userProfile, "." + token.ToLowerInvariant());
                    if (Directory.Exists(dotDir))
                    {
                        var norm = dotDir.TrimEnd('\\');
                        if (!IsAlreadyCoveredByParent(norm, existingPaths) && existingPaths.Add(norm))
                            results.Add(new FileSystemJunk(new DirectoryInfo(dotDir), target, null));
                    }
                }
            }
        }

        private static void ScanShortcutsAndSpecialFiles(
            ApplicationUninstallerEntry target,
            List<string> tokens,
            List<string> exeStems,
            string installLoc,
            bool hasInstallLoc,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            var roaming = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var programData = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
            var desktopUser = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
            var desktopCommon = Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory);
            var startUser = Path.Combine(roaming, "Microsoft", "Windows", "Start Menu", "Programs");
            var startCommon = Path.Combine(programData, "Microsoft", "Windows", "Start Menu", "Programs");

            foreach (var dir in new[] { desktopUser, desktopCommon, startUser, startCommon })
            {
                if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir))
                    continue;
                try
                {
                    foreach (var lnk in Directory.EnumerateFiles(dir, "*.lnk", SearchOption.TopDirectoryOnly))
                    {
                        var stem = Path.GetFileNameWithoutExtension(lnk);
                        if (tokens.Any(t => MatchesTokenBoundary(stem, t)))
                        {
                            if (!IsAlreadyCoveredByParent(lnk, existingPaths) && existingPaths.Add(lnk))
                                results.Add(new FileSystemJunk(new FileInfo(lnk), target, null));
                        }
                    }
                }
                catch { }
            }

            var prefetchDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Prefetch");
            if (Directory.Exists(prefetchDir))
            {
                var pfPrefixes = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                foreach (var s in exeStems)
                {
                    if (s.Length >= 4)
                        pfPrefixes.Add(s.ToUpperInvariant() + ".EXE-");
                }
                foreach (var t in tokens)
                {
                    if (t.Length >= 5 && !t.Contains(' '))
                        pfPrefixes.Add(t.ToUpperInvariant() + ".EXE-");
                }
                if (hasInstallLoc)
                {
                    var folder = Path.GetFileName(installLoc);
                    if (folder.Length >= 5 && !folder.Contains(' '))
                        pfPrefixes.Add(folder.ToUpperInvariant() + ".EXE-");
                }

                if (pfPrefixes.Count > 0)
                {
                    try
                    {
                        foreach (var pf in Directory.EnumerateFiles(prefetchDir, "*.pf", SearchOption.TopDirectoryOnly))
                        {
                            var fileName = Path.GetFileName(pf);
                            if (pfPrefixes.Any(pref => fileName.StartsWith(pref, StringComparison.OrdinalIgnoreCase)))
                            {
                                if (existingPaths.Add(pf))
                                    results.Add(new FileSystemJunk(new FileInfo(pf), target, null));
                            }
                        }
                    }
                    catch { }
                }
            }

            var crashDumps = Path.Combine(local, "CrashDumps");
            if (Directory.Exists(crashDumps) && exeStems.Count > 0)
            {
                try
                {
                    foreach (var dmp in Directory.EnumerateFiles(crashDumps, "*.dmp", SearchOption.TopDirectoryOnly))
                    {
                        var fileName = Path.GetFileName(dmp);
                        if (exeStems.Any(s => fileName.StartsWith(s + ".exe.", StringComparison.OrdinalIgnoreCase)))
                        {
                            if (existingPaths.Add(dmp))
                                results.Add(new FileSystemJunk(new FileInfo(dmp), target, null));
                        }
                    }
                }
                catch { }
            }
        }

        private static void ScanPathsReferencedInRegistry(
            ApplicationUninstallerEntry target,
            List<IJunkResult> registryAndExisting,
            List<string> otherInstallDirs,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            var userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile).TrimEnd('\\');
            var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData).TrimEnd('\\');
            var roamingAppData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData).TrimEnd('\\');
            var localLow = Path.Combine(userProfile, "AppData", "LocalLow");
            var programData = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData).TrimEnd('\\');
            var docs = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments).TrimEnd('\\');
            var pf64 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles).TrimEnd('\\');
            var pf86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86).TrimEnd('\\');

            var safeRoots = new[] { roamingAppData, localAppData, localLow, programData, docs, pf64, pf86 }
                .Where(r => !string.IsNullOrEmpty(r))
                .ToArray();

            var textSources = new List<string>();
            if (!string.IsNullOrWhiteSpace(target.InstallLocation))
                textSources.Add(target.InstallLocation);
            if (!string.IsNullOrWhiteSpace(target.DisplayIcon))
                textSources.Add(target.DisplayIcon);

            foreach (var junk in registryAndExisting)
            {
                if (junk is RegistryValueJunk rv)
                {
                    textSources.Add(rv.ValueName);
                    textSources.Add(ReadRegistryValueData(rv.FullRegKeyPath, rv.ValueName));
                }
                else if (junk is RegistryKeyJunk rk)
                {
                    var preview = ReadRegistryKeyPreview(rk.FullRegKeyPath, 80);
                    if (preview != null)
                        CollectStringsFromPreview(preview, textSources);
                }
            }

            foreach (var text in textSources)
            {
                if (string.IsNullOrWhiteSpace(text))
                    continue;
                foreach (Match m in DiskPathRegex.Matches(text))
                {
                    var extractedDir = ResolveAppFolderFromExtractedPath(m.Value, safeRoots, otherInstallDirs);
                    if (string.IsNullOrEmpty(extractedDir))
                        continue;

                    if (!IsAlreadyCoveredByParent(extractedDir, existingPaths) && existingPaths.Add(extractedDir))
                        results.Add(new FileSystemJunk(new DirectoryInfo(extractedDir), target, null));
                }
            }
        }

        internal static string ResolveAppFolderFromExtractedPath(
            string rawDiskPath,
            string[] safeRoots,
            IReadOnlyCollection<string> otherInstallDirs)
        {
            var candidate = (rawDiskPath ?? string.Empty).Trim().Trim('"', '\'');
            if (candidate.Length < 6)
                return null;

            var normalized = candidate.TrimEnd('\\');
            foreach (var root in safeRoots)
            {
                var prefix = root.TrimEnd('\\') + "\\";
                if (!normalized.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
                    continue;

                var relative = normalized[prefix.Length..];
                var segs = relative.Split(new[] { '\\' }, StringSplitOptions.RemoveEmptyEntries);
                if (segs.Length == 0)
                    continue;

                string topAppDir = null;
                if (string.Equals(segs[0], "Programs", StringComparison.OrdinalIgnoreCase))
                {
                    if (segs.Length >= 2 && !GenericFolderNames.Contains(segs[1]))
                        topAppDir = Path.Combine(root, segs[0], segs[1]).TrimEnd('\\');
                }
                else if (!GenericFolderNames.Contains(segs[0]))
                {
                    topAppDir = Path.Combine(root, segs[0]).TrimEnd('\\');
                }

                if (string.IsNullOrEmpty(topAppDir))
                    continue;

                // Avoid promoting a single top-level file (e.g. AppData\Roaming\foo.ini) into a folder check
                if (segs.Length == 1 && !Directory.Exists(topAppDir))
                    continue;

                if (Directory.Exists(topAppDir) && !BelongsToOtherInstall(topAppDir, otherInstallDirs))
                    return topAppDir;
            }

            return null;
        }

        private static void CollectStringsFromPreview(List<RegistryPreviewNodeDto> nodes, List<string> target)
        {
            foreach (var node in nodes)
            {
                if (!string.IsNullOrEmpty(node.Data))
                    target.Add(node.Data);
                if (node.Children != null)
                    CollectStringsFromPreview(node.Children, target);
            }
        }

        private static bool BelongsToOtherInstall(string candidateDir, IReadOnlyCollection<string> otherInstallDirs)
        {
            foreach (var other in otherInstallDirs)
            {
                if (string.Equals(candidateDir, other, StringComparison.OrdinalIgnoreCase)
                    || other.StartsWith(candidateDir + "\\", StringComparison.OrdinalIgnoreCase)
                    || candidateDir.StartsWith(other + "\\", StringComparison.OrdinalIgnoreCase))
                {
                    return true;
                }
            }
            return false;
        }

        private static bool IsAlreadyCoveredByParent(string candidatePath, HashSet<string> existingPaths)
        {
            foreach (var existing in existingPaths)
            {
                if (existing.Length < candidatePath.Length
                    && candidatePath.StartsWith(existing + "\\", StringComparison.OrdinalIgnoreCase))
                {
                    return true;
                }
            }
            return false;
        }

        private static void ScanClassesRootKeys(
            ApplicationUninstallerEntry target,
            RegistryKey hive,
            string hiveName,
            List<string> tokens,
            bool hasInstallLoc,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            if (tokens.Count == 0)
                return;

            try
            {
                using var classesKey = hive.OpenSubKey(@"SOFTWARE\Classes", false);
                if (classesKey == null)
                    return;

                foreach (var subName in classesKey.GetSubKeyNames())
                {
                    if (string.IsNullOrEmpty(subName) || subName[0] == '.' || subName[0] == '*' || subName == "CLSID" || subName == "Interface" || subName == "TypeLib" || subName == "Local Settings" || subName == "Applications")
                        continue;

                    if (!tokens.Any(t => MatchesTokenBoundary(subName, t)))
                        continue;

                    var fullPath = $@"{hiveName}\SOFTWARE\Classes\{subName}";
                    if (existingPaths.Contains(fullPath))
                        continue;

                    if (hasInstallLoc)
                    {
                        using var subKey = classesKey.OpenSubKey(subName, false);
                        if (subKey == null)
                            continue;
                    }

                    if (existingPaths.Add(fullPath))
                        results.Add(new RegistryKeyJunk(fullPath, target, null));
                }
            }
            catch { }
        }

        private static void ScanClassesApplications(
            ApplicationUninstallerEntry target,
            RegistryKey hive,
            string hiveName,
            List<string> tokens,
            List<string> exeStems,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            if (tokens.Count == 0 && exeStems.Count == 0)
                return;

            try
            {
                using var appsKey = hive.OpenSubKey(@"SOFTWARE\Classes\Applications", false);
                if (appsKey == null)
                    return;

                foreach (var subName in appsKey.GetSubKeyNames())
                {
                    var stem = subName.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)
                        ? subName[..^4]
                        : subName;
                    var matched = tokens.Any(t => string.Equals(stem, t, StringComparison.OrdinalIgnoreCase))
                        || exeStems.Any(s => string.Equals(stem, s, StringComparison.OrdinalIgnoreCase));
                    if (!matched)
                        continue;

                    var fullPath = $@"{hiveName}\SOFTWARE\Classes\Applications\{subName}";
                    if (existingPaths.Add(fullPath))
                        results.Add(new RegistryKeyJunk(fullPath, target, null));
                }
            }
            catch { }
        }

        private static void ScanShellContextMenus(
            ApplicationUninstallerEntry target,
            RegistryKey hive,
            string hiveName,
            List<string> tokens,
            string installLoc,
            bool hasInstallLoc,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            foreach (var subPath in ShellSubkeys)
            {
                try
                {
                    using var shellKey = hive.OpenSubKey(subPath, false);
                    if (shellKey == null)
                        continue;

                    foreach (var childName in shellKey.GetSubKeyNames())
                    {
                        var fullPath = $@"{hiveName}\{subPath}\{childName}";
                        if (existingPaths.Contains(fullPath))
                            continue;

                        var matched = tokens.Any(t => MatchesTokenBoundary(childName, t));
                        if (!matched && hasInstallLoc)
                        {
                            using var childKey = shellKey.OpenSubKey(childName, false);
                            matched = KeyContainsPathReference(childKey, installLoc);
                        }

                        if (matched && existingPaths.Add(fullPath))
                            results.Add(new RegistryKeyJunk(fullPath, target, null));
                    }
                }
                catch { }
            }
        }

        private static void ScanRegistryValueContainer(
            ApplicationUninstallerEntry target,
            RegistryKey hive,
            string subPath,
            string hiveName,
            List<string> tokens,
            string installLoc,
            bool hasInstallLoc,
            bool matchValueName,
            bool matchValueData,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            try
            {
                using var key = hive.OpenSubKey(subPath, false);
                if (key == null)
                    return;

                var fullKeyPath = $@"{hiveName}\{subPath}";
                var isPlainNameContainer = subPath.EndsWith(@"\Run", StringComparison.OrdinalIgnoreCase)
                    || subPath.Contains(@"\FeatureUsage\", StringComparison.OrdinalIgnoreCase);

                foreach (var valName in key.GetValueNames())
                {
                    var dedup = $"{fullKeyPath}::{valName}";
                    if (existingPaths.Contains(dedup))
                        continue;

                    var matched = false;
                    if (matchValueName)
                    {
                        if (hasInstallLoc && valName.Contains(installLoc, StringComparison.OrdinalIgnoreCase))
                            matched = true;
                        else if (isPlainNameContainer && tokens.Any(t => t.Length >= 5 && MatchesTokenBoundary(valName, t)))
                            matched = true;
                        else if (tokens.Any(t => valName.Contains($@"\{t}.exe", StringComparison.OrdinalIgnoreCase)
                                              || valName.Contains($@"\{t}\", StringComparison.OrdinalIgnoreCase)))
                            matched = true;
                    }

                    if (!matched && matchValueData)
                    {
                        var dataText = FormatRegistryValueData(key.GetValue(valName));
                        if (hasInstallLoc && dataText.Contains(installLoc, StringComparison.OrdinalIgnoreCase))
                            matched = true;
                        else if (tokens.Any(t => dataText.Contains($@"\{t}.exe", StringComparison.OrdinalIgnoreCase)
                                              || dataText.Contains($@"\{t}.lnk", StringComparison.OrdinalIgnoreCase)
                                              || dataText.Contains($@"\{t}\", StringComparison.OrdinalIgnoreCase)))
                            matched = true;
                    }

                    if (matched && existingPaths.Add(dedup))
                        results.Add(new RegistryValueJunk(fullKeyPath, valName, target, null));
                }
            }
            catch { }
        }

        private static void ScanSoftwareKeys(
            ApplicationUninstallerEntry target,
            RegistryKey hive,
            string hiveName,
            string softwareSubPath,
            List<string> tokens,
            List<string> publisherTokens,
            bool isUniquePublisher,
            HashSet<string> otherAppNames,
            HashSet<string> existingPaths,
            List<IJunkResult> results)
        {
            try
            {
                using var sw = hive.OpenSubKey(softwareSubPath, false);
                if (sw == null)
                    return;

                foreach (var subName in sw.GetSubKeyNames())
                {
                    if (GenericFolderNames.Contains(subName) || otherAppNames.Contains(subName))
                        continue;

                    if (tokens.Any(t => string.Equals(subName, t, StringComparison.OrdinalIgnoreCase)))
                    {
                        var fullPath = $@"{hiveName}\{softwareSubPath}\{subName}";
                        if (existingPaths.Add(fullPath))
                            results.Add(new RegistryKeyJunk(fullPath, target, null));
                    }
                    else if (publisherTokens.Any(p => string.Equals(subName, p, StringComparison.OrdinalIgnoreCase)))
                    {
                        var pubFullPath = $@"{hiveName}\{softwareSubPath}\{subName}";
                        if (isUniquePublisher && subName.Length >= 5 && existingPaths.Add(pubFullPath))
                        {
                            results.Add(new RegistryKeyJunk(pubFullPath, target, null));
                            continue;
                        }

                        using var pubKey = sw.OpenSubKey(subName, false);
                        if (pubKey == null)
                            continue;
                        foreach (var childName in pubKey.GetSubKeyNames())
                        {
                            if (tokens.Any(t => string.Equals(childName, t, StringComparison.OrdinalIgnoreCase)))
                            {
                                var fullPath = $@"{hiveName}\{softwareSubPath}\{subName}\{childName}";
                                if (existingPaths.Add(fullPath))
                                    results.Add(new RegistryKeyJunk(fullPath, target, null));
                            }
                        }
                    }
                }
            }
            catch { }
        }

        private static bool KeyContainsPathReference(RegistryKey key, string installLoc)
        {
            if (key == null)
                return false;
            try
            {
                foreach (var valName in key.GetValueNames())
                {
                    var text = FormatRegistryValueData(key.GetValue(valName));
                    if (text.Contains(installLoc, StringComparison.OrdinalIgnoreCase))
                        return true;
                }
                using var cmd = key.OpenSubKey("command", false);
                if (cmd != null)
                {
                    var defVal = FormatRegistryValueData(cmd.GetValue(string.Empty));
                    if (defVal.Contains(installLoc, StringComparison.OrdinalIgnoreCase))
                        return true;
                }
            }
            catch { }
            return false;
        }

        internal static bool MatchesTokenBoundary(string candidate, string token)
        {
            if (string.Equals(candidate, token, StringComparison.OrdinalIgnoreCase))
                return true;
            if (candidate.StartsWith(token + ".", StringComparison.OrdinalIgnoreCase)
                || candidate.StartsWith(token + "_", StringComparison.OrdinalIgnoreCase)
                || candidate.StartsWith(token + "-", StringComparison.OrdinalIgnoreCase)
                || candidate.StartsWith(token + " ", StringComparison.OrdinalIgnoreCase))
                return true;
            return false;
        }

        public static List<RegistryPreviewNodeDto> ReadRegistryKeyPreview(string fullKeyPath, int maxNodes = 200)
        {
            var (hive, subPath) = SplitRegistryPath(fullKeyPath);
            if (hive == null || string.IsNullOrEmpty(subPath))
                return null;

            int remaining = maxNodes;
            try
            {
                using var key = hive.OpenSubKey(subPath, false);
                if (key == null)
                    return null;
                return ReadSubNodes(key, ref remaining, 0);
            }
            catch
            {
                return null;
            }
        }

        public static string ReadRegistryValueData(string fullKeyPath, string valueName)
        {
            var (hive, subPath) = SplitRegistryPath(fullKeyPath);
            if (hive == null || string.IsNullOrEmpty(subPath))
                return string.Empty;

            try
            {
                using var key = hive.OpenSubKey(subPath, false);
                if (key == null)
                    return string.Empty;
                return FormatRegistryValueData(key.GetValue(valueName));
            }
            catch
            {
                return string.Empty;
            }
        }

        private static List<RegistryPreviewNodeDto> ReadSubNodes(RegistryKey key, ref int remaining, int depth)
        {
            var list = new List<RegistryPreviewNodeDto>();
            if (remaining <= 0 || depth > 5)
                return list;

            foreach (var subName in key.GetSubKeyNames())
            {
                if (remaining <= 0)
                    break;
                remaining--;
                List<RegistryPreviewNodeDto> subChildren = null;
                try
                {
                    using var sub = key.OpenSubKey(subName, false);
                    if (sub != null)
                        subChildren = ReadSubNodes(sub, ref remaining, depth + 1);
                }
                catch { }

                list.Add(new RegistryPreviewNodeDto
                {
                    Kind = "key",
                    Name = subName,
                    Children = subChildren
                });
            }

            foreach (var valName in key.GetValueNames())
            {
                if (remaining <= 0)
                    break;
                remaining--;
                var displayName = string.IsNullOrEmpty(valName) ? "(Default)" : valName;
                var data = string.Empty;
                try
                {
                    data = FormatRegistryValueData(key.GetValue(valName));
                }
                catch { }

                list.Add(new RegistryPreviewNodeDto
                {
                    Kind = "value",
                    Name = displayName,
                    Data = data
                });
            }

            return list;
        }

        private static (RegistryKey hive, string subPath) SplitRegistryPath(string fullPath)
        {
            if (string.IsNullOrWhiteSpace(fullPath))
                return (null, string.Empty);

            var idx = fullPath.IndexOf('\\');
            if (idx <= 0)
                return (null, string.Empty);

            var root = fullPath[..idx].ToUpperInvariant();
            var rest = fullPath[(idx + 1)..];
            RegistryKey hive = root switch
            {
                "HKEY_CURRENT_USER" or "HKCU" => Registry.CurrentUser,
                "HKEY_LOCAL_MACHINE" or "HKLM" => Registry.LocalMachine,
                "HKEY_CLASSES_ROOT" or "HKCR" => Registry.ClassesRoot,
                "HKEY_USERS" or "HKU" => Registry.Users,
                _ => null
            };
            return (hive, rest);
        }

        private static string FormatRegistryValueData(object value)
        {
            return value switch
            {
                null => string.Empty,
                string s => s,
                string[] arr => string.Join(" ", arr.Where(x => !string.IsNullOrEmpty(x))),
                byte[] bytes => bytes.Length <= 16 ? BitConverter.ToString(bytes) : $"({bytes.Length} bytes)",
                _ => value.ToString() ?? string.Empty
            };
        }
    }
}
