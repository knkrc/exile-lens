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

pub const ROUTE_LABEL: &str = "route";

/// Rota widget'ını tıklamaları geçiren ve odak almayan bir pencere yapar.
pub fn setup_route_widget(app: &AppHandle) {
    let Some(win) = app.get_webview_window(ROUTE_LABEL) else {
        return;
    };
    let _ = win.set_ignore_cursor_events(true);
    #[cfg(windows)]
    if let Ok(h) = win.hwnd() {
        // Tauri farklı bir `windows` sürümü kullanıyor; ham işaretçiyle çevir.
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        };
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize,
            );
        }
    }
}

/// Widget'ı odak çalmadan gösterir (oyun ön planda kalır).
pub fn show_route(app: &AppHandle) {
    let Some(win) = app.get_webview_window(ROUTE_LABEL) else {
        return;
    };
    if let Ok(Some(m)) = app.primary_monitor() {
        let p = m.position();
        let s = m.size();
        let scale = m.scale_factor();
        let x = p.x + (16.0 * scale) as i32;
        let y = p.y + (s.height as f64 * 0.2) as i32;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
    #[cfg(windows)]
    if let Ok(h) = win.hwnd() {
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
            ShowWindow,
        };
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        return;
    }
    #[allow(unreachable_code)]
    {
        let _ = win.show();
    }
}

pub fn hide_route(app: &AppHandle) {
    let Some(win) = app.get_webview_window(ROUTE_LABEL) else {
        return;
    };
    // Widget doğrudan ShowWindow ile gösterildiği için Tauri onu hâlâ gizli
    // sanıyor olabilir ve hide() hiçbir şey yapmayabilir; aynı yoldan gizle.
    #[cfg(windows)]
    if let Ok(h) = win.hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
        let hwnd = windows::Win32::Foundation::HWND(h.0 as _);
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return;
    }
    #[allow(unreachable_code)]
    {
        let _ = win.hide();
    }
}
