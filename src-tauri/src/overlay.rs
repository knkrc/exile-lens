//! Oyunun üstünde açılan fiyat paneli penceresi.

use tauri::{AppHandle, Manager, PhysicalPosition};

pub const LABEL: &str = "overlay";

/// Paneli imlecin yanına konumlandırıp gösterir. İmleç ekranın sağ
/// yarısındaysa panel sola, değilse sağa açılır (item'ı kapatmasın diye).
pub fn show_near(app: &AppHandle, cursor: (i32, i32)) {
    let Some(win) = app.get_webview_window(LABEL) else {
        return;
    };
    let (cx, cy) = cursor;
    let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(460, 680));
    let (w, h) = (size.width as i32, size.height as i32);

    let monitor = app
        .monitor_from_point(cx as f64, cy as f64)
        .ok()
        .flatten()
        .or_else(|| win.current_monitor().ok().flatten());

    let (mx, my, mw, mh) = match &monitor {
        Some(m) => {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width as i32, s.height as i32)
        }
        None => (0, 0, 1920, 1080),
    };

    let gap = 24;
    let mut x = if cx - mx > mw / 2 { cx - w - gap } else { cx + gap };
    let mut y = cy - h / 3;
    x = x.clamp(mx + 8, (mx + mw - w - 8).max(mx));
    y = y.clamp(my + 8, (my + mh - h - 8).max(my));

    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_always_on_top(true);
    let _ = win.set_focus();
}

pub fn hide(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.hide();
    }
}
