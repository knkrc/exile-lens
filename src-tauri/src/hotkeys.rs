//! Global kısayollar. Kısayollar sadece oyun ön plandayken kayıtlıdır;
//! böylece F2 gibi tuşlar başka uygulamalardan çalınmaz.

use crate::game::{self, Foreground};
use crate::overlay;
use crate::settings::SettingsState;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    PriceQuick,
    PriceDetailed,
    ToggleRoute,
}

#[derive(Default)]
pub struct HotkeyState {
    /// Şu an kayıtlı kısayollar ve karşılık gelen eylemler
    registered: Mutex<Vec<(Shortcut, Action)>>,
    /// Ayarlar değişince watcher'ın yeniden kayıt yapması için
    dirty: AtomicBool,
    busy: AtomicBool,
    /// Kullanıcı rota widget'ını kısayolla gizlediyse true
    route_hidden: AtomicBool,
    /// Widget şu an görünür mü
    route_shown: AtomicBool,
}

/// Widget'ı kullanıcı isteğiyle gizler/gösterir (kapat düğmesi, kısayol).
pub fn set_route_hidden(app: &AppHandle, hidden: bool) {
    app.state::<Arc<HotkeyState>>().route_hidden.store(hidden, Ordering::SeqCst);
}

pub fn route_shown(app: &AppHandle) -> bool {
    app.state::<Arc<HotkeyState>>().route_shown.load(Ordering::SeqCst)
}

impl HotkeyState {
    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceCheckEvent {
    pub text: String,
    pub detailed: bool,
}

fn desired(app: &AppHandle) -> Vec<(Shortcut, Action)> {
    let s = app.state::<SettingsState>().get();
    let mut out = Vec::new();
    for (raw, action) in [
        (s.hotkey_price_quick, Action::PriceQuick),
        (s.hotkey_price_detailed, Action::PriceDetailed),
        (s.hotkey_route_toggle, Action::ToggleRoute),
    ] {
        match raw.parse::<Shortcut>() {
            Ok(sc) => out.push((sc, action)),
            Err(e) => log::warn!("geçersiz kısayol '{raw}': {e}"),
        }
    }
    out
}

fn apply(app: &AppHandle, active: bool) {
    let app2 = app.clone();
    // RegisterHotKey, event loop'un thread'inde çağrılmalı.
    let _ = app.run_on_main_thread(move || {
        let st = app2.state::<Arc<HotkeyState>>();
        let gs = app2.global_shortcut();
        let mut reg = st.registered.lock().unwrap();
        for (sc, _) in reg.drain(..) {
            let _ = gs.unregister(sc);
        }
        if active {
            for (sc, action) in desired(&app2) {
                match gs.register(sc) {
                    Ok(()) => reg.push((sc, action)),
                    Err(e) => log::warn!("kısayol kaydedilemedi: {e}"),
                }
            }
        }
    });
}

/// Oyunun ön planda olup olmadığını izleyip kısayolları açar/kapatır.
pub fn spawn_focus_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_active: Option<bool> = None;
        loop {
            let fg = game::foreground();
            let active = fg == Foreground::Game;
            let st = app.state::<Arc<HotkeyState>>();
            let dirty = st.dirty.swap(false, Ordering::SeqCst);
            if last_active != Some(active) || dirty {
                apply(&app, active);
                last_active = Some(active);
                let _ = app.emit("game-focus", active);
            }
            update_route_widget(&app, &st, fg != Foreground::Other);
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

/// Rota widget'ı sadece oyun (veya fiyat paneli) öndeyken görünür.
fn update_route_widget(app: &AppHandle, st: &HotkeyState, game_visible: bool) {
    let enabled = app.state::<SettingsState>().get().route_widget;
    let want = game_visible && enabled && !st.route_hidden.load(Ordering::SeqCst);
    if st.route_shown.swap(want, Ordering::SeqCst) != want {
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if want {
                overlay::show_route(&app2)
            } else {
                overlay::hide_route(&app2)
            }
        });
    }
}

pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }
    let st = app.state::<Arc<HotkeyState>>().inner().clone();
    let action = st
        .registered
        .lock()
        .unwrap()
        .iter()
        .find(|(sc, _)| sc == shortcut)
        .map(|(_, a)| *a);
    let Some(action) = action else { return };
    if action == Action::ToggleRoute {
        st.route_hidden.fetch_xor(true, Ordering::SeqCst);
        return;
    }
    if st.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let restore = app.state::<SettingsState>().get().restore_clipboard;
        let pos = game::cursor_pos();
        match game::capture_item_text(restore) {
            Ok(text) => {
                overlay::show_near(&app, pos);
                let _ = app.emit_to(
                    overlay::LABEL,
                    "price-check",
                    PriceCheckEvent {
                        text,
                        detailed: action == Action::PriceDetailed,
                    },
                );
            }
            Err(e) => log::info!("item yakalanamadı: {e}"),
        }
        st.busy.store(false, Ordering::SeqCst);
    });
}
