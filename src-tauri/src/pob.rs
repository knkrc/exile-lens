//! Path of Building (PoE2) build kodlarını çözer.
//!
//! Kod biçimi: XML -> zlib -> base64 (URL-güvenli: `+` yerine `-`, `/` yerine `_`).
//! XML bölümleri (PathOfBuilding-PoE2, `Build.lua` / `PassiveSpec.lua` /
//! `SkillsTab.lua` / `ItemsTab.lua` / `NotesTab.lua`):
//!
//! ```xml
//! <PathOfBuilding2>
//!   <Build level className ascendClassName mainSocketGroup><PlayerStat stat value/>…</Build>
//!   <Tree activeSpec><Spec title treeVersion nodes="1,2,…" …/>…</Tree>
//!   <Skills activeSkillSet><SkillSet id title><Skill label slot enabled><Gem nameSpec skillId level quality enabled/>…
//!   <Items activeItemSet><Item id>ham metin</Item>…<ItemSet id title><Slot name itemId/>…
//!   <Notes>metin</Notes>
//! </PathOfBuilding2>
//! ```

use base64::Engine;
use serde::Serialize;
use std::io::Read;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub title: String,
    pub tree_version: String,
    pub nodes: Vec<u32>,
    /// Başlıktaki level (ör. "Level 30-45" -> 45); otomatik takip için
    pub level: Option<u32>,
    /// Attribute node seçimleri: node id -> 's' | 'd' | 'i'
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub attrs: std::collections::BTreeMap<u32, char>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gem {
    pub name: String,
    pub level: u32,
    pub quality: u32,
    pub enabled: bool,
    pub support: bool,
    /// PoB'deki skillId / gemId (ikon eşleştirme için)
    pub skill_id: String,
    pub gem_id: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillGroup {
    pub label: String,
    pub slot: String,
    pub enabled: bool,
    pub gems: Vec<Gem>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillSet {
    pub title: String,
    pub groups: Vec<SkillGroup>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub rarity: String,
    pub name: String,
    pub base: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub implicits: Vec<String>,
    pub mods: Vec<String>,
    pub corrupted: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemSet {
    pub title: String,
    /// (slot adı, item id)
    pub slots: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub class_name: String,
    pub ascendancy: String,
    pub level: u32,
    pub main_skill: Option<String>,
    pub stats: Vec<(String, f64)>,
    pub specs: Vec<Spec>,
    pub active_spec: usize,
    pub skill_sets: Vec<SkillSet>,
    pub active_skill_set: usize,
    pub items: Vec<Item>,
    pub item_sets: Vec<ItemSet>,
    pub active_item_set: usize,
    pub notes: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PobError {
    #[error("link")]
    Link,
    #[error("not-a-code")]
    NotACode,
    #[error("bad-xml")]
    BadXml,
}

/// Kodu XML metnine çevirir.
pub fn decode(code: &str) -> Result<String, PobError> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.starts_with("http://") || code.starts_with("https://") {
        return Err(PobError::Link);
    }
    if code.len() < 40 {
        return Err(PobError::NotACode);
    }
    let std_b64 = code.replace('-', "+").replace('_', "/");
    let raw = base64::engine::general_purpose::STANDARD
        .decode(std_b64.trim_end_matches('='))
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(std_b64.trim_end_matches('=')))
        .map_err(|_| PobError::NotACode)?;
    const LIMIT: u64 = 32 * 1024 * 1024;
    let mut xml = String::new();
    if flate2::read::ZlibDecoder::new(&raw[..]).take(LIMIT).read_to_string(&mut xml).is_err() {
        // Bazı araçlar zlib başlığı olmadan ham deflate yazar
        xml.clear();
        flate2::read::DeflateDecoder::new(&raw[..])
            .take(LIMIT)
            .read_to_string(&mut xml)
            .map_err(|_| PobError::NotACode)?;
    }
    if !xml.contains("<PathOfBuilding") {
        return Err(PobError::NotACode);
    }
    Ok(xml)
}

/// XML'i koda çevirir (`.build` dosyaları kütüphaneye böyle girer).
pub fn encode(xml: &str) -> String {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    let b = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
    b.replace('+', "-").replace('/', "_")
}

pub fn parse_code(code: &str) -> Result<Build, PobError> {
    parse(&decode(code)?)
}

fn attr<'a>(n: roxmltree::Node<'a, '_>, k: &str) -> &'a str {
    n.attribute(k).unwrap_or("")
}

fn num<T: std::str::FromStr + Default>(n: roxmltree::Node, k: &str) -> T {
    n.attribute(k).and_then(|v| v.parse().ok()).unwrap_or_default()
}

/// "Level 30-45", "Lvl 55", "Act 3 (level 28)" -> en büyük 1..=100 sayı.
/// "Act 3" gibi level'sız başlıklar `None`.
fn spec_level(title: &str) -> Option<u32> {
    let l = title.to_ascii_lowercase();
    if !(l.contains("lv") || l.contains("level") || l.chars().all(|c| c.is_ascii_digit() || c == '-' || c == ' ')) {
        return None;
    }
    l.split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse::<u32>().ok())
        .filter(|v| (1..=100).contains(v))
        .max()
}

pub fn parse(xml: &str) -> Result<Build, PobError> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| PobError::BadXml)?;
    let root = doc.root_element();
    let child = |name: &str| root.children().find(|n| n.has_tag_name(name));

    let mut b = Build {
        class_name: String::new(),
        ascendancy: String::new(),
        level: 1,
        main_skill: None,
        stats: vec![],
        specs: vec![],
        active_spec: 0,
        skill_sets: vec![],
        active_skill_set: 0,
        items: vec![],
        item_sets: vec![],
        active_item_set: 0,
        notes: String::new(),
    };
    let mut main_group = 1usize;

    if let Some(n) = child("Build") {
        b.class_name = attr(n, "className").to_string();
        b.ascendancy = attr(n, "ascendClassName").to_string();
        if b.ascendancy == "None" {
            b.ascendancy.clear();
        }
        b.level = num::<u32>(n, "level").max(1);
        main_group = num::<usize>(n, "mainSocketGroup").max(1);
        for s in n.children().filter(|c| c.has_tag_name("PlayerStat")) {
            if let Ok(v) = attr(s, "value").parse::<f64>() {
                b.stats.push((attr(s, "stat").to_string(), v));
            }
        }
    }

    if let Some(t) = child("Tree") {
        let active = num::<usize>(t, "activeSpec").max(1);
        for s in t.children().filter(|c| c.has_tag_name("Spec")) {
            let title = attr(s, "title");
            let title = if title.is_empty() { format!("Tree {}", b.specs.len() + 1) } else { title.to_string() };
            let mut attrs = std::collections::BTreeMap::new();
            for o in s.descendants().filter(|c| c.has_tag_name("AttributeOverride")) {
                for (key, ch) in [("strNodes", 's'), ("dexNodes", 'd'), ("intNodes", 'i')] {
                    for id in attr(o, key).split(',').filter_map(|v| v.trim().parse::<u32>().ok()) {
                        attrs.insert(id, ch);
                    }
                }
            }
            b.specs.push(Spec {
                level: spec_level(&title),
                title,
                tree_version: attr(s, "treeVersion").to_string(),
                nodes: attr(s, "nodes").split(',').filter_map(|v| v.trim().parse().ok()).collect(),
                attrs,
            });
        }
        b.active_spec = (active - 1).min(b.specs.len().saturating_sub(1));
    }

    if let Some(sk) = child("Skills") {
        let active = num::<usize>(sk, "activeSkillSet").max(1);
        let mut sets: Vec<(usize, SkillSet)> = vec![];
        let mut loose = SkillSet { title: String::new(), groups: vec![] };
        let read_group = |g: roxmltree::Node| SkillGroup {
            label: attr(g, "label").to_string(),
            slot: attr(g, "slot").to_string(),
            enabled: attr(g, "enabled") != "false",
            gems: g
                .children()
                .filter(|c| c.has_tag_name("Gem"))
                .map(|gm| {
                    let id = format!("{} {}", attr(gm, "skillId"), attr(gm, "gemId"));
                    Gem {
                        name: attr(gm, "nameSpec").to_string(),
                        level: num(gm, "level"),
                        quality: num(gm, "quality"),
                        enabled: attr(gm, "enabled") != "false",
                        support: id.contains("Support"),
                        skill_id: attr(gm, "skillId").to_string(),
                        gem_id: attr(gm, "gemId").to_string(),
                    }
                })
                .filter(|g| !g.name.is_empty())
                .collect(),
        };
        for n in sk.children().filter(|c| c.is_element()) {
            if n.has_tag_name("SkillSet") {
                let groups = n
                    .children()
                    .filter(|c| c.has_tag_name("Skill") && attr(*c, "removed") != "true")
                    .map(read_group)
                    .collect();
                sets.push((num(n, "id"), SkillSet { title: attr(n, "title").to_string(), groups }));
            } else if n.has_tag_name("Skill") {
                // Eski biçim: SkillSet'siz
                loose.groups.push(read_group(n));
            }
        }
        if sets.is_empty() && !loose.groups.is_empty() {
            sets.push((1, loose));
        }
        b.active_skill_set = sets.iter().position(|(id, _)| *id == active).unwrap_or(0);
        b.skill_sets = sets.into_iter().map(|(_, s)| s).collect();
    }
    if let Some(set) = b.skill_sets.get(b.active_skill_set) {
        let g = set.groups.get(main_group - 1).or_else(|| set.groups.first());
        b.main_skill = g.and_then(|g| g.gems.iter().find(|x| !x.support).map(|x| x.name.clone()));
    }

    if let Some(it) = child("Items") {
        let active = num::<u32>(it, "activeItemSet").max(1);
        for n in it.children().filter(|c| c.is_element()) {
            if n.has_tag_name("Item") {
                let text: String = n.children().filter_map(|c| c.text()).collect();
                if let Some(item) = parse_item(num(n, "id"), &text) {
                    b.items.push(item);
                }
            } else if n.has_tag_name("ItemSet") {
                let slots = n
                    .children()
                    .filter(|c| c.has_tag_name("Slot"))
                    .map(|s| (attr(s, "name").to_string(), num::<u32>(s, "itemId")))
                    .filter(|(_, id)| *id > 0)
                    .collect();
                if num::<u32>(n, "id") == active {
                    b.active_item_set = b.item_sets.len();
                }
                b.item_sets.push(ItemSet { title: attr(n, "title").to_string(), slots });
            }
        }
    }

    if let Some(n) = child("Notes") {
        b.notes = n.text().unwrap_or("").trim().to_string();
    }
    Ok(b)
}

