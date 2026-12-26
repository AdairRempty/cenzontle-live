# Leaves next to the package a copy signed with a throwaway certificate, which this machine starts to trust, and says where.
# Only for GitHub's machines: on yours it would leave that trust behind.
param([Parameter(Mandatory)][string]$Package)
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true

$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Package))
try {
    $reader = [IO.StreamReader]::new($zip.GetEntry("AppxManifest.xml").Open())
    $publisher = ([xml]$reader.ReadToEnd()).Package.Identity.Publisher
} finally {
    $zip.Dispose()
}
$signed = "$Package.test.msix"
Copy-Item $Package $signed
$certificate = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature -CertStoreLocation Cert:/CurrentUser/My -FriendlyName "Cenzontle Live test" -TextExtension "2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}"
Export-Certificate -Cert $certificate -FilePath "$Package.cer" | Out-Null
Import-Certificate -FilePath "$Package.cer" -CertStoreLocation Cert:/LocalMachine/TrustedPeople | Out-Null
Remove-Item "$Package.cer"
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/10.*/x64/signtool.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
& $signtool.FullName sign /fd SHA256 /sha1 $certificate.Thumbprint $signed | Out-Host
$signed
