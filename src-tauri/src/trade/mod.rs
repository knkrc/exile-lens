//! PoE2 resmi trade API istemcisi (pathofexile.com/api/trade2).

pub mod data;
pub mod account;
pub mod limiter;

use crate::item::{ModKind, ParsedItem, Rarity};
use crate::ninja::{Ninja, Rates};
use data::{Envelope, ItemGroup, ItemIndex, StatGroup, StatIndex, StaticGroup, StaticIndex};
use limiter::Limiter;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::sync::OnceCell;

const BASE: &str = "https://www.pathofexile.com";
pub const USER_AGENT: &str = concat!("ExileLens/", env!("CARGO_PKG_VERSION"));
const DATA_TTL: Duration = Duration::from_secs(4 * 3600);
/// Kaç ilanın detayı çekilsin (fetch başına en fazla 10). Trade sunucusu
/// her isteğe ~4-5 sn harcadığı için iki fetch paralel gönderilir.
const FETCH_COUNT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Policy {
    Search,
    Fetch,
    Exchange,
    Data,
}

pub struct TradeData {
    pub stats: StatIndex,
    pub items: ItemIndex,
    pub statics: StaticIndex,
}

pub struct TradeClient {
    pub http: reqwest::Client,
    cache_dir: PathBuf,
    data: OnceCell<Arc<TradeData>>,
    leagues: OnceCell<Vec<League>>,
    search_limit: Mutex<Limiter>,
    fetch_limit: Mutex<Limiter>,
    exchange_limit: Mutex<Limiter>,
    pub ninja: Ninja,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct League {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub realm: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatFilter {
    pub id: Option<String>,
    pub text: String,
    pub kind: ModKind,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub enabled: bool,
    pub tier: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Price {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub id: String,
    pub price: Option<Price>,
    pub seller: String,
    pub online: bool,
    pub indexed: String,
    pub item_name: String,
    pub item_level: Option<u32>,
    pub corrupted: bool,
    pub stock: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estimate {
    pub low: f64,
    pub median: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceCheckResult {
    pub item: ParsedItem,
    pub league: String,
    pub mode: &'static str,
    pub total: u32,
    pub listings: Vec<Listing>,
    pub filters: Vec<StatFilter>,
    pub trade_url: String,
    pub estimate: Option<Estimate>,
}

impl TradeClient {
    pub fn new(cache_dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .gzip(true)
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            http,
            cache_dir,
            data: OnceCell::new(),
            leagues: OnceCell::new(),
            // Kurallar ilk cevaptan öğrenilene kadar temkinli başla.
            search_limit: Mutex::new(Limiter::new(3, 10)),
            fetch_limit: Mutex::new(Limiter::new(6, 4)),
            exchange_limit: Mutex::new(Limiter::new(3, 15)),
            ninja: Ninja::default(),
        }
    }

    fn limiter(&self, p: Policy) -> Option<&Mutex<Limiter>> {
        match p {
            Policy::Search => Some(&self.search_limit),
            Policy::Fetch => Some(&self.fetch_limit),
            Policy::Exchange => Some(&self.exchange_limit),
            Policy::Data => None,
        }
    }

    async fn request<T: DeserializeOwned>(
        &self,
        policy: Policy,
        req: reqwest::RequestBuilder,
    ) -> Result<T, String> {
        if let Some(l) = self.limiter(policy) {
            let wait = l
                .lock()
                .unwrap()
                .acquire()
                .map_err(|w| format!("rate-limited:{}", w.as_secs() + 1))?;
            if !wait.is_zero() {
                #[cfg(test)]
                println!("  {:?} limiter wait {:?}", policy, wait);
                tokio::time::sleep(wait).await;
            }
        }
        #[cfg(test)]
        let t0 = std::time::Instant::now();
        let res = req
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| {
                log::warn!("trade isteği başarısız: {e}");
                "network".to_string()
            })?;
        let status = res.status();
        #[cfg(test)]
        println!("  {:?} {} in {:?}", policy, status, t0.elapsed());
        if let Some(l) = self.limiter(policy) {
            let mut l = l.lock().unwrap();
            l.update(res.headers());
            if status.as_u16() == 429 {
                let retry = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(60);
                l.penalize(retry);
                return Err(format!("rate-limited:{retry}"));
            }
        }
        let body = res.text().await.map_err(|_| "network".to_string())?;
        if !status.is_success() {
            // GGG hata gövdesi: {"error":{"code":2,"message":"..."}}
            let msg = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(String::from))
                .unwrap_or_else(|| format!("HTTP {status}"));
            return Err(msg);
        }
        serde_json::from_str(&body).map_err(|e| format!("parse: {e}"))
    }

    /// Statik veriyi önce diskten (4 saatten yeniyse), yoksa ağdan alır.
    async fn cached_data<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        let path = self.cache_dir.join(format!("{name}.json"));
        let fresh = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < DATA_TTL);
        if fresh {
            if let Ok(s) = std::fs::read_to_string(&path) {
                if let Ok(v) = serde_json::from_str(&s) {
                    return Ok(v);
                }
            }
        }
        let url = format!("{BASE}/api/trade2/data/{name}");
        let value: Result<Value, String> = self.request(Policy::Data, self.http.get(url)).await;
        match value {
            Ok(v) => {
                let _ = std::fs::write(&path, v.to_string());
                serde_json::from_value(v).map_err(|e| e.to_string())
            }
            // Ağ yoksa eski önbellek de iş görür.
            Err(e) => std::fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .ok_or(e),
        }
    }

