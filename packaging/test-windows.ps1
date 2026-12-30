$ErrorActionPreference = 'Stop'
$Root=Split-Path $PSScriptRoot
$Setup=(Get-ChildItem "$Root\dist\*-setup.exe" | Select-Object -First 1).FullName
if (!$Setup) { throw 'Setup missing' }
$TestDir=Join-Path $env:RUNNER_TEMP 'FilmMeta install test'
$Data=Join-Path $env:RUNNER_TEMP 'FilmMeta test data'
$env:FILMMETA_DATA_DIR=$Data
New-Item -ItemType Directory -Force $Data | Out-Null
Set-Content (Join-Path $Data 'sentinel.txt') 'must survive'
function Call-Installer($File,$ArgsList) {
    $p=Start-Process -FilePath $File -ArgumentList $ArgsList -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "$File exit $($p.ExitCode)" }
}
$ArgsList=@('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/DIR=`"$TestDir`"",'/TASKS=openwith')
Call-Installer $Setup $ArgsList
$Exe=Join-Path $TestDir 'FilmMeta.exe'
if (!(Test-Path $Exe)) { throw 'Installed executable missing' }
& (Join-Path $PSScriptRoot 'check-windows-icon.ps1') -Exe $Exe
$Registry='Registry::HKEY_CURRENT_USER\Software\Classes\FilmMeta.Rune.Photo\shell\open\command'
if (!(Test-Path $Registry)) { throw 'OpenWith ProgID missing' }
$cmd=(Get-Item $Registry).GetValue('')
if ($cmd -ne ('"{0}" "%1"' -f $Exe)) { throw "Unexpected shell command: $cmd" }
foreach ($ext in '.jpg','.jpeg','.tif','.tiff','.dng') {
    $key=Get-Item "Registry::HKEY_CURRENT_USER\Software\Classes\$ext\OpenWithProgids"
    if ($key.GetValueNames() -notcontains 'FilmMeta.Rune.Photo') { throw "Missing OpenWith $ext" }
}
& "$TestDir\filmmeta-cli.exe" fields | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'CLI failed' }
$preview=Start-Process -FilePath $Exe -ArgumentList @('--preview-check', ('"{0}\rust\demo-data\own-jpeg.jpg"' -f $Root), ('"{0}\rust\demo-data\standard-tiff.tif"' -f $Root)) -Wait -PassThru
if ($preview.ExitCode -ne 0) { throw 'Preview check failed' }
# Reinstall release (same-version maintenance path, not older-version upgrade).
Call-Installer $Setup $ArgsList
if (!(Test-Path $Exe)) { throw 'Reinstall executable missing' }
$uninstaller=(Get-ChildItem $TestDir -Filter 'unins*.exe' | Select-Object -First 1).FullName
Call-Installer $uninstaller @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART')
if (Test-Path $Exe) { throw 'Uninstall left executable' }
if (Test-Path $Registry) { throw 'Uninstall left ProgID' }
foreach ($ext in '.jpg','.jpeg','.tif','.tiff','.dng') {
    $key=Get-Item "Registry::HKEY_CURRENT_USER\Software\Classes\$ext\OpenWithProgids" -ErrorAction SilentlyContinue
    if ($key -and $key.GetValueNames() -contains 'FilmMeta.Rune.Photo') { throw "Uninstall left $ext registration" }
}
if ((Get-Content (Join-Path $Data 'sentinel.txt')) -ne 'must survive') { throw 'User data changed' }
Write-Output 'Windows install, same-version reinstall, icon, associations, CLI, preview and uninstall passed.'
