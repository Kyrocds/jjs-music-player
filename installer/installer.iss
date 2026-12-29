; Builds "Install Music Player.exe". Build the app first, then:  ISCC installer\installer.iss
#define Version "4.0.0"
#ifndef Exe
  #define Exe "..\target\release\music-player.exe"
#endif
#ifndef Out
  #define Out "..\dist"
#endif

[Setup]
AppId={{6E0B3C1B-6C0E-4D8D-9B7E-5D0C0B7A4F21}
AppName=Music Player
AppVersion={#Version}
AppVerName=Music Player {#Version}
AppPublisher=Kyro
AppComments=Plays songs on the drums and the piano in Jujutsu Shenanigans
DefaultDirName={localappdata}\Programs\Music Player
DisableDirPage=no
DisableWelcomePage=no
DisableProgramGroupPage=yes
AppendDefaultDirName=yes
DirExistsWarning=no
; No administrator needed. The app keeps songs and settings in its own folder, so that folder has to be writable.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#Out}
OutputBaseFilename=Install Music Player
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
UninstallDisplayName=Music Player
UninstallDisplayIcon={app}\Music Player.exe

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.Where=The app, your songs and your settings all go into this folder.
de.Where=App, Songs und Einstellungen kommen alle in diesen Ordner.
en.Done=Music Player is installed. Your files are here:
de.Done=Music Player ist installiert. Deine Dateien liegen hier:
en.App=App:
de.App=App:
en.Songs=Songs (put MIDI files here):
de.Songs=Songs (MIDI-Dateien hier ablegen):
en.Lists=Playlists:
de.Lists=Playlists:
en.Settings=Settings:
de.Settings=Einstellungen:
en.OpenFolder=Open the folder
de.OpenFolder=Ordner öffnen
en.Locked=Music Player saves songs and settings in its folder, and Windows doesn't allow that here. Please choose another folder.
de.Locked=Music Player speichert Songs und Einstellungen in seinem Ordner, und Windows erlaubt das hier nicht. Bitte wähle einen anderen Ordner.
en.Kept=Music Player is removed. Your songs, playlists and settings are still in:
de.Kept=Music Player ist entfernt. Deine Songs, Playlists und Einstellungen liegen noch in:

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Dirs]
; The app keeps everything beside itself when this folder exists. Songs are never removed.
Name: "{app}\songs"; Flags: uninsneveruninstall
Name: "{app}\songs\Playlists"; Flags: uninsneveruninstall; Check: HasSongs

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "Music Player.exe"; Flags: ignoreversion
Source: "..\docs\Where are my files.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Music Player"; Filename: "{app}\Music Player.exe"
Name: "{autodesktop}\Music Player"; Filename: "{app}\Music Player.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Music Player.exe"; Description: "{cm:LaunchProgram,Music Player}"; Flags: nowait postinstall skipifsilent
Filename: "{app}"; Description: "{cm:OpenFolder}"; Flags: shellexec nowait postinstall skipifsilent unchecked

[Code]
{ An update: the folder already holds a library }
function HasSongs: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\library.json'));
end;

procedure InitializeWizard;
begin
  WizardForm.SelectDirLabel.Caption := CustomMessage('Where');
end;

{ Tries to write into the chosen folder before going on }
function NextButtonClick(Page: Integer): Boolean;
var
  Dir, Up, Test: String;
begin
  Result := True;
  if Page <> wpSelectDir then exit;
  Dir := WizardDirValue;
  while not DirExists(Dir) do begin
    Up := ExtractFileDir(Dir);
    if (Up = '') or (Up = Dir) then break;
    Dir := Up;
  end;
  Test := AddBackslash(Dir) + 'music-player-test.tmp';
  Result := SaveStringToFile(Test, 'x', False);
  if Result then DeleteFile(Test) else MsgBox(CustomMessage('Locked'), mbError, MB_OK);
end;

procedure CurPageChanged(Page: Integer);
var
  App, N: String;
begin
  if Page <> wpFinished then exit;
  App := ExpandConstant('{app}');
  N := #13#10;
  WizardForm.FinishedLabel.Caption := CustomMessage('Done') + N + N
    + CustomMessage('App') + N + App + '\Music Player.exe' + N
    + CustomMessage('Songs') + N + App + '\songs' + N
    + CustomMessage('Lists') + N + App + '\songs\Playlists' + N
    + CustomMessage('Settings') + N + App + '\settings.json';
  WizardForm.RunList.Height := ScaleY(48);
  WizardForm.RunList.Top := WizardForm.FinishedPage.Height - ScaleY(52);
  WizardForm.FinishedLabel.Height := WizardForm.RunList.Top - WizardForm.FinishedLabel.Top - ScaleY(4);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if (Step = usDone) and not UninstallSilent and DirExists(ExpandConstant('{app}\songs')) then
    MsgBox(CustomMessage('Kept') + #13#10 + ExpandConstant('{app}'), mbInformation, MB_OK);
end;
