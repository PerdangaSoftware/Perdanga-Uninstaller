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

- **Native Win32 UI:** Dark interface, live search, category tabs.
- **Uninstall:** Batch removal with process-tree waiting.
- **Leftovers:** Registry and file cleanup after uninstall.

## PerdangaBridge.exe

A hidden background helper built as a single-file .NET 8 / C# console app on top of `UninstallTools`. The Rust UI sends it JSON commands via stdin; it lists installed apps, runs their uninstallers, waits for them, and cleans up leftovers, streaming progress back to stdout. Requires the .NET 8 Desktop runtime.

## License

Original code: **MIT** (`LICENSE`). Upstream-based components: **Apache-2.0** (`THIRD-PARTY-LICENSES.txt`).

<p align="center"><i>Built on <a href="https://github.com/Klocman/Bulk-Crap-Uninstaller">Bulk-Crap-Uninstaller</a>.</i></p>
