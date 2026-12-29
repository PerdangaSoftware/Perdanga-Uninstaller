using System;
using System.Collections.Concurrent;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.Json;
using System.Threading;
using UninstallTools;

namespace PerdangaBridge
{
    internal static class Program
    {
        private static readonly JsonSerializerOptions JsonOptions = new()
        {
            PropertyNamingPolicy = JsonNamingPolicy.CamelCase
        };

        private static readonly object WriteLock = new();
        private static TextWriter _protocolOut;

        [STAThread]
        private static int Main(string[] args)
        {
            Thread.CurrentThread.CurrentCulture = CultureInfo.InvariantCulture;
            Thread.CurrentThread.CurrentUICulture = CultureInfo.InvariantCulture;

            if (args.Length > 0 && string.Equals(args[0], "--self-test", StringComparison.OrdinalIgnoreCase))
                return RunSelfTests();

            var utf8NoBom = new UTF8Encoding(false);
            Console.InputEncoding = utf8NoBom;
            Console.OutputEncoding = utf8NoBom;

            _protocolOut = new StreamWriter(Console.OpenStandardOutput(), utf8NoBom) { AutoFlush = true };
            Console.SetOut(Console.Error);

            var worker = new BridgeWorker(WriteMessage);
            var queue = new BlockingCollection<BridgeRequest>();

            var workerThread = new Thread(() =>
            {
                Thread.CurrentThread.CurrentCulture = CultureInfo.InvariantCulture;
                Thread.CurrentThread.CurrentUICulture = CultureInfo.InvariantCulture;

                foreach (var request in queue.GetConsumingEnumerable())
                {
                    try
                    {
                        var result = worker.HandleCommand(request);
                        WriteMessage(request.Id, "result", result);
                    }
                    catch (Exception ex)
                    {
                        WriteMessage(request.Id, "error", new
                        {
                            message = ex.Message,
                            detail = ex.ToString()
                        });
                    }
                }
            })
            {
                IsBackground = true,
                Name = "PerdangaBridgeWorker"
            };
            workerThread.SetApartmentState(ApartmentState.STA);
            workerThread.Start();

            using var reader = new StreamReader(Console.OpenStandardInput(), utf8NoBom);
            while (!worker.ShouldShutdown)
            {
                var line = reader.ReadLine();
                if (line == null)
                    break;

                if (string.IsNullOrWhiteSpace(line))
                    continue;

                BridgeRequest request = null;
                try
                {
                    request = JsonSerializer.Deserialize<BridgeRequest>(line, JsonOptions);
                    if (request == null || string.IsNullOrEmpty(request.Cmd))
                        throw new InvalidOperationException("Invalid request payload.");

                    if (request.Cmd == "ping")
                    {
                        WriteMessage(request.Id, "result", new { pong = true });
                        continue;
                    }

                    if (request.Cmd == "cancel")
                    {
                        worker.CancelCurrent();
                        WriteMessage(request.Id, "result", new { cancelled = true });
                        continue;
                    }

                    if (request.Cmd == "shutdown")
                    {
                        worker.RequestShutdown();
                        WriteMessage(request.Id, "result", new { ok = true });
                        break;
                    }

                    queue.Add(request);
                }
                catch (Exception ex)
                {
                    WriteMessage(request?.Id ?? string.Empty, "error", new
                    {
                        message = ex.Message,
                        detail = ex.ToString()
                    });
                }
            }

            queue.CompleteAdding();
            worker.RequestShutdown();
            workerThread.Join(TimeSpan.FromSeconds(2));
            return 0;
        }

        private static void WriteMessage(string id, string type, object data)
        {
            var payload = new BridgeMessage
            {
                Id = id ?? string.Empty,
                Type = type,
                Data = data
            };
            var json = JsonSerializer.Serialize(payload, JsonOptions);
            lock (WriteLock)
            {
                _protocolOut.WriteLine(json);
            }
        }

