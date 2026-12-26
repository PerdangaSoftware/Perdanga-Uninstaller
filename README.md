<div align="center">
  <img src="assets/logo/perdanga_uninstaller.png" alt="Perdanga Uninstaller Logo" width="128">
  <h1>Perdanga Uninstaller</h1>
  <p><i>A clean, native Windows uninstaller.</i></p>
</div>

<div align="center">
  <a href="assets/screenshots/PerdangaUninstaller.png">
    <img src="assets/screenshots/PerdangaUninstaller.png" alt="Perdanga Uninstaller Interface" width="100%">
  </a>
</div>

## Features

- **Native Win32 UI:** Dark interface, live search, category tabs (`Apps`, `Windows`, `Drivers`, `Components`).
- **Uninstall:** Batch removal with process-tree waiting and optional System Restore point creation.
- **Leftovers:** Registry and file cleanup after uninstall.

## Build from Source

Requires Rust toolchain, .NET 8 SDK, and Inno Setup 6 (optional).

```powershell
.\build.ps1              # build binaries, run tests, and create installer
.\build.ps1 -SkipInstaller
```

## Architecture

See [arch.md](arch.md) for the application architecture and build layout.

## License

Original code: **MIT** (`LICENSE`). Upstream-based components: **Apache-2.0** (`THIRD-PARTY-LICENSES.txt`).

<p align="center"><i>Built on <a href="https://github.com/Klocman/Bulk-Crap-Uninstaller">Bulk-Crap-Uninstaller</a>.</i></p>
