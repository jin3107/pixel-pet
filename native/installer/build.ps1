# Builds target\installer\pixel-pet-native-setup.exe from the version in Cargo.toml.
#
# Publishing a release (the updater only looks at tags named native-v<version>; --latest=false keeps the Electron
# updater and the README download link on the Electron releases):
#   gh release create native-v<version> target\installer\pixel-pet-native-setup.exe --latest=false --title "Native <version>"
$ErrorActionPreference = 'Stop'
$native = Split-Path $PSScriptRoot -Parent
$icon = Join-Path (Split-Path $native -Parent) 'build\icon.ico'

$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
  # electron-builder downloads NSIS for the Electron installer; reuse that copy.
  $makensis = Get-ChildItem "$env:LOCALAPPDATA\electron-builder\Cache" -Filter makensis.exe -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.Directory.Name -ne 'Bin' } | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $makensis) { throw 'makensis not found. Install NSIS 3, or run "npm run dist" once in the repo root.' }

cargo build --release --manifest-path (Join-Path $native 'Cargo.toml')
if ($LASTEXITCODE) { throw 'cargo build failed' }

$version = (Select-String -Path (Join-Path $native 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$out = Join-Path $native 'target\installer'
New-Item -ItemType Directory -Force $out | Out-Null
$setup = Join-Path $out 'pixel-pet-native-setup.exe'
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DSOURCE=$native\target\release\pixel-pet-native.exe" "/DICON=$icon" "/DOUTPUT=$setup" (Join-Path $PSScriptRoot 'pixel-pet.nsi')
if ($LASTEXITCODE) { throw 'makensis failed' }
Get-Item $setup | ForEach-Object { '{0} ({1:N0} KB), version {2}' -f $_.FullName, ($_.Length / 1KB), $version }
