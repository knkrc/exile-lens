//! poe.ninja PoE2 currency kurları. Fiyatları ortak bir birime (exalted)
//! çevirmek için kullanılır. 15 dakika önbelleklenir.

use serde::Deserialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Deserialize)]
struct Overview {
    lines: Vec<Line>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    /// Divine Orb cinsinden değer
    primary_value: f64,
}

#[derive(Clone, Default)]
pub struct Rates {
    /// currency id -> divine cinsinden değer
    divine_value: HashMap<String, f64>,
}

impl Rates {
    /// `amount` adet `currency`'yi exalted'a çevirir.
    pub fn to_exalted(&self, amount: f64, currency: &str) -> Option<f64> {
        let ex = *self.divine_value.get("exalted")?;
        if currency == "exalted" {
            return Some(amount);
        }
        let v = if currency == "divine" {
            1.0
        } else {
            *self.divine_value.get(currency)?
        };
        (ex > 0.0).then(|| amount * v / ex)
    }

    /// 1 divine kaç exalted
    pub fn divine_in_exalted(&self) -> Option<f64> {
        self.to_exalted(1.0, "divine")
    }
}

#[derive(Default)]
pub struct Ninja {
    cache: Mutex<Option<(String, Instant, Rates)>>,
}

impl Ninja {
    pub async fn rates(&self, http: &reqwest::Client, league: &str) -> Option<Rates> {
        let mut guard = self.cache.lock().await;
        if let Some((l, at, r)) = guard.as_ref() {
            if l == league && at.elapsed() < TTL {
                return Some(r.clone());
            }
        }
        let res = http
            .get(format!(
                "https://poe.ninja/poe2/api/economy/exchange/current/overview?league={}&type=Currency",
                crate::trade::urlencode(league)
            ))
            .send()
            .await
            .ok()?;
        let ov: Overview = res.error_for_status().ok()?.json().await.ok()?;
        let rates = Rates {
            divine_value: ov
                .lines
                .into_iter()
                .map(|l| (l.id, l.primary_value))
                .collect(),
        };
        *guard = Some((league.to_string(), Instant::now(), rates.clone()));
        Some(rates)
    }
}
