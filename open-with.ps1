[CmdletBinding()]
param([ValidateSet('Register','Unregister')][string]$Action='Register',[string]$Executable)
$ErrorActionPreference='Stop'
$Id='FilmMeta.Rune.Photo'
$Classes=[Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Classes')
$Extensions='.jpg','.jpeg','.tif','.tiff','.dng'
try {
    if ($Action -eq 'Unregister') {
        foreach ($Ext in $Extensions) {
            $List=$Classes.OpenSubKey("$Ext\OpenWithProgids",$true)
            if ($null -ne $List) {
                try { $List.DeleteValue($Id,$false) } finally { $List.Dispose() }
            }
        }
        $Classes.DeleteSubKeyTree($Id,$false)
        Write-Output 'Removed FilmMeta registration for this user.'
        return
    }
    if (-not $Executable) {
        $Adjacent=Join-Path $PSScriptRoot 'FilmMeta.exe'
        if (Test-Path -LiteralPath $Adjacent -PathType Leaf) {
            $Executable=$Adjacent
        } else {
            $Target=Join-Path $PSScriptRoot 'rust\target'
            $Executable=Join-Path $Target 'debug\FilmMeta.exe'
            if (Test-Path -LiteralPath (Join-Path $Target 'release\FilmMeta.exe') -PathType Leaf) {
                $Executable=Join-Path $Target 'release\FilmMeta.exe'
            }
        }
    }
    $Path=(Get-Item -LiteralPath $Executable -ErrorAction Stop).FullName
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf) -or [IO.Path]::GetExtension($Path) -ne '.exe') { throw 'Specify -Executable with the path to FilmMeta.exe.' }
    $Keys=@{
        $Id='FilmMeta'
        "$Id\DefaultIcon"=('"{0}",0' -f $Path)
        "$Id\shell\open\command"=('"{0}" "%1"' -f $Path)
    }
    foreach ($Name in $Keys.Keys) {
        $Key=$Classes.CreateSubKey($Name)
        try { $Key.SetValue('', $Keys[$Name], [Microsoft.Win32.RegistryValueKind]::String) } finally { $Key.Dispose() }
    }
    $Key=$Classes.CreateSubKey("$Id\shell\open")
    try { $Key.SetValue('MultiSelectModel','Document') } finally { $Key.Dispose() }
    foreach ($Ext in $Extensions) {
        $List=$Classes.CreateSubKey("$Ext\OpenWithProgids")
        try { $List.SetValue($Id,'',[Microsoft.Win32.RegistryValueKind]::String) } finally { $List.Dispose() }
    }
    Write-Output "Registered FilmMeta for this user: $Path"
} finally { $Classes.Dispose() }
