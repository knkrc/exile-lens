//! Builds sekmesi: rehber sitelerini (poe.ninja, Mobalytics, Maxroll) uygulama
//! içi bir tarayıcı penceresinde açma.
//!
//! Not: poe.ninja dış uygulamalara yalnız ekonomi verisini açıyor
//! (poe.ninja/docs/api); build ve karakter verisi çekilmez. Mobalytics ve Maxroll'dan veri
//! çekmiyoruz (Maxroll robots.txt yasaklıyor, Mobalytics bot korumalı);
//! sadece kullanıcının görüntülemesi için sayfalarını açıyoruz. Kullanıcı o
//! sayfada sitenin kendi düğmesiyle PoB kodunu kopyalar ya da `.build` dosyasını
//! indirirse build kütüphaneye eklenir (`capture`).

use std::time::Duration;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

pub const GUIDE_LABEL: &str = "guide";

/// Uygulama içinde açılmasına izin verilen siteler
const GUIDE_HOSTS: &[&str] = &[
    "poe.ninja",
    "mobalytics.gg",
    "maxroll.gg",
    "pobb.in",
    "pob.codes",
    "poe2db.tw",
    "www.pathofexile.com",
];

/// Rehber penceresinde açılabilen bir adres mi?
pub fn is_guide_url(s: &str) -> bool {
    s.parse::<Url>().is_ok_and(|u| allowed(&u))
}

fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|h| GUIDE_HOSTS.iter().any(|a| h == *a || h.ends_with(&format!(".{a}"))))
}

/// Rehber sayfasını uygulama içi pencerede (ya da varsayılan tarayıcıda) açar.
/// Pencere uzak siteyi gösterir ve hiçbir Tauri komutuna erişimi yoktur
/// (capabilities'te listelenmiyor).
/// `side`: pencere ana pencerenin sağına, aynı yükseklikte yerleşir (yan panel).
pub fn open_guide(app: &AppHandle, url: &str, external: bool, side: bool) -> Result<(), String> {
    let url: Url = url.parse().map_err(|_| "invalid-url".to_string())?;
    if !allowed(&url) {
        return Err("invalid-url".into());
    }
    if external {
        use tauri_plugin_opener::OpenerExt;
        return app
            .opener()
            .open_url(url.as_str(), None::<&str>)
            .map_err(|e| e.to_string());
    }
    let win = match app.get_webview_window(GUIDE_LABEL) {
        Some(win) => {
            win.navigate(url).map_err(|e| e.to_string())?;
            let _ = win.unminimize();
            let _ = win.show();
            win
        }
        None => WebviewWindowBuilder::new(app, GUIDE_LABEL, WebviewUrl::External(url))
            .title("Exile Lens · Guide")
            .inner_size(1240.0, 820.0)
            .min_inner_size(520.0, 480.0)
            .background_color(tauri::window::Color(10, 9, 8, 255))
            .on_download(on_download)
            .on_document_title_changed(|_, title| *PAGE_TITLE.lock().unwrap() = title)
            .build()
            .map_err(|e| e.to_string())?,
    };
    watch_copies(app.clone());
    if side {
        dock_right(app, &win);
    }
    let _ = win.set_focus();
    Ok(())
}

/// Rehber penceresindeki sayfanın başlığı: oradan eklenen build adını buradan alır
static PAGE_TITLE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// `.build` ya da (Mobalytics) varyantların `.build` dosyalarını taşıyan zip
fn is_build_file(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("build") || e.eq_ignore_ascii_case("zip"))
}

/// Geçici klasöre alınan indirmenin İndirilenler'deki asıl yeri
static WANTED: std::sync::Mutex<Vec<(std::path::PathBuf, std::path::PathBuf)>> = std::sync::Mutex::new(vec![]);

