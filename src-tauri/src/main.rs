#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use autosw::{
    automation::{
        runner::{Controller, Request as AutoRequest, Status as AutoStatus},
        task::Attempt,
    },
    review::Pick,
    score::{Config, CUTS},
    storage::{err, Account, Report, Store},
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
    db: Arc<Mutex<Store>>,
    controller: Controller,
    monitor: Mutex<Option<Monitor>>,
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
        window.set_always_on_top(true).map_err(err)?;
    } else if let Some(previous) = normal.as_ref() {
        window.set_always_on_top(false).map_err(err)?;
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
        Some(watch(path.as_ref(), move |file| {
            let result = file.and_then(|p| {
                let state = handle.state::<App>();
                let db = state.store()?;
                let meta = p.metadata().map_err(err)?;
                let key = format!("stamp:{}", p.display());
                let stamp = format!("{:?}-{}", meta.modified().map_err(err)?, meta.len());
                if db.get(&key)?.as_ref() == Some(&stamp) {
                    return Ok(false);
                }
                let (_, changed) = db.import(&p)?;
                db.put(&key, &stamp)?;
                Ok(changed)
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
        })?)
    };
    state.store()?.put("directory", &path)?;
    *guard = monitor;
    Ok(())
}
#[tauri::command]
async fn identify_review(
    state: State<'_, App>,
    account: String,
    revision: u64,
    reading: autosw::automation::vision::Reading,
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
fn stop_review(state: State<App>, account: String, number: u64) -> Result<()> {
    state.store()?.stop_review(&account, number)
}
#[tauri::command]
async fn save_review_plugin(app: AppHandle) -> Result<bool> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("SWEX JavaScript", &["js"])
        .set_file_name("AutoSWReview.js")
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(err)?;
    if path.file_name().and_then(|p| p.to_str()) != Some("AutoSWReview.js") {
        return Err("请使用默认文件名 AutoSWReview.js".into());
    }
    fs::write(path, include_bytes!("../../swex/autosw-review.cjs")).map_err(err)?;
    Ok(true)
}
#[tauri::command]
fn auto_start(app: AppHandle, state: State<App>, request: AutoRequest) -> Result<()> {
    state.controller.start(
        state.db.clone(),
        app.path().app_data_dir().map_err(err)?,
        request,
    )
}
#[tauri::command]
fn auto_control(state: State<App>, op: String) -> Result<()> {
    state.controller.control(&op)
}
#[tauri::command]
fn auto_status(state: State<App>) -> Result<AutoStatus> {
    state.controller.status()
}
#[tauri::command]
fn auto_history(state: State<App>, account: String) -> Result<Vec<Attempt>> {
    let db = state.store()?;
    db.audit(&account, &db.report(&account, None)?)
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
                db: Arc::new(Mutex::new(db)),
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
            mark,
            export_csv,
            directory,
            plan_review,
            identify_review,
            stop_review,
            save_review_plugin,
            auto_start,
            auto_status,
            auto_control,
            auto_history
        ])
        .run(tauri::generate_context!())
        .expect("AutoSW 启动失败");
}
