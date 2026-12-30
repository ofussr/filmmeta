param([Parameter(Mandatory=$true)][string]$Exe)
$ErrorActionPreference='Stop'
$Exe=(Resolve-Path -LiteralPath $Exe).Path
if (-not ('FilmMetaIconCheck' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FilmMetaIconCheck {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    public static extern IntPtr LoadLibraryEx(string file, IntPtr reserved, uint flags);
    [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr module);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    public static extern IntPtr LoadImage(IntPtr module, IntPtr id, uint type, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr icon);
    [DllImport("user32.dll", SetLastError=true)]
    public static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, UIntPtr wp, IntPtr lp,
        uint flags, uint timeout, out IntPtr result);
}
'@
}
Add-Type -AssemblyName System.Drawing
function Icon-Pixels([IntPtr]$Handle) {
    # A borrowed HICON: clone it, do not destroy the original.
    $borrowed=[System.Drawing.Icon]::FromHandle($Handle)
    $icon=$borrowed.Clone()
    try {
        $bitmap=$icon.ToBitmap()
        try {
            $stream=[System.IO.MemoryStream]::new()
            try {
                $bitmap.Save($stream,[System.Drawing.Imaging.ImageFormat]::Png)
                return [Convert]::ToBase64String($stream.ToArray())
            } finally { $stream.Dispose() }
        } finally { $bitmap.Dispose() }
    } finally { $icon.Dispose(); $borrowed.Dispose() }
}
$module=[FilmMetaIconCheck]::LoadLibraryEx($Exe,[IntPtr]::Zero,0x22)
if ($module -eq [IntPtr]::Zero) { throw 'Cannot map EXE resource section' }
$proc=$null
$oldData=$env:FILMMETA_DATA_DIR
$oldFiles=$env:FILMMETA_DEMO_FILES
$testData=Join-Path ([IO.Path]::GetTempPath()) ('filmmeta-icon-'+[Guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path $testData | Out-Null
    $env:FILMMETA_DATA_DIR=$testData
    $env:FILMMETA_DEMO_FILES=(Resolve-Path (Join-Path $PSScriptRoot '../rust-tauri/demo-data/own-jpeg.jpg')).Path
    # Demo mode isolates user settings and avoids the normal single-instance forwarding.
    $proc=Start-Process -FilePath $Exe -PassThru
    $deadline=[DateTime]::UtcNow.AddSeconds(45)
    do {
        Start-Sleep -Milliseconds 250
        $proc.Refresh()
        if ($proc.HasExited) { throw "Application exited: $($proc.ExitCode)" }
        $hwnd=$proc.MainWindowHandle
    } while (($hwnd -eq [IntPtr]::Zero -or $proc.MainWindowTitle -ne 'FilmMeta') -and [DateTime]::UtcNow -lt $deadline)
    if ($hwnd -eq [IntPtr]::Zero -or $proc.MainWindowTitle -ne 'FilmMeta') { throw "Expected window title FilmMeta, got '$($proc.MainWindowTitle)'" }
    foreach ($size in @(32,128)) {
        $slot=if ($size -eq 32) { 0 } else { 1 }
        $expected=[FilmMetaIconCheck]::LoadImage($module,[IntPtr]101,1,$size,$size,0)
        if ($expected -eq [IntPtr]::Zero) { throw "Resource 101 cannot load at ${size}px" }
        try {
            $actual=[IntPtr]::Zero
            $result=[FilmMetaIconCheck]::SendMessageTimeout($hwnd,0x007F,[UIntPtr]::new([uint32]$slot),[IntPtr]::Zero,2,2000,[ref]$actual)
            if ($result -eq [IntPtr]::Zero -or $actual -eq [IntPtr]::Zero) { throw "WM_GETICON slot $slot has no icon" }
            if ((Icon-Pixels $expected) -ne (Icon-Pixels $actual)) { throw "Window icon slot $slot differs from resource 101" }
            Write-Output "PASS: ${size}px resource and window icon slot $slot"
        } finally { [void][FilmMetaIconCheck]::DestroyIcon($expected) }
    }
    Write-Output 'PASS: title FilmMeta, window and taskbar icon handles'
} finally {
    if ($proc -and !$proc.HasExited) {
        [void]$proc.CloseMainWindow()
        if (!$proc.WaitForExit(5000)) { $proc.Kill(); $proc.WaitForExit() }
    }
    if ($proc) { $proc.Dispose() }
    [void][FilmMetaIconCheck]::FreeLibrary($module)
    $env:FILMMETA_DATA_DIR=$oldData
    $env:FILMMETA_DEMO_FILES=$oldFiles
    if (Test-Path $testData) { Remove-Item -LiteralPath $testData -Recurse -Force }
}
