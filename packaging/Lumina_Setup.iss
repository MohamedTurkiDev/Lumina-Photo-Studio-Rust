#define MyAppName "Lumina Photo Studio (Rust)"
#define MyAppVersion "1.7.2"
#define MyAppPublisher "Mohamed Turki"
#define MyAppURL "https://github.com/MohamedTurkiDev/Lumina-Photo-Studio-Rust"
#define MyAppExeName "Lumina_Photo_Studio.exe"

[Setup]
AppId={{8F64B4A2-7D3E-4C19-9E81-5B9C0D2E1A77}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
DefaultDirName={localappdata}\Programs\Lumina Photo Studio Rust
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
MinVersion=6.3
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist_installer
OutputBaseFilename=Lumina_Photo_Studio_Rust_Setup_{#MyAppVersion}
SetupIconFile=..\assets\lumina_icon.ico
WizardImageFile=..\assets\wizard_sidebar.bmp
WizardSmallImageFile=..\assets\wizard_header.bmp
Compression=lzma2/ultra64
SolidCompression=yes
LZMADictionarySize=131072
LZMANumFastBytes=273
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "openwith"; Description: "Register 'Open with Lumina Photo Studio' in Windows Explorer"; GroupDescription: "{cm:AdditionalIcons}"
Name: "portable"; Description: "Portable Mode (keep database & caches in install folder - best for External / USB Drives)"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\dist\Lumina_Photo_Studio_Rust\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\assets\portable_marker.txt"; DestDir: "{app}"; DestName: "portable.txt"; Flags: ignoreversion; Tasks: portable

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\lumina_icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\lumina_icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Lumina Photo Studio"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\DefaultIcon"; ValueType: string; ValueData: """{app}\assets\lumina_icon.ico"",0"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\LuminaPhotoStudio.Media"; ValueType: string; ValueData: "Lumina Photo Studio Media"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\LuminaPhotoStudio.Media\DefaultIcon"; ValueType: string; ValueData: """{app}\assets\lumina_icon.ico"",0"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\LuminaPhotoStudio.Media\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\LuminaPhotoStudio"; ValueType: string; ValueData: "Open with Lumina Photo Studio"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\LuminaPhotoStudio"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\assets\lumina_icon.ico"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\LuminaPhotoStudio\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\LuminaPhotoStudio"; ValueType: string; ValueData: "Open with Lumina Photo Studio"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\LuminaPhotoStudio"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\assets\lumina_icon.ico"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\LuminaPhotoStudio\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.png\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.webp\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.bmp\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.gif\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mov\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueType: none; ValueName: "LuminaPhotoStudio.Media"; Flags: uninsdeletevalue; Tasks: openwith

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