    pub async fn data(&self) -> Result<Arc<TradeData>, String> {
        self.data
            .get_or_try_init(|| async {
                let (stats, items, statics) = tokio::join!(
                    self.cached_data::<Envelope<StatGroup>>("stats"),
                    self.cached_data::<Envelope<ItemGroup>>("items"),
                    self.cached_data::<Envelope<StaticGroup>>("static"),
                );
                let data = TradeData {
                    stats: StatIndex::build(stats?.result),
                    items: ItemIndex::build(items?.result),
                    statics: StaticIndex::build(statics?.result),
                };
                log::info!("trade verisi yüklendi: {} stat şablonu", data.stats.len());
                Ok::<_, String>(Arc::new(data))
            })
            .await
            .cloned()
    }

    pub async fn leagues(&self) -> Result<Vec<League>, String> {
        self.leagues
            .get_or_try_init(|| async {
                let env: Envelope<League> = self.cached_data("leagues").await?;
                Ok::<_, String>(
                    env.result
                        .into_iter()
                        .filter(|l| l.realm.as_deref().is_none_or(|r| r == "poe2"))
                        .collect(),
                )
            })
            .await
            .cloned()
    }

    /// Ayardaki league; boşsa güncel softcore challenge league.
    pub async fn resolve_league(&self, configured: &str) -> String {
        if !configured.is_empty() {
            return configured.to_string();
        }
        self.leagues()
            .await
            .ok()
            .and_then(|ls| {
                ls.into_iter()
                    .map(|l| l.id)
                    .find(|id| {
                        id != "Standard"
                            && id != "Hardcore"
                            && !id.starts_with("HC ")
                            && !id.contains("SSF")
                    })
            })
            .unwrap_or_else(|| "Standard".into())
    }

