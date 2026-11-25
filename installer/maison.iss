; Instalador do Maison Lumière — Matrículas (Inno Setup 6).
; Gere com:  powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1

#define AppName "Maison Lumière - Matrículas"
#define AppExe "maison-admin.exe"
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{6B1E8C2A-4F3D-4E7B-9A51-2C8D7F0E4A19}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Maison Lumière Hub Cultural
DefaultDirName={localappdata}\Programs\MaisonLumiere
DefaultGroupName=Maison Lumière
DisableProgramGroupPage=yes
; Instala só para o usuário atual: não pede senha de administrador.
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=MaisonLumiere-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#AppExe}

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; GroupDescription: "Atalhos:"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Abrir o Maison Lumière agora"; Flags: nowait postinstall skipifsilent

; Os dados ficam em %APPDATA%\MaisonLumiere e NÃO são apagados na desinstalação.
