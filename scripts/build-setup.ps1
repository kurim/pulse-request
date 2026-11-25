# Baut die App (ohne Bundler) und danach den Installer (installer/), der die App als Payload einbettet.
# Ergebnis: <target-dir>\<Target>\release\pulse-request.exe und ...\pulse-setup.exe
param([Parameter(Mandatory)][string]$Target)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$tgt = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path (Get-Location) 'target' }
npx tauri build --no-bundle --target $Target
if ($LASTEXITCODE -ne 0) { throw "App-Build $Target fehlgeschlagen" }
$env:PULSE_PAYLOAD = "$tgt\$Target\release\pulse-request.exe"
try {
  cargo build --release -p pulse-setup --target $Target
  if ($LASTEXITCODE -ne 0) { throw "Setup-Build $Target fehlgeschlagen" }
} finally { Remove-Item Env:PULSE_PAYLOAD -ErrorAction SilentlyContinue }
