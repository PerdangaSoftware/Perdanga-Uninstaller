# Architecture

**Perdanga Uninstaller** is a two-process Windows desktop application combining a native Win32/Rust frontend with a .NET 8 C# backend worker built on `UninstallTools`.

## High-Level Structure

```text
PerdangaUninstaller.exe  (Rust / Win32 GUI, UAC requireAdministrator)
   │
   │  stdin / stdout (UTF-8 NDJSON)
   ▼
PerdangaBridge.exe       (.NET 8 / C# console worker, single-file)
   ├── UninstallTools    (app discovery, uninstall execution, junk scan/delete)
   └── StoreAppHelper.exe (Windows Store / UWP app operations)
```

## Components

### 1. Native Frontend (`native-ui/`)
- **Entry & Main Window (`src/main.rs`)**: Pure Win32 API (`windows` crate), DPI-aware (`PerMonitorV2`), dark DWM title bar, category tabs (`Apps`, `Windows`, `Drivers`, `Components`, `All`), live search, sortable `ListView`, context menu.
- **Theme & Custom Drawing (`src/theme.rs`, `src/layout.rs`)**: Fluent Dark palette, owner-drawn buttons/tabs, custom search icon and progress animation.
- **Icons (`src/icons.rs`)**: Extracts/decodes app icons into Win32 `HIMAGELIST` with letter-badge fallbacks when an icon is missing.
- **Uninstall Modal (`src/modal.rs`, `src/regtree.rs`)**: Optional System Restore point creation, uninstaller execution progress, and two-tab leftover review (`Files` list + `Registry` tree view with checkboxes).
- **Bridge Client (`src/bridge.rs`)**: Spawns `PerdangaBridge.exe` hidden (`CREATE_NO_WINDOW`), sends JSON commands over `stdin`, reads streaming `progress`/`result`/`error` events from `stdout`.
- **State & Settings (`src/state.rs`, `src/settings.rs`)**: Persists UI preferences (column widths, etc.) in `%LOCALAPPDATA%\PerdangaUninstaller\settings.json`.

### 2. Backend Worker (`Bulk-Crap-Uninstaller/source/PerdangaBridge/`)
- **`Program.cs`**: NDJSON request/response loop (`stdin`/`stdout`), redirecting `Console.Out` to `stderr` so library logs never corrupt the protocol stream. Includes `--self-test` diagnostics.
- **`BridgeWorker.cs`**: Stateful session holding discovered entries and scanned leftovers; handles commands (`ping`, `shutdown`, `list_apps`, `uninstall_and_wait`, `scan_leftovers`, `delete_leftovers`, `create_restore_point`).
- **`DeepLeftoverScanner.cs`**: Extended filesystem and registry leftover discovery.
- **`UninstallTools` modifications**:
  - `UninstallToolsGlobalConfig.cs`: Stores `InfoCache.xml` in `<app>\Cache\InfoCache.xml` and uses `AppContext.BaseDirectory` fallback for single-file publish.
  - `ApplicationUninstallerFactoryCache.cs`: Ensures the `Cache` directory exists before writing `InfoCache.xml`.
  - `FastSizeGenerator.cs` / `UninstallTools.csproj`: Replaced COM reference with `Type.GetTypeFromProgID("Scripting.FileSystemObject")` for SDK-style `dotnet publish`.

### 3. Build & Installer
- **`build.ps1`**: Publishes `PerdangaBridge.exe` and `StoreAppHelper.exe` (`win-x64`, `--self-contained false`), runs `--self-test` and `cargo test`, builds `native-ui` in release mode, and compiles the Inno Setup installer.
- **`installer/setup.iss`**: Compiles `dist/PerdangaUninstaller_Setup.exe` (EN/RU, admin privileges, installs binaries, `assets/`, `Licenses/`, writable `Cache/` directory, and cleans up processes/files on install & uninstall).
