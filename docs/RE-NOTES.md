# Reverse-engineering notes – Toy Story 3 (PC) Voice Volume

How the Voice Volume mod works on the inside: which parts of `Game-TS3.exe`
it touches and why. Written for anyone who wants to port the mod to another
exe (for example the Steam version) or build on it. No game code is
reproduced here; the addresses and byte signatures are the same ones
`src/ts3voice.c` checks at runtime.

Target: `Game-TS3.exe` 1.0, PE timestamp `0x4BF4A2ED` (2010-05-20), image
base `0x400000`, no ASLR. All addresses below are virtual addresses in that
exe.

**Names.** `CGameSettings`, `BaseMenu`, `BaseMenuPC` and
`ScreenSoundSettings` occur as strings in the exe. Every other name
(audio manager, category wrapper, localizer, …) is a descriptive label of
ours, not the game's.

## Tools used

- Ghidra 12 (headless), via `re/tools/decomp.sh` and
  `re/tools/ghidra_scripts/DecompAt.java`.
- `re/tools/callers.py` (find `E8`/`E9` calls and jumps to an address),
  `re/tools/refs.py` (find a string and every pointer to it),
  `re/tools/checksigs.py` (check every signature in `ts3voice.c` against an
  exe).
- `re/tools/lua51dis.py` and `re/tools/dct.py` for the game's data files
  (Lua 5.1 bytecode tables and `.dct` tables).
- Runtime checks under Wine with the mod's `Debug=1` log (category volume
  requests and measured voice peaks).

## Audio: why voices were quiet

The game uses FMOD Ex 4.28 with FMOD Designer events (`fmod_event.dll`,
`fmodex.dll`). Every voice line plays through the event category
`sfx/dialog`, a child of the `sfx` category.

The game keeps one wrapper object per category in a manager object whose
pointer is at `0x01284A1C`. The wrapper slots start at manager `+0x29C`,
4 bytes each:

| Slot | Category |
| --- | --- |
| 0 | master |
| 1 | sfx |
| 2 | sfx/dialog |
| 3 | sfx 2D |
| 4 | sfx 3D |
| 5 | music |

Wrapper fields: `+0x04` FMOD `EventCategory*`, `+0x14` requested volume,
`+0x18` a per-category factor. (`all.values.aurora`, a Lua 5.1 bytecode
table, has `VolumeFactor_<category>` entries set to 1.0; that this is where
`+0x18` comes from is likely but not proven.)

All category volumes go through one function at `0x007A8020`, which takes
the requested volume, applies the factor and calls
`FMOD_EventCategory_SetVolume`.

**Confirmed problem:** in the original game the Sound Effect slider level
reaches the voices up to three times:

1. through the `sfx` parent category, which also scales its `dialog` child;
2. in three code paths that compute dialog volumes (`0x00CE1A44`,
   `0x00CE1BA4`, `0x00CE1D73`), each of which loads the SFX level from an
   object field (`+0x474`) and multiplies by it;
3. in a small helper at `0x00B03870` used by the dialog players, which
   returns `SFX level × x`.

With the default 100% this is harmless. Below 100% the voices drop much
faster than the effects, and FMOD caps a category at 1.0, so the voices
could never go above their original level.

## What the mod changes

All changes are made in memory after every signature has matched; the exe
on disk is never changed.

### Volume routing

| Address | Change |
| --- | --- |
| `0x007A8020` category SetVolume | Detoured. For `sfx`, the parent stays at 1.0 and the requested level goes to each `sfx` child except `dialog` (2D/3D children keep their own volume and factor on top). For `dialog`, the game's request is kept only as its own modulation (1, 0 or a ducking factor) and multiplied by the voice slider gain. Other categories pass through unchanged. |
| `0x00CE1A44`, `0x00CE1BA4`, `0x00CE1D73` | The `+0x474` SFX-level load is replaced by a load of the constant 1.0 that the exe already has at `0x011033E4`. |
| `0x00B03870` dialog helper | Replaced by "return x" (no SFX factor). |

**Above the original level.** FMOD clamps category volume at 1.0. The mod
gets the `dialog` category's channel group
(`FMOD_EventCategory_GetChannelGroup`) and adds its own DSP unit to it
(`FMOD_System_CreateDSP`, `FMOD_ChannelGroup_AddDSP`). The DSP applies a fixed
gain of 1.667×, and the category volume is set to `request × slider gain /
1.667`. Samples above 0.9 go through a tanh soft limiter. The DSP is added
the first time the dialog category's volume is set, because the channel
group only exists once the event system has loaded.

Slider mapping: position 0–1 → gain 0–1.667×; 60% = original level, default
75% = 1.25×.

