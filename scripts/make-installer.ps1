# Builds target\installer\VioPlay-Setup-<version>.exe: the app, libVLC, ffmpeg and whisper-cli. Not the whisper model.
# -App and -Config are for trying an update out under another name. Needs NSIS (winget install NSIS.NSIS), ffmpeg on PATH, vendor\libvlc and vendor\whisper (the fetch scripts).
param([string]$App = 'VioPlay', [string]$Config = '', [string]$Target = '')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $Target) { $Target = Join-Path $root 'target' }
$out = Join-Path $Target 'installer'
$stage = Join-Path $out 'stage'
$makensis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
if (-not (Test-Path $makensis)) { throw 'NSIS is not installed' }

Push-Location (Join-Path $root 'ui')
npm run build
if ($LASTEXITCODE) { throw 'the pages did not build' }
Pop-Location
Push-Location $root
$env:CARGO_TARGET_DIR = $Target
$env:TAURI_CONFIG = $Config
cargo build --release
if ($LASTEXITCODE) { throw 'the app did not build' }
Remove-Item Env:\CARGO_TARGET_DIR, Env:\TAURI_CONFIG -ErrorAction SilentlyContinue
Pop-Location

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
$release = Join-Path $Target 'release'
Copy-Item (Join-Path $release 'vioplay.exe'), (Join-Path $release 'WebView2Loader.dll') $stage
Copy-Item (Join-Path $root 'vendor\libvlc') (Join-Path $stage 'libvlc') -Recurse
Copy-Item (Join-Path $root 'vendor\whisper\build\bin\whisper-cli.exe') $stage
Copy-Item (Get-Command ffmpeg.exe).Source, (Get-Command ffprobe.exe).Source $stage

# the uninstaller takes away exactly these, files first, then the folders from the deepest up
$items = Get-ChildItem $stage -Recurse
$lines = @($items | Where-Object { -not $_.PSIsContainer } | ForEach-Object { 'Delete "$INSTDIR' + $_.FullName.Substring($stage.Length) + '"' })
$lines += @($items | Where-Object { $_.PSIsContainer } | Sort-Object { $_.FullName.Length } -Descending | ForEach-Object { 'RMDir "$INSTDIR' + $_.FullName.Substring($stage.Length) + '"' })
$remove = Join-Path $out 'remove.nsh'
Set-Content $remove $lines -Encoding utf8

$version = (Select-String -Path (Join-Path $root 'src-tauri\Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$setup = Join-Path $out "$App-Setup-$version.exe"
$size = [int](($items | Measure-Object Length -Sum).Sum / 1KB)
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DAPP=$App" "/DSTAGE=$stage" "/DREMOVE=$remove" "/DSIZE_KB=$size" "/DOUT=$setup" "/DICON=$(Join-Path $root 'src-tauri\icons\icon.ico')" (Join-Path $root 'installer\vioplay.nsi')
if ($LASTEXITCODE) { throw 'makensis failed' }
Get-Item $setup | ForEach-Object { "$($_.FullName) $([math]::Round($_.Length / 1MB)) MB" }
