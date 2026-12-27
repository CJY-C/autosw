#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use autosw::{
    score::{Config, CUTS},
    storage::{err, Account, Report, Store},
    watcher::{watch, Monitor},
    Result,
};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct App {
    db: Mutex<Store>,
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
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let db = Store::open(&dir.join("autosw.sqlite")).map_err(std::io::Error::other)?;
            let root = db.get("directory").map_err(std::io::Error::other)?;
            app.manage(App {
                db: Mutex::new(db),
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
            directory
        ])
        .run(tauri::generate_context!())
        .expect("AutoSW 启动失败");
}
