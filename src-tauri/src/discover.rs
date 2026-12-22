//! Keşfet: oyuncuların herkese açık paylaştığı gerçek build'ler.
//!
//! Kaynak pob.codes: siteden "trend" ve saatlik "rastgele" listeleri alınır
//! (sunucu 15 dk önbellek öneriyor, daha sık sorulmaz). Listede yalnız skill ve
//! ascendancy var; yazarın verdiği ad build'in içinde. Bu yüzden listelenen her
//! build'in kodu, Path of Building'in de kullandığı `/raw` adresinden bir kez,
//! teker teker ve aralıklı iner, diskte kalır. Görülen build'ler yerelde birikir. poe2db.tw bağlantıları sitenin üçüncü
//! taraf uygulamalar için belgelediği `/pob/:id/raw` ile çözülür.

use crate::pob::{self, Build};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

const TTL: u64 = 15 * 60;
const KEEP: usize = 200;
const HOT_URL: &str = "https://pob.codes/api/hot-builds?game=poe2";
const RANDOM_URL: &str = "https://pob.codes/api/random-builds?game=poe2";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub id: String,
    pub url: String,
    pub main_skill: String,
    pub class_name: String,
    pub ascendancy: String,
    pub level: u32,
    pub patch: String,
    pub life: String,
    pub energy_shield: String,
    pub dps: String,
    /// Trend listesindeki sırası (0 = ilk); listede değilse `None`
    pub hot: Option<usize>,
    /// Listede son görüldüğü zaman (Unix saniye)
    pub seen: u64,
    /// Build'in içinden: yazarın verdiği ad, alt başlık, öne çıkan skill'ler
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub skills: Vec<String>,
    /// Kod okundu (ad bulunmasa da yeniden denenmez)
    #[serde(default)]
    pub read: bool,
}

