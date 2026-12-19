//! Oyun üstündeki Campaign rota widget'ının konumu, bar hali ve tıklama
//! davranışı.
//!
//! Widget normalde tıklamaları oyuna geçirir (oyunda tıklamayı engellemesin
//! diye). Sadece başlık çubuğu tıklanabilir: imleç oraya gelince pencere
//! tıklama almaya başlar, böylece sürükleme ve düğmeler çalışır. İmleç
//! pencerenin içindeyken web sayfası fare olaylarını göremediği için bunu
//! Rust tarafı imleç konumuna bakarak yapar.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition};

use crate::overlay::ROUTE_LABEL;

const WIDTH: f64 = 340.0;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RouteLayout {
    /// Pencerenin sol üst köşesi (fiziksel piksel). Yoksa varsayılan konum.
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// Bar haline getirilmiş mi
    pub collapsed: bool,
}

pub struct RouteState {
    path: PathBuf,
    layout: Mutex<RouteLayout>,
    /// Tıklanabilir alan: pencereye göre CSS piksel [x, y, w, h]
    hit: Mutex<Option<[f64; 4]>>,
    interactive: AtomicBool,
    save_gen: AtomicU64,
    /// Widget'ı kendimiz konumlarken gelen Moved olaylarını kaydetme
    placing: AtomicBool,
}

impl RouteState {
    pub fn load(app: &AppHandle) -> Self {
        let dir = app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("route-widget.json");
        let layout = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            layout: Mutex::new(layout),
            hit: Mutex::new(None),
            interactive: AtomicBool::new(false),
            save_gen: AtomicU64::new(0),
            placing: AtomicBool::new(false),
        }
    }

    pub fn layout(&self) -> RouteLayout {
        *self.layout.lock().unwrap()
    }

    fn update(self: &Arc<Self>, f: impl FnOnce(&mut RouteLayout)) {
        let mut l = self.layout.lock().unwrap();
        let before = *l;
        f(&mut l);
        if *l != before {
            drop(l);
            self.schedule_save();
        }
    }

    /// Sürükleme sırasında çok sayıda Moved olayı gelir; son konumu yarım
    /// saniye sonra bir kez yaz.
    fn schedule_save(self: &Arc<Self>) {
        let ticket = self.save_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            if me.save_gen.load(Ordering::SeqCst) == ticket {
                if let Ok(s) = serde_json::to_string(&me.layout()) {
                    let _ = std::fs::write(&me.path, s);
                }
            }
        });
    }
}

/// Widget'ı gösterirken nereye konacağı: kayıtlı konum bir ekranın içindeyse
/// orası, değilse ana ekranın sol tarafı.
pub fn place(app: &AppHandle, win: &tauri::WebviewWindow) {
    let st = app.state::<Arc<RouteState>>();
    let l = st.layout();
    let saved = match (l.x, l.y) {
        (Some(x), Some(y)) => {
            let on_screen = app.available_monitors().unwrap_or_default().iter().any(|m| {
                let p = m.position();
                let s = m.size();
                // Başlık çubuğunun en azından bir kısmı görünür olmalı.
                x + 60 > p.x && x < p.x + s.width as i32 - 40 && y >= p.y - 10 && y < p.y + s.height as i32 - 30
            });
            on_screen.then_some((x, y))
        }
        _ => None,
    };
    let pos = saved.or_else(|| {
        app.primary_monitor().ok().flatten().map(|m| {
            let p = m.position();
            let s = m.size();
            (p.x + (16.0 * m.scale_factor()) as i32, p.y + (s.height as f64 * 0.2) as i32)
        })
    });
    if let Some((x, y)) = pos {
        st.placing.store(true, Ordering::SeqCst);
        let _ = win.set_position(PhysicalPosition::new(x, y));
        st.placing.store(false, Ordering::SeqCst);
    }
}

/// Kullanıcı widget'ı sürükleyince yeni konumu sakla.
pub fn on_moved(app: &AppHandle, pos: PhysicalPosition<i32>) {
    let st = app.state::<Arc<RouteState>>().inner().clone();
    if st.placing.load(Ordering::SeqCst) {
        return;
    }
    st.update(|l| {
        l.x = Some(pos.x);
        l.y = Some(pos.y);
    });
}

#[tauri::command]
pub fn route_get_layout(st: tauri::State<'_, Arc<RouteState>>) -> RouteLayout {
    st.layout()
}

/// Arayüz içeriğin yüksekliğini ve başlık çubuğunun yerini bildirir.
#[tauri::command]
pub fn route_report(app: AppHandle, height: f64, hit: Option<[f64; 4]>, st: tauri::State<'_, Arc<RouteState>>) {
    *st.hit.lock().unwrap() = hit;
    if let Some(win) = app.get_webview_window(ROUTE_LABEL) {
        let h = height.clamp(1.0, 900.0).ceil();
        let _ = win.set_size(LogicalSize::new(WIDTH, h));
    }
}

#[tauri::command]
pub fn route_set_collapsed(collapsed: bool, st: tauri::State<'_, Arc<RouteState>>) {
    st.inner().update(|l| l.collapsed = collapsed);
}

/// Kapat düğmesi: kısayolla gizlemekle aynı; kısayol tekrar açar.
#[tauri::command]
pub fn route_close(app: AppHandle) {
    crate::hotkeys::set_route_hidden(&app, true);
}

/// İmleç başlık çubuğundayken widget tıklama alır, değilse tıklamalar oyuna
/// geçer. Widget görünür değilken yavaşlar.
pub fn spawn_hit_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        let shown = crate::hotkeys::route_shown(&app);
        if !shown {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        let st = app.state::<Arc<RouteState>>().inner().clone();
        if let Some(win) = app.get_webview_window(ROUTE_LABEL) {
            let want = over_hit(&win, &st);
            if st.interactive.swap(want, Ordering::SeqCst) != want {
                set_click_through(&win, !want);
            }
            #[cfg(windows)]
            if !want {
                crate::game::give_focus_back_to_game();
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    });
}

fn over_hit(win: &tauri::WebviewWindow, st: &RouteState) -> bool {
    let Some([hx, hy, hw, hh]) = *st.hit.lock().unwrap() else {
        return false;
    };
    let (Ok(pos), Ok(scale)) = (win.outer_position(), win.scale_factor()) else {
        return false;
    };
    let (cx, cy) = crate::game::cursor_pos();
    let x = (cx - pos.x) as f64 / scale;
    let y = (cy - pos.y) as f64 / scale;
    x >= hx && x <= hx + hw && y >= hy && y <= hy + hh
}

/// Pencerenin tıklamaları geçirip geçirmeyeceği. Tauri'nin kendi
/// set_ignore_cursor_events'i pencere stilini baştan kurup odak almama
/// ayarımızı silebildiği için doğrudan stil bitiyle yapılır.
pub fn set_click_through(win: &tauri::WebviewWindow, through: bool) {
    #[cfg(windows)]
    if let Ok(h) = win.hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        };
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            let new = if through { ex | t | WS_EX_LAYERED.0 as isize } else { ex & !t };
            if new != ex {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
            }
        }
        return;
    }
    #[allow(unreachable_code)]
    {
        let _ = win.set_ignore_cursor_events(through);
    }
}
