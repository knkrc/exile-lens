//! GGG trade API istek sınırlayıcısı.
//!
//! Her cevapta gelen `X-Rate-Limit-Rules`, `X-Rate-Limit-<rule>` ve
//! `X-Rate-Limit-<rule>-State` başlıklarından kuralları öğrenir ve kendi
//! kayan pencerelerini buna göre tutar. Beklenmesi gereken süre kısa ise
//! bekler, uzunsa isteği hiç göndermeden `rate-limited:<sn>` hatası döner.
//! Böylece hesabın/IP'nin cezalandırılması önlenir.

use reqwest::header::HeaderMap;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Bu süreden uzun bekleme gerekiyorsa istek reddedilir.
const MAX_WAIT: Duration = Duration::from_millis(1500);
/// Sunucu saatine göre küçük güvenlik payı.
const SLACK: Duration = Duration::from_millis(400);

/// Her kural kendi isabet geçmişini tutar. Tek ortak geçmiş kullanılırsa
/// sunucunun uzun pencerede (ör. 6 saat) bildirdiği isabetler kısa pencereli
/// kuralları da dolu gösterir ve istek gereksiz yere reddedilir.
#[derive(Debug, Clone)]
struct Rule {
    max: u32,
    window: Duration,
    hits: VecDeque<Instant>,
}

impl Rule {
    fn new(max: u32, window: Duration) -> Self {
        Self { max, window, hits: VecDeque::new() }
    }

    fn prune(&mut self, now: Instant) {
        let window = self.window + SLACK;
        while let Some(&t) = self.hits.front() {
            if t + window <= now {
                self.hits.pop_front();
            } else {
                break;
            }
        }
    }

    fn wait(&mut self, now: Instant) -> Duration {
        self.prune(now);
        let len = self.hits.len();
        if len < self.max as usize {
            return Duration::ZERO;
        }
        // En eski isteğin pencereden çıkmasını bekle.
        let oldest = self.hits[len - self.max as usize];
        (oldest + self.window + SLACK).saturating_duration_since(now)
    }
}

#[derive(Debug)]
pub struct Limiter {
    rules: Vec<Rule>,
    blocked_until: Option<Instant>,
}

impl Limiter {
    /// Kurallar bilinmeden önce kullanılan temkinli varsayılan.
    pub fn new(max: u32, window_secs: u64) -> Self {
        Self {
            rules: vec![Rule::new(max, Duration::from_secs(window_secs))],
            blocked_until: None,
        }
    }

    /// İstek gönderilebilmesi için gereken bekleme süresi.
    pub fn wait_time(&mut self) -> Duration {
        let now = Instant::now();
        if let Some(until) = self.blocked_until {
            if until > now {
                return until - now;
            }
            self.blocked_until = None;
        }
        self.rules.iter_mut().map(|r| r.wait(now)).max().unwrap_or_default()
    }

    /// İzin varsa isteği kaydeder; yoksa beklenmesi gereken süreyi döner.
    pub fn acquire(&mut self) -> Result<Duration, Duration> {
        let wait = self.wait_time();
        if wait > MAX_WAIT {
            return Err(wait);
        }
        let at = Instant::now() + wait;
        for r in &mut self.rules {
            r.hits.push_back(at);
        }
        Ok(wait)
    }

