; ============================================================================
; Spectral Orgasm - Inno Setup Installer Script (nice-plug)
; ============================================================================
; To compile: Open this file in Inno Setup Compiler and click Build > Compile
; Output: A "Spectral Orgasm Setup.exe" in the "installer_output" folder
; Prerequisites: cargo build --release (produces *_clap.dll / *_vst3.dll)
; ============================================================================

#define MyAppName "Spectral Orgasm"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Wyz3Music"
#define MyAppURL "https://www.youtube.com/@wyzemusic_official"

[Setup]
AppId={{8F3C2A1E-5D7B-4E9F-A6C8-1B2D3E4F5A6B}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={commonpf}\Common Files
CreateAppDir=no
OutputDir=installer_output
OutputBaseFilename=Spectral Orgasm Setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=admin
WizardStyle=modern
SetupIconFile=compiler:SetupClassicIcon.ico
UninstallDisplayName={#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=yes
LicenseFile=
InfoBeforeFile=

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Types]
Name: "full"; Description: "Full installation (CLAP + VST3)"
Name: "custom"; Description: "Custom installation"; Flags: iscustom

[Components]
Name: "clap"; Description: "CLAP Plugin — {#MyAppName}.clap"; Types: full custom
Name: "vst3"; Description: "VST3 Plugin — {#MyAppName}.vst3"; Types: full custom

[Files]
; CLAP plugin — nice-plug emits a single cdylib DLL, installed as .clap
Source: "target\release\spectral_orgasm.dll"; DestDir: "{commonpf}\Common Files\CLAP"; DestName: "Spectral Orgasm.clap"; Components: clap; Flags: ignoreversion

; VST3 plugin — nice-plug emits a single cdylib DLL, installed into the VST3 bundle path
Source: "target\release\spectral_orgasm.dll"; DestDir: "{commonpf}\Common Files\VST3\Spectral Orgasm.vst3\Contents\x86_64-win"; DestName: "Spectral Orgasm.vst3"; Components: vst3; Flags: ignoreversion

[UninstallDelete]
Type: filesandordirs; Name: "{commonpf}\Common Files\VST3\Spectral Orgasm.vst3"

[Messages]
WelcomeLabel2=This will install [name/ver] audio plugins on your computer.%n%nYou can choose to install the CLAP and/or VST3 versions of the plugin.%n%nCLAP installs to: C:\Program Files\Common Files\CLAP%nVST3 installs to: C:\Program Files\Common Files\VST3

[Code]
// Ensure at least one component is selected before proceeding
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if CurPageID = wpSelectComponents then
  begin
    if not WizardIsComponentSelected('clap') and not WizardIsComponentSelected('vst3') then
    begin
      MsgBox('Please select at least one plugin format to install (CLAP or VST3).', mbError, MB_OK);
      Result := False;
    end;
  end;
end;
