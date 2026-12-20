# Toy Story 3: The Video Game (PC, 2010) – Voice Volume mod + TS3Settings

In the PC version of Toy Story 3 the voice lines are quiet and easily drowned
out by the music and sound effects. This mod adds a separate **Voice Volume**
slider to *Options > Sound Settings*, directly under Music Volume and Sound
Effect Volume, using the game's own slider graphic.

Also included: **TS3Settings**, a settings editor for Windows and Linux that
changes all in-game settings (resolution, anti alias, graphic quality, all
three volumes, mouse sensitivity, vibration, invert Y, key bindings) without
starting the game.

**Download:** [latest release](https://github.com/NostalgiaRealm/Toy-Story-3-Voice-Volume/releases/latest).
Install instructions are in `README.txt` inside the zip.

## What the mod does

- The voice slider changes only the voice lines (FMOD event category
  `sfx/dialog`): 0–100% = 0 to 1.667× the original level, default 75% = 1.25×
  (original +25%). Levels above the original go through a gain stage with a
  soft limiter.
- The Sound Effect slider no longer lowers the voices.
- Default Music and Sound Effect volume becomes 75% (was 100%); levels you
  already changed are kept.
- The voice setting is stored in `TS3VoiceVolume.ini` next to the game.
- Game-TS3.exe is patched in memory only; the file on disk is not changed.

## Requirements

- `Game-TS3.exe` version 1.0 (build 2010-05-20) from the original DVD
  (SecuROM 7.41). The mod checks every code location first; with an unknown
  exe it patches nothing and writes the reason to `TS3VoiceVolume.log`.
- [Ultimate ASI Loader](https://github.com/ThirteenAG/Ultimate-ASI-Loader)
  (included in the release as `dinput8.dll`).
- Linux (Wine, Lutris, Proton): DLL override `dinput8=n,b`.
- Steam version: not tested.

## Tested

- Windows 10 with the retail DVD: mod and TS3Settings work.
- Linux, Wine 11.23: menu, slider, saving, voice routing; TS3Settings on
  Fedora (X11 and Wayland) and under Wine.

## Building

Mod (32-bit ASI, MinGW-w64):

```sh
src/build.sh            # -> build/TS3VoiceVolume.asi
```

TS3Settings (Rust):

```sh
cd settings-tool
cargo build --release   # or ./build-release.sh for Linux + Windows builds
```

## Repository layout

| Path | Contents |
| --- | --- |
| `src/` | Mod source (`ts3voice.c`) and build script |
| `settings-tool/` | TS3Settings (Rust, egui/eframe): GUI and command line |
| `tools-py/ts3save.py` | Save-file helpers (CMP1 container, lookup2 hash) |
| `re/tools/` | Reverse-engineering helpers: signature check (`checksigs.py`), call/string reference finders, `.dct` and Lua 5.1 bytecode readers, Ghidra headless decompile script |

| `docs/` | [RE-NOTES.md](docs/RE-NOTES.md): how the mod hooks the game; [FORMAT.md](docs/FORMAT.md): profile save format |

No game files are included. The reverse-engineering scripts need your own
copy of the game.

## AI disclosure

The mod, TS3Settings and this documentation were written with an AI coding
assistant (Claude) and tested by hand (REAL AI rating: Level 5, Full AI).

## License

MIT, see [LICENSE](LICENSE). Ultimate ASI Loader © ThirteenAG (MIT).
TS3Settings uses open-source Rust crates; their licenses are listed in
`THIRD-PARTY-LICENSES.txt` in the release. Toy Story 3: The Video Game is
© Disney / Pixar.
