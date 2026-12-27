$source = Join-Path $PSScriptRoot '..\..\MyPlayer\src\MyPlayer.App\bin\Debug\net10.0-windows\libvlc\win-x64'
$target = Join-Path $PSScriptRoot '..\vendor\libvlc'
if (-not (Test-Path (Join-Path $source 'libvlc.dll'))) { throw "libVLC not found. Build MyPlayer first: $source" }
New-Item -ItemType Directory -Force $target | Out-Null
Copy-Item (Join-Path $source '*') $target -Recurse -Force
