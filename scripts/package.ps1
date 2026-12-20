# Builds the release EXE, the portable ZIP and (if Inno Setup is installed) PlayForge-Setup.exe.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\package.ps1 [-RequireInstaller]
# The build goes to CARGO_TARGET_DIR when that is set, otherwise to .\target.
# libmpv-2.dll comes from the mpv project's release at the version and SHA-256 pinned in
# scripts\fetch-libmpv.ps1, which this script runs (it downloads only when .\mpv lacks that DLL).
# The same script runs locally and in .github/workflows/release.yml. On GitHub Actions
# (GITHUB_ACTIONS=true) a missing Inno Setup is an error rather than a warning, and the
# version and the paths of the release files are written to GITHUB_OUTPUT
# (`version`, and `assets`: one path per line).
param([switch]$RequireInstaller)
$ErrorActionPreference = "Stop"
$ci = $env:GITHUB_ACTIONS -eq "true"
if ($ci) { $RequireInstaller = $true }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

& (Join-Path $PSScriptRoot "fetch-libmpv.ps1")
$dll = Join-Path $root "mpv\libmpv-2.dll"

# --locked: build exactly what Cargo.lock names (the release must match the lock at the tag).
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$release = Join-Path $target "release"
$exe = Join-Path $release "PlayForge.exe"
if (-not (Test-Path $exe)) { throw "PlayForge.exe not found in $release" }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null

# The build script renders the icon into OUT_DIR; take the newest one for the installer.
$ico = Get-ChildItem (Join-Path $release "build") -Recurse -Filter playforge.ico | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $ico) { throw "playforge.ico not found under $release\build" }

# Portable ZIP: EXE + libmpv + shaders + licences, and the marker that keeps settings beside the EXE.
$stage = Join-Path $dist "portable"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe $stage
Copy-Item $dll $stage
Copy-Item (Join-Path $root "mpv\LICENSE.LGPL.txt") (Join-Path $stage "LICENSE.libmpv.txt")
New-Item -ItemType Directory -Force (Join-Path $stage "shaders") | Out-Null
Copy-Item (Join-Path $root "shaders\*.glsl") (Join-Path $stage "shaders")
Copy-Item LICENSE (Join-Path $stage "LICENSE.txt")
Copy-Item NOTICE (Join-Path $stage "NOTICE.txt")
Set-Content -Path (Join-Path $stage "PlayForge.portable") -Value "Settings are kept in this folder while this file exists." -Encoding utf8
$zip = Join-Path $dist "PlayForge-$version-portable-x64.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
# Write the ZIP with "/" separators (Compress-Archive in Windows PowerShell uses "\",
# which some unzip tools reject).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    Get-ChildItem $stage -Recurse -File | ForEach-Object {
        $name = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $_.FullName, $name, [System.IO.Compression.CompressionLevel]::Optimal)
    }
} finally {
    $archive.Dispose()
}
$distExe = Join-Path $dist "PlayForge.exe"
Copy-Item $exe $distExe -Force

$setup = Join-Path $dist "PlayForge-Setup.exe"
# A Setup.exe left from an earlier run is not part of this build.
Remove-Item $setup -ErrorAction SilentlyContinue
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if ($iscc) {
    & $iscc "/DAppVersion=$version" "/DExeFile=$distExe" "/DIconFile=$($ico.FullName)" "/DMpvDll=$dll" installer\PlayForge.iss
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
    if (-not (Test-Path $setup)) { throw "ISCC did not produce $setup" }
} elseif ($RequireInstaller) {
    throw "Inno Setup 6 not found (choco install innosetup, or winget install JRSoftware.InnoSetup)"
} else {
    Write-Warning "Inno Setup 6 not found: skipping PlayForge-Setup.exe (winget install JRSoftware.InnoSetup)"
}

$plainExe = Join-Path $dist "PlayForge.exe"
$assets = @($setup, $zip, $plainExe) | Where-Object { Test-Path $_ }
if ($ci -and $assets.Count -ne 3) { throw "Expected 3 release files, found: $($assets -join ', ')" }
if ($env:GITHUB_OUTPUT) {
    # Forward slashes: the paths go into YAML inputs and gh arguments.
    $lines = @("version=$version", "assets<<EOF") + ($assets | ForEach-Object { $_ -replace '\\', '/' }) + "EOF"
    # UTF-8 without a BOM (Windows PowerShell's -Encoding utf8 would add one).
    [IO.File]::AppendAllText($env:GITHUB_OUTPUT, ($lines -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
}
$size = (Get-Item $exe).Length / 1MB
Write-Host ("PlayForge.exe {0:N2} MB" -f $size)
Get-ChildItem $dist -File | Format-Table Name, @{n="MB";e={"{0:N2}" -f ($_.Length/1MB)}}
