mod build_file;
mod build_library;
mod build_name;
mod builds;
mod campaign;
mod charlog;
mod discover;
mod game;
mod hotkeys;
mod item;
mod market;
mod route_widget;
mod ninja;
mod overlay;
mod passive_tree;
mod pob;
mod secrets;
mod settings;
mod trade;
mod tree_art;

use hotkeys::HotkeyState;
use settings::{Settings, SettingsState};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use trade::{League, PriceCheckResult, StatFilter, TradeClient};

type CmdResult<T> = Result<T, String>;

#[tauri::command]
fn get_settings(settings: State<SettingsState>) -> Settings {
    settings.get()
}

#[tauri::command]
fn save_settings(
    settings: Settings,
    state: State<SettingsState>,
    hotkeys: State<Arc<HotkeyState>>,
) -> CmdResult<()> {
    state.set(settings).map_err(|e| e.to_string())?;
    hotkeys.mark_dirty();
    Ok(())
}

#[tauri::command]
async fn trade_leagues(trade: State<'_, Arc<TradeClient>>) -> CmdResult<Vec<League>> {
    trade.leagues().await
}

#[tauri::command]
fn parse_item(text: String) -> CmdResult<item::ParsedItem> {
    item::parse(&text)
}

#[tauri::command]
async fn price_check(
    text: String,
    filters: Option<Vec<StatFilter>>,
    online_only: Option<bool>,
    trade: State<'_, Arc<TradeClient>>,
    settings: State<'_, SettingsState>,
) -> CmdResult<PriceCheckResult> {
    let parsed = item::parse(&text)?;
    let s = settings.get();
    let league = trade.resolve_league(&s.league).await;
    trade
        .price_check(parsed, &league, filters, online_only.unwrap_or(s.online_only))
        .await
}

#[tauri::command]
async fn account_listings(
    force: Option<bool>,
    trade: State<'_, Arc<TradeClient>>,
    settings: State<'_, SettingsState>,
    cache: State<'_, trade::account::ListingsCache>,
) -> CmdResult<trade::account::AccountListings> {
    let s = settings.get();
    let league = trade.resolve_league(&s.league).await;
    trade
        .account_listings(&s.account_name, &league, force.unwrap_or(false), &cache)
        .await
}

#[tauri::command]
async fn market(
    force: Option<bool>,
    trade: State<'_, Arc<TradeClient>>,
    settings: State<'_, SettingsState>,
    market: State<'_, market::MarketState>,
) -> CmdResult<market::Market> {
    let league = trade.resolve_league(&settings.get().league).await;
    market.get(&trade.http, &league, force.unwrap_or(false)).await
}

#[tauri::command]
async fn open_market_item(
    app: AppHandle,
    name: String,
    have: String,
    trade: State<'_, Arc<TradeClient>>,
    settings: State<'_, SettingsState>,
) -> CmdResult<()> {
    let league = trade.resolve_league(&settings.get().league).await;
    let url = trade.market_link(&league, &name, &have).await?;
    builds::open_guide(&app, &url, true, false)
}

// async olmalı: Windows'ta senkron komutta pencere oluşturmak WebView2'yi kilitler.
#[tauri::command]
async fn open_guide(app: AppHandle, url: String, external: Option<bool>, side: Option<bool>) -> CmdResult<()> {
    builds::open_guide(&app, &url, external.unwrap_or(false), side.unwrap_or(false))
}

// --- Build kütüphanesi (PoB) ---

/// Yapıştırılan metni PoB koduna çevirir: kodun kendisi, desteklenen bir
/// paylaşım bağlantısı ya da `.build` dosyalarının içeriği. (kod, ad, bağlantı)
async fn to_code(app: &AppHandle, texts: &[String], page: &str) -> CmdResult<(String, String, String)> {
    let http = &app.state::<Arc<TradeClient>>().http;
    let text = texts.first().map(|t| t.trim()).unwrap_or("");
    if discover::is_link(text) {
        return Ok((discover::resolve(http, text).await?, String::new(), text.to_string()));
    }
    if build_file::looks_like(text) {
        let c = build_file::convert(app, http, texts, page).await?;
        return Ok((c.code, c.name, c.link));
    }
    pob::parse_code(text).map_err(|e| e.to_string())?;
    Ok((text.to_string(), String::new(), String::new()))
}

/// Metni kütüphaneye ekler; kaynak boşsa metnin kendisinden alınır.
/// `page`: guide sayfasının verdiği ad. Ad sırası: elle verilen, yazarın
/// notlardaki adı, guide sayfası / dosya adı, ascendancy.
pub(crate) async fn import_text(app: &AppHandle, texts: &[String], name: &str, source: &str, page: &str) -> CmdResult<String> {
    let (code, own_name, link) = to_code(app, texts, page).await?;
    let authored = pob::parse_code(&code).map(|b| build_name::authored(&b).0).unwrap_or_default();
    let pick = |a: &str, b: &str| if a.trim().is_empty() { b.to_string() } else { a.to_string() };
    let id = app.state::<build_library::Library>().add(&code, &pick(name, &pick(&authored, &pick(&own_name, page))), &pick(source, &link))?;
    build_library::notify(app);
    Ok(id)
}

