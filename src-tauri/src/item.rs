//! Oyunda Ctrl+C / Ctrl+Alt+C ile kopyalanan PoE2 item metnini çözümler.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

const SEPARATOR: &str = "--------";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModKind {
    Implicit,
    Explicit,
    Rune,
    Enchant,
    Crafted,
    Fractured,
    Desecrated,
}

impl ModKind {
    /// Trade API'deki stat grubu adı
    pub fn trade_type(self) -> &'static str {
        match self {
            ModKind::Implicit => "implicit",
            ModKind::Explicit => "explicit",
            ModKind::Rune => "rune",
            ModKind::Enchant => "enchant",
            ModKind::Crafted => "crafted",
            ModKind::Fractured => "fractured",
            ModKind::Desecrated => "desecrated",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Affix {
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemMod {
    /// Oyundaki satır (aralıklar ve etiketler temizlenmiş)
    pub text: String,
    /// Sayılar "#" ile değiştirilmiş şablon
    pub template: String,
    pub values: Vec<f64>,
    pub kind: ModKind,
    pub affix: Option<Affix>,
    pub tier: Option<u32>,
    /// Gelişmiş kopyalamadaki mod adı (ör. "Shimmering")
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub name: String,
    pub value: String,
    pub augmented: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    pub item_class: String,
    pub rarity: Option<Rarity>,
    /// Rare/Unique item adı
    pub name: Option<String>,
    /// Görünen base satırı (magic item'larda affix'lerle birlikte olabilir)
    pub base_type: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub level_req: Option<u32>,
    pub gem_level: Option<u32>,
    pub sockets: Option<u32>,
    pub stack_size: Option<(u32, u32)>,
    pub corrupted: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    pub properties: Vec<Property>,
    pub mods: Vec<ItemMod>,
}

static RE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)").unwrap());
/// Trade şablonlarında işaret de "#"a dahildir: "+80 to maximum Life" -> "# to maximum Life"
static RE_NUM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[+-]?\d{1,3}(?:,\d{3})+(?:\.\d+)?|[+-]?\d+(?:\.\d+)?").unwrap());
static RE_SUFFIX_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s*\((implicit|rune|enchant|crafted|fractured|desecrated|augmented|unmet)\)\s*$")
        .unwrap()
});
static RE_ADV_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]*)""#).unwrap());
static RE_ADV_TIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(Tier:\s*(\d+)\)").unwrap());

fn num_u32(s: &str) -> Option<u32> {
    let cleaned: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    cleaned.parse().ok()
}

/// "+57(51-58) to maximum Energy Shield" -> ("+57 to maximum Energy Shield", "# to maximum Energy Shield", [57])
pub fn templatize(line: &str) -> (String, String, Vec<f64>) {
    let text = RE_RANGE.replace_all(line, "").to_string();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let values = RE_NUM
        .find_iter(&text)
        .map(|m| m.as_str().replace([',', '+'], "").parse::<f64>().unwrap_or(0.0))
        .collect();
    let template = RE_NUM.replace_all(&text, "#").to_string();
    (text, template, values)
}

fn is_property_line(line: &str) -> bool {
    // "Anahtar: değer" biçimindeki satırlar mod değildir.
    match line.split_once(": ") {
        Some((k, _)) => !k.is_empty() && k.len() < 40 && !k.contains('%'),
        None => line.ends_with(':'),
    }
}

const SKIP_SECTION_PREFIXES: &[&str] = &[
    "Requirements:",
    "Requires:",
    "Item Level:",
    "Sockets:",
    "Note:",
    "Stack Size:",
    "Right click",
    "Place into",
    "Can be used",
    "Travel to",
    "Shift click",
    "Combine",
];

