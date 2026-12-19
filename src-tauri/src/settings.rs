//! Kalıcı kullanıcı ayarları: uygulama config klasöründe `settings.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::RwLock;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Arayüz dili: "tr" | "en"
    pub language: String,
    /// Trade league adı (ör. "Standard"). Boşsa ilk challenge league seçilir.
    pub league: String,
    /// Hızlı fiyat kontrolü kısayolu
    pub hotkey_price_quick: String,
    /// Detaylı fiyat kontrolü kısayolu
    pub hotkey_price_detailed: String,
    /// Client.txt yolu (boşsa otomatik bulunur)
    pub client_log_path: String,
    /// Fiyat kontrolünden sonra eski panoyu geri yükle
    pub restore_clipboard: bool,
    /// Sadece çevrimiçi satıcıları göster
    pub online_only: bool,
    /// Overlay paneli fiyat kontrolünden sonra odak kaybında kapansın
    pub overlay_hide_on_blur: bool,
    /// Oyun üstünde kampanya rota widget'ı
    pub route_widget: bool,
    /// Rota widget'ını aç/kapat kısayolu
    pub hotkey_route_toggle: String,
    /// PoE hesap adı (ör. "Isim#1234"); satıştaki itemları bulmak için
    pub account_name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "tr".into(),
            league: String::new(),
            hotkey_price_quick: "F2".into(),
            hotkey_price_detailed: "Shift+F2".into(),
            client_log_path: String::new(),
            restore_clipboard: true,
            online_only: true,
            overlay_hide_on_blur: true,
            route_widget: true,
            hotkey_route_toggle: "Ctrl+Shift+R".into(),
            account_name: String::new(),
        }
    }
}

/// Eski sürümlerin varsayılanları Ctrl+D / Alt+D idi. Oyun klavyeyi doğrudan
/// okuduğu için D harfi karaktere de gidiyor (WASD ile yürüme, stash'in
/// kapanması). Kullanıcı bunları değiştirmediyse yeni varsayılanlara geç.
fn migrate(mut s: Settings) -> Settings {
    if s.hotkey_price_quick == "Ctrl+D" {
        s.hotkey_price_quick = "F2".into();
    }
    if s.hotkey_price_detailed == "Alt+D" {
        s.hotkey_price_detailed = "Shift+F2".into();
    }
    s
}

pub struct SettingsState {
    path: PathBuf,
    inner: RwLock<Settings>,
}

impl SettingsState {
    pub fn load(app: &AppHandle) -> Self {
        let dir = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        let inner = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(migrate)
            .unwrap_or_default();
        Self {
            path,
            inner: RwLock::new(inner),
        }
    }

    pub fn get(&self) -> Settings {
        self.inner.read().expect("settings lock").clone()
    }

    pub fn set(&self, s: Settings) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(&s).expect("settings serialize");
        std::fs::write(&self.path, json)?;
        *self.inner.write().expect("settings lock") = s;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_old_d_hotkeys_only() {
        let old = Settings {
            hotkey_price_quick: "Ctrl+D".into(),
            hotkey_price_detailed: "Alt+D".into(),
            ..Settings::default()
        };
        let m = migrate(old);
        assert_eq!((m.hotkey_price_quick.as_str(), m.hotkey_price_detailed.as_str()), ("F2", "Shift+F2"));
        let custom = Settings { hotkey_price_quick: "F6".into(), ..Settings::default() };
        assert_eq!(migrate(custom).hotkey_price_quick, "F6");
    }
}
