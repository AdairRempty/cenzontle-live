# Makes the package for the Microsoft Store, which signs it: Windows does not warn about what comes from there.
#
#   windows/package.ps1 cenzontle-live.exe cenzontle-live.msix [-Test]
#
# The Store says who publishes it in Partner Center > Product identity. None of that is secret. On GitHub it goes in the
# repository's variables STORE_NAME, STORE_PUBLISHER and STORE_PUBLISHER_NAME; without them, the package is only for trying.
# -Test installs a copy signed with a throwaway certificate, opens it and removes it. Only for GitHub's machines.
param([Parameter(Mandatory)][string]$Program, [Parameter(Mandatory)][string]$Package, [switch]$Test)
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true

function Get-Value($name, $otherwise) {
    $value = [Environment]::GetEnvironmentVariable($name)
    if ($value) { $value } else { $otherwise }
}
$publisher = Get-Value STORE_PUBLISHER "CN=Cenzontle Live test"
$version = (Select-String -Path "$PSScriptRoot/../Cargo.toml" -Pattern '^version = "([\d.]+)').Matches[0].Groups[1].Value
# The Store keeps the fourth number for itself, and does not accept a version that starts with 0.
if ($version.StartsWith("0.")) { Write-Host "Version ${version}: the Store takes it from 1.0 on." }

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/10.*/x64/makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw "The Windows SDK is missing." }
$folder = Join-Path ([IO.Path]::GetTempPath()) "cenzontle-msix-$([guid]::NewGuid())"
New-Item -ItemType Directory $folder | Out-Null
try {
    Copy-Item $Program "$folder/cenzontle-live.exe"
    Copy-Item "$PSScriptRoot/icons/*.png", "$PSScriptRoot/../LICENSE", "$PSScriptRoot/../THIRD-PARTY-LICENSES.txt" $folder
    $manifest = Get-Content -Raw "$PSScriptRoot/AppxManifest.xml"
    $values = @{ NAME = Get-Value STORE_NAME "CenzontleLive.Test"; PUBLISHER = $publisher; PUBLISHER_NAME = Get-Value STORE_PUBLISHER_NAME "AdairRempty"; VERSION = "$version.0" }
    foreach ($key in $values.Keys) { $manifest = $manifest.Replace("@$key@", [Security.SecurityElement]::Escape($values[$key])) }
    Set-Content "$folder/AppxManifest.xml" $manifest -Encoding utf8
    # The index with which Windows finds the icon of each size. All in one package: divided by size, the Store would need several.
    $index = "$folder.xml"
    & "$($sdk.DirectoryName)/makepri.exe" createconfig /cf $index /dq en-US /o | Out-Null
    $settings = [xml](Get-Content -Raw $index)
    $divided = $settings.SelectSingleNode("//packaging")
    if ($divided) { $divided.ParentNode.RemoveChild($divided) | Out-Null }
    $settings.Save($index)
    & "$($sdk.DirectoryName)/makepri.exe" new /pr $folder /cf $index /mn "$folder/AppxManifest.xml" /of "$folder/resources.pri" /o | Select-Object -Last 3
    & $sdk.FullName pack /o /d $folder /p $Package | Select-Object -Last 3
} finally {
    Remove-Item -Recurse -Force $folder, "$folder.xml" -ErrorAction SilentlyContinue
}
if (-not $Test) { return }

$signed = & "$PSScriptRoot/sign-for-testing.ps1" $Package
Add-AppxPackage -Path $signed
$installed = Get-AppxPackage -Name (Get-Value STORE_NAME "CenzontleLive.Test")
Start-Process "shell:AppsFolder/$($installed.PackageFamilyName)!App".Replace("/", "\")
$answer = $null
foreach ($i in 1..40) {
    try { $answer = Invoke-RestMethod http://127.0.0.1:8765/api -TimeoutSec 2; break } catch { Start-Sleep -Milliseconds 500 }
}
$from = (Get-Process cenzontle-live -ErrorAction SilentlyContinue).Path
Write-Host "Installed: $($installed.PackageFullName). Answers: $($answer.program) $($answer.version). Runs from: $from"
if (-not $answer -or $from -notlike "*WindowsApps*") { throw "the installed package did not open" }
& "$env:LOCALAPPDATA/Microsoft/WindowsApps/cenzontle-live.exe" --command quit | Out-Host
foreach ($i in 1..20) { if (Get-Process cenzontle-live -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 500 } else { break } }
if (Get-Process cenzontle-live -ErrorAction SilentlyContinue) { throw "it did not close" }
Remove-AppxPackage -Package $installed.PackageFullName
Remove-Item $signed
Write-Host "ok: the package installs, opens, takes orders and goes away"
