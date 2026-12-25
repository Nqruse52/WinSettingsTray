use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum MenuEntry {
    Separator {
        separator: bool,
    },
    Item {
        label: String,
        target: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        args: String,
    },
}

impl MenuEntry {
    pub fn item(label: &str, target: &str) -> Self {
        Self::Item {
            label: label.to_string(),
            target: target.to_string(),
            args: String::new(),
        }
    }

    pub fn sep() -> Self {
        Self::Separator { separator: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    #[serde(default)]
    pub items: Vec<MenuEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub startup_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_click_target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_click_args: Option<String>,
    #[serde(default)]
    pub pinned: Vec<MenuEntry>,
    #[serde(default)]
    pub categories: Vec<Category>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            startup_enabled: false,
            left_click_target: None,
            left_click_args: None,
            pinned: vec![
                MenuEntry::item("ディスプレイ", "ms-settings:display"),
                MenuEntry::item("サウンド", "ms-settings:sound"),
                MenuEntry::item("Bluetooth とデバイス", "ms-settings:bluetooth"),
                MenuEntry::item("インストールされているアプリ", "ms-settings:appsfeatures"),
                MenuEntry::item("Windows Update", "ms-settings:windowsupdate"),
            ],
            categories: vec![
                Category {
                    name: "システム".to_string(),
                    items: vec![
                        MenuEntry::item("ディスプレイ", "ms-settings:display"),
                        MenuEntry::item("サウンド", "ms-settings:sound"),
                        MenuEntry::item("通知", "ms-settings:notifications"),
                        MenuEntry::item("電源とバッテリー", "ms-settings:powersleep"),
                        MenuEntry::item("ストレージ", "ms-settings:storagesense"),
                        MenuEntry::item("マルチタスク", "ms-settings:multitasking"),
                        MenuEntry::item("クリップボード", "ms-settings:clipboard"),
                        MenuEntry::sep(),
                        MenuEntry::item("回復", "ms-settings:recovery"),
                        MenuEntry::item("バージョン情報", "ms-settings:about"),
                    ],
                },
                Category {
                    name: "Bluetooth とデバイス".to_string(),
                    items: vec![
                        MenuEntry::item("Bluetooth とデバイス", "ms-settings:bluetooth"),
                        MenuEntry::item("プリンターとスキャナー", "ms-settings:printers"),
                        MenuEntry::item("マウス", "ms-settings:mousetouchpad"),
                        MenuEntry::item("USB", "ms-settings:usb"),
                    ],
                },
                Category {
                    name: "ネットワークとインターネット".to_string(),
                    items: vec![
                        MenuEntry::item("ネットワークの状態", "ms-settings:network-status"),
                        MenuEntry::item("Wi-Fi", "ms-settings:network-wifi"),
                        MenuEntry::item("イーサネット", "ms-settings:network-ethernet"),
                        MenuEntry::item("VPN", "ms-settings:network-vpn"),
                        MenuEntry::item("プロキシ", "ms-settings:network-proxy"),
                        MenuEntry::sep(),
                        MenuEntry::item("ネットワーク接続 (詳細)", "ncpa.cpl"),
                    ],
                },
                Category {
                    name: "アプリ".to_string(),
                    items: vec![
                        MenuEntry::item("インストールされているアプリ", "ms-settings:appsfeatures"),
                        MenuEntry::item("既定のアプリ", "ms-settings:defaultapps"),
                        MenuEntry::item("スタートアップ", "ms-settings:startupapps"),
                    ],
                },
                Category {
                    name: "個人用設定・時刻".to_string(),
                    items: vec![
                        MenuEntry::item("背景", "ms-settings:personalization-background"),
                        MenuEntry::item("色", "ms-settings:colors"),
                        MenuEntry::item("タスクバー", "ms-settings:taskbar"),
                        MenuEntry::item("スタート", "ms-settings:personalization-start"),
                        MenuEntry::sep(),
                        MenuEntry::item("日付と時刻", "ms-settings:dateandtime"),
                        MenuEntry::item("言語と地域", "ms-settings:regionlanguage"),
                    ],
                },
                Category {
                    name: "プライバシーとセキュリティ".to_string(),
                    items: vec![
                        MenuEntry::item("Windows セキュリティ", "ms-settings:windowsdefender"),
                        MenuEntry::item("開発者向け", "ms-settings:developers"),
                        MenuEntry::sep(),
                        MenuEntry::item("プライバシー全般", "ms-settings:privacy-general"),
                        MenuEntry::item("カメラ", "ms-settings:privacy-webcam"),
                        MenuEntry::item("マイク", "ms-settings:privacy-microphone"),
                    ],
                },
                Category {
                    name: "詳細ツール (.cpl / .msc)".to_string(),
                    items: vec![
                        MenuEntry::item("サウンド詳細 (mmsys.cpl)", "mmsys.cpl"),
                        MenuEntry::item("電源オプション (powercfg.cpl)", "powercfg.cpl"),
                        MenuEntry::item("システムのプロパティ (sysdm.cpl)", "sysdm.cpl"),
                        MenuEntry::sep(),
                        MenuEntry::item("デバイスマネージャー", "devmgmt.msc"),
                        MenuEntry::item("ディスクの管理", "diskmgmt.msc"),
                        MenuEntry::item("サービス", "services.msc"),
                        MenuEntry::sep(),
                        MenuEntry::item("タスクマネージャー", "taskmgr.exe"),
                        MenuEntry::item("コントロールパネル", "control.exe"),
                    ],
                },
            ],
        }
    }
}

