//! A stronger stone replaces a smaller bonus. Only the gap contributes to
//! potential. The four raw rolls and their history never change.
use super::{Config, Gear};
use serde::Serialize;

pub(crate) const NO_STOCK: &str = "需进一步精炼才达标，未核对精炼石库存";

#[derive(Serialize)]
pub struct Grind {
    /// Parallel to Gear::subs. Zero means this line is not grindable.
    pub caps: Vec<u16>,
    pub max_score: f64,
    pub current_pct: f64,
    pub max_pct: f64,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<super::stock::Stock>,
}

pub(crate) fn cap(code: i64, ancient: bool) -> u16 {
    let (normal, old) = match code {
        1 => (550, 610),
        2 | 4 | 6 => (10, 12),
        3 | 5 => (30, 34),
        8 => (5, 6),
        _ => (0, 0),
    };
    if ancient {
        old
    } else {
        normal
    }
}

impl Grind {
    pub(super) fn project(cfg: &Config, g: &Gear, score: f64) -> Option<Self> {
        let h = &cfg.high_standard;
        let mut out = Self {
            caps: Vec::with_capacity(g.subs.len()),
            max_score: score,
            current_pct: 0.,
            max_pct: 0.,
            required: false,
            stock: None,
        };
        let units = (4 + g.level.min(12) / 3) as f64;
        for s in &g.subs {
            let limit = cap(s.code, g.ancient);
            out.caps.push(limit);
            let m = cfg.metrics.get(&s.code)?;
            out.max_score += (f64::from(limit) - s.grind) / m.avg * m.weight;
            if h.counts(cfg, s.code) {
                let point = 100. / units / f64::from(crate::rolls::roll_cap(s.code)?);
                out.current_pct += (s.base + s.grind) * point;
                out.max_pct += (s.base + f64::from(limit)) * point;
            }
        }
        Some(out)
    }
    /// A second, independently configurable route for finished substats.
    /// Explicit rules, stop losses and invalid data are handled first.
    pub(super) fn check(&mut self, cfg: &Config, g: &Gear) -> Option<String> {
        let h = &cfg.high_standard;
        if !h.use_grind || g.level < 12 {
            return None;
        }
        let count = g.subs.iter().filter(|s| h.counts(cfg, s.code)).count();
        if count >= 3 && self.current_pct + 1e-9 >= f64::from(h.grind_pct) {
            return Some(format!(
                "有效 {count} 条，效率现值 {:.1}% ≥ {}%",
                self.current_pct, h.grind_pct
            ));
        }
        if let Some(s) = g.subs.iter().find(|s| s.code == 8 && h.counts(cfg, 8)) {
            let now = s.base + s.grind;
            let full = s.base + f64::from(cap(8, g.ancient));
            if full >= f64::from(h.grind_speed) {
                self.required = now < f64::from(h.grind_speed);
                return Some(format!("速度现值 {now}，满精炼 {full} ≥ {}", h.grind_speed));
            }
        }
        if count >= 3 && self.max_pct + 1e-9 >= f64::from(h.grind_pct) {
            self.required = self.current_pct + 1e-9 < f64::from(h.grind_pct);
            return Some(format!(
                "有效 {count} 条，效率现值 {:.1}%，满精炼 {:.1}% ≥ {}%",
                self.current_pct, self.max_pct, h.grind_pct
            ));
        }
        None
    }
}
