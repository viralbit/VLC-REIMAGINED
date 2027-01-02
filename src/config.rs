//! Tiny settings file in %APPDATA%\BitPlay\config.txt (key=value lines).

use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub volume: f64,
    pub boost: bool,
    pub flip: bool,
    pub pinned: Vec<String>,
    pub recent: Vec<String>,
    pub last_dir: Option<String>,
}

pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("BitPlay"))
}

impl Config {
    pub fn load() -> Self {
        let mut c = Config {
            volume: 100.0,
            boost: true,
            flip: false,
            pinned: vec![],
            recent: vec![],
            last_dir: None,
        };
        if let Some(text) = dir().and_then(|d| std::fs::read_to_string(d.join("config.txt")).ok()) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k {
                        "volume" => {
                            if let Ok(x) = v.parse() {
                                c.volume = x;
                            }
                        }
                        "boost" => c.boost = v == "1",
                        "flip" => c.flip = v == "1",
                        "pin" => c.pinned.push(v.to_string()),
                        "recent" => c.recent.push(v.to_string()),
                        "dir" => c.last_dir = Some(v.to_string()),
                        _ => {}
                    }
                }
            }
        }
        c
    }

    pub fn save(&self) {
        let Some(d) = dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        let mut s = format!(
            "volume={}\nboost={}\nflip={}\n",
            self.volume,
            self.boost as u8,
            self.flip as u8
        );
        if let Some(l) = &self.last_dir {
            s.push_str(&format!("dir={l}\n"));
        }
        for p in &self.pinned {
            s.push_str(&format!("pin={p}\n"));
        }
        for r in &self.recent {
            s.push_str(&format!("recent={r}\n"));
        }
        let _ = std::fs::write(d.join("config.txt"), s);
    }

    pub fn add_recent(&mut self, p: &str) {
        self.recent.retain(|r| r != p);
        self.recent.insert(0, p.to_string());
        self.recent.truncate(30);
    }
}
