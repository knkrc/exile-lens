//! Builds sekmesi: poe.ninja'nın herkese açık ascendancy popülerlik verisi
//! ve rehber sitelerini (poe.ninja, Mobalytics, Maxroll) uygulama içi bir
//! tarayıcı penceresinde açma.
//!
//! Not: poe.ninja'nın karakter/skill araması `/api/protected/` altında ve
//! sitenin kendisi için; onu kullanmıyoruz. Mobalytics ve Maxroll'dan veri
//! çekmiyoruz (Maxroll robots.txt yasaklıyor, Mobalytics bot korumalı);
//! sadece kullanıcının görüntülemesi için sayfalarını açıyoruz. Kullanıcı o
//! sayfada sitenin kendi düğmesiyle PoB kodunu kopyalar ya da `.build` dosyasını
//! indirirse build kütüphaneye eklenir (`capture`).

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::Mutex;

const TTL: Duration = Duration::from_secs(10 * 60);
const INDEX_URL: &str = "https://poe.ninja/poe2/api/data/build-index-state";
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexState {
    league_builds: Vec<RawLeague>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLeague {
    league_name: String,
    league_url: String,
    #[serde(default)]
    total: u64,
    #[serde(default)]
    status: i32,
    #[serde(default)]
    category: i32,
    #[serde(default)]
    hardcore: bool,
    #[serde(default)]
    frozen: bool,
    #[serde(default)]
    statistics: Vec<ClassStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassStat {
    pub class: String,
    pub percentage: f64,
    /// 1: yükseliyor, -1: düşüyor, 0: sabit
    #[serde(default)]
    pub trend: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLeague {
    pub name: String,
    pub url: String,
    pub total: u64,
    pub hardcore: bool,
    pub ssf: bool,
    pub classes: Vec<ClassStat>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Popularity {
    pub leagues: Vec<BuildLeague>,
    /// Unix saniye
    pub fetched_at: u64,
}

/// Sadece güncel ana ligler (challenge + Standard); private ve eski ligler hariç.
fn parse(json: &str) -> Result<Vec<BuildLeague>, String> {
    let st: IndexState = serde_json::from_str(json).map_err(|e| format!("parse: {e}"))?;
    Ok(st
        .league_builds
        .into_iter()
        .filter(|l| l.status == 0 && !l.frozen && l.category <= 1 && !l.statistics.is_empty())
        .map(|l| BuildLeague {
            ssf: l.league_name.split_whitespace().any(|w| w == "SSF"),
            name: l.league_name,
            url: l.league_url,
            total: l.total,
            hardcore: l.hardcore,
            classes: l.statistics,
        })
        .collect())
}

#[derive(Default)]
pub struct Builds {
    cache: Mutex<Option<(Instant, Popularity)>>,
}

impl Builds {
    pub async fn popularity(&self, http: &reqwest::Client, force: bool) -> Result<Popularity, String> {
        let mut guard = self.cache.lock().await;
        if let Some((at, p)) = guard.as_ref() {
            if !force && at.elapsed() < TTL {
                return Ok(p.clone());
            }
        }
        let res = http
            .get(INDEX_URL)
            .send()
            .await
            .map_err(|e| format!("network: {e}"))?
            .error_for_status()
            .map_err(|e| format!("http: {e}"))?;
        let text = res.text().await.map_err(|e| format!("network: {e}"))?;
        let p = Popularity {
            leagues: parse(&text)?,
            fetched_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        *guard = Some((Instant::now(), p.clone()));
        Ok(p)
    }
}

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

fn is_build_file(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("build"))
}

/// Rehber penceresinde indirilen `.build` dosyası İndirilenler yerine geçici
/// klasöre alınır ve kütüphaneye eklenir. Diğer indirmeler olduğu gibi sürer.
fn on_download(win: tauri::Webview, ev: tauri::webview::DownloadEvent<'_>) -> bool {
    use tauri::webview::DownloadEvent;
    let tmp = std::env::temp_dir().join("exile-lens-builds");
    match ev {
        DownloadEvent::Requested { destination, .. } if is_build_file(destination) => {
            if std::fs::create_dir_all(&tmp).is_ok() {
                if let Some(n) = destination.file_name() {
                    *destination = tmp.join(n);
                }
            }
        }
        DownloadEvent::Finished { path: Some(path), success: true, .. } if is_build_file(&path) && path.starts_with(&tmp) => {
            let small = std::fs::metadata(&path).is_ok_and(|m| m.len() < 4_000_000);
            let text = small.then(|| std::fs::read_to_string(&path).ok()).flatten();
            let _ = std::fs::remove_file(&path);
            if let Some(text) = text {
                let source = win.url().map(|u| u.to_string()).unwrap_or_default();
                capture(win.app_handle().clone(), text, source);
            }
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
                capture(app.clone(), t.to_string(), source);
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// Build'i kütüphaneye ekler ve ana pencerede açtırır ("build-imported").
fn capture(app: AppHandle, text: String, source: String) {
    use tauri::Emitter;
    tauri::async_runtime::spawn(async move {
        match crate::import_text(&app, &text, "", &source).await {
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
    fn keeps_only_current_main_leagues() {
        let json = r#"{"leagueBuilds":[
          {"leagueName":"Conquerors of Wraeclast","leagueUrl":"cow","total":100,"status":0,"category":0,"hardcore":false,"frozen":false,
           "statistics":[{"class":"Titan","percentage":12.5,"trend":1}]},
          {"leagueName":"HC SSF Conquerors of Wraeclast","leagueUrl":"cowhcssf","total":5,"status":0,"category":0,"hardcore":true,"frozen":false,
           "statistics":[{"class":"Lich","percentage":50,"trend":-1}]},
          {"leagueName":"Some Private (PL1)","leagueUrl":"pl1","total":9,"status":0,"category":2,"statistics":[{"class":"Lich","percentage":50,"trend":0}]},
          {"leagueName":"Old","leagueUrl":"old","total":9,"status":1,"category":0,"statistics":[]},
          {"leagueName":"Early Access","leagueUrl":"ea","total":9,"status":2,"category":1,"frozen":true,"statistics":[]}
        ]}"#;
        let l = parse(json).unwrap();
        assert_eq!(l.len(), 2);
        assert!(!l[0].ssf && !l[0].hardcore);
        assert!(l[1].ssf && l[1].hardcore);
        assert_eq!(l[0].classes[0].class, "Titan");
    }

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
