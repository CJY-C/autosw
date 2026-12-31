//! Bounded, deterministic search. Keep independent beams for role quality,
//! one chosen key stat, and low disruption. Include the current rune even
//! when pruning by quality. All actual set checks happen on six slots.
use super::{
    panel::{self, pieces, set_no, Bonus, Sets},
    plan::{main_allowed, Goal, Preview},
    Stats,
};
use crate::{
    gear::{main_stat, set, Gear},
    score::grind,
};
use std::{cmp::Ordering, collections::HashSet};

pub(super) const EMPTY: usize = usize::MAX;
const BEAM: usize = 160;
#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    pub ids: [usize; 6],
    pub stats: Stats,
    pub active: [u8; 3],
    pub changes: u8,
    pub borrowed: u8,
    pub upgrades: u8,
    pub score: f64,
    pub loss: f64,
    pub distance: f64,
}
#[derive(Clone, Copy)]
struct Partial {
    state: Candidate,
    bonus: Bonus,
    sets: Sets,
}
#[derive(Clone, Copy)]
struct Part {
    index: usize,
    set: u8,
    bonus: Bonus,
    moved: bool,
    borrowed: bool,
    finish: bool,
    rank: f64,
    focus: i32,
    progress: f64,
}
pub(super) struct Pool {
    pub choices: Vec<Candidate>,
    pub counts: [usize; 6],
    pub trimmed: bool,
    pub notes: Vec<String>,
}

pub(super) fn usable(g: &Gear) -> bool {
    g.kind == "符文"
        && g.stars == 6
        && (1..=5).contains(&g.quality)
        && (0..=15).contains(&g.level)
        && main_allowed(g.slot, g.main)
        && main_stat(g.main, g.level) == Some(g.value)
        && panel::valid_stats(g)
        && g.warnings
            .iter()
            .all(|w| matches!(w.as_str(), "锁定状态未知" | "缺少完整 RTA 装备信息"))
        && g.innate.is_none_or(|(c, n)| {
            c != g.main
                && crate::rolls::initial_cap(c, g.ancient).is_some_and(|cap| n <= f64::from(cap))
        })
        && g.subs.len() == (g.level / 3).max(g.quality - 1).min(4) as usize
        && g.subs.iter().enumerate().all(|(i, s)| {
            valid_line(g, s.code)
                && s.grind <= f64::from(grind::cap(s.code, g.ancient))
                && (!s.converted
                    || super::craft::gem_limit(s.code, g.ancient)
                        .is_some_and(|cap| s.base <= f64::from(cap)))
                && !g.subs[..i].iter().any(|p| p.code == s.code)
        })
        && g.subs.iter().filter(|s| s.converted).count() <= 1
        && crate::rolls::feasible_values(g)
}
fn valid_line(g: &Gear, c: i64) -> bool {
    c != g.main
        && g.innate.is_none_or(|x| x.0 != c)
        && !matches!((g.slot, c), (1, 5 | 6) | (3, 3 | 4))
}