pub fn get_exe_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Failed to locate executable: {e}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Failed to resolve executable directory".to_string())
}

pub fn config_file_path(exe_dir: &Path) -> PathBuf {
    exe_dir.join("config.json")
}

/// Ensures `config.json` exists in `exe_dir`, creating a default one if missing.
pub fn ensure_config_file(exe_dir: &Path) -> PathBuf {
    let path = config_file_path(exe_dir);
    if !path.is_file() {
        let cfg = Config::default();
        let _ = save_config(exe_dir, &cfg);
    }
    path
}

pub fn load_config(exe_dir: &Path) -> Result<Config, String> {
    let path = config_file_path(exe_dir);
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("config.json を読み込めませんでした: {e}"))?;
    serde_json::from_str::<Config>(&raw)
        .map_err(|e| format!("config.json の構文エラー: {e}"))
}

pub fn load_or_init_config(exe_dir: &Path) -> Config {
    let path = config_file_path(exe_dir);
    if !path.is_file() {
        let cfg = Config::default();
        let _ = save_config(exe_dir, &cfg);
        return cfg;
    }
    load_config(exe_dir).unwrap_or_default()
}

pub fn save_config(exe_dir: &Path, config: &Config) -> Result<(), String> {
    let path = config_file_path(exe_dir);
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write config.json: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips() {
        let cfg = Config::default();
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.pinned.len(), cfg.pinned.len());
        assert_eq!(parsed.categories.len(), cfg.categories.len());
        assert_eq!(parsed.left_click_target, None);
    }

    #[test]
    fn parses_legacy_config_without_new_fields() {
        let legacy = r#"{
            "startup_enabled": true,
            "pinned": [{"label": "Display", "target": "ms-settings:display"}],
            "categories": []
        }"#;
        let parsed: Config = serde_json::from_str(legacy).unwrap();
        assert!(parsed.startup_enabled);
        assert_eq!(parsed.left_click_target, None);
        assert_eq!(parsed.left_click_args, None);
        assert_eq!(parsed.pinned.len(), 1);
    }

    #[test]
    fn parses_optional_left_click_action_and_separators() {
        let json = r#"{
            "left_click_target": "ms-settings:",
            "left_click_args": "",
            "pinned": [
                {"separator": false},
                {"separator": true},
                {"label": "Sound", "target": "ms-settings:sound", "args": "--test"}
            ]
        }"#;
        let parsed: Config = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.left_click_target.as_deref(), Some("ms-settings:"));
        assert_eq!(parsed.pinned.len(), 3);
    }

    #[test]
    fn rejects_invalid_json_with_error() {
        let broken = r#"{ "pinned": [ { "label": "Broken" "#;
        let err = serde_json::from_str::<Config>(broken).unwrap_err();
        assert!(err.line() >= 1);
    }
}
