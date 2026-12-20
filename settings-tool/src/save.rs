//! Toy Story 3 (PC, 2010) profile save file: `savedata_<n>`.
//!
//! Layout (established from Game-TS3.exe 1.0, see docs/FORMAT.md):
//!   0x00  0x88-byte storage header; 0x04 = last level name (16 bytes),
//!         0x84 = payload length (CMP1 block, padded to 16 bytes)
//!   0x88  CMP1 block: "CMP1", raw size, compressed size,
//!         lookup2(raw), lookup2(compressed), zlib stream
//! The raw data (0xFE00 bytes) holds the game objects; CGameSettings is
//! stored as a 0x6120-byte dump of the object from offset +4.

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

pub const HDR_LEN: usize = 0x88;
const CMP_HDR: usize = 0x14;
const SETTINGS_SIZE: u32 = 0x6120;
const SETTINGS_TAG: u32 = 0x5F4B_48A0;

// CGameSettings field offsets (object offsets; +4 is the first stored byte)
pub const OFF_MUSIC: usize = 0x08;
pub const OFF_SOUND: usize = 0x0C;
pub const OFF_QUALITY: usize = 0x1C;
pub const OFF_RESOLUTION: usize = 0x20;
pub const OFF_ANTIALIAS: usize = 0x24;
const OFF_PLAYER: usize = 0x40; // 2 x 0x1C per-player blocks
const PLAYER_STRIDE: usize = 0x1C;
const P_VIBRATION: usize = 0x02;
const P_INVERT_Y: usize = 0x14;
const OFF_KV: usize = 0x78; // 64 x (key[32], value[32])
const KV_COUNT: usize = 64;
const OFF_PROFILE_INFO: usize = 0x1078;
const OFF_BINDINGS: usize = 0x10FC; // 5 x (type, id, 64 x (action[32], input[32]))
const BIND_BLOCKS: usize = 5;
const BIND_STRIDE: usize = 0x1008;
const BIND_ENTRIES: usize = 64;

/// Bob Jenkins' lookup2 hash, as used by the game for save checksums.
pub fn lookup2(k: &[u8], initval: u32) -> u32 {
    fn mix(a: &mut u32, b: &mut u32, c: &mut u32) {
        *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> 13);
        *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << 8);
        *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> 13);
        *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> 12);
        *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << 16);
        *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> 5);
        *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> 3);
        *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << 10);
        *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> 15);
    }
    let (mut a, mut b, mut c) = (0x9e37_79b9u32, 0x9e37_79b9u32, initval);
    let mut i = 0;
    let u = |o: usize| u32::from_le_bytes([k[o], k[o + 1], k[o + 2], k[o + 3]]);
    while k.len() - i >= 12 {
        a = a.wrapping_add(u(i));
        b = b.wrapping_add(u(i + 4));
        c = c.wrapping_add(u(i + 8));
        mix(&mut a, &mut b, &mut c);
        i += 12;
    }
    c = c.wrapping_add(k.len() as u32);
    for (j, &byte) in k[i..].iter().enumerate() {
        let v = byte as u32;
        match j {
            0..=3 => a = a.wrapping_add(v << (8 * j)),
            4..=7 => b = b.wrapping_add(v << (8 * (j - 4))),
            _ => c = c.wrapping_add(v << (8 * (j - 7))),
        }
    }
    mix(&mut a, &mut b, &mut c);
    c
}

#[derive(Clone)]
pub struct SaveFile {
    header: Vec<u8>,
    pub raw: Vec<u8>,
    /// position of the settings size dword in `raw`; object offset N is at base + N
    base: usize,
}

fn rd32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn put_cstr(dst: &mut [u8], s: &str) {
    dst.fill(0);
    let n = s.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);
}

