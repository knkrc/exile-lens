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

#[derive(Debug, Clone, Copy)]
struct Rule {
    max: u32,
    window: Duration,
}

#[derive(Debug)]
pub struct Limiter {
    rules: Vec<Rule>,
    history: VecDeque<Instant>,
    blocked_until: Option<Instant>,
}

impl Limiter {
    /// Kurallar bilinmeden önce kullanılan temkinli varsayılan.
    pub fn new(max: u32, window_secs: u64) -> Self {
        Self {
            rules: vec![Rule {
                max,
                window: Duration::from_secs(window_secs),
            }],
            history: VecDeque::new(),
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
        let longest = self
            .rules
            .iter()
            .map(|r| r.window)
            .max()
            .unwrap_or_default();
        while let Some(&t) = self.history.front() {
            if now.duration_since(t) > longest + SLACK {
                self.history.pop_front();
            } else {
                break;
            }
        }
        let mut wait = Duration::ZERO;
        for rule in &self.rules {
            let window = rule.window + SLACK;
            let in_window: Vec<&Instant> = self
                .history
                .iter()
                .filter(|t| now.duration_since(**t) < window)
                .collect();
            if in_window.len() as u32 >= rule.max {
                // En eski isteğin pencereden çıkmasını bekle.
                let idx = in_window.len() - rule.max as usize;
                let oldest = *in_window[idx];
                let w = (oldest + window).saturating_duration_since(now);
                wait = wait.max(w);
            }
        }
        wait
    }

    /// İzin varsa isteği kaydeder; yoksa beklenmesi gereken süreyi döner.
    pub fn acquire(&mut self) -> Result<Duration, Duration> {
        let wait = self.wait_time();
        if wait > MAX_WAIT {
            return Err(wait);
        }
        self.history.push_back(Instant::now() + wait);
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
        let mut new_rules = Vec::new();
        let mut max_penalty = Duration::ZERO;
        for rule in rules.split(',').map(str::trim).filter(|r| !r.is_empty()) {
            let key = format!("x-rate-limit-{}", rule.to_ascii_lowercase());
            let limits = header_str(headers, &key);
            let state = header_str(headers, &format!("{key}-state"));
            let parsed_limits = parse_triplets(&limits);
            let parsed_state = parse_triplets(&state);
            for (i, (max, window, _penalty)) in parsed_limits.iter().enumerate() {
                new_rules.push(Rule {
                    max: *max,
                    window: Duration::from_secs(*window as u64),
                });
                if let Some((hits, _, active)) = parsed_state.get(i) {
                    if *active > 0 {
                        max_penalty = max_penalty.max(Duration::from_secs(*active as u64));
                    }
                    // Sunucu bizden fazla istek saydıysa (ör. başka bir araç),
                    // geçmişi o sayıya tamamla.
                    let window_d = Duration::from_secs(*window as u64);
                    let now = Instant::now();
                    let ours = self
                        .history
                        .iter()
                        .filter(|t| now.duration_since(**t) < window_d)
                        .count() as u32;
                    for _ in ours..*hits {
                        self.history.push_back(now);
                    }
                }
            }
        }
        if !new_rules.is_empty() {
            self.rules = new_rules;
        }
        if max_penalty > Duration::ZERO {
            self.blocked_until = Some(Instant::now() + max_penalty);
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
