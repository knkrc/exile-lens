//! Currency exchange piyasası: poe.ninja'nın PoE2 exchange özetlerinden,
//! GGG'nin currency exchange'deki kategorilerine göre tüm itemlerin güncel
//! fiyatları. poe.ninja verisi saatlik güncellendiği için 10 dk önbelleklenir.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, Semaphore};

const TTL: Duration = Duration::from_secs(10 * 60);
const OVERVIEW: &str = "https://poe.ninja/poe2/api/economy/exchange/current/overview";

/// (kategori anahtarı, görünen ad, poe.ninja `type` değerleri).
/// Sıra ve adlar GGG'nin currency exchange kategorilerini izler.
const CATEGORIES: &[(&str, &str, &[&str])] = &[
    ("currency", "Currency", &["Currency"]),
    ("fragments", "Fragments", &["Fragments"]),
    ("forgemarks", "Forgemarks & Bloodmarks", &["Forgemarks"]),
    ("verisium", "Verisium", &["Verisium"]),
    ("runes", "Runes", &["Runes"]),
    ("expedition", "Expedition", &["Expedition", "Idols"]),
    ("vaal", "Vaal", &["SoulCores"]),
    ("delirium", "Delirium", &["Delirium"]),
    ("breach", "Breach", &["Breach"]),
    ("ritual", "Ritual", &["Ritual"]),
    ("abyss", "Abyssal Bones", &["Abyss"]),
    ("essences", "Essences", &["Essences"]),
    ("uncut", "Uncut Gems", &["UncutGems"]),
    ("lineage", "Lineage Support Gems", &["LineageSupportGems"]),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItem {
    pub id: String,
    pub name: String,
    pub image: String,
    pub category: &'static str,
    /// Divine Orb cinsinden değer
    pub value_div: f64,
    /// Exalted Orb cinsinden değer
    pub value_ex: f64,
    /// Son 7 gündeki değişim (%)
    pub change: Option<f64>,
    pub sparkline: Vec<f64>,
    /// Son 24 saatteki işlem hacmi (divine cinsinden)
    pub volume_div: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarketCategory {
    pub key: &'static str,
    pub label: &'static str,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Market {
    pub league: String,
    pub categories: Vec<MarketCategory>,
    pub items: Vec<MarketItem>,
    pub divine_ex: f64,
    pub fetched_at: u64,
}

#[derive(Deserialize)]
struct Overview {
    #[serde(default)]
    lines: Vec<Line>,
    #[serde(default)]
    items: Vec<ItemInfo>,
    #[serde(default)]
    core: Option<Core>,
}

#[derive(Deserialize)]
struct Core {
    #[serde(default)]
    items: Vec<ItemInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    primary_value: f64,
    #[serde(default)]
    volume_primary_value: Option<f64>,
    #[serde(default)]
    sparkline: Option<Sparkline>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sparkline {
    total_change: Option<f64>,
    #[serde(default)]
    data: Vec<Option<f64>>,
}

#[derive(Deserialize, Clone)]
struct ItemInfo {
    id: String,
    name: String,
    #[serde(default)]
    image: String,
}

#[derive(Default)]
pub struct MarketState {
    cache: Mutex<Option<(String, Instant, Market)>>,
}

impl MarketState {
    pub async fn get(&self, http: &reqwest::Client, league: &str, force: bool) -> Result<Market, String> {
        let mut guard = self.cache.lock().await;
        if !force {
            if let Some((l, at, m)) = guard.as_ref() {
                if l == league && at.elapsed() < TTL {
                    return Ok(m.clone());
                }
            }
        }
        let market = fetch(http, league).await?;
        *guard = Some((league.to_string(), Instant::now(), market.clone()));
        Ok(market)
    }
}

async fn fetch(http: &reqwest::Client, league: &str) -> Result<Market, String> {
    // poe.ninja'yı yormamak için aynı anda en fazla 4 istek.
    let gate = Arc::new(Semaphore::new(4));
    let mut set = tokio::task::JoinSet::new();
    for (cat, _, types) in CATEGORIES {
        for ty in *types {
            let http = http.clone();
            let gate = gate.clone();
            let url = format!("{OVERVIEW}?league={}&type={ty}", crate::trade::urlencode(league));
            set.spawn(async move {
                let _permit = gate.acquire_owned().await;
                let res = async {
                    let r = http.get(&url).send().await.map_err(|e| e.to_string())?;
                    r.error_for_status()
                        .map_err(|e| e.to_string())?
                        .json::<Overview>()
                        .await
                        .map_err(|e| e.to_string())
                }
                .await;
                (*cat, *ty, res)
            });
        }
    }

    let mut parts: Vec<(&'static str, Overview)> = Vec::new();
    let mut failed = 0;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((cat, _, Ok(ov))) => parts.push((cat, ov)),
            Ok((_, ty, Err(e))) => {
                failed += 1;
                log::warn!("poe.ninja {ty} alınamadı: {e}");
            }
            Err(e) => {
                failed += 1;
                log::warn!("poe.ninja görevi çöktü: {e}");
            }
        }
    }
    if parts.is_empty() {
        return Err(if failed > 0 { "network".into() } else { "empty".into() });
    }
    Ok(build(league, parts))
}

fn build(league: &str, parts: Vec<(&'static str, Overview)>) -> Market {
    // Exalted'ın divine değeri Currency özetinden gelir.
    let exalted_div = parts
        .iter()
        .flat_map(|(_, ov)| ov.lines.iter())
        .find(|l| l.id == "exalted")
        .map(|l| l.primary_value)
        .filter(|v| *v > 0.0);
    let divine_ex = exalted_div.map(|e| 1.0 / e).unwrap_or(0.0);

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for (cat, ov) in &parts {
        let mut info: HashMap<&str, &ItemInfo> = ov.items.iter().map(|i| (i.id.as_str(), i)).collect();
        if let Some(core) = &ov.core {
            for i in &core.items {
                info.entry(i.id.as_str()).or_insert(i);
            }
        }
        for line in &ov.lines {
            let Some(meta) = info.get(line.id.as_str()) else { continue };
            if !seen.insert((*cat, line.id.clone())) {
                continue;
            }
            items.push(MarketItem {
                id: line.id.clone(),
                name: meta.name.clone(),
                image: meta.image.clone(),
                category: cat,
                value_div: line.primary_value,
                value_ex: exalted_div.map(|e| line.primary_value / e).unwrap_or(0.0),
                change: line.sparkline.as_ref().and_then(|s| s.total_change),
                sparkline: line
                    .sparkline
                    .as_ref()
                    .map(|s| s.data.iter().map(|v| v.unwrap_or(0.0)).collect())
                    .unwrap_or_default(),
                volume_div: line.volume_primary_value.unwrap_or(0.0),
            });
        }
        // Divine kendi kendine kıyaslandığı için satırlarda olmayabilir.
        if *cat == "currency" && !items.iter().any(|i| i.id == "divine") {
            if let Some(div) = info.get("divine") {
                items.push(MarketItem {
                    id: "divine".into(),
                    name: div.name.clone(),
                    image: div.image.clone(),
                    category: cat,
                    value_div: 1.0,
                    value_ex: divine_ex,
                    change: None,
                    sparkline: Vec::new(),
                    volume_div: 0.0,
                });
            }
        }
    }
    items.sort_by(|a, b| b.value_div.total_cmp(&a.value_div));

    let categories = CATEGORIES
        .iter()
        .map(|(key, label, _)| MarketCategory {
            key,
            label,
            count: items.iter().filter(|i| i.category == *key).count(),
        })
        .filter(|c| c.count > 0)
        .collect();

    Market {
        league: league.to_string(),
        categories,
        items,
        divine_ex,
        fetched_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENCY: &str = r#"{"core":{"items":[{"id":"divine","name":"Divine Orb","image":"d.webp"},
        {"id":"exalted","name":"Exalted Orb","image":"e.webp"}]},
      "lines":[{"id":"exalted","primaryValue":0.004,"volumePrimaryValue":100,
          "sparkline":{"totalChange":-5.5,"data":[1,null,-5.5]}},
        {"id":"alch","primaryValue":0.002}],
      "items":[{"id":"exalted","name":"Exalted Orb","image":"e.webp"},
        {"id":"alch","name":"Orb of Alchemy","image":"a.webp"}]}"#;

    #[test]
    fn builds_market_in_exalted_and_adds_divine() {
        let ov: Overview = serde_json::from_str(CURRENCY).unwrap();
        let m = build("L", vec![("currency", ov)]);
        assert_eq!(m.divine_ex, 250.0);
        let get = |id: &str| m.items.iter().find(|i| i.id == id).unwrap();
        assert_eq!(get("alch").value_ex, 0.5);
        assert_eq!(get("exalted").value_ex, 1.0);
        assert_eq!(get("divine").value_ex, 250.0);
        assert_eq!(get("exalted").sparkline, vec![1.0, 0.0, -5.5]);
        assert_eq!(m.items[0].id, "divine");
        assert_eq!(m.categories[0].count, 3);
    }

    #[tokio::test]
    #[ignore]
    async fn live_market() {
        let http = reqwest::Client::builder()
            .user_agent(crate::trade::USER_AGENT)
            .build()
            .unwrap();
        let m = fetch(&http, "Conquerors of Wraeclast").await.unwrap();
        println!("divine = {:.1} ex, {} item", m.divine_ex, m.items.len());
        for c in &m.categories {
            println!("  {} ({})", c.label, c.count);
        }
        for i in m.items.iter().take(5) {
            println!("  {} {:.2} ex ({:?}%)", i.name, i.value_ex, i.change);
        }
    }
}
