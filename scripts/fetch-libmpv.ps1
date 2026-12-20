# Downloads libmpv-2.dll from the mpv project's own release on GitHub
# (https://github.com/mpv-player/mpv/releases, the LGPL build: -Dgpl=false, FFmpeg
# without GPL parts) into .\mpv. The version and the SHA-256 of the archive and of
# the DLL are pinned below: a download that does not match is refused.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1 [-Force]
# Does nothing when .\mpv\libmpv-2.dll already is the pinned DLL; -Force downloads it again.
# A different libmpv-2.dll in .\mpv (for example an older build) is replaced.
param([switch]$Force)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

# To move to a newer mpv release: change these three values (the archive's digest is shown
# on the release page, or: gh api repos/mpv-player/mpv/releases/tags/<tag> --jq '.assets[]|[.name,.digest]'),
# then update NOTICE and the README ("libmpv").
$tag = "v0.42.0"
$archiveSha256 = "8e5f77430efc53ef175804ba6618527e3af0448a0dcabf04d3cc72659d1a6fce"
$dllSha256 = "94fb87247732c59915cd59808bc582e843a71c22214b7b6c1e5563aa8149cef4"

$name = "libmpv-$tag-x86_64-w64-mingw32-lgpl.zip"
$url = "https://github.com/mpv-player/mpv/releases/download/$tag/$name"
$dest = Join-Path $root "mpv"
$dll = Join-Path $dest "libmpv-2.dll"

if (-not $Force -and (Test-Path $dll) -and (Get-FileHash $dll -Algorithm SHA256).Hash -eq $dllSha256) {
    Write-Host "libmpv $tag already in $dest"
    return
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("libmpv-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    $zip = Join-Path $tmp $name
    Write-Host "Downloading $url"
    $ProgressPreference = "SilentlyContinue"   # Windows PowerShell's progress bar makes big downloads very slow
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash
    if ($got -ne $archiveSha256) { throw "SHA-256 of $name is $got, expected $archiveSha256" }
    $unz = Join-Path $tmp "unz"
    Expand-Archive -Path $zip -DestinationPath $unz
    $got = (Get-FileHash (Join-Path $unz "libmpv-2.dll") -Algorithm SHA256).Hash
    if ($got -ne $dllSha256) { throw "SHA-256 of libmpv-2.dll is $got, expected $dllSha256" }
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $unz "libmpv-2.dll") $dest -Force
    Copy-Item (Join-Path $unz "LICENSE.LGPL") (Join-Path $dest "LICENSE.LGPL.txt") -Force
    Set-Content -Path (Join-Path $dest "SOURCE.txt") -Encoding ascii -Value @(
        "libmpv-2.dll from $url",
        "archive SHA-256: $archiveSha256",
        "libmpv-2.dll SHA-256: $dllSha256"
    )
    Write-Host "libmpv $tag ready in $dest"
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
