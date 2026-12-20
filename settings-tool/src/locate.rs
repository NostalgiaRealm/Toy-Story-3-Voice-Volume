//! Find Toy Story 3 installs: the save folder (profiles) and the game folder
//! (Game-TS3.exe + TS3VoiceVolume.ini). On Linux this scans Wine prefixes
//! (Lutris, Steam/Proton, Bottles, Heroic, PlayOnLinux, ~/.wine).

use std::path::{Path, PathBuf};

pub const SAVE_REL: [&str; 3] = ["Disney Interactive Studios", "Toy Story 3", "savedata"];

fn save_under(docs: &Path) -> PathBuf {
    SAVE_REL.iter().fold(docs.to_path_buf(), |p, c| p.join(c))
}
const GAME_REL: &str = "Program Files (x86)/Disney Interactive Studios/Toy Story 3";
const GAME_REL32: &str = "Program Files/Disney Interactive Studios/Toy Story 3";

#[derive(Clone, Debug, PartialEq)]
pub struct Install {
    pub label: String,
    pub save_dir: Option<PathBuf>,
    pub game_dir: Option<PathBuf>,
}

pub fn profiles(save_dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(save_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("savedata_") && !n.contains('.'))
        })
        .collect();
    v.sort();
    v
}

pub fn is_game_dir(p: &Path) -> bool {
    p.join("Game-TS3.exe").is_file()
}

/// Game folder from a save folder inside a Wine prefix (…/drive_c/users/x/Documents/…).
fn prefix_of(p: &Path) -> Option<PathBuf> {
    p.ancestors().find(|a| a.file_name().is_some_and(|n| n == "drive_c")).map(|d| d.parent().unwrap().to_path_buf())
}

/// InstallPath from a Wine prefix's system.reg, mapped to a Linux path.
fn reg_install_path(prefix: &Path) -> Option<PathBuf> {
    let reg = std::fs::read_to_string(prefix.join("system.reg")).ok()?;
    let mut in_key = false;
    for l in reg.lines() {
        if l.starts_with('[') {
            in_key = l.to_ascii_lowercase().contains("disney interactive studios\\\\ts3]");
            continue;
        }
        if in_key && l.starts_with("\"InstallPath\"=") {
            let v = l.split_once('=')?.1.trim_matches('"').replace("\\\\", "\\");
            let rest = v.get(3..)?.replace('\\', "/");
            let drive = v.chars().next()?.to_ascii_lowercase();
            let p = prefix.join("dosdevices").join(format!("{drive}:")).join(&rest);
            let p2 = prefix.join("drive_c").join(&rest);
            return [p2, p].into_iter().find(|p| is_game_dir(p));
        }
    }
    None
}

fn game_dir_for_prefix(prefix: &Path) -> Option<PathBuf> {
    reg_install_path(prefix).or_else(|| {
        [GAME_REL, GAME_REL32].iter().map(|r| prefix.join("drive_c").join(r)).find(|p| is_game_dir(p))
    })
}

fn save_dirs_in_prefix(prefix: &Path) -> Vec<PathBuf> {
    let users = prefix.join("drive_c/users");
    let mut v = Vec::new();
    for e in std::fs::read_dir(&users).into_iter().flatten().flatten() {
        for docs in ["Documents", "My Documents"] {
            let p = save_under(&e.path().join(docs));
            if p.is_dir() {
                v.push(p);
            }
        }
    }
    v
}

