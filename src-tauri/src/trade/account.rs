//! Hesabın trade sitesindeki ilanları ("Satıştaki itemlarım").
//!
//! PoE2'de stash'i okuyan bir API olmadığı için tek kaynak trade araması:
//! hesap adına göre arama, fiyat koyulmuş public/Merchant tab'lerdeki
//! itemları tab adı ve konumuyla birlikte döndürür.

use super::{BASE, Policy, Price, TradeClient, urlencode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::{Duration, Instant};

/// Trade araması en fazla 100 sonuç döndürür.
const MAX_LISTINGS: usize = 100;
const CACHE_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountListing {
    pub id: String,
    pub name: String,
    pub type_line: String,
    pub rarity: String,
    pub ilvl: Option<u32>,
    pub icon: String,
    pub w: u32,
    pub h: u32,
    pub stack: Option<u32>,
    pub corrupted: bool,
    pub tab: String,
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub price: Option<Price>,
    /// Fiyatın exalted karşılığı (poe.ninja kuru ile).
    pub price_ex: Option<f64>,
    pub indexed: String,
    pub mods: Vec<ModLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModLine {
    pub kind: &'static str,
    pub text: String,
    /// Mod tier'ı, ör. "P1" (prefix) / "S2" (suffix); bilinmiyorsa yok.
    pub tier: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountListings {
    pub account: String,
    pub league: String,
    pub total: u32,
    pub listings: Vec<AccountListing>,
    pub total_ex: f64,
    pub divine_ex: Option<f64>,
    pub trade_url: String,
    pub fetched_at: u64,
}

#[derive(Default)]
pub struct ListingsCache(tokio::sync::Mutex<Option<(String, Instant, AccountListings)>>);

impl TradeClient {
    pub async fn account_listings(
        &self,
        account: &str,
        league: &str,
        force: bool,
        cache: &ListingsCache,
    ) -> Result<AccountListings, String> {
        let account = account.trim();
        if account.is_empty() {
            return Err("no-account".into());
        }
        let key = format!("{account}\u{1}{league}");
        let mut guard = cache.0.lock().await;
        if !force {
            if let Some((k, at, v)) = guard.as_ref() {
                if *k == key && at.elapsed() < CACHE_TTL {
                    return Ok(v.clone());
                }
            }
        }

        let body = json!({
            "query": {
                "status": { "option": "any" },
                "filters": { "trade_filters": { "filters": { "account": { "input": account } } } }
            },
            "sort": { "indexed": "desc" }
        });
        let url = format!("{BASE}/api/trade2/search/poe2/{}", urlencode(league));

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
            .take(MAX_LISTINGS)
            .collect::<Vec<_>>()
            .chunks(10)
            .map(|chunk| {
                let ids = chunk.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",");
                format!("{BASE}/api/trade2/fetch/{ids}?query={}&realm=poe2", res.id)
            })
            .collect();

        // Fiyat kontrolündeki gibi ikişer ikişer paralel çek; limiter sırayı korur.
        let fetch = |url: &String| self.request::<RawFetch>(Policy::Fetch, self.http.get(url));
        let mut raw = Vec::new();
        for pair in urls.chunks(2) {
            let second = async {
                match pair.get(1) {
                    Some(u) => Some(fetch(u).await),
                    None => None,
                }
            };
            let (a, b) = tokio::join!(fetch(&pair[0]), second);
            raw.extend(a?.result.into_iter().flatten());
            if let Some(b) = b {
                raw.extend(b?.result.into_iter().flatten());
            }
        }

        let rates = self.ninja.rates(&self.http, league).await;
        let listings: Vec<AccountListing> = raw
            .into_iter()
            .map(|e| {
                let mut l = AccountListing::from(e);
                l.price_ex = l.price.as_ref().and_then(|p| {
                    rates.as_ref().and_then(|r| r.to_exalted(p.amount, &p.currency))
                });
                l
            })
            .collect();
        let total_ex = listings.iter().filter_map(|l| l.price_ex).sum();

        let out = AccountListings {
            account: account.to_string(),
            league: league.to_string(),
            total: res.total,
            listings,
            total_ex,
            divine_ex: rates.as_ref().and_then(|r| r.divine_in_exalted()),
            trade_url: format!(
                "https://www.pathofexile.com/trade2/search/poe2/{}/{}",
                urlencode(league),
                res.id
            ),
            fetched_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        *guard = Some((key, Instant::now(), out.clone()));
        Ok(out)
    }
}

// ---- trade fetch cevabı (sadece bu sayfanın ihtiyacı olan alanlar) ----

#[derive(Deserialize)]
struct RawFetch {
    result: Vec<Option<RawEntry>>,
}

#[derive(Deserialize)]
struct RawEntry {
    id: String,
    listing: RawListing,
    item: RawItem,
}

#[derive(Deserialize)]
struct RawListing {
    #[serde(default)]
    indexed: String,
    price: Option<Price>,
    stash: Option<RawStash>,
}

#[derive(Deserialize)]
struct RawStash {
    #[serde(default)]
    name: String,
    x: Option<u32>,
    y: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem {
    #[serde(default)]
    name: String,
    #[serde(default)]
    type_line: String,
    #[serde(default)]
    rarity: String,
    ilvl: Option<u32>,
    #[serde(default)]
    icon: String,
    #[serde(default = "one")]
    w: u32,
    #[serde(default = "one")]
    h: u32,
    stack_size: Option<u32>,
    #[serde(default)]
    corrupted: bool,
    #[serde(default)]
    implicit_mods: Vec<RawMod>,
    #[serde(default)]
    rune_mods: Vec<RawMod>,
    #[serde(default)]
    explicit_mods: Vec<RawMod>,
    #[serde(default)]
    desecrated_mods: Vec<RawMod>,
    #[serde(default)]
    fractured_mods: Vec<RawMod>,
    #[serde(default)]
    enchant_mods: Vec<RawMod>,
}

fn one() -> u32 {
    1
}

/// PoE2 trade fetch modları nesne olarak döndürür (açıklama + mod adı/tier);
/// eski biçim düz metindi. İkisini de kabul et.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawMod {
    Text(String),
    Detailed {
        #[serde(default)]
        description: String,
        #[serde(default)]
        mods: Vec<RawModInfo>,
    },
}

#[derive(Deserialize)]
struct RawModInfo {
    #[serde(default)]
    tier: Option<String>,
}

impl RawMod {
    fn line(&self, kind: &'static str) -> ModLine {
        match self {
            RawMod::Text(t) => ModLine { kind, text: clean_mod(t), tier: None },
            RawMod::Detailed { description, mods } => ModLine {
                kind,
                text: clean_mod(description),
                tier: mods.iter().find_map(|m| m.tier.clone()).filter(|t| !t.is_empty()),
            },
        }
    }
}

/// Trade mod metinlerindeki `[Tag|Görünen]` işaretlerini düz metne çevirir.
fn clean_mod(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find(']') {
            Some(end) => {
                let inner = &after[..end];
                out.push_str(inner.rsplit('|').next().unwrap_or(inner));
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

impl From<RawEntry> for AccountListing {
    fn from(e: RawEntry) -> Self {
        let it = e.item;
        let mut mods = Vec::new();
        let groups: [(&'static str, &Vec<RawMod>); 6] = [
            ("enchant", &it.enchant_mods),
            ("implicit", &it.implicit_mods),
            ("rune", &it.rune_mods),
            ("fractured", &it.fractured_mods),
            ("explicit", &it.explicit_mods),
            ("desecrated", &it.desecrated_mods),
        ];
        for (kind, list) in groups {
            mods.extend(list.iter().map(|m| m.line(kind)));
        }
        let stash = e.listing.stash;
        AccountListing {
            id: e.id,
            name: it.name,
            type_line: it.type_line,
            rarity: it.rarity.to_ascii_lowercase(),
            ilvl: it.ilvl,
            icon: it.icon,
            w: it.w.clamp(1, 4),
            h: it.h.clamp(1, 4),
            stack: it.stack_size,
            corrupted: it.corrupted,
            tab: stash.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
            x: stash.as_ref().and_then(|s| s.x),
            y: stash.as_ref().and_then(|s| s.y),
            price: e.listing.price,
            price_ex: None,
            indexed: e.listing.indexed,
            mods,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{"result":[{"id":"abc","listing":{"method":"psapi","indexed":"2026-12-19T18:00:00Z",
        "stash":{"name":"Satış","x":2,"y":3},"price":{"type":"~b/o","amount":10,"currency":"exalted"},
        "account":{"name":"Someone#0001"}},
        "item":{"realm":"poe2","w":2,"h":2,"icon":"https://web.poecdn.com/x.png","name":"Doom Claw",
        "typeLine":"Stalking Bracers","rarity":"Rare","ilvl":71,"identified":true,
        "implicitMods":["+10 to [Dexterity|Dexterity]"],
        "explicitMods":[{"description":"+42 to maximum [Life|Life]","domain":"explicit",
            "mods":[{"name":"Hale","tier":"P3","level":30,"magnitudes":[{"min":"40","max":"49"}]}]},
          "[Resistances|+20% to Fire Resistance]"]}}, null]}"#;

    #[test]
    fn parses_account_listing() {
        let raw: RawFetch = serde_json::from_str(FIXTURE).unwrap();
        let l: Vec<AccountListing> = raw.result.into_iter().flatten().map(Into::into).collect();
        assert_eq!(l.len(), 1);
        let a = &l[0];
        assert_eq!((a.tab.as_str(), a.x, a.y, a.w, a.h), ("Satış", Some(2), Some(3), 2, 2));
        assert_eq!(a.rarity, "rare");
        assert_eq!(a.price.as_ref().unwrap().amount, 10.0);
        let texts: Vec<&str> = a.mods.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            ["+10 to Dexterity", "+42 to maximum Life", "+20% to Fire Resistance"]
        );
        assert_eq!(a.mods[0].kind, "implicit");
        assert_eq!(a.mods[1].tier.as_deref(), Some("P3"));
        assert_eq!(a.mods[2].tier, None);
    }

    /// EL_ACCOUNT="Isim#1234" cargo test live_account -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_account_listings() {
        let account = std::env::var("EL_ACCOUNT").expect("EL_ACCOUNT gerekli");
        let client = TradeClient::new(std::env::temp_dir().join("exile-lens-test"));
        let league = client.resolve_league("").await;
        let cache = ListingsCache::default();
        let r = client.account_listings(&account, &league, true, &cache).await.unwrap();
        println!("{} · toplam {} · çekilen {} · {:.1} ex · div={:?}", r.league, r.total, r.listings.len(), r.total_ex, r.divine_ex);
        for l in r.listings.iter().take(5) {
            println!("  [{}] {},{} {}x{} {} {} → {:?} ({:?} ex) mods={}", l.tab, l.x.unwrap_or(0), l.y.unwrap_or(0), l.w, l.h, l.name, l.type_line, l.price.as_ref().map(|p| (p.amount, &p.currency)), l.price_ex, l.mods.len());
        }
        assert_eq!(r.listings.len() as u32, r.total.min(100));
    }

    #[test]
    fn cleans_mod_markup() {
        assert_eq!(clean_mod("no tags"), "no tags");
        assert_eq!(clean_mod("[Life]"), "Life");
        assert_eq!(clean_mod("broken [tag"), "broken [tag");
    }
}
