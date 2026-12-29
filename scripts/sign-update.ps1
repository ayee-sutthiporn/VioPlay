# Signs an installer and writes latest.json beside it: what installed copies read to learn of a new version.
param([Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Version, [Parameter(Mandatory)][string]$Url,
      [string]$Notes = '')
$ErrorActionPreference = 'Stop'
$key = Join-Path $env:USERPROFILE '.vioplay\update.key'
Remove-Item "$Installer.sig" -ErrorAction SilentlyContinue
# the key has no password; it is kept outside the project
npx -y '@tauri-apps/cli@2' signer sign -f $key -p '""' $Installer | Out-Null
if (-not (Test-Path "$Installer.sig")) { throw 'the installer was not signed' }
$latest = @{
  version = $Version; notes = $Notes; pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
  platforms = @{ 'windows-x86_64' = @{ signature = (Get-Content "$Installer.sig" -Raw).Trim(); url = $Url } }
}
[IO.File]::WriteAllText((Join-Path (Split-Path $Installer) 'latest.json'), ($latest | ConvertTo-Json -Depth 5))