#[tauri::command]
async fn pob_preview(app: AppHandle, code: String) -> CmdResult<build_library::Summary> {
    let (code, _, _) = to_code(&app, &[code], "").await?;
    pob::parse_code(&code).map(|b| build_library::Summary::of(&b)).map_err(|e| e.to_string())
}

// --- Keşfet (gerçek build'ler) ---

#[tauri::command]
async fn discover_list(app: AppHandle, d: State<'_, discover::Discover>, trade: State<'_, Arc<TradeClient>>) -> CmdResult<discover::Listing> {
    let l = d.list(&app, &trade.http).await;
    let (app, http) = (app.clone(), trade.http.clone());
    tauri::async_runtime::spawn(async move {
        app.state::<discover::Discover>().read_names(&app, &http).await;
    });
    Ok(l)
}

#[tauri::command]
async fn discover_get(app: AppHandle, d: State<'_, discover::Discover>, trade: State<'_, Arc<TradeClient>>, id: String) -> CmdResult<pob::Build> {
    d.get(&app, &trade.http, &id).await
}

/// Keşfet'teki build'i kütüphaneye ekler
#[tauri::command]
async fn discover_save(app: AppHandle, d: State<'_, discover::Discover>, trade: State<'_, Arc<TradeClient>>, id: String) -> CmdResult<String> {
    let code = d.code(&app, &trade.http, &id).await?;
    import_text(&app, &[code], "", &format!("https://pob.codes/b/{id}"), "").await
}

/// Panoda bir PoB kodu varsa (kod, özet, kütüphanede var mı). Metin olmayan
/// pano ve kod olmayan metin sessizce `None`.
#[tauri::command]
async fn clipboard_pob(app: AppHandle) -> Option<(String, build_library::Summary, bool)> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = arboard::Clipboard::new().ok()?.get_text().ok()?;
        let text = text.trim();
        if text.len() < 100 || text.len() > 4_000_000 || text.contains(' ') {
            return None;
        }
        let b = pob::parse_code(text).ok()?;
        let known = app.state::<build_library::Library>().contains(text);
        Some((text.to_string(), build_library::Summary::of(&b), known))
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn library_list(lib: State<build_library::Library>) -> build_library::Listing {
    lib.list()
}

#[tauri::command]
async fn library_add(app: AppHandle, code: String, name: Option<String>, source: Option<String>) -> CmdResult<String> {
    import_text(&app, &[code], name.as_deref().unwrap_or(""), source.as_deref().unwrap_or(""), "").await
}

#[tauri::command]
fn library_update(app: AppHandle, lib: State<build_library::Library>, id: String, name: String, source: String) -> CmdResult<()> {
    lib.update(&id, &name, &source)?;
    build_library::notify(&app);
    Ok(())
}

#[tauri::command]
fn library_delete(app: AppHandle, lib: State<build_library::Library>, id: String) -> CmdResult<()> {
    lib.delete(&id)?;
    build_library::notify(&app);
    Ok(())
}

#[tauri::command]
fn library_get(lib: State<build_library::Library>, id: String) -> CmdResult<pob::Build> {
    lib.get(&id)
}

#[tauri::command]
fn library_follow(app: AppHandle, lib: State<build_library::Library>, id: Option<String>) -> CmdResult<()> {
    lib.set_follow(id)?;
    build_library::notify(&app);
    Ok(())
}

#[tauri::command]
fn follow_info(lib: State<build_library::Library>) -> Option<build_library::FollowInfo> {
    lib.follow_info()
}

#[tauri::command]
async fn passive_tree(app: AppHandle, version: Option<String>) -> CmdResult<Arc<passive_tree::PassiveTree>> {
    passive_tree::get(&app, version.as_deref().unwrap_or(passive_tree::DEFAULT_VERSION)).await
}

#[tauri::command]
async fn tree_art(app: AppHandle, version: Option<String>) -> CmdResult<Arc<tree_art::ArtManifest>> {
    tree_art::prepare(&app, version.as_deref().unwrap_or(passive_tree::DEFAULT_VERSION)).await
}

#[tauri::command]
async fn asc_portrait(app: AppHandle, name: String) -> CmdResult<String> {
    tree_art::portrait(&app, &name).await
}

#[tauri::command]
async fn tree_center(app: AppHandle, version: Option<String>, name: String) -> CmdResult<String> {
    tree_art::center(&app, version.as_deref().unwrap_or(passive_tree::DEFAULT_VERSION), &name).await
}

