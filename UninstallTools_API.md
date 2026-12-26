# UninstallTools API Map

## Target Platform (.NET)
- Defined in `Bulk-Crap-Uninstaller/source/Directory.Build.props`:
  - `TargetFramework`: `net8.0-windows10.0.18362.0`
  - `UseWindowsForms`: `true`
  - `Platforms`: `AnyCPU;x64;x86;ARM64` (`win-x64` for `x64`)

## Loading Installed Applications
- Global configuration: `UninstallTools.UninstallToolsGlobalConfig` (`ScanWinUpdates`, `AutoDetectCustomProgramFiles`, `EnableAppInfoCache`, `QuietAutomatization`, `QuietAutomatizationKillStuck`, `UseQuietUninstallDaemon`).
- Entry discovery: `ApplicationUninstallerFactory.GetUninstallerEntries(ListGenerationProgress.ListGenerationCallback callback)` in `UninstallTools.Factory`.
- Entry model: `UninstallTools.ApplicationUninstallerEntry`:
  - `DisplayName`, `Publisher`, `DisplayVersion`
  - `EstimatedSize` (`Klocman.IO.FileSize`)
  - `InstallDate` (`DateTime`)
  - `InstallLocation` (`string`)
  - `DisplayIcon` (`string`) and `GetIcon()` (`System.Drawing.Icon`)
  - `UninstallPossible`, `QuietUninstallPossible`
  - `UninstallString`, `QuietUninstallString`

## Running Uninstaller & Waiting for Completion
- `UninstallManager.CreateBulkUninstallTask(IReadOnlyList<BulkUninstallEntry> targets, BulkUninstallConfiguration configuration)` in `UninstallTools.Uninstaller`.
- `BulkUninstallEntry` + `BulkUninstallTask.Start()` + `OnStatusChanged` event / `task.Finished`.
- `BulkUninstallEntry.UninstallThread` snapshots PIDs before launch, tracks `GetChildProcesses()` (including `msiexec`), and monitors processes from `InstallLocation` until the entire process tree exits.

## Scanning and Deleting Leftovers
- Scan: `JunkManager.FindJunk(IEnumerable<ApplicationUninstallerEntry> targets, ICollection<ApplicationUninstallerEntry> allUninstallers, ListGenerationProgress.ListGenerationCallback progressCallback)` in `UninstallTools.Junk`.
- Returns `IEnumerable<IJunkResult>` (`UninstallTools.Junk.Containers.IJunkResult`):
  - Registry: `RegistryKeyJunk`, `RegistryValueJunk`
  - File system: `FileSystemJunk`
  - Other: `StartupJunkNode`, `RunProcessJunk`
- Confidence: `junkItem.Confidence.GetConfidence()` (`ConfidenceLevel`).
- Delete: `junkItem.Delete()`.

## Worker Command Mapping (`PerdangaBridge`)
| Command | UninstallTools API |
| --- | --- |
| `list_apps` | `ApplicationUninstallerFactory.GetUninstallerEntries(...)` + `GetIcon()` |
| `uninstall_and_wait` | `UninstallManager.CreateBulkUninstallTask(...)` + wait for `task.Finished` |
| `scan_leftovers` | `JunkManager.FindJunk(new[] { target }, allApps, ...)` |
| `delete_leftovers` | `IJunkResult.Delete()` |

## Stage 2 Implementation (`PerdangaBridge`)
- Project: `Bulk-Crap-Uninstaller/source/PerdangaBridge/PerdangaBridge.csproj` (added to `BulkCrapUninstaller.sln`).
- Files:
  - `Program.cs`: UTF-8 NDJSON `stdin`/`stdout` loop (`Console.Out` redirected to `Console.Error` to isolate `UninstallTools` logs from protocol output).
  - `BridgeWorker.cs`: stateful worker holding `_appsById`, `_allApps`, `_junkById` in memory across commands.
  - `ProtocolModels.cs`: `BridgeRequest`, `BridgeMessage`, `AppItemDto`, `UninstallResultDto`, `LeftoverItemDto`, `DeleteLeftoversResultDto`.
  - `app.manifest`: `asInvoker` execution level so the sidecar can be spawned with piped `stdin`/`stdout` by an elevated Tauri parent process.
- NDJSON Protocol:
  - Request: `{ "id": "...", "cmd": "...", "payload": { ... } }`
  - Response/Event: `{ "id": "...", "type": "result" | "progress" | "error", "data": { ... } }`
  - Commands: `ping`, `shutdown`, `list_apps`, `uninstall_and_wait`, `scan_leftovers`, `delete_leftovers`.
