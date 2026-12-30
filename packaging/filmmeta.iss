#define AppVersion "1.0.1"
[Setup]
AppId=org.ofussr.FilmMeta
AppName=FilmMeta
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\FilmMeta
DefaultGroupName=FilmMeta
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=FilmMeta-{#AppVersion}-win64-setup
OutputDir=..\dist
Compression=lzma2
SolidCompression=yes
SetupIconFile=..\rust\desktop\rune\assets\filmmeta-windows.ico
UninstallDisplayIcon={app}\FilmMeta.exe
VersionInfoVersion=1.0.1.0
ChangesAssociations=yes
[Files]
Source: "..\dist\stage\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[InstallDelete]
Type: files; Name: "{app}\filmmeta-rune.exe"
[Icons]
Name: "{group}\FilmMeta"; Filename: "{app}\FilmMeta.exe"; IconFilename: "{app}\FilmMeta.exe"
[Tasks]
Name: openwith; Description: "Add FilmMeta to Open with for JPEG, TIFF and DNG"; Flags: unchecked
[Registry]
; Use our own ProgID. Never set UserChoice or the extension default.
Root: HKCU; Subkey: "Software\Classes\FilmMeta.Rune.Photo"; ValueType: string; ValueData: "FilmMeta photograph"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\FilmMeta.Rune.Photo\DefaultIcon"; ValueType: string; ValueData: """{app}\FilmMeta.exe"",0"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\FilmMeta.Rune.Photo\shell\open\command"; ValueType: string; ValueData: """{app}\FilmMeta.exe"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\FilmMeta.Rune.Photo\shell\open"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Document"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueType: string; ValueName: "FilmMeta.Rune.Photo"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueType: string; ValueName: "FilmMeta.Rune.Photo"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.tif\OpenWithProgids"; ValueType: string; ValueName: "FilmMeta.Rune.Photo"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.tiff\OpenWithProgids"; ValueType: string; ValueName: "FilmMeta.Rune.Photo"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.dng\OpenWithProgids"; ValueType: string; ValueName: "FilmMeta.Rune.Photo"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