impl Goal<'_> {
    pub fn evaluate(&self, stats: Stats, active: &[u8]) -> (f64, f64) {
        let mut score = 0.;
        let mut loss = 0.;
        for (i, n) in stats.into_iter().enumerate() {
            let v = match i {
                4 | 6 => n.min(100),
                7 => n.min(self.target.min[i].max(self.target.ideal[i]).max(85)),
                _ => n,
            };
            let v = if self.target.ideal[i] > 0 {
                v.min(self.target.ideal[i].max(self.base[i]))
            } else {
                v
            };
            score += f64::from(v - self.base[i]) / self.scale[i] * self.weights[i];
            loss += f64::from((self.target.min[i] - n).max(0)) / self.scale[i];
        }
        for &s in active {
            if let Some(name) = set(i64::from(s)) {
                let factor = if s <= 8 { 0.35 } else { 1.15 };
                score += self.set_value(name) * factor * f64::from(pieces(s));
            }
        }
        (score, loss)
    }
    pub fn permitted(&self, g: &Gear) -> bool {
        g.level >= self.request.min_level && self.can_use(g)
    }
    pub fn can_use(&self, g: &Gear) -> bool {
        if !self.speed_allowed(g)
            || !usable(g)
            || self.data.blocked.contains(&g.id)
            || !self.target.matches_slot(g)
        {
            return false;
        }
        if g.arena_owner.is_none() && g.protected.iter().any(|s| s == "RTA 装备") {
            return false;
        }
        self.request.borrow || g.arena_owner.as_ref().is_none_or(|id| id == &self.unit.id)
    }
    pub fn project(&self, g: &Gear) -> (Bonus, bool) {
        if self.request.finish && (12..15).contains(&g.level) {
            let mut rune = g.clone();
            rune.value = main_stat(g.main, 15).unwrap_or(g.value);
            return (Bonus::rune(&rune), true);
        }
        (Bonus::rune(g), false)
    }
    fn part(&self, index: usize) -> Option<Part> {
        let g = self.gear(index);
        if !self.permitted(g) {
            return None;
        }
        let set = set_no(&g.group)?;
        let (bonus, finish) = self.project(g);
        let stats = bonus.stats(&self.base, &[]);
        let (points, loss) = self.evaluate(stats, &[]);
        let rank = points + self.set_value(&g.group);
        Some(Part {
            index,
            set,
            bonus,
            rank,
            focus: stats[self.focus],
            progress: -loss - self.distance(stats),
            finish,
            moved: self.present[g.slot as usize - 1].as_ref() != Some(&g.id),
            borrowed: g.arena_owner.as_ref().is_some_and(|v| v != &self.unit.id),
        })
    }
    pub fn accepts(&self, active: [u8; 3]) -> bool {
        if self.zero && active.contains(&3) {
            return false;
        }
        self.required.iter().enumerate().all(|(i, n)| {
            *n == 0
                || active.iter().filter(|&&id| id as usize == i).count() as u8 * pieces(i as u8)
                    >= *n
        })
    }
    pub fn compare(&self, a: &Candidate, b: &Candidate, mode: usize) -> Ordering {
        let key = self.focus;
        a.loss
            .total_cmp(&b.loss)
            .then_with(|| a.distance.total_cmp(&b.distance))
            .then_with(|| match mode {
                1 => b.stats[key].cmp(&a.stats[key]),
                2 => a.changes.cmp(&b.changes).then(a.borrowed.cmp(&b.borrowed)),
                _ => Ordering::Equal,
            })
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.borrowed.cmp(&b.borrowed))
            .then_with(|| a.changes.cmp(&b.changes))
            .then_with(|| a.upgrades.cmp(&b.upgrades))
            .then_with(|| a.ids.cmp(&b.ids))
    }
}

// Preserve several candidates from each required set plus the strongest
// pieces of each set, even if they cannot win a single-slot comparison.
fn shortlist(parts: &mut Vec<Part>, goal: &Goal) {
    let by_rank = |a: &Part, b: &Part| b.rank.total_cmp(&a.rank).then(a.index.cmp(&b.index));
    parts.sort_unstable_by(by_rank);
    if parts.len() <= 36 {
        return;
    }
    let mut selected = HashSet::new();
    let mut counts = [0; 26];
    for (i, p) in parts.iter().enumerate() {
        let k = p.set as usize;
        if i < 14
            || counts[k]
                < if goal.required[k] > 0 || k == 25 {
                    6
                } else {
                    1
                }
            || !p.moved
        {
            selected.insert(p.index);
        }
        counts[k] += 1;
    }
    parts.sort_unstable_by(|a, b| b.focus.cmp(&a.focus).then_with(|| by_rank(a, b)));
    let mut counts = [0; 26];
    for (i, p) in parts.iter().enumerate() {
        let k = p.set as usize;
        if i < 8 || ((goal.required[k] > 0 || k == 25) && counts[k] < 3) {
            selected.insert(p.index);
        }
        counts[k] += 1;
    }
    if goal
        .target
        .min
        .iter()
        .chain(&goal.target.ideal)
        .any(|n| *n > 0)
    {
        parts.sort_unstable_by(|a, b| {
            b.progress
                .total_cmp(&a.progress)
                .then_with(|| by_rank(a, b))
        });
        selected.extend(parts.iter().take(8).map(|p| p.index));
    }
    parts.retain(|p| selected.contains(&p.index));
    parts.sort_unstable_by(by_rank);
}

fn prune(goal: &Goal, states: &mut Vec<Partial>) {
    if states.len() <= BEAM * 2 {
        return;
    }
    let mut seen = HashSet::new();
    let mut keep = Vec::with_capacity(BEAM * 2);
    for (mode, n) in [(0, BEAM), (1, BEAM / 2), (2, BEAM / 2)] {
        states.select_nth_unstable_by(n, |a, b| goal.compare(&a.state, &b.state, mode));
        for p in &states[..n] {
            if seen.insert(p.state.ids) {
                keep.push(*p)
            }
        }
    }
    *states = keep;
}

// A wildcard can replace at most one missing piece, and only when the
// remaining groups form complete sets. The suffix is an optimistic bound.
fn possible(need: &[(usize, u8)], sets: &Sets, suffix: &[u8; 26], slots: u8) -> bool {
    if sets.0[25] > 1 {
        return false;
    }
    let mut total = 0;
    let mut wild = 0;
    for &(k, n) in need {
        let left = n.saturating_sub(sets.0[k]);
        total += left;
        wild += left.saturating_sub(suffix[k]);
    }
    total <= slots + sets.0[25] && wild <= (sets.0[25] + suffix[25]).min(1)
}

