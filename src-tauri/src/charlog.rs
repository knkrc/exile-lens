//! Karakter istatistikleri: Client.txt'nin tamamından level atlamaları,
//! ölümleri, zone'larda geçen süreyi ve map koşularını çıkarır.
//!
//! Log hangi karakterin seçildiğini yazmaz; sadece level atlama ve ölüm
//! satırları karakter adını verir. İki adlı olay arasında karakter
//! değişmişse, aradaki zone girişleri level'i en yakın olan karaktere
//! atanır (bkz. [`attribute`]).
//!
//! Zaman damgaları yerel saattir ve "UTC'ymiş gibi" saniyeye çevrilir;
//! arayüz bunları `timeZone: "UTC"` ile biçimlendirerek duvar saatini gösterir.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Odak kaybı bu süreyi aşarsa fazlası oyun süresine sayılmaz.
const UNFOCUS_GRACE: i64 = 5 * 60;
/// Bir map ekranında listelenecek en fazla koşu.
const MAX_MAP_RUNS: usize = 300;
/// Act'e sayılan ama zone listesinde yer almayan giriş (hideout).
const NO_ZONE: usize = usize::MAX;

#[derive(Debug, Clone, PartialEq)]
enum Ev {
    /// Oyun açıldı (yeni log oturumu); `end` önceki oturumun son satırı.
    Session { end: i64 },
    Area { ts: i64, id: String, level: u32, seed: u64 },
    Scene { name: String },
    Level { ts: i64, name: String, class: Option<String>, level: u32 },
    Death { ts: i64, name: String },
    Afk { ts: i64, on: bool },
    Focus { ts: i64, on: bool },
}

#[derive(Default)]
struct Parsed {
    events: Vec<Ev>,
    last_ts: i64,
}

/// "2026/12/20 01:24:32" -> saniye (yerel duvar saati, UTC gibi).
fn parse_ts(b: &[u8]) -> Option<i64> {
    if b.len() < 19 || b[4] != b'/' || b[7] != b'/' || b[10] != b' ' || b[13] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| -> Option<i64> {
        let mut v = 0i64;
        for &c in &b[r] {
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        Some(v)
    };
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    // Howard Hinnant'ın days_from_civil algoritması
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss)
}

impl Parsed {
    fn line(&mut self, raw: &[u8]) {
        let line = match std::str::from_utf8(raw) {
            Ok(s) => s.trim_end(),
            Err(_) => return,
        };
        if line.contains("LOG FILE OPENING") {
            self.events.push(Ev::Session { end: self.last_ts });
            return;
        }
        let Some(ts) = parse_ts(line.as_bytes()) else { return };
        self.last_ts = ts;
        // "… [INFO Client 1234] <mesaj>"
        let Some(open) = line[19..].find('[').map(|i| i + 19) else { return };
        let Some(close) = line[open..].find("] ").map(|i| i + open) else { return };
        let msg = &line[close + 2..];

        if let Some(rest) = msg.strip_prefix("Generating level ") {
            // 54 area "G5_1" with seed 3808757069
            let mut it = rest.splitn(2, " area \"");
            let level = it.next().and_then(|s| s.parse().ok());
            let tail = it.next().unwrap_or("");
            if let (Some(level), Some(q)) = (level, tail.find('"')) {
                let seed = tail[q..]
                    .rsplit(' ')
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                self.events.push(Ev::Area { ts, id: tail[..q].to_string(), level, seed });
            }
        } else if let Some(rest) = msg.strip_prefix("[SCENE] Set Source [") {
            let name = rest.trim_end_matches(']');
            if !(name.starts_with('(') || name.starts_with("Act ") || name == "Atlas") {
                self.events.push(Ev::Scene { name: name.to_string() });
            }
        } else if let Some(m) = msg.strip_prefix(": ") {
            self.message(ts, m);
        } else if msg == "[WINDOW] Lost focus" {
            self.events.push(Ev::Focus { ts, on: false });
        } else if msg == "[WINDOW] Gained focus" {
            self.events.push(Ev::Focus { ts, on: true });
        }
    }

