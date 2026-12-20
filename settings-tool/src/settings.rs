//! Reading and writing one set of settings (a profile save + the mod's ini).

use crate::ini::Ini;
use crate::keys;
use crate::locate::{self, Install};
use crate::save::*;
use std::path::{Path, PathBuf};

pub const MOD_INI: &str = "TS3VoiceVolume.ini";
pub const VOICE_MAX: f32 = 5.0 / 3.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Values {
    pub music: f32,
    pub sound: f32,
    /// voice slider 0..1 (mod), None when the mod is not installed
    pub voice: Option<f32>,
    pub resolution: i32,
    pub antialias: bool,
    /// 0 low, 1 medium, 2 high
    pub quality: i32,
    pub mouse: i32,
    pub vibration: bool,
    pub invert_y: bool,
    pub keys: Vec<(String, String)>,
}

pub struct Profile {
    pub path: PathBuf,
    pub save: SaveFile,
}

impl Profile {
    pub fn load(path: &Path) -> Result<Profile, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let save = SaveFile::parse(&data).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Profile { path: path.to_path_buf(), save })
    }

    pub fn label(&self) -> String {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        let n = name.trim_start_matches("savedata_");
        let (date, level) = self.save.profile_info();
        let mut s = format!("Profile {n}");
        if !date.is_empty() {
            s += &format!(" - {date}");
        }
        if !level.is_empty() {
            s += &format!(" ({level})");
        }
        s
    }
}

pub fn read_values(p: &Profile, game_dir: Option<&Path>) -> Values {
    let s = &p.save;
    let voice = game_dir.and_then(|g| Ini::load(&g.join(MOD_INI))).map(|ini| {
        ini.get("VoiceVolume", "Voice").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.75).clamp(0.0, 1.0)
    });
    Values {
        music: s.f32(OFF_MUSIC).clamp(0.0, 1.0),
        sound: s.f32(OFF_SOUND).clamp(0.0, 1.0),
        voice,
        resolution: s.i32(OFF_RESOLUTION),
        antialias: s.i32(OFF_ANTIALIAS) == 0,
        quality: s.i32(OFF_QUALITY).clamp(0, 2),
        mouse: s.mouse_speed().unwrap_or(10),
        vibration: s.vibration(),
        invert_y: s.invert_y(),
        keys: keys::normalize(s.keyboard_bindings()),
    }
}

/// The game's resolution list as exported by the Voice Volume mod (1.1.0+).
pub fn modes(game_dir: Option<&Path>) -> Vec<String> {
    game_dir
        .and_then(|g| Ini::load(&g.join(MOD_INI)))
        .and_then(|ini| ini.get("Display", "Modes"))
        .map(|m| m.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default()
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}-{:02}-{:02} UTC", rem / 3600, rem / 60 % 60, rem % 60)
}

/// Backups go next to the save folder: the game treats every file in
/// savedata/ whose name contains "savedata" as a profile.
pub fn backup_dir(save_file: &Path) -> PathBuf {
    save_file.parent().and_then(Path::parent).unwrap_or(Path::new(".")).join("TS3Settings backups")
}

/// Write `v` into the profile at `path` (re-read from disk first) and the mod ini.
pub fn write(path: &Path, game_dir: Option<&Path>, v: &Values) -> Result<String, String> {
    let original = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut s = SaveFile::parse(&original)?;
    s.set_f32(OFF_MUSIC, v.music.clamp(0.0, 1.0));
    s.set_f32(OFF_SOUND, v.sound.clamp(0.0, 1.0));
    s.set_i32(OFF_RESOLUTION, v.resolution.max(0));
    s.set_i32(OFF_ANTIALIAS, if v.antialias { 0 } else { 1 });
    s.set_i32(OFF_QUALITY, v.quality.clamp(0, 2));
    s.set_mouse_speed(v.mouse)?;
    s.set_vibration(v.vibration);
    s.set_invert_y(v.invert_y);
    let current_keys = keys::normalize(s.keyboard_bindings());
    if s.keyboard_bindings().is_some() || v.keys != current_keys {
        s.set_keyboard_bindings(&v.keys)?;
    }
    let out = s.build();
    SaveFile::parse(&out).map_err(|e| format!("internal check failed, nothing written: {e}"))?;

    let bdir = backup_dir(path);
    std::fs::create_dir_all(&bdir).map_err(|e| format!("{}: {e}", bdir.display()))?;
    let name = path.file_name().unwrap().to_string_lossy();
    let bak = bdir.join(format!("{name} {}", timestamp()));
    std::fs::write(&bak, &original).map_err(|e| format!("{}: {e}", bak.display()))?;

    let tmp = path.with_file_name(".ts3settings.tmp");
    std::fs::write(&tmp, &out).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))?;

    if let (Some(g), Some(voice)) = (game_dir, v.voice) {
        let ip = g.join(MOD_INI);
        if let Some(mut ini) = Ini::load(&ip) {
            ini.set("VoiceVolume", "Voice", &format!("{voice:.3}"));
            // the tool sets Music/Sound explicitly: no one-time 75% lowering afterwards
            ini.set("VoiceVolume", "OldDefaultsLowered", "1");
            ini.save(&ip).map_err(|e| format!("{}: {e}", ip.display()))?;
        }
    }
    Ok(bak.display().to_string())
}

pub fn profiles_of(inst: &Install) -> Vec<Result<Profile, String>> {
    inst.save_dir.as_deref().map(locate::profiles).unwrap_or_default().iter().map(|p| Profile::load(p)).collect()
}

pub fn game_running() -> bool {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else { return false };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        let n = p.name().to_string_lossy().to_ascii_lowercase();
        n.starts_with("game-ts3")
    })
}