### Sound Settings menu

The menu is the class `ScreenSoundSettings` (vtable at `0x010A3644`), built
on `BaseMenu` (rows) and `BaseMenuPC` (the PC mouse slider widgets).

| Address | What it is | Change |
| --- | --- | --- |
| `0x0056D830` | call that adds the "Sound Effect Volume" row (`BaseMenu` add-item, `0x005864C0`; the label key `Win32Wii_Scn_SoundVolume` is pushed 0x11 bytes earlier) | Redirected: adds the original row, then a third row with key `TS3VV_Scn_VoiceVolume` and a slider state set up like the game's own (slider flag 1, step 1.0). |
| `0x0056DA90` | `jmp` to the function that attaches the PC slider widgets (bar and knob) to rows 0 and 1 | Redirected: runs the original, then fetches row 2 (`0x00585630`) and attaches a slider widget to it (`0x0059EE60`). |
| `0x0056D93C` | call that sets the initial slider positions (`0x0059EB30`) | Redirected: also sets slider 2 to the saved voice position. |
| vtable `+0xD0` (`0x0056DCB0`) | screen update; runs on input events, not every frame | Wrapped: after the original, reads slider 2's value and applies it at once. |
| vtable `+0x90` (`0x0056D950`) | leaving the screen | Wrapped: saves the voice position to `TS3VoiceVolume.ini`. |

`BaseMenuPC` layout used: slider widget *i* at `+0x2D08 + i × 0x5D4`, its
value (float 0–1) at widget `+0x5CC`. The screen object has the `BaseMenu`
pointer at `+0x1E0` and the `BaseMenuPC` pointer at `+0x1E4`.

**SecuROM.** The widget-attach function itself (`0x012D1750`) lies in the
SecuROM section of the retail DVD exe, which is encrypted on disk and
decrypted only at runtime. The mod therefore never byte-checks it; it checks
the `jmp` at `0x0056DA90` that points to it, and only calls it. (Versions
before 1.1.1 also byte-checked code in that section, which cannot match on
the encrypted retail exe.) The mod also
waits up to 60 seconds for the signatures to match, in case the exe is still
being unpacked when the ASI loader runs.

### Label text

The string lookup function (`0x00B02CF0`) is detoured. For the key
`TS3VV_Scn_VoiceVolume` it looks up the game's own "Music Volume" text
(`Win32Wii_Scn_MusicVolume`) to find out which of the 15 languages is
active, and returns the matching "Voice Volume" translation from the mod.

### Default levels and settings

`CGameSettings` holds the options. Offsets used: `+0x08` music volume,
`+0x0C` sound volume (floats 0–1), `+0x20` resolution index, `+0xC244`
"changed" flag (makes the game write the save).

| Address | Change |
| --- | --- |
| `0x00CC2863`, `0x00CC2873` (settings reset) | The 1.0 default for sound and music is loaded from the mod's 0.75 instead. |
| `0x00CC2C30` settings apply | Detoured. When sound settings are applied (flag `8`) and the save still has the untouched 100%/100%, both are lowered to 75% once and the save is marked changed. Custom levels are left alone. After applying, the mod writes the display-mode list to the ini (below). |

**Resolution list (1.1.0+).** The save stores the resolution only as an
index into the game's own mode list, so the mod exports that list for
TS3Settings: renderer pointer at `0x012891CC` → `+0x0C` display device →
`+0x214` mode list → begin/end pointers at `+0x0C`/`+0x10`, each entry
starting with width and height. Written to `[Display] Modes` and
`CurrentModeIndex` in `TS3VoiceVolume.ini`.

## Porting to another exe

1. Run `re/tools/checksigs.py <exe>`. Every `OK` line means that site is
   byte-identical; for `MISMATCH` lines, find the same code in the other exe
   (search for the label strings with `refs.py`, then the callers with
   `callers.py`) and update the `A_*` address in `src/ts3voice.c`.
2. Struct offsets (`+0x29C`, `+0x1E0`/`+0x1E4`, `+0x2D08`/`+0x5D4`/`+0x5CC`,
   `+0x474`, settings offsets) are likely to be the same in another build of
   the same game version, but they are not checked automatically.
3. Test with `Debug=1` in `TS3VoiceVolume.ini`: the log shows every category
   volume request and the voice DSP peak levels.

## Not established

- The Steam exe has not been examined.
- The game's other dialog-volume modulation (values other than 1 and 0
  passed to the dialog category, for example while cutscenes play) is
  passed through unchanged; what exactly triggers each value was not
  mapped.

See [FORMAT.md](FORMAT.md) for the save file layout that TS3Settings edits.
