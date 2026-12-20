//! PoE2 pasif ağaç verisi: Path of Building PoE2 projesinin `tree.json`
//! dosyası (MIT lisanslı) indirilir, node konumları hesaplanır ve arayüzün
//! çizebileceği sade bir biçimde önbelleğe yazılır.
//!
//! Node konumu: grup merkezi + yörünge yarıçapı, yörünge açısıyla
//! (`x = gx + r·sin a`, `y = gy − r·cos a`). Grup numaraları 1'den başlar.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};

pub const SOURCE: &str =
    "https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/TreeData";
const REFRESH: Duration = Duration::from_secs(7 * 24 * 3600);
pub const DEFAULT_VERSION: &str = "1_0";
/// Önbellekteki işlenmiş biçimin sürümü (alan eklenince artar)
const FORMAT: &str = "v4";

/// Node türü (arayüzde şekil ve boyut)
pub mod kind {
    pub const SMALL: u8 = 0;
    pub const NOTABLE: u8 = 1;
    pub const KEYSTONE: u8 = 2;
    pub const JEWEL: u8 = 3;
    pub const ATTRIBUTE: u8 = 4;
    pub const CLASS_START: u8 = 5;
    pub const ASC_START: u8 = 6;
    /// Grup ortasındaki süs deseni (tıklanmaz, bağlantısı yok)
    pub const ONLY_IMAGE: u8 = 7;
    /// Görev ödülü node'u
    pub const QUEST: u8 = 8;
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TreeNode {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub k: u8,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stats: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asc: Option<String>,
    /// Başlangıç node'u ise sınıflar (ör. ["Witch", "Sorceress"])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// İkon (`strings` tablosunda sıra)
    #[serde(default)]
    pub ic: u32,
    /// Alınınca yanan arka plan deseni (`strings`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx: Option<u32>,
    /// Özel çerçeve: alınmış, alınmamış, alınabilir (`strings`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ov: Option<[u32; 3]>,
    /// Bağlantıları "planned" dokusuyla çizilir
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pl: bool,
    /// Koşula bağlı node: oyunda gizli, sadece build almışsa gösterilir
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lk: bool,
}

/// Ascendancy arka planı: oyundaki konumu ve doku adı
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AscBg {
    pub x: f32,
    pub y: f32,
    pub image: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PassiveTree {
    pub version: String,
    pub nodes: Vec<TreeNode>,
    /// (a, b, yay yarıçapı): 0 düz çizgi; işaret yayın yönü
    pub edges: Vec<(u32, u32, f32)>,
    /// Doku adları (ikon, desen, çerçeve); node'lar sıra numarasıyla gösterir
    #[serde(default)]
    pub strings: Vec<String>,
    /// Sınıf -> ortadaki sınıf görseli
    #[serde(default)]
    pub class_bg: HashMap<String, String>,
    /// Ascendancy (id ve adıyla) -> arka plan
    #[serde(default)]
    pub asc_bg: HashMap<String, AscBg>,
    /// Yörünge yarıçapları (yay dokusunu seçmek için)
    #[serde(default)]
    pub orbit_radii: Vec<f32>,
}

impl PassiveTree {
    #[cfg(test)]
    pub fn by_id(&self) -> HashMap<u32, &TreeNode> {
        self.nodes.iter().map(|n| (n.id, n)).collect()
    }
}

// --- tree.json ---------------------------------------------------------------

#[derive(Deserialize)]
struct RawTree {
    constants: RawConstants,
    #[serde(default)]
    classes: Vec<RawClass>,
    groups: Vec<Option<RawGroup>>,
    nodes: HashMap<String, RawNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConstants {
    orbit_radii: Vec<f64>,
    orbit_angles_by_orbit: Vec<Vec<f64>>,
}

#[derive(Deserialize)]
struct RawClass {
    name: String,
    background: Option<RawBg>,
    #[serde(default)]
    ascendancies: Vec<RawAsc>,
}

#[derive(Deserialize)]
struct RawAsc {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    background: Option<RawBg>,
}

#[derive(Deserialize)]
struct RawBg {
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    image: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawOverlay {
    alloc: String,
    unalloc: String,
    path: String,
}

#[derive(Deserialize)]
struct RawGroup {
    x: f64,
    y: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawNode {
    group: Option<usize>,
    orbit: Option<usize>,
    orbit_index: Option<usize>,
    name: String,
    stats: Vec<String>,
    connections: Vec<RawConn>,
    ascendancy_name: Option<String>,
    is_notable: bool,
    is_keystone: bool,
    is_jewel_socket: bool,
    is_attribute: bool,
    is_ascendancy_start: bool,
    classes_start: Option<Vec<String>>,
    is_only_image: bool,
    is_quest_reward: bool,
    icon: String,
    active_effect_image: Option<String>,
    node_overlay: Option<RawOverlay>,
    connection_art: Option<String>,
    unlock_constraint: Option<serde_json::Value>,
    /// Anoint tarifi (yalnız anoint ile alınan notable'larda tek başına durur)
    recipe: Option<serde_json::Value>,
    /// Lig mekaniğine bağlı ek jewel yuvası
    sinister: bool,
}

#[derive(Deserialize)]
struct RawConn {
    id: u32,
    #[serde(default)]
    orbit: i64,
}

pub fn process(version: &str, json: &str) -> Result<PassiveTree, String> {
    let raw: RawTree = serde_json::from_str(json).map_err(|e| format!("tree.json: {e}"))?;
    let c = &raw.constants;
    let mut nodes = Vec::with_capacity(raw.nodes.len());
    let mut conns: Vec<(u32, u32, i64)> = vec![];
    let mut strings: Vec<String> = vec![];
    let mut index: HashMap<String, u32> = HashMap::new();
    let mut intern = |s: &str| -> u32 {
        if let Some(i) = index.get(s) {
            return *i;
        }
        let i = strings.len() as u32;
        strings.push(s.to_string());
        index.insert(s.to_string(), i);
        i
    };
    // Kararlı sıra için id'ye göre dolaş
    let mut raw_nodes: Vec<(u32, &RawNode)> =
        raw.nodes.iter().filter_map(|(k, v)| k.parse::<u32>().ok().map(|id| (id, v))).collect();
    raw_nodes.sort_by_key(|(id, _)| *id);
    // Bağlantılar tek yönlü yazılıyor: bir node'a başka node'lardan gelenleri de say
    let linked: std::collections::HashSet<u32> =
        raw.nodes.values().flat_map(|n| n.connections.iter().map(|c| c.id)).collect();
    for (id, n) in raw_nodes {
        // Oyundaki ağaçta görünmeyen, hiçbir yere bağlı olmayan node'lar:
        // yalnız anoint ile alınan notable'lar ve lig mekaniğinin ek yuvaları
        if (n.recipe.is_some() || n.sinister) && n.connections.is_empty() && !linked.contains(&id) {
            continue;
        }
        // Koşullu süs desenleri (ör. lig mekaniği) çizilmez
        if n.is_only_image && (n.unlock_constraint.is_some() || n.active_effect_image.is_none()) {
            continue;
        }
        let (Some(g), Some(o), Some(oi)) = (n.group, n.orbit, n.orbit_index) else { continue };
        let Some(Some(gr)) = g.checked_sub(1).and_then(|i| raw.groups.get(i)) else { continue };
        let r = c.orbit_radii.get(o).copied().unwrap_or(0.0);
        let a = c.orbit_angles_by_orbit.get(o).and_then(|v| v.get(oi)).copied().unwrap_or(0.0);
        let k = if n.is_only_image {
            kind::ONLY_IMAGE
        } else if n.is_quest_reward {
            kind::QUEST
        } else if n.classes_start.is_some() {
            kind::CLASS_START
        } else if n.is_ascendancy_start {
            kind::ASC_START
        } else if n.is_keystone {
            kind::KEYSTONE
        } else if n.is_notable {
            kind::NOTABLE
        } else if n.is_jewel_socket {
            kind::JEWEL
        } else if n.is_attribute {
            kind::ATTRIBUTE
        } else {
            kind::SMALL
        };
        nodes.push(TreeNode {
            id,
            x: (gr.x + r * a.sin()) as f32,
            y: (gr.y - r * a.cos()) as f32,
            k,
            name: n.name.clone(),
            stats: n.stats.clone(),
            asc: n.ascendancy_name.clone(),
            classes: n.classes_start.clone().unwrap_or_default(),
            ic: intern(&n.icon),
            fx: n.active_effect_image.as_deref().map(&mut intern),
            ov: n.node_overlay.as_ref().map(|o| [intern(&o.alloc), intern(&o.unalloc), intern(&o.path)]),
            pl: n.connection_art.as_deref() == Some("CharacterPlanned"),
            lk: n.unlock_constraint.is_some(),
        });
        if k == kind::ONLY_IMAGE {
            continue;
        }
        for cn in &n.connections {
            conns.push((id, cn.id, cn.orbit));
        }
    }
    nodes.sort_by_key(|n| n.id);
    let present: HashMap<u32, (&Option<String>, u8)> = nodes.iter().map(|n| (n.id, (&n.asc, n.k))).collect();
    let mut seen = HashSet::new();
    let mut edges = vec![];
    for (a, b, orbit) in conns {
        let (Some((asc_a, ka)), Some((asc_b, kb))) = (present.get(&a), present.get(&b)) else { continue };
        // Ana ağaç ile ascendancy arasındaki bağlantı çizilmez (uzakta durur)
        if asc_a != asc_b
            || *ka == kind::CLASS_START && *kb == kind::ASC_START
            || *ka == kind::ONLY_IMAGE
            || *kb == kind::ONLY_IMAGE
        {
            continue;
        }
        if orbit.abs() >= i32::MAX as i64 {
            continue;
        }
        if !seen.insert((a.min(b), a.max(b))) {
            continue;
        }
        let r = c.orbit_radii.get(orbit.unsigned_abs() as usize).copied().unwrap_or(0.0);
        let r = (r * orbit.signum() as f64) as f32;
        // Küçük id önce; uçlar yer değiştirince yayın yönü de döner
        edges.push(if a < b { (a, b, r) } else { (b, a, -r) });
    }
    edges.sort_by_key(|e| (e.0, e.1));
    let mut class_bg = HashMap::new();
    let mut asc_bg = HashMap::new();
    for cl in &raw.classes {
        if let Some(bg) = &cl.background {
            class_bg.insert(cl.name.clone(), bg.image.clone());
        }
        for a in &cl.ascendancies {
            let Some(bg) = &a.background else { continue };
            let v = AscBg { x: bg.x as f32, y: bg.y as f32, image: bg.image.clone() };
            for key in [&a.id, &a.name] {
                if !key.is_empty() {
                    asc_bg.insert(key.clone(), v.clone());
                }
            }
        }
    }
    let orbit_radii = c.orbit_radii.iter().map(|r| *r as f32).collect();
    Ok(PassiveTree { version: version.to_string(), nodes, edges, strings, class_bg, asc_bg, orbit_radii })
}

// --- önbellek ------------------------------------------------------------------

#[derive(Default)]
pub struct TreeCache(Mutex<HashMap<String, Arc<PassiveTree>>>);

fn valid_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 8 && v.chars().all(|c| c.is_ascii_digit() || c == '_')
}

fn cache_path(app: &AppHandle, v: &str) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tree")
        .join(format!("{v}.{FORMAT}.json"))
}

fn read_cache(path: &PathBuf) -> Option<(PassiveTree, bool)> {
    let meta = std::fs::metadata(path).ok()?;
    let fresh = meta
        .modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .map(|age| age < REFRESH)
        .unwrap_or(false);
    let tree = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some((tree, fresh))
}

/// İstenen sürümün ağacı (bellek -> disk -> GitHub).
pub async fn get(app: &AppHandle, version: &str) -> Result<Arc<PassiveTree>, String> {
    let v = if valid_version(version) { version } else { DEFAULT_VERSION };
    let state = app.state::<TreeCache>();
    if let Some(t) = state.0.lock().unwrap().get(v) {
        return Ok(t.clone());
    }
    let path = cache_path(app, v);
    let cached = read_cache(&path);
    let tree = match cached {
        Some((t, true)) => t,
        other => match download(v).await {
            Ok(t) => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Ok(bytes) = serde_json::to_vec(&t) {
                    let _ = std::fs::write(&path, bytes);
                }
                t
            }
            Err(e) => match other {
                Some((t, _)) => {
                    log::warn!("pasif ağaç güncellenemedi, önbellek kullanılıyor: {e}");
                    t
                }
                None if v != DEFAULT_VERSION => {
                    log::warn!("ağaç {v} bulunamadı ({e}), {DEFAULT_VERSION} kullanılıyor");
                    return Box::pin(get(app, DEFAULT_VERSION)).await;
                }
                None => return Err(e),
            },
        },
    };
    let tree = Arc::new(tree);
    state.0.lock().unwrap().insert(v.to_string(), tree.clone());
    Ok(tree)
}

async fn download(v: &str) -> Result<PassiveTree, String> {
    let url = format!("{SOURCE}/{v}/tree.json");
    let client = reqwest::Client::builder()
        .user_agent(concat!("ExileLens/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let text = resp.text().await.map_err(|e| e.to_string())?;
    let v2 = v.to_string();
    tauri::async_runtime::spawn_blocking(move || process(&v2, &text))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_kinds_and_edges() {
        let json = r#"{
          "constants": {"orbitRadii": [0, 82], "orbitAnglesByOrbit": [[0], [0, 1.5707963267949, 3.14159265358979]]},
          "groups": [{"x": 100, "y": 200}, null, {"x": 0, "y": 0}],
          "classes": [{"name": "Witch", "background": {"image": "ClassesWitch"},
                       "ascendancies": [{"id": "Lich", "name": "Lich", "background": {"x": 5, "y": 6, "image": "ClassesLich"}}]}],
          "nodes": {
            "1": {"group": 1, "orbit": 0, "orbitIndex": 0, "name": "Start", "classesStart": ["Witch"], "connections": [{"id": 2, "orbit": 0}]},
            "2": {"group": 1, "orbit": 1, "orbitIndex": 1, "name": "Arc", "isNotable": true, "stats": ["x"], "connections": [{"id": 1, "orbit": 0}, {"id": 3, "orbit": -1}]},
            "3": {"group": 1, "orbit": 1, "orbitIndex": 2, "name": "K", "isKeystone": true, "connections": [{"id": 4, "orbit": 2147483647}]},
            "4": {"group": 3, "orbit": 0, "orbitIndex": 0, "name": "Asc", "ascendancyName": "Lich", "isAscendancyStart": true, "connections": [{"id": 1, "orbit": 0}]},
            "5": {"group": 3, "orbit": 0, "orbitIndex": 0, "name": "Deco", "isOnlyImage": true, "icon": "I", "activeEffectImage": "P"},
            "6": {"group": 3, "orbit": 0, "orbitIndex": 0, "name": "Gated", "isOnlyImage": true, "activeEffectImage": "P", "unlockConstraint": {"x": 1}},
            "7": {"group": 1, "orbit": 0, "orbitIndex": 0, "name": "AnointOnly", "isNotable": true, "recipe": ["A"], "connections": []},
            "8": {"group": 1, "orbit": 0, "orbitIndex": 0, "name": "Sinister", "isJewelSocket": true, "sinister": true, "connections": []},
            "root": {"connections": []}
          }
        }"#;
        let t = process("1_0", json).unwrap();
        let n = t.by_id();
        assert_eq!(n.len(), 5, "koşullu süs deseni, yalnız anoint notable'ı ve ek yuva atlanır");
        assert_eq!(n[&5].k, kind::ONLY_IMAGE);
        assert_eq!(t.strings[n[&5].fx.unwrap() as usize], "P");
        assert_eq!(t.strings[n[&5].ic as usize], "I");
        assert_eq!(t.class_bg["Witch"], "ClassesWitch");
        assert_eq!((t.asc_bg["Lich"].x, t.asc_bg["Lich"].image.as_str()), (5.0, "ClassesLich"));
        assert_eq!((n[&1].x, n[&1].y, n[&1].k), (100.0, 200.0, kind::CLASS_START));
        assert_eq!(n[&1].classes, vec!["Witch"]);
        // orbitIndex 1 = 90°: sağa 82
        assert!((n[&2].x - 182.0).abs() < 0.01 && (n[&2].y - 200.0).abs() < 0.01);
        assert_eq!(n[&2].k, kind::NOTABLE);
        assert_eq!(n[&3].k, kind::KEYSTONE);
        assert_eq!(n[&4].asc.as_deref(), Some("Lich"));
        // 1-2 tekrarlanmaz, 2-3 yay (-82), gizli ve ascendancy bağlantıları yok
        assert_eq!(t.edges, vec![(1, 2, 0.0), (2, 3, -82.0)]);
    }

    /// Gerçek veri: `cargo test real_tree -- --ignored --nocapture` (tree.json indirir)
    #[test]
    #[ignore]
    fn real_tree() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let t = rt.block_on(download(DEFAULT_VERSION)).unwrap();
        let notables = t.nodes.iter().filter(|n| n.k == kind::NOTABLE).count();
        println!("node {} edge {} notable {}", t.nodes.len(), t.edges.len(), notables);
        assert!(t.nodes.len() > 4000 && t.edges.len() > 4000);
        let json = serde_json::to_vec(&t).unwrap();
        println!("json {} KB", json.len() / 1024);
        // Tarayıcı önizlemesi için: EL_TREE_OUT=static/devart/tree.json
        if let Ok(out) = std::env::var("EL_TREE_OUT") {
            std::fs::write(out, json).unwrap();
        }
    }
}
