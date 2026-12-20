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

const SOURCE: &str =
    "https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/dev/src/TreeData";
const REFRESH: Duration = Duration::from_secs(7 * 24 * 3600);
pub const DEFAULT_VERSION: &str = "1_0";

/// Node türü (arayüzde şekil ve boyut)
pub mod kind {
    pub const SMALL: u8 = 0;
    pub const NOTABLE: u8 = 1;
    pub const KEYSTONE: u8 = 2;
    pub const JEWEL: u8 = 3;
    pub const ATTRIBUTE: u8 = 4;
    pub const CLASS_START: u8 = 5;
    pub const ASC_START: u8 = 6;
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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PassiveTree {
    pub version: String,
    pub nodes: Vec<TreeNode>,
    /// (a, b, yay yarıçapı): 0 düz çizgi; işaret yayın yönü
    pub edges: Vec<(u32, u32, f32)>,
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
    for (id, n) in &raw.nodes {
        let Ok(id) = id.parse::<u32>() else { continue };
        if n.is_only_image {
            continue;
        }
        let (Some(g), Some(o), Some(oi)) = (n.group, n.orbit, n.orbit_index) else { continue };
        let Some(Some(gr)) = g.checked_sub(1).and_then(|i| raw.groups.get(i)) else { continue };
        let r = c.orbit_radii.get(o).copied().unwrap_or(0.0);
        let a = c.orbit_angles_by_orbit.get(o).and_then(|v| v.get(oi)).copied().unwrap_or(0.0);
        let k = if n.classes_start.is_some() {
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
        });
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
        if asc_a != asc_b || *ka == kind::CLASS_START && *kb == kind::ASC_START {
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
    Ok(PassiveTree { version: version.to_string(), nodes, edges })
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
        .join(format!("{v}.json"))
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
          "nodes": {
            "1": {"group": 1, "orbit": 0, "orbitIndex": 0, "name": "Start", "classesStart": ["Witch"], "connections": [{"id": 2, "orbit": 0}]},
            "2": {"group": 1, "orbit": 1, "orbitIndex": 1, "name": "Arc", "isNotable": true, "stats": ["x"], "connections": [{"id": 1, "orbit": 0}, {"id": 3, "orbit": -1}]},
            "3": {"group": 1, "orbit": 1, "orbitIndex": 2, "name": "K", "isKeystone": true, "connections": [{"id": 4, "orbit": 2147483647}]},
            "4": {"group": 3, "orbit": 0, "orbitIndex": 0, "name": "Asc", "ascendancyName": "Lich", "isAscendancyStart": true, "connections": [{"id": 1, "orbit": 0}]},
            "root": {"connections": []}
          }
        }"#;
        let t = process("1_0", json).unwrap();
        let n = t.by_id();
        assert_eq!(n.len(), 4);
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
        println!("json {} KB", serde_json::to_vec(&t).unwrap().len() / 1024);
    }
}