impl SaveFile {
    pub fn parse(file: &[u8]) -> Result<SaveFile, String> {
        if file.len() < HDR_LEN + CMP_HDR {
            return Err("file too small".into());
        }
        let c = &file[HDR_LEN..];
        if &c[0..4] != b"CMP1" {
            return Err("not a Toy Story 3 save (no CMP1 block)".into());
        }
        let raw_n = rd32(c, 4) as usize;
        let comp_n = rd32(c, 8) as usize;
        if CMP_HDR + comp_n > c.len() || raw_n > 16 << 20 {
            return Err("CMP1 block truncated".into());
        }
        let comp = &c[CMP_HDR..CMP_HDR + comp_n];
        if lookup2(comp, 0) != rd32(c, 0x10) {
            return Err("compressed data checksum mismatch".into());
        }
        let mut raw = Vec::with_capacity(raw_n);
        ZlibDecoder::new(comp)
            .read_to_end(&mut raw)
            .map_err(|e| format!("decompress failed: {e}"))?;
        if raw.len() != raw_n || lookup2(&raw, 0) != rd32(c, 0xC) {
            return Err("save data checksum mismatch".into());
        }
        let base = find_settings(&raw).ok_or("game settings block not found")?;
        Ok(SaveFile { header: file[..HDR_LEN].to_vec(), raw, base })
    }

