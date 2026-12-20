# Changelog

## 1.1.1 (2026-12-17)

- Mod: no longer checks code inside the SecuROM section of the retail DVD
  exe, which is encrypted on disk. The sound-menu function there is now only
  called (its jump is still verified), and the resolution-list layout check
  moved to `CGameSettings::Apply`. Tested with the retail DVD on Windows 10.
- TS3Settings: release binaries no longer contain build-machine paths
  (`build-release.sh`).

## 1.1.0 (2026-12-17)

- New: TS3Settings, a settings editor for Windows and Linux that changes all
  in-game settings while the game is closed: resolution, anti alias, graphic
  quality, music / sound effect / voice volume, mouse sensitivity, vibration,
  invert Y and the keyboard bindings. GUI plus command line (`--list`,
  `--set NAME=VALUE`, `--profile N|all`). Finds Windows installs and Wine,
  Lutris, Heroic, Bottles, PlayOnLinux and Steam/Proton prefixes on Linux.
  Backs up each save before changing it and refuses to save while the game
  runs.
- Mod: writes the game's resolution list to `TS3VoiceVolume.ini`
  (`[Display]`) when the game starts, so TS3Settings can
  show resolutions by name.

## 1.0.0 (2026-12-17)

- New "Voice Volume" slider in Options > Sound Settings, under Music Volume and
  Sound Effect Volume, using the game's own PC slider graphic. Mouse drag and
  click work like the original two sliders. Label translated into all 15 game
  languages.
- The voice slider controls only the voice lines (FMOD category `sfx/dialog`).
  Range 0-100% = 0-1.667x the original voice level; the default 75% = 1.25x
  (original +25%). Boosts above the original level go through a gain stage
  with a soft limiter to avoid clipping.
- The Sound Effect slider no longer changes voice volume.
- New default Music and Sound Effect volume is 75% (was 100%). Saves that still
  have the untouched 100%/100% levels are lowered to 75% once; custom levels
  are left alone.
- The voice setting is stored in `TS3VoiceVolume.ini`.
