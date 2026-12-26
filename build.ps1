param(
    [switch]$SkipTests,
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$outDir = Join-Path $root "release"

New-Item -ItemType Directory -Path $outDir -Force | Out-Null

Write-Host "[1/5] Publishing PerdangaBridge..."
dotnet publish (Join-Path $root "Bulk-Crap-Uninstaller\source\PerdangaBridge\PerdangaBridge.csproj") `
    -c Release -r win-x64 --self-contained false -o $outDir
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/5] Publishing StoreAppHelper..."
dotnet publish (Join-Path $root "Bulk-Crap-Uninstaller\source\StoreAppHelper\StoreAppHelper.csproj") `
    -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -o $outDir
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (-not $SkipTests) {
    Write-Host "[3/5] Running PerdangaBridge self-tests..."
    & (Join-Path $outDir "PerdangaBridge.exe") --self-test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[4/5] Running native-ui tests..."
    cargo test --manifest-path (Join-Path $root "native-ui\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "[5/5] Building native-ui (release)..."
cargo build --release --manifest-path (Join-Path $root "native-ui\Cargo.toml")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Copy-Item (Join-Path $root "native-ui\target\release\perdanga-uninstaller-native.exe") `
    (Join-Path $outDir "PerdangaUninstaller.exe") -Force

if (-not $SkipInstaller) {
    Write-Host "[6/6] Building Inno Setup installer..."
    $isccCandidates = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    )
    $iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) {
        Write-Error "Inno Setup 6 (ISCC.exe) not found."
        exit 1
    }
    & $iscc (Join-Path $root "installer\setup.iss")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "Build completed: $outDir"
