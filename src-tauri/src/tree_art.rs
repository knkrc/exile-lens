//! Oyundaki görünüm için dokular.
//!
//! - Pasif ağaç: Path of Building PoE2 projesi oyunun dokularını (zstd ile
//!   sıkıştırılmış DDS doku dizileri ve bağlantı PNG'leri) yayınlıyor. Bunlar
//!   ilk açılışta bir kez indirilir, çözülüp PNG atlaslara yazılır.
//! - Gem ikonları: RePoE (repoe-fork) PoE2 verisinden; gem başına bir PNG.
//!
//! Dosyalar `app_local_data_dir/tree/art` altında durur ve arayüze `art`
//! protokolüyle (`http://art.localhost/...`) sunulur.

use crate::passive_tree::SOURCE;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

/// (doku dizisi, küçültme katı, karartılmış kopya da yazılsın mı)
const SHEETS: &[(&str, u32, bool)] = &[
    ("skills_64_64_BC1", 1, true),
    ("skills_128_128_BC1", 1, true),
    ("skills_168_168_BC7", 1, true),
    ("skills_172_172_BC1", 1, true),
    ("skills_176_176_BC1", 1, true),
    ("group-background_100_100_BC7", 1, false),
    ("group-background_112_112_BC7", 1, false),
    ("group-background_160_164_BC7", 1, false),
    ("group-background_168_172_BC7", 1, false),
    ("group-background_188_188_BC7", 1, false),
    ("group-background_216_216_BC7", 1, false),
    ("group-background_228_232_BC7", 1, false),
    ("group-background_536_536_BC7", 1, false),
    ("ascendancy-background_4008_4008_BC7", 2, false),
    ("mastery-active-effect_784_776_BC7", 2, false),
];
/// Sınıf ve ascendancy görselleri (büyük; sadece gerekeni çözülür)
const CENTER: &str = "ascendancy-background_1500_1500_BC7";
const GEMS_SOURCE: &str = "https://repoe-fork.github.io/poe2";
const GEMS_REFRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// Atlas genişliği sınırı (GPU doku sınırının altında)
const MAX_ATLAS: u32 = 8192;
/// Manifest biçimi değişirse eski önbellek yeniden üretilir
const FORMAT: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Atlas {
    pub file: String,
    /// Alınmamış node'lar için karartılmış kopya
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<String>,
    /// Hücre boyutu (atlas pikseli)
    pub cw: u32,
    pub ch: u32,
    pub cols: u32,
    /// Atlas pikseli başına oyun birimi (küçültülmüş dizilerde 2)
    pub scale: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ArtManifest {
    pub format: u32,
    pub version: String,
    pub atlases: Vec<Atlas>,
    /// Doku adı -> (atlas, hücre, hücre içinde x, y, genişlik, yükseklik; atlas pikseli)
    pub sprites: HashMap<String, (u32, u32, u32, u32, u32, u32)>,
    /// Bağlantı dokuları: ad -> dosya
    pub images: HashMap<String, String>,
    /// Sınıf/ascendancy görseli adı -> katman (istenince çözülür)
    pub centers: HashMap<String, u32>,
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
}

#[derive(Default)]
pub struct ArtState {
    lock: tokio::sync::Mutex<()>,
    manifests: std::sync::Mutex<HashMap<String, Arc<ArtManifest>>>,
    gems: tokio::sync::Mutex<Option<Arc<GemIndex>>>,
}

pub fn root(app: &AppHandle) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tree")
        .join("art")
}

fn client(timeout: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("ExileLens/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(timeout))
        .build()
        .map_err(|e| e.to_string())
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let resp = client.get(url).send().await.map_err(|e| format!("{url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{url}: HTTP {}", resp.status()));
    }
    Ok(resp.bytes().await.map_err(|e| format!("{url}: {e}"))?.to_vec())
}

// --- DDS çözme -------------------------------------------------------------------

