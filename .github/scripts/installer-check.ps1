# Installs dist\eposctl-setup.exe silently, starts the app in the tray and
# uninstalls while it runs. The uninstaller has to close the app and remove its
# files and start-up entry, and has to keep the user's settings.
#
# Uses the software OpenGL that gui-smoke.ps1 unpacked: the runner has no GPU.

$ErrorActionPreference = "Stop"
$install = Join-Path $env:RUNNER_TEMP "eposctl-install-check"
$exe = Join-Path $install "eposctl-gui.exe"
$config = Join-Path $env:APPDATA "eposctl\config.json"
$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"

function Invoke-Silent($file, $arguments) {
    $p = Start-Process -FilePath $file -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $arguments" -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "$file failed (exit $($p.ExitCode))" }
}

Invoke-Silent (Resolve-Path dist\eposctl-setup.exe).Path "/DIR=`"$install`" /TASKS=autostart"
if (-not (Test-Path $exe)) { throw "the app was not installed" }
if ((Get-Item $runKey).GetValueNames() -notcontains "eposctl") { throw "start-up was not turned on" }

foreach ($dll in "opengl32.dll", "libgallium_wgl.dll", "libglapi.dll") {
    $src = Join-Path $env:RUNNER_TEMP "mesa\x64\$dll"
    if (Test-Path $src) { Copy-Item $src $install }
}
$env:GALLIUM_DRIVER = "llvmpipe"
Remove-Item Env:EPOSCTL_* -ErrorAction SilentlyContinue
$app = Start-Process -FilePath $exe -ArgumentList "--minimized" -PassThru
$null = $app.Handle # keeps the exit code readable after the process ends
Start-Sleep -Seconds 8
if ($app.HasExited) { throw "the installed app did not stay open (exit $($app.ExitCode))" }

Invoke-Silent (Join-Path $install "unins000.exe") ""
if (-not $app.WaitForExit(5000)) { throw "the app still runs after uninstalling" }
if ($app.ExitCode -ne 0) { throw "the app was not closed cleanly (exit $($app.ExitCode))" }
if (Test-Path $exe) { throw "the app is still on disk after uninstalling" }
if ((Get-Item $runKey).GetValueNames() -contains "eposctl") { throw "the start-up entry is still there" }
if (-not (Test-Path $config)) { throw "a silent uninstall must keep the settings" }
Write-Host "install, quit and uninstall: ok"