/// PoB'nin ham item metni: "Rarity: RARE", ad, base, meta satırları,
/// "Implicits: N", sonra modlar. Mod satırlarının başında `{crafted}`,
/// `{range:0.5}` gibi etiketler olabilir.
fn parse_item(id: u32, text: &str) -> Option<Item> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let rarity = lines.next()?.strip_prefix("Rarity: ")?.to_ascii_uppercase();
    let first = lines.next()?.to_string();
    let rest: Vec<&str> = lines.collect();
    let mut item = Item {
        id,
        rarity: rarity.clone(),
        name: String::new(),
        base: first.clone(),
        item_level: None,
        quality: None,
        implicits: vec![],
        mods: vec![],
        corrupted: false,
    };
    let mut i = 0;
    // Rare/unique: ikinci satır base adı
    if matches!(rarity.as_str(), "RARE" | "UNIQUE" | "RELIC" | "HINT") {
        if let Some(b) = rest.first().filter(|l| !l.contains(": ")) {
            item.name = first;
            item.base = b.to_string();
            i = 1;
        }
    }
    let mut implicits_left: Option<usize> = None;
    // Çok varyantlı unique'lerde seçili varyantın dışındaki modlar atlanır
    let selected_variant: Option<u32> = rest[i..]
        .iter()
        .find_map(|l| l.strip_prefix("Selected Variant: "))
        .and_then(|v| v.trim().parse().ok());
    const META: &[&str] = &[
        "Unique ID", "Item Level", "Quality", "Sockets", "LevelReq", "Implicits", "Prefix", "Suffix",
        "Variant", "Selected Variant", "Has Alt Variant", "Selected Alt Variant", "Radius", "Limited to",
        "Rune", "Armour", "Evasion", "Energy Shield", "Ward", "Requires", "Catalyst", "CatalystQuality",
        "Talisman Tier", "Cluster Jewel Skill", "Cluster Jewel Node Count", "Spirit", "ArmourBasePercentile",
        "EvasionBasePercentile", "EnergyShieldBasePercentile", "League", "Source", "Charm Slots",
    ];
    for line in &rest[i..] {
        if *line == "Corrupted" {
            item.corrupted = true;
            continue;
        }
        if let Some((k, v)) = line.split_once(": ") {
            if META.contains(&k) {
                match k {
                    "Item Level" => item.item_level = v.parse().ok(),
                    "Quality" => item.quality = v.trim_start_matches('+').trim_end_matches('%').parse().ok(),
                    "Implicits" => implicits_left = v.parse().ok(),
                    _ => {}
                }
                continue;
            }
        }
        // {tag}{range:..}{variant:1,2} öneklerini at
        let mut m = *line;
        let mut other_variant = false;
        while m.starts_with('{') {
            match m.find('}') {
                Some(e) => {
                    if let (Some(sel), Some(list)) = (selected_variant, m[1..e].strip_prefix("variant:")) {
                        other_variant |= !list.split(',').any(|v| v.trim().parse() == Ok(sel));
                    }
                    m = m[e + 1..].trim_start();
                }
                None => break,
            }
        }
        let implicit = match implicits_left {
            Some(n) if n > 0 => {
                implicits_left = Some(n - 1);
                true
            }
            _ => false,
        };
        if m.is_empty() || other_variant {
            continue;
        }
        if implicit {
            item.implicits.push(m.to_string());
        } else {
            item.mods.push(m.to_string());
        }
    }
    Some(item)
}

