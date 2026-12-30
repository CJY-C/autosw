//! What could be achieved with the stones actually present if this ONE
//! rune were the priority? A full team allocation lives in rta::materials.
use super::{Config, Decision, Gear};
use crate::rta::{Craft, Roster};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Stone {
    pub stack: String,
    pub amount: u32,
    pub after: [i32; 2],
}
#[derive(Serialize)]
pub struct Stock {
    pub lines: Vec<Option<Stone>>,
    pub scores: [f64; 2],
    pub verdict: Option<&'static str>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Index {
    known: bool,
    best: BTreeMap<(bool, i64), BTreeMap<String, Craft>>,
}
fn rank(c: &Craft) -> (i32, i32, bool) {
    (c.range[1], c.range[0], !c.universal)
}
impl Index {
    pub(crate) fn new(r: &Roster) -> Self {
        let mut out = Self::default();
        if !r.crafts_known || r.crafts_uncertain {
            return out;
        }
        out.known = true;
        for c in r.crafts.iter().filter(|c| !c.gem && c.amount > 0) {
            let groups = out.best.entry((c.ancient, c.code)).or_default();
            if groups.get(&c.group).is_none_or(|x| rank(x) < rank(c)) {
                groups.insert(c.group.clone(), c.clone());
            }
        }
        out
    }
    fn matching(&self, g: &Gear, code: i64, current: f64) -> Option<&Craft> {
        let types = self.best.get(&(g.ancient, code))?;
        [types.get(&g.group), types.get("万能")]
            .into_iter()
            .flatten()
            .filter(|c| c.fits(g) && f64::from(c.range[1]) > current)
            .max_by_key(|c| rank(c))
    }
    pub(crate) fn annotate(&self, cfg: &Config, g: &Gear, d: &mut Decision) {
        if !self.known {
            return;
        }
        let (Some(p), Some(score)) = (&mut d.grind, d.score) else {
            return;
        };
        let h = &cfg.high_standard;
        let mut scores = [score; 2];
        let mut efficiency = [p.current_pct; 2];
        let mut speed = [0.; 2];
        let mut lines = Vec::with_capacity(g.subs.len());
        let mut valid = 0;
        for stat in &g.subs {
            let Some(metric) = cfg.metrics.get(&stat.code) else {
                return;
            };
            let before = (stat.base + stat.grind) as i32;
            let stone = self.matching(g, stat.code, stat.grind).map(|c| Stone {
                stack: c.id.clone(),
                amount: c.amount,
                after: c.range.map(|v| stat.base as i32 + v.max(stat.grind as i32)),
            });
            let after = stone.as_ref().map_or([before; 2], |s| s.after);
            lines.push(stone);
            let counts = h.counts(cfg, stat.code);
            if counts {
                valid += 1
            }
            for i in 0..2 {
                let delta = f64::from(after[i] - before);
                scores[i] += delta / metric.avg * metric.weight;
                if counts {
                    let Some(cap) = crate::rolls::roll_cap(stat.code) else {
                        return;
                    };
                    efficiency[i] +=
                        delta * 100. / (4 + g.level.min(12) / 3) as f64 / f64::from(cap);
                    if stat.code == 8 {
                        speed[i] = f64::from(after[i]);
                    }
                }
            }
        }
        let pass = |i: usize| {
            speed[i] >= f64::from(h.grind_speed)
                || (valid >= 3 && efficiency[i] + 1e-9 >= f64::from(h.grind_pct))
        };
        let verdict = p.required.then(|| {
            if pass(0) {
                "现有石最低值可达标"
            } else if pass(1) {
                "现有石需出高值"
            } else {
                "现有石不足"
            }
        });
        if let Some(text) = verdict {
            if let Some(reason) = d
                .reasons
                .iter_mut()
                .find(|r| r.as_str() == super::grind::NO_STOCK)
            {
                *reason = format!("需进一步精炼，{text}（仅看本枚）")
            }
        }
        p.stock = Some(Stock {
            lines,
            scores,
            verdict,
        });
    }
}
