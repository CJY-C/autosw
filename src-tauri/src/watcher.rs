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
    _watch: RecommendedWatcher,
    _stop: mpsc::Sender<()>,
}
type Stamp = (SystemTime, u64);
fn stamp(p: &Path) -> Option<Stamp> {
    let m = p.symlink_metadata().ok()?;
    if !m.is_file() || !p.extension()?.eq_ignore_ascii_case("json") {
        return None;
    }
    Some((m.modified().ok()?, m.len()))
}
pub fn watch(
    root: &Path,
    mut consume: impl FnMut(Result<PathBuf>) + Send + 'static,
) -> Result<Monitor> {
    if !root.is_dir() {
        return Err("监控目录不存在".into());
    }
    let (tx, rx) = mpsc::channel();
    let (stop, done) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let _ = tx.send(event);
    })
    .map_err(err)?;
    watcher
        .watch(root, RecursiveMode::NonRecursive)
        .map_err(err)?;
    let paths = fs::read_dir(root)
        .map_err(err)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect::<Vec<_>>();
    thread::spawn(move || {
        let mut pending = HashMap::<PathBuf, (Stamp, Instant)>::new();
        let mut batch = paths;
        loop {
            if done.try_recv() != Err(mpsc::TryRecvError::Empty) {
                break;
            }
            for p in batch.drain(..) {
                if let Some(s) = stamp(&p) {
                    pending.insert(p, (s, Instant::now()));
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
                        ready.push((*s, p.clone()));
                        false
                    }
                    None => false,
                }
            });
            ready.sort();
            for (_, p) in ready {
                if done.try_recv() != Err(mpsc::TryRecvError::Empty) {
                    return;
                }
                consume(Ok(p))
            }
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Ok(e)) if e.kind.is_modify() || e.kind.is_create() => batch.extend(e.paths),
                Ok(Err(e)) => consume(Err(err(e))),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => (),
            }
        }
    });
    Ok(Monitor {
        _watch: watcher,
        _stop: stop,
    })
}