    pub fn build(&self) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&self.raw).unwrap();
        let comp = enc.finish().unwrap();
        let block = CMP_HDR + comp.len();
        let padded = (block + 15) & !15;
        let mut out = self.header.clone();
        out[0x84..0x88].copy_from_slice(&(padded as u32).to_le_bytes());
        out.extend_from_slice(b"CMP1");
        out.extend_from_slice(&(self.raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&lookup2(&self.raw, 0).to_le_bytes());
        out.extend_from_slice(&lookup2(&comp, 0).to_le_bytes());
        out.extend_from_slice(&comp);
        out.resize(HDR_LEN + padded, 0);
        out
    }

    fn at(&self, off: usize) -> usize {
        self.base + off
    }
    pub fn f32(&self, off: usize) -> f32 {
        f32::from_le_bytes(self.raw[self.at(off)..self.at(off) + 4].try_into().unwrap())
    }
    pub fn set_f32(&mut self, off: usize, v: f32) {
        let o = self.at(off);
        self.raw[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&self, off: usize) -> i32 {
        rd32(&self.raw, self.at(off)) as i32
    }
    pub fn set_i32(&mut self, off: usize, v: i32) {
        let o = self.at(off);
        self.raw[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn u8(&self, off: usize) -> u8 {
        self.raw[self.at(off)]
    }
    fn set_u8(&mut self, off: usize, v: u8) {
        let o = self.at(off);
        self.raw[o] = v;
    }

    /// Vibration: 1 = on. Stored per controller slot; the menu edits slot 0 normally.
    pub fn vibration(&self) -> bool {
        self.u8(OFF_PLAYER + P_VIBRATION) != 0
    }
    pub fn set_vibration(&mut self, on: bool) {
        for p in 0..2 {
            self.set_u8(OFF_PLAYER + p * PLAYER_STRIDE + P_VIBRATION, on as u8);
        }
    }
    pub fn invert_y(&self) -> bool {
        self.u8(OFF_PLAYER + P_INVERT_Y) != 0
    }
    pub fn set_invert_y(&mut self, on: bool) {
        for p in 0..2 {
            self.set_u8(OFF_PLAYER + p * PLAYER_STRIDE + P_INVERT_Y, on as u8);
        }
    }

    pub fn kv_get(&self, key: &str) -> Option<String> {
        (0..KV_COUNT).find_map(|i| {
            let o = self.at(OFF_KV + i * 0x40);
            let k = cstr(&self.raw[o..o + 0x20]);
            (!k.is_empty() && k.eq_ignore_ascii_case(key)).then(|| cstr(&self.raw[o + 0x20..o + 0x40]))
        })
    }
    /// Same rules as the game's CGameSettings::SetValue: existing key (case-insensitive),
    /// otherwise the last empty slot.
    pub fn kv_set(&mut self, key: &str, val: &str) -> Result<(), String> {
        let mut slot = None;
        let mut empty = None;
        for i in 0..KV_COUNT {
            let o = self.at(OFF_KV + i * 0x40);
            let k = cstr(&self.raw[o..o + 0x20]);
            if !k.is_empty() && k.eq_ignore_ascii_case(key) {
                slot = Some(i);
                break;
            }
            if k.is_empty() {
                empty = Some(i);
            }
        }
        let i = match (slot, empty) {
            (Some(i), _) => i,
            (None, Some(i)) => {
                let o = self.at(OFF_KV + i * 0x40);
                put_cstr(&mut self.raw[o..o + 0x20], key);
                i
            }
            (None, None) => return Err("settings key table is full".into()),
        };
        let o = self.at(OFF_KV + i * 0x40 + 0x20);
        put_cstr(&mut self.raw[o..o + 0x20], val);
        Ok(())
    }

    /// Mouse sensitivity 1..20, None = never changed (game default 10).
    pub fn mouse_speed(&self) -> Option<i32> {
        self.kv_get("MouseSpeed").and_then(|v| v.trim().parse().ok()).filter(|&v| v != 0)
    }
    pub fn set_mouse_speed(&mut self, v: i32) -> Result<(), String> {
        self.kv_set("MouseSpeed", &v.clamp(1, 20).to_string())
    }

    /// Keyboard bindings (action, input) if the player ever saved a custom layout.
    pub fn keyboard_bindings(&self) -> Option<Vec<(String, String)>> {
        let blk = self.keyboard_block()?;
        let mut v = Vec::new();
        for e in 0..BIND_ENTRIES {
            let o = self.at(blk + 8 + e * 0x40);
            let a = cstr(&self.raw[o..o + 0x20]);
            if !a.is_empty() {
                v.push((a, cstr(&self.raw[o + 0x20..o + 0x40])));
            }
        }
        Some(v)
    }
    fn block_hdr(&self, b: usize) -> (i32, i32) {
        let off = OFF_BINDINGS + b * BIND_STRIDE;
        (self.i32(off), self.i32(off + 4))
    }
    fn keyboard_block(&self) -> Option<usize> {
        (0..BIND_BLOCKS)
            .find(|&b| self.block_hdr(b) == (0, 0))
            .map(|b| OFF_BINDINGS + b * BIND_STRIDE)
    }
    pub fn set_keyboard_bindings(&mut self, binds: &[(String, String)]) -> Result<(), String> {
        let blk = match self.keyboard_block() {
            Some(b) => b,
            None => {
                let b = (0..BIND_BLOCKS)
                    .find(|&b| self.block_hdr(b) == (-1, -1))
                    .ok_or("no free key binding block in the save")?;
                OFF_BINDINGS + b * BIND_STRIDE
            }
        };
        self.set_i32(blk, 0);
        self.set_i32(blk + 4, 0);
        let start = self.at(blk + 8);
        self.raw[start..start + BIND_ENTRIES * 0x40].fill(0);
        for (e, (a, k)) in binds.iter().enumerate().take(BIND_ENTRIES) {
            let o = start + e * 0x40;
            put_cstr(&mut self.raw[o..o + 0x20], a);
            put_cstr(&mut self.raw[o + 0x20..o + 0x40], k);
        }
        Ok(())
    }

    /// Profile summary shown in the game's profile list: (date, last level).
    pub fn profile_info(&self) -> (String, String) {
        let o = self.at(OFF_PROFILE_INFO);
        let mut parts = Vec::new();
        let mut s = String::new();
        for &c in &self.raw[o..o + 0x84] {
            if c == 0 || c == 0xFF {
                if !s.is_empty() {
                    parts.push(std::mem::take(&mut s));
                }
            } else {
                s.push(c as char);
            }
        }
        let date = parts.iter().find(|p| p.matches('.').count() == 2).cloned().unwrap_or_default();
        let level = cstr(&self.header[4..0x14]);
        (date, level)
    }
}

fn find_settings(raw: &[u8]) -> Option<usize> {
    let size = SETTINGS_SIZE.to_le_bytes();
    let mut first = None;
    for p in 4..raw.len().saturating_sub(SETTINGS_SIZE as usize + 4) {
        if raw[p..p + 4] == size {
            if rd32(raw, p - 4) == SETTINGS_TAG {
                return Some(p);
            }
            let m = f32::from_le_bytes(raw[p + 8..p + 12].try_into().unwrap());
            let s = f32::from_le_bytes(raw[p + 12..p + 16].try_into().unwrap());
            if first.is_none() && (0.0..=1.0).contains(&m) && (0.0..=1.0).contains(&s) {
                first = Some(p);
            }
        }
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../re/save/sample_savedata_1");
    const SAMPLE_KB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../re/save/after_kb.bin");

    /// The sample saves are real game saves and are not shipped with the source;
    /// the tests that need them are skipped when they are absent.
    fn sample(p: &str) -> Option<Vec<u8>> {
        let r = std::fs::read(p).ok();
        if r.is_none() {
            eprintln!("skipped: sample save {p} not present");
        }
        r
    }

    #[test]
    fn parse_and_values() {
        let Some(f) = sample(SAMPLE) else { return };
        let s = SaveFile::parse(&f).unwrap();
        assert!((s.f32(OFF_MUSIC) - 0.869).abs() < 0.001);
        assert!((s.f32(OFF_SOUND) - 0.916).abs() < 0.001);
        assert_eq!(s.i32(OFF_QUALITY), 2);
        assert_eq!(s.i32(OFF_RESOLUTION), 0);
        assert_eq!(s.i32(OFF_ANTIALIAS), 0);
        assert!(s.kv_get("host").is_some());
        assert_eq!(s.mouse_speed(), None);
        assert!(s.keyboard_bindings().is_none());
        let (date, level) = s.profile_info();
        assert_eq!(date, "16.12.2026");
        assert_eq!(level, "wtwii_town");
    }

    #[test]
    fn roundtrip_rebuild() {
        let Some(f) = sample(SAMPLE) else { return };
        let mut s = SaveFile::parse(&f).unwrap();
        s.set_f32(OFF_MUSIC, 0.5);
        s.set_mouse_speed(15).unwrap();
        let out = s.build();
        let t = SaveFile::parse(&out).unwrap();
        assert_eq!(t.f32(OFF_MUSIC), 0.5);
        assert_eq!(t.mouse_speed(), Some(15));
        assert_eq!(rd32(&out, 0x84) as usize, out.len() - HDR_LEN);
        assert_eq!(t.kv_get("host"), s.kv_get("host"));
    }

    #[test]
    fn keyboard_block_from_game() {
        let Some(f) = sample(SAMPLE_KB) else { return };
        let s = SaveFile::parse(&f).unwrap();
        let kb = s.keyboard_bindings().unwrap();
        assert_eq!(kb[4], ("PC_JUMP".to_string(), "J".to_string()));
        assert_eq!(kb.len(), 19);
        // writing the same layout into the original save gives identical bytes
        let mut o = SaveFile::parse(&std::fs::read(SAMPLE).unwrap()).unwrap();
        o.set_keyboard_bindings(&kb).unwrap();
        let a = o.base + OFF_BINDINGS;
        let b = s.base + OFF_BINDINGS;
        assert_eq!(&o.raw[a..a + BIND_BLOCKS * BIND_STRIDE], &s.raw[b..b + BIND_BLOCKS * BIND_STRIDE]);
    }

    #[test]
    fn lookup2_matches_file() {
        let Some(f) = sample(SAMPLE) else { return };
        assert_eq!(rd32(&f, HDR_LEN + 0xC), 0x6b03ae6e);
    }
}