    fn message(&mut self, ts: i64, m: &str) {
        if let Some(name) = m
            .strip_suffix(" has been slain.")
            .or_else(|| m.strip_suffix(" has committed suicide."))
        {
            if !name.contains(' ') {
                self.events.push(Ev::Death { ts, name: name.to_string() });
            }
        } else if m.starts_with("AFK mode is now ON") {
            self.events.push(Ev::Afk { ts, on: true });
        } else if m.starts_with("AFK mode is now OFF") {
            self.events.push(Ev::Afk { ts, on: false });
        } else if let Some((head, lvl)) = m.rsplit_once(" is now level ") {
            // Name (Class) is now level 63
            if let (Some((name, class)), Ok(level)) = (split_name_class(head), lvl.parse()) {
                self.events.push(Ev::Level { ts, name, class: Some(class), level });
            }
        } else if let Some(head) = m.strip_suffix(". seviyede") {
            // Türkçe istemci: "Name (Sınıf) artık 63. seviyede"
            if let Some((who, lvl)) = head.rsplit_once(" artık ") {
                if let (Some((name, _)), Ok(level)) = (split_name_class(who), lvl.parse()) {
                    self.events.push(Ev::Level { ts, name, class: None, level });
                }
            }
        }
    }
}

fn split_name_class(s: &str) -> Option<(String, String)> {
    let (name, class) = s.strip_suffix(')')?.split_once(" (")?;
    (!name.is_empty() && !name.contains(' ')).then(|| (name.to_string(), class.to_string()))
}

// ---------------------------------------------------------------------------
// Bölge sınıflandırması

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    World,
    Town,
    Hideout,
    Trial,
    Map,
}

fn kind_of(id: &str) -> Kind {
    let l = id.to_ascii_lowercase();
    if l.starts_with("hideout") || l == "playeratlashideout" {
        Kind::Hideout
    } else if l.ends_with("_town") || l == "g_endgame_town" {
        Kind::Town
    } else if l.starts_with("sanctum_")
        || matches!(id, "G2_13" | "G3_10" | "G3_10_Airlock" | "G4_4_3")
    {
        Kind::Trial
    } else if id.starts_with("Map") {
        Kind::Map
    } else {
        Kind::World
    }
}

/// Campaign act anahtarı: "1".."6" ya da interlude için "I1".."I3".
fn act_of(id: &str) -> Option<String> {
    let b = id.as_bytes();
    let digit_after = |p: usize| b.get(p).filter(|c| c.is_ascii_digit()).map(|c| (*c - b'0') as u32);
    if id.starts_with('G') && b.get(2) == Some(&b'_') {
        return digit_after(1).map(|n| n.to_string());
    }
    if id.starts_with("C_G") && b.get(4) == Some(&b'_') {
        return digit_after(3).map(|n| n.to_string());
    }
    if id.starts_with('P') && b.get(2) == Some(&b'_') {
        return digit_after(1).map(|n| format!("I{n}"));
    }
    None
}

fn is_endgame_entry(id: &str) -> bool {
    id == "G_Endgame_Town" || id.starts_with("Map")
}

// ---------------------------------------------------------------------------
// Karakter ataması

