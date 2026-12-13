; Makes Broidy's installer for Windows, with Inno Setup 6
; (https://jrsoftware.org/isinfo.php): Broidy-<version>-windows-x64-setup.exe,
; which puts Broidy among the programs, with its licenses, a way to it in
; the Start menu and, where it's asked for, on the desktop, and a way to
; take it out again. It installs for the one who runs it, with no
; administrator asked for, or for everyone where that's chosen.
;
; desktop/package.sh runs it, after it has made the folder the zip is
; made from (target/package/Broidy-<version>-windows-x64), and says the
; version in BROIDY_VERSION.

#define Version GetEnv("BROIDY_VERSION")
#if Version == ""
  #error The version isn't said: desktop/package.sh says it, in BROIDY_VERSION.
#endif
#define Folder "Broidy-" + Version + "-windows-x64"

[Setup]
; What Windows knows the app by from one version to the next: never changed.
AppId={{B7013DC8-7096-40CC-836D-1B6E2310133E}
AppName=Broidy
AppVersion={#Version}
AppVerName=Broidy {#Version}
VersionInfoVersion={#Version}
AppPublisher=The Broidy authors
AppPublisherURL=https://github.com/monteirohat/broidy
AppSupportURL=https://github.com/monteirohat/broidy/issues
AppUpdatesURL=https://github.com/monteirohat/broidy/releases
DefaultDirName={autopf}\Broidy
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Where desktop/package.sh makes its files; the rest is said from there.
SourceDir=..\..\target\package
OutputDir=.
OutputBaseFilename={#Folder}-setup
SetupIconFile=..\..\desktop\windows\Broidy.ico
UninstallDisplayIcon={app}\Broidy.ico
UninstallDisplayName=Broidy
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

; The languages the app speaks.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "nl"; MessagesFile: "compiler:Languages\Dutch.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Folder}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\desktop\windows\Broidy.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Broidy"; Filename: "{app}\Broidy.exe"; IconFilename: "{app}\Broidy.ico"
Name: "{autodesktop}\Broidy"; Filename: "{app}\Broidy.exe"; IconFilename: "{app}\Broidy.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\Broidy.exe"; Description: "{cm:LaunchProgram,Broidy}"; Flags: nowait postinstall skipifsilent
; Run by the app to update itself (with /RELAUNCH=1, and none of its
; questions asked), it starts the app again once the newer one is there.
Filename: "{app}\Broidy.exe"; Flags: nowait; Check: Relaunch

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
