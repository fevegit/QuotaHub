; Windows x64 package. Native preview builds include the adapter and tray fallback.
[Setup]
AppId=QuotaHub.Community.Preview
AppName=QuotaHub Native Preview
AppVersion=0.44.0
DefaultDirName={localappdata}\Programs\QuotaHub Native Preview
DefaultGroupName=QuotaHub Native Preview
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.22000
AppMutex=Local\QuotaHub.Tray.Preview,Local\QuotaHub.Experimental.TaskbarXaml.Service
CloseApplications=no
RestartApplications=no
OutputDir=.
OutputBaseFilename=QuotaHub-0.44.0-windows-x64-native-preview-setup
SetupIconFile=QuotaHub\res\quotahub.ico
UninstallDisplayIcon={app}\QuotaHub.exe
LicenseFile=QuotaHub\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "QuotaHub\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\QuotaHub Native Preview"; Filename: "{app}\QuotaHub.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\QuotaHub Native Preview"; Filename: "{app}\QuotaHub.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\QuotaHub.exe"; Description: "{cm:LaunchProgram,QuotaHub Native Preview}"; Flags: nowait postinstall skipifsilent unchecked

[Code]
// Only remove the shortcut owned by this installation; preserve development
// shortcuts and all local history/settings. Never stop or modify BatteryHub.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  LinkPath: String;
  Shell, Link: Variant;
begin
  if CurUninstallStep = usUninstall then begin
    LinkPath := ExpandConstant('{userstartup}\QuotaHub.lnk');
    if FileExists(LinkPath) then begin
      try
        Shell := CreateOleObject('WScript.Shell');
        Link := Shell.CreateShortcut(LinkPath);
        if CompareText(Link.TargetPath, ExpandConstant('{app}\QuotaHub.exe')) = 0 then
          DeleteFile(LinkPath);
      except
        Log('Could not inspect QuotaHub startup shortcut; left unchanged.');
      end;
    end;
  end;
end;