    /// Item mod'larını trade stat filtrelerine çevirir.
    pub fn build_filters(data: &TradeData, item: &ParsedItem) -> Vec<StatFilter> {
        let auto_enable = matches!(item.rarity, Some(Rarity::Rare | Rarity::Magic));
        let has_tiers = item.mods.iter().any(|m| m.tier.is_some());
        item.mods
            .iter()
            .map(|m| {
                let found = data.stats.find(m.kind.trade_type(), &m.template);
                let (id, negate) = match found {
                    Some((id, neg)) => (Some(id), neg),
                    None => (None, false),
                };
                let value = if m.values.is_empty() {
                    None
                } else {
                    let avg = m.values.iter().sum::<f64>() / m.values.len() as f64;
                    Some(if negate { -avg } else { avg })
                };
                // Varsayılan: değerin %85'i. Tier bilgisi varsa sadece iyi
                // (T1-T2) explicit mod'lar ve tüm rune/desecrated/fractured açık.
                let min = value.map(|v| {
                    let m = if v >= 0.0 { v * 0.85 } else { v * 1.15 };
                    (m * 10.0).floor() / 10.0
                });
                let enabled = id.is_some()
                    && auto_enable
                    && match m.kind {
                        ModKind::Explicit => !has_tiers || m.tier.is_some_and(|t| t <= 2),
                        ModKind::Fractured | ModKind::Desecrated => true,
                        _ => false,
                    };
                StatFilter {
                    id,
                    text: m.text.clone(),
                    kind: m.kind,
                    value,
                    min,
                    enabled,
                    tier: m.tier,
                }
            })
            .collect()
    }

    pub async fn price_check(
        &self,
        item: ParsedItem,
        league: &str,
        filters: Option<Vec<StatFilter>>,
        online_only: bool,
    ) -> Result<PriceCheckResult, String> {
        let data = self.data().await?;
        // Kurları aramayla paralel çek; tahmin en sonda hesaplanır.
        let (rates, result) = tokio::join!(
            self.ninja.rates(&self.http, league),
            self.find_listings(&data, &item, league, filters, online_only)
        );
        let mut result = result?;
        result.estimate = estimate(&result.listings, rates.as_ref());
        Ok(result)
    }

    async fn find_listings(
        &self,
        data: &TradeData,
        item: &ParsedItem,
        league: &str,
        filters: Option<Vec<StatFilter>>,
        online_only: bool,
    ) -> Result<PriceCheckResult, String> {
        let is_currency = item.rarity == Some(Rarity::Currency)
            || item.item_class.contains("Currency")
            || (item.rarity == Some(Rarity::Normal)
                && data.statics.by_text.contains_key(&item.base_type));
        if is_currency {
            if let Some(id) = data.statics.by_text.get(&item.base_type) {
                return self.exchange(item.clone(), league, id, online_only).await;
            }
        }

        let user_filters = filters.is_some();
        let filters = filters.unwrap_or_else(|| Self::build_filters(data, item));
        let mut result = self.search(data, item, league, &filters, online_only).await?;
        // Otomatik filtrelerle hiç sonuç yoksa stat'sız bir kez daha dene.
        if result.total == 0 && !user_filters && filters.iter().any(|f| f.enabled) {
            let relaxed: Vec<StatFilter> = filters
                .iter()
                .cloned()
                .map(|mut f| {
                    f.enabled = false;
                    f
                })
                .collect();
            result = self.search(data, item, league, &relaxed, online_only).await?;
        }
        Ok(result)
    }