/// Her `Area` olayına karakter adı atar (olay indeksi -> ad).
/// `skip`: karakter sayılmayacak adlar (partideki diğer oyuncular).
fn attribute(events: &[Ev], skip: &HashSet<String>) -> HashMap<usize, String> {
    // Adlı olaylar: (olay indeksi, ad)
    let known: HashSet<&str> = events
        .iter()
        .filter_map(|e| match e {
            Ev::Level { name, .. } if !skip.contains(name) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let anchors: Vec<(usize, &str)> = events
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Ev::Level { name, .. } if known.contains(name.as_str()) => Some((i, name.as_str())),
            Ev::Death { name, .. } if known.contains(name.as_str()) => Some((i, name.as_str())),
            _ => None,
        })
        .collect();
    let mut out = HashMap::new();
    if anchors.is_empty() {
        return out;
    }

    // Belirli bir anda karakterin level'i
    let mut history: HashMap<&str, Vec<(usize, u32)>> = HashMap::new();
    for (i, e) in events.iter().enumerate() {
        if let Ev::Level { name, level, .. } = e {
            history.entry(name.as_str()).or_default().push((i, *level));
        }
    }
    let level_at = |name: &str, idx: usize| -> i64 {
        let h = &history[name];
        match h.iter().rev().find(|(i, _)| *i <= idx) {
            Some((_, l)) => *l as i64,
            None => h[0].1 as i64 - 1,
        }
    };
    let areas_between = |a: usize, b: usize| -> Vec<usize> {
        (a..b).filter(|&i| matches!(events[i], Ev::Area { .. })).collect()
    };

    // İlk adlı olaydan öncekiler ilk karaktere
    for i in areas_between(0, anchors[0].0) {
        out.insert(i, anchors[0].1.to_string());
    }
    for w in anchors.windows(2) {
        let ((ia, na), (ib, nb)) = (w[0], w[1]);
        let gap = areas_between(ia, ib);
        if na == nb {
            for i in gap {
                out.insert(i, na.to_string());
            }
            continue;
        }
        // Karakter değişti: aradaki girişleri tek bir noktadan bölerek,
        // zone level'ları ile karakter level'ları arasındaki farkı en aza indir.
        let (la, lb) = (level_at(na, ia), level_at(nb, ib));
        let cost = |i: usize, l: i64| -> i64 {
            match &events[i] {
                Ev::Area { id, level, .. } if kind_of(id) != Kind::Hideout => (*level as i64 - l).abs(),
                _ => 0,
            }
        };
        // k = B'ye geçen ilk giriş (0..=len)
        let mut best = (i64::MAX, gap.len());
        let total_b: i64 = gap.iter().map(|&i| cost(i, lb)).sum();
        let (mut acc_a, mut acc_b) = (0i64, total_b);
        for k in 0..=gap.len() {
            // Oyun yeniden açıldıysa bölmeyi oraya çekmek için küçük bonus
            let session_bonus = if k < gap.len() {
                let from = if k == 0 { ia } else { gap[k - 1] };
                if events[from..gap[k]].iter().any(|e| matches!(e, Ev::Session { .. })) { 3 } else { 0 }
            } else {
                0
            };
            let c = acc_a + acc_b - session_bonus;
            if c < best.0 {
                best = (c, k);
            }
            if k < gap.len() {
                acc_a += cost(gap[k], la);
                acc_b -= cost(gap[k], lb);
            }
        }
        for (j, &i) in gap.iter().enumerate() {
            out.insert(i, if j < best.1 { na } else { nb }.to_string());
        }
    }
    let (il, nl) = *anchors.last().unwrap();
    for i in areas_between(il, events.len()) {
        out.insert(i, nl.to_string());
    }
    out
}

// ---------------------------------------------------------------------------
// Arayüze giden veri

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub world: i64,
    pub town: i64,
    pub hideout: i64,
    pub trial: i64,
}

