//! Persisted FNR3 port and launcher settings. Work: djultra64.

use std::fs;
use std::path::{Path, PathBuf};

pub const RESOLUTIONS: [&str; 1] = ["720p"];
pub const FXAA: [&str; 2] = ["none", "fxaa"];
pub const FILTERS: [&str; 4] = ["original", "1x", "2x", "4x"];
pub const FAMILIES: [&str; 4] = ["auto", "xbox", "playstation", "switch"];
pub const FRAME_RATES: [&str; 2] = ["30", "60"];
pub const FIXED_FRAME_RATE: u32 = 30;

/// Rewrite the port settings with only supported values before every launch.
/// This keeps an unsupported resolution, broken extreme FXAA mode, or
/// filtering above 4x from surviving a restart. 60 FPS is only kept when the
/// launcher capability check has marked it unlocked.
pub fn force_safe_settings(user_data: &Path, allow_60fps: bool) -> Result<(), String> {
    let path = user_data.join("port-settings.toml");
    let text = fs::read_to_string(&path).unwrap_or_default();

    let fxaa = value_string(&text, "fnr3_fxaa")
        .filter(|v| FXAA.contains(&v.as_str()))
        .unwrap_or_else(|| "none".into());
    let filter = value_string(&text, "fnr3_texture_filter")
        .filter(|v| FILTERS.contains(&v.as_str()))
        .unwrap_or_else(|| "4x".into());
    let frame_rate = value_string(&text, "fnr3_frame_rate")
        .filter(|v| allow_60fps && FRAME_RATES.contains(&v.as_str()))
        .unwrap_or_else(|| FIXED_FRAME_RATE.to_string());
    let replacements = [
        ("fnr3_resolution", RESOLUTIONS[0].to_string()),
        ("fnr3_fxaa", fxaa),
        ("fnr3_texture_filter", filter),
        ("fnr3_frame_rate", frame_rate),
    ];
    let mut seen = [false; 4];
    let mut output = String::new();
    for existing in text.lines() {
        let key = existing.trim_start().split('=').next().unwrap_or("").trim();
        if let Some(index) = replacements.iter().position(|(k, _)| *k == key) {
            output.push_str(&format!("{} = \"{}\"", key, replacements[index].1));
            seen[index] = true;
        } else {
            output.push_str(existing);
        }
        output.push('\n');
    }
    for (index, (key, value)) in replacements.iter().enumerate() {
        if !seen[index] {
            output.push_str(&format!("{key} = \"{value}\"\n"));
        }
    }
    fs::write(&path, output).map_err(|e| format!("Cannot force safe settings: {e}"))
}

pub const ACTION_NAMES: [&str; 14] = [
    "Confirm / A",
    "Cancel / B",
    "Auxiliary X",
    "Auxiliary Y",
    "Left shoulder",
    "Right shoulder",
    "Left stick",
    "Right stick",
    "Pause / Start",
    "Back / View",
    "D-pad up",
    "D-pad down",
    "D-pad left",
    "D-pad right",
];

pub const PHYSICAL_XBOX: [&str; 14] = [
    "A", "B", "X", "Y", "LB", "RB", "LS", "RS", "Menu", "View", "Up", "Down", "Left", "Right",
];
pub const PHYSICAL_PLAYSTATION: [&str; 14] = [
    "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L3", "R3", "Options", "Share", "Up",
    "Down", "Left", "Right",
];
pub const PHYSICAL_SWITCH: [&str; 14] = [
    "B", "A", "Y", "X", "L", "R", "LS", "RS", "+", "-", "Up", "Down", "Left", "Right",
];

#[derive(Clone, Debug)]
pub struct Settings {
    pub resolution: String,
    pub fxaa: String,
    pub texture_filter: String,
    pub frame_rate: String,
    pub fullscreen: bool,
    pub input_family: String,
    pub bindings: Vec<u8>,

    pub force_x11: bool,
    pub disable_renderdoc: bool,
    pub auto_hide_cursor: bool,