    /// Cevap başlıklarından kuralları ve mevcut durumu günceller.
    pub fn update(&mut self, headers: &HeaderMap) {
        let Some(rules) = headers
            .get("x-rate-limit-rules")
            .and_then(|v| v.to_str().ok())
        else {
            return;
        };
        let now = Instant::now();
        let mut new_rules = Vec::new();
        let mut max_penalty = Duration::ZERO;
        for rule in rules.split(',').map(str::trim).filter(|r| !r.is_empty()) {
            let key = format!("x-rate-limit-{}", rule.to_ascii_lowercase());
            let limits = header_str(headers, &key);
            let state = header_str(headers, &format!("{key}-state"));
            let parsed_limits = parse_triplets(&limits);
            let parsed_state = parse_triplets(&state);
            for (i, (max, window, _penalty)) in parsed_limits.iter().enumerate() {
                let window_d = Duration::from_secs(*window as u64);
                // Aynı pencereli kural varsa geçmişini koru; yoksa kendi
                // isteklerimizden bu pencereye düşenlerle başlat.
                let mut r = match self.rules.iter().find(|r| r.window == window_d) {
                    Some(old) => Rule { max: *max, ..old.clone() },
                    None => {
                        let mut r = Rule::new(*max, window_d);
                        if let Some(src) = self.rules.iter().max_by_key(|r| r.hits.len()) {
                            r.hits = src
                                .hits
                                .iter()
                                .copied()
                                .filter(|t| now.saturating_duration_since(*t) < window_d)
                                .collect();
                        }
                        r
                    }
                };
                if let Some((hits, _, active)) = parsed_state.get(i) {
                    if *active > 0 {
                        max_penalty = max_penalty.max(Duration::from_secs(*active as u64));
                    }
                    // Sunucu bizden fazla istek saydıysa (ör. başka bir araç),
                    // sadece bu kuralın geçmişini o sayıya tamamla.
                    r.prune(now);
                    for _ in (r.hits.len() as u32)..*hits {
                        r.hits.push_back(now);
                    }
                }
                new_rules.push(r);
            }
        }
        if !new_rules.is_empty() {
            self.rules = new_rules;
        }
        if max_penalty > Duration::ZERO {
            self.blocked_until = Some(now + max_penalty);
        }
    }

    /// 429 cevabında çağrılır.
    pub fn penalize(&mut self, retry_after_secs: u64) {
        self.blocked_until = Some(Instant::now() + Duration::from_secs(retry_after_secs.max(5)));
    }
}

fn header_str(headers: &HeaderMap, key: &str) -> String {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

/// "5:10:60,15:60:300" -> [(5,10,60),(15,60,300)]
fn parse_triplets(s: &str) -> Vec<(u32, u32, u32)> {
    s.split(',')
        .filter_map(|part| {
            let mut it = part.trim().split(':').map(|x| x.parse::<u32>().ok());
            Some((it.next()??, it.next()??, it.next()??))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn learns_rules_from_headers() {
        let mut l = Limiter::new(1, 5);
        let mut h = HeaderMap::new();
        h.insert("x-rate-limit-rules", HeaderValue::from_static("Ip"));
        h.insert("x-rate-limit-ip", HeaderValue::from_static("5:10:60,15:60:300"));
        h.insert("x-rate-limit-ip-state", HeaderValue::from_static("1:10:0,1:60:0"));
        l.update(&h);
        assert_eq!(l.rules.len(), 2);
        // 1 isabet zaten sayıldı, 4 tane daha anında gönderilebilir.
        for _ in 0..4 {
            assert_eq!(l.acquire().unwrap(), Duration::ZERO);
        }
        assert!(l.acquire().is_err());
    }

    #[test]
    fn long_window_hits_do_not_block_short_rules() {
        // Gerçek trade cevabı: 6 saatlik pencerede 40 isabet var ama son
        // 10 saniyede sadece 1. Kısa kurallar dolu sayılmamalı.
        let mut l = Limiter::new(3, 10);
        let mut h = HeaderMap::new();
        h.insert("x-rate-limit-rules", HeaderValue::from_static("Ip"));
        h.insert(
            "x-rate-limit-ip",
            HeaderValue::from_static("5:10:60,15:60:300,30:300:1800,600:21600:3600"),
        );
        h.insert(
            "x-rate-limit-ip-state",
            HeaderValue::from_static("1:10:0,1:60:0,1:300:0,40:21600:0"),
        );
        l.update(&h);
        for _ in 0..4 {
            assert_eq!(l.acquire().unwrap(), Duration::ZERO);
        }
        assert!(l.acquire().is_err());
    }

    #[test]
    fn respects_active_penalty() {
        let mut l = Limiter::new(5, 10);
        let mut h = HeaderMap::new();
        h.insert("x-rate-limit-rules", HeaderValue::from_static("Ip"));
        h.insert("x-rate-limit-ip", HeaderValue::from_static("5:10:60"));
        h.insert("x-rate-limit-ip-state", HeaderValue::from_static("6:10:60"));
        l.update(&h);
        assert!(l.acquire().is_err());
    }
}