    async fn search(
        &self,
        data: &TradeData,
        item: &ParsedItem,
        league: &str,
        filters: &[StatFilter],
        online_only: bool,
    ) -> Result<PriceCheckResult, String> {
        let status = if online_only { "available" } else { "any" };
        let mut query = json!({
            "status": { "option": status },
            "stats": [{ "type": "and", "filters": [] }],
            "filters": {}
        });

        let rarity = item.rarity.unwrap_or(Rarity::Other);
        match rarity {
            Rarity::Unique => {
                if let Some(name) = &item.name {
                    query["name"] = json!(name);
                    let base = data
                        .items
                        .uniques
                        .get(name)
                        .cloned()
                        .unwrap_or_else(|| item.base_type.clone());
                    query["type"] = json!(base);
                } else {
                    // Tanımlanmamış unique: sadece base
                    query["type"] = json!(item.base_type);
                }
                query["filters"]["type_filters"] =
                    json!({ "filters": { "rarity": { "option": "unique" } } });
            }
            Rarity::Gem => {
                query["type"] = json!(item.base_type);
                if let Some(lvl) = item.gem_level {
                    query["filters"]["misc_filters"] =
                        json!({ "filters": { "gem_level": { "min": lvl } } });
                }
            }
            _ => {
                let base = data
                    .items
                    .resolve_base(&item.base_type)
                    .unwrap_or_else(|| item.base_type.clone());
                query["type"] = json!(base);
                if matches!(rarity, Rarity::Rare | Rarity::Magic | Rarity::Normal) {
                    query["filters"]["type_filters"] =
                        json!({ "filters": { "rarity": { "option": "nonunique" } } });
                }
            }
        }

        if item.corrupted || rarity == Rarity::Unique {
            let misc = query["filters"]["misc_filters"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let mut misc = Value::Object(misc);
            if misc.get("filters").is_none() {
                misc["filters"] = json!({});
            }
            misc["filters"]["corrupted"] = json!({ "option": item.corrupted.to_string() });
            query["filters"]["misc_filters"] = misc;
        }

        let stat_filters: Vec<Value> = filters
            .iter()
            .filter(|f| f.enabled && f.id.is_some())
            .map(|f| {
                let mut v = json!({ "id": f.id });
                if let Some(min) = f.min {
                    v["value"] = json!({ "min": min });
                }
                v
            })
            .collect();
        query["stats"][0]["filters"] = json!(stat_filters);

        let body = json!({ "query": query, "sort": { "price": "asc" } });
        let url = format!(
            "{BASE}/api/trade2/search/poe2/{}",
            urlencode(league)
        );

        #[derive(Deserialize)]
        struct SearchRes {
            id: String,
            result: Vec<String>,
            total: u32,
        }
        let res: SearchRes = self
            .request(Policy::Search, self.http.post(url).json(&body))
            .await?;

        let urls: Vec<String> = res
            .result
            .iter()
            .take(FETCH_COUNT)
            .collect::<Vec<_>>()
            .chunks(10)
            .map(|chunk| {
                let ids = chunk.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",");
                format!("{BASE}/api/trade2/fetch/{ids}?query={}&realm=poe2", res.id)
            })
            .collect();
        let fetch = |url: &String| self.request::<FetchRes>(Policy::Fetch, self.http.get(url));
        let mut listings = Vec::new();
        if let Some(first_url) = urls.first() {
            let second = async {
                match urls.get(1) {
                    Some(u) => Some(fetch(u).await),
                    None => None,
                }
            };
            let (first, second) = tokio::join!(fetch(first_url), second);
            listings.extend(first?.result.into_iter().flatten().map(Listing::from));
            match second {
                Some(Ok(f)) => listings.extend(f.result.into_iter().flatten().map(Listing::from)),
                // İlk sayfa geldiyse ikincinin hatası sonucu bozmasın.
                Some(Err(e)) => log::info!("ikinci fetch atlandı: {e}"),
                None => {}
            }
        }

        Ok(PriceCheckResult {
            item: item.clone(),
            league: league.to_string(),
            mode: "search",
            total: res.total,
            listings,
            filters: filters.to_vec(),
            trade_url: format!(
                "https://www.pathofexile.com/trade2/search/poe2/{}/{}",
                urlencode(league),
                res.id
            ),
            estimate: None,
        })
    }

