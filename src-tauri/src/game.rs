//! Oyun penceresiyle etkileşim: ön plan tespiti, tuş simülasyonu,
//! imleç konumu ve panodan item metni yakalama.

use std::time::{Duration, Instant};

/// PoE2 penceresinin başlığı. Steam ve standalone sürümlerde aynıdır.
const GAME_TITLE: &str = "Path of Exile 2";
const GAME_CLASS: &str = "POEWindowClass";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    Game,
    /// Exile Lens'in fiyat paneli (oyunun üstünde açık)
    Overlay,
    Other,
}

const OVERLAY_TITLE: &str = "Exile Lens Overlay";

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
        KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_MENU, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowTextW,
    };

    pub fn foreground_title_class() -> (String, String) {
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() {
                return (String::new(), String::new());
            }
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            let mut cbuf = [0u16; 256];
            let n = GetClassNameW(hwnd, &mut cbuf);
            let class = String::from_utf16_lossy(&cbuf[..n.max(0) as usize]);
            (title, class)
        }
    }

    pub fn cursor_pos() -> (i32, i32) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        (p.x, p.y)
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn held(vk: VIRTUAL_KEY) -> bool {
        unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Oyuna Ctrl+Alt+C (gelişmiş item kopyalama) gönderir.
    /// Kullanıcının zaten basılı tuttuğu modifier'lara dokunmaz.
    pub fn send_advanced_copy() {
        let ctrl_held = held(VK_CONTROL);
        let alt_held = held(VK_MENU);
        let shift_held = held(VK_SHIFT);
        let mut seq = Vec::with_capacity(8);
        if shift_held {
            // Shift basılıysa oyun farklı davranabilir; geçici olarak bırak.
            seq.push(key(VK_SHIFT, true));
        }
        if !ctrl_held {
            seq.push(key(VK_CONTROL, false));
        }
        if !alt_held {
            seq.push(key(VK_MENU, false));
        }
        seq.push(key(VK_C, false));
        seq.push(key(VK_C, true));
        if !alt_held {
            seq.push(key(VK_MENU, true));
        }
        if !ctrl_held {
            seq.push(key(VK_CONTROL, true));
        }
        unsafe {
            SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

pub fn foreground() -> Foreground {
    #[cfg(windows)]
    {
        let (title, class) = win::foreground_title_class();
        if title == GAME_TITLE || class == GAME_CLASS {
            return Foreground::Game;
        }
        if title == OVERLAY_TITLE {
            return Foreground::Overlay;
        }
    }
    Foreground::Other
}

pub fn cursor_pos() -> (i32, i32) {
    #[cfg(windows)]
    {
        return win::cursor_pos();
    }
    #[allow(unreachable_code)]
    (0, 0)
}

/// İmlecin altındaki item'ı kopyalatır ve metnini döner.
/// `restore`: true ise önceki pano içeriği geri yüklenir.
pub fn capture_item_text(restore: bool) -> Result<String, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let previous = cb.get_text().ok();
    // Eski içerikle karışmasın diye panoyu temizle.
    let _ = cb.clear();

    #[cfg(windows)]
    win::send_advanced_copy();

    let deadline = Instant::now() + Duration::from_millis(600);
    let mut found = None;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
        if let Ok(text) = cb.get_text() {
            if looks_like_item(&text) {
                found = Some(text);
                break;
            }
        }
    }

    if restore {
        match previous {
            Some(prev) => {
                let _ = cb.set_text(prev);
            }
            None => {
                let _ = cb.clear();
            }
        }
    }

    found.ok_or_else(|| "no-item".to_string())
}

pub fn looks_like_item(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("Item Class:") || t.starts_with("Rarity:")
}
