; Builds the TaxCraft installer for Windows. Installs for the current user, so no administrator prompt.
#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z
#endif
[Setup]
AppId={{6E0F6C1B-3B0B-4D0E-9C55-7A3C2E1F9D26}
AppName=TaxCraft
AppVersion={#AppVersion}
AppPublisher=TaxCraft
AppPublisherURL=https://taxcraft.app
AppSupportURL=https://github.com/islandmed/taxcraft-support
DefaultDirName={autopf}\TaxCraft
DefaultGroupName=TaxCraft
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\TaxCraft.exe
OutputDir=..\dist-app
OutputBaseFilename=TaxCraft-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: desktopicon; Description: "Add a desktop shortcut"

[Files]
Source: "..\target\release\taxcraft-ui.exe"; DestDir: "{app}"; DestName: "TaxCraft.exe"; Flags: ignoreversion
Source: "..\LICENSE-MIT"; DestDir: "{app}"
Source: "..\LICENSE-APACHE"; DestDir: "{app}"
Source: "..\assets\fonts\OFL-*.txt"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\TaxCraft"; Filename: "{app}\TaxCraft.exe"
Name: "{autodesktop}\TaxCraft"; Filename: "{app}\TaxCraft.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\TaxCraft.exe"; Description: "Open TaxCraft"; Flags: nowait postinstall skipifsilent