impl Split {
    fn add(&mut self, k: Kind, secs: i64) {
        match k {
            Kind::World | Kind::Map => self.world += secs,
            Kind::Town => self.town += secs,
            Kind::Hideout => self.hideout += secs,
            Kind::Trial => self.trial += secs,
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ZoneStat {
    pub id: String,
    pub name: String,
    pub secs: i64,
    pub deaths: u32,
    pub visits: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ActStat {
    pub act: String,
    pub time: Split,
    pub deaths: u32,
    pub start_level: Option<u32>,
    pub end_level: Option<u32>,
    pub zones: Vec<ZoneStat>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LevelUp {
    pub level: u32,
    pub at: i64,
    /// Karakterin o ana kadarki aktif oyun süresi (sn)
    pub play: i64,
    pub area: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MapRun {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub started: i64,
    pub secs: i64,
    pub deaths: u32,
    pub char_level: u32,
    pub levels_gained: u32,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Endgame {
    pub maps: i64,
    pub hideout: i64,
    pub town: i64,
    pub other: i64,
    pub map_count: u32,
    pub map_deaths: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Character {
    pub name: String,
    pub class: String,
    pub level: u32,
    pub deaths: u32,
    pub first_seen: i64,
    pub last_seen: i64,
    pub play: i64,
    /// Şu an oynanan karakter mi (son zone girişi bu karaktere ait)
    pub active: bool,
    pub campaign: Split,
    /// Campaign bitti mi (endgame'e girildi mi) ve ne kadar oyun süresinde
    pub campaign_done: Option<i64>,
    pub acts: Vec<ActStat>,
    pub levels: Vec<LevelUp>,
    pub endgame: Endgame,
    pub maps: Vec<MapRun>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CharStats {
    pub log_path: Option<String>,
    /// Log'daki son satırın zamanı (yerel duvar saati, sn)
    pub log_end: i64,
    pub characters: Vec<Character>,
}

struct Acc {
    c: Character,
    ended_campaign: bool,
    cur_act: Option<String>,
    acts: Vec<ActStat>,
    act_pos: HashMap<String, usize>,
    zone_pos: HashMap<(usize, String), usize>,
    runs: Vec<MapRun>,
    run_pos: HashMap<(String, u64), usize>,
}

impl Acc {
    fn new(name: &str) -> Self {
        Acc {
            c: Character {
                name: name.to_string(),
                class: String::new(),
                level: 0,
                deaths: 0,
                first_seen: i64::MAX,
                last_seen: 0,
                play: 0,
                active: false,
                campaign: Split::default(),
                campaign_done: None,
                acts: vec![],
                levels: vec![],
                endgame: Endgame::default(),
                maps: vec![],
            },
            ended_campaign: false,
            cur_act: None,
            acts: vec![],
            act_pos: HashMap::new(),
            zone_pos: HashMap::new(),
            runs: vec![],
            run_pos: HashMap::new(),
        }
    }

    fn act_idx(&mut self, act: &str) -> usize {
        if let Some(&i) = self.act_pos.get(act) {
            return i;
        }
        self.acts.push(ActStat {
            act: act.to_string(),
            time: Split::default(),
            deaths: 0,
            start_level: (self.c.level > 0).then_some(self.c.level),
            end_level: None,
            zones: vec![],
        });
        self.act_pos.insert(act.to_string(), self.acts.len() - 1);
        self.acts.len() - 1
    }

    fn zone_idx(&mut self, act: usize, id: &str) -> usize {
        let key = (act, id.to_string());
        if let Some(&i) = self.zone_pos.get(&key) {
            return i;
        }
        let zones = &mut self.acts[act].zones;
        zones.push(ZoneStat { id: id.to_string(), name: id.to_string(), secs: 0, deaths: 0, visits: 0 });
        self.zone_pos.insert(key, zones.len() - 1);
        zones.len() - 1
    }
}

/// Açık bir zone girişi (süre sayacı).
struct Seg {
    who: String,
    id: String,
    kind: Kind,
    start: i64,
    lost: i64,
    afk_since: Option<i64>,
    unfocus_since: Option<i64>,
    /// Bu girişin act/zone konumu (campaign'deyse)
    slot: Option<(usize, usize)>,
    run: Option<usize>,
}

impl Seg {
    fn played(&self, now: i64) -> i64 {
        let mut lost = self.lost;
        if let Some(s) = self.afk_since {
            lost += now - s;
        }
        if let Some(s) = self.unfocus_since {
            lost += (now - s - UNFOCUS_GRACE).max(0);
        }
        (now - self.start - lost).max(0)
    }
}

fn build(p: &Parsed, log_path: Option<String>) -> CharStats {
    // Partideki başka bir oyuncunun level atlaması da log'a düşer. Böyle bir
    // adın bir iki level'ı ve neredeyse hiç oyun süresi olur; onu eleyip
    // atamayı bir kez daha yap.
    let first = build_with(p, log_path.clone(), &HashSet::new());
    let ghosts: HashSet<String> = first
        .characters
        .iter()
        .filter(|c| c.levels.len() <= 2 && c.play < 10 * 60)
        .map(|c| c.name.clone())
        .collect();
    if ghosts.is_empty() {
        return first;
    }
    let mut out = build_with(p, log_path, &ghosts);
    out.characters.retain(|c| !ghosts.contains(&c.name));
    out
}

fn build_with(p: &Parsed, log_path: Option<String>, skip: &HashSet<String>) -> CharStats {
    let ev = &p.events;
    let owner = attribute(ev, skip);
    let mut chars: HashMap<String, Acc> = HashMap::new();
    let mut order: Vec<String> = vec![];
    let mut seg: Option<Seg> = None;
    let mut pending_name: Option<(String, Option<(usize, usize)>, Option<usize>)> = None;

    fn close(chars: &mut HashMap<String, Acc>, seg: Option<Seg>, now: i64) {
        let Some(s) = seg else { return };
        let secs = s.played(now);
        let Some(a) = chars.get_mut(&s.who) else { return };
        a.c.play += secs;
        a.c.last_seen = a.c.last_seen.max(now);
        if let Some((ai, zi)) = s.slot {
            a.acts[ai].time.add(s.kind, secs);
            if zi != NO_ZONE {
                a.acts[ai].zones[zi].secs += secs;
            }
            a.c.campaign.add(s.kind, secs);
        } else {
            match s.kind {
                Kind::Map => a.c.endgame.maps += secs,
                Kind::Hideout => a.c.endgame.hideout += secs,
                Kind::Town => a.c.endgame.town += secs,
                _ => a.c.endgame.other += secs,
            }
        }
        if let Some(r) = s.run {
            a.runs[r].secs += secs;
        }
    }

    let get = |chars: &mut HashMap<String, Acc>, order: &mut Vec<String>, name: &str| {
        if !chars.contains_key(name) {
            chars.insert(name.to_string(), Acc::new(name));
            order.push(name.to_string());
        }
    };

    for (i, e) in ev.iter().enumerate() {
        match e {
            Ev::Session { end } => {
                close(&mut chars, seg.take(), *end);
            }
            Ev::Area { ts, id, level, seed } => {
                close(&mut chars, seg.take(), *ts);
                pending_name = None;
                let Some(who) = owner.get(&i) else { continue };
                get(&mut chars, &mut order, who);
                let a = chars.get_mut(who).unwrap();
                a.c.first_seen = a.c.first_seen.min(*ts);
                a.c.last_seen = a.c.last_seen.max(*ts);
                let kind = kind_of(id);
                if !a.ended_campaign && is_endgame_entry(id) {
                    a.ended_campaign = true;
                    a.c.campaign_done = Some(a.c.play);
                    if let Some(act) = a.cur_act.clone() {
                        let ai = a.act_idx(&act);
                        a.acts[ai].end_level = Some(a.c.level);
                    }
                }
                let mut slot = None;
                let mut run = None;
                if !a.ended_campaign {
                    if let Some(act) = act_of(id) {
                        if a.cur_act.as_deref() != Some(act.as_str()) {
                            if let Some(prev) = a.cur_act.clone() {
                                let pi = a.act_idx(&prev);
                                a.acts[pi].end_level = Some(a.c.level);
                            }
                            a.cur_act = Some(act);
                        }
                    }
                    if let Some(act) = a.cur_act.clone() {
                        let ai = a.act_idx(&act);
                        // Hideout süresi act'e yazılır ama zone listesine girmez
                        slot = Some(if kind == Kind::Hideout {
                            (ai, NO_ZONE)
                        } else {
                            let zi = a.zone_idx(ai, id);
                            a.acts[ai].zones[zi].visits += 1;
                            (ai, zi)
                        });
                    }
                } else if kind == Kind::Map {
                    let key = (id.clone(), *seed);
                    let r = match a.run_pos.get(&key) {
                        Some(&r) => r,
                        None => {
                            a.c.endgame.map_count += 1;
                            a.runs.push(MapRun {
                                id: id.clone(),
                                name: id.clone(),
                                level: *level,
                                started: *ts,
                                secs: 0,
                                deaths: 0,
                                char_level: a.c.level,
                                levels_gained: 0,
                            });
                            a.run_pos.insert(key, a.runs.len() - 1);
                            a.runs.len() - 1
                        }
                    };
                    run = Some(r);
                }
                let zone_slot = slot.filter(|(_, z)| *z != NO_ZONE);
                pending_name = Some((who.clone(), zone_slot, run));
                seg = Some(Seg {
                    who: who.clone(),
                    id: id.clone(),
                    kind,
                    start: *ts,
                    lost: 0,
                    afk_since: None,
                    unfocus_since: None,
                    slot,
                    run,
                });
            }
            Ev::Scene { name } => {
                if let Some((who, zone, run)) = pending_name.take() {
                    if let Some(a) = chars.get_mut(&who) {
                        if let Some((ai, zi)) = zone {
                            a.acts[ai].zones[zi].name = name.clone();
                        }
                        if let Some(r) = run {
                            a.runs[r].name = name.clone();
                        }
                    }
                }
            }
            Ev::Level { ts, name, class, level } => {
                get(&mut chars, &mut order, name);
                let play_now = seg.as_ref().filter(|s| &s.who == name).map(|s| s.played(*ts)).unwrap_or(0);
                let area = seg.as_ref().filter(|s| &s.who == name).map(|s| s.id.clone());
                let run = seg.as_ref().filter(|s| &s.who == name).and_then(|s| s.run);
                let a = chars.get_mut(name).unwrap();
                if let Some(c) = class {
                    a.c.class = c.clone();
                }
                if a.c.level == 0 {
                    // Bu karakterin ilk gördüğümüz level'ı: act başlangıçlarını düzelt
                    for act in a.acts.iter_mut() {
                        act.start_level.get_or_insert(level.saturating_sub(1));
                    }
                }
                a.c.level = *level;
                a.c.first_seen = a.c.first_seen.min(*ts);
                a.c.last_seen = a.c.last_seen.max(*ts);
                a.c.levels.push(LevelUp { level: *level, at: *ts, play: a.c.play + play_now, area });
                if let Some(r) = run {
                    a.runs[r].levels_gained += 1;
                }
            }
            Ev::Death { ts, name } => {
                let Some(a) = chars.get_mut(name) else { continue };
                a.c.deaths += 1;
                a.c.last_seen = a.c.last_seen.max(*ts);
                if let Some(s) = seg.as_ref().filter(|s| &s.who == name) {
                    if let Some((ai, zi)) = s.slot {
                        a.acts[ai].deaths += 1;
                        if zi != NO_ZONE {
                            a.acts[ai].zones[zi].deaths += 1;
                        }
                    }
                    if let Some(r) = s.run {
                        a.runs[r].deaths += 1;
                        a.c.endgame.map_deaths += 1;
                    }
                }
            }
            Ev::Afk { ts, on } => {
                if let Some(s) = seg.as_mut() {
                    match (on, s.afk_since) {
                        (true, None) => s.afk_since = Some(*ts),
                        (false, Some(since)) => {
                            s.lost += ts - since;
                            s.afk_since = None;
                        }
                        _ => {}
                    }
                }
            }
            Ev::Focus { ts, on } => {
                if let Some(s) = seg.as_mut() {
                    match (on, s.unfocus_since) {
                        (false, None) => s.unfocus_since = Some(*ts),
                        (true, Some(since)) => {
                            s.lost += (ts - since - UNFOCUS_GRACE).max(0);
                            s.unfocus_since = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // Son giriş hâlâ açık: şu ana kadar (log sonu) say
    let active = seg.as_ref().map(|s| s.who.clone());
    let end = p.last_ts;
    close(&mut chars, seg.take(), end);

    let mut out: Vec<Character> = order
        .into_iter()
        .filter_map(|n| chars.remove(&n))
        .filter(|a| a.c.level > 0)
        .map(|mut a| {
            if let (false, Some(act)) = (a.ended_campaign, a.cur_act.clone()) {
                let ai = a.act_idx(&act);
                a.acts[ai].end_level = Some(a.c.level);
            }
            a.c.active = active.as_deref() == Some(a.c.name.as_str());
            a.c.acts = a.acts;
            a.runs.reverse();
            a.runs.truncate(MAX_MAP_RUNS);
            a.c.maps = a.runs;
            if a.c.first_seen == i64::MAX {
                a.c.first_seen = a.c.last_seen;
            }
            a.c
        })
        .collect();
    out.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    CharStats { log_path, log_end: end, characters: out }
}

// ---------------------------------------------------------------------------
// Önbellek ve komut

struct Cache {
    path: PathBuf,
    offset: u64,
    parsed: Parsed,
}

#[derive(Default)]
pub struct CharLogState(Mutex<Option<Cache>>);

/// Dosyayı `offset`'ten sona kadar okur (yarım son satırı bırakır).
fn read_from(path: &Path, offset: &mut u64, parsed: &mut Parsed) -> std::io::Result<()> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    if len < *offset {
        // Log silinmiş/küçülmüş: baştan
        *offset = 0;
        *parsed = Parsed::default();
    }
    f.seek(SeekFrom::Start(*offset))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut buf = Vec::with_capacity(512);
    loop {
        buf.clear();
        let n = r.read_until(b'\n', &mut buf)?;
        if n == 0 || buf.last() != Some(&b'\n') {
            break;
        }
        *offset += n as u64;
        parsed.line(&buf);
    }
    Ok(())
}

pub fn stats(state: &CharLogState, configured: &str) -> Result<CharStats, String> {
    let Some(path) = crate::campaign::find_log(configured) else {
        return Ok(CharStats { log_path: None, log_end: 0, characters: vec![] });
    };
    let mut guard = state.0.lock().map_err(|_| "kilit".to_string())?;
    if guard.as_ref().map(|c| c.path != path).unwrap_or(true) {
        *guard = Some(Cache { path: path.clone(), offset: 0, parsed: Parsed::default() });
    }
    let cache = guard.as_mut().unwrap();
    let t = std::time::Instant::now();
    read_from(&cache.path, &mut cache.offset, &mut cache.parsed).map_err(|e| e.to_string())?;
    let out = build(&cache.parsed, Some(path.display().to_string()));
    log::debug!("karakter istatistikleri {:?} ({} olay)", t.elapsed(), cache.parsed.events.len());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lines: &[&str]) -> CharStats {
        let mut p = Parsed::default();
        for l in lines {
            p.line(l.as_bytes());
        }
        build(&p, None)
    }

    const T: &str = "3293921265 2caa05ff [DEBUG Client 1]";
    const I: &str = "3293921265 2caa05ff [INFO Client 1]";

    #[test]
    fn timestamps() {
        assert_eq!(parse_ts(b"1970/01/01 00:00:10"), Some(10));
        assert_eq!(parse_ts(b"2000/03/01 00:00:00"), Some(951868800));
        assert_eq!(parse_ts(b"2026/12/20 01:24:32 x"), Some(1797729872));
        assert_eq!(parse_ts(b"not a timestamp here"), None);
    }

    #[test]
    fn campaign_levels_deaths_and_afk() {
        let l = |s: &str| s.to_string();
        let lines = [
            l("2026/12/20 10:00:00 ***** LOG FILE OPENING *****"),
            format!("2026/12/20 10:00:00 {T} Generating level 1 area \"G1_1\" with seed 1"),
            format!("2026/12/20 10:00:01 {I} [SCENE] Set Source [The Riverbank]"),
            format!("2026/12/20 10:05:00 {I} : Hero (Warrior) is now level 2"),
            format!("2026/12/20 10:06:00 {I} : Hero has been slain."),
            format!("2026/12/20 10:10:00 {T} Generating level 1 area \"G1_town\" with seed 1"),
            format!("2026/12/20 10:11:00 {I} : AFK mode is now ON. Autoreply \"x\""),
            format!("2026/12/20 10:21:00 {I} : AFK mode is now OFF."),
            format!("2026/12/20 10:22:00 {T} Generating level 65 area \"G_Endgame_Town\" with seed 1"),
            format!("2026/12/20 10:23:00 {T} Generating level 70 area \"MapVaalFactory\" with seed 9"),
            format!("2026/12/20 10:23:01 {I} [SCENE] Set Source [The Assembly]"),
            format!("2026/12/20 10:25:00 {I} : Hero has been slain."),
            format!("2026/12/20 10:25:30 {T} Generating level 1 area \"HideoutLimestone\" with seed 1"),
            format!("2026/12/20 10:26:00 {T} Generating level 70 area \"MapVaalFactory\" with seed 9"),
            format!("2026/12/20 10:30:00 {I} : Hero (Titan) artık 3. seviyede"),
            format!("2026/12/20 10:31:00 {I} : Hero (Titan) is now level 4"),
        ];
        let lines: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
        let s = run(&lines);
        assert_eq!(s.characters.len(), 1);
        let c = &s.characters[0];
        assert_eq!((c.name.as_str(), c.class.as_str(), c.level, c.deaths), ("Hero", "Titan", 4, 2));
        assert!(c.active);
        // G1_1: 10 dk; town: 12 dk - 10 dk AFK = 2 dk
        assert_eq!(c.campaign.world, 600);
        assert_eq!(c.campaign.town, 120);
        assert_eq!(c.campaign_done, Some(720));
        assert_eq!(c.acts.len(), 1);
        assert_eq!(c.acts[0].zones[0].name, "The Riverbank");
        assert_eq!(c.acts[0].zones[0].deaths, 1);
        assert_eq!(c.levels[0].play, 300);
        // Aynı seed'e portal ile dönüş tek koşu sayılır
        assert_eq!(c.maps.len(), 1);
        let m = &c.maps[0];
        assert_eq!((m.name.as_str(), m.level, m.deaths, m.levels_gained), ("The Assembly", 70, 1, 2));
        assert_eq!(m.secs, 150 + 300);
        assert_eq!(c.endgame.hideout, 30);
    }

    #[test]
    fn switches_character_by_area_level() {
        let lines = [
            format!("2026/12/20 09:00:00 {T} Generating level 60 area \"G5_1\" with seed 1"),
            format!("2026/12/20 10:01:00 {I} : Old (Monk) is now level 60"),
            format!("2026/12/20 10:02:00 {T} Generating level 60 area \"G5_2\" with seed 1"),
            format!("2026/12/20 10:03:00 {T} Generating level 1 area \"HideoutLimestone\" with seed 1"),
            format!("2026/12/20 10:04:00 {T} Generating level 1 area \"G1_1\" with seed 2"),
            format!("2026/12/20 10:05:00 {T} Generating level 2 area \"G1_2\" with seed 3"),
            format!("2026/12/20 10:06:00 {I} : New (Witch) is now level 2"),
            format!("2026/12/20 10:20:00 {I} : New (Witch) is now level 3"),
            format!("2026/12/20 10:30:00 {I} : New (Witch) is now level 4"),
            // Partideki başka bir oyuncu: tek level, zone'u yok -> karakter sayılmaz
            format!("2026/12/20 10:31:00 {I} : Friend (Monk) is now level 40"),
            format!("2026/12/20 10:32:00 {I} : New has been slain."),
        ];
        let lines: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
        let s = run(&lines);
        let new = s.characters.iter().find(|c| c.name == "New").unwrap();
        let old = s.characters.iter().find(|c| c.name == "Old").unwrap();
        assert_eq!(new.acts[0].act, "1");
        assert_eq!(new.acts[0].zones.len(), 2);
        assert_eq!(old.acts[0].act, "5");
        assert_eq!(old.acts[0].zones.len(), 2);
        assert!(new.active);
        assert_eq!(new.deaths, 1);
        assert!(s.characters.iter().all(|c| c.name != "Friend"));
    }

    /// Gerçek log ile: `CLIENT_LOG=<yol> cargo test char_real_log -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn char_real_log() {
        let path = std::env::var("CLIENT_LOG").expect("CLIENT_LOG");
        let st = CharLogState::default();
        let t = std::time::Instant::now();
        let s = stats(&st, &path).unwrap();
        println!("ilk okuma {:?}", t.elapsed());
        for c in s.characters.iter().take(4) {
            println!(
                "{} {} lv{} ölüm {} oyun {}sa camp {:?} act {} map {}",
                c.name,
                c.class,
                c.level,
                c.deaths,
                c.play / 3600,
                c.campaign_done.map(|v| v / 3600),
                c.acts.len(),
                c.endgame.map_count
            );
        }
        let t = std::time::Instant::now();
        stats(&st, &path).unwrap();
        println!("ikinci okuma {:?}", t.elapsed());
    }
}
