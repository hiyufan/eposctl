# Builds dist\eposctl-setup.exe from target\release with a pinned Inno Setup.
# Needs GH_TOKEN for the download.

param([Parameter(Mandatory)][string]$Version)

$ErrorActionPreference = "Stop"
$tag = "is-6_7_1"
$file = "innosetup-6.7.1.exe"
$sha256 = "4d11e8050b6185e0d49bd9e8cc661a7a59f44959a621d31d11033124c4e8a7b0"

$setup = Join-Path $env:RUNNER_TEMP $file
gh release download $tag --repo jrsoftware/issrc --pattern $file --output $setup --clobber
if ($LASTEXITCODE) { throw "could not download $file" }
if ((Get-FileHash -LiteralPath $setup).Hash -ne $sha256) { throw "$file has an unexpected checksum" }

$inno = Join-Path $env:RUNNER_TEMP "innosetup"
$flags = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOICONS /CURRENTUSER /DIR=`"$inno`""
$p = Start-Process -FilePath $setup -ArgumentList $flags -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Inno Setup did not install (exit $($p.ExitCode))" }

& (Join-Path $inno "ISCC.exe") "/DAppVersion=$Version" installer\eposctl.iss
if ($LASTEXITCODE) { throw "the installer did not compile" }
