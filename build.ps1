param(
    [string]$Version = "1.1.1"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$out = Join-Path $root "dist\QuestMirror"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }

dotnet publish -c Release -r win-x64 --self-contained true `
    -p:PublishSingleFile=false `
    -p:Version=$Version `
    -p:AssemblyVersion="$Version.0" `
    -p:FileVersion="$Version.0" `
    -o $out
if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed" }

$sourceRuntime = [IO.Path]::GetFullPath((Join-Path $root 'runtime'))
$targetRuntime = [IO.Path]::GetFullPath((Join-Path $out 'runtime'))
$sourceAdb = [IO.Path]::Combine($sourceRuntime, 'scrcpy', 'adb.exe')
if (-not [IO.File]::Exists($sourceAdb)) {
    throw "runtime\scrcpy\adb.exe not found. Restore the release runtime before packaging."
}
$targetAdbs = @([IO.Path]::Combine($targetRuntime, 'adb.exe'), [IO.Path]::Combine($targetRuntime, 'scrcpy', 'adb.exe'))
foreach ($file in [IO.Directory]::EnumerateFiles($sourceRuntime, '*', [IO.SearchOption]::AllDirectories)) {
    $relative = $file.Substring($sourceRuntime.TrimEnd([IO.Path]::DirectorySeparatorChar).Length).TrimStart([IO.Path]::DirectorySeparatorChar)
    $target = [IO.Path]::GetFullPath((Join-Path $targetRuntime $relative))
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
    [IO.File]::Copy($file, $target, $true)
}
if (-not ($targetAdbs | Where-Object { [IO.File]::Exists($_) } | Select-Object -First 1)) {
    throw "The portable ADB runtime is missing after packaging at $targetRuntime"
}
Copy-Item -LiteralPath (Join-Path $root "README.zh-CN.md") -Destination (Join-Path $out "README.md")

$zip = Join-Path $root "dist\QuestMirror-csharp-v$Version-win-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $out "*") -DestinationPath $zip -CompressionLevel Optimal
Write-Output "Portable package: $zip"
