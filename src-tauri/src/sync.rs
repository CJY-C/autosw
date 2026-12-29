//! Diagnostics for the SWEX output directory. A running file watcher, a
//! responding plugin and an imported upgrade are three separate facts.
use crate::{
    review::millis,
    storage::{err, Store},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const PLUGIN: &[u8] = include_bytes!("../../swex/autosw-review.cjs");

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Profile,
    Single,
    Batch,
    Partial,
    Other,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Updated,
    Unchanged,
    Older,
    Ignored,
    Error,
    Cached,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Receipt {
    pub time: u64,
    pub kind: Kind,
    pub outcome: Outcome,
    pub(crate) account: String,
}

impl Receipt {
    pub(crate) fn new(path: &Path) -> Self {
        let live = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s.eq_ignore_ascii_case("live"));
        Self {
            time: 0,
            kind: if live { Kind::Unknown } else { Kind::Profile },
            outcome: Outcome::Error,
            account: String::new(),
        }
    }
}

#[derive(Default, Clone)]
pub struct Activity {
    profile: Option<Receipt>,
    live: Option<Receipt>,
    upgrade: Option<Receipt>,
}

impl Activity {
    pub fn record(&mut self, receipt: Receipt) {
        fn latest(slot: &mut Option<Receipt>, item: &Receipt) {
            if slot.as_ref().is_none_or(|r| r.time <= item.time) {
                *slot = Some(item.clone());
            }
        }
        if receipt.kind == Kind::Profile {
            latest(&mut self.profile, &receipt);
        } else {
            latest(&mut self.live, &receipt);
            if matches!(receipt.kind, Kind::Single | Kind::Batch | Kind::Partial) {
                latest(&mut self.upgrade, &receipt)
            }
        }
    }
}

#[derive(Serialize)]
pub struct Entry {
    pub time: u64,
    pub kind: Kind,
    pub outcome: Outcome,
    pub different: bool,
}

// This file is independent of the event stream. Treat every field as
// untrusted and never let a health signal change inventory or review state.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Delivery {
    Ready,
    Sent,
    Partial,
    Failed,
}

#[derive(Deserialize, Serialize)]
pub struct Pulse {
    version: u8,
    pub time: u64,
    pub activity: u64,
    pub upgrade: u64,
    pub outcome: Delivery,
    pub count: u8,
}

fn pulse(root: &Path) -> Option<Pulse> {
    let path = root.join(".autosw-review.status");
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 1024 {
        return None;
    }
    let p: Pulse = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let now = millis(SystemTime::now());
    ((1..=2).contains(&p.version)
        && p.time <= now + 1000
        && now.saturating_sub(p.time) <= 30_000
        && p.upgrade <= p.activity
        && p.activity <= p.time
        && p.count <= 30)
        .then_some(p)
}

pub fn plugin_dir(root: &Path) -> Option<PathBuf> {
    let dir = root.join("plugins");
    dir.symlink_metadata()
        .is_ok_and(|m| m.is_dir())
        .then_some(dir)
}

/// Called only by the explicit install button. An existing plugin is never
/// silently overwritten; updates go through the native Save As dialog.
pub fn install_plugin(root: &Path) -> Result<()> {
    let dir = plugin_dir(root).ok_or("当前目录没有 plugins 文件夹，请选择 SWEX 输出根目录")?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join("AutoSWReview.js"))
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "已存在 AutoSWReview.js，未覆盖。可在接入详情中另存。".into()
            } else {
                err(e)
            }
        })?;
    file.write_all(PLUGIN).map_err(err)?;
    file.sync_all().map_err(err)
}

#[derive(Serialize)]
pub struct Health {
    pub root: &'static str,
    pub live_dir: bool,
    pub plugin: &'static str,
    pub pulse: Option<Pulse>,
    pub profile: Option<Entry>,
    pub live: Option<Entry>,
    pub upgrade: Option<Entry>,
}

pub fn health(path: &Path, activity: &Activity, account: &str) -> Health {
    let entry = |r: &Receipt| Entry {
        time: r.time,
        kind: r.kind,
        outcome: r.outcome,
        different: !r.account.is_empty() && r.account != account,
    };
    let plugins = plugin_dir(path);
    let root = if !path.is_dir() {
        "unavailable"
    } else if path
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("live") || s.eq_ignore_ascii_case("profile saves"))
    {
        "child"
    } else if plugins.is_none() {
        "unconfirmed"
    } else {
        "root"
    };
    let plugin = match plugins.map(|p| p.join("AutoSWReview.js")) {
        Some(file)
            if file
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == PLUGIN.len() as u64)
                && fs::read(&file).is_ok_and(|data| data == PLUGIN) =>
        {
            "current"
        }
        Some(file) if file.try_exists().unwrap_or(true) => "different",
        _ => "missing",
    };
    Health {
        root,
        live_dir: path
            .join("live")
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir()),
        plugin,
        pulse: pulse(path),
        profile: activity.profile.as_ref().map(entry),
        live: activity.live.as_ref().map(entry),
        upgrade: activity.upgrade.as_ref().map(entry),
    }
}

impl Store {
    /// Persist just the receipt alongside the existing deduplication stamp.
    /// Reopening the app must not replay upgrades or erase the last diagnosis.
    pub fn observe(&self, path: &Path) -> (Receipt, Result<bool>) {
        let mut info = Receipt::new(path);
        let result = (|| {
            let meta = path.metadata().map_err(err)?;
            let modified = meta.modified().map_err(err)?;
            info.time = millis(modified);
            let key = format!("stamp:{}", path.display());
            let stamp = format!("{modified:?}-{}", meta.len());
            if let Some(previous) = self.get(&key)? {
                if previous == stamp {
                    // v0.4.0 only stored the stamp, not the action.
                    info.outcome = Outcome::Cached;
                    return Ok(false);
                }
                if let Ok((saved, receipt)) = serde_json::from_str::<(String, Receipt)>(&previous) {
                    if saved == stamp {
                        info = receipt;
                        return Ok(false);
                    }
                }
            }
            let (account, changed) = self.import_record(path, &mut info)?;
            info.outcome = if changed {
                Outcome::Updated
            } else if account.is_empty() {
                Outcome::Ignored
            } else if info.time < self.book(&account)?.baseline {
                Outcome::Older
            } else {
                Outcome::Unchanged
            };
            if !account.is_empty() {
                info.account = account;
            }
            self.put(&key, &serde_json::to_string(&(stamp, &info)).map_err(err)?)?;
            Ok(changed)
        })();
        (info, result)
    }
}
