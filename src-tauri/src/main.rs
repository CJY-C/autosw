#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use autosw::{
    automation::{
        runner::{Controller, Request as AutoRequest, Status as AutoStatus},
        task::Attempt,
    },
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

struct App {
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
            import_file,
            report,
            mark,
            export_csv,
            directory,
            auto_start,
            auto_status,
            auto_control,
            auto_history
        ])
        .run(tauri::generate_context!())
        .expect("AutoSW 启动失败");
}
