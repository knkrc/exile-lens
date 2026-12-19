//! Kampanya takibi: oyunun Client.txt log dosyasını izler, girilen bölgeyi
//! ve karakter seviyesini çıkarır, arayüze `campaign` olayı olarak yollar.
//!
//! İlgili log satırları (PoE2 1.0):
//! `… [DEBUG Client 1288512] Generating level 54 area "G5_1" with seed 3808757069`
//! `… [INFO Client 1288512] [SCENE] Set Source [Oriath Harbour]`
//! `… [INFO Client 1288512] : CharName (Warrior) is now level 2`

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::SettingsState;

/// Arayüzle paylaşılan rota verisi (tek kaynak).
const ROUTE_JSON: &str = include_str!("../../src/lib/campaign/route.json");

/// Açılışta geriye doğru taranacak en fazla bayt (son seviye satırı için).
const MAX_BACKSCAN: u64 = 96 * 1024 * 1024;
const CHUNK: u64 = 4 * 1024 * 1024;

static RE_AREA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"Generating level (\d+) area "([^"]+)" with seed"#).unwrap()
});
static RE_SCENE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[SCENE\] Set Source \[(.+)\]\s*$").unwrap());
static RE_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\] : (.+) \(([^)]+)\) is now level (\d+)\s*$").unwrap()
});

#[derive(Deserialize)]
struct RouteFile {
    zones: Vec<RouteZone>,
}

#[derive(Deserialize)]
struct RouteZone {
    id: String,
    act: u32,
    #[serde(default)]
    town: bool,
}

struct RouteIndex {
    /// bölge id -> (rota sırası, act, kasaba mı)
    by_id: HashMap<String, (usize, u32, bool)>,
}

static ROUTE: LazyLock<RouteIndex> = LazyLock::new(|| {
    let file: RouteFile = serde_json::from_str(ROUTE_JSON).expect("route.json");
    RouteIndex {
        by_id: file
            .zones
            .into_iter()
            .enumerate()
            .map(|(i, z)| (z.id, (i, z.act, z.town)))
            .collect(),
    }
});

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CampaignState {
    pub log_found: bool,
    pub log_path: Option<String>,
    pub area_id: Option<String>,
    pub area_name: Option<String>,
    pub area_level: Option<u32>,
    pub char_name: Option<String>,
    pub char_class: Option<String>,
    pub char_level: Option<u32>,
    /// Rotada ulaşılan en ileri bölge (kasabaya dönünce ilerleme kaybolmasın)
    pub furthest_id: Option<String>,
}

impl CampaignState {
    fn apply(&mut self, ev: Event) {
        match ev {
            Event::Area { id, level } => {
                self.area_id = Some(id.clone());
                self.area_level = Some(level);
                self.area_name = None;
                self.advance(&id);
            }
            Event::Scene(name) => {
                if self.area_name.is_none() {
                    self.area_name = Some(name);
                }
            }
            Event::Level { name, class, level } => {
                self.char_name = Some(name);
                self.char_class = Some(class);
                self.char_level = Some(level);
            }
        }
    }

    fn advance(&mut self, id: &str) {
        let Some(&(idx, act, town)) = ROUTE.by_id.get(id) else {
            return;
        };
        let current = self
            .furthest_id
            .as_ref()
            .and_then(|f| ROUTE.by_id.get(f))
            .copied();
        match current {
            None => self.furthest_id = Some(id.to_string()),
            Some((f_idx, f_act, _)) => {
                if act < f_act && !town {
                    // Daha önceki bir act'in normal bölgesi: büyük ihtimalle
                    // yeni karakter, ilerlemeyi sıfırla.
                    self.furthest_id = Some(id.to_string());
                } else if idx > f_idx {
                    self.furthest_id = Some(id.to_string());
                }
            }
        }
    }
}

enum Event {
    Area { id: String, level: u32 },
    Scene(String),
    Level { name: String, class: String, level: u32 },
}

