# Compacks installer for Windows: irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex
$ErrorActionPreference = "Stop"
$t = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$dir = Join-Path $HOME ".compacks\bin"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$zip = Join-Path $env:TEMP "compacks.zip"
Invoke-WebRequest "https://github.com/abdvlrqhman/compacks/releases/latest/download/compacks-$t.zip" -OutFile $zip
Expand-Archive $zip -DestinationPath $dir -Force
$path = [Environment]::GetEnvironmentVariable("Path", "User")
if ($path -notlike "*$dir*") { [Environment]::SetEnvironmentVariable("Path", "$dir;$path", "User") }
# New terminals get the user PATH; this one needs it too.
if ($env:Path -notlike "*$dir*") { $env:Path = "$dir;$env:Path" }
& (Join-Path $dir "compacks.exe") init
