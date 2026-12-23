//! Oyunun resmi `.build` dosyaları (Build Planner, JSON, sürüm 1).
//! Mobalytics ve poe.ninja gibi siteler build'leri bu biçimde indirtiyor.
//! Dosya PoB XML'ine çevrilip kütüphaneye kod olarak girer; böylece ağaç, gem,
//! item ve not görünümü PoB build'leriyle aynı yoldan çalışır.
//! Mobalytics guide'ın her varyantını (Campaign, Atlas, Endgame…) ayrı `.build`
//! olarak tek zip'te verir; bunlar aynı build'in aşamaları olarak birleştirilir.
//! Biçim: https://www.pathofexile.com/developer/docs/game

use crate::pob;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use tauri::{AppHandle, Manager};

const TREE_VERSION: &str = "1_0";
/// Bundan fazla level adımı varsa yakın adımlar birleştirilir
const MAX_STEPS: usize = 8;
/// Tek zip'ten okunacak en çok dosya ve dosya başına boyut
const MAX_FILES: usize = 24;
const MAX_FILE: u64 = 4_000_000;

#[derive(Deserialize)]
struct File {
    name: String,
    author: Option<String>,
    link: Option<String>,
    description: Option<String>,
    ascendancy: Option<String>,
    #[serde(default)]
    passives: Vec<Entry>,
    #[serde(default)]
    skills: Vec<Entry>,
    #[serde(default)]
    inventory_slots: Vec<Slot>,
}

/// Yalnız id ya da ayrıntılı nesne
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Id(String),
    Full {
        id: String,
        level_interval: Option<Interval>,
        additional_text: Option<String>,
        #[serde(default)]
        support_skills: Vec<Entry>,
    },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum Interval {
    From(u32),
    Range([u32; 2]),
}

#[derive(Deserialize)]
struct Slot {
    inventory_id: String,
    #[serde(default)]
    slot_x: u32,
    level_interval: Option<Interval>,
    unique_name: Option<String>,
    additional_text: Option<String>,
}

impl Interval {
    fn bounds(this: Option<Self>) -> (u32, u32) {
        match this {
            None => (0, 100),
            Some(Interval::From(a)) => (a, 100),
            Some(Interval::Range([a, b])) => (a, b),
        }
    }
}

impl Entry {
    fn id(&self) -> &str {
        match self {
            Entry::Id(id) | Entry::Full { id, .. } => id,
        }
    }
    fn levels(&self) -> (u32, u32) {
        match self {
            Entry::Id(_) => (0, 100),
            Entry::Full { level_interval, .. } => Interval::bounds(*level_interval),
        }
    }
    fn text(&self) -> Option<&str> {
        match self {
            Entry::Full { additional_text: Some(t), .. } if !t.trim().is_empty() => Some(t),
            _ => None,
        }
    }
    fn supports(&self) -> &[Entry] {
        match self {
            Entry::Id(_) => &[],
            Entry::Full { support_skills, .. } => support_skills,
        }
    }
}

/// `.build` kimliklerini ağaç node'larına ve ascendancy adlarına bağlar
#[derive(Serialize, Deserialize, Default)]
pub struct Ids {
    nodes: HashMap<String, (u32, String)>,
    /// "Warrior1" -> ("Warrior", "Titan")
    ascendancies: HashMap<String, (String, String)>,
    /// class ya da ascendancy adı -> başlangıç node'u
    starts: HashMap<String, u32>,
}