fn parse_line(line: &str) -> Option<Event> {
    if let Some(c) = RE_AREA.captures(line) {
        return Some(Event::Area {
            id: c[2].to_string(),
            level: c[1].parse().ok()?,
        });
    }
    if let Some(c) = RE_SCENE.captures(line) {
        let name = c[1].trim();
        // "(null)", "(unknown)", "Act 5" (dünya haritası), "Atlas" bölge değildir.
        if name.starts_with('(') || name.starts_with("Act ") || name == "Atlas" {
            return None;
        }
        return Some(Event::Scene(name.to_string()));
    }
    if line.contains("is now level") {
        if let Some(c) = RE_LEVEL.captures(line) {
            return Some(Event::Level {
                name: c[1].to_string(),
                class: c[2].to_string(),
                level: c[3].parse().ok()?,
            });
        }
    }
    None
}

/// Client.txt yolunu bulur: ayar > Steam kütüphaneleri > standalone.
pub fn find_log(configured: &str) -> Option<PathBuf> {
    if !configured.trim().is_empty() {
        let p = PathBuf::from(configured.trim());
        return p.is_file().then_some(p);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    let steam_roots = [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
    ];
    for root in steam_roots {
        let root = Path::new(root);
        candidates.push(root.join(r"steamapps\common\Path of Exile 2\logs\Client.txt"));
        // Diğer Steam kütüphaneleri
        if let Ok(vdf) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
            for line in vdf.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("\"path\"") {
                    let lib = rest.trim().trim_matches('"').replace(r"\\", r"\");
                    candidates.push(
                        Path::new(&lib).join(r"steamapps\common\Path of Exile 2\logs\Client.txt"),
                    );
                }
            }
        }
    }
    candidates.push(PathBuf::from(
        r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt",
    ));
    candidates.push(PathBuf::from(
        r"C:\Program Files\Grinding Gear Games\Path of Exile 2\logs\Client.txt",
    ));
    candidates.into_iter().find(|p| p.is_file())
}

/// Dosyanın sonundan geriye doğru tarayıp son bölgeyi ve son seviye
/// satırını bulur. Dev log'larda (yüzlerce MB) tüm dosya okunmaz.
fn initial_scan(path: &Path) -> std::io::Result<(CampaignState, u64)> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut state = CampaignState::default();
    let mut end = len;
    let mut have_area = false;
    let mut have_level = false;
    // Eskiden yeniye uygulanacak olaylar
    let mut chunks: Vec<Vec<Event>> = Vec::new();

    while end > 0 && len - end < MAX_BACKSCAN && !(have_area && have_level) {
        let start = end.saturating_sub(CHUNK);
        f.seek(SeekFrom::Start(start))?;
        let mut buf = vec![0u8; (end - start) as usize];
        f.read_exact(&mut buf)?;
        // Parça ortasında başlayan yarım satırı atla; o satır bir önceki
        // (daha eski) parçanın sonuna dahil edilir.
        let skip = if start > 0 {
            buf.iter().position(|&b| b == b'\n').map(|i| i + 1).unwrap_or(buf.len())
        } else {
            0
        };
        let text = String::from_utf8_lossy(&buf[skip..]);
        let events: Vec<Event> = text.lines().filter_map(parse_line).collect();
        have_area |= events.iter().any(|e| matches!(e, Event::Area { .. }));
        have_level |= events.iter().any(|e| matches!(e, Event::Level { .. }));
        chunks.push(events);
        if start == 0 {
            break;
        }
        end = if skip >= buf.len() { start } else { start + skip as u64 };
    }
    for events in chunks.into_iter().rev() {
        for ev in events {
            state.apply(ev);
        }
    }
    Ok((state, len))
}

pub struct CampaignTracker {
    state: RwLock<CampaignState>,
}

impl CampaignTracker {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(CampaignState::default()),
        }
    }

    pub fn get(&self) -> CampaignState {
        self.state.read().unwrap().clone()
    }
}

