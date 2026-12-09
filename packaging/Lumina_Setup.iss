#define MyAppName "Lumina Photo Studio (Rust)"
#define MyAppVersion "1.5.2"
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
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\dist\Lumina_Photo_Studio_Rust\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\lumina_icon.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\lumina_icon.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