        private static int RunSelfTests()
        {
            void AssertEq(string expected, string actual, string label)
            {
                if (!string.Equals(expected, actual, StringComparison.Ordinal))
                    throw new InvalidOperationException($"Test failed [{label}]: expected '{expected}', got '{actual}'");
            }

            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "NVIDIA Graphics Driver 566.14", "NVIDIA Corporation", "", "", UninstallerType.Nsis, false, false, false),
                "nvidia driver");
            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "Realtek Audio", "Realtek Semiconductor Corp.", @"C:\Windows\System32\DriverStore\FileRepository\rtk", "", UninstallerType.Unknown, false, false, false),
                "driverstore path");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "Driver: San Francisco", "Ubisoft", @"C:\Games\DriverSF", "", UninstallerType.Steam, false, false, false),
                "steam game with Driver in name");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "Driver Booster 11", "IObit", @"C:\Program Files (x86)\IObit\Driver Booster", "", UninstallerType.InnoSetup, false, false, false),
                "third-party driver updater utility");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "SQLite ODBC Driver", "Christian Werner", @"C:\Program Files\SQLiteODBC", "", UninstallerType.Unknown, false, false, false),
                "odbc software driver");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "Microsoft Visual C++ 2022 X64 Minimum Runtime", "Microsoft Corporation", "", "", UninstallerType.Msiexec, false, false, false),
                "vc++ runtime");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "vs_CoreEditorFonts", "Microsoft Corporation", "", "", UninstallerType.Msiexec, false, false, false),
                "vs internal package");
            AssertEq("Perdanga11", DeepLeftoverScanner.CleanAppName("Perdanga11 version 1.6"), "clean version suffix");
            AssertEq("Zen Browser", DeepLeftoverScanner.CleanAppName("Zen Browser (x64 en-US)"), "clean arch suffix");
            AssertEq("Porofessor", DeepLeftoverScanner.StripEditionSuffix(DeepLeftoverScanner.CleanAppName("Porofessor Standalone 2.18.1")), "strip edition suffix");
            AssertEq("CutWire", DeepLeftoverScanner.CleanPublisherName("CutWire Studios"), "clean publisher suffix");
            AssertEq("M.O.B.A.", DeepLeftoverScanner.CleanPublisherName("M.O.B.A. Network"), "clean network suffix");

            var tempRoot = Path.Combine(Path.GetTempPath(), "PerdangaTest_" + Guid.NewGuid().ToString("N"));
            var fakeAppDir = Path.Combine(tempRoot, "Porofessor Standalone");
            var fakeSubDir = Path.Combine(fakeAppDir, "Cache");
            Directory.CreateDirectory(fakeSubDir);
            try
            {
                var resolved = DeepLeftoverScanner.ResolveAppFolderFromExtractedPath(
                    Path.Combine(fakeSubDir, "dummy.exe"),
                    new[] { tempRoot },
                    Array.Empty<string>());
                AssertEq(fakeAppDir, resolved, "resolve app folder from registry disk path");

                var blocked = DeepLeftoverScanner.ResolveAppFolderFromExtractedPath(
                    fakeSubDir,
                    new[] { tempRoot },
                    new[] { fakeAppDir });
                if (blocked != null)
                    throw new InvalidOperationException("Must not resolve folder belonging to another installed app");
            }
            finally
            {
                if (Directory.Exists(tempRoot))
                    Directory.Delete(tempRoot, true);
            }

            var allDirs = new[] { @"C:\App", @"C:\App\Cache" };
            var allFiles = new[] { @"C:\App\config.ini", @"C:\App\Cache\a.bin" };

            var fullPlan = BridgeWorker.PlanFileSystemDeletions(allDirs, allFiles, new[] { @"C:\App", @"C:\App\Cache", @"C:\App\config.ini", @"C:\App\Cache\a.bin" });
            if (fullPlan.WholeDirs.Count != 1 || fullPlan.WholeDirs[0] != @"C:\App" || fullPlan.IndividualFiles.Count != 0)
                throw new InvalidOperationException("Full selection must collapse into a single top-level directory deletion");

            var partialPlan = BridgeWorker.PlanFileSystemDeletions(allDirs, allFiles, new[] { @"C:\App", @"C:\App\Cache", @"C:\App\Cache\a.bin" });
            if (partialPlan.WholeDirs.Count != 1 || partialPlan.WholeDirs[0] != @"C:\App\Cache" || partialPlan.IndividualFiles.Count != 0 || partialPlan.PartialDirsBottomUp.Count != 1)
                throw new InvalidOperationException("Partial selection must preserve unselected sibling file and delete wholly selected subfolder");
            AssertEq("windows", BridgeWorker.ClassifyAppCategory(
                "Paint", "Microsoft Corporation", "", "", UninstallerType.StoreApp, false, false, false),
                "store app");

            if (BridgeWorker.ShouldIncludeInUi("AMD GPIO2 Driver", "Advanced Micro Devices, Inc.", UninstallerType.Msiexec, true, false, false))
                throw new InvalidOperationException("SystemComponent driver sub-package must be hidden");
            if (BridgeWorker.ShouldIncludeInUi("Python 3.12.10 Core Interpreter (64-bit)", "Python Software Foundation", UninstallerType.Msiexec, true, false, false))
                throw new InvalidOperationException("SystemComponent Python sub-package must be hidden");
            if (BridgeWorker.ShouldIncludeInUi("Microsoft.VCLibs.140.00", "Microsoft Corporation", UninstallerType.StoreApp, false, false, false))
                throw new InvalidOperationException("Store framework package must be hidden");
            if (!BridgeWorker.ShouldIncludeInUi("AMD Chipset Software", "Advanced Micro Devices, Inc.", UninstallerType.Nsis, false, false, false))
                throw new InvalidOperationException("Main driver package must be visible");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "CCXP_4_0_0_64", "Adobe Inc.", "", "", UninstallerType.Msiexec, false, false, false),
                "adobe internal component");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "Mozilla Firefox", "Mozilla", @"C:\Program Files\Mozilla Firefox", "", UninstallerType.Unknown, false, false, false),
                "regular app");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "Battle.net", "Blizzard Entertainment", @"C:\Program Files (x86)\Battle.net", "", UninstallerType.Unknown, false, false, false),
                "battle.net must not match .NET");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "Microsoft Windows Desktop Runtime - 8.0.34 (x64)", "Microsoft Corporation", "", "", UninstallerType.Msiexec, false, false, false),
                "windows desktop runtime is component");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "Microsoft .NET SDK 8.0.400", "Microsoft Corporation", "", "", UninstallerType.Msiexec, false, false, false),
                ".NET SDK token is component");
            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "AMD Radeon Software", "Advanced Micro Devices Inc.", "", "", UninstallerType.StoreApp, false, false, false),
                "store hardware driver panel");
            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "Realtek Audio Control", "Realtek Semiconductor Corp", "", "", UninstallerType.StoreApp, false, false, false),
                "realtek audio control store app");
            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "AMD Software", "Advanced Micro Devices, Inc.", "", "", UninstallerType.Unknown, false, false, false),
                "amd software driver suite");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "GigabyteControlCenter", "GIGABYTE", "", "", UninstallerType.StoreApp, false, false, false),
                "third-party store app is app not windows");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "GBT_Dynamic_Lighting_Lib_UC 25.07.21.01", "GIGABYTE", "", "", UninstallerType.Unknown, false, false, false),
                "hardware support library is component");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "GBT_RGB_Sync_Control 26.08.31.01", "GIGABYTE", "", "", UninstallerType.Unknown, false, false, false),
                "gbt module is component");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "GIGABYTE Performance Library", "GIGABYTE", "", "", UninstallerType.Unknown, false, false, false),
                "gigabyte library is component");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "GIGABYTE Installer", "GIGA-BYTE TECHNOLOGY CO., LTD.", "", "", UninstallerType.Unknown, false, false, false),
                "gigabyte installer is component");
            AssertEq("apps", BridgeWorker.ClassifyAppCategory(
                "GIGABYTE Control Center 26.08.28.01", "GIGABYTE", "", "", UninstallerType.Unknown, false, false, false),
                "gigabyte control center stays in apps");
            AssertEq("drivers", BridgeWorker.ClassifyAppCategory(
                "NVIDIA Control Panel", "NVIDIA Corp.", "", "", UninstallerType.StoreApp, false, false, false),
                "nvidia control panel store app");
            AssertEq("components", BridgeWorker.ClassifyAppCategory(
                "Windows Software Development Kit - Windows 10.0.26100.7705", "Microsoft Corporation", "", "", UninstallerType.Unknown, false, false, false),
                "windows software development kit is component");
            if (BridgeWorker.ShouldIncludeInUi("Microsoft® Windows® Operating System", "Microsoft Corporation", UninstallerType.Unknown, false, false, false))
                throw new InvalidOperationException("Windows OS entry with trademark symbols must be hidden");
            if (BridgeWorker.ShouldIncludeInUi("WinAppRuntime.Main.1.8", "Microsoft Corporation", UninstallerType.StoreApp, false, false, false))
                throw new InvalidOperationException("WinAppRuntime must be hidden");
            if (BridgeWorker.ShouldIncludeInUi("WinRAR", "win.rar GmbH", UninstallerType.StoreApp, false, false, false))
                throw new InvalidOperationException("WinRAR shell extension store package must be hidden");

            var worker = new BridgeWorker((_, _, _) => { });
            var pingRes = worker.HandleCommand(new BridgeRequest { Id = "1", Cmd = "ping" });
            if (pingRes == null)
                throw new InvalidOperationException("Ping returned null");

            var unknownThrown = false;
            try
            {
                worker.HandleCommand(new BridgeRequest { Id = "2", Cmd = "does_not_exist" });
            }
            catch (InvalidOperationException)
            {
                unknownThrown = true;
            }
            if (!unknownThrown)
                throw new InvalidOperationException("Unknown command did not throw");

            Console.WriteLine("PerdangaBridge self-tests passed.");
            return 0;
        }
    }
}