    pub iso_path: Option<PathBuf>,
    pub game_data_root: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resolution: "720p".into(),
            fxaa: "none".into(),
            texture_filter: "4x".into(),
            frame_rate: "30".into(),
            fullscreen: true,
            input_family: "auto".into(),
            bindings: (0..14).collect(),
            force_x11: true,
            disable_renderdoc: true,
            auto_hide_cursor: true,
            iso_path: None,
            game_data_root: None,
        }
    }
}

fn value_string(text: &str, key: &str) -> Option<String> {
    let marker = format!("{} = \"", key);
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].replace("\\\"", "\"").replace("\\\\", "\\"))
}

fn value_bool(text: &str, key: &str) -> Option<bool> {
    let marker = format!("{} = ", key);
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find(|c: char| c == '\n' || c == '\r').unwrap_or(rest.len());
    match rest[..end].trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn valid_bindings(bindings: &[u8]) -> bool {
    if bindings.len() != 14 {
        return false;
    }
    let mut seen = [false; 14];
    for &b in bindings {
        if b as usize >= 14 || seen[b as usize] {
            return false;
        }
        seen[b as usize] = true;
    }
    true
}

impl Settings {
    pub fn load(user_data: &Path) -> Self {
        let mut s = Self::default();
        let port = user_data.join("port-settings.toml");
        if let Ok(text) = fs::read_to_string(&port) {
            if let Some(v) = value_string(&text, "fnr3_resolution") {
                if RESOLUTIONS.contains(&v.as_str()) {
                    s.resolution = v;
                }
            }
            if let Some(v) = value_string(&text, "fnr3_fxaa") {
                if FXAA.contains(&v.as_str()) {
                    s.fxaa = v;
                }
            }
            if let Some(v) = value_string(&text, "fnr3_texture_filter") {
                if FILTERS.contains(&v.as_str()) {
                    s.texture_filter = v;
                }
            }
            if let Some(v) = value_string(&text, "fnr3_frame_rate") {
                if FRAME_RATES.contains(&v.as_str()) {
                    s.frame_rate = v;
                }
            }
            if let Some(v) = value_bool(&text, "fnr3_fullscreen") {
                s.fullscreen = v;
            }
            if let Some(v) = value_string(&text, "fnr3_input_family") {
                if FAMILIES.contains(&v.as_str()) {
                    s.input_family = v;
                }
            }
            if let Some(v) = value_string(&text, "fnr3_action_bindings") {
                let parsed: Vec<u8> = v
                    .split(',')
                    .filter(|p| !p.is_empty())
                    .filter_map(|p| p.trim().parse::<u8>().ok())
                    .collect();
                if valid_bindings(&parsed) {
                    s.bindings = parsed;
                }
            }
        }

        let launcher = user_data.join("launcher-settings.toml");
        if let Ok(text) = fs::read_to_string(&launcher) {
            if let Some(v) = value_bool(&text, "force_x11") {
                s.force_x11 = v;
            }
            if let Some(v) = value_bool(&text, "disable_renderdoc") {
                s.disable_renderdoc = v;
            }
            if let Some(v) = value_bool(&text, "auto_hide_cursor") {
                s.auto_hide_cursor = v;
            }
            if let Some(v) = value_string(&text, "iso_path") {
                s.iso_path = Some(PathBuf::from(v));
            }
            if let Some(v) = value_string(&text, "game_data_root") {
                s.game_data_root = Some(PathBuf::from(v));
            }
        }
        s
    }

    pub fn save(&self, user_data: &Path) -> Result<(), String> {
        fs::create_dir_all(user_data).map_err(|e| format!("Cannot create user data dir: {e}"))?;

        let bindings = self
            .bindings
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let frame_rate = if FRAME_RATES.contains(&self.frame_rate.as_str()) { self.frame_rate.as_str() } else { "30" };
        let port = format!(
            "# Fight Night Round 3 port settings. Work: djultra64.\n\
             fnr3_resolution = \"{}\"\n\
             fnr3_fxaa = \"{}\"\n\
             fnr3_texture_filter = \"{}\"\n\
             fnr3_fullscreen = {}\n\
             fnr3_frame_rate = \"{}\"\n\
             fnr3_input_family = \"{}\"\n\
             fnr3_action_bindings = \"{}\"\n",
            self.resolution,
            self.fxaa,
            self.texture_filter,
            self.fullscreen,
            frame_rate,
            self.input_family,
            bindings
        );
        fs::write(user_data.join("port-settings.toml"), port)
            .map_err(|e| format!("Cannot save port settings: {e}"))?;

        let launcher = format!(
            "# FNR3 Rust launcher settings.\n\
             force_x11 = {}\n\
             disable_renderdoc = {}\n\
             auto_hide_cursor = {}\n\
             iso_path = \"{}\"\n\
             game_data_root = \"{}\"\n",
            self.force_x11,
            self.disable_renderdoc,
            self.auto_hide_cursor,
            escape_toml(self.iso_path.as_deref()),
            escape_toml(self.game_data_root.as_deref()),
        );
        fs::write(user_data.join("launcher-settings.toml"), launcher)
            .map_err(|e| format!("Cannot save launcher settings: {e}"))?;
        Ok(())
    }

    pub fn swap_binding(&mut self, action: usize, physical: usize) {
        if action >= 14 || physical >= 14 {
            return;
        }
        if let Some(other) = self.bindings.iter().position(|&b| b as usize == physical) {
            let old = self.bindings[action];
            self.bindings[other] = old;
        }
        self.bindings[action] = physical as u8;
    }

    pub fn physical_labels(&self) -> &'static [&'static str; 14] {
        match self.input_family.as_str() {
            "playstation" => &PHYSICAL_PLAYSTATION,
            "switch" => &PHYSICAL_SWITCH,
            _ => &PHYSICAL_XBOX,
        }
    }
}

