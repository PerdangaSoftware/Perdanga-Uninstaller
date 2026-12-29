use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    pub column_widths_96: Option<[i32; 5]>,
    pub column_order: Option<[i32; 5]>,
    pub sort_col: Option<usize>,
    pub sort_asc: Option<bool>,
    pub window_width: Option<i32>,
    pub window_height: Option<i32>,
    pub create_restore_point: Option<bool>,
    pub highlight_enabled: Option<bool>,
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("PerdangaUninstaller").join("settings.json"))
}

pub fn load_settings() -> UiSettings {
    let Some(path) = settings_path() else {
        return UiSettings::default();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return UiSettings::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_settings(settings: &UiSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_ui_settings() {
        let s = UiSettings {
            column_widths_96: Some([340, 200, 120, 95, 110]),
            column_order: Some([0, 3, 1, 2, 4]),
            sort_col: Some(3),
            sort_asc: Some(false),
            window_width: Some(1200),
            window_height: Some(740),
            create_restore_point: Some(true),
            highlight_enabled: Some(true),
        };
        let json = serde_json::to_string(&s).unwrap();
        let back: UiSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.column_widths_96, Some([340, 200, 120, 95, 110]));
        assert_eq!(back.column_order, Some([0, 3, 1, 2, 4]));
        assert_eq!(back.sort_col, Some(3));
        assert_eq!(back.sort_asc, Some(false));
        assert_eq!(back.create_restore_point, Some(true));
        assert_eq!(back.highlight_enabled, Some(true));
    }
}
