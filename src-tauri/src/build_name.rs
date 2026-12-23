//! Build'in adı ve öne çıkan skill'leri.
//!
//! PoB dosyasında ad alanı yok. Guide yazarları adı notların ilk satırına
//! ("LET MY PEOPLE GO - Doedre Blood Mage, PoE2 1.0") ya da guide sayfasının
//! başlığına yazar. İkisi de yoksa ad uydurulmaz; build ascendancy'siyle anılır.

use crate::pob::Build;
use regex::Regex;
use std::sync::LazyLock;

const MAX: usize = 80;

static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\^(x[0-9a-fA-F]{6}|[0-9])").unwrap());
/// "(PoE2 1.0)", "Path of Exile 2 1.0", "[1.0]"
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\(\s*(?:poe\s?-?2|path of exile 2)(?:\s+v?\d+\.\d+\w*)?\s*\)|\b(?:poe\s?-?2|path of exile 2)\b(?:\s+v?\d+\.\d+\w*)?|\[\s*v?\d+\.\d+\w*\s*\]").unwrap()
});
static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[|–—-]+\s+|\s*\|\s*").unwrap());
/// Guide sayfasının başlığında addan sonra gelen site kısmı
static SITE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s+[|–—-]\s+(?:poe\s?2|path of exile|maxroll|mobalytics)\b.*$|\s*\|.*$").unwrap());

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || "|-–—,:;=*#~_".contains(c))
}