    async fn exchange(
        &self,
        item: ParsedItem,
        league: &str,
        want: &str,
        online_only: bool,
    ) -> Result<PriceCheckResult, String> {
        // Exalted'ın fiyatı divine ile, diğer her şey exalted ile sorulur.
        let have = if want == "exalted" { "divine" } else { "exalted" };
        let body = json!({
            "query": {
                "status": { "option": if online_only { "online" } else { "any" } },
                "have": [have],
                "want": [want],
                "minimum": 1
            },
            "sort": { "have": "asc" },
            "engine": "new"
        });
        let url = format!("{BASE}/api/trade2/exchange/poe2/{}", urlencode(league));
        let res: ExchangeRes = self
            .request(Policy::Exchange, self.http.post(url).json(&body))
            .await?;

        let mut listings: Vec<Listing> = res
            .result
            .into_values()
            .filter_map(|r| {
                let offer = r.listing.offers.first()?;
                let per_unit = offer.exchange.amount / offer.item.amount.max(f64::EPSILON);
                Some(Listing {
                    id: r.id,
                    price: Some(Price {
                        amount: per_unit,
                        currency: offer.exchange.currency.clone(),
                    }),
                    seller: r.listing.account.name.clone(),
                    online: r.listing.account.online.is_some(),
                    indexed: r.listing.indexed.clone(),
                    item_name: item.base_type.clone(),
                    item_level: None,
                    corrupted: false,
                    stock: offer.item.stock,
                })
            })
            .collect();
        listings.sort_by(|a, b| {
            let pa = a.price.as_ref().map(|p| p.amount).unwrap_or(f64::MAX);
            let pb = b.price.as_ref().map(|p| p.amount).unwrap_or(f64::MAX);
            pa.total_cmp(&pb)
        });
        listings.truncate(FETCH_COUNT);

        Ok(PriceCheckResult {
            item,
            league: league.to_string(),
            mode: "exchange",
            total: res.total,
            listings,
            filters: Vec::new(),
            trade_url: format!(
                "https://www.pathofexile.com/trade2/exchange/poe2/{}/{}",
                urlencode(league),
                res.id
            ),
            estimate: None,
        })
    }
}

impl TradeClient {
    /// Piyasa listesindeki bir item'ın trade sayfası. Currency exchange'de
    /// olanlar exchange sayfasında (`have` karşılığında), olmayanlar
    /// (ör. Lineage gem'ler) normal aramada açılır. Sorgu kimliği için tek
    /// istek atılır; sayfa adresi bu kimlikle kurulur.
    pub async fn market_link(&self, league: &str, name: &str, have: &str) -> Result<String, String> {
        #[derive(Deserialize)]
        struct IdOnly {
            id: String,
        }
        let data = self.data().await?;
        let lg = urlencode(league);
        if let Some(want) = data.statics.by_text.get(name) {
            let have = if want == have { if have == "divine" { "exalted" } else { "divine" } } else { have };
            let body = json!({
                "query": {
                    "status": { "option": "online" },
                    "have": [have],
                    "want": [want],
                },
                "sort": { "have": "asc" },
                "engine": "new"
            });
            let url = format!("{BASE}/api/trade2/exchange/poe2/{lg}");
            let res: IdOnly = self.request(Policy::Exchange, self.http.post(url).json(&body)).await?;
            return Ok(format!("https://www.pathofexile.com/trade2/exchange/poe2/{lg}/{}", res.id));
        }
        let body = json!({
            "query": { "status": { "option": "online" }, "type": name },
            "sort": { "price": "asc" }
        });
        let url = format!("{BASE}/api/trade2/search/poe2/{lg}");
        let res: IdOnly = self.request(Policy::Search, self.http.post(url).json(&body)).await?;
        Ok(format!("https://www.pathofexile.com/trade2/search/poe2/{lg}/{}", res.id))
    }
}

#[cfg(test)]
mod market_link_live {
    #[tokio::test]
    #[ignore]
    async fn live_market_link() {
        let dir = std::env::temp_dir().join("exile-lens-test");
        let _ = std::fs::create_dir_all(&dir);
        let c = super::TradeClient::new(dir);
        let league = c.resolve_league("").await;
        for (name, have) in [("Orb of Alchemy", "exalted"), ("Ahn's Citadel", "divine")] {
            println!("{name}: {:?}", c.market_link(&league, name, have).await);
        }
    }
}