pub fn parse(raw: &str) -> Result<ParsedItem, String> {
    let raw = raw.replace("\r\n", "\n");
    let sections: Vec<Vec<&str>> = raw
        .split(SEPARATOR)
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>())
        .filter(|s| !s.is_empty())
        .collect();

    let header = sections.first().ok_or("empty")?;
    let mut item = ParsedItem::default();
    let mut name_lines = Vec::new();
    for line in header {
        if let Some(v) = line.strip_prefix("Item Class: ") {
            item.item_class = v.to_string();
        } else if let Some(v) = line.strip_prefix("Rarity: ") {
            item.rarity = Some(match v {
                "Normal" => Rarity::Normal,
                "Magic" => Rarity::Magic,
                "Rare" => Rarity::Rare,
                "Unique" => Rarity::Unique,
                "Currency" => Rarity::Currency,
                "Gem" => Rarity::Gem,
                _ => Rarity::Other,
            });
        } else {
            name_lines.push(*line);
        }
    }
    if item.rarity.is_none() {
        return Err("not-an-item".into());
    }
    match name_lines.as_slice() {
        [name, base, ..] => {
            item.name = Some(name.to_string());
            item.base_type = base.to_string();
        }
        [base] => item.base_type = base.to_string(),
        [] => return Err("no-base".into()),
    }

    let mut pending: Option<(ModKind, Option<Affix>, Option<u32>, Option<String>)> = None;

    for section in sections.iter().skip(1) {
        let first = section[0];
        if SKIP_SECTION_PREFIXES.iter().any(|p| first.starts_with(p)) {
            for line in section {
                if let Some(v) = line.strip_prefix("Item Level: ") {
                    item.item_level = num_u32(v);
                } else if let Some(v) = line.strip_prefix("Level: ") {
                    item.level_req = num_u32(v);
                } else if let Some(v) = line.strip_prefix("Requires: Level ") {
                    item.level_req = num_u32(v.split(',').next().unwrap_or(""));
                } else if let Some(v) = line.strip_prefix("Sockets: ") {
                    item.sockets = Some(v.split_whitespace().count() as u32);
                } else if let Some(v) = line.strip_prefix("Stack Size: ") {
                    if let Some((a, b)) = v.split_once('/') {
                        if let (Some(a), Some(b)) = (num_u32(a), num_u32(b)) {
                            item.stack_size = Some((a, b));
                        }
                    }
                }
            }
            continue;
        }

        if section.len() == 1 {
            match first {
                "Corrupted" => {
                    item.corrupted = true;
                    continue;
                }
                "Unidentified" => {
                    item.unidentified = true;
                    continue;
                }
                "Twice Corrupted" => {
                    item.corrupted = true;
                    continue;
                }
                "Fractured Item" => continue,
                s if s.starts_with("Unidentified") => {
                    item.unidentified = true;
                    continue;
                }
                "Mirrored" => {
                    item.mirrored = true;
                    continue;
                }
                _ => {}
            }
        }

        let advanced = section.iter().any(|l| l.starts_with('{'));
        // Özellik bölümü: tüm satırlar "Anahtar: değer". Silahlarda ilk satır
        // sayı içermeyen bir tür adı olabilir (ör. "Quarterstaff").
        let props_section = !advanced
            && section.iter().enumerate().all(|(i, l)| {
                is_property_line(l)
                    || (i == 0 && section.len() > 1 && !l.chars().any(|c| c.is_ascii_digit()))
            });

        if props_section {
            for line in section {
                if let Some((k, v)) = line.split_once(": ") {
                    let augmented = v.ends_with("(augmented)");
                    let value = RE_SUFFIX_TAG.replace(v, "").to_string();
                    match k {
                        "Quality" => item.quality = num_u32(&value),
                        "Level" if item.rarity == Some(Rarity::Gem) => {
                            item.gem_level = num_u32(&value)
                        }
                        _ => {}
                    }
                    item.properties.push(Property {
                        name: k.to_string(),
                        value,
                        augmented,
                    });
                }
            }
            continue;
        }

        for line in section {
            if line.starts_with('{') {
                pending = parse_adv_header(line);
                continue;
            }
            if is_property_line(line) && !advanced {
                continue;
            }
            let tag = RE_SUFFIX_TAG
                .captures(line)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string());
            let clean = RE_SUFFIX_TAG.replace(line, "").to_string();
            let (text, template, values) = templatize(&clean);
            let (mut kind, affix, tier, name) =
                pending.clone().unwrap_or((ModKind::Explicit, None, None, None));
            kind = match tag.as_deref() {
                Some("implicit") => ModKind::Implicit,
                Some("rune") => ModKind::Rune,
                Some("enchant") => ModKind::Enchant,
                Some("crafted") => ModKind::Crafted,
                Some("fractured") => ModKind::Fractured,
                Some("desecrated") => ModKind::Desecrated,
                _ => kind,
            };
            item.mods.push(ItemMod {
                text,
                template,
                values,
                kind,
                affix,
                tier,
                name,
            });
        }
        pending = None;
    }

    Ok(item)
}

