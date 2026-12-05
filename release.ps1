<#
.SYNOPSIS
  Build a release of chalarmo, package it as a versioned zip, and (by default)
  publish it as a GitHub release.

.DESCRIPTION
  Steps:
    1. Read the version from Cargo.toml.
    2. Build target/release/chalarmo.exe with the `speech` feature, inside the
       MSVC dev environment (discovered via vswhere) with CMake, libclang, and
       PRISM_SDK_DIR set.
    3. Stage dist/chalarmo-v<version>/ with the exe, a libs/ folder of the PRISM
       DLLs, and a docs/ folder (README, LICENSE, CHANGELOG).
    4. Zip it to dist/chalarmo-v<version>.zip.
    5. Unless -NoUpload: create the GitHub release v<version> and upload the zip
       (uses `gh`; notes come from docs/CHANGELOG.md).

.PARAMETER NoUpload
  Build and zip only; do not create/upload a GitHub release.

.EXAMPLE
  .\release.ps1              # build, zip, and publish
  .\release.ps1 -NoUpload    # build and zip only
#>
param([switch]$NoUpload)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
Set-Location $root

# --- 1. Version from Cargo.toml --------------------------------------------
$cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($cargo -notmatch '(?m)^\s*version\s*=\s*"([^"]+)"') {
    throw "Could not find version in Cargo.toml"
}
$version = $Matches[1]
$tag = "v$version"
Write-Host "chalarmo release $tag" -ForegroundColor Cyan

# --- 2. Discover the toolchain and build -----------------------------------
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw "vswhere not found; install Visual Studio Build Tools." }
$vs = & $vswhere -latest -products * -property installationPath
if (-not $vs) { throw "No Visual Studio / Build Tools installation found." }

$vcvars = Join-Path $vs "VC\Auxiliary\Build\vcvars64.bat"
$cmakeBin = Join-Path $vs "Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin"
$libclang = Join-Path $vs "VC\Tools\Llvm\x64\bin"
$prismSdk = Join-Path $root "vendor\prism\dynamic\release"
if (-not (Test-Path (Join-Path $prismSdk "lib\prism.lib"))) {
    throw "PRISM SDK not found at $prismSdk. Download prism-windows-x64.zip and extract it to vendor\prism."
}

Write-Host "Building release (this compiles wxWidgets on a clean build)..." -ForegroundColor Cyan
$bat = @"
@echo off
call "$vcvars" >nul 2>&1
set "LIBCLANG_PATH=$libclang"
set "PATH=%PATH%;$cmakeBin"
set "PRISM_SDK_DIR=$prismSdk"
cd /d "$root"
cargo build --release --features speech
"@
$tmp = Join-Path $env:TEMP "chalarmo_release_$PID.bat"
Set-Content -Path $tmp -Value $bat -Encoding ascii
# cargo writes progress to stderr; don't let that abort us under -Stop. Check
# the real exit code instead.
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
try {
    & cmd /c $tmp
    $code = $LASTEXITCODE
} finally {
    $ErrorActionPreference = $prevEap
    Remove-Item $tmp -ErrorAction SilentlyContinue
}
if ($code -ne 0) { throw "cargo build failed ($code)" }

# --- 3. Stage --------------------------------------------------------------
$dist = Join-Path $root "dist"
$stage = Join-Path $dist "chalarmo-$tag"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage "libs") | Out-Null
New-Item -ItemType Directory -Force (Join-Path $stage "docs") | Out-Null

Copy-Item (Join-Path $root "target\release\chalarmo.exe") $stage -Force
Copy-Item (Join-Path $prismSdk "bin\*.dll") (Join-Path $stage "libs") -Force
# Ship the docs/ text files (readme.txt, changelog.txt) plus the license.
Copy-Item (Join-Path $root "docs\*") (Join-Path $stage "docs") -Force
Copy-Item (Join-Path $root "LICENSE") (Join-Path $stage "docs") -Force

Write-Host "Staged:" -ForegroundColor Cyan
Get-ChildItem $stage -Recurse -File | ForEach-Object { "  " + $_.FullName.Replace("$stage\", "") }

# --- 4. Zip ----------------------------------------------------------------
$zip = Join-Path $dist "chalarmo-$tag.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$stage\*" -DestinationPath $zip
Write-Host "Zipped -> $zip" -ForegroundColor Green

# --- 5. Upload -------------------------------------------------------------
if ($NoUpload) { Write-Host "-NoUpload: skipping GitHub release." -ForegroundColor Yellow; return }

$notes = Join-Path $root "docs\changelog.txt"
Write-Host "Publishing GitHub release $tag ..." -ForegroundColor Cyan
# gh writes progress/notices to stderr; don't let that abort under -Stop, so the
# "already exists" fallback below can run. Check exit codes explicitly.
$ErrorActionPreference = "Continue"
if (Test-Path $notes) {
    & gh release create $tag $zip --title "chalarmo $tag" --notes-file $notes
} else {
    & gh release create $tag $zip --title "chalarmo $tag" --generate-notes
}
if ($LASTEXITCODE -ne 0) {
    Write-Host "Release $tag already exists; updating its asset and notes..." -ForegroundColor Yellow
    & gh release upload $tag $zip --clobber
    if ($LASTEXITCODE -ne 0) { throw "gh release upload failed" }
    if (Test-Path $notes) { & gh release edit $tag --notes-file $notes | Out-Null }
}
Write-Host "Done." -ForegroundColor Green
