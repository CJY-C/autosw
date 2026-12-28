use crate::{storage::err, Result};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime},
};

pub struct Monitor {
    rescan: mpsc::Sender<()>,
}
impl Monitor {
    pub fn rescan(&self) -> Result<()> {
        self.rescan
            .send(())
            .map_err(|_| "目录监听已停止，请重新选择目录".into())
    }
}
type Stamp = (SystemTime, u64);
fn stamp(p: &Path) -> Option<Stamp> {
    let m = p.symlink_metadata().ok()?;
    if !m.is_file() || !p.extension()?.eq_ignore_ascii_case("json") {
        return None;
    }
    Some((m.modified().ok()?, m.len()))
}
fn files(root: &Path) -> Result<Vec<PathBuf>> {
    Ok(fs::read_dir(root)
        .map_err(err)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect())
}
fn add_live(watcher: &mut RecommendedWatcher, live: &Path) -> Result<Vec<PathBuf>> {
    if !live.symlink_metadata().is_ok_and(|s| s.is_dir()) {
        return Ok(vec![]);
    }
    watcher
        .watch(live, RecursiveMode::NonRecursive)
        .map_err(err)?;
    files(live)
}
pub fn watch(
    root: &Path,
    mut consume: impl FnMut(Result<PathBuf>) + Send + 'static,
) -> Result<Monitor> {
    if !root.is_dir() {
        return Err("监控目录不存在".into());
    }
    let (tx, rx) = mpsc::channel();
    let (rescan, commands) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let _ = tx.send(event);
    })
    .map_err(err)?;
    watcher
        .watch(root, RecursiveMode::NonRecursive)
        .map_err(err)?;
    // Only the direct profile directory and its SWEX live/ child. An
    // unrelated folder (in particular plugins/ or backups/) is never read.
    let live = root.join("live");
    let mut paths = files(root)?;
    let root = root.to_path_buf();
    paths.retain(|p| p != &live);
    let mut attached = live.symlink_metadata().is_ok_and(|s| s.is_dir());
    paths.extend(add_live(&mut watcher, &live)?);
    thread::spawn(move || {
        let mut pending = HashMap::<PathBuf, (Stamp, Instant)>::new();
        let mut processed = HashMap::new();
        let mut checked = Instant::now();
        let mut again = false;
        let mut batch = paths;
        loop {
            let requested = match commands.try_recv() {
                Ok(()) => true,
                Err(mpsc::TryRecvError::Disconnected) => break,
                Err(mpsc::TryRecvError::Empty) => again,
            };
            again = false;
            // Windows can coalesce notifications and miss the first file in a
            // freshly created live directory. Reconcile metadata, not JSON.
            if requested || checked.elapsed() >= Duration::from_secs(15) {
                checked = Instant::now();
                if requested {
                    processed.clear();
                }
                processed.retain(|p: &PathBuf, _| p.is_file());
                match files(&root) {
                    Ok(paths) => batch.extend(paths),
                    Err(e) => consume(Err(e)),
                }
                if live.symlink_metadata().is_ok_and(|s| s.is_dir()) {
                    match files(&live) {
                        Ok(paths) => batch.extend(paths),
                        Err(e) => consume(Err(e)),
                    }
                } else {
                    attached = false;
                }
            }
            for p in batch.drain(..) {
                if p == live {
                    // Windows also notifies the parent when a child is written.
                    // Do not repeatedly rescan the entire live history.
                    if attached && live.symlink_metadata().is_ok_and(|s| s.is_dir()) {
                        continue;
                    }
                    let _ = watcher.unwatch(&live);
                    match add_live(&mut watcher, &live) {
                        Ok(paths) => {
                            attached = live.symlink_metadata().is_ok_and(|s| s.is_dir());
                            for file in paths {
                                if let Some(s) = stamp(&file) {
                                    pending.insert(file, (s, Instant::now()));
                                }
                            }
                        }
                        Err(e) => consume(Err(e)),
                    }
                } else if let Some(s) = stamp(&p) {
                    if processed.get(&p) != Some(&s)
                        && pending.get(&p).is_none_or(|(old, _)| *old != s)
                    {
                        pending.insert(p, (s, Instant::now()));
                    }
                } else {
                    processed.remove(&p);
                }
            }
            let mut ready = vec![];
            pending.retain(|p, (s, since)| {
                if since.elapsed() < Duration::from_millis(800) {
                    return true;
                }
                match stamp(p) {
                    Some(fresh) if fresh != *s => {
                        *s = fresh;
                        *since = Instant::now();
                        true
                    }
                    Some(_) => {
                        ready.push((s.0, p.parent() == Some(live.as_path()), p.clone(), *s));
                        false
                    }
                    None => false,
                }
            });
            ready.sort();
            for (_, _, p, s) in ready {
                match commands.try_recv() {
                    Ok(()) => again = true,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                    Err(mpsc::TryRecvError::Empty) => (),
                }
                processed.insert(p.clone(), s);
                consume(Ok(p))
            }
            match rx.recv_timeout(Duration::from_millis(150)) {
                Ok(Ok(e)) if e.kind.is_remove() || e.kind.is_create() || e.kind.is_modify() => {
                    if e.paths.contains(&live)
                        && (e.kind.is_remove()
                            || e.kind.is_create()
                            || matches!(
                                e.kind,
                                notify::EventKind::Modify(notify::event::ModifyKind::Name(_))
                            ))
                    {
                        attached = false;
                    }
                    batch.extend(e.paths)
                }
                Ok(Err(e)) => consume(Err(err(e))),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => (),
            }
        }
    });
    Ok(Monitor { rescan })
}
