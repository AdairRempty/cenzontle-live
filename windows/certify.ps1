# Passes the package through the Windows App Certification Kit, the same one the Microsoft Store uses.
#
#   windows/certify.ps1 cenzontle-live.msix report.xml
#
# A required test that fails is an error; an optional one, a warning. Only for GitHub's machines: see sign-for-testing.ps1.
param([Parameter(Mandatory)][string]$Package, [Parameter(Mandatory)][string]$Report)
$ErrorActionPreference = "Stop"

$kit = "${env:ProgramFiles(x86)}/Windows Kits/10/App Certification Kit/appcert.exe"
if (-not (Test-Path $kit)) { throw "The Windows App Certification Kit is missing." }
$signed = (Resolve-Path (& "$PSScriptRoot/sign-for-testing.ps1" $Package)).Path
$Report = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Report)
& $kit reset | Out-Null
& $kit test -appxpackagepath $signed -reportoutputpath $Report | Out-Host
Write-Host "The kit ended with $LASTEXITCODE"
Remove-Item $signed
if (-not (Test-Path $Report)) { throw "The kit left no report." }

$tests = ([xml](Get-Content -Raw $Report)).SelectNodes("//TEST")
if ($tests.Count -eq 0) { throw "The report has no tests." }
$failed = 0
foreach ($test in $tests) {
    $result = $test.SelectSingleNode("RESULT").InnerText.Trim()
    $optional = $test.OPTIONAL -eq "TRUE"
    Write-Host "$result$(if ($optional) { ' (optional)' }): $($test.NAME)"
    if ($result -in "PASS", "NOT_APPLICABLE", "NOT APPLICABLE") { continue }
    $why = @($test.SelectNodes("MESSAGES/MESSAGE") | ForEach-Object { $_.TEXT }) -join " / "
    $required = $result -eq "FAIL" -and -not $optional
    if ($required) { $failed++ }
    Write-Host "::$(if ($required) { 'error' } else { 'warning' }) title=Certification kit, $($test.NAME)::${result}: $why"
}
if ($failed) { throw "$failed required tests of the certification kit failed" }
Write-Host "ok: $($tests.Count) tests of the certification kit, and none of the required ones failed"
