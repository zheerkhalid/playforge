; PlayForge installer (Inno Setup 6).

#ifndef AppVersion
  #define AppVersion "1.1.2"
#endif
; scripts\package.ps1 passes these (the build may live outside .\target).
#ifndef ExeFile
  #define ExeFile "..\target\release\PlayForge.exe"
#endif
#ifndef IconFile
  #define IconFile "..\target\playforge.ico"
#endif
#ifndef MpvDll
  #define MpvDll "..\mpv\libmpv-2.dll"
#endif

[Setup]
AppId={{DAAF32A6-7BA0-447C-83DB-406743C4F38F}
AppName=PlayForge
AppVersion={#AppVersion}
AppVerName=PlayForge {#AppVersion}
AppPublisher=Zheer Khalid
AppPublisherURL=https://zheer.dev
AppSupportURL=https://github.com/zheerkhalid/playforge
AppUpdatesURL=https://github.com/zheerkhalid/playforge/releases
DefaultDirName={autopf}\PlayForge
DefaultGroupName=PlayForge
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=PlayForge-Setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\PlayForge.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
LicenseFile=..\LICENSE
VersionInfoVersion={#AppVersion}
VersionInfoCompany=Zheer Khalid (zheer.dev)
VersionInfoDescription=PlayForge Setup

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
; Off by default: file types are only registered if you tick this.
Name: "assoc"; Description: "Register PlayForge for video and audio files (for your account; choose it later in Windows' Default apps)"; GroupDescription: "File types:"; Flags: unchecked

[Files]
Source: "{#ExeFile}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MpvDll}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\shaders\*.glsl"; DestDir: "{app}\shaders"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}"; DestName: "NOTICE.txt"; Flags: ignoreversion
; libmpv's licence, written by scripts\fetch-libmpv.ps1 next to the DLL.
Source: "..\mpv\LICENSE.LGPL.txt"; DestDir: "{app}"; DestName: "LICENSE.libmpv.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\PlayForge"; Filename: "{app}\PlayForge.exe"
Name: "{group}\Uninstall PlayForge"; Filename: "{uninstallexe}"
Name: "{autodesktop}\PlayForge"; Filename: "{app}\PlayForge.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\PlayForge.exe"; Parameters: "--register-assoc"; StatusMsg: "Registering file types..."; Flags: runhidden waituntilterminated; Tasks: assoc
Filename: "{app}\PlayForge.exe"; Description: "{cm:LaunchProgram,PlayForge}"; Flags: nowait postinstall skipifsilent shellexec

[UninstallRun]
Filename: "{cmd}"; Parameters: "/C taskkill /IM PlayForge.exe /F"; Flags: runhidden; RunOnceId: "KillPlayForge"
Filename: "{app}\PlayForge.exe"; Parameters: "--unregister-assoc"; Flags: runhidden waituntilterminated; RunOnceId: "UnregisterPlayForge"
