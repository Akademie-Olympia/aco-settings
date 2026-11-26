//! Small "key = value" settings files below ~/.config/aco (screenshot.conf,
//! workspaces.conf, windows.conf). They are read by shell scripts and Lua, so
//! the format stays this simple; writes replace the file atomically.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::sys;

pub struct Conf {
    path: PathBuf,
    header: &'static str,
    values: BTreeMap<String, String>,
}

impl Conf {
    /// Load `~/.config/aco/<name>`; a missing file is an empty one.
    pub fn load(name: &str, header: &'static str) -> Self {
        let path = sys::config_home().join("aco").join(name);
        let values = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter_map(|line| line.split_once('='))
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .collect();
        Self {
            path,
            header,
            values,
        }
    }

    pub fn get(&self, key: &str, default: &str) -> String {
        self.values
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    }

    /// Set a value and save at once. Values never contain line breaks.
    pub fn set(&mut self, key: &str, value: &str) -> std::io::Result<()> {
        let clean: String = value.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        self.values.insert(key.to_owned(), clean);
        self.save()
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut text = format!("# {}\n", self.header);
        for (key, value) in &self.values {
            text.push_str(&format!("{key} = {value}\n"));
        }
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.path)
    }
}
