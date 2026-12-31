#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use autosw::{
    review::Pick,
    score::{Config, CUTS},
    screen::{Controller, Status as ScreenStatus},
    storage::{err, Account, Report, RulePreview, Store},
    sync::{self, Activity, Health},
    watcher::{watch, Monitor},
    Result,
};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct WindowSize {
    size: tauri::PhysicalSize<u32>,
    position: tauri::PhysicalPosition<i32>,
    maximized: bool,
}
struct App {
    normal_window: Mutex<Option<WindowSize>>,
    db: Mutex<Store>,
    controller: Controller,
    monitor: Mutex<Option<ActiveDirectory>>,
}
struct ActiveDirectory {
    watcher: Monitor,
    root: PathBuf,
    activity: Arc<Mutex<Activity>>,
}
impl App {
    fn store(&self) -> Result<std::sync::MutexGuard<'_, Store>> {
        self.db.lock().map_err(err)
    }
}
#[tauri::command]
async fn review_compact(window: tauri::Window, state: State<'_, App>, enabled: bool) -> Result<()> {
    let mut normal = state.normal_window.lock().map_err(err)?;
    if enabled {
        if normal.is_some() {
            return Ok(());
        }
        let previous = WindowSize {
            size: window.inner_size().map_err(err)?,
            position: window.outer_position().map_err(err)?,
            maximized: window.is_maximized().map_err(err)?,
        };
        if previous.maximized {
            window.unmaximize().map_err(err)?
        }
        *normal = Some(previous);
        window
            .set_min_size(Some(tauri::LogicalSize::new(460., 420.)))
            .map_err(err)?;
        window
            .set_size(tauri::LogicalSize::new(540., 680.))
            .map_err(err)?;
    } else if let Some(previous) = normal.as_ref() {
        window
            .set_min_size(Some(tauri::LogicalSize::new(960., 660.)))
            .map_err(err)?;
        if previous.maximized {
            window.maximize().map_err(err)?
        } else {
            window.set_size(previous.size).map_err(err)?;
            window.set_position(previous.position).map_err(err)?
        }
        *normal = None;
    }
    Ok(())
}
#[tauri::command]
fn status(
    state: State<App>,
) -> Result<(Vec<Account>, Option<String>, bool, Config, [[f64; 5]; 2])> {
    let running = state.monitor.lock().map_err(err)?.is_some();
    let db = state.store()?;
    Ok((
        db.accounts()?,
        db.get("directory")?.filter(|s| !s.is_empty()),
        running,
        Config::default(),
        CUTS,
    ))
}
#[tauri::command]
async fn import_file(state: State<'_, App>, path: PathBuf) -> Result<(String, bool)> {
    state.store()?.import(&path)
}
#[tauri::command]
async fn report(state: State<'_, App>, account: String, config: Option<Config>) -> Result<Report> {
    state.store()?.report(&account, config)
}
#[tauri::command]
async fn rta_track(
    state: State<'_, App>,
    account: String,
    revision: u64,
    value: Option<autosw::rta::Tracking>,
) -> Result<()> {
    state.store()?.set_tracking(&account, revision, value)
}
#[tauri::command]
async fn rta_plan(
    state: State<'_, App>,
    account: String,
    revision: u64,
    request: autosw::rta::Request,
) -> Result<autosw::rta::Plan> {
    let data = state.store()?.rta_snapshot(&account, revision)?;
    // Do not hold the SQLite lock during the CPU-bound search.
    tauri::async_runtime::spawn_blocking(move || data.plan(request))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn rta_wishes(
    state: State<'_, App>,
    account: String,
    revision: u64,
    input: autosw::rta::WishRequest,
) -> Result<autosw::rta::WishList> {
    let data = state.store()?.rta_snapshot(&account, revision)?;
    tauri::async_runtime::spawn_blocking(move || data.wishes(input))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn preview_rules(
    state: State<'_, App>,
    account: String,
    config: Config,
) -> Result<RulePreview> {
    state.store()?.preview_rules(&account, config)
}
#[tauri::command]
fn mark(state: State<App>, account: String, ids: Vec<String>) -> Result<()> {
    state.store()?.put(
        &format!("marks:{account}"),
        &serde_json::to_string(&ids).map_err(err)?,
    )
}
#[tauri::command]
async fn export_csv(app: AppHandle, content: String) -> Result<()> {
    if let Some(file) = app
        .dialog()
        .file()
        .add_filter("CSV", &["csv"])
        .set_file_name("AutoSW.csv")
        .blocking_save_file()
    {
        let path = file.into_path().map_err(err)?;
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
        {
            return Err("文件扩展名应为 .csv".into());
        }
        fs::write(path, format!("\u{feff}{content}")).map_err(err)?;
    }
    Ok(())
}
#[tauri::command]
fn directory(app: AppHandle, path: String) -> Result<()> {
    let state = app.state::<App>();
    let mut guard = state.monitor.lock().map_err(err)?;
    let handle = app.clone();
    let monitor = if path.is_empty() {
        None
    } else {
        let activity = Arc::new(Mutex::new(Activity::default()));
        let log = activity.clone();
        let watcher = watch(path.as_ref(), move |file| {
            let result = file.and_then(|p| {
                let state = handle.state::<App>();
                let db = state.store()?;
                let (receipt, result) = db.observe(&p);
                log.lock().map_err(err)?.record(receipt);
                result
            });
            match result {
                Ok(true) => {
                    let _ = handle.emit("refresh", ());
                }
                Err(e) => {
                    let _ = handle.emit("import-error", e);
                }
                _ => (),
            }
        })?;
        Some(ActiveDirectory {
            watcher,
            root: PathBuf::from(&path),
            activity,
        })
    };
    state.store()?.put("directory", &path)?;
    *guard = monitor;
    Ok(())
}
#[tauri::command]
async fn sync_health(state: State<'_, App>, account: String) -> Result<Health> {
    let (root, activity) = {
        let guard = state.monitor.lock().map_err(err)?;
        let dir = guard.as_ref().ok_or("目录监听未开启")?;
        let activity = dir.activity.lock().map_err(err)?.clone();
        (dir.root.clone(), activity)
    };
    Ok(sync::health(&root, &activity, &account))
}
#[tauri::command]
fn rescan(state: State<App>) -> Result<()> {
    let guard = state.monitor.lock().map_err(err)?;
    guard.as_ref().ok_or("目录监听未开启")?.watcher.rescan()
}
#[tauri::command]
async fn identify_review(
    state: State<'_, App>,
    account: String,
    revision: u64,
    reading: autosw::screen::vision::Reading,
) -> Result<autosw::review::Identified> {
    state.store()?.identify_review(&account, revision, &reading)
}
#[tauri::command]
fn plan_review(
    state: State<App>,
    account: String,
    revision: u64,
    goal: i64,
    picks: Vec<Pick>,
) -> Result<()> {
    state.store()?.plan_review(&account, revision, goal, &picks)
}
#[tauri::command]
fn release_buyback(state: State<App>, account: String, id: String, revision: u64) -> Result<()> {
    state.store()?.release_buyback(&account, &id, revision)
}
#[tauri::command]
fn stop_review(state: State<App>, account: String, number: u64) -> Result<()> {
    state.store()?.stop_review(&account, number)
}
#[tauri::command]
fn advance_review(
    state: State<App>,
    account: String,
    revision: u64,
    number: u64,
    picks: Vec<Pick>,
) -> Result<()> {
    state
        .store()?
        .advance_review(&account, revision, number, &picks)
}
#[tauri::command]
async fn record_screen(
    state: State<'_, App>,
    account: String,
    revision: u64,
    number: u64,
    reading: autosw::screen::vision::Reading,
) -> Result<bool> {
    let status = state.controller.status()?;
    if !status.running || status.account != account || status.reading.as_ref() != Some(&reading) {
        return Err("画面已变化，请停在符文详情或结果上".into());
    }
    state
        .store()?
        .record_screen(&account, revision, number, &reading)
}
#[tauri::command]
fn install_review_plugin(state: State<App>, folder: String) -> Result<()> {
    let guard = state.monitor.lock().map_err(err)?;
    let dir = guard
        .as_ref()
        .filter(|dir| dir.root == std::path::Path::new(&folder))
        .ok_or("目录已经变化，请重新核对插件位置")?;
    sync::install_plugin(&dir.root)
}
#[tauri::command]
async fn save_review_plugin(app: AppHandle) -> Result<bool> {
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("SWEX JavaScript", &["js"])
        .set_file_name("AutoSWReview.js");
    if let Some(plugins) = app
        .state::<App>()
        .monitor
        .lock()
        .map_err(err)?
        .as_ref()
        .and_then(|dir| sync::plugin_dir(&dir.root))
    {
        dialog = dialog.set_directory(plugins);
    }
    let Some(path) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let path = path.into_path().map_err(err)?;
    if path.file_name().and_then(|p| p.to_str()) != Some("AutoSWReview.js") {
        return Err("请使用默认文件名 AutoSWReview.js".into());
    }
    fs::write(path, sync::PLUGIN).map_err(err)?;
    Ok(true)
}
#[tauri::command]
fn screen_start(state: State<App>, account: String) -> Result<()> {
    state.controller.start(account)
}
#[tauri::command]
fn screen_stop(state: State<App>) -> Result<()> {
    state.controller.stop()
}
#[tauri::command]
fn screen_status(state: State<App>) -> Result<ScreenStatus> {
    state.controller.status()
}
#[tauri::command]
async fn focus_results(window: tauri::Window) -> Result<()> {
    window.show().map_err(err)?;
    if window.is_minimized().map_err(err)? {
        window.unminimize().map_err(err)?;
    }
    if window.set_focus().is_err() || !window.is_focused().unwrap_or(false) {
        window
            .request_user_attention(Some(tauri::UserAttentionType::Informational))
            .map_err(err)?;
    }
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let db = Store::open(&dir.join("autosw.sqlite")).map_err(std::io::Error::other)?;
            let root = db.get("directory").map_err(std::io::Error::other)?;
            app.manage(App {
                normal_window: Mutex::default(),
                db: Mutex::new(db),
                controller: Controller::default(),
                monitor: Mutex::new(None),
            });
            if let Some(path) = root {
                let _ = directory(app.handle().clone(), path);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            review_compact,
            import_file,
            report,
            preview_rules,
            rta_plan,
            rta_wishes,
            rta_track,
            mark,
            export_csv,
            directory,
            sync_health,
            rescan,
            plan_review,
            identify_review,
            record_screen,
            advance_review,
            stop_review,
            release_buyback,
            save_review_plugin,
            install_review_plugin,
            screen_start,
            screen_stop,
            screen_status,
            focus_results
        ])
        .run(tauri::generate_context!())
        .expect("AutoSW 启动失败");
}
