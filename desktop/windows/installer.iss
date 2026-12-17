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
; It says which kinds of file it opens (below): Windows is told to look
; again.
ChangesAssociations=yes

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

[Registry]
; Broidy among the programs offered for each kind of file it opens (Open
; with), one more: what a kind opens with stays as it was, and nothing's
; asked of it. The kinds are those desktop/src/opened.rs lists; a file
; opened so is named to Broidy on its command line. Taken out, it takes
; all this with it.
Root: HKA; Subkey: "Software\Classes\Broidy.File"; ValueType: string; ValueName: ""; ValueData: "Broidy"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Broidy.File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Broidy.ico"
Root: HKA; Subkey: "Software\Classes\Broidy.File\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Broidy.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Broidy"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Broidy.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.dst\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".dst"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.exp\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".exp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.pes\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".pes"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.pec\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".pec"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.jef\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".jef"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.vp3\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".vp3"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.pen\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".pen"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.cse\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".cse"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.zhs\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".zhs"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.svg\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.png\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.bmp\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".bmp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\.gif\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".gif"; ValueData: ""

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