pub fn parse_ids(tree_json: &str) -> Result<Ids, String> {
    #[derive(Deserialize)]
    struct Tree {
        nodes: HashMap<String, serde_json::Value>,
        classes: Vec<Class>,
    }
    #[derive(Deserialize)]
    struct Class {
        name: String,
        #[serde(default)]
        ascendancies: Vec<Asc>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Asc {
        name: String,
        internal_id: String,
    }
    let t: Tree = serde_json::from_str(tree_json).map_err(|e| format!("tree.json: {e}"))?;
    let mut ids = Ids::default();
    for (k, n) in &t.nodes {
        let Ok(id) = k.parse::<u32>() else { continue };
        if let Some(s) = n["stringId"].as_str() {
            ids.nodes.insert(s.to_string(), (id, n["name"].as_str().unwrap_or("").to_string()));
        }
        for c in n["classesStart"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
            ids.starts.insert(c.to_string(), id);
        }
        if n["isAscendancyStart"] == true {
            if let Some(a) = n["ascendancyName"].as_str() {
                ids.starts.insert(a.to_string(), id);
            }
        }
    }
    for c in t.classes {
        for a in c.ascendancies {
            ids.ascendancies.insert(a.internal_id, (c.name.clone(), a.name));
        }
    }
    Ok(ids)
}

/// Kimlik tablosu (disk -> Path of Building deposu)
async fn ids(app: &AppHandle, http: &reqwest::Client) -> Result<Ids, String> {
    let path = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("tree")
        .join(format!("{TREE_VERSION}.ids.json"));
    if let Some(i) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        return Ok(i);
    }
    let url = format!("{}/{TREE_VERSION}/tree.json", crate::passive_tree::SOURCE);
    let res = http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("network: {e}"))?;
    let ids = parse_ids(&res.text().await.map_err(|e| format!("network: {e}"))?)?;
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&path, serde_json::to_vec(&ids).unwrap_or_default());
    Ok(ids)
}

/// `<m>{<red>{metin}}` işaretlemesini düz metne çevirir
fn plain(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < c.len() {
        if c[i] == '<' {
            // `<etiket>{`: etiket harf, rakam, virgül, boşluk ve parantez içerir
            if let Some(e) = c[i..].iter().position(|x| *x == '>').map(|p| i + p) {
                let tag = &c[i + 1..e];
                if c.get(e + 1) == Some(&'{') && tag.iter().all(|x| x.is_alphanumeric() || " ,()".contains(*x)) {
                    depth += 1;
                    i = e + 2;
                    continue;
                }
            }
        }
        if c[i] == '}' && depth > 0 {
            depth -= 1;
        } else {
            out.push(c[i]);
        }
        i += 1;
    }
    out.trim().to_string()
}

fn esc(s: &str) -> String {
    s.chars()
        // XML 1.0'da geçersiz denetim karakterleri
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .fold(String::new(), |mut o, c| {
            match c {
                '&' => o.push_str("&amp;"),
                '<' => o.push_str("&lt;"),
                '>' => o.push_str("&gt;"),
                '"' => o.push_str("&quot;"),
                c => o.push(c),
            }
            o
        })
}

/// "BodyArmour1" -> "Body Armour" (PoB yuva adları)
fn slot_name(id: &str, x: u32) -> String {
    match id {
        "Weapon1" => "Weapon 1".into(),
        "Offhand1" => "Weapon 2".into(),
        "Weapon2" => "Weapon 1 Swap".into(),
        "Offhand2" => "Weapon 2 Swap".into(),
        "Helm1" => "Helmet".into(),
        "BodyArmour1" => "Body Armour".into(),
        "Gloves1" => "Gloves".into(),
        "Boots1" => "Boots".into(),
        "Amulet1" => "Amulet".into(),
        "Belt1" => "Belt".into(),
        "Ring1" => "Ring 1".into(),
        "Ring2" => "Ring 2".into(),
        "Ring3" => "Ring 3".into(),
        "Flask1" => format!("Flask {}", x + 1),
        "Charm1" => format!("Charm {}", x + 1),
        other => other.to_string(),
    }
}

fn range_label((a, b): (u32, u32)) -> String {
    if b >= 100 {
        format!("Level {}+", a.max(1))
    } else {
        format!("Level {}-{b}", a.max(1))
    }
}

/// Bir şeyin değiştiği level'lar: her biri yeni bir adım başlatır
fn steps(levels: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut cuts = BTreeSet::from([1u32]);
    for (a, b) in levels {
        cuts.insert(a.max(1));
        if b < 100 {
            cuts.insert(b + 1);
        }
    }
    let mut cuts: Vec<u32> = cuts.into_iter().filter(|c| *c <= 100).collect();
    while cuts.len() > MAX_STEPS {
        // En kısa adımı bir öncekiyle birleştir
        let i = (1..cuts.len()).min_by_key(|i| cuts.get(i + 1).unwrap_or(&101) - cuts[*i]).unwrap_or(1);
        cuts.remove(i);
    }
    (0..cuts.len()).map(|i| (cuts[i], cuts.get(i + 1).map_or(100, |n| n - 1))).collect()
}

