use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "TehranWall";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub display: String,
    pub github_repo: String,
    pub theme_branch: String,
    pub theme_sha: Option<String>,
    pub auto_update: bool,
    pub start_with_windows: bool,
    pub accent_color: String,
    pub use24h: bool,
    pub show_seconds: bool,
    pub persian_digits: bool,
    pub show_calendar_grid: bool,
    pub hijri_offset: i8,
    pub show_gregorian: bool,
    pub show_weather: bool,
    pub weather_override: String,
    pub show_sun_moon: bool,
    pub show_pollution: bool,
    pub enable_animations: bool,
    pub parallax: bool,
    #[serde(alias = "video_enabled")]
    pub media_enabled: bool,
    #[serde(alias = "video_path")]
    pub media_path: String,
    #[serde(alias = "video_dim")]
    pub media_dim: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            display: "primary".to_string(),
            github_repo: "hamedhdd/tehran-wall".to_string(),
            theme_branch: "main".to_string(),
            theme_sha: None,
            auto_update: true,
            start_with_windows: false,
            accent_color: "0.23 0.51 0.96".to_string(),
            use24h: true,
            show_seconds: false,
            persian_digits: true,
            show_calendar_grid: true,
            hijri_offset: -1,
            show_gregorian: true,
            show_weather: true,
            weather_override: "auto".to_string(),
            show_sun_moon: true,
            show_pollution: true,
            enable_animations: true,
            parallax: true,
            media_enabled: false,
            media_path: String::new(),
            media_dim: 25,
        }
    }
}

pub struct PortablePaths {
    pub exe_path: PathBuf,
    pub config_path: PathBuf,
    pub theme_dir: PathBuf,
    pub webview_cache_dir: PathBuf,
}

impl PortablePaths {
    pub fn resolve() -> Self {
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tehran-wall.exe"));
        let base_dir = exe_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        Self {
            config_path: base_dir.join("config.json"),
            theme_dir: base_dir.join("theme"),
            webview_cache_dir: base_dir.join("webview-cache"),
            exe_path,
        }
    }
}

impl Config {
    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&raw) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn apply_start_with_windows(enable: bool, exe_path: &Path) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        let key_w = to_wide(RUN_KEY);
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status.is_err() {
            return Err(format!("RegOpenKeyExW failed: {:?}", status));
        }

        let name_w = to_wide(APP_VALUE_NAME);
        let res = if enable {
            let cmd = format!("\"{}\"", exe_path.display());
            let cmd_w = to_wide(&cmd);
            let bytes = std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2);
            RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_SZ, Some(bytes))
        } else {
            RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()))
        };

        let _ = RegCloseKey(hkey);
        if res.is_err() && enable {
            return Err(format!("RegSetValueExW failed: {:?}", res));
        }
    }
    Ok(())
}
