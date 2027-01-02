; King Client launcher installer. Compile only the explicitly staged files.
#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef NumericVersion
  #define NumericVersion "0.2.0.0"
#endif
#ifndef InstallerAppId
  #define InstallerAppId "{{7DA81F8A-49B8-46B2-A651-2DEB33B761D2}"
#endif
#ifndef PayloadDir
  #error PayloadDir must name the staged KNG Client folder
#endif
#ifndef BuildOutputDir
  #error BuildOutputDir must name the installer output folder
#endif

[Setup]
AppId={#InstallerAppId}
AppName=King Client Launcher
AppVersion={#AppVersion}
AppPublisher=King Client
AppPublisherURL=https://github.com/kiadkiad676767-lgtm/Elyhorizon
AppSupportURL=https://github.com/kiadkiad676767-lgtm/Elyhorizon/issues
AppUpdatesURL=https://github.com/kiadkiad676767-lgtm/Elyhorizon/releases
DefaultDirName={localappdata}\Programs\King Client
DefaultGroupName=King Client
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#BuildOutputDir}
OutputBaseFilename=King-Client-Launcher-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\kng-launcher\assets\logo.ico
UninstallDisplayIcon={app}\king-client-launcher.exe
VersionInfoVersion={#NumericVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile={#PayloadDir}\LICENSE
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: files; Name: "{app}\horizon-launcher.exe"
Type: files; Name: "{app}\horizon-client.exe"

[Files]
Source: "{#PayloadDir}\king-client-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\horizon-client.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\horizon-prepare.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\research-lock.json"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\crates\horizon-prepare\*"; DestDir: "{app}\crates\horizon-prepare"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#PayloadDir}\mods\horizon\src\test\java\*"; DestDir: "{app}\mods\horizon\src\test\java"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#PayloadDir}\runtime\*"; DestDir: "{app}\runtime"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#PayloadDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\README.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\King Client"; Filename: "{app}\king-client-launcher.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\King Client"; Filename: "{app}\king-client-launcher.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\king-client-launcher.exe"; Description: "{cm:LaunchProgram,King Client Launcher}"; Flags: nowait postinstall skipifsilent