#[cfg(not(windows))]
fn candidate_prefixes() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let Some(home) = dirs::home_dir() else { return v };
    let mut add_children = |dir: PathBuf, sub: &str| {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            v.push(e.path().join(sub));
        }
    };
    add_children(home.join("Games"), "");
    add_children(home.join("Games/Heroic/Prefixes"), "");
    add_children(home.join(".local/share/bottles/bottles"), "");
    add_children(home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"), "");
    add_children(home.join(".PlayOnLinux/wineprefix"), "");
    let mut steam_libs = vec![
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    for s in steam_libs.clone() {
        if let Ok(t) = std::fs::read_to_string(s.join("steamapps/libraryfolders.vdf")) {
            for l in t.lines() {
                let l = l.trim();
                if let Some(rest) = l.strip_prefix("\"path\"") {
                    steam_libs.push(PathBuf::from(rest.trim().trim_matches('"').replace("\\\\", "\\")));
                }
            }
        }
    }
    for s in steam_libs {
        add_children(s.join("steamapps/compatdata"), "pfx");
    }
    // Lutris game configs name their prefix explicitly
    for cfg in [home.join(".local/share/lutris/games"), home.join(".config/lutris/games")] {
        for e in std::fs::read_dir(&cfg).into_iter().flatten().flatten() {
            if let Ok(t) = std::fs::read_to_string(e.path()) {
                for l in t.lines() {
                    if let Some(p) = l.trim().strip_prefix("prefix:") {
                        let p = p.trim().trim_matches(|c| c == '\'' || c == '"');
                        v.push(PathBuf::from(p.replace('~', &home.to_string_lossy())));
                    }
                }
            }
        }
    }
    v.push(home.join(".wine"));
    v
}

pub fn detect() -> Vec<Install> {
    let mut out: Vec<Install> = Vec::new();
    let mut push = |i: Install| {
        if !out.iter().any(|o| o.save_dir == i.save_dir && o.game_dir == i.game_dir) {
            out.push(i);
        }
    };

    // the tool placed in the game folder
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let here = exe_dir.filter(|d| is_game_dir(d));

    #[cfg(windows)]
    {
        let docs = dirs::document_dir().map(|d| save_under(&d));
        let game = here.clone().or_else(win_registry_game_dir);
        push(Install {
            label: "This PC".into(),
            save_dir: docs.filter(|d| d.is_dir()),
            game_dir: game,
        });
    }

    #[cfg(not(windows))]
    {
        if let Some(g) = &here {
            if let Some(pfx) = prefix_of(g) {
                for s in save_dirs_in_prefix(&pfx) {
                    push(Install { label: pfx.display().to_string(), save_dir: Some(s), game_dir: Some(g.clone()) });
                }
            }
        }
        let mut seen = Vec::new();
        for pfx in candidate_prefixes() {
            let pfx = pfx.canonicalize().unwrap_or(pfx);
            if seen.contains(&pfx) || !pfx.join("drive_c").is_dir() {
                continue;
            }
            seen.push(pfx.clone());
            let game = game_dir_for_prefix(&pfx);
            let saves = save_dirs_in_prefix(&pfx);
            if saves.is_empty() && game.is_none() {
                continue;
            }
            if saves.is_empty() {
                push(Install { label: pfx.display().to_string(), save_dir: None, game_dir: game.clone() });
            }
            for s in saves {
                push(Install { label: pfx.display().to_string(), save_dir: Some(s), game_dir: game.clone() });
            }
        }
    }
    let _ = prefix_of;
    out
}

/// Complete a manually chosen folder: a save folder, a game folder or a Wine prefix.
pub fn from_folder(p: &Path) -> Install {
    let label = p.display().to_string();
    if !profiles(p).is_empty() || p.ends_with("savedata") {
        let game = prefix_of(p).and_then(|pfx| game_dir_for_prefix(&pfx));
        return Install { label, save_dir: Some(p.to_path_buf()), game_dir: game };
    }
    if is_game_dir(p) {
        let save = prefix_of(p).and_then(|pfx| save_dirs_in_prefix(&pfx).into_iter().next());
        #[cfg(windows)]
        let save = save.or_else(|| dirs::document_dir().map(|d| save_under(&d)).filter(|d| d.is_dir()));
        return Install { label, save_dir: save, game_dir: Some(p.to_path_buf()) };
    }
    if p.join("drive_c").is_dir() {
        return Install {
            label,
            save_dir: save_dirs_in_prefix(p).into_iter().next(),
            game_dir: game_dir_for_prefix(p),
        };
    }
    Install { label, save_dir: None, game_dir: None }
}

#[cfg(windows)]
fn win_registry_game_dir() -> Option<PathBuf> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let hk = RegKey::predef(HKEY_LOCAL_MACHINE);
    for k in ["SOFTWARE\\WOW6432Node\\Disney Interactive Studios\\TS3", "SOFTWARE\\Disney Interactive Studios\\TS3"] {
        if let Ok(key) = hk.open_subkey(k) {
            if let Ok(p) = key.get_value::<String, _>("InstallPath") {
                let p = PathBuf::from(p);
                if is_game_dir(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}