#[cfg(test)]
pub(crate) const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="92" className="Monk" ascendClassName="Invoker" mainSocketGroup="1" targetVersion="0_1">
    <PlayerStat stat="Life" value="3120"/>
    <PlayerStat stat="EnergyShield" value="5400.5"/>
  </Build>
  <Tree activeSpec="2">
    <Spec title="Level 1-30" treeVersion="1_0" nodes="4,52,30" classInternalId="2"><URL>x</URL></Spec>
    <Spec title="Lvl 90" treeVersion="1_0" nodes="4,52,30,16,61525"><Overrides><AttributeOverride strNodes="52" dexNodes="" intNodes="16,30"/></Overrides></Spec>
    <Spec title="Act 3" treeVersion="1_0" nodes="4"/>
  </Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1" title="Endgame">
      <Skill label="Main" slot="Weapon 1" enabled="true">
        <Gem nameSpec="Ice Strike" skillId="IceStrikePlayer" level="20" quality="20" enabled="true"/>
        <Gem nameSpec="Martial Tempo" skillId="SupportMartialTempoPlayer" level="1" quality="0" enabled="true"/>
      </Skill>
      <Skill label="" slot="" enabled="false" removed="true"><Gem nameSpec="Gone" skillId="X"/></Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1">
Rarity: UNIQUE
Atziri's Disdain
Gold Circlet
Unique ID: abc
Item Level: 81
Quality: 20
LevelReq: 75
Implicits: 1
{tags:mana}+20 to maximum Mana
{range:0.5}+(30-50) to maximum Energy Shield
{crafted}25% increased Rarity of Items found
Corrupted
    </Item>
    <Item id="2">