/// zstd + DDS doku dizisi -> (genişlik, yükseklik, istenen katmanların RGBA verisi)
fn decode_layers(zst: &[u8], layers: Option<&[u32]>) -> Result<(u32, u32, Vec<Vec<u8>>), String> {
    let mut raw = vec![];
    ruzstd::decoding::StreamingDecoder::new(zst)
        .map_err(|e| format!("zstd: {e}"))?
        .read_to_end(&mut raw)
        .map_err(|e| format!("zstd: {e}"))?;
    let dds = ddsfile::Dds::read(&raw[..]).map_err(|e| format!("dds: {e}"))?;
    let (w, h) = (dds.get_width(), dds.get_height());
    let bc7 = match (dds.get_dxgi_format(), dds.get_d3d_format()) {
        (Some(f), _) => {
            use ddsfile::DxgiFormat as D;
            match f {
                D::BC7_UNorm | D::BC7_UNorm_sRGB | D::BC7_Typeless => true,
                D::BC1_UNorm | D::BC1_UNorm_sRGB | D::BC1_Typeless => false,
                other => return Err(format!("desteklenmeyen biçim {other:?}")),
            }
        }
        (None, Some(ddsfile::D3DFormat::DXT1)) => false,
        other => return Err(format!("desteklenmeyen biçim {other:?}")),
    };
    let block = if bc7 { 16 } else { 8 };
    let mip0 = (w.div_ceil(4) * h.div_ceil(4) * block) as usize;
    let count = dds.get_num_array_layers();
    let wanted: Vec<u32> = match layers {
        Some(l) => l.to_vec(),
        None => (0..count).collect(),
    };
    let mut out = Vec::with_capacity(wanted.len());
    let mut px = vec![0u32; (w * h) as usize];
    for layer in wanted {
        if layer >= count {
            return Err(format!("katman {layer} yok ({count})"));
        }
        let data = dds.get_data(layer).map_err(|e| format!("dds: {e}"))?;
        let data = data.get(..mip0).ok_or("dds: eksik veri")?;
        if bc7 {
            texture2ddecoder::decode_bc7(data, w as usize, h as usize, &mut px)
        } else {
            texture2ddecoder::decode_bc1a(data, w as usize, h as usize, &mut px)
        }
        .map_err(|e| format!("bc: {e}"))?;
        // Çözücü 0xAARRGGBB verir (bayt sırası B, G, R, A)
        let mut rgba = Vec::with_capacity(px.len() * 4);
        for p in &px {
            let [b, g, r, a] = p.to_le_bytes();
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        out.push(rgba);
    }
    Ok((w, h, out))
}

/// Yarı boyuta küçült (alfa ağırlıklı kutu filtresi)
fn half(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = (w / 2, h / 2);
    let mut dst = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy) * w + x * 2 + dx) * 4) as usize;
                let a = src[i + 3] as u32;
                acc[0] += src[i] as u32 * a;
                acc[1] += src[i + 1] as u32 * a;
                acc[2] += src[i + 2] as u32 * a;
                acc[3] += a;
            }
            let o = ((y * nw + x) * 4) as usize;
            if acc[3] > 0 {
                dst[o] = (acc[0] / acc[3]) as u8;
                dst[o + 1] = (acc[1] / acc[3]) as u8;
                dst[o + 2] = (acc[2] / acc[3]) as u8;
            }
            dst[o + 3] = (acc[3] / 4) as u8;
        }
    }
    (nw, nh, dst)
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    {
        let file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(rgba).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Katmanları ızgaraya dizip PNG atlas(lar) yazar
fn build_atlas(dir: &Path, name: &str, zst: &[u8], scale: u32, off: bool) -> Result<Atlas, String> {
    let (mut w, mut h, mut layers) = decode_layers(zst, None)?;
    if scale == 2 {
        let mut out = Vec::with_capacity(layers.len());
        let (mut nw, mut nh) = (w, h);
        for l in &layers {
            let r = half(w, h, l);
            (nw, nh) = (r.0, r.1);
            out.push(r.2);
        }
        (w, h, layers) = (nw, nh, out);
    }
    let n = layers.len().max(1) as u32;
    let fit = ((n as f64 * h as f64 / w as f64).sqrt().ceil() as u32).max(1);
    let cols = fit.min((MAX_ATLAS / w).max(1)).min(n);
    let rows = n.div_ceil(cols);
    let (aw, ah) = (cols * w, rows * h);
    let mut atlas = vec![0u8; (aw * ah * 4) as usize];
    for (i, l) in layers.iter().enumerate() {
        let (cx, cy) = (i as u32 % cols * w, i as u32 / cols * h);
        for y in 0..h {
            let s = (y * w * 4) as usize;
            let d = (((cy + y) * aw + cx) * 4) as usize;
            atlas[d..d + (w * 4) as usize].copy_from_slice(&l[s..s + (w * 4) as usize]);
        }
    }
    let file = format!("{name}.png");
    write_png(&dir.join(&file), aw, ah, &atlas)?;
    let off = if off {
        for p in atlas.chunks_exact_mut(4) {
            p[0] /= 2;
            p[1] /= 2;
            p[2] /= 2;
        }
        let f = format!("{name}-off.png");
        write_png(&dir.join(&f), aw, ah, &atlas)?;
        Some(f)
    } else {
        None
    };
    Ok(Atlas { file, off, cw: w, ch: h, cols, scale })
}

// --- ağaç dokuları ------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArt {
    #[serde(default)]
    dds_coords: HashMap<String, HashMap<String, serde_json::Value>>,
    #[serde(default)]
    assets: HashMap<String, Vec<String>>,
}