/// Log izleyici thread'i. Yeni satırlar geldikçe durumu günceller.
pub fn spawn_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut path: Option<PathBuf> = None;
        let mut pos: u64 = 0;
        let mut configured = String::new();
        let mut last_search = std::time::Instant::now() - Duration::from_secs(60);

        loop {
            let s = app.state::<SettingsState>().get();
            if s.client_log_path != configured {
                configured = s.client_log_path.clone();
                path = None;
            }

            if path.is_none() && last_search.elapsed() > Duration::from_secs(10) {
                last_search = std::time::Instant::now();
                if let Some(p) = find_log(&configured) {
                    match initial_scan(&p) {
                        Ok((mut st, len)) => {
                            st.log_found = true;
                            st.log_path = Some(p.display().to_string());
                            pos = len;
                            publish(&app, st);
                            path = Some(p);
                        }
                        Err(e) => log::warn!("Client.txt okunamadı: {e}"),
                    }
                } else {
                    let tracker = app.state::<CampaignTracker>();
                    if tracker.get().log_found || tracker.get().log_path.is_none() {
                        publish(&app, CampaignState::default());
                    }
                }
            }

            if let Some(p) = &path {
                match read_new(p, &mut pos) {
                    Ok(events) if !events.is_empty() => {
                        let mut st = app.state::<CampaignTracker>().get();
                        for ev in events {
                            st.apply(ev);
                        }
                        publish(&app, st);
                    }
                    Ok(_) => {}
                    Err(_) => path = None,
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

fn read_new(path: &Path, pos: &mut u64) -> std::io::Result<Vec<Event>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    if len < *pos {
        // Dosya küçüldü (oyun yeni log başlattı)
        *pos = 0;
    }
    if len == *pos {
        return Ok(Vec::new());
    }
    f.seek(SeekFrom::Start(*pos))?;
    let mut buf = Vec::with_capacity((len - *pos) as usize);
    f.take(len - *pos).read_to_end(&mut buf)?;
    // Sadece tamamlanmış satırları işle.
    let complete = buf.iter().rposition(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
    *pos += complete as u64;
    let text = String::from_utf8_lossy(&buf[..complete]);
    Ok(text.lines().filter_map(parse_line).collect())
}

fn publish(app: &AppHandle, st: CampaignState) {
    let tracker = app.state::<CampaignTracker>();
    let changed = {
        let mut cur = tracker.state.write().unwrap();
        let changed = *cur != st;
        *cur = st.clone();
        changed
    };
    if changed {
        let _ = app.emit("campaign", st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_lines() {
        let mut st = CampaignState::default();
        for line in [
            r#"2026/12/11 19:43:02 3293921265 2caa05ff [DEBUG Client 1288512] Generating level 54 area "G5_1" with seed 3808757069"#,
            "2026/12/11 19:43:03 3293922046 775ae813 [INFO Client 1288512] [SCENE] Set Source [(null)]",
            "2026/12/11 19:43:03 3293922046 775ae813 [INFO Client 1288512] [SCENE] Set Source [Oriath Harbour]",
            "2026/12/11 19:43:09 3293922046 775ae813 [INFO Client 1288512] [SCENE] Set Source [Act 5]",
            "2026/12/11 13:02:34 3269893109 3ef23181 [INFO Client 1288512] : Some Name (Warrior) is now level 55",
        ] {
            if let Some(ev) = parse_line(line) {
                st.apply(ev);
            }
        }
        assert_eq!(st.area_id.as_deref(), Some("G5_1"));
        assert_eq!(st.area_name.as_deref(), Some("Oriath Harbour"));
        assert_eq!(st.area_level, Some(54));
        assert_eq!(st.char_name.as_deref(), Some("Some Name"));
        assert_eq!(st.char_class.as_deref(), Some("Warrior"));
        assert_eq!(st.char_level, Some(55));
        assert_eq!(st.furthest_id.as_deref(), Some("G5_1"));
    }

    #[test]
    fn town_does_not_reset_progress() {
        let mut st = CampaignState::default();
        st.advance("G1_4");
        st.advance("G1_town");
        assert_eq!(st.furthest_id.as_deref(), Some("G1_4"));
        st.advance("G1_5");
        assert_eq!(st.furthest_id.as_deref(), Some("G1_5"));
        // Yeni karakter Act 1'e döndü
        st.advance("G2_1");
        st.advance("G1_1");
        assert_eq!(st.furthest_id.as_deref(), Some("G1_1"));
    }

    /// Gerçek Client.txt ile: `CLIENT_LOG=<yol> cargo test real_log -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_log() {
        let p = PathBuf::from(std::env::var("CLIENT_LOG").unwrap());
        let t = std::time::Instant::now();
        let (st, len) = initial_scan(&p).unwrap();
        println!("{len} bayt, {:?}: area={:?} name={:?} lvl={:?} furthest={:?} char_level={:?} class={:?}",
            t.elapsed(), st.area_id, st.area_name, st.area_level, st.furthest_id, st.char_level, st.char_class);
        assert!(st.area_id.is_some());
    }
}