fn escape_toml(path: Option<&Path>) -> String {
    match path {
        Some(p) => p
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\""),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_graphics_options_are_limited() {
        assert_eq!(RESOLUTIONS, ["720p"]);
        assert_eq!(FXAA, ["none", "fxaa"]);
        assert_eq!(FILTERS, ["original", "1x", "2x", "4x"]);
    }

    #[test]
    fn unsafe_saved_settings_are_forced_to_supported_values() {
        let dir = std::env::temp_dir().join(format!("fnr3-settings-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("port-settings.toml"),
            "fnr3_resolution = \"2160p\"\nfnr3_fxaa = \"fxaa_extreme\"\nfnr3_texture_filter = \"16x\"\nfnr3_frame_rate = \"60\"\n",
        )
        .unwrap();

        force_safe_settings(&dir, false).unwrap();
        let text = fs::read_to_string(dir.join("port-settings.toml")).unwrap();
        assert!(text.contains("fnr3_resolution = \"720p\""));
        assert!(text.contains("fnr3_fxaa = \"none\""));
        assert!(text.contains("fnr3_texture_filter = \"4x\""));
        assert!(text.contains("fnr3_frame_rate = \"30\""));
        assert!(!text.contains("fxaa_extreme"));
        assert!(!text.contains("16x"));
        assert!(!text.contains("60"));

        // When 60 FPS is unlocked by the main release signal, a saved 60 FPS
        // setting is preserved (it is not auto-forced on).
        fs::write(
            dir.join("port-settings.toml"),
            "fnr3_resolution = \"720p\"\nfnr3_fxaa = \"none\"\nfnr3_texture_filter = \"4x\"\nfnr3_frame_rate = \"60\"\n",
        )
        .unwrap();
        force_safe_settings(&dir, true).unwrap();
        let text = fs::read_to_string(dir.join("port-settings.toml")).unwrap();
        assert!(text.contains("fnr3_frame_rate = \"60\""));

        let loaded = Settings::load(&dir);
        assert_eq!(loaded.resolution, "720p");
        assert_eq!(loaded.fxaa, "none");
        assert_eq!(loaded.texture_filter, "4x");
        assert_eq!(loaded.frame_rate, "60");
        fs::remove_dir_all(&dir).unwrap();
    }
}