fn valid_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 8 && v.chars().all(|c| c.is_ascii_digit() || c == '_')
}

fn load_manifest(dir: &Path) -> Option<ArtManifest> {
    let m: ArtManifest = serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).ok()?).ok()?;
    if m.format != FORMAT {
        return None;
    }
    let files = m.atlases.iter().flat_map(|a| std::iter::once(&a.file).chain(a.off.iter()));
    let all = files.chain(m.images.values()).all(|f| dir.join(f).is_file());
    all.then_some(m)
}

/// Ağaç dokularını hazırlar (ilk seferde indirir; sonra diskten)
pub async fn prepare(app: &AppHandle, version: &str) -> Result<Arc<ArtManifest>, String> {
    let v = if valid_version(version) { version } else { crate::passive_tree::DEFAULT_VERSION };
    let state = app.state::<ArtState>();
    if let Some(m) = state.manifests.lock().unwrap().get(v) {
        return Ok(m.clone());
    }
    let _guard = state.lock.lock().await;
    if let Some(m) = state.manifests.lock().unwrap().get(v) {
        return Ok(m.clone());
    }
    let dir = root(app).join(v);
    let manifest = match load_manifest(&dir) {
        Some(m) => m,
        None => {
            let a2 = app.clone();
            let m = download_all(v, &dir, move |done, total| {
                let _ = a2.emit("tree-art", Progress { done, total });
            })
            .await?;
            let bytes = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("manifest.json"), bytes).map_err(|e| e.to_string())?;
            m
        }
    };
    let m = Arc::new(manifest);
    state.manifests.lock().unwrap().insert(v.to_string(), m.clone());
    Ok(m)
}