/// En ucuz ilanlardan tahmini değer. Fiyatlar exalted'a çevrilir; çok
/// yüksekse divine cinsinden gösterilir. Aşırı ucuz "fiyat sabitleme"
/// ilanlarının etkisini azaltmak için alt uçta ilk 1/5 atlanır.
fn estimate(listings: &[Listing], rates: Option<&Rates>) -> Option<Estimate> {
    let prices: Vec<(f64, &str)> = listings
        .iter()
        .filter_map(|l| l.price.as_ref())
        .map(|p| (p.amount, p.currency.as_str()))
        .collect();
    if prices.is_empty() {
        return None;
    }
    let mut ex: Vec<f64> = match rates {
        Some(r) => prices
            .iter()
            .filter_map(|(a, c)| r.to_exalted(*a, c))
            .collect(),
        None => Vec::new(),
    };
    let unit;
    if ex.len() >= prices.len() / 2 && !ex.is_empty() {
        unit = "exalted";
    } else {
        // Kur yoksa en sık görülen para birimini kullan.
        let common = prices[0].1;
        ex = prices
            .iter()
            .filter(|(_, c)| *c == common)
            .map(|(a, _)| *a)
            .collect();
        unit = common;
    }
    ex.sort_by(f64::total_cmp);
    let skip = ex.len() / 5;
    let slice = &ex[skip.min(ex.len() - 1)..];
    let low = slice[0];
    let take = slice.len().min(10);
    let median = slice[take / 2];
    let mut est = Estimate {
        low,
        median,
        currency: unit.to_string(),
    };
    if unit == "exalted" {
        if let Some(div) = rates.and_then(|r| r.divine_in_exalted()) {
            if est.low >= div {
                est = Estimate {
                    low: est.low / div,
                    median: est.median / div,
                    currency: "divine".into(),
                };
            }
        }
    }
    Some(est)
}

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// ---- trade API cevap tipleri ----

#[derive(Deserialize)]
struct FetchRes {
    result: Vec<Option<FetchEntry>>,
}

#[derive(Deserialize)]
struct FetchEntry {
    id: String,
    listing: FetchListing,
    item: FetchItem,
}

#[derive(Deserialize)]
struct FetchListing {
    indexed: String,
    price: Option<Price>,
    account: Account,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    name: String,
    online: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FetchItem {
    #[serde(default)]
    name: String,
    #[serde(default)]
    type_line: String,
    ilvl: Option<u32>,
    #[serde(default)]
    corrupted: bool,
}

impl From<FetchEntry> for Listing {
    fn from(e: FetchEntry) -> Self {
        let name = if e.item.name.is_empty() {
            e.item.type_line
        } else {
            format!("{} {}", e.item.name, e.item.type_line)
        };
        Listing {
            id: e.id,
            price: e.listing.price,
            seller: e.listing.account.name,
            online: e.listing.account.online.is_some(),
            indexed: e.listing.indexed,
            item_name: name,
            item_level: e.item.ilvl,
            corrupted: e.item.corrupted,
            stock: None,
        }
    }
}

#[derive(Deserialize)]
struct ExchangeRes {
    id: String,
    total: u32,
    result: std::collections::HashMap<String, ExchangeEntry>,
}

#[derive(Deserialize)]
struct ExchangeEntry {
    id: String,
    listing: ExchangeListing,
}

#[derive(Deserialize)]
struct ExchangeListing {
    indexed: String,
    account: Account,
    offers: Vec<Offer>,
}

#[derive(Deserialize)]
struct Offer {
    exchange: OfferSide,
    item: OfferSide,
}

#[derive(Deserialize)]
struct OfferSide {
    currency: String,
    amount: f64,
    stock: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fetch_fixture() {
        let raw = r#"{"result":[{"id":"a","listing":{"method":"psapi","indexed":"2026-12-19T15:32:33Z","price":{"type":"~b/o","amount":3,"currency":"exalted"},"account":{"name":"X#1","online":null}},"item":{"name":"Andvarius","typeLine":"Gold Ring","ilvl":80,"corrupted":false}}]}"#;
        let f: FetchRes = serde_json::from_str(raw).unwrap();
        let l: Listing = f.result.into_iter().flatten().next().unwrap().into();
        assert_eq!(l.price.unwrap().amount, 3.0);
        assert!(!l.online);
        assert_eq!(l.item_name, "Andvarius Gold Ring");
    }

