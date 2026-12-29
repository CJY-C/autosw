//! Optional, read-only verification of a single open detail view. The
//! warehouse and batch order come exclusively from SWEX data and user settings.
pub mod vision;
#[cfg(windows)]
mod windows;

use crate::{storage::err, Result};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use vision::{Reading, ReviewQuote};

#[derive(Clone, Default, Serialize)]
pub struct Status {
    #[cfg(windows)]
    #[serde(skip)]
    generation: u64,
    pub account: String,
    pub running: bool,
    pub message: String,
    pub reading: Option<Reading>,
    pub review_quote: Option<ReviewQuote>,
}
#[derive(Default, Clone)]
pub struct Controller(Arc<Mutex<Status>>);
impl Controller {
    pub fn status(&self) -> Result<Status> {
        Ok(self.0.lock().map_err(err)?.clone())
    }
    pub fn stop(&self) -> Result<()> {
        let mut s = self.0.lock().map_err(err)?;
        s.running = false;
        s.reading = None;
        s.review_quote = None;
        s.message = "只读核对已停止".into();
        Ok(())
    }
    #[cfg(not(windows))]
    pub fn start(&self, _: String) -> Result<()> {
        Err("只读核对仅支持 Windows".into())
    }
}

#[cfg(windows)]
impl Controller {
    pub fn start(&self, account: String) -> Result<()> {
        let mut s = self.0.lock().map_err(err)?;
        if s.running {
            return Err("已开启只读核对".into());
        }
        let generation = s.generation.wrapping_add(1);
        *s = Status {
            generation,
            account,
            running: true,
            message: "请在一分钟内切到游戏详情".into(),
            ..Status::default()
        };
        let worker = self.clone();
        std::thread::spawn(move || {
            let result = worker.inspect(generation);
            if let Ok(mut s) = worker.0.lock() {
                if s.generation == generation && s.running {
                    s.message = result.err().unwrap_or_else(|| "只读核对已结束".into());
                    s.running = false;
                    s.reading = None;
                    s.review_quote = None;
                }
            }
        });
        Ok(())
    }
    fn inspect(&self, generation: u64) -> Result<()> {
        use self::windows::{stopped, Apartment, Game};
        use std::{
            thread::sleep,
            time::{Duration, Instant},
        };
        let _apartment = Apartment::new()?;
        let active = || {
            self.0
                .lock()
                .is_ok_and(|s| s.running && s.generation == generation)
                && !stopped()
        };
        let start = Instant::now();
        while !Game::is_foreground_game() {
            if !active() {
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(60) {
                return Err("未检测到前台游戏窗口".into());
            }
            sleep(Duration::from_millis(180));
        }
        let game = Game::bind()?;
        let mut last = None;
        let mut last_quote = None;
        while active() && start.elapsed() < Duration::from_secs(1800) {
            let frame = game.inspect_frame()?;
            let current = frame
                .as_ref()
                .and_then(|f| f.batch_reading().or_else(|| f.review_detail()));
            let quote = frame.as_ref().and_then(|f| f.review_quote());
            {
                let mut s = self.0.lock().map_err(err)?;
                if s.generation != generation || !s.running {
                    return Ok(());
                }
                s.reading = current.clone().filter(|_| last == current);
                s.review_quote = quote.clone().filter(|_| last_quote == quote);
                s.message = match (&s.reading, frame.as_ref()) {
                    (Some(r), _) => format!("{} +{}", r.title, r.level),
                    (_, None) => "已暂停，切回游戏自动继续".into(),
                    _ if current.is_some() || last_quote != quote => "正在核对两帧属性…".into(),
                    (_, Some(f)) => f.review_status(),
                };
            }
            last = current;
            last_quote = quote;
            sleep(Duration::from_millis(280));
        }
        Ok(())
    }
}