Rarity: MAGIC
Smoky Ruby of the Lynx
Implicits: 0
+12 to Dexterity
    </Item>
    <ItemSet id="1" title="Main"><Slot name="Helmet" itemId="1"/><Slot name="Ring 1" itemId="2"/><Slot name="Ring 2" itemId="0"/></ItemSet>
  </Items>
  <Notes>^7Ice Strike Invoker.
^xFF0000Play fast.</Notes>
</PathOfBuilding2>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_parse() {
        let code = encode(SAMPLE);
        let b = parse_code(&code).unwrap();
        assert_eq!((b.class_name.as_str(), b.ascendancy.as_str(), b.level), ("Monk", "Invoker", 92));
        assert_eq!(b.main_skill.as_deref(), Some("Ice Strike"));
        assert_eq!(b.stats[1], ("EnergyShield".to_string(), 5400.5));
        assert_eq!(b.specs.len(), 3);
        assert_eq!(b.active_spec, 1);
        assert_eq!(b.specs[0].nodes, vec![4, 52, 30]);
        assert_eq!(b.specs.iter().map(|s| s.level).collect::<Vec<_>>(), vec![Some(30), Some(90), None]);
        assert_eq!(b.specs[1].attrs.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(), vec![(16, 'i'), (30, 'i'), (52, 's')]);
        assert!(b.specs[0].attrs.is_empty());
        let g = &b.skill_sets[0].groups;
        assert_eq!(g.len(), 1);
        assert!(!g[0].gems[0].support && g[0].gems[1].support);
        assert_eq!((g[0].gems[0].skill_id.as_str(), g[0].gems[0].gem_id.as_str()), ("IceStrikePlayer", ""));
        let it = &b.items[0];
        assert_eq!((it.name.as_str(), it.base.as_str(), it.item_level, it.quality), ("Atziri's Disdain", "Gold Circlet", Some(81), Some(20)));
        assert_eq!(it.implicits, vec!["+20 to maximum Mana"]);
        assert_eq!(it.mods, vec!["+(30-50) to maximum Energy Shield", "25% increased Rarity of Items found"]);
        assert!(it.corrupted);
        assert_eq!((b.items[1].name.as_str(), b.items[1].base.as_str()), ("", "Smoky Ruby of the Lynx"));
        assert_eq!(b.item_sets[0].slots, vec![("Helmet".into(), 1), ("Ring 1".into(), 2)]);
        assert!(b.notes.starts_with("^7Ice Strike"));
    }

    #[test]
    fn raw_deflate_code() {
        use std::io::Write;
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(SAMPLE.as_bytes()).unwrap();
        let code = base64::engine::general_purpose::URL_SAFE.encode(z.finish().unwrap());
        assert_eq!(parse_code(&code).unwrap().ascendancy, "Invoker");
    }

    #[test]
    fn item_variants() {
        let it = parse_item(
            7,
            "Rarity: UNIQUE\nVariant Test\nPlate Belt\nVariant: First\nVariant: Second\nSelected Variant: 2\nImplicits: 1\n{variant:1}+5 to Armour\n{variant:1}+1 to Strength\n{variant:2,3}+2 to Strength\n+10 to maximum Life",
        )
        .unwrap();
        assert_eq!((it.name.as_str(), it.base.as_str()), ("Variant Test", "Plate Belt"));
        assert!(it.implicits.is_empty(), "seçili olmayan varyantın implicit'i atlanır");
        assert_eq!(it.mods, vec!["+2 to Strength", "+10 to maximum Life"]);
    }

    #[test]
    fn rejects_non_codes() {
        assert_eq!(decode("https://pobb.in/abc"), Err(PobError::Link));
        assert_eq!(decode("hello"), Err(PobError::NotACode));
        assert_eq!(decode(&"A".repeat(80)), Err(PobError::NotACode));
        // Kodun arasına satır sonu girmesi sorun değil
        let code = encode(SAMPLE);
        let split = format!("{}\n{}", &code[..30], &code[30..]);
        assert!(decode(&split).is_ok());
    }
}
