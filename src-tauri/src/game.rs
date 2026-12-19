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
const ROUTE_TITLE: &str = "Exile Lens Route";

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_C,
        VK_CONTROL, VK_MENU, VK_SHIFT,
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

    /// Rota widget'ı (başlık çubuğuna tıklanınca) öne geçtiyse ve fare
    /// bırakıldıysa odağı oyuna geri ver; yoksa kısayollar oyunda çalışmaz.
    pub fn give_focus_back_to_game() {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON;
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};
        use windows::core::w;
        if foreground_title_class().0 != super::ROUTE_TITLE {
            return;
        }
        unsafe {
            if (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 {
                return;
            }
            if let Ok(game) = FindWindowW(w!("POEWindowClass"), None) {
                if !game.0.is_null() {
                    let _ = SetForegroundWindow(game);
                }
            }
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
        // Oyunlar klavyeyi çoğunlukla raw input ile, tarama koduna göre okur;
        // wScan boş kalırsa tuş oyuna hiç ulaşmayabilir.
        let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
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
        // Rota widget'ına tıklanınca kısa süreliğine öne geçebilir; o an da
        // oyunun üstünde sayılır.
        if title == OVERLAY_TITLE || title == ROUTE_TITLE {
            return Foreground::Overlay;
        }
    }
    Foreground::Other
}

#[cfg(windows)]
pub fn give_focus_back_to_game() {
    win::give_focus_back_to_game();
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

    let deadline = Instant::now() + Duration::from_millis(800);
    let mut found = None;
    let mut last: Option<String> = None;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
        if let Ok(text) = cb.get_text() {
            if looks_like_item(&text) {
                found = Some(text);
                break;
            }
            last = Some(text);
        }
    }
    if found.is_none() {
        // Tanı için: pano hiç değişmedi mi, yoksa item olmayan bir metin mi geldi?
        match &last {
            None => log::info!("pano boş kaldı: oyun kopyalama tuşunu almadı ya da imleç item üzerinde değildi"),
            Some(t) => {
                let head: String = t.chars().take(40).collect();
                log::info!("panoya item olmayan metin geldi: {head:?}");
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