#[tauri::command]
async fn gem_art(app: AppHandle, gems: Vec<tree_art::GemKey>) -> CmdResult<Vec<Option<tree_art::GemArt>>> {
    tree_art::gem_art(&app, gems).await
}

#[tauri::command]
fn campaign_state(tracker: State<campaign::CampaignTracker>) -> campaign::CampaignState {
    tracker.get()
}

/// Client.txt'den karakter istatistikleri (ilk çağrıda tüm log okunur,
/// sonrakilerde sadece yeni satırlar).
///
/// Arayüz, `setup` bitmeden çağırabilir; durumlar henüz yoksa çökmek yerine
/// "not-ready" döner (arayüz kısa süre sonra tekrar dener).
#[tauri::command]
async fn character_stats(app: AppHandle) -> Result<charlog::CharStats, String> {
    let (Some(settings), Some(cache)) = (
        app.try_state::<SettingsState>(),
        app.try_state::<Arc<charlog::CharLogState>>(),
    ) else {
        return Err("not-ready".into());
    };
    let configured = settings.get().client_log_path;
    let cache = cache.inner().clone();
    tauri::async_runtime::spawn_blocking(move || charlog::stats(&cache, &configured))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn hide_overlay(app: AppHandle) {
    overlay::hide(&app);
}

#[tauri::command]
fn game_focused() -> bool {
    game::foreground() == game::Foreground::Game
}

#[tauri::command]
fn has_poesessid() -> bool {
    secrets::get(secrets::POESESSID).is_some()
}

#[tauri::command]
fn set_poesessid(value: Option<String>) -> CmdResult<()> {
    match value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
        Some(v) => {
            // POESESSID 32 karakterlik hex bir değerdir.
            if v.len() != 32 || !v.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("invalid-poesessid".into());
            }
            secrets::set(secrets::POESESSID, &v)
        }
        None => {
            secrets::delete(secrets::POESESSID);
            Ok(())
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        // Ağaç ve gem dokuları: http://art.localhost/<yol>
        .register_asynchronous_uri_scheme_protocol("art", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            let path = req.uri().path().to_string();
            std::thread::spawn(move || responder.respond(tree_art::serve(&app, &path)));
        })
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    hotkeys::on_shortcut(app, shortcut, event.state)
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            app.manage(SettingsState::load(&handle));
            app.manage(Arc::new(HotkeyState::default()));
            let cache = app
                .path()
                .app_cache_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("exile-lens"));
            let trade = Arc::new(TradeClient::new(cache));
            app.manage(trade.clone());

            // Trade verisini, league listesini ve kurları arka planda ısıt
            // ki ilk fiyat kontrolü hızlı olsun.
            let configured = app.state::<SettingsState>().get().league;
            tauri::async_runtime::spawn(async move {
                let league = trade.resolve_league(&configured).await;
                let (data, _) = tokio::join!(trade.data(), trade.ninja.rates(&trade.http, &league));
                if let Err(e) = data {
                    log::warn!("trade verisi yüklenemedi: {e}");
                }
            });

            app.manage(discover::Discover::default());
            app.manage(market::MarketState::default());
            app.manage(trade::account::ListingsCache::default());
            app.manage(campaign::CampaignTracker::new());
            app.manage(Arc::new(charlog::CharLogState::default()));
            app.manage(Arc::new(route_widget::RouteState::load(&handle)));
            app.manage(build_library::Library::load(&handle));
            app.manage(passive_tree::TreeCache::default());
            app.manage(tree_art::ArtState::default());
            overlay::setup_route_widget(&handle);
            route_widget::spawn_hit_watcher(handle.clone());
            campaign::spawn_watcher(handle.clone());
            hotkeys::spawn_focus_watcher(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Ana pencere kapanınca uygulamayı tamamen kapat (overlay gizli kalmasın).
            if window.label() == overlay::ROUTE_LABEL {
                if let tauri::WindowEvent::Moved(pos) = event {
                    route_widget::on_moved(window.app_handle(), *pos);
                }
            }
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            trade_leagues,
            parse_item,
            price_check,
            hide_overlay,
            campaign_state,
            character_stats,
            account_listings,
            market,
            open_market_item,
            route_widget::route_get_layout,
            route_widget::route_report,
            route_widget::route_set_collapsed,
            route_widget::route_close,
            open_guide,
            pob_preview,
            discover_list,
            discover_get,
            discover_save,
            clipboard_pob,
            library_list,
            library_add,
            library_update,
            library_delete,
            library_get,
            library_follow,
            follow_info,
            passive_tree,
            tree_art,
            tree_center,
            asc_portrait,
            gem_art,
            game_focused,
            has_poesessid,
            set_poesessid,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