/// Tamamı büyük harfse okunur hale getirir: "THE WISE BROUGHT OIL" -> "The Wise Brought Oil"
fn calm(s: &str) -> String {
    if s.chars().any(|c| c.is_lowercase()) || s.chars().filter(|c| c.is_uppercase()).count() < 4 {
        return s.to_string();
    }
    let words: Vec<String> = s
        .split(' ')
        .enumerate()
        .map(|(i, w)| {
            let l = w.to_lowercase();
            if i > 0 && ["of", "to", "the", "and", "a", "in", "on", "for"].contains(&l.as_str()) {
                return l;
            }
            let mut c = l.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect();
    words.join(" ")
}

/// "[1.0] Blood Mage Forever" -> "Blood Mage Forever"
pub fn strip_version(s: &str) -> String {
    trim(&VERSION.replace_all(s, "")).to_string()
}

fn cut(s: &str) -> String {
    s.chars().take(MAX).collect::<String>().trim().to_string()
}

/// Yazarın notlarda verdiği (ad, alt başlık); yoksa ikisi de boş.
pub fn authored(b: &Build) -> (String, String) {
    let none = Default::default();
    let notes = COLOR.replace_all(&b.notes, "");
    let Some(line) = notes.lines().map(trim).find(|l| !l.is_empty()) else { return none };
    let raw = notes.lines().find(|l| !trim(l).is_empty()).unwrap_or("").trim();
    if raw.ends_with([':', '.']) || line.chars().count() > 140 || line.contains("http") {
        return none;
    }
    // Rastgele bir not satırı ("Price Breakdown") ad sanılmasın: build'den söz etmeli
    let low = line.to_lowercase();
    let about = |s: &str| !s.is_empty() && low.contains(&s.to_lowercase());
    if !about(&b.ascendancy) && !about(&b.class_name) && !b.main_skill.as_deref().is_some_and(about) {
        return none;
    }
    // Sürüm bilgisi çıkınca başta/sonda kalan ayırıcılar da gider
    let clean = VERSION.replace_all(line, "");
    let mut parts = SEP.split(&clean).map(trim).filter(|p| !p.is_empty());
    let Some(name) = parts.next() else { return none };
    let tagline = parts.collect::<Vec<_>>().join(" - ");
    // "Titan - Slam" gibi satırda ilk parça zaten başlıkta yazan ascendancy
    if [&b.ascendancy, &b.class_name].iter().any(|c| c.eq_ignore_ascii_case(name)) && !tagline.is_empty() {
        return (cut(&calm(trim(&clean))), String::new());
    }
    (cut(&calm(name)), cut(&calm(&tagline)))
}

/// Guide sayfasının başlığından build adı ("X - PoE 2 Duelist Build Guide" -> "X").
/// Yalnız tek bir build'i anlatan sayfalarda; liste sayfalarının başlığı ad değildir.
pub fn from_page(title: &str, url: &str) -> String {
    let guide = url.parse::<tauri::Url>().is_ok_and(|u| {
        u.host_str().is_some_and(|h| h.ends_with("mobalytics.gg") || h.ends_with("maxroll.gg"))
            && u.path_segments().is_some_and(|s| s.filter(|p| !p.is_empty()).count() >= 3)
    });
    if !guide {
        return String::new();
    }
    let t = SITE.replace(title, "");
    cut(&strip_version(&t))
}

/// Öne çıkan skill'ler: en çok support'lananlar, PoB'de seçili olana hafif öncelik.
pub fn key_skills(b: &Build) -> Vec<String> {
    let Some(set) = b.skill_sets.get(b.active_skill_set) else { return vec![] };
    let mut all: Vec<(usize, &str)> = vec![];
    for g in set.groups.iter().filter(|g| g.enabled) {
        let Some(gem) = g.gems.iter().find(|x| !x.support && x.enabled) else { continue };
        let supports = g.gems.iter().filter(|x| x.support && x.enabled).count();
        let main = b.main_skill.as_deref() == Some(gem.name.as_str());
        let score = supports * 2 + if main { 3 } else { 0 };
        match all.iter_mut().find(|(_, n)| *n == gem.name) {
            Some(e) => e.0 = e.0.max(score),
            None => all.push((score, &gem.name)),
        }
    }
    all.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    all.into_iter().take(4).map(|(_, n)| n.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(notes: &str, asc: &str, class: &str, skill: &str) -> (String, String) {
        let mut b = crate::pob::parse(crate::pob::SAMPLE).unwrap();
        (b.notes, b.ascendancy, b.class_name) = (notes.into(), asc.into(), class.into());
        b.main_skill = Some(skill.into());
        authored(&b)
    }

    #[test]
    fn names_from_notes() {
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            named("LET MY PEOPLE GO - Doedre Blood Mage (Doedre's Undoing), PoE2 1.0\nx", "Blood Mage", "Witch", "Despair"),
            s("Let My People Go", "Doedre Blood Mage (Doedre's Undoing)")
        );
        assert_eq!(
            named("\n^x9FE4FFICE SHOT DEADEYE  |  PoE2 1.0, LEVEL 1 TO UBER BOSSES\n", "Deadeye", "Ranger", "Ice Shot"),
            s("Ice Shot Deadeye", "Level 1 to Uber Bosses")
        );
        assert_eq!(
            named("THE WISE BROUGHT OIL - Oil Grenade Gemling Legionnaire (Mercenary) - Path of Exile 2 1.0", "Gemling Legionnaire", "Mercenary", ""),
            s("The Wise Brought Oil", "Oil Grenade Gemling Legionnaire (Mercenary)")
        );
        assert_eq!(
            named("BEFORE THEY CALL - Spark / Comet Spellslinger, Disciple of Varashta (PoE2 1.0)", "Disciple of Varashta", "Sorceress", "Spark"),
            s("Before They Call", "Spark / Comet Spellslinger, Disciple of Varashta")
        );
        assert_eq!(named("Titan - Slam PoE2 1.0", "Titan", "Warrior", ""), s("Titan - Slam", ""));
        for bad in ["", "Price Breakdown:\nBow: 14D", "------- ITEMS ---------\nWeapon: 110 Divine", "Deadeye notes:", "This Deadeye needs a good bow.", "see https://x.y Deadeye"] {
            assert_eq!(named(bad, "Deadeye", "Ranger", "Gas Arrow"), s("", ""), "{bad}");
        }
    }

    #[test]
    fn names_from_guide_page() {
        let u = "https://mobalytics.gg/poe-2/builds/whirling-assault-squire";
        assert_eq!(from_page("Whirling Assault Squire - PoE 2 Duelist Build Guide", u), "Whirling Assault Squire");
        assert_eq!(from_page("[1.0] Blood Mage Forever - Seasonal Guide - PoE 2 Witch Build Guide", u), "Blood Mage Forever - Seasonal Guide");
        assert_eq!(from_page("Spark Archmage | Maxroll.gg", "https://maxroll.gg/poe2/build-guides/spark"), "Spark Archmage");
        assert_eq!(from_page("PoE 2 1.0 Builds - Best Endgame Builds", "https://mobalytics.gg/poe-2/builds"), "", "liste sayfası");
        assert_eq!(from_page("Someone - poe.ninja", "https://poe.ninja/poe2/builds/x/character/y"), "");
    }

    #[test]
    fn skills_by_supports() {
        let b = crate::pob::parse(crate::pob::SAMPLE).unwrap();
        assert_eq!(key_skills(&b), vec!["Ice Strike"]);
    }

    /// İndirilmiş gerçek kodlar: `EL_CODES=klasör cargo test real_names -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_names() {
        for f in std::fs::read_dir(std::env::var("EL_CODES").unwrap()).unwrap().flatten() {
            if f.path().extension().is_none_or(|e| e != "txt") {
                continue;
            }
            match crate::pob::parse_code(std::fs::read_to_string(f.path()).unwrap().trim()) {
                Ok(b) => println!("{:<22} {:?} {:?}", b.ascendancy, authored(&b), key_skills(&b)),
                Err(e) => println!("HATA {:?} {e}", f.file_name()),
            }
        }
    }
}
