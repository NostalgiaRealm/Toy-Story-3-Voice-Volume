# Toy Story 3 (PC) profile save format

Format of `savedata_<n>` in
`<Documents>\Disney Interactive Studios\Toy Story 3\savedata\`, as read and
written by TS3Settings (`settings-tool/src/save.rs`, `tools-py/ts3save.py`).
Established from `Game-TS3.exe` 1.0 and checked against real saves: a save
rebuilt by TS3Settings with unchanged contents is byte-identical to the
game's.

All values are little-endian.

## File

| Offset | Size | Contents |
| --- | --- | --- |
| `0x00` | `0x88` | Storage header |
| `0x04` | 16 | Last level name (shown in the profile list) |
| `0x84` | 4 | Length of the CMP1 block, padded to 16 bytes |
| `0x88` | … | CMP1 block, zero-padded to that length |

## CMP1 block

| Offset | Size | Contents |
| --- | --- | --- |
| `0x00` | 4 | `"CMP1"` |
| `0x04` | 4 | Uncompressed size |
| `0x08` | 4 | Compressed size |
| `0x0C` | 4 | lookup2 hash of the uncompressed data |
| `0x10` | 4 | lookup2 hash of the compressed data |
| `0x14` | … | zlib stream |

The hash is Bob Jenkins' lookup2 (1996 `hash()`), initial value 0.
TS3Settings checks both hashes before it changes anything and recomputes
them when it writes. It compresses with zlib level 9; a save rebuilt with
unchanged contents comes out identical to the game's.

## Uncompressed data

`0xFE00` bytes of serialised game objects. The game settings are a
`CGameSettings` object, stored as the dword tag `0x5F4B48A0`, the dword size
`0x6120`, then the object's bytes from object offset `+4`. TS3Settings finds
the settings by searching for that tag and size.

`CGameSettings` fields (object offsets):

| Offset | Type | Setting |
| --- | --- | --- |
| `+0x08` | float 0–1 | Music Volume |
| `+0x0C` | float 0–1 | Sound Effect Volume |
| `+0x1C` | int | Graphic Quality (0 low, 1 medium, 2 high) |
| `+0x20` | int | Resolution: index into the game's display-mode list |
| `+0x24` | int | Anti Alias |
| `+0x40` | 2 × `0x1C` | Per-controller blocks: `+0x02` vibration (1 = on), `+0x14` invert Y |
| `+0x78` | 64 × (32 + 32 bytes) | Key/value string table; for example `MouseSpeed` (1–20, absent = default 10). Keys are compared case-insensitively; a new key takes the last empty slot. |
| `+0x1078` | `0x84` | Profile list info (date and other strings, separated by 0 or 0xFF) |
| `+0x10FC` | 5 × `0x1008` | Input binding blocks: type and id (two ints), then 64 × (action[32], input[32]). The keyboard block has type/id 0/0; an unused block has −1/−1. |

The resolution list itself is not in the save. The Voice Volume mod exports
it to `TS3VoiceVolume.ini` (`[Display] Modes`) when the game starts.

## Notes

- The game treats every file in `savedata\` whose name contains "savedata"
  as a profile, so backups must go elsewhere (TS3Settings uses a
  `TS3Settings backups` folder next to it).
- The game rewrites the save when it exits; edit only while the game is
  closed.
- The voice volume is not in the save; it is stored in `TS3VoiceVolume.ini`
  next to the game.
