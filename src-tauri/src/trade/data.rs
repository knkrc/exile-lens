//! Trade sitesinin statik verileri (stat'lar, base'ler, currency id'leri).
//! Diskte 4 saat önbelleklenir (sunucu da `max-age=14400` veriyor).

use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
pub struct Envelope<T> {
    pub result: Vec<T>,
}

#[derive(Deserialize)]
pub struct StatGroup {
    pub entries: Vec<StatEntry>,
}

#[derive(Deserialize)]
pub struct StatEntry {
    pub id: String,
    pub text: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Deserialize)]
pub struct ItemGroup {
    pub id: String,
    pub entries: Vec<ItemEntry>,
}

#[derive(Deserialize)]
pub struct ItemEntry {
    #[serde(rename = "type")]
    pub base: String,
    pub name: Option<String>,
}

#[derive(Deserialize)]
pub struct StaticGroup {
    pub entries: Vec<StaticEntry>,
}

#[derive(Deserialize)]
pub struct StaticEntry {
    pub id: String,
    pub text: String,
}

/// Mod şablonu -> trade stat id eşlemesi.
#[derive(Default)]
pub struct StatIndex {
    /// (tür, şablon) -> id. Tür: "explicit", "implicit", "rune", ...
    by_kind: HashMap<(String, String), String>,
}

impl StatIndex {
    pub fn build(groups: Vec<StatGroup>) -> Self {
        let mut by_kind = HashMap::new();
        for g in groups {
            for e in g.entries {
                // Çok satırlı stat'larda ilk satırı da anahtar yap.
                let text = e.text.replace("\r", "");
                let first = text.lines().next().unwrap_or("").trim().to_string();
                by_kind
                    .entry((e.kind.clone(), text.clone()))
                    .or_insert_with(|| e.id.clone());
                if first != text {
                    by_kind.entry((e.kind.clone(), first)).or_insert(e.id);
                }
            }
        }
        Self { by_kind }
    }

    /// Şablonu bulur. Bulamazsa "reduced"/"increased" çevirmeyi dener;
    /// bu durumda değerlerin işareti ters çevrilmelidir (ikinci dönüş).
    pub fn find(&self, kind: &str, template: &str) -> Option<(String, bool)> {
        if let Some(id) = self.by_kind.get(&(kind.to_string(), template.to_string())) {
            return Some((id.clone(), false));
        }
        let swaps = [
            ("reduced", "increased"),
            ("increased", "reduced"),
            ("less", "more"),
            ("more", "less"),
        ];
        for (a, b) in swaps {
            if template.contains(a) {
                let alt = template.replacen(a, b, 1);
                if let Some(id) = self.by_kind.get(&(kind.to_string(), alt)) {
                    return Some((id.clone(), true));
                }
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.by_kind.len()
    }
}

#[derive(Default)]
pub struct ItemIndex {
    /// Tüm base type adları
    pub bases: HashSet<String>,
    /// Unique adı -> base
    pub uniques: HashMap<String, String>,
    /// Base -> kategori ("weapon", "armour", "currency", ...)
    pub category: HashMap<String, String>,
}

impl ItemIndex {
    pub fn build(groups: Vec<ItemGroup>) -> Self {
        let mut idx = Self::default();
        for g in groups {
            for e in g.entries {
                idx.category.entry(e.base.clone()).or_insert(g.id.clone());
                match e.name {
                    Some(name) => {
                        idx.uniques.insert(name, e.base.clone());
                    }
                    None => {
                        idx.bases.insert(e.base);
                    }
                }
            }
        }
        idx
    }

    /// Magic item adından ("Glowing Ruby Ring of the Fox") base'i bulur:
    /// adın içinde geçen en uzun base type.
    pub fn resolve_base(&self, shown: &str) -> Option<String> {
        if self.bases.contains(shown) {
            return Some(shown.to_string());
        }
        self.bases
            .iter()
            .filter(|b| shown.contains(b.as_str()))
            .max_by_key(|b| b.len())
            .cloned()
    }
}

/// Currency görünen adı -> exchange id ("Divine Orb" -> "divine").
#[derive(Default)]
pub struct StaticIndex {
    pub by_text: HashMap<String, String>,
}

impl StaticIndex {
    pub fn build(groups: Vec<StaticGroup>) -> Self {
        let mut by_text = HashMap::new();
        for g in groups {
            for e in g.entries {
                by_text.insert(e.text, e.id);
            }
        }
        Self { by_text }
    }
}
