//! İçe aktarılan PoB build'lerinin yerel kütüphanesi
//! (`app_config_dir/builds.json`). Kod olduğu gibi saklanır, açılınca çözülür.

use crate::build_name;
use crate::pob::{self, Build};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub class_name: String,
    pub ascendancy: String,
    pub level: u32,
    pub main_skill: Option<String>,
    pub specs: usize,
    pub items: usize,
    pub has_notes: bool,
    /// Yazarın verdiği ad ve alt başlık; yoksa boş
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub tagline: String,
    /// Öne çıkan skill'ler
    #[serde(default)]
    pub skills: Vec<String>,
}

impl Summary {
    pub fn of(b: &Build) -> Self {
        let (title, tagline) = build_name::authored(b);
        Self {
            title,
            tagline,
            skills: build_name::key_skills(b),
            class_name: b.class_name.clone(),
            ascendancy: b.ascendancy.clone(),
            level: b.level,
            main_skill: b.main_skill.clone(),
            specs: b.specs.len(),
            items: b.items.len(),
            has_notes: !b.notes.trim().is_empty(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Rehber adresi (izin verilen sitelerden), boş olabilir
    #[serde(default)]
    pub source: String,
    pub added: u64,
    pub summary: Summary,
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    builds: Vec<StoredEntry>,
    follow: Option<String>,
}

/// Diskteki biçim (kod dahil)
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StoredEntry {
    id: String,
    name: String,
    #[serde(default)]
    source: String,
    added: u64,
    summary: Summary,
    code: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub builds: Vec<Entry>,
    pub follow: Option<String>,
}

pub struct Library {
    path: PathBuf,
    inner: Mutex<Stored>,
}

/// Takip edilen build'in level adımları (rota widget'ı için)
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FollowStep {
    pub title: String,
    pub level: Option<u32>,
    /// Bir önceki adıma göre eklenen node sayısı
    pub added: usize,
    pub total: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FollowInfo {
    pub id: String,
    pub name: String,
    pub steps: Vec<FollowStep>,
}

pub fn follow_steps(b: &Build) -> Vec<FollowStep> {
    let mut prev: std::collections::HashSet<u32> = Default::default();
    b.specs
        .iter()
        .map(|s| {
            let cur: std::collections::HashSet<u32> = s.nodes.iter().copied().collect();
            let added = cur.difference(&prev).count();
            prev = cur;
            FollowStep { title: s.title.clone(), level: s.level, added, total: s.nodes.len() }
        })
        .collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn clean_source(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || crate::builds::is_guide_url(s) {
        s.to_string()
    } else {
        String::new()
    }
}

/// Yazarın verdiği ad; yoksa ascendancy (skill adından isim türetilmez)
fn default_name(s: &Summary) -> String {
    [&s.title, &s.ascendancy, &s.class_name].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default()
}

/// Eski sürümün "skill + ascendancy" biçimindeki otomatik adlarını ve özetini
/// yeniler. Kullanıcının elle verdiği adlara dokunmaz.
fn refresh(e: &mut StoredEntry) {
    if !e.summary.skills.is_empty() {
        return;
    }
    let Ok(b) = pob::parse_code(&e.code) else { return };
    let class = if b.ascendancy.is_empty() { &b.class_name } else { &b.ascendancy };
    let auto = b.main_skill.as_ref().is_some_and(|s| e.name == format!("{s} {class}"));
    e.summary = Summary::of(&b);
    if auto {
        e.name = default_name(&e.summary);
    }
}

impl Library {
    pub fn load(app: &AppHandle) -> Self {
        let path = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("builds.json");
        let mut inner: Stored = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        inner.builds.iter_mut().for_each(refresh);
        Self { path, inner: Mutex::new(inner) }
    }

    fn save(&self, s: &Stored) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn list(&self) -> Listing {
        let s = self.inner.lock().unwrap();
        Listing {
            builds: s
                .builds
                .iter()
                .rev()
                .map(|e| Entry {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    source: e.source.clone(),
                    added: e.added,
                    summary: e.summary.clone(),
                })
                .collect(),
            follow: s.follow.clone(),
        }
    }

    /// Aynı kod zaten kayıtlıysa onun id'si döner.
    pub fn add(&self, code: &str, name: &str, source: &str) -> Result<String, String> {
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let build = pob::parse_code(&code).map_err(|e| e.to_string())?;
        let mut s = self.inner.lock().unwrap();
        if let Some(e) = s.builds.iter().find(|e| e.code == code) {
            return Ok(e.id.clone());
        }
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let id = format!("{:x}", nanos);
        let name = name.trim();
        let summary = Summary::of(&build);
        s.builds.push(StoredEntry {
            id: id.clone(),
            name: if name.is_empty() { default_name(&summary) } else { name.chars().take(80).collect() },
            source: clean_source(source),
            added: now(),
            summary,
            code,
        });
        self.save(&s)?;
        Ok(id)
    }

    pub fn contains(&self, code: &str) -> bool {
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        self.inner.lock().unwrap().builds.iter().any(|e| e.code == code)
    }

    pub fn update(&self, id: &str, name: &str, source: &str) -> Result<(), String> {
        let mut s = self.inner.lock().unwrap();
        let e = s.builds.iter_mut().find(|e| e.id == id).ok_or("not-found")?;
        let name = name.trim();
        if !name.is_empty() {
            e.name = name.chars().take(80).collect();
        }
        e.source = clean_source(source);
        self.save(&s)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut s = self.inner.lock().unwrap();
        s.builds.retain(|e| e.id != id);
        if s.follow.as_deref() == Some(id) {
            s.follow = None;
        }
        self.save(&s)
    }

    pub fn get(&self, id: &str) -> Result<Build, String> {
        let code = {
            let s = self.inner.lock().unwrap();
            s.builds.iter().find(|e| e.id == id).ok_or("not-found")?.code.clone()
        };
        pob::parse_code(&code).map_err(|e| e.to_string())
    }

    pub fn set_follow(&self, id: Option<String>) -> Result<(), String> {
        let mut s = self.inner.lock().unwrap();
        if let Some(id) = &id {
            if !s.builds.iter().any(|e| &e.id == id) {
                return Err("not-found".into());
            }
        }
        s.follow = id;
        self.save(&s)
    }

    pub fn follow_info(&self) -> Option<FollowInfo> {
        let (id, name) = {
            let s = self.inner.lock().unwrap();
            let id = s.follow.clone()?;
            let e = s.builds.iter().find(|e| e.id == id)?;
            (id, e.name.clone())
        };
        let b = self.get(&id).ok()?;
        Some(FollowInfo { id, name, steps: follow_steps(&b) })
    }
}

/// Kütüphane değişince pencerelere haber ver (rota widget'ı takip bilgisini yeniler).
pub fn notify(app: &AppHandle) {
    let _ = app.emit("build-follow", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_count_new_nodes() {
        let b = pob::parse(pob::SAMPLE).unwrap();
        let st = follow_steps(&b);
        assert_eq!(st.iter().map(|s| (s.added, s.total)).collect::<Vec<_>>(), vec![(3, 3), (2, 5), (0, 1)]);
        assert_eq!(st[1].level, Some(90));
        assert_eq!(default_name(&Summary::of(&b)), "Invoker");
    }

    #[test]
    fn refreshes_only_automatic_names() {
        let old = |name: &str| {
            let mut e = StoredEntry {
                id: "1".into(),
                name: name.into(),
                source: String::new(),
                added: 0,
                summary: Summary::of(&pob::parse(pob::SAMPLE).unwrap()),
                code: pob::encode(pob::SAMPLE),
            };
            e.summary.skills.clear();
            refresh(&mut e);
            assert_eq!(e.summary.skills, vec!["Ice Strike"]);
            e.name
        };
        assert_eq!(old("Ice Strike Invoker"), "Invoker");
        assert_eq!(old("Benim build'im"), "Benim build'im");
    }

    #[test]
    fn add_list_follow_delete() {
        let dir = std::env::temp_dir().join(format!("el-lib-{}", now()));
        let lib = Library { path: dir.join("builds.json"), inner: Mutex::new(Stored::default()) };
        let code = pob::encode(pob::SAMPLE);
        let id = lib.add(&code, "", "https://evil.example/x").unwrap();
        assert_eq!(lib.add(&code, "again", "").unwrap(), id, "aynı kod tekrar eklenmez");
        let l = lib.list();
        assert_eq!(l.builds.len(), 1);
        assert_eq!(l.builds[0].name, "Invoker");
        assert_eq!(l.builds[0].source, "", "izin verilmeyen site kaydedilmez");
        lib.update(&id, "Benim", "https://maxroll.gg/poe2/build-guides/x").unwrap();
        lib.set_follow(Some(id.clone())).unwrap();
        let f = lib.follow_info().unwrap();
        assert_eq!((f.name.as_str(), f.steps.len()), ("Benim", 3));
        // Diskten yeniden okununca aynı
        let again: Stored = serde_json::from_slice(&std::fs::read(&lib.path).unwrap()).unwrap();
        assert_eq!(again.follow.as_deref(), Some(id.as_str()));
        assert_eq!(again.builds[0].source, "https://maxroll.gg/poe2/build-guides/x");
        lib.delete(&id).unwrap();
        assert!(lib.list().builds.is_empty() && lib.follow_info().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
