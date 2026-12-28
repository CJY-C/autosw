#[cfg(windows)]
use super::windows::{hotkeys, Apartment, Game};
use super::{
    task::*,
    vision::{Frame, Reading, ReviewQuote},
};
use crate::{
    storage::{err, Store},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering::SeqCst},
        Arc, Mutex,
    },
    thread::{sleep, spawn},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[cfg(not(windows))]
mod unsupported {
    use super::*;
    pub struct Game;
    pub struct Apartment;
    pub fn hotkeys() -> (bool, bool) {
        (false, false)
    }
    impl Apartment {
        pub fn new() -> Result<Self> {
            Err("仅支持 Windows Steam".into())
        }
    }
    impl Game {
        pub fn is_foreground_game() -> bool {
            false
        }
        pub fn inspect_frame(&self) -> Result<Option<Frame>> {
            unreachable!()
        }
        pub fn bind() -> Result<Self> {
            Err("仅支持 Windows Steam".into())
        }
        pub fn guard(&self) -> Result<()> {
            Err("仅支持 Windows Steam".into())
        }
        pub fn read(&self, _: bool) -> Result<Frame> {
            unreachable!()
        }
        pub fn digits(&self, _: u16, _: impl Fn() -> bool) -> Result<()> {
            unreachable!()
        }
        pub fn input(&self, _: i32, _: i32, _: i32, _: impl Fn() -> bool) -> Result<()> {
            unreachable!()
        }
    }
}
#[cfg(not(windows))]
use unsupported::*;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Mode {
    Preview,
    Inspect,
    Rehearse,
    Auto,
    Run,
}
#[derive(Deserialize)]
pub struct Request {
    account: String,
    ids: Vec<String>,
    budget: u64,
    floor: u64,
    advanced: bool,
    exact: bool,
    mode: Mode,
    debug: bool,
}
#[derive(Clone, Debug, PartialEq)]
struct Batch {
    account: String,
    ids: Vec<String>,
    budget: u64,
    floor: u64,
    advanced: bool,
    exact: bool,
    snapshot: i64,
    revision: u64,
    config: Option<String>,
}
#[derive(Default, Clone, Serialize)]
pub struct Status {
    pub running: bool,
    pub paused: bool,
    pub account: String,
    pub mode: String,
    pub message: String,
    pub stage: String,
    pub preview: String,
    pub spent: u64,
    pub estimates: Vec<Estimate>,
    pub initial: Option<u64>,
    pub done: Vec<String>,
    pub logs: Vec<String>,
    pub current: Option<String>,
    pub ready: bool,
    pub diagnostics: String,
    pub reading: Option<Reading>,
    pub review_quote: Option<ReviewQuote>,
}
#[derive(Default)]
struct Inner {
    view: Status,
    permit: Option<(Batch, Instant)>,
}
#[derive(Clone, Default)]
pub struct Controller {
    inner: Arc<Mutex<Inner>>,
    control: Arc<AtomicU8>,
}
const RUN: u8 = 0;
const PAUSE: u8 = 1;
const STOP: u8 = 2;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Controller {
    pub fn status(&self) -> Result<Status> {
        let i = self.inner.lock().map_err(err)?;
        let mut v = i.view.clone();
        v.ready = i
            .permit
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(900));
        v.paused = v.running && self.control.load(SeqCst) == PAUSE;
        Ok(v)
    }
    fn update(&self, f: impl FnOnce(&mut Status)) {
        if let Ok(mut i) = self.inner.lock() {
            f(&mut i.view)
        }
    }
    fn log(&self, msg: &str) {
        self.update(|s| {
            s.message = msg.into();
            s.logs.insert(0, format!("{} · {msg}", now()));
            s.logs.truncate(160);
        })
    }
    pub fn control(&self, op: &str) -> Result<()> {
        match op {
            "stop" => self.control.store(STOP, SeqCst),
            "stop_inspect" => {
                let i = self.inner.lock().map_err(err)?;
                if i.view.mode == "Inspect" {
                    self.control.store(STOP, SeqCst)
                }
            }
            "pause" => {
                let _ = self.control.compare_exchange(RUN, PAUSE, SeqCst, SeqCst);
            }
            "resume" => {
                let _ = self.control.compare_exchange(PAUSE, RUN, SeqCst, SeqCst);
            }
            _ => return Err("未知控制命令".into()),
        }
        Ok(())
    }
    pub fn start(&self, db: Arc<Mutex<Store>>, dir: PathBuf, r: Request) -> Result<()> {
        if !cfg!(windows) {
            return Err("请使用 Windows Steam 版运行自动化".into());
        }
        let (mut task, batch) = {
            let d = db.lock().map_err(err)?;
            let report = d.report(&r.account, None)?;
            let batch = Batch {
                account: r.account.clone(),
                ids: r.ids.clone(),
                budget: r.budget,
                floor: r.floor,
                advanced: r.advanced,
                exact: r.exact,
                snapshot: d.snapshot(&r.account)?,
                revision: report.review.revision,
                config: d.get(&format!("config:{}", r.account))?,
            };
            let task = if matches!(r.mode, Mode::Preview | Mode::Inspect) {
                None
            } else {
                if d.audit(&r.account, &report)?
                    .iter()
                    .any(|a| r.ids.contains(&a.id) && a.reconciliation != "已核对")
                {
                    return Err("目标仍有待核对记录，请先重新导出".into());
                }
                if r.floor > 9_999_999_999 {
                    return Err("蓝水保留额无效".into());
                }
                let mut t = Task::new(report, &r.ids, r.budget, r.mode != Mode::Run)?;
                t.floor = r.floor;
                t.advanced = r.advanced || r.exact;
                t.exact = r.exact;
                Some(t)
            };
            (task, batch)
        };
        let mut inner = self.inner.lock().map_err(err)?;
        if inner.view.running {
            return Err("已有运行中的任务".into());
        }
        if r.mode == Mode::Run
            && !inner.permit.as_ref().is_some_and(|(key, time)| {
                key == &batch && time.elapsed() < Duration::from_secs(900)
            })
        {
            return Err("请先用相同账号、快照、勾选顺序、预算及规则完成演练".into());
        }
        if r.mode == Mode::Run {
            task.as_mut()
                .ok_or("缺少演练任务")?
                .bind_plan(inner.view.initial, &inner.view.estimates)?;
        }
        inner.permit = None;
        inner.view = Status {
            running: true,
            account: r.account.clone(),
            mode: format!("{:?}", r.mode),
            ..Default::default()
        };
        self.control.store(RUN, SeqCst);
        let worker = self.clone();
        spawn(move || {
            let signal = worker.control.clone();
            let watch = spawn(move || {
                let mut held = false;
                while signal.load(SeqCst) != STOP {
                    let (pause, stop) = hotkeys();
                    if stop {
                        signal.store(STOP, SeqCst);
                        break;
                    }
                    if pause && !held {
                        let _ = signal.fetch_update(SeqCst, SeqCst, |c| {
                            if c == STOP {
                                None
                            } else {
                                Some(c ^ 1)
                            }
                        });
                    }
                    held = pause;
                    sleep(Duration::from_millis(25));
                }
            });
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                worker.run(&db, &dir, &r, &batch, task)
            }))
            .unwrap_or_else(|_| Err("任务异常中断，禁止自动恢复".into()));
            worker.control.store(STOP, SeqCst);
            let _ = watch.join();
            if let Err(e) = &result {
                worker.log(&format!("已停止 · {e}"))
            }
            if let Ok(mut i) = worker.inner.lock() {
                i.view.running = false;
                if result == Ok(true) && r.mode == Mode::Rehearse {
                    i.permit = Some((batch, Instant::now()))
                }
            }
        });
        Ok(())
    }
    fn inspect(&self, game: &Game) -> Result<bool> {
        // No debug capture, input, database writes or payment paths here.
        let start = Instant::now();
        let mut last = None;
        let mut last_quote = None;
        while self.control.load(SeqCst) != STOP && start.elapsed() < Duration::from_secs(1800) {
            if self.control.load(SeqCst) == PAUSE {
                last = None;
                last_quote = None;
                self.update(|s| {
                    s.reading = None;
                    s.review_quote = None;
                });
                sleep(Duration::from_millis(100));
                continue;
            }
            let Some(frame) = game.inspect_frame()? else {
                last = None;
                last_quote = None;
                self.update(|s| {
                    s.reading = None;
                    s.review_quote = None;
                    s.stage.clear();
                    s.message = "已暂停读屏，切回游戏自动继续".into();
                });
                sleep(Duration::from_millis(200));
                continue;
            };
            let current = frame
                .batch_reading()
                .map(|r| ("批量结果", r))
                .or_else(|| frame.review_detail().map(|r| ("符文详情", r)));
            let quote = frame.review_quote();
            let stable = current.as_ref().filter(|_| last == current);
            self.update(|s| {
                s.review_quote = quote.clone().filter(|_| last_quote == quote);
                s.stage = stable.map_or("", |p| p.0).to_owned();
                s.reading = stable.map(|p| p.1.clone());
                s.message = if let Some((name, read)) = stable {
                    format!("{name} · {} +{}", read.title, read.level)
                } else if current.is_some() || quote != last_quote {
                    "正在核对两帧属性…".into()
                } else {
                    frame.review_status()
                };
            });
            last = current;
            last_quote = quote;
            sleep(Duration::from_millis(280));
        }
        self.log("只读核对已结束");
        Ok(false)
    }
    fn run(
        &self,
        db: &Mutex<Store>,
        dir: &std::path::Path,
        r: &Request,
        batch: &Batch,
        mut task: Option<Task>,
    ) -> Result<bool> {
        let _apt = Apartment::new()?;
        if r.mode == Mode::Inspect {
            self.update(|s| s.message = "请切回游戏，自动开始读屏".into());
            for _ in 0..300 {
                if self.control.load(SeqCst) == STOP {
                    return Ok(false);
                }
                if Game::is_foreground_game() {
                    let game = Game::bind()?;
                    return self.inspect(&game);
                }
                sleep(Duration::from_millis(200));
            }
            return Err("未切到游戏，读屏已停止".into());
        }
        for i in (1..=5).rev() {
            self.update(|s| s.message = format!("{i} 秒后绑定，请切到游戏前台"));
            sleep(Duration::from_secs(1));
            if self.control.load(SeqCst) == STOP {
                return Err("已取消".into());
            }
        }
        let game = Game::bind()?;
        self.log("已连接 Windows 游戏窗口");
        let start = Instant::now();
        let mut paying = r.mode == Mode::Run;
        let mut waits = 0;
        let mut preview = Instant::now();
        let mut seq = 0;
        let debug_dir = dir.join("captures").join(now().to_string());
        loop {
            if self.control.load(SeqCst) == STOP {
                return Err("收到停止请求".into());
            }
            game.guard()?;
            if self.control.load(SeqCst) == PAUSE {
                sleep(Duration::from_millis(100));
                continue;
            }
            if start.elapsed() > Duration::from_secs(if task.is_none() { 60 } else { 3600 }) {
                return Err("会话到时".into());
            }
            let f = game.read(true)?;
            let page = f.page();
            if seq == 0
                || preview.elapsed() > Duration::from_millis(750)
                || task.is_none()
                || page == super::vision::Page::Unknown
            {
                let image = f.preview()?;
                let diag = f.summary();
                self.update(|s| {
                    s.preview = image;
                    s.diagnostics = diag;
                });
                preview = Instant::now();
            }
            if r.debug && seq < 20 {
                fs::create_dir_all(&debug_dir).map_err(err)?;
                fs::write(debug_dir.join(format!("{seq:02}.png")), f.png(1)?).map_err(err)?;
                fs::write(
                    debug_dir.join(format!("{seq:02}.json")),
                    serde_json::to_vec(&f.words).map_err(err)?,
                )
                .map_err(err)?;
            }
            seq += 1;
            let Some(t) = &mut task else {
                self.update(|s| s.message = format!("只读预览 · {page:?}"));
                if seq >= 40 {
                    self.log("只读预览结束");
                    return Ok(false);
                }
                sleep(Duration::from_millis(500));
                continue;
            };
            if self.control.load(SeqCst) != RUN {
                continue;
            }
            let action = t.step(&f).map_err(|e| format!("{} · {e}", t.stage()))?;
            self.update(|s| {
                s.estimates = t.estimates.clone();
                s.spent = t.spent;
                s.initial = t.initial;
                s.done = t.done.clone();
                s.stage = t.stage();
                s.current = t.current()
            });
            if action == Action::Wait {
                waits += 1;
                if waits > 12 {
                    return Err("未能核对强化结果，请重新导出，禁止重试".into());
                }
                sleep(Duration::from_millis(250));
                continue;
            }
            waits = 0;
            self.log(&format!("{page:?} · {}", t.message));
            if action == Action::Finish {
                if r.mode == Mode::Auto && !paying && t.queue.is_empty() {
                    let rehearsal = task.take().ok_or("缺少演练任务")?;
                    task = Some(rehearsal.after_rehearsal(&batch.ids)?);
                    paying = true;
                    self.log("已核实全队报价，开始按演练结果自动强化");
                    self.update(|v| {
                        v.mode = "Run".into();
                        v.done.clear();
                        v.spent = 0
                    });
                    continue;
                }
                return Ok(t.queue.is_empty());
            }
            let d = db.lock().map_err(err)?;
            if d.snapshot(&r.account)? != batch.snapshot
                || d.book(&r.account)?.revision() != batch.revision
            {
                return Err("收到仓库更新，请重新核对".into());
            }
            if let Action::Record(ref g) = action {
                d.record(&r.account, &g.id, g.clone(), t.message.clone())?
            }
            let (x, y, wheel) = match &action {
                Action::Digits(n) => {
                    drop(d);
                    let fresh = game.read(false)?;
                    if !r.exact
                        || page != super::vision::Page::Number
                        || !fresh.number_overlay()
                        || !f.same_destination(&fresh, 1295, 988)
                    {
                        return Err("未核实搜索输入框".into());
                    }
                    game.digits(*n, || self.control.load(SeqCst) == RUN)?;
                    continue;
                }
                Action::Click(x, y) => (*x, *y, 0),
                Action::Scroll(delta) if page == super::vision::Page::Search => (517, 511, *delta),
                Action::Scroll(delta) => (1180, 735, *delta),
                Action::Record(_) => (777, 893, 0),
                Action::Pay(_) => {
                    if !paying || !matches!(r.mode, Mode::Run | Mode::Auto) {
                        return Err("演练禁止扣费".into());
                    }
                    (575, 770, 0)
                }
                _ => unreachable!(),
            };
            drop(d);
            // Recheck the visible destination after OCR, image encoding and SQLite I/O.
            let fresh = game.read(false)?;
            if !f.same_destination(&fresh, x, y) {
                return Err("目标区域变化，已取消输入".into());
            }
            let d = db.lock().map_err(err)?;
            if d.snapshot(&r.account)? != batch.snapshot
                || d.book(&r.account)?.revision() != batch.revision
            {
                return Err("快照已更新".into());
            }
            if let Action::Pay(a) = &action {
                if d.get(&format!("config:{}", r.account))? != batch.config {
                    return Err("评分规则发生变化".into());
                }
                if self.control.load(SeqCst) != RUN {
                    return Err("提交前已暂停或中止".into());
                }
                let q = &a.quote;
                d.reserve(
                    &r.account,
                    Attempt {
                        id: a.id.clone(),
                        snapshot: batch.snapshot,
                        time: now(),
                        before: q.rune.level,
                        target: q.goal,
                        balance: q.balance,
                        cost: q.cost,
                        observed: None,
                        verdict: "待核对，禁止重复提交".into(),
                        reconciliation: String::new(),
                    },
                )?;
            }
            game.input(x, y, wheel, || self.control.load(SeqCst) == RUN)?;
            drop(d);
        }
    }
}
