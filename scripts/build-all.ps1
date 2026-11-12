# Baut x64 und ARM64 in einem Durchlauf. Ausgabe:
#   target\release-x64\...\bundle     target\release-aarch64\...\bundle
# Voraussetzung: rustup target add aarch64-pc-windows-msvc + VS "ARM64 build tools".
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$builds = @(
  @{ Dir = 'release-x64';     Target = 'x86_64-pc-windows-msvc' },
  @{ Dir = 'release-aarch64'; Target = 'aarch64-pc-windows-msvc' }
)
foreach ($b in $builds) {
  $env:CARGO_TARGET_DIR = Join-Path (Get-Location) "target\$($b.Dir)"
  npx tauri build --target $b.Target
  if ($LASTEXITCODE -ne 0) { throw "Build $($b.Target) fehlgeschlagen" }
  Write-Host "OK: $env:CARGO_TARGET_DIR\$($b.Target)\release\bundle"
}