pub(super) fn candidates(goal: &Goal, banned: &HashSet<usize>) -> Pool {
    let mut slots: [Vec<Part>; 6] = Default::default();
    let mut notes = Vec::new();
    let r = &goal.data.profile.roster;
    if !r.runes_known {
        notes.push("RTA 符文归属不全，实际占用请先对照游戏".into())
    }
    if !r.artifacts_known {
        notes.push("RTA 神器归属不全，仅计入已知主属性".into())
    }
    for i in 0..goal.data.profile.items.len() {
        if banned.contains(&i) {
            continue;
        }
        if let Some(p) = goal.part(i) {
            slots[goal.gear(i).slot as usize - 1].push(p);
        }
    }
    let counts = std::array::from_fn(|i| slots[i].len());
    let mut trimmed = false;
    for (i, v) in slots.iter_mut().enumerate() {
        if v.is_empty() {
            let reason = if let Some(id) = &goal.target.locks[i] {
                format!("固定的 {id} 已缺失、被占用或不满足条件")
            } else if goal.zero {
                "没有符合速度 +0 的可用符文，请检查主属性、固有、副属性和借用范围".to_owned()
            } else {
                "没有可用符文，请检查主属性、最低强化度和借用范围".to_owned()
            };
            notes.push(format!("{} 号位 · {reason}", i + 1));
        }
        shortlist(v, goal);
        trimmed |= counts[i] > v.len();
    }
    let need: Vec<_> = goal
        .required
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, n)| *n > 0)
        .collect();
    let mut order = [0, 1, 2, 3, 4, 5];
    order.sort_by_key(|&i| slots[i].len());
    let mut suffix = [[0; 26]; 7];
    for (pos, &slot) in order.iter().enumerate().rev() {
        let mut available = [0; 26];
        for part in &slots[slot] {
            available[part.set as usize] = 1
        }
        suffix[pos] = std::array::from_fn(|i| suffix[pos + 1][i] + available[i]);
    }
    let mut choices = vec![];
    let mut beam = vec![Partial {
        state: Candidate {
            ids: [EMPTY; 6],
            stats: goal.base,
            active: [0; 3],
            changes: 0,
            borrowed: 0,
            upgrades: 0,
            score: 0.,
            loss: 0.,
            distance: 0.,
        },
        bonus: goal.fixed,
        sets: Sets::default(),
    }];
    for (k, &slot) in order.iter().enumerate() {
        let remaining = 5 - k;
        let mut next = Vec::with_capacity(if remaining > 0 {
            beam.len() * slots[slot].len()
        } else {
            0
        });
        for node in &beam {
            for p in &slots[slot] {
                let mut state = *node;
                state.sets.add(p.set);
                if goal.zero && state.sets.0[3] >= 4 {
                    continue;
                }
                if !possible(&need, &state.sets, &suffix[k + 1], remaining as u8) {
                    continue;
                }
                let c = &mut state.state;
                c.active = state.sets.active();
                if remaining == 0 && !goal.accepts(c.active) {
                    continue;
                }
                c.ids[slot] = p.index;
                c.changes += p.moved as u8;
                c.borrowed += p.borrowed as u8;
                c.upgrades += p.finish as u8;
                state.bonus.add(&p.bonus);
                c.stats = state.bonus.stats(&goal.base, &c.active);
                (c.score, c.loss) = goal.evaluate(c.stats, &c.active);
                c.distance = goal.distance(c.stats);
                if remaining == 0 {
                    choices.push(*c)
                } else {
                    next.push(state)
                }
            }
        }
        trimmed |= next.len() > BEAM * 2;
        prune(goal, &mut next);
        beam = next;
        if beam.is_empty() {
            break;
        }
    }
    if choices.is_empty() && !counts.contains(&0) {
        notes.push("未找到满足套装与固定号位的六枚组合，可放宽套装或释放固定号位".into())
    }
    Pool {
        choices,
        counts,
        trimmed,
        notes,
    }
}
impl Pool {
    pub fn best(&self, goal: &Goal, mode: usize) -> Option<&Candidate> {
        self.choices.iter().min_by(|a, b| goal.compare(a, b, mode))
    }
    pub fn preview(&self, goal: &Goal) -> Preview {
        let choices = (0..3)
            .filter_map(|mode| self.best(goal, mode).map(|c| goal.build(c)))
            .collect();
        Preview {
            id: goal.unit.id.clone(),
            counts: self.counts,
            checked: self.choices.len(),
            trimmed: self.trimmed,
            notes: self.notes.clone(),
            choices,
        }
    }
}