/// Guide varyantının adı: "Campaign Variant - [1.0] Blood Mage Fore" -> "Campaign Variant".
/// Site adı 40 karakterde kestiği için guide başlığının baştan bir parçası aranır.
fn variant_title(name: &str, page: &str) -> String {
    let cuts: Vec<usize> = name.match_indices(" - ").map(|(i, _)| i).collect();
    let is_page = |i: &usize| {
        let rest = crate::build_name::strip_version(&name[i + 3..]);
        !rest.is_empty() && page.starts_with(rest.as_str())
    };
    let end = cuts.iter().find(|i| is_page(i)).or(cuts.first()).copied().unwrap_or(name.len());
    name[..end].trim().to_string()
}

/// `files`: (aşama adı, dosya); tek dosyada aşama adı boştur
fn to_xml(name: &str, files: &[(String, File)], ids: &Ids, gem_name: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
    let (class, asc) = files
        .iter()
        .filter_map(|(_, f)| f.ascendancy.as_deref())
        .find_map(|a| {
            ids.ascendancies.get(a).cloned().or_else(|| ids.ascendancies.values().find(|(_, n)| n == a).cloned())
        })
        .unwrap_or_default();
    type Known<'a> = Vec<(u32, &'a str, &'a Entry)>;
    let stages: Vec<(&str, &File, Known)> = files
        .iter()
        .map(|(title, f)| {
            let known = f.passives.iter().filter_map(|p| ids.nodes.get(p.id()).map(|(id, n)| (*id, n.as_str(), p))).collect();
            (title.as_str(), f, known)
        })
        .filter(|(_, f, known): &(_, _, Known)| !known.is_empty() || !f.skills.is_empty())
        .collect();
    if stages.is_empty() {
        return Err("not-a-code".into());
    }

    let mut x = String::from("<PathOfBuilding2>");
    // Dosyada karakter level'ı yok; 1 "bilinmiyor" demek
    let _ = write!(x, r#"<Build level="1" className="{}" ascendClassName="{}"/>"#, esc(&class), esc(&asc));

    // Her adımda o aralığın sonunda alınmış olması gereken node'lar
    x.push_str("<Tree>");
    for (stage, _, known) in &stages {
        let st = steps(known.iter().map(|(_, _, p)| p.levels()));
        for s in &st {
            let mut nodes: Vec<u32> = [&class, &asc].iter().filter_map(|n| ids.starts.get(*n).copied()).collect();
            nodes.extend(known.iter().filter(|(_, _, p)| p.levels().0 <= s.1 && p.levels().1 >= s.1).map(|n| n.0));
            // Arayüz " · " öncesine bakıp gem ve item'ları aynı aşamaya geçirir
            let title = match (stage.is_empty(), st.len()) {
                (true, 1) => "Passive tree".to_string(),
                (true, _) => format!("Level {}-{}", s.0, s.1),
                (false, 1) => stage.to_string(),
                (false, _) => format!("{stage} · Level {}-{}", s.0, s.1),
            };
            let nodes: Vec<String> = nodes.iter().map(u32::to_string).collect();
            let _ = write!(x, r#"<Spec title="{}" treeVersion="{TREE_VERSION}" nodes="{}"/>"#, esc(&title), nodes.join(","));
        }
    }
    x.push_str("</Tree>");

    let gem = |id: &str| {
        gem_name(id).unwrap_or_else(|| {
            let s = id.rsplit('/').next().unwrap_or(id);
            s.trim_start_matches("SkillGem").trim_start_matches("SupportGem").to_string()
        })
    };
    x.push_str(r#"<Skills activeSkillSet="1">"#);
    for (i, (stage, f, _)) in stages.iter().enumerate() {
        let _ = write!(x, r#"<SkillSet id="{}" title="{}">"#, i + 1, esc(stage));
        for s in &f.skills {
            let label = if s.levels() == (0, 100) { String::new() } else { range_label(s.levels()) };
            let _ = write!(x, r#"<Skill enabled="true" label="{label}">"#);
            for g in std::iter::once(s).chain(s.supports()) {
                let _ = write!(x, r#"<Gem nameSpec="{}" gemId="{}" enabled="true"/>"#, esc(&gem(g.id())), esc(g.id()));
            }
            x.push_str("</Skill>");
        }
        x.push_str("</SkillSet>");
    }
    x.push_str("</Skills>");

    // Yuva önerileri: gerçek item değil; HINT nadirliği trade araması göstermez
    let mut sets = String::new();
    let mut id = 0;
    x.push_str(r#"<Items activeItemSet="1">"#);
    for (i, (stage, f, _)) in stages.iter().enumerate() {
        let _ = write!(sets, r#"<ItemSet id="{}" title="{}">"#, i + 1, esc(stage));
        let mut used: HashMap<String, u32> = HashMap::new();
        for s in &f.inventory_slots {
            id += 1;
            let mut slot = slot_name(&s.inventory_id, s.slot_x);
            let lv = Interval::bounds(s.level_interval);
            if lv != (0, 100) {
                let _ = write!(slot, " · {}", range_label(lv));
            }
            let n = used.entry(slot.clone()).or_default();
            *n += 1;
            if *n > 1 {
                let _ = write!(slot, " ({n})");
            }
            let tip = plain(s.additional_text.as_deref().unwrap_or(""));
            let mut lines: Vec<&str> = tip
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.chars().all(|c| "-=_".contains(c)))
                .collect();
            let title = match s.unique_name.as_deref() {
                Some(u) => u.to_string(),
                None if lines.is_empty() => continue,
                None => lines.remove(0).to_string(),
            };
            let _ = write!(
                x,
                "<Item id=\"{id}\">Rarity: HINT\n{}\n{}\nImplicits: 0\n{}</Item>",
                esc(&title),
                if s.unique_name.is_some() { "Unique" } else { "-" },
                esc(&lines.join("\n"))
            );
            let _ = write!(sets, r#"<Slot name="{}" itemId="{id}"/>"#, esc(&slot));
        }
        sets.push_str("</ItemSet>");
    }
    let _ = write!(x, "{sets}</Items>");

    let mut notes = String::new();
    if let Some(a) = files.iter().filter_map(|(_, f)| f.author.as_deref()).find(|a| !a.trim().is_empty()) {
        let _ = writeln!(notes, "^xE8C547{name}\n^8by {}\n", a.trim());
    }
    // Varyantlar çoğu ipucunu paylaşır: aynı not bir kez yazılır
    let mut seen: std::collections::HashSet<String> = Default::default();
    for (stage, f, known) in &stages {
        let mut tips: Vec<String> = vec![];
        if let Some(d) = f.description.as_deref().filter(|d| !d.trim().is_empty()) {
            tips.push(format!("^7{}\n", plain(d)));
        }
        for g in f.skills.iter().flat_map(|s| std::iter::once(s).chain(s.supports())) {
            if let Some(t) = g.text() {
                tips.push(format!("^xE8C547{}\n^7{}\n", gem(g.id()), plain(t)));
            }
        }
        // Aynı uyarı onlarca attribute node'unda tekrarlanabiliyor: metne göre topla
        let mut by_text: Vec<(String, Vec<&str>)> = vec![];
        for (_, n, p) in known {
            if let Some(t) = p.text().map(plain) {
                match by_text.iter_mut().find(|(k, _)| *k == t) {
                    Some((_, v)) if v.contains(n) => {}
                    Some((_, v)) => v.push(n),
                    None => by_text.push((t, vec![n])),
                }
            }
        }
        tips.extend(by_text.into_iter().map(|(t, n)| format!("^xE8C547{}\n^7{t}\n", n.join(", "))));
        tips.retain(|t| seen.insert(t.clone()));
        if !stage.is_empty() && !tips.is_empty() {
            let _ = writeln!(notes, "^xC9A65E{stage}\n");
        }
        for t in tips {
            let _ = writeln!(notes, "{t}");
        }
    }
    let _ = write!(x, "<Notes>{}</Notes></PathOfBuilding2>", esc(notes.trim()));
    Ok(x)
}

pub fn looks_like(s: &str) -> bool {
    s.trim_start_matches('\u{feff}').trim_start().starts_with('{') && (s.contains("\"passives\"") || s.contains("\"skills\""))
}

/// Zip içindeki `.build` dosyaları (arşivdeki sırayla). Zip değilse ya da
/// içinde build yoksa boş döner.
pub fn unzip(bytes: &[u8]) -> Vec<String> {
    use std::io::Read;
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { return vec![] };
    let mut out = vec![];
    for i in 0..z.len().min(MAX_FILES) {
        let Ok(e) = z.by_index(i) else { continue };
        let mut s = String::new();
        // Açılmış boyut sınırlı: bozuk ya da kötü niyetli arşiv belleği doldurmasın
        if e.is_file() && e.take(MAX_FILE).read_to_string(&mut s).is_ok() && looks_like(&s) {
            out.push(s);
        }
    }
    out
}

pub struct Converted {
    pub code: String,
    pub name: String,
    pub link: String,
}

/// Dosyaları okur; (build adı, aşamalar). `page`: indirildiği guide'ın adı.
fn read(jsons: &[String], page: &str) -> Result<(String, Vec<(String, File)>), String> {
    let mut files: Vec<File> =
        jsons.iter().filter_map(|j| serde_json::from_str(j.trim_start_matches('\u{feff}')).ok()).collect();
    let first = files.first().ok_or("not-a-code")?.name.clone();
    if files.len() == 1 {
        let name = if page.is_empty() { first } else { page.to_string() };
        return Ok((name, vec![(String::new(), files.remove(0))]));
    }
    let name = match (page.is_empty(), first.split_once(" - ")) {
        (false, _) => page.to_string(),
        (true, Some((_, rest))) => crate::build_name::strip_version(rest),
        (true, None) => first,
    };
    let mut out: Vec<(String, File)> = vec![];
    for (i, f) in files.into_iter().enumerate() {
        let mut title = variant_title(&f.name, page);
        if title.is_empty() || out.iter().any(|(t, _)| *t == title) {
            title = format!("{title} {}", i + 1).trim().to_string();
        }
        out.push((title, f));
    }
    Ok((name, out))
}

pub async fn convert(app: &AppHandle, http: &reqwest::Client, jsons: &[String], page: &str) -> Result<Converted, String> {
    let (name, files) = read(jsons, page)?;
    let ids = ids(app, http).await?;
    let gems = crate::tree_art::gem_index(app).await.ok();
    let xml = to_xml(&name, &files, &ids, &|id| gems.as_ref().and_then(|g| g.name_of(id)))?;
    let link = files.into_iter().find_map(|(_, f)| f.link).unwrap_or_default();
    Ok(Converted { code: pob::encode(&xml), name, link })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = r#"{"nodes":{
      "1":{"stringId":"start","name":"Start","classesStart":["Warrior"]},
      "2":{"stringId":"melee17","name":"Melee Damage"},
      "3":{"stringId":"strength17","name":"Attribute"},
      "4":{"stringId":"AscW","name":"Titan Start","isAscendancyStart":true,"ascendancyName":"Titan"}},
      "classes":[{"name":"Warrior","ascendancies":[{"id":"Titan","internalId":"Warrior1","name":"Titan"}]}]}"#;

    fn build(json: &str) -> pob::Build {
        builds(&[json.to_string()], "").1
    }

    fn builds(jsons: &[String], page: &str) -> (String, pob::Build) {
        let (name, files) = read(jsons, page).unwrap();
        let gem = |id: &str| id.ends_with("Earthquake").then(|| "Earthquake".into());
        let xml = to_xml(&name, &files, &parse_ids(TREE).unwrap(), &gem).unwrap();
        (name, pob::parse_code(&pob::encode(&xml)).unwrap())
    }

    /// Mobalytics: guide'ın her varyantı zip'te ayrı dosya, adlar 40 karakterde kesik
    #[test]
    fn zipped_variants_become_stages() {
        use std::io::Write;
        let file = |name: &str, node: &str, skill: &str| {
            format!(
                r#"{{"name":"{name}","author":"A","ascendancy":"Warrior1","passives":["melee17",{{"id":"{node}"}}],
                "skills":[{{"id":"Metadata/Items/Gem/SkillGem{skill}","additional_text":"same tip"}}],
                "inventory_slots":[{{"inventory_id":"Weapon1","additional_text":"{skill} Mace"}}]}}"#
            )
        };
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (n, body) in [
            ("a.build", file("Campaign Variant - [1.0] Titan Forever -", "melee17", "Earthquake")),
            ("readme.txt", "merhaba".into()),
            ("b.build", file("Act 1 - 3 - [1.0] Titan For", "strength17", "Earthquake")),
        ] {
            w.start_file(n, opt).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        let files = unzip(&w.finish().unwrap().into_inner());
        assert_eq!(files.len(), 2);
        let (name, b) = builds(&files, "Titan Forever - Seasonal Guide");
        assert_eq!(name, "Titan Forever - Seasonal Guide");
        let titles = ["Campaign Variant", "Act 1 - 3"];
        assert_eq!(b.specs.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), titles);
        assert_eq!(b.skill_sets.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), titles);
        assert_eq!(b.item_sets.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), titles);
        assert!(b.specs[1].nodes.contains(&3) && !b.specs[0].nodes.contains(&3));
        // Her aşamanın item'ı kendi setinde
        assert_eq!((b.item_sets[0].slots[0].1, b.item_sets[1].slots[0].1), (1, 2));
        assert_eq!(b.notes.matches("same tip").count(), 1, "ortak ipucu bir kez yazılır");
        assert_eq!(crate::build_name::authored(&b), ("Titan Forever".into(), "Seasonal Guide".into()));
        assert_eq!(builds(&files, "").0, "Titan Forever");
        assert!(unzip(b"PK degil").is_empty());
    }

    #[test]
    fn converts_official_format() {
        let b = build(
            r#"{"name":"T <1>","author":"GGG","ascendancy":"Warrior1",
            "passives":["melee17",{"id":"strength17","level_interval":[20,100],"additional_text":"<m>{<red>{Strength +5}}"},"yok"],
            "skills":[{"id":"Metadata/Items/Gems/SkillGemEarthquake","additional_text":"take <green>{BEFORE} X",
              "support_skills":["Metadata/Items/Gems/SupportGemAftershock"]}],
            "inventory_slots":[
              {"inventory_id":"Weapon1","additional_text":"<silver>{Any Mace}\n\n<grey>{Stat Priority\n-----\n1. Phys & more}"},
              {"inventory_id":"Ring1","unique_name":"Kalandra's Touch"},{"inventory_id":"Ring1","unique_name":"Other"},{"inventory_id":"Belt1"}]}"#,
        );
        assert_eq!((b.class_name.as_str(), b.ascendancy.as_str()), ("Warrior", "Titan"));
        let s: Vec<_> = b.specs.iter().map(|s| (s.title.as_str(), s.nodes.clone(), s.level)).collect();
        assert_eq!(s, vec![("Level 1-19", vec![1, 4, 2], Some(19)), ("Level 20-100", vec![1, 4, 2, 3], Some(100))]);
        let g = &b.skill_sets[0].groups[0].gems;
        assert_eq!((g[0].name.as_str(), g[0].support), ("Earthquake", false));
        assert_eq!((g[1].name.as_str(), g[1].support), ("Aftershock", true));
        assert_eq!(b.items[0].name, "Any Mace");
        assert_eq!(b.items[0].mods, vec!["Stat Priority", "1. Phys & more"]);
        let slots: Vec<_> = b.item_sets[0].slots.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(slots, vec!["Weapon 1", "Ring 1", "Ring 1 (2)"]);
        assert!(b.notes.contains("T <1>") && b.notes.contains("take BEFORE X") && b.notes.contains("Strength +5"));
    }

    #[test]
    fn step_limit() {
        let s = steps((1..60).map(|i| (i, 100)));
        assert_eq!((s.len(), s[0].0, s.last().unwrap().1), (MAX_STEPS, 1, 100));
        assert!(s.windows(2).all(|w| w[0].1 + 1 == w[1].0));
        assert_eq!(steps([(0, 100)].into_iter()), vec![(1, 100)]);
    }

    /// GGG'nin belgelerindeki örnek: `EL_BUILD=dosya EL_TREE=tree.json cargo test real_build_file -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_build_file() {
        let rd = |k: &str| std::fs::read(std::env::var(k).unwrap()).unwrap();
        let bytes = rd("EL_BUILD");
        let jsons = match unzip(&bytes) {
            z if z.is_empty() => vec![String::from_utf8(bytes).unwrap()],
            z => z,
        };
        let (name, files) = read(&jsons, &std::env::var("EL_PAGE").unwrap_or_default()).unwrap();
        let ids = parse_ids(&String::from_utf8(rd("EL_TREE")).unwrap()).unwrap();
        let b = pob::parse_code(&pob::encode(&to_xml(&name, &files, &ids, &|_| None).unwrap())).unwrap();
        println!("{name:?} {} {} {:?}", b.class_name, b.ascendancy, crate::build_name::authored(&b));
        for (i, s) in b.specs.iter().enumerate() {
            println!("  {} {} node", s.title, s.nodes.len());
            assert!(files.len() == 1 || s.nodes.len() == files[i].1.passives.len() + 2);
        }
        for (g, i) in b.skill_sets.iter().zip(&b.item_sets) {
            println!("  {} {} gem grubu, {} item", g.title, g.groups.len(), i.slots.len());
        }
        println!("{}", b.notes);
    }
}
