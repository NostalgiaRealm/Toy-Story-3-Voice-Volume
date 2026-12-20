//! Minimal INI access that keeps comments and layout (TS3VoiceVolume.ini).

use std::path::Path;

pub struct Ini {
    lines: Vec<String>,
}

impl Ini {
    pub fn load(p: &Path) -> Option<Ini> {
        let t = std::fs::read_to_string(p).ok()?;
        Some(Ini { lines: t.lines().map(str::to_string).collect() })
    }

    fn find(&self, section: &str, key: &str) -> (Option<usize>, Option<usize>) {
        let mut in_sec = false;
        let mut sec_end = None;
        for (i, l) in self.lines.iter().enumerate() {
            let t = l.trim();
            if t.starts_with('[') {
                in_sec = t.trim_matches(|c| c == '[' || c == ']').eq_ignore_ascii_case(section);
                if in_sec {
                    sec_end = Some(i + 1);
                }
                continue;
            }
            if in_sec {
                if !t.is_empty() && !t.starts_with(';') {
                    sec_end = Some(i + 1);
                }
                if let Some((k, _)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case(key) {
                        return (Some(i), sec_end);
                    }
                }
            }
        }
        (None, sec_end)
    }

    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        let (i, _) = self.find(section, key);
        i.and_then(|i| self.lines[i].split_once('=').map(|(_, v)| v.trim().to_string()))
    }

    pub fn set(&mut self, section: &str, key: &str, val: &str) {
        let line = format!("{key}={val}");
        match self.find(section, key) {
            (Some(i), _) => self.lines[i] = line,
            (None, Some(end)) => self.lines.insert(end, line),
            (None, None) => {
                self.lines.push(format!("[{section}]"));
                self.lines.push(line);
            }
        }
    }

    pub fn save(&self, p: &Path) -> std::io::Result<()> {
        let mut t = self.lines.join("\r\n");
        t.push_str("\r\n");
        std::fs::write(p, t)
    }
}
