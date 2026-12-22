#define AppName "YAO ZEN3 RDNA2 Launcher"
#define AppVersion "1.2.7"
#ifndef AppStage
  #error AppStage is required
#endif
#ifndef InstallerOutput
  #error InstallerOutput is required
#endif

[Setup]
AppId={code:InstallationId}
AppName={#AppName}
AppVersion={#AppVersion}
UsePreviousLanguage=no
AppPublisher=YAO Community Build
AppPublisherURL=https://github.com/Yaromyr1/RDNA2-ZEN3-Launcher
AppUpdatesURL=https://github.com/Yaromyr1/RDNA2-ZEN3-Launcher/releases
DefaultDirName={localappdata}\Programs\YAO ZEN3 RDNA2 Launcher
DefaultGroupName=YAO Launcher
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
OutputDir={#InstallerOutput}
OutputBaseFilename=YAO-ZEN3-RDNA2-Full-Setup-{#AppVersion}
SetupIconFile={#AppStage}\bin\yao-satin.ico
UninstallDisplayIcon={app}\YAO ZEN3 RDNA2 Launcher.exe
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
VersionInfoVersion=1.2.7.0
VersionInfoDescription=YAO ZEN3 RDNA2 Launcher Full Setup

[Files]
Source: "{#AppStage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\YAO Launcher"; Filename: "{app}\YAO ZEN3 RDNA2 Launcher.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\YAO Launcher"; Filename: "{app}\YAO ZEN3 RDNA2 Launcher.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Run]
Filename: "{app}\YAO ZEN3 RDNA2 Launcher.exe"; WorkingDir: "{app}"; Description: "Open YAO Launcher"; Flags: postinstall nowait skipifsilent

[Code]
function InstallationId(Param: String): String;
begin
  if ExpandConstant('{param:YAOQA|0}') = '1' then
    Result := '{0BB9E724-D85E-4CF7-A2FD-E29AC88E6974}'
  else
    Result := '{406CF560-4848-4CB1-B0A2-88F5BB5367B6}';
end;
