//! Diagnose the selected team after reserving teammates' pieces. A gap is
//! an actionable search filter, not a claim that a drop is guaranteed.
use super::{panel::set_no, plan::Goal, search::Candidate, team::Assignment, timing};
use crate::{
    gear::{set, Gear},
    rolls,
    score::grind,
};
use serde::Serialize;
use std::collections::HashSet;

pub(super) const CODES: [i64; 8] = [2, 4, 6, 8, 9, 10, 11, 12];

#[derive(Serialize, Debug)]
pub struct Gap {
    pub member: usize,
    pub kind: &'static str,
    pub slot: usize,
    pub group: String,
    pub main: i64,
    pub stat: Option<usize>,
    pub short: i32,
    pub current: i32,
    pub need: i32,
    pub limit: i32,
    pub ancient_limit: i32,
    pub available: usize,
    pub busy: usize,
}
impl Gap {
    fn empty(member: usize, kind: &'static str, slot: usize) -> Self {
        Self {
            member,
            kind,
            slot,
            group: String::new(),
            main: 0,
            stat: None,
            short: 0,
            current: 0,
            need: 0,
            limit: 0,
            ancient_limit: 0,
            available: 0,
            busy: 0,
        }
    }
}

#[derive(Default)]
struct Supply {
    available: [[usize; 26]; 6],
    busy: [[usize; 26]; 6],
}
fn supply(goal: &Goal, busy: &HashSet<usize>) -> Supply {
    let mut s = Supply::default();
    for (i, g) in goal.data.profile.items.iter().enumerate() {
        if !goal.permitted(g) {
            continue;
        }
        let Some(k) = set_no(&g.group) else { continue };
        let all = if busy.contains(&i) {
            &mut s.busy
        } else {
            &mut s.available
        };
        all[g.slot as usize - 1][k as usize] += 1;
        all[g.slot as usize - 1][0] += 1;
    }
    s
}

// Enumerate the unique permutations of the requested set pieces. Empty
// requirements mean free slots. Check legal wildcard substitutions once.
fn required_slots(goal: &Goal, s: &Supply) -> [u8; 6] {
    let mut tokens = vec![];
    for (i, &n) in goal.required.iter().enumerate() {
        tokens.extend(std::iter::repeat_n(i as u8, n as usize))
    }
    tokens.resize(6, 0);
    tokens.sort_unstable();
    let mut best = (usize::MAX, [0; 6]);
    fn walk(slot: usize, p: &mut [u8; 6], s: &Supply, best: &mut (usize, [u8; 6])) {
        if slot == 6 {
            let mut pattern = *p;
            if !p.contains(&0) {
                if let Some(i) =
                    (0..6).find(|&i| s.available[i][p[i] as usize] == 0 && s.available[i][25] > 0)
                {
                    pattern[i] = 25
                }
            }
            let cost = pattern
                .iter()
                .enumerate()
                .filter(|(i, k)| s.available[*i][**k as usize] == 0)
                .count();
            if cost < best.0 {
                *best = (cost, pattern)
            }
            return;
        }
        let mut used = [false; 26];
        for j in slot..6 {
            if std::mem::replace(&mut used[p[j] as usize], true) {
                continue;
            }
            p.swap(slot, j);
            walk(slot + 1, p, s, best);
            p.swap(slot, j);
        }
    }
    let mut p = std::array::from_fn(|i| tokens[i]);
    walk(0, &mut p, s, &mut best);
    best.1
}

