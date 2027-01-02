# Builds target\installer\pixel-pet.exe and latest.yml from the version in Cargo.toml.
#
# Publishing a release (latest.yml is what brings Electron installs across; the native updater reads the tag):
#   gh release create v<version> target\installer\pixel-pet.exe target\installer\latest.yml --latest --title "v<version>"
$ErrorActionPreference = 'Stop'
$native = Split-Path $PSScriptRoot -Parent
$icon = Join-Path (Split-Path $native -Parent) 'build\icon.ico'

$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
  # A copy that electron-builder downloaded earlier works too.
  $makensis = Get-ChildItem "$env:LOCALAPPDATA\electron-builder\Cache" -Filter makensis.exe -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.Directory.Name -ne 'Bin' } | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $makensis) { throw 'makensis not found. Install NSIS 3.' }

cargo build --release --manifest-path (Join-Path $native 'Cargo.toml')
if ($LASTEXITCODE) { throw 'cargo build failed' }

$version = (Select-String -Path (Join-Path $native 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$out = Join-Path $native 'target\installer'
New-Item -ItemType Directory -Force $out | Out-Null
$setup = Join-Path $out 'pixel-pet.exe'
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $native 'target' }
$exe = Join-Path $targetDir 'release\pixel-pet-native.exe'
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DSOURCE=$exe" "/DICON=$icon" "/DOUTPUT=$setup" (Join-Path $PSScriptRoot 'pixel-pet.nsi')
if ($LASTEXITCODE) { throw 'makensis failed' }
# electron-updater, still running in installed Electron copies, checks the download against this.
$hash = [Convert]::ToBase64String([Security.Cryptography.SHA512]::HashData([IO.File]::ReadAllBytes($setup)))
$size = (Get-Item $setup).Length
$date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
@(
  "version: $version", 'files:', '  - url: pixel-pet.exe', "    sha512: $hash", "    size: $size",
  'path: pixel-pet.exe', "sha512: $hash", "releaseDate: '$date'"
) -join "`n" | Set-Content (Join-Path $out 'latest.yml') -NoNewline

Get-Item $setup | ForEach-Object { '{0} ({1:N0} KB), version {2}' -f $_.FullName, ($_.Length / 1KB), $version }
