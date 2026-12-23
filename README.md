# Exile Lens

**Path of Exile 2** için hafif, hızlı ve animasyonlu bir masaüstü yardımcı uygulaması.
Rust ([Tauri 2](https://tauri.app)) arka uç + Svelte 5 arayüz.

> Exile Lens, Grinding Gear Games ile bağlantılı değildir ve onlar tarafından desteklenmez.

## Özellikler

| Özellik | Durum |
|---|---|
| **Fiyat kontrolü:** oyunda item üzerinde `F2` (hızlı) / `Shift+F2` (detaylı, mod seçmeli); ayrı sekmesi yok, sadece oyun içinden | ✅ v0.1 |
| Resmi trade API, otomatik league seçimi, poe.ninja kurlarıyla tahmini değer | ✅ v0.1 |
| GGG istek limitlerine uyan sınırlayıcı (hesap/IP cezası önlenir) | ✅ v0.1 |
| Türkçe / İngilizce arayüz | ✅ v0.1 |
| Currency Exchange sekmesi: 14 kategoride ~680 item, güncel fiyat, 7 günlük değişim ve hacim (poe.ninja) | ✅ |
| Karakter sekmesi: Client.txt'den XP/saat ve sonraki level tahmini, level geçmişi, act başına süre (zone/town/trial/hideout) ve ölümler, map geçmişi | ✅ |
| Satıştaki itemlarım: trade ilanların tab ızgarasında, toplam değerle | ✅ |
| Stash'in tamamı (PoE2 için GGG'nin stash API'si yok) | ⏸️ |
| Kampanya rotası: Client.txt'den bölge takibi, 6 act + endgame rehberi, oyun üstü widget (Ctrl+Shift+R) | ✅ |
| Popüler: poe.ninja ascendancy popülerliği, Mobalytics ve Maxroll tier list ve guide sayfaları uygulama içi pencerede (bu sitelerden veri çekilmez) | ✅ |
| Keşfet: oyuncuların [pob.codes](https://pob.codes)'ta herkese açık paylaştığı gerçek build'ler; passive tree, gem, item ve notlarıyla uygulama içinde açılır | ✅ |
| Guide penceresinden içe aktarma: Mobalytics, Maxroll gibi sitelerde kopyalanan PoB kodu ya da indirilen build dosyası (`.build` ya da zip) kütüphaneye kendiliğinden eklenir; zip'teki varyantlar aynı build'in aşamaları olur | ✅ |
| Build'lerim: PoB kodu, pob.codes / poe2db.tw bağlantısı ya da oyunun resmi `.build` biçimi (panodan otomatik fark eder); passive tree oyundaki görselleriyle (node ikonları, çerçeveler, bağlantılar, ascendancy) ve adımlar arası farkla, gem'ler ikonlarıyla, item'lar, yazarın notları; guide yan pencerede | ✅ |
| Build takibi: karakter level'ına göre hedef tree adımı, level atlayınca oyun üstü widget'ta hatırlatma | ✅ |

## Kullanım

1. Oyunu **Windowed Fullscreen** (borderless) modunda çalıştır; overlay ancak böyle oyunun üstünde görünür.
2. Exile Lens'i aç. Üst çubukta "Oyun aktif" yazısı oyunun algılandığını gösterir.
3. Oyunda bir item'ın üzerine gel ve:
   - `F2` → hızlı fiyat paneli
   - `Shift+F2` → mod filtrelerini seçebileceğin detaylı arama
   - `Esc` → paneli kapat

Kısayollar **sadece oyun penceresi öndeyken** kayıtlıdır; başka uygulamalardaki `F2`'yi engellemez. Kısayol harf içermemeli: oyun klavyeyi doğrudan okuduğu için harf tuşu (ör. `D`) karaktere de ulaşır.

### Gizlilik

- POESESSID yalnızca **Windows Kimlik Bilgisi Yöneticisi**'nde saklanır; diske düz metin yazılmaz, loglanmaz ve sadece `pathofexile.com`'a gönderilir.
- Ayarlar: `%APPDATA%\com.knkrc.exilelens\settings.json`
- Trade verisi önbelleği (4 saat): `%LOCALAPPDATA%\com.knkrc.exilelens\`

## Geliştirme

Gereksinimler: [Rust](https://rustup.rs) (stable), Node.js 20+, Visual Studio C++ Build Tools, WebView2.

```powershell
npm install
npm run tauri dev      # geliştirme modu (hot reload)
npm run tauri build    # kurulum dosyası (NSIS) üretir
```

Testler:

```powershell
cd src-tauri
cargo test                                   # birim testleri
cargo test live_ -- --ignored --nocapture    # canlı trade API testi (ağ gerekir)
```

### Proje yapısı

```
src/                      Svelte arayüzü
  lib/components/         TitleBar, Sidebar, PriceResult, Icon
  lib/pages/              Karakter, Exchange, Merchant (satıştaki item'lar), Build'ler, Campaign, Ayarlar
  lib/campaign/           Rota verisi (route.json) ve canlı durum
  routes/+page.svelte     Ana pencere
  routes/overlay/         Oyun üstü fiyat paneli
src-tauri/src/
  item.rs                 Kopyalanan item metni çözümleyici
  trade/                  Trade API istemcisi, stat eşleştirme, istek sınırlayıcı
  ninja.rs                poe.ninja currency kurları
  pob.rs                  Path of Building kodu çözücü (base64 + zlib + XML)
  build_library.rs        İçe aktarılan build'lerin yerel kütüphanesi ve takip
  build_file.rs           Oyunun resmi `.build` dosyasını (ve Mobalytics zip'ini) PoB biçimine çevirir
  discover.rs             Keşfet listesi ve paylaşım bağlantıları (pob.codes, poe2db.tw)
  build_name.rs           Build'in adı (yazarın notları, guide sayfası) ve öne çıkan skill'leri
  passive_tree.rs         PoE2 passive tree verisi (indirme, konum hesabı, önbellek)
  tree_art.rs             Ağaç ve gem görselleri (DDS çözme, atlas, art:// protokolü)
  hotkeys.rs, game.rs     Global kısayollar, oyun penceresi tespiti, Ctrl+Alt+C
  overlay.rs              Overlay penceresi konumlandırma
  secrets.rs              Windows Credential Manager
```

## Lisans

[MIT](LICENSE)

Passive tree verisi ve görselleri [Path of Building Community (PoE2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) projesinden (MIT), gem ikonları [RePoE](https://github.com/repoe-fork/repoe-fork) projesinden ilk açılışta indirilir ve yerelde önbelleğe alınır (~100 MB). Oyun görselleri Grinding Gear Games'e aittir ve bu repoda bulunmaz.

Tarayıcı önizlemesinde (`npm run dev`) gerçek görselleri görmek için bir kez çalıştır:

```
cd src-tauri
EL_TREE_OUT=../static/devart/tree.json cargo test real_tree -- --ignored
EL_ART_DIR=../static/devart EL_ART_CENTER=ClassesInfernalist cargo test real_art_all -- --ignored
```
