//! A snapshot does not record the sequence of rolls. Enumerate at most 4^4
//! destinations and bound the number of maximum rolls for each interval.
//! Only observable facts common to all feasible histories are reported as exact.
use crate::gear::Gear;
use serde::Serialize;

pub type Bounds = [u8; 2];
const EMPTY: Bounds = [u8::MAX, 0];
fn include(dst: &mut Bounds, [lo, hi]: Bounds) {
    dst[0] = dst[0].min(lo);
    dst[1] = dst[1].max(hi);
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Line {
    pub code: i64,
    pub hits: Bounds,
    pub maxed: Bounds,
    pub chain: Bounds,
    pub cap: i32,
    pub ceiling: i32,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Rolls {
    pub hits: u8,
    pub remaining: u8,
    pub reveals: u8,
    pub maxed: Bounds,
    pub chain: Bounds,
    pub lines: Vec<Line>,
    // One entry per roll on an existing stat. None means ambiguous order.
    pub order: Vec<Option<i64>>,
    // Actual observed increment, only when two adjacent checkpoints exist.
    pub gains: Vec<Option<i32>>,
    // Joint allocations avoid impossible combinations of independent maxima.
    #[serde(skip)]
    pub(crate) allocations: Vec<[u8; 4]>,
}

fn limits(code: i64) -> Option<((i32, i32), (i32, i32))> {
    Some(match code {
        1 => ((135, 375), (165, 435)),
        2 | 4 | 6 => ((5, 8), (6, 10)),
        3 | 5 => ((10, 20), (12, 24)),
        8 | 9 => ((4, 6), (5, 7)),
        10 => ((4, 7), (5, 9)),
        11 | 12 => ((4, 8), (6, 10)),
        _ => return None,
    })
}

pub(crate) fn initial_cap(code: i64, ancient: bool) -> Option<i32> {
    let (normal, old) = limits(code)?;
    Some(if ancient { old.1 } else { normal.1 })
}

pub(crate) fn roll_cap(code: i64) -> Option<i32> {
    let ((_, max), _) = limits(code)?;
    Some(max)
}

fn stage(g: &Gear) -> usize {
    (g.level.min(12) / 3) as usize
}
/// Feasibility only for the optimizer, where many passes reuse a rune.
/// Combine possible counts per line without enumerating their order.
/// A converted line may have erased any of the original hits.
pub(crate) fn feasible_values(g: &Gear) -> bool {
    let initial = (g.quality - 1) as usize;
    let total = stage(g).min(initial);
    let mut attainable = 1u16;
    for s in &g.subs {
        let Some((normal, ancient)) = limits(s.code) else {
            return false;
        };
        let value = s.base as i32;
        let mut next = 0;
        for hits in 0..=total {
            let (lo, hi) = if !g.ancient {
                normal
            } else if hits == 0 && stage(g) > initial {
                (normal.0, ancient.1)
            } else {
                ancient
            };
            if s.converted
                || (lo + normal.0 * hits as i32..=hi + normal.1 * hits as i32).contains(&value)
            {
                next |= attainable << hits;
            }
        }
        attainable = next;
    }
    attainable & (1 << total) != 0
}
fn valid(g: &Gear) -> bool {
    g.kind == "符文"
        && g.stars == 6
        && (1..=5).contains(&g.quality)
        && (0..=15).contains(&g.level)
        && g.subs.len() == stage(g).max((g.quality - 1) as usize)
        && g.subs.iter().enumerate().all(|(i, s)| {
            !s.converted
                && s.base > 0.
                && s.base <= 3000.
                && s.base.fract() == 0.
                && g.subs[..i].iter().all(|other| other.code != s.code)
        })
}

// For m rolls at the cap, all remaining rolls are in [min, cap - 1].
// The initial roll contributes value but never counts as a power-up.
fn maxed(value: i32, (lo, cap): (i32, i32), initial: (i32, i32), hits: u8) -> Option<Bounds> {
    let mut result = EMPTY;
    for m in 0..=hits {
        let total = cap * m as i32;
        let others = (hits - m) as i32;
        if (initial.0 + total + lo * others..=initial.1 + total + (cap - 1) * others)
            .contains(&value)
        {
            include(&mut result, [m, m]);
        }
    }
    (result != EMPTY).then_some(result)
}

struct Interval {
    start: usize,
    end: usize,
    // stat index -> number of hits -> bounds on maximum hits
    feasible: [[Option<Bounds>; 5]; 4],
}
pub fn analyze(g: &Gear, previous: &[Gear]) -> Option<Rolls> {
    if !valid(g) {
        return None;
    }
    let initial = (g.quality - 1) as usize;
    let hits = initial.min(stage(g));
    let remaining = initial - hits;
    let mut result = Rolls {
        hits: hits as u8,
        remaining: remaining as u8,
        reveals: (4 - initial.max(stage(g))) as u8,
        maxed: EMPTY,
        chain: EMPTY,
        lines: vec![],
        order: vec![None; hits],
        gains: vec![None; hits],
        allocations: vec![],
    };
    for stat in &g.subs {
        let cap = roll_cap(stat.code)?;
        result.lines.push(Line {
            code: stat.code,
            hits: EMPTY,
            maxed: EMPTY,
            chain: EMPTY,
            cap,
            ceiling: stat.base as i32 + remaining as i32 * cap,
        });
    }

    let mut intervals = vec![];
    let mut last: Option<&Gear> = None;
    for snap in previous
        .iter()
        .filter(|a| a.id == g.id && stage(a) < stage(g))
        .chain([g])
    {
        if !valid(snap)
            || snap.quality != g.quality
            || snap.ancient != g.ancient
            || last.is_some_and(|a| stage(a) >= stage(snap))
        {
            return None;
        }
        let start = last.map_or(0, |a| stage(a).min(initial));
        let end = stage(snap).min(initial);
        let mut part = Interval {
            start,
            end,
            feasible: [[None; 5]; 4],
        };
        for (i, stat) in g.subs.iter().enumerate() {
            let code = stat.code;
            let (normal, ancient) = limits(code)?;
            let base = |v: &Gear| {
                v.subs
                    .iter()
                    .find(|s| s.code == code)
                    .map(|s| s.base as i32)
            };
            let old = last.and_then(base);
            let Some(now) = base(snap) else {
                if old.is_some() {
                    return None;
                }
                part.feasible[i][0] = Some([0, 0]);
                continue;
            };
            let delta = now - old.unwrap_or(0);
            let new_line = last.is_some() && old.is_none();
            if old.is_some() && end == start + 1 && delta > 0 {
                result.gains[start] = Some(delta)
            }
            for h in 0..=end - start {
                if new_line && h > 0 {
                    break;
                }
                let range = if old.is_some() {
                    (0, 0)
                } else if !g.ancient {
                    normal
                } else if h == 0 && stage(snap) > initial {
                    // A newly revealed line may have the normal starting range.
                    (normal.0, ancient.1)
                } else {
                    ancient
                };
                part.feasible[i][h] = maxed(delta, normal, range, h as u8);
            }
        }
        if snap
            .subs
            .iter()
            .any(|s| !g.subs.iter().any(|x| x.code == s.code))
        {
            return None;
        }
        intervals.push(part);
        last = Some(snap);
    }

    let mut first = true;
    'history: for mut code in 0..g.subs.len().pow(hits as u32) {
        let mut route = [0usize; 4];
        let mut counts = [0u8; 4];
        let mut streak = [0u8; 4];
        let mut run = 0;
        for step in 0..hits {
            let i = code % g.subs.len();
            code /= g.subs.len();
            counts[i] += 1;
            run = if step > 0 && route[step - 1] == i {
                run + 1
            } else {
                1
            };
            streak[i] = streak[i].max(run);
            route[step] = i;
        }
        let mut caps = [[0u8; 2]; 4];
        let mut total = [0u8; 2];
        for part in &intervals {
            let mut freq = [0usize; 4];
            for &i in &route[part.start..part.end] {
                freq[i] += 1;
            }
            for i in 0..g.subs.len() {
                let Some(b) = part.feasible[i][freq[i]] else {
                    continue 'history;
                };
                for k in 0..2 {
                    caps[i][k] += b[k];
                    total[k] += b[k];
                }
            }
        }
        for (step, item) in result.order.iter_mut().enumerate() {
            let dest = Some(g.subs[route[step]].code);
            if first {
                *item = dest
            } else if *item != dest {
                *item = None
            }
        }
        if !result.allocations.contains(&counts) {
            result.allocations.push(counts);
        }
        first = false;
        include(&mut result.maxed, total);
        include(&mut result.chain, [*streak.iter().max()?; 2]);
        for (i, line) in result.lines.iter_mut().enumerate() {
            include(&mut line.hits, [counts[i]; 2]);
            include(&mut line.chain, [streak[i]; 2]);
            include(&mut line.maxed, caps[i]);
        }
    }
    (!first).then_some(result)
}
