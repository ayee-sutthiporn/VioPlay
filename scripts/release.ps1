# Releases a new version: sets the number, builds, signs, and uploads to the public releases repository.
#   scripts\release.ps1 0.3.0
# What changed is read from the "## 0.3.0" part of CHANGELOG.md, and the app shows it to whoever is offered the update.
# Installed copies find it there. -NoUpload stops after making the files.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version, [switch]$NoUpload)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$repo = 'ayee-sutthiporn/VioPlay-releases'
$key = Join-Path $env:USERPROFILE '.vioplay\update.key'
if (-not (Test-Path $key)) { throw "the signing key is not at $key (without it installed copies take no updates)" }

$changes = [IO.File]::ReadAllText((Join-Path $root 'CHANGELOG.md'), [Text.Encoding]::UTF8)
$section = [regex]::Match($changes, '(?ms)^## ' + [regex]::Escape($Version) + '[ \t\r]*$(.*?)(?=^## |\z)')
$Notes = $section.Groups[1].Value.Trim().Replace("`r", '')
if (-not $Notes) { throw "write what changed under '## $Version' in CHANGELOG.md first" }

foreach ($file in 'src-tauri\Cargo.toml', 'core\Cargo.toml', 'vlc\Cargo.toml') {
  $path = Join-Path $root $file
  $text = [IO.File]::ReadAllText($path)
  [IO.File]::WriteAllText($path, ([regex]'(?m)^version = ".+?"').Replace($text, "version = `"$Version`"", 1))
}
& (Join-Path $PSScriptRoot 'make-installer.ps1')
$setup = Join-Path $root "target\installer\VioPlay-Setup-$Version.exe"
& (Join-Path $PSScriptRoot 'sign-update.ps1') -Installer $setup -Version $Version -Notes $Notes -Url "https://github.com/$repo/releases/download/v$Version/VioPlay-Setup-$Version.exe"
if ($NoUpload) { return }

$body = "$Notes`n`n" + [IO.File]::ReadAllText((Join-Path $root 'installer\release-notes.md'), [Text.Encoding]::UTF8)
$notesFile = Join-Path $root 'target\installer\notes.md'
[IO.File]::WriteAllText($notesFile, $body)
gh release create "v$Version" $setup (Join-Path $root 'target\installer\latest.json') --repo $repo --title "VioPlay $Version" --notes-file $notesFile
if ($LASTEXITCODE) { throw 'the upload failed' }
"released $Version - commit the version change"
