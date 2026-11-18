# Baut x64 und/oder ARM64 (-Only x64|arm64, Standard: beide). Ergebnis je Architektur direkt in
#   target\release-x64 bzw. target\release-aarch64:
#   PulseRequest_<Version>_<arch>.exe (portabel) und PulseRequest_<Version>_<arch>-setup.exe (Installer)
param([ValidateSet('all','x64','arm64')][string]$Only = 'all')
# Voraussetzung: rustup target add aarch64-pc-windows-msvc + VS "ARM64 build tools".
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$builds = @(
  @{ Dir = 'release-x64';     Target = 'x86_64-pc-windows-msvc';  Arch = 'x64';   Key = 'x64' },
  @{ Dir = 'release-aarch64'; Target = 'aarch64-pc-windows-msvc'; Arch = 'arm64'; Key = 'arm64' }
) | Where-Object { $Only -eq 'all' -or $Only -eq $_.Key }
$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
# rquickjs/ring brauchen clang fuer ARM64 (cc-rs). Suche: PATH, Visual Studio (Llvm), LLVM-Installer.
# bindgen (rquickjs auf ARM64) braucht libclang.dll
function Set-LibClang($dir) {
  if (-not $env:LIBCLANG_PATH -and (Test-Path "$dir\libclang.dll")) { $env:LIBCLANG_PATH = $dir }
}
function Find-Clang {
  $c = Get-Command clang -ErrorAction SilentlyContinue
  if ($c) { Set-LibClang (Split-Path $c.Source); return }
  $dirs = @("$env:ProgramFiles\LLVM\bin")
  $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  if (Test-Path $vswhere) {
    $vs = & $vswhere -latest -products * -property installationPath
    if ($vs) { $dirs += "$vs\VC\Tools\Llvm\x64\bin", "$vs\VC\Tools\Llvm\ARM64\bin" }
  }
  foreach ($d in $dirs) {
    if (Test-Path "$d\clang.exe") { $env:PATH = "$d;$env:PATH"; Set-LibClang $d; Write-Host "clang gefunden: $d"; return }
  }
  throw 'clang nicht gefunden (fuer ARM64 noetig). Installieren: winget install LLVM.LLVM  (danach neues Terminal) oder in Visual Studio "C++ Clang-Tools fuer Windows" aktivieren.'
}
if ($builds | Where-Object { $_.Key -eq "arm64" }) { Find-Clang }

foreach ($b in $builds) {
  $env:CARGO_TARGET_DIR = Join-Path (Get-Location) "target\$($b.Dir)"
  npx tauri build --target $b.Target
  if ($LASTEXITCODE -ne 0) { throw "Build $($b.Target) fehlgeschlagen" }
  $out = $env:CARGO_TARGET_DIR
  $rel = "$out\$($b.Target)\release"
  Copy-Item "$rel\pulse-request.exe" "$out\PulseRequest_$($version)_$($b.Arch).exe" -Force
  Copy-Item "$rel\bundle\nsis\*-setup.exe" $out -Force
  Write-Host "OK: $out"
}