async fn download_all(
    v: &str,
    dir: &Path,
    progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> Result<ArtManifest, String> {
    let progress = Arc::new(progress);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Önceki biçimden kalan portreler başka katmandan üretilmiş olabilir
    for d in ["center", "portrait"] {
        let _ = std::fs::remove_dir_all(dir.join(d));
    }
    let http = client(300)?;
    let raw: RawArt = serde_json::from_slice(&fetch(&http, &format!("{SOURCE}/{v}/tree.json")).await?)
        .map_err(|e| format!("tree.json: {e}"))?;

    let mut pngs: Vec<String> = raw.assets.values().filter_map(|f| f.first().cloned()).collect();
    pngs.sort();
    pngs.dedup();
    let pngs: Vec<String> = pngs.into_iter().filter(|f| safe_name(f)).collect();
    let total = SHEETS.len() + pngs.len();
    let done = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    progress(0, total);
    let sem = Arc::new(tokio::sync::Semaphore::new(6));
    let mut set = tokio::task::JoinSet::new();

    for (i, (name, scale, off)) in SHEETS.iter().enumerate() {
        let (http, dir, sem, done, progress) = (http.clone(), dir.to_path_buf(), sem.clone(), done.clone(), progress.clone());
        let url = format!("{SOURCE}/{v}/{name}.dds.zst");
        set.spawn(async move {
            let _p = sem.acquire().await;
            let zst = fetch(&http, &url).await?;
            let name = name.to_string();
            let atlas = tauri::async_runtime::spawn_blocking(move || build_atlas(&dir, &name, &zst, *scale, *off))
                .await
                .map_err(|e| e.to_string())??;
            progress(done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, total);
            Ok::<_, String>(Some((i, atlas)))
        });
    }
    for f in pngs {
        let (http, dir, sem, done, progress) = (http.clone(), dir.to_path_buf(), sem.clone(), done.clone(), progress.clone());
        let url = format!("{SOURCE}/{v}/{f}");
        set.spawn(async move {
            let _p = sem.acquire().await;
            let bytes = fetch(&http, &url).await?;
            std::fs::write(dir.join(&f), bytes).map_err(|e| e.to_string())?;
            progress(done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, total);
            Ok(None)
        });
    }
    let mut atlases: Vec<Option<Atlas>> = vec![None; SHEETS.len()];
    while let Some(r) = set.join_next().await {
        if let Some((i, a)) = r.map_err(|e| e.to_string())?? {
            atlases[i] = Some(a);
        }
    }
    let atlases: Vec<Atlas> = atlases.into_iter().map(|a| a.ok_or("eksik atlas")).collect::<Result<_, _>>()?;

    let mut sprites = HashMap::new();
    for (i, (name, scale, _)) in SHEETS.iter().enumerate() {
        let Some(coords) = raw.dds_coords.get(&format!("{name}.dds.zst")) else { continue };
        let a = &atlases[i];
        for (sprite, value) in coords {
            if let Some(rect) = coord(value, a.cw * scale, a.ch * scale) {
                let (l, x, y, w, h) = rect;
                sprites.entry(sprite.clone()).or_insert((i as u32, l, x / scale, y / scale, w / scale, h / scale));
            }
        }
    }
    let images = raw
        .assets
        .iter()
        .filter_map(|(k, f)| f.first().filter(|f| safe_name(f)).map(|f| (k.clone(), f.clone())))
        .collect();
    let centers = raw
        .dds_coords
        .get(&format!("{CENTER}.dds.zst"))
        .map(|c| c.iter().filter_map(|(k, v)| coord(v, 0, 0).map(|r| (k.clone(), r.0))).collect())
        .unwrap_or_default();
    Ok(ArtManifest { format: FORMAT, version: v.to_string(), atlases, sprites, images, centers })
}

/// PoB koordinatı: katman numarası (1'den başlar) ya da [x, y, gen, yük, katman]
/// -> (katman, x, y, gen, yük); düz numarada tüm hücre
fn coord(v: &serde_json::Value, cw: u32, ch: u32) -> Option<(u32, u32, u32, u32, u32)> {
    if let Some(l) = v.as_u64() {
        return Some(((l as u32).checked_sub(1)?, 0, 0, cw, ch));
    }
    let a = v.as_array()?;
    let n = |i: usize| a.get(i).and_then(|x| x.as_u64()).map(|x| x as u32);
    Some((n(4)?.checked_sub(1)?, n(0)?, n(1)?, n(2)?, n(3)?))
}

fn safe_name(f: &str) -> bool {
    !f.is_empty() && f.len() < 120 && f.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) && !f.contains("..")
}

