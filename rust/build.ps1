param(
    [string]$Version = "1.1.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

function Test-Cargo {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { return $false }
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $null = & cargo --version 2>&1
    $ok = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = $prev
    return $ok
}

if (-not (Test-Cargo)) {
    if (Test-Path "D:\Tools\rust\rustup\settings.toml") {
        $env:CARGO_HOME = "D:\Tools\rust\cargo"
        $env:RUSTUP_HOME = "D:\Tools\rust\rustup"
        $env:Path = "D:\Tools\rust\cargo\bin;D:\Tools\mingw\mingw64\bin;$env:Path"
    }
}
if (-not (Test-Cargo)) {
    throw "cargo not found. Install rustup (https://rustup.rs) or add cargo to PATH."
}

$ErrorActionPreference = "Continue"
cargo build --release
$code = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($code -ne 0) { throw "cargo build failed" }

$out = Join-Path $root "dist\QuestMirror"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Path $out | Out-Null

Copy-Item (Join-Path $root "target\release\QuestMirror.exe") (Join-Path $out "QuestMirror.exe")
Copy-Item (Join-Path $root "LICENSE") (Join-Path $out "LICENSE.txt")
Copy-Item (Join-Path $root "runtime") (Join-Path $out "runtime") -Recurse

$zip = Join-Path $root "dist\QuestMirror-v$Version-win-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $out "*") -DestinationPath $zip -CompressionLevel Optimal

$size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "Portable package: $zip ($size MB)"
