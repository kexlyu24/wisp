<#
.SYNOPSIS
Downloads and verifies Inno Setup 6.7.4 (SHA-256 pinned to the official jrsoftware/issrc release),
installs it silently for the current user into a temp directory, and writes the ISCC.exe path to stdout.
#>
$ErrorActionPreference = 'Stop'

$version = '6.7.4'
$url = "https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-$version.exe"
$expectedSha256 = 'A549929319F9120716677C685535CA4671E4B937B5FDC87E2585F32D8EB30E8C'

$baseDir = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
$innoDir = Join-Path $baseDir "inno-$version"
$iscc = Join-Path $innoDir 'ISCC.exe'

if (Test-Path $iscc) {
    Write-Output $iscc
    exit 0
}

$installer = Join-Path $baseDir "innosetup-$version.exe"
Write-Host "Downloading Inno Setup $version from $url ..."
Invoke-WebRequest -Uri $url -OutFile $installer -UseBasicParsing

$actualSha256 = (Get-FileHash -Path $installer -Algorithm SHA256).Hash.ToUpperInvariant()
if ($actualSha256 -ne $expectedSha256) {
    Remove-Item -Force $installer -ErrorAction SilentlyContinue
    throw "Inno Setup SHA-256 mismatch: expected $expectedSha256, got $actualSha256"
}

Write-Host "Verified Inno Setup $version SHA-256; installing silently to $innoDir ..."
$proc = Start-Process -FilePath $installer `
    -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR=`"$innoDir`"" `
    -Wait -PassThru
if ($proc.ExitCode -ne 0) {
    throw "Inno Setup installation failed with exit code $($proc.ExitCode)"
}
Remove-Item -Force $installer -ErrorAction SilentlyContinue

if (-not (Test-Path $iscc)) {
    throw "ISCC.exe not found at $iscc after installing Inno Setup $version"
}

Write-Output $iscc
