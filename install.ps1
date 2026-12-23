# Compacks installer for Windows: irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex
$ErrorActionPreference = "Stop"
$t = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$dir = Join-Path $HOME ".compacks\bin"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$zip = Join-Path $env:TEMP "compacks.zip"
$url = "https://github.com/abdvlrqhman/compacks/releases/latest/download/compacks-$t"
Invoke-WebRequest "$url.zip" -OutFile $zip -UseBasicParsing
$sum = Join-Path $env:TEMP "compacks.sha256"
Invoke-WebRequest "$url.sha256" -OutFile $sum -UseBasicParsing
$want = ((Get-Content $sum -Raw).Trim() -split "\s+")[0]
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $want) { throw "compacks: checksum mismatch, nothing installed" }
$new = Join-Path $env:TEMP "compacks-new"
Remove-Item $new -Recurse -Force -ErrorAction SilentlyContinue
Expand-Archive $zip -DestinationPath $new -Force
# An agent's MCP server may be running compacks.exe: Windows won't overwrite a running program, but it will rename it.
$exe = Join-Path $dir "compacks.exe"
Get-ChildItem $dir -Filter "compacks.old*.exe" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
if (Test-Path $exe) { Move-Item $exe (Join-Path $dir ("compacks.old-" + [DateTime]::Now.Ticks + ".exe")) -Force }
Move-Item (Join-Path $new "compacks.exe") $exe -Force
Remove-Item $new -Recurse -Force -ErrorAction SilentlyContinue
# The binary puts its folder on the user PATH for new terminals (keeping the registry value's REG_EXPAND_SZ type);
# this window needs it too.
& $exe path
if ($env:Path -notlike "*$dir*") { $env:Path = "$dir;$env:Path" }
if ($env:COMPACKS_NO_INIT -ne "1") { & $exe init }