/// Rehber penceresinde indirilen build dosyası İndirilenler yerine geçici
/// klasöre alınır ve kütüphaneye eklenir. İçinden build çıkmayan zip
/// İndirilenler'e taşınır; diğer indirmeler olduğu gibi sürer.
fn on_download(win: tauri::Webview, ev: tauri::webview::DownloadEvent<'_>) -> bool {
    use tauri::webview::DownloadEvent;
    let tmp = std::env::temp_dir().join("exile-lens-builds");
    match ev {
        DownloadEvent::Requested { destination, .. } if is_build_file(destination) => {
            if std::fs::create_dir_all(&tmp).is_ok() {
                if let Some(n) = destination.file_name() {
                    let to = tmp.join(n);
                    WANTED.lock().unwrap().push((to.clone(), destination.clone()));
                    *destination = to;
                }
            }
        }
        DownloadEvent::Finished { path: Some(path), success, .. } if is_build_file(&path) && path.starts_with(&tmp) => {
            let wanted = {
                let mut w = WANTED.lock().unwrap();
                w.iter().position(|(t, _)| *t == path).map(|i| w.swap_remove(i).1)
            };
            if !success {
                let _ = std::fs::remove_file(&path);
                return true;
            }
            let small = std::fs::metadata(&path).is_ok_and(|m| m.len() < 4_000_000);
            let bytes = small.then(|| std::fs::read(&path).ok()).flatten().unwrap_or_default();
            let texts = match crate::build_file::unzip(&bytes) {
                z if z.is_empty() => String::from_utf8(bytes).ok().filter(|t| crate::build_file::looks_like(t)).into_iter().collect(),
                z => z,
            };
            if texts.is_empty() {
                // Build değilmiş: kullanıcının beklediği yere koy
                if let Some(to) = wanted.filter(|to| !to.exists()) {
                    if std::fs::rename(&path, &to).is_err() && std::fs::copy(&path, &to).is_ok() {
                        let _ = std::fs::remove_file(&path);
                    }
                }
                return true;
            }
            let _ = std::fs::remove_file(&path);
            let source = win.url().map(|u| u.to_string()).unwrap_or_default();
            capture(win.app_handle().clone(), texts, source);
        }
        _ => {}
    }
    true
}

/// Rehber penceresi açık ve öndeyken panoya kopyalanan build'i yakalar.
/// Pano yalnız değiştiğinde okunur; pencere kapanınca izleme durur.
fn watch_copies(app: AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let seq = || unsafe { GetClipboardSequenceNumber() };
        let mut last = seq();
        while let Some(win) = app.get_webview_window(GUIDE_LABEL) {
            std::thread::sleep(Duration::from_millis(400));
            let cur = seq();
            if cur == last {
                continue;
            }
            last = cur;
            // `is_focused` sayfa klavye odağını alınca false döner; ön plan penceresine bak
            let front = unsafe { GetForegroundWindow() }.0 as isize;
            if !win.hwnd().is_ok_and(|h| h.0 as isize == front) {
                continue;
            }
            let Some(text) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()) else { continue };
            let t = text.trim();
            if t.len() < 4_000_000
                && (crate::discover::is_link(t) || crate::build_file::looks_like(t) || crate::pob::parse_code(t).is_ok())
            {
                let source = win.url().map(|u| u.to_string()).unwrap_or_default();
                capture(app.clone(), vec![t.to_string()], source);
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// Build'i kütüphaneye ekler ve ana pencerede açtırır ("build-imported").
fn capture(app: AppHandle, texts: Vec<String>, source: String) {
    use tauri::Emitter;
    let page = crate::build_name::from_page(&PAGE_TITLE.lock().unwrap(), &source);
    tauri::async_runtime::spawn(async move {
        match crate::import_text(&app, &texts, "", &source, &page).await {
            Ok(id) => {
                let _ = app.emit("build-imported", id);
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.unminimize();
                    let _ = main.set_focus();
                }
            }
            Err(e) => log::warn!("guide'dan build alınamadı: {e}"),
        }
    });
}

/// Rehber penceresini ana pencerenin sağına yerleştirir; ekrana sığmazsa
/// ana pencerenin sağ yarısının üstüne biner.
fn dock_right(app: &AppHandle, win: &tauri::WebviewWindow) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let Some(main) = app.get_webview_window("main") else { return };
    let (Ok(pos), Ok(size)) = (main.outer_position(), main.outer_size()) else { return };
    let Ok(Some(mon)) = main.current_monitor() else { return };
    let (mp, ms) = (mon.position(), mon.size());
    let right_edge = mp.x + ms.width as i32;
    let scale = mon.scale_factor();
    let want = (760.0 * scale) as i32;
    let space = right_edge - (pos.x + size.width as i32);
    let (x, w) = if space >= (520.0 * scale) as i32 {
        (pos.x + size.width as i32, want.min(space))
    } else {
        let w = want.min(size.width as i32 / 2).max((520.0 * scale) as i32);
        (pos.x + size.width as i32 - w, w)
    };
    let _ = win.set_size(PhysicalSize::new(w as u32, size.height));
    let _ = win.set_position(PhysicalPosition::new(x, pos.y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_hosts() {
        let ok = |s: &str| allowed(&s.parse().unwrap());
        assert!(ok("https://poe.ninja/poe2/builds/x?class=Titan"));
        assert!(ok("https://mobalytics.gg/poe-2/tier-list"));
        assert!(ok("https://maxroll.gg/poe2/build-guides"));
        assert!(!ok("http://poe.ninja/"));
        assert!(!ok("https://evil-poe.ninja.example.com/"));
        assert!(!ok("https://example.com/"));
    }
}
