//! TS3Settings: change Toy Story 3 (PC, 2010) settings outside the game.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod ini;
mod keys;
mod locate;
mod save;
mod settings;

use eframe::egui;
use locate::Install;
use settings::{Profile, Values};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
        }
        std::process::exit(cli(&args));
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Toy Story 3 Settings {VERSION}"))
            .with_inner_size([720.0, 760.0])
            .with_min_inner_size([560.0, 480.0]),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("TS3Settings", opts, Box::new(|_cc| Ok(Box::new(App::new())))) {
        eprintln!("TS3Settings: {e}");
        std::process::exit(1);
    }
}

// ------------------------------------------------------------------ CLI

fn usage() -> &'static str {
    "TS3Settings - Toy Story 3 (PC) settings editor

Without arguments the window opens. Command line:
  TS3Settings --list [--save-dir DIR] [--game-dir DIR]
  TS3Settings [--save-dir DIR] [--game-dir DIR] [--profile N|all] --set NAME=VALUE ...

  NAME = music | sound | voice   (0-100)
         resolution            (WxH from the game's list, or list index)
         antialias             (on|off)
         quality               (low|medium|high)
         mouse                 (1-20)
         vibration | inverty   (on|off)
         key.ACTION            (key name, e.g. key.PC_JUMP=SPACE, key.PC_QUEST=SHIFT+Q)
         keys                  (default)"
}

fn cli(args: &[String]) -> i32 {
    let mut save_dir = None;
    let mut game_dir = None;
    let mut profile = None;
    let mut sets = Vec::new();
    let mut list = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--list" => list = true,
            "--save-dir" => save_dir = it.next().map(PathBuf::from),
            "--game-dir" => game_dir = it.next().map(PathBuf::from),
            "--profile" => profile = it.next().cloned(),
            "--set" => sets.extend(it.next().cloned()),
            "-h" | "--help" | "/?" => {
                println!("{}", usage());
                return 0;
            }
            _ => {
                eprintln!("unknown argument: {a}\n\n{}", usage());
                return 2;
            }
        }
    }
    let inst = if save_dir.is_some() || game_dir.is_some() {
        let mut i = save_dir.as_deref().map(locate::from_folder).unwrap_or(Install { label: String::new(), save_dir: None, game_dir: None });
        if let Some(g) = game_dir {
            i.game_dir = Some(g);
        }
        if i.game_dir.is_none() {
            if let Some(s) = save_dir {
                i.save_dir = Some(s);
            }
        }
        i
    } else {
        match locate::detect().into_iter().find(|i| i.save_dir.is_some()) {
            Some(i) => i,
            None => {
                eprintln!("no Toy Story 3 save folder found; use --save-dir");
                return 1;
            }
        }
    };
    println!("save folder: {}", inst.save_dir.as_ref().map(|p| p.display().to_string()).unwrap_or("-".into()));
    println!("game folder: {}", inst.game_dir.as_ref().map(|p| p.display().to_string()).unwrap_or("-".into()));
    let modes = settings::modes(inst.game_dir.as_deref());
    let mut rc = 0;
    for p in settings::profiles_of(&inst) {
        let p = match p {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{e}");
                rc = 1;
                continue;
            }
        };
        let n = p.path.file_name().unwrap().to_string_lossy().trim_start_matches("savedata_").to_string();
        if let Some(sel) = &profile {
            if sel != "all" && *sel != n {
                continue;
            }
        } else if !list && !sets.is_empty() && settings::profiles_of(&inst).len() > 1 {
            eprintln!("several profiles: choose one with --profile N or --profile all");
            return 2;
        }
        let mut v = settings::read_values(&p, inst.game_dir.as_deref());
        if list || sets.is_empty() {
            print_values(&p, &v, &modes);
            continue;
        }
        for s in &sets {
            if let Err(e) = apply_set(&mut v, s, &modes) {
                eprintln!("{s}: {e}");
                return 2;
            }
        }
        match settings::write(&p.path, inst.game_dir.as_deref(), &v) {
            Ok(bak) => {
                println!("saved {} (backup: {bak})", p.path.display());
                print_values(&Profile::load(&p.path).unwrap(), &settings::read_values(&Profile::load(&p.path).unwrap(), inst.game_dir.as_deref()), &modes);
            }
            Err(e) => {
                eprintln!("{e}");
                rc = 1;
            }
        }
    }
    rc
}

