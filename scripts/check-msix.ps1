# Packs the program as for the Microsoft Store, installs that package and runs it as Windows would: CI alone, since it
# trusts a certificate of its own for the while and takes the package away again.
#
#   scripts/check-msix.ps1 <folder with pm-light.exe> <the app's test program>
#
# It fails if the package does not pack or install, if the app in it draws no mail, if it does not run as a package,
# if its startup task cannot be switched, or if a copy outside the package does not leave for the one running.
param([Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Tests)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$out = (Resolve-Path $Out).Path
$tests = (Resolve-Path $Tests).Path
[xml]$manifest = Get-Content packaging/windows/AppxManifest.xml
$name = $manifest.Package.Identity.Name
$publisher = $manifest.Package.Identity.Publisher
# The first stays as the Store takes it, unsigned. Only its copy is signed, to be installed here.
$unsigned = Join-Path $out 'PM-Light-store.msix'
$package = Join-Path $env:RUNNER_TEMP 'pm-light-check.msix'
$version = (Select-String -Path app/Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

python -I scripts/pack-msix.py "$out/pm-light.exe" $version $unsigned
Copy-Item $unsigned $package

$kit = Get-ChildItem 'C:/Program Files (x86)/Windows Kits/10/bin/10.*/x64/signtool.exe' |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
$certificate = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature `
    -CertStoreLocation Cert:\CurrentUser\My -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
$public = Join-Path $env:RUNNER_TEMP 'pm-light-check.cer'
Export-Certificate -Cert $certificate -FilePath $public | Out-Null
Import-Certificate -FilePath $public -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

# The app's own answer, written beside the picture it draws.
function Wait-For([scriptblock]$Done, [int]$Seconds, [string]$What) {
    for ($waited = 0; $waited -lt $Seconds; $waited++) {
        if (& $Done) { return }
        Start-Sleep -Seconds 1
    }
    throw "Waited $Seconds seconds for $What"
}

try {
    & $kit.FullName sign /fd SHA256 /sha1 $certificate.Thumbprint $package
    Add-AppxPackage -Path $package
    $installed = Get-AppxPackage -Name $name
    $family = $installed.PackageFamilyName
    Write-Host "Installed as $($installed.PackageFullName)"

    # The tests that only mean something inside a package, run inside this one. What cmd starts would leave the
    # package without -PreventBreakaway.
    $said = Join-Path $out 'package-tests.txt'
    Invoke-CommandInDesktopPackage -PackageFamilyName $family -AppId App -PreventBreakaway -Command cmd.exe `
        -Args "/c `"`"$tests`" in_a_package --ignored > `"$said`" 2>&1`""
    Wait-For { (Test-Path $said) -and (Get-Content $said -Raw) -match 'test result' } 60 'the tests in the package'
    Get-Content $said
    if ((Get-Content $said -Raw) -notmatch 'test result: ok\. 1 passed') { throw 'The tests in the package failed' }

    $picture = Join-Path $out 'package-picture.png'
    Invoke-CommandInDesktopPackage -PackageFamilyName $family -AppId App `
        -Command (Join-Path $installed.InstallLocation 'pm-light.exe') -Args "--check-picture=$picture"
    Wait-For { (Test-Path "$picture.txt") -and (Get-Content "$picture.txt" -Raw) -match '(?m)^(revived=|failed)' } 90 `
        'the mail picture'
    Get-Content "$picture.txt"
    if ((Get-Content "$picture.txt" -Raw) -notmatch '(?m)^revived=true') { throw 'The package drew no mail' }
    $running = Get-Process pm-light
    if ($running.Path -notlike "$($installed.InstallLocation)*") { throw "It runs from $($running.Path)" }

    # One session, two copies: a start of the program outside the package has to hand over and leave.
    $second = Start-Process -FilePath "$out/pm-light.exe" -PassThru
    if (-not $second.WaitForExit(20000)) {
        $second.Kill()
        throw 'A copy outside the package runs beside it'
    }
    if ($running.HasExited) { throw 'The package quit by itself' }
} finally {
    Get-Process pm-light -ErrorAction SilentlyContinue | Stop-Process
    Get-AppxPackage -Name $name | Remove-AppxPackage
    Remove-Item "Cert:\CurrentUser\My\$($certificate.Thumbprint)", "Cert:\LocalMachine\TrustedPeople\$($certificate.Thumbprint)"
}