impl Found {
    fn read_from(&mut self, b: &Build) {
        (self.name, self.tagline) = crate::build_name::authored(b);
        self.skills = crate::build_name::key_skills(b);
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub builds: Vec<Found>,
    pub fetched_at: u64,
    /// Son yenileme başarısız oldu, eski liste gösteriliyor
    #[serde(default)]
    pub stale: bool,
}

#[derive(Default)]
pub struct Discover {
    cache: Mutex<Option<Listing>>,
    reading: std::sync::atomic::AtomicBool,
}

#[derive(Deserialize)]
struct RawList {
    #[serde(default)]
    items: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawItem {
    id: String,
    snapshot: Option<RawSnap>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct RawSnap {
    title: String,
    level: u32,
    patch_version: String,
    life: String,
    energy_shield: String,
    dps: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn valid_id(id: &str) -> bool {
    (4..=40).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// "Lightning Arrow / Deadeye (Ranger) (PoE 2)" -> (skill, ascendancy, class);
/// ascendancy seçilmemişse "Radiance / Huntress (PoE 2)".
fn split_title(t: &str) -> Option<(String, String, String)> {
    let t = t.trim().strip_suffix("(PoE 2)")?.trim();
    let (skill, who) = t.rsplit_once(" / ")?;
    Some(match who.strip_suffix(')').and_then(|w| w.rsplit_once(" (")) {
        Some((asc, class)) => (skill.into(), asc.into(), class.into()),
        None => (skill.into(), String::new(), who.into()),
    })
}

fn parse_list(json: &str, hot: bool, seen: u64) -> Result<Vec<Found>, String> {
    let raw: RawList = serde_json::from_str(json).map_err(|e| format!("parse: {e}"))?;
    Ok(raw
        .items
        .into_iter()
        .filter(|i| valid_id(&i.id))
        .filter_map(|i| {
            let s = i.snapshot?;
            let (main_skill, ascendancy, class_name) = split_title(&s.title)?;
            Some((i.id, s, main_skill, ascendancy, class_name))
        })
        .enumerate()
        .map(|(n, (id, s, main_skill, ascendancy, class_name))| Found {
            url: format!("https://pob.codes/b/{id}"),
            id,
            main_skill,
            class_name,
            ascendancy,
            level: s.level,
            patch: s.patch_version,
            life: s.life,
            energy_shield: s.energy_shield,
            dps: s.dps,
            hot: hot.then_some(n),
            seen,
            name: String::new(),
            tagline: String::new(),
            skills: vec![],
            read: false,
        })
        .collect())
}

/// Yeni listeyi eskilerle birleştirir: trend olanlar sırasıyla önde, sonra en
/// son görülenler. Trend'den düşen eski build'ler listede kalır.
fn merge(old: Vec<Found>, new: Vec<Found>) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    for mut f in new {
        // Aynı build iki listede de olabilir; trend bilgisi korunur
        if !out.iter().any(|o| o.id == f.id) {
            // Daha önce okunan ad ve skill'ler kaybolmasın
            if let Some(o) = old.iter().find(|o| o.id == f.id && o.read) {
                (f.name, f.tagline, f.skills, f.read) = (o.name.clone(), o.tagline.clone(), o.skills.clone(), true);
            }
            out.push(f);
        }
    }
    for mut f in old {
        if !out.iter().any(|o| o.id == f.id) {
            f.hot = None;
            out.push(f);
        }
    }
    out.sort_by_key(|f| (f.hot.unwrap_or(usize::MAX), std::cmp::Reverse(f.seen)));
    out.truncate(KEEP);
    out
}

fn dir(app: &AppHandle) -> PathBuf {
    app.path().app_local_data_dir().unwrap_or_else(|_| PathBuf::from(".")).join("discover")
}

async fn text(http: &reqwest::Client, url: &str) -> Result<String, String> {
    let r = http
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("not-found".into());
    }
    let r = r.error_for_status().map_err(|e| format!("http: {e}"))?;
    r.text().await.map_err(|e| format!("network: {e}"))
}

impl Discover {
    /// Liste 15 dakikadan yeniyse ağa çıkılmaz (elle yenilemede de).
    pub async fn list(&self, app: &AppHandle, http: &reqwest::Client) -> Listing {
        let mut slot = self.cache.lock().await;
        let path = dir(app).join("list.json");
        let old = slot
            .take()
            .or_else(|| std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()))
            .unwrap_or_default();
        let t = now();
        if t.saturating_sub(old.fetched_at) < TTL {
            *slot = Some(old.clone());
            return old;
        }
        let (hot, random) = tokio::join!(text(http, HOT_URL), text(http, RANDOM_URL));
        let mut new = vec![];
        let mut ok = false;
        for (r, is_hot) in [(hot, true), (random, false)] {
            match r.and_then(|j| parse_list(&j, is_hot, t)) {
                Ok(l) => {
                    ok = true;
                    new.extend(l);
                }
                Err(e) => log::warn!("keşfet listesi alınamadı: {e}"),
            }
        }
        let l = if ok {
            let l = Listing { builds: merge(old.builds, new), fetched_at: t, stale: false };
            let _ = std::fs::create_dir_all(dir(app));
            let _ = std::fs::write(&path, serde_json::to_vec(&l).unwrap_or_default());
            l
        } else {
            Listing { stale: true, ..old }
        };
        *slot = Some(l.clone());
        l
    }

    /// Build'in PoB kodu (disk -> pob.codes)
    pub async fn code(&self, app: &AppHandle, http: &reqwest::Client, id: &str) -> Result<String, String> {
        if !valid_id(id) {
            return Err("not-found".into());
        }
        let path = dir(app).join(format!("{id}.txt"));
        if let Ok(c) = std::fs::read_to_string(&path) {
            return Ok(c);
        }
        let code = fetch_code(http, &format!("https://api.pob.codes/{id}/raw")).await?;
        let _ = std::fs::create_dir_all(dir(app));
        let _ = std::fs::write(&path, &code);
        Ok(code)
    }

    /// Adı henüz okunmamış build'leri arka planda tek tek okur; her biri
    /// "discover-build" olayıyla arayüze gider. Ağ hatasında o tur biter.
    pub async fn read_names(&self, app: &AppHandle, http: &reqwest::Client) {
        use std::sync::atomic::Ordering;
        use tauri::Emitter;
        if self.reading.swap(true, Ordering::SeqCst) {
            return;
        }
        let ids: Vec<String> = match self.cache.lock().await.as_ref() {
            Some(l) => l.builds.iter().filter(|b| !b.read).map(|b| b.id.clone()).collect(),
            None => vec![],
        };
        for id in &ids {
            let cached = dir(app).join(format!("{id}.txt")).is_file();
            let build = match self.get(app, http, id).await {
                Err(e) if e.starts_with("network") || e.starts_with("http") => {
                    log::warn!("build adı okunamadı ({id}): {e}");
                    break;
                }
                r => r.ok(),
            };
            let mut slot = self.cache.lock().await;
            if let Some(f) = slot.as_mut().and_then(|l| l.builds.iter_mut().find(|b| &b.id == id)) {
                if let Some(b) = &build {
                    f.read_from(b);
                }
                f.read = true;
                let _ = app.emit("discover-build", &*f);
            }
            drop(slot);
            if !cached {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        if !ids.is_empty() {
            if let Some(l) = self.cache.lock().await.as_ref() {
                let _ = std::fs::write(dir(app).join("list.json"), serde_json::to_vec(l).unwrap_or_default());
                prune(&dir(app), &l.builds);
            }
        }
        self.reading.store(false, Ordering::SeqCst);
    }

    pub async fn get(&self, app: &AppHandle, http: &reqwest::Client, id: &str) -> Result<Build, String> {
        pob::parse_code(&self.code(app, http, id).await?).map_err(|e| e.to_string())
    }
}

/// Listeden düşen build'lerin önbellekteki kodlarını siler
fn prune(dir: &std::path::Path, keep: &[Found]) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if p.extension().is_some_and(|x| x == "txt") && !keep.iter().any(|b| b.id == id) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

async fn fetch_code(http: &reqwest::Client, url: &str) -> Result<String, String> {
    let code = text(http, url).await?.trim().to_string();
    pob::parse_code(&code).map_err(|e| e.to_string())?;
    Ok(code)
}

/// Paylaşım bağlantısının ham kod adresi. Otomatik erişime izin vermeyen
/// siteler (pobb.in, poe.ninja, Maxroll) bilerek yok.
fn raw_url(link: &str) -> Option<String> {
    let u: tauri::Url = link.trim().parse().ok()?;
    if u.scheme() != "https" {
        return None;
    }
    let mut seg = u.path_segments()?;
    let (kind, id) = (seg.next()?, seg.next()?);
    if !valid_id(id) {
        return None;
    }
    match (u.host_str()?, kind) {
        ("pob.codes", "b") => Some(format!("https://api.pob.codes/{id}/raw")),
        ("poe2db.tw", "pob") => Some(format!("https://poe2db.tw/pob/{id}/raw")),
        _ => None,
    }
}

pub fn is_link(s: &str) -> bool {
    raw_url(s).is_some()
}

pub async fn resolve(http: &reqwest::Client, link: &str) -> Result<String, String> {
    fetch_code(http, &raw_url(link).ok_or("link")?).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        let s = |a: &str, b: &str, c: &str| Some((a.to_string(), b.to_string(), c.to_string()));
        assert_eq!(split_title("Lightning Arrow / Deadeye (Ranger) (PoE 2)"), s("Lightning Arrow", "Deadeye", "Ranger"));
        assert_eq!(split_title("Radiance / Huntress (PoE 2)"), s("Radiance", "", "Huntress"));
        assert_eq!(split_title("Flicker Strike / Slayer (Duelist)"), None, "PoE1 build'i");
    }

    #[test]
    fn merges_hot_first_and_keeps_old() {
        let j = |ids: &[&str]| {
            let items: Vec<String> = ids
                .iter()
                .map(|i| format!(r#"{{"id":"{i}","snapshot":{{"title":"Spark / Lich (Witch) (PoE 2)","level":90}}}}"#))
                .collect();
            format!(r#"{{"items":[{}]}}"#, items.join(","))
        };
        let mut old = parse_list(&j(&["aaaa", "bbbb"]), true, 10).unwrap();
        (old[1].name, old[1].read) = ("Ad".into(), true);
        let mut new = parse_list(&j(&["cccc", "bbbb"]), true, 20).unwrap();
        new.extend(parse_list(&j(&["dddd", "cccc"]), false, 20).unwrap());
        let m = merge(old, new);
        let ids: Vec<_> = m.iter().map(|f| (f.id.as_str(), f.hot)).collect();
        assert_eq!(ids, vec![("cccc", Some(0)), ("bbbb", Some(1)), ("dddd", None), ("aaaa", None)]);
        assert!(m[1].read && m[1].name == "Ad", "okunan ad yenilemede korunur");
        assert!(!m[0].read);
    }

    #[test]
    fn links() {
        assert_eq!(raw_url("https://pob.codes/b/HX4vrisTV1L?x=1").as_deref(), Some("https://api.pob.codes/HX4vrisTV1L/raw"));
        assert_eq!(raw_url("https://poe2db.tw/pob/eQVFNoqVZrza").as_deref(), Some("https://poe2db.tw/pob/eQVFNoqVZrza/raw"));
        for bad in ["https://pobb.in/abcd", "http://pob.codes/b/abcd", "https://pob.codes/b/../x", "https://pob.codes.evil.com/b/abcd", "x"] {
            assert!(!is_link(bad), "{bad}");
        }
    }

    /// Gerçek liste ve bir build: `cargo test real_discover -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_discover() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let http = reqwest::Client::builder().user_agent(crate::trade::USER_AGENT).build().unwrap();
            let l = parse_list(&text(&http, HOT_URL).await.unwrap(), true, 0).unwrap();
            assert!(!l.is_empty());
            let b = pob::parse_code(&resolve(&http, &l[0].url).await.unwrap()).unwrap();
            println!("{} build; {} {} L{} spec {} item {}", l.len(), b.class_name, b.ascendancy, b.level, b.specs.len(), b.items.len());
            assert!(!b.specs[0].nodes.is_empty() && !b.items.is_empty());
        });
    }
}