- Compatibility fixes in `UninstallTools` (originals backed up to `backup/`):
  - `UninstallTools.csproj` & `FastSizeGenerator.cs`: replaced `<COMReference Include="Scripting">` with `Type.GetTypeFromProgID("Scripting.FileSystemObject")` + `dynamic` for `dotnet build` compatibility.
  - `UninstallToolsGlobalConfig.cs`: added `AppContext.BaseDirectory` fallback when `Assembly.GetExecutingAssembly().Location` is empty in single-file publish.
- Publish command (`win-x64` single-file):
  - `dotnet publish Bulk-Crap-Uninstaller\source\PerdangaBridge\PerdangaBridge.csproj -c Release -p:Platform=x64 -r win-x64 --self-contained false -p:PublishSingleFile=true -o Bulk-Crap-Uninstaller\bin\publish\win-x64`

## Stage 3 Implementation (Tauri v2 / Rust Core)
- Frontend scaffold (Vite + TypeScript + Vanilla CSS): `package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, `src/main.ts`, `src/styles.css`.
- Tauri v2 configuration and branding (`Perdanga Uninstaller`):
  - `src-tauri/Cargo.toml`: `tauri` v2, `tauri-plugin-shell` v2, `serde`, `serde_json`.
  - `src-tauri/tauri.conf.json`: window title `Perdanga Uninstaller`, `externalBin` `binaries/PerdangaBridge`, `icons/icon.ico`.
  - `src-tauri/capabilities/default.json`: `core:default` and `shell:allow-execute` for `binaries/PerdangaBridge`.
  - `src-tauri/build.rs`: embeds Windows UAC `requireAdministrator` manifest via `tauri_build::WindowsAttributes::app_manifest`.
- Sidecar binary: `src-tauri/binaries/PerdangaBridge-x86_64-pc-windows-msvc.exe`.
- Rust worker manager (`src-tauri/src/bridge.rs`):
  - `BridgeState` manages a single persistent `PerdangaBridge` child process (`CREATE_NO_WINDOW`) with thread-safe `stdin` writes and a dedicated `stdout` reader thread.
  - Streams `progress` events to the frontend via `app.emit("bridge-progress", ...)`.
  - `shutdown()` sends `{"id":"shutdown","cmd":"shutdown"}` on `RunEvent::ExitRequested` / `RunEvent::Exit` and ensures process termination.
- Exposed Tauri commands (`src-tauri/src/lib.rs`):
  - `get_apps`, `run_uninstaller`, `scan_leftovers`, `delete_leftovers`, `open_install_location`.

## Stage 4 Implementation (Minimalist UI)
- `index.html`: toolbar (`Perdanga Uninstaller` title, app counter, search input, refresh button), semantic sortable table (`#apps-table`), 2-item context menu (`Удалить`, `Расположение установки`), and native `<dialog id="uninstall-dialog">` for uninstall progress and leftover cleanup.
- `src/styles.css`: clean light theme, sticky table headers with CSS-driven `th[aria-sort]` indicators, `overscroll-behavior: contain` on `dialog:modal` and `dialog::backdrop`.
- `src/main.ts`:
  - `loadApps()` invokes `get_apps` and renders rows with icons, formatted sizes, dates, live search filtering, and `Intl.Collator` / numeric sorting via `moveBefore`.
  - Context menu opens on row `contextmenu` event; hides `Расположение установки` when `installLocation` is empty.
  - `startUninstallFlow()` runs `run_uninstaller` -> `scan_leftovers` -> groups leftovers into `Реестр` and `Папки и файлы` with checkboxes -> `delete_leftovers` -> refreshes app list.
  - Subscribes to `bridge-progress` events to update status text during scanning and uninstallation.

## Stage 5 Release Build & Verification
- Release build command: `npm run tauri build` (`tsc && vite build` + `cargo build --release` + WiX MSI + NSIS).
- Outputs:
  - Executable: `src-tauri/target/release/perdanga-uninstaller.exe` (with `PerdangaBridge.exe` sidecar alongside).
  - MSI Installer: `src-tauri/target/release/bundle/msi/Perdanga Uninstaller_0.1.0_x64_en-US.msi`.
  - NSIS Setup: `src-tauri/target/release/bundle/nsis/Perdanga Uninstaller_0.1.0_x64-setup.exe`.
- Sidecar `PerdangaBridge.exe` verified with `ping`, `list_apps` (267 entries, UTF-8 Cyrillic), and `shutdown` (clean exit, zero lingering processes).