fn incomplete(out: &mut Vec<Gap>, index: usize, g: &Goal, busy: &HashSet<usize>) {
    let s = supply(g, busy);
    let pattern = required_slots(g, &s);
    let mut found = false;
    for (i, k) in pattern.into_iter().enumerate() {
        let group = k as usize;
        if s.available[i][group] > 0 {
            continue;
        }
        let mut gap = Gap::empty(
            index,
            if g.target.locks[i].is_some() {
                "pin"
            } else {
                "slot"
            },
            i + 1,
        );
        gap.group = set(i64::from(k)).unwrap_or("").into();
        gap.main = if i % 2 == 1 {
            g.target.main[i / 2]
        } else {
            [3, 5, 1][i / 2]
        };
        gap.busy = s.busy[i][group];
        out.push(gap);
        found = true;
    }
    if !found {
        out.push(Gap::empty(index, "combination", 0));
    }
}
pub(super) fn value(g: &Gear, code: i64) -> i32 {
    g.subs
        .iter()
        .filter(|s| s.code == code)
        .map(|s| (s.base + s.grind) as i32)
        .sum::<i32>()
        + g.innate.filter(|s| s.0 == code).map_or(0, |s| s.1 as i32)
}
fn cap(code: i64, ancient: bool) -> i32 {
    rolls::initial_cap(code, ancient).unwrap_or(0)
        + 4 * rolls::roll_cap(code).unwrap_or(0)
        + i32::from(grind::cap(code, ancient))
}

fn stat_gap(
    index: usize,
    goal: &Goal,
    c: &Candidate,
    stat: usize,
    short: i32,
    kind: &'static str,
    busy: &HashSet<usize>,
) -> Gap {
    let code = CODES[stat];
    let mut picks = vec![];
    for (i, &k) in c.ids.iter().enumerate() {
        let r = goal.gear(k);
        if (goal.zero && stat == 3)
            || goal.target.locks[i].is_some()
            || r.main == code
            || matches!((i, code), (0, 6) | (2, 4))
        {
            continue;
        }
        let current = value(r, code);
        let extra = if stat < 3 {
            // Conservative percentage. In-game ceil can save one stat point.
            (short * 100 + goal.base[stat] - 1) / goal.base[stat]
        } else {
            short
        };
        let need = current + extra;
        let limit = cap(code, false);
        let ancient_limit = cap(code, true);
        if current >= ancient_limit {
            continue;
        }
        picks.push(Gap {
            stat: Some(stat),
            group: r.group.clone(),
            main: r.main,
            short,
            current,
            need,
            limit,
            ancient_limit,
            ..Gap::empty(index, kind, i + 1)
        });
    }
    picks.sort_by_key(|g| (g.need > g.ancient_limit, g.need > g.limit, g.need, g.slot));
    let Some(mut gap) = picks.into_iter().next() else {
        return Gap {
            stat: Some(stat),
            short,
            ..Gap::empty(index, "fixed", 0)
        };
    };
    for (i, r) in goal.data.profile.items.iter().enumerate() {
        if r.slot as usize != gap.slot
            || r.group != gap.group
            || r.main != gap.main
            || !goal.permitted(r)
            || value(r, code) < gap.need
        {
            continue;
        }
        if busy.contains(&i) {
            gap.busy += 1
        } else {
            gap.available += 1
        }
    }
    gap
}

pub(super) fn find(goals: &[Goal], chosen: &Assignment) -> Vec<Gap> {
    let mut out = vec![];
    for (i, g) in goals.iter().enumerate() {
        let busy = chosen.busy(i);
        let Some(c) = &chosen.picks[i] else {
            incomplete(&mut out, i, g, &busy);
            continue;
        };
        for (stat, n) in g.missing(c.stats).into_iter().enumerate() {
            if n > 0 {
                out.push(stat_gap(i, g, c, stat, n, "stat", &busy))
            } else if g.target.ideal[stat] > c.stats[stat] {
                out.push(stat_gap(
                    i,
                    g,
                    c,
                    stat,
                    g.target.ideal[stat] - c.stats[stat],
                    "ideal",
                    &busy,
                ))
            }
        }
        if g.spacing > 0 {
            if let Some((j, next)) = g
                .later(i)
                .find_map(|j| chosen.picks[j].as_ref().map(|n| (j, n)))
            {
                let short = timing::combat(&goals[j], next) + g.spacing - timing::combat(g, c);
                if short > 0 {
                    out.push(stat_gap(i, g, c, 3, short, "order", &busy))
                }
            }
        }
    }
    out
}