/// Sınıf ya da ascendancy görseli (ör. "ClassesDeadeye"); `{v}/center/...png` yolu döner
pub async fn center(app: &AppHandle, version: &str, name: &str) -> Result<String, String> {
    let m = prepare(app, version).await?;
    let layer = *m.centers.get(name).ok_or_else(|| format!("görsel yok: {name}"))?;
    let file: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let rel = format!("center/{file}.png");
    let dir = root(app).join(&m.version);
    if dir.join(&rel).is_file() {
        return Ok(format!("{}/{rel}", m.version));
    }
    let state = app.state::<ArtState>();
    let _guard = state.lock.lock().await;
    if !dir.join(&rel).is_file() {
        let src = dir.join("src").join(format!("{CENTER}.dds.zst"));
        if !src.is_file() {
            let bytes = fetch(&client(900)?, &format!("{SOURCE}/{}/{CENTER}.dds.zst", m.version)).await?;
            std::fs::create_dir_all(src.parent().unwrap()).map_err(|e| e.to_string())?;
            let tmp = src.with_extension("part");
            std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &src).map_err(|e| e.to_string())?;
        }
        let out = dir.join(&rel);
        tauri::async_runtime::spawn_blocking(move || {
            let zst = std::fs::read(&src).map_err(|e| e.to_string())?;
            let (w, h, mut l) = decode_layers(&zst, Some(&[layer]))?;
            write_png(&out, w, h, &l.remove(0))
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    Ok(format!("{}/{rel}", m.version))
}

/// Ascendancy (ya da class) portresinin küçük hali; kart ve başlıklarda kullanılır.
/// Asıl görsel 1500 px: onlarcasını olduğu gibi göstermek yüzlerce MB tutar.
pub async fn portrait(app: &AppHandle, name: &str) -> Result<String, String> {
    let m = prepare(app, crate::passive_tree::DEFAULT_VERSION).await?;
    let key = format!("Classes{name}");
    let key = m
        .centers
        .keys()
        .find(|k| k.eq_ignore_ascii_case(&key) || k.replace(' ', "").eq_ignore_ascii_case(&key.replace(' ', "")))
        .ok_or_else(|| format!("görsel yok: {name}"))?;
    let file: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let rel = format!("{}/portrait/{file}.png", m.version);
    let out = root(app).join(&rel);
    if !out.is_file() {
        let big = root(app).join(center(app, &m.version, key).await?);
        tauri::async_runtime::spawn_blocking(move || {
            let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&big).map_err(|e| e.to_string())?))
                .read_info()
                .map_err(|e| e.to_string())?;
            let mut px = vec![0; r.output_buffer_size().ok_or("png boyutu")?];
            let info = r.next_frame(&mut px).map_err(|e| e.to_string())?;
            let (mut w, mut h) = (info.width, info.height);
            while w > 256 {
                (w, h, px) = half(w, h, &px);
            }
            write_png(&out, w, h, &px)
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    Ok(rel)
}

// --- gem ikonları -----------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GemInfo {
    /// RePoE'deki ikon yolu (".dds" uzantılı)
    pub icon: String,
    /// r | g | b | w
    pub color: String,
    pub skills: Vec<String>,
    pub id: String,
    pub name: String,
}

pub struct GemIndex {
    list: Vec<GemInfo>,
    by_skill: HashMap<String, usize>,
    by_id: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
}

impl GemIndex {
    fn new(list: Vec<GemInfo>) -> Self {
        let mut by_skill = HashMap::new();
        let mut by_id = HashMap::new();
        let mut by_name = HashMap::new();
        for (i, g) in list.iter().enumerate() {
            for s in &g.skills {
                by_skill.entry(s.to_lowercase()).or_insert(i);
            }
            by_id.entry(g.id.to_lowercase()).or_insert(i);
            by_name.entry(g.name.to_lowercase()).or_insert(i);
        }
        Self { list, by_skill, by_id, by_name }
    }

    /// Metadata id'sinden gem adı
    pub fn name_of(&self, id: &str) -> Option<String> {
        self.by_id.get(&id.to_lowercase()).map(|i| self.list[*i].name.clone()).filter(|n| !n.is_empty())
    }

    fn find(&self, k: &GemKey) -> Option<&GemInfo> {
        let pick = |m: &HashMap<String, usize>, key: &str| m.get(&key.to_lowercase()).copied();
        pick(&self.by_skill, &k.skill_id)
            .or_else(|| pick(&self.by_id, &k.gem_id))
            .or_else(|| pick(&self.by_name, &k.name))
            .map(|i| &self.list[i])
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GemKey {
    #[serde(default)]
    pub skill_id: String,
    #[serde(default)]
    pub gem_id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Serialize)]
pub struct GemArt {
    /// `art` protokolündeki yol
    pub file: Option<String>,
    pub color: String,
}

#[derive(Deserialize)]
struct RawGem {
    #[serde(default)]
    base_item: Option<RawBase>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    icon_dds_file: Option<String>,
    #[serde(default)]
    grants_skills: Vec<String>,
}

#[derive(Deserialize)]
struct RawBase {
    #[serde(default)]
    display_name: String,
}

pub fn parse_gems(json: &[u8]) -> Result<Vec<GemInfo>, String> {
    let raw: HashMap<String, RawGem> = serde_json::from_slice(json).map_err(|e| format!("skill_gems: {e}"))?;
    let mut list: Vec<GemInfo> = raw
        .into_iter()
        .filter_map(|(id, g)| {
            Some(GemInfo {
                icon: g.icon_dds_file.filter(|i| !i.is_empty())?,
                color: g.color.unwrap_or_else(|| "w".into()),
                skills: g.grants_skills,
                id,
                name: g.base_item.map(|b| b.display_name).unwrap_or_default(),
            })
        })
        .collect();
    list.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(list)
}

pub async fn gem_index(app: &AppHandle) -> Result<Arc<GemIndex>, String> {
    let state = app.state::<ArtState>();
    let mut slot = state.gems.lock().await;
    if let Some(g) = slot.as_ref() {
        return Ok(g.clone());
    }
    let path = root(app).join("gems").join("gems.json");
    let fresh = std::fs::metadata(&path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .is_some_and(|age| age < GEMS_REFRESH);
    let cached = || std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Vec<GemInfo>>(&b).ok());
    let list = match (fresh, cached()) {
        (true, Some(l)) => l,
        (_, old) => match fetch(&client(60)?, &format!("{GEMS_SOURCE}/skill_gems.min.json")).await.and_then(|b| parse_gems(&b)) {
            Ok(l) => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(&path, serde_json::to_vec(&l).unwrap_or_default());
                l
            }
            Err(e) => old.ok_or(e)?,
        },
    };
    let idx = Arc::new(GemIndex::new(list));
    *slot = Some(idx.clone());
    Ok(idx)
}

fn icon_file(icon: &str) -> Option<String> {
    let png = icon.strip_suffix(".dds").unwrap_or(icon);
    let ok = png.starts_with("Art/") && !png.contains("..") && png.chars().all(|c| c.is_ascii_alphanumeric() || "/_-. ".contains(c));
    ok.then(|| format!("{}.png", png.replace(['/', ' '], "_")))
}

/// Gem ikonlarını indirir (yoksa) ve `art` yollarını döner
pub async fn gem_art(app: &AppHandle, keys: Vec<GemKey>) -> Result<Vec<Option<GemArt>>, String> {
    let idx = gem_index(app).await?;
    let dir = root(app).join("gems");
    let http = client(30)?;
    let mut out = Vec::with_capacity(keys.len());
    let mut failed: std::collections::HashSet<String> = Default::default();
    for k in &keys {
        let Some(g) = idx.find(k) else {
            out.push(None);
            continue;
        };
        let mut file = None;
        if let Some(name) = icon_file(&g.icon) {
            let path = dir.join(&name);
            if !path.is_file() && !failed.contains(&name) {
                let url = format!("{GEMS_SOURCE}/{}", g.icon.replace(".dds", ".png").replace(' ', "%20"));
                match fetch(&http, &url).await {
                    Ok(b) if b.starts_with(b"\x89PNG") => {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(&path, b);
                    }
                    other => {
                        log::warn!("gem ikonu alınamadı ({url}): {:?}", other.err());
                        failed.insert(name.clone());
                    }
                }
            }
            if path.is_file() {
                file = Some(format!("gems/{name}"));
            }
        }
        out.push(Some(GemArt { file, color: g.color.clone() }));
    }
    Ok(out)
}

// --- art:// protokolü ------------------------------------------------------------------------

/// `art` protokolü: sadece dokular klasöründeki PNG'ler
pub fn serve(app: &AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    let not_found = || {
        tauri::http::Response::builder()
            .status(404)
            .body(Vec::new())
            .unwrap()
    };
    let rel = path.trim_start_matches('/');
    let rel = rel.replace("%20", " ");
    let ok = rel.ends_with(".png")
        && !rel.contains("..")
        && rel.split('/').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "_-. ".contains(c)));
    if !ok {
        return not_found();
    }
    match std::fs::read(root(app).join(&rel)) {
        Ok(bytes) => tauri::http::Response::builder()
            .header("Content-Type", "image/png")
            .header("Cache-Control", "max-age=604800")
            .header("Access-Control-Allow-Origin", "*")
            .body(bytes)
            .unwrap(),
        Err(_) => not_found(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_keeps_colour_under_alpha() {
        // Sol üst opak kırmızı, diğerleri saydam: renk kırmızı kalır, alfa çeyrek
        let src = [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let (w, h, d) = half(2, 2, &src);
        assert_eq!((w, h), (1, 1));
        assert_eq!(d, vec![255, 0, 0, 63]);
    }

    #[test]
    fn coords_are_one_based() {
        assert_eq!(coord(&serde_json::json!(3), 64, 64), Some((2, 0, 0, 64, 64)));
        assert_eq!(coord(&serde_json::json!([1, 2, 102, 100, 6]), 0, 0), Some((5, 1, 2, 102, 100)));
        assert_eq!(coord(&serde_json::json!(0), 64, 64), None);
    }

    #[test]
    fn gem_lookup_order() {
        let json = br#"{
          "Metadata/Items/Gems/SkillGemLightningArrow": {"base_item": {"display_name": "Lightning Arrow"}, "color": "g",
             "icon_dds_file": "Art/2DArt/SkillIcons/4k/RangerLightningArrow.dds", "grants_skills": ["LightningArrowPlayer"]},
          "Metadata/Items/Gems/SupportGemMartialTempo": {"base_item": {"display_name": "Rapid Attacks I"}, "color": "g",
             "icon_dds_file": "Art/2DArt/SkillIcons/Support/4k/FasterAttack.dds", "grants_skills": ["SupportRapidAttacksPlayer"]},
          "Metadata/Items/Gems/NoIcon": {"base_item": {"display_name": "X"}}
        }"#;
        let idx = GemIndex::new(parse_gems(json).unwrap());
        let key = |s: &str, g: &str, n: &str| GemKey { skill_id: s.into(), gem_id: g.into(), name: n.into() };
        assert_eq!(idx.find(&key("LightningArrowPlayer", "", "")).unwrap().color, "g");
        assert_eq!(idx.find(&key("", "Metadata/Items/Gems/SupportGemMartialTempo", "")).unwrap().name, "Rapid Attacks I");
        assert_eq!(idx.find(&key("", "", "lightning arrow")).unwrap().id, "Metadata/Items/Gems/SkillGemLightningArrow");
        assert!(idx.find(&key("", "", "X")).is_none(), "ikonu olmayan gem listede yok");
        assert_eq!(
            icon_file("Art/2DArt/SkillIcons/Support/4k/FasterAttack.dds").as_deref(),
            Some("Art_2DArt_SkillIcons_Support_4k_FasterAttack.png")
        );
        assert_eq!(icon_file("../x.dds"), None);
    }

    /// Tüm dokular: `EL_ART_DIR=... cargo test real_art_all -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_art_all() {
        let dir = PathBuf::from(std::env::var("EL_ART_DIR").unwrap_or_else(|_| {
            std::env::temp_dir().join("exile-lens-art").to_string_lossy().into_owned()
        }))
        .join("1_0");
        let rt = tokio::runtime::Runtime::new().unwrap();
        let t = std::time::Instant::now();
        let m = rt.block_on(download_all("1_0", &dir, |d, n| if d == n { println!("{d}/{n}") })).unwrap();
        std::fs::write(dir.join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        println!("{} atlas, {} sprite, {} görsel, {} merkez, {:?}", m.atlases.len(), m.sprites.len(), m.images.len(), m.centers.len(), t.elapsed());
        assert!(load_manifest(&dir).is_some());
        assert!(m.sprites.contains_key("PSSkillFrame") && m.sprites.contains_key("BGTree"));
        if let Ok(names) = std::env::var("EL_ART_CENTER") {
            let zst = rt.block_on(fetch(&client(900).unwrap(), &format!("{SOURCE}/1_0/{CENTER}.dds.zst"))).unwrap();
            for name in names.split(',') {
                let (w, h, mut l) = decode_layers(&zst, Some(&[m.centers[name]])).unwrap();
                write_png(&dir.join("center").join(format!("{name}.png")), w, h, &l.remove(0)).unwrap();
                println!("merkez {name} {w}x{h}");
            }
        }
    }

    /// Gerçek doku: `cargo test real_art -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_art() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let out = std::env::temp_dir().join("exile-lens-art-test");
        let http = client(300).unwrap();
        for (name, scale, off) in [("skills_64_64_BC1", 1, true), ("group-background_160_164_BC7", 1, false)] {
            let zst = rt.block_on(fetch(&http, &format!("{SOURCE}/1_0/{name}.dds.zst"))).unwrap();
            let a = build_atlas(&out, name, &zst, scale, off).unwrap();
            println!("{name}: hücre {}x{} sütun {} -> {}", a.cw, a.ch, a.cols, out.join(&a.file).display());
        }
    }
}