    #[test]
    fn urlencodes_league() {
        assert_eq!(urlencode("Conquerors of Wraeclast"), "Conquerors%20of%20Wraeclast");
    }

    /// Gerçek trade verisiyle eşleştirme testi:
    /// `TRADE_DATA_DIR=<stats.json ve items.json klasörü> cargo test -- --ignored`
    #[test]
    #[ignore]
    fn matches_real_stats() {
        let dir = std::path::PathBuf::from(std::env::var("TRADE_DATA_DIR").unwrap());
        let stats: Envelope<StatGroup> =
            serde_json::from_str(&std::fs::read_to_string(dir.join("stats.json")).unwrap()).unwrap();
        let items: Envelope<ItemGroup> =
            serde_json::from_str(&std::fs::read_to_string(dir.join("items.json")).unwrap()).unwrap();
        let data = TradeData {
            stats: StatIndex::build(stats.result),
            items: ItemIndex::build(items.result),
            statics: StaticIndex::default(),
        };
        let raw = "Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 81\n--------\n{ Implicit Modifier }\n+25(20-30)% to Fire Resistance (implicit)\n--------\n{ Prefix Modifier \"Vivid\" (Tier: 2) — Life }\n+89(85-99) to maximum Life\n{ Suffix Modifier \"of the Lightning\" (Tier: 4) — Lightning }\n+31(31-35)% to Lightning Resistance\n{ Suffix Modifier \"of Ease\" (Tier: 1) }\n12% reduced Attribute Requirements\n{ Prefix Modifier \"Flaring\" (Tier: 1) }\nAdds 5(3-6) to 10(8-12) Physical Damage to Attacks\n";
        let item = crate::item::parse(raw).unwrap();
        let filters = TradeClient::build_filters(&data, &item);
        for f in &filters {
            println!("{:?} {:?} {:?} -> {:?} (enabled {})", f.kind, f.text, f.value, f.id, f.enabled);
        }
        assert!(filters.iter().filter(|f| f.id.is_some()).count() >= 4);
        assert_eq!(data.items.resolve_base("Glowing Ruby Ring of the Fox").as_deref(), Some("Ruby Ring"));
    }

    /// Canlı API testi (ağ gerektirir): `cargo test live_ -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_price_check() {
        let client = TradeClient::new(std::env::temp_dir().join("exile-lens-test"));
        let league = client.resolve_league("").await;
        println!("league: {league}");
        let unique = crate::item::parse("Item Class: Rings\nRarity: Unique\nAndvarius\nGold Ring\n--------\nItem Level: 80\n").unwrap();
        let r = client.price_check(unique, &league, None, true).await.unwrap();
        println!("unique: total={} first={:?} est={:?}", r.total, r.listings.first().map(|l| &l.price), r.estimate);
        assert!(r.total > 0);
        let cur = crate::item::parse("Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 1/20\n").unwrap();
        let r = client.price_check(cur, &league, None, true).await.unwrap();
        println!("divine: mode={} total={} first={:?} est={:?}", r.mode, r.total, r.listings.first().map(|l| &l.price), r.estimate);
        assert_eq!(r.mode, "exchange");
        let rare = crate::item::parse("Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 81\n--------\n{ Prefix Modifier \"Vivid\" (Tier: 2) — Life }\n+89(85-99) to maximum Life\n{ Suffix Modifier \"of the Lightning\" (Tier: 1) — Lightning }\n+38(36-40)% to Lightning Resistance\n").unwrap();
        let r = client.price_check(rare, &league, None, true).await.unwrap();
        println!("rare: total={} first={:?} est={:?} url={}", r.total, r.listings.first().map(|l| &l.price), r.estimate, r.trade_url);
        for f in &r.filters { println!("rare filter: {} enabled={} min={:?}", f.text, f.enabled, f.min); }
    }
}