fn parse_adv_header(line: &str) -> Option<(ModKind, Option<Affix>, Option<u32>, Option<String>)> {
    // "{ Prefix Modifier "Vivid" (Tier: 2) — Life }"
    let inner = line.trim_start_matches('{').trim_end_matches('}').trim();
    let words: Vec<&str> = inner.split_whitespace().take(2).collect();
    let (kind, affix) = match words.as_slice() {
        ["Prefix", ..] => (ModKind::Explicit, Some(Affix::Prefix)),
        ["Suffix", ..] => (ModKind::Explicit, Some(Affix::Suffix)),
        ["Desecrated", "Prefix"] => (ModKind::Desecrated, Some(Affix::Prefix)),
        ["Desecrated", "Suffix"] => (ModKind::Desecrated, Some(Affix::Suffix)),
        ["Implicit", ..] | ["Corruption", ..] | ["Corrupted", ..] => (ModKind::Implicit, None),
        ["Desecrated", ..] => (ModKind::Desecrated, None),
        ["Fractured", ..] => (ModKind::Fractured, None),
        ["Crafted", ..] => (ModKind::Crafted, None),
        ["Rune", ..] => (ModKind::Rune, None),
        ["Enchant", ..] => (ModKind::Enchant, None),
        _ => (ModKind::Explicit, None),
    };
    let tier = RE_ADV_TIER
        .captures(inner)
        .and_then(|c| c[1].parse().ok());
    let name = RE_ADV_NAME
        .captures(inner)
        .map(|c| c[1].to_string())
        .filter(|s| !s.is_empty());
    Some((kind, affix, tier, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE: &str = "Item Class: Body Armours
Rarity: Rare
Gale Shell
Expert Hexer's Robe
--------
Quality: +20% (augmented)
Energy Shield: 230 (augmented)
--------
Requirements:
Level: 65
Int: 121
--------
Sockets: S S
--------
Item Level: 79
--------
+12% to Fire Resistance (rune)
--------
+57 to maximum Energy Shield
+38% to Cold Resistance
12% reduced Attribute Requirements
--------
Corrupted
";

    #[test]
    fn parses_rare() {
        let it = parse(RARE).unwrap();
        assert_eq!(it.rarity, Some(Rarity::Rare));
        assert_eq!(it.name.as_deref(), Some("Gale Shell"));
        assert_eq!(it.base_type, "Expert Hexer's Robe");
        assert_eq!(it.item_level, Some(79));
        assert_eq!(it.quality, Some(20));
        assert_eq!(it.sockets, Some(2));
        assert!(it.corrupted);
        assert_eq!(it.mods.len(), 4);
        assert_eq!(it.mods[0].kind, ModKind::Rune);
        assert_eq!(it.mods[1].template, "# to maximum Energy Shield");
        assert_eq!(it.mods[1].values, vec![57.0]);
    }

    #[test]
    fn parses_advanced() {
        let raw = "Item Class: Rings
Rarity: Rare
Doom Loop
Ruby Ring
--------
Item Level: 81
--------
{ Implicit Modifier }
+25(20-30)% to Fire Resistance (implicit)
--------
{ Prefix Modifier \"Vivid\" (Tier: 2) — Life }
+89(85-99) to maximum Life
{ Suffix Modifier \"of the Lightning\" (Tier: 4) — Elemental, Lightning, Resistance }
+31(31-35)% to Lightning Resistance
";
        let it = parse(raw).unwrap();
        assert_eq!(it.mods.len(), 3);
        assert_eq!(it.mods[0].kind, ModKind::Implicit);
        assert_eq!(it.mods[0].template, "#% to Fire Resistance");
        assert_eq!(it.mods[1].affix, Some(Affix::Prefix));
        assert_eq!(it.mods[1].tier, Some(2));
        assert_eq!(it.mods[1].name.as_deref(), Some("Vivid"));
        assert_eq!(it.mods[1].values, vec![89.0]);
        assert_eq!(it.mods[2].affix, Some(Affix::Suffix));
    }

    #[test]
    fn parses_currency() {
        let raw = "Item Class: Stackable Currency
Rarity: Currency
Exalted Orb
--------
Stack Size: 7/20
--------
Augments a Rare item with a new random modifier
--------
Right click this item then left click a Rare item to apply it.";
        let it = parse(raw).unwrap();
        assert_eq!(it.rarity, Some(Rarity::Currency));
        assert_eq!(it.base_type, "Exalted Orb");
        assert_eq!(it.stack_size, Some((7, 20)));
    }

    #[test]
    fn parses_ee2_crossbow_fixture() {
        let raw = "Item Class: Crossbows
Rarity: Rare
Dragon Core
Siege Crossbow
--------
Quality: +29% (augmented)
Physical Damage: 414-1,043 (augmented)
Critical Hit Chance: 5.00%
Attacks per Second: 2.07 (augmented)
Reload Time: 0.60 (augmented)
--------
Requires: Level 79, 89 (unmet) Str, 89 Dex
--------
Sockets: S S
--------
Item Level: 82
--------
36% increased Physical Damage (rune)
--------
{ Implicit Modifier }
Grenade Skills Fire an additional Projectile
--------
{ Prefix Modifier \"Merciless\" (Tier: 1) — Damage, Physical, Attack }
173(170-179)% increased Physical Damage
{ Prefix Modifier \"Flaring\" (Tier: 1) — Damage, Physical, Attack }
Adds 54(37-55) to 94(63-94) Physical Damage (desecrated)
{ Suffix Modifier \"of Infamy\" — Attack, Speed }
25(23-25)% increased Attack Speed (fractured)
--------
Fractured Item
";
        let it = parse(raw).unwrap();
        assert_eq!(it.level_req, Some(79));
        assert_eq!(it.quality, Some(29));
        assert_eq!(it.item_level, Some(82));
        let t: Vec<_> = it.mods.iter().map(|m| (m.kind, m.template.as_str())).collect();
        assert_eq!(
            t,
            vec![
                (ModKind::Rune, "#% increased Physical Damage"),
                (ModKind::Implicit, "Grenade Skills Fire an additional Projectile"),
                (ModKind::Explicit, "#% increased Physical Damage"),
                (ModKind::Desecrated, "Adds # to # Physical Damage"),
                (ModKind::Fractured, "#% increased Attack Speed"),
            ]
        );
        assert_eq!(it.mods[3].values, vec![54.0, 94.0]);
        assert_eq!(it.mods[2].tier, Some(1));
    }
}