fn onoff(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

fn print_values(p: &Profile, v: &Values, modes: &[String]) {
    println!("{}", p.label());
    println!("  music      {:.0}%", v.music * 100.0);
    println!("  sound      {:.0}%", v.sound * 100.0);
    match v.voice {
        Some(x) => println!("  voice      {:.0}% ({:.2}x original)", x * 100.0, x * settings::VOICE_MAX),
        None => println!("  voice      - (Voice Volume mod not installed)"),
    }
    let res = modes.get(v.resolution as usize).cloned().unwrap_or(format!("mode #{}", v.resolution));
    println!("  resolution {res} (index {})", v.resolution);
    println!("  antialias  {}", onoff(v.antialias));
    println!("  quality    {}", ["low", "medium", "high"][v.quality as usize]);
    println!("  mouse      {}", v.mouse);
    println!("  vibration  {}", onoff(v.vibration));
    println!("  inverty    {}", onoff(v.invert_y));
    for (a, k) in &v.keys {
        println!("  key.{a:<22}{k}");
    }
}

fn apply_set(v: &mut Values, s: &str, modes: &[String]) -> Result<(), String> {
    let (k, val) = s.split_once('=').ok_or("expected NAME=VALUE")?;
    let k = k.trim().to_ascii_lowercase();
    let val = val.trim();
    let pct = || -> Result<f32, String> {
        let x: f32 = val.trim_end_matches('%').parse().map_err(|_| "expected 0-100")?;
        if !(0.0..=100.0).contains(&x) {
            return Err("expected 0-100".into());
        }
        Ok(x / 100.0)
    };
    let flag = || -> Result<bool, String> {
        match val.to_ascii_lowercase().as_str() {
            "on" | "yes" | "1" | "true" => Ok(true),
            "off" | "no" | "0" | "false" => Ok(false),
            _ => Err("expected on/off".into()),
        }
    };
    match k.as_str() {
        "music" => v.music = pct()?,
        "sound" => v.sound = pct()?,
        "voice" => {
            if v.voice.is_none() {
                return Err("Voice Volume mod not found in the game folder".into());
            }
            v.voice = Some(pct()?)
        }
        "resolution" => {
            v.resolution = if let Some(i) = modes.iter().position(|m| m.eq_ignore_ascii_case(val)) {
                i as i32
            } else if let Ok(i) = val.parse::<i32>() {
                i
            } else if modes.is_empty() {
                return Err("resolution names unknown: start the game once with the Voice Volume mod 1.1.0+, or give the list index".into());
            } else {
                return Err(format!("not in the game's list: {}", modes.join(", ")));
            }
        }
        "antialias" | "aa" => v.antialias = flag()?,
        "quality" => {
            v.quality = match val.to_ascii_lowercase().as_str() {
                "low" | "0" => 0,
                "medium" | "1" => 1,
                "high" | "2" => 2,
                _ => return Err("expected low/medium/high".into()),
            }
        }
        "mouse" => {
            let m: i32 = val.parse().map_err(|_| "expected 1-20")?;
            if !(1..=20).contains(&m) {
                return Err("expected 1-20".into());
            }
            v.mouse = m;
        }
        "vibration" => v.vibration = flag()?,
        "inverty" | "invert" => v.invert_y = flag()?,
        "keys" if val.eq_ignore_ascii_case("default") => v.keys = keys::defaults(),
        _ if k.starts_with("key.") => {
            let action = s.split_once('=').unwrap().0.trim()[4..].to_ascii_uppercase();
            let key = val.to_ascii_uppercase();
            let slot = v.keys.iter_mut().find(|(a, _)| *a == action).ok_or("unknown action")?;
            if !keys::ACTIONS.iter().any(|(a, _, _, r)| *a == action && *r) {
                return Err("this action cannot be rebound".into());
            }
            if !keys::valid(&key) {
                return Err("unknown key name".into());
            }
            slot.1 = key;
        }
        _ => return Err("unknown setting".into()),
    }
    Ok(())
}

// ------------------------------------------------------------------ GUI

struct App {
    installs: Vec<Install>,
    inst: usize,
    profiles: Vec<Profile>,
    load_errors: Vec<String>,
    prof: usize,
    modes: Vec<String>,
    v: Option<Values>,
    orig: Option<Values>,
    all_profiles: bool,
    status: String,
    status_err: bool,
    running: bool,
    last_check: Instant,
}

impl App {
    fn new() -> App {
        let mut a = App {
            installs: locate::detect(),
            inst: 0,
            profiles: Vec::new(),
            load_errors: Vec::new(),
            prof: 0,
            modes: Vec::new(),
            v: None,
            orig: None,
            all_profiles: false,
            status: String::new(),
            status_err: false,
            running: settings::game_running(),
            last_check: Instant::now(),
        };
        a.installs.sort_by_key(|i| (i.save_dir.is_none(), i.game_dir.is_none()));
        a.load_install();
        a
    }

    fn cur_install(&self) -> Option<&Install> {
        self.installs.get(self.inst)
    }

    fn load_install(&mut self) {
        self.profiles.clear();
        self.load_errors.clear();
        self.prof = 0;
        let Some(inst) = self.cur_install().cloned() else {
            self.set_status("No Toy Story 3 install found. Use \"Choose folder...\" to pick the game folder, save folder or Wine prefix.", true);
            self.v = None;
            return;
        };
        self.modes = settings::modes(inst.game_dir.as_deref());
        for p in settings::profiles_of(&inst) {
            match p {
                Ok(p) => self.profiles.push(p),
                Err(e) => self.load_errors.push(e),
            }
        }
        self.load_profile();
        if inst.save_dir.is_none() {
            self.set_status("No save folder found for this install: start the game once and create a profile.", true);
        } else if self.profiles.is_empty() {
            self.set_status("No profiles yet: start the game once and create a profile.", true);
        } else if !self.load_errors.is_empty() {
            let e = self.load_errors.join("; ");
            self.set_status(&e, true);
        } else {
            self.set_status("", false);
        }
    }

    fn load_profile(&mut self) {
        let gd = self.cur_install().and_then(|i| i.game_dir.clone());
        self.v = self.profiles.get(self.prof).map(|p| settings::read_values(p, gd.as_deref()));
        self.orig = self.v.clone();
    }

    fn set_status(&mut self, s: &str, err: bool) {
        self.status = s.to_string();
        self.status_err = err;
    }

    fn save(&mut self) {
        let Some(v) = self.v.clone() else { return };
        let gd = self.cur_install().and_then(|i| i.game_dir.clone());
        let targets: Vec<PathBuf> = if self.all_profiles {
            self.profiles.iter().map(|p| p.path.clone()).collect()
        } else {
            self.profiles.get(self.prof).map(|p| vec![p.path.clone()]).unwrap_or_default()
        };
        let mut errs = Vec::new();
        for t in &targets {
            if let Err(e) = settings::write(t, gd.as_deref(), &v) {
                errs.push(e);
            }
        }
        let keep = self.prof;
        let all = self.all_profiles;
        self.load_install();
        self.prof = keep.min(self.profiles.len().saturating_sub(1));
        self.all_profiles = all;
        self.load_profile();
        if errs.is_empty() {
            let bdir = targets.first().map(|t| settings::backup_dir(t).display().to_string()).unwrap_or_default();
            self.set_status(&format!("Saved {} profile(s). Previous versions are in {bdir}", targets.len()), false);
        } else {
            self.set_status(&errs.join("; "), true);
        }
    }
}

fn pct_slider(ui: &mut egui::Ui, label: &str, val: &mut f32, hint: Option<String>) {
    ui.label(label);
    let mut p = (*val * 100.0).round();
    let r = ui.add(egui::Slider::new(&mut p, 0.0..=100.0).suffix("%").step_by(1.0).fixed_decimals(0));
    if r.changed() {
        *val = p / 100.0;
    }
    match hint {
        Some(h) => ui.label(egui::RichText::new(h).weak()),
        None => ui.label(""),
    };
    ui.end_row();
}

fn combo(ui: &mut egui::Ui, id: &str, sel: &mut i32, items: &[String], width: f32) {
    let text = items.get(*sel as usize).cloned().unwrap_or(format!("#{sel}"));
    egui::ComboBox::from_id_salt(id).width(width).selected_text(text).show_ui(ui, |ui| {
        for (i, it) in items.iter().enumerate() {
            ui.selectable_value(sel, i as i32, it);
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.last_check.elapsed() > Duration::from_secs(2) {
            self.running = settings::game_running();
            self.last_check = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(2));

        egui::Panel::bottom("bottom").show(ui, |ui| {
            ui.add_space(6.0);
            if self.running {
                ui.colored_label(egui::Color32::from_rgb(230, 120, 40), "Toy Story 3 is running. Close the game before saving: it writes its own settings when it saves.");
            }
            ui.horizontal(|ui| {
                let changed = self.v != self.orig;
                let can_save = self.v.is_some() && !self.running && (changed || self.all_profiles);
                if ui.add_enabled(can_save, egui::Button::new("  Save  ")).clicked() {
                    self.save();
                }
                if ui.add_enabled(changed, egui::Button::new("Undo changes")).clicked() {
                    self.load_install();
                }
                if self.profiles.len() > 1 {
                    ui.checkbox(&mut self.all_profiles, "Save to all profiles");
                }
            });
            if !self.status.is_empty() {
                let c = if self.status_err { egui::Color32::from_rgb(220, 80, 80) } else { ui.visuals().text_color() };
                ui.colored_label(c, &self.status);
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.body(ui));
        });
    }
}

impl App {
    fn body(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().slider_width = 240.0;
        ui.heading("Toy Story 3 Settings");
        ui.add_space(4.0);

        // ---- install / profile selection
        let mut reload = false;
        egui::Grid::new("where").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Install:");
            ui.horizontal(|ui| {
                let labels: Vec<String> = self.installs.iter().map(|i| i.label.clone()).collect();
                let mut sel = self.inst as i32;
                if !labels.is_empty() {
                    combo(ui, "install", &mut sel, &labels, 420.0);
                }
                if sel as usize != self.inst {
                    self.inst = sel as usize;
                    reload = true;
                }
                if ui.button("Choose folder...").on_hover_text("Game folder, save folder (savedata) or Wine prefix").clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_title("Toy Story 3: game folder, savedata folder or Wine prefix").pick_folder() {
                        let i = locate::from_folder(&p);
                        if i.save_dir.is_none() && i.game_dir.is_none() {
                            self.set_status("That folder has no Toy Story 3 saves or Game-TS3.exe.", true);
                        } else {
                            self.installs.push(i);
                            self.inst = self.installs.len() - 1;
                            reload = true;
                        }
                    }
                }
            });
            ui.end_row();
            if let Some(i) = self.cur_install() {
                let s = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string()).unwrap_or("not found".into());
                ui.label("Saves:");
                ui.label(egui::RichText::new(s(&i.save_dir)).small());
                ui.end_row();
                ui.label("Game:");
                ui.label(egui::RichText::new(s(&i.game_dir)).small());
                ui.end_row();
            }
            if !self.profiles.is_empty() {
                ui.label("Profile:");
                let labels: Vec<String> = self.profiles.iter().map(Profile::label).collect();
                let mut sel = self.prof as i32;
                combo(ui, "profile", &mut sel, &labels, 420.0);
                if sel as usize != self.prof {
                    self.prof = sel as usize;
                    self.load_profile();
                }
                ui.end_row();
            }
        });
        if reload {
            self.load_install();
        }
        let Some(v) = self.v.as_mut() else { return };
        ui.separator();

        // ---- graphics
        ui.heading("Graphic Settings");
        egui::Grid::new("gfx").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label("Resolution");
            if self.modes.is_empty() {
                let items: Vec<String> = (0..16).map(|i| format!("list entry {i}")).collect();
                combo(ui, "res", &mut v.resolution, &items, 200.0);
                ui.label(egui::RichText::new("Names appear after starting the game once with the Voice Volume mod 1.1.0+").weak());
            } else {
                let mut items = self.modes.clone();
                if v.resolution as usize >= items.len() {
                    v.resolution = 0;
                }
                if let Some(first) = items.first_mut() {
                    *first += "  (desktop)";
                }
                combo(ui, "res", &mut v.resolution, &items, 200.0);
                ui.label("");
            }
            ui.end_row();
            ui.label("Anti Alias");
            let mut aa = if v.antialias { 0 } else { 1 };
            combo(ui, "aa", &mut aa, &["On".into(), "Off".into()], 200.0);
            v.antialias = aa == 0;
            ui.label("");
            ui.end_row();
            ui.label("Graphic Quality");
            combo(ui, "q", &mut v.quality, &["Low".into(), "Medium".into(), "High".into()], 200.0);
            ui.label("");
            ui.end_row();
        });
        ui.separator();

        // ---- sound
        ui.heading("Sound Settings");
        egui::Grid::new("snd").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            pct_slider(ui, "Music Volume", &mut v.music, None);
            pct_slider(ui, "Sound Effect Volume", &mut v.sound, None);
            match v.voice.as_mut() {
                Some(x) => {
                    let gain = *x * settings::VOICE_MAX;
                    pct_slider(ui, "Voice Volume", x, Some(format!("{gain:.2}x original (60% = original)")));
                }
                None => {
                    ui.label("Voice Volume");
                    ui.label(egui::RichText::new("needs the Voice Volume mod in the game folder").weak());
                    ui.end_row();
                }
            }
        });
        ui.separator();

        // ---- controls
        ui.heading("Control Settings");
        egui::Grid::new("ctl").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label("Mouse Sensitivity");
            ui.add(egui::Slider::new(&mut v.mouse, 1..=20));
            ui.label(egui::RichText::new("game default 10").weak());
            ui.end_row();
            ui.label("Vibration");
            let mut vib = if v.vibration { 0 } else { 1 };
            combo(ui, "vib", &mut vib, &["On".into(), "Off".into()], 120.0);
            v.vibration = vib == 0;
            ui.label(egui::RichText::new("gamepad only").weak());
            ui.end_row();
            ui.label("Invert Y Axis");
            let mut inv = if v.invert_y { 0 } else { 1 };
            combo(ui, "inv", &mut inv, &["Yes".into(), "No".into()], 120.0);
            v.invert_y = inv == 0;
            ui.label("");
            ui.end_row();
        });
        ui.add_space(6.0);

        // ---- keyboard
        ui.horizontal(|ui| {
            ui.strong("Keyboard (Control Setup)");
            if ui.button("Default keys").clicked() {
                v.keys = keys::defaults();
            }
        });
        let key_names: Vec<String> = keys::KEYS.iter().map(|k| keys::pretty(k)).collect();
        let mut dupes = Vec::new();
        egui::Grid::new("keys").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            for (i, (action, label, _, rebind)) in keys::ACTIONS.iter().enumerate() {
                let Some(slot) = v.keys.iter_mut().find(|(a, _)| a == action) else { continue };
                ui.label(*label);
                if *rebind {
                    let shift = slot.1.starts_with("SHIFT+");
                    let base = slot.1.trim_start_matches("SHIFT+").to_string();
                    let mut idx = keys::KEYS.iter().position(|k| *k == base).map(|p| p as i32).unwrap_or(0);
                    let mut sh = shift;
                    ui.horizontal(|ui| {
                        combo(ui, &format!("key{i}"), &mut idx, &key_names, 170.0);
                        ui.checkbox(&mut sh, "with Shift");
                    });
                    let new = format!("{}{}", if sh { "SHIFT+" } else { "" }, keys::KEYS[idx as usize]);
                    if new != slot.1 {
                        slot.1 = new;
                    }
                } else {
                    ui.label(egui::RichText::new(keys::pretty(&slot.1)).weak());
                }
                ui.label("");
                ui.end_row();
            }
        });
        for (i, (a, k)) in v.keys.iter().enumerate() {
            if v.keys.iter().skip(i + 1).any(|(b, l)| l == k && b != a) {
                let label = |x: &str| keys::ACTIONS.iter().find(|(n, ..)| *n == x).map(|t| t.1).unwrap_or("");
                let other = v.keys.iter().skip(i + 1).find(|(_, l)| l == k).unwrap();
                dupes.push(format!("{} is used for both \"{}\" and \"{}\"", keys::pretty(k), label(a), label(&other.0)));
            }
        }
        for d in dupes {
            ui.colored_label(egui::Color32::from_rgb(230, 160, 40), d);
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Settings are stored per profile in the save file; Voice Volume is stored in TS3VoiceVolume.ini and applies to all profiles. Control Type (keyboard / gamepad) is chosen in the game.").weak().small());
    }
}
