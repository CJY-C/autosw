//! Reserve stacks across the entire team. Evaluate the incremental change
//! after ALL earlier suggestions, once at the low end and once at the high end.
use super::{
    advice::{calc, no_new_deficit, Advice, Bounds},
    plan::Goal,
    search::Candidate,
    team::Team,
    timing, Craft, Stats,
};
use crate::gear::{Gear, Stat};
use serde::Serialize;
use std::collections::HashSet;
#[derive(Serialize, Debug)]
pub struct Work {
    pub unit: String,
    pub id: String,
    pub stack: String,
    pub from: i64,
    pub before: i32,
    pub after: [i32; 2],
    pub low: Stats,
    pub high: Stats,
    pub optional: bool,
}

fn apply(g: &Gear, s: &Craft, line: usize, value: i32) -> Option<Gear> {
    let old = &g.subs[line];
    if !s.fits(g) {
        return None;
    }
    let replacement = if s.gem {
        if g.level < 12
            || s.code == g.main
            || g.innate.is_some_and(|p| p.0 == s.code)
            || matches!((g.slot, s.code), (1, 5 | 6) | (3, 3 | 4))
            || g.subs
                .iter()
                .enumerate()
                .any(|(j, sub)| j != line && (sub.converted || sub.code == s.code))
        {
            return None;
        }
        if old.code == s.code && f64::from(value) < old.base {
            return None;
        }
        Stat {
            code: s.code,
            base: f64::from(value),
            grind: if old.code == s.code { old.grind } else { 0. },
            converted: true,
        }
    } else {
        if old.code != s.code || f64::from(s.range[1]) <= old.grind {
            return None;
        }
        Stat {
            grind: f64::from(value).max(old.grind),
            ..old.clone()
        }
    };
    let mut r = g.clone();
    r.subs[line] = replacement;
    Some(r)
}
struct State {
    index: usize,
    min: [Gear; 6],
    max: [Gear; 6],
    low: Candidate,
    high: Candidate,
    used: HashSet<(usize, usize)>,
}
struct Choice {
    stack: usize,
    slot: usize,
    line: usize,
    guarded: bool,
    rank: f64,
    lower: Gear,
    upper: Gear,
    min: Candidate,
    max: Candidate,
}
fn changed(
    goal: &Goal,
    c: &Candidate,
    runes: &[Gear; 6],
    slot: usize,
    r: &Gear,
) -> Option<Candidate> {
    let pieces = std::array::from_fn(|i| if i == slot { r } else { &runes[i] });
    calc(goal, c, &pieces)
}
impl State {
    fn best(&self, goals: &[Goal], states: &[Self], stock: &[Craft]) -> Option<Choice> {
        if self.used.len() >= 6 {
            return None;
        }
        let i = self.index;
        let goal = &goals[i];
        let mut best = None;
        let mut best_rank = 0.;
        // In every prefix of the work list the slowest previous unit must
        // still lead our best roll, and we must lead the fastest next unit.
        let bounds = Bounds {
            previous: goal.earlier(i).find_map(|j| {
                states
                    .iter()
                    .find(|s| s.index == j)
                    .map(|s| timing::combat(&goals[j], &s.low))
            }),
            next: goal.later(i).find_map(|j| {
                states
                    .iter()
                    .find(|s| s.index == j)
                    .map(|s| timing::combat(&goals[j], &s.high))
            }),
        };
        let old_high = bounds.gaps(goal, &self.high);
        let old_low = bounds.gaps(goal, &self.low);
        for (slot, g) in self.max.iter().enumerate() {
            for (stack, s) in stock.iter().enumerate() {
                if !s.fits(g) {
                    continue;
                }
                for (line, stat) in g.subs.iter().enumerate() {
                    if self.used.contains(&(slot, line)) {
                        continue;
                    }
                    let Some(upper) = apply(g, s, line, s.range[1]) else {
                        continue;
                    };
                    let Some(lower) = apply(&self.min[slot], s, line, s.range[0]) else {
                        continue;
                    };
                    let Some(max) = changed(goal, &self.high, &self.max, slot, &upper) else {
                        continue;
                    };
                    let Some(min) = changed(goal, &self.low, &self.min, slot, &lower) else {
                        continue;
                    };
                    if !no_new_deficit(goal, &self.high, &max)
                        || !no_new_deficit(goal, &self.low, &min)
                    {
                        continue;
                    }
                    let order = bounds.gaps(goal, &max);
                    let low_order = bounds.gaps(goal, &min);
                    if (0..2).any(|i| order[i] > old_high[i] || low_order[i] > old_low[i]) {
                        continue;
                    }
                    let closed = self.high.loss - max.loss + self.high.distance - max.distance
                        + f64::from(old_high[0] - order[0] + old_high[1] - order[1]) / 6.;
                    let gain = max.score - self.high.score;
                    let guaranteed = min.score - self.low.score;
                    if closed <= 0. && (gain < 0.45 || !self.used.is_empty()) {
                        continue;
                    }
                    if guaranteed < -0.05 || (s.gem && closed <= 0. && stat.code != s.code) {
                        continue;
                    }
                    let rank = if closed > 0. { 100. + closed * 20. } else { 0. }
                        + gain
                        + guaranteed.max(0.) * 0.75
                        - if s.universal { 0.05 } else { 0. }
                        - if s.gem { 0.02 } else { 0. };
                    if rank > best_rank {
                        best_rank = rank;
                        best = Some(Choice {
                            stack,
                            slot,
                            line,
                            rank,
                            guarded: closed > 0.,
                            lower,
                            upper,
                            min,
                            max,
                        });
                    }
                }
            }
        }
        best
    }
}
fn total(s: &Stat) -> i32 {
    (s.base + s.grind) as i32
}

pub(super) fn suggest(goals: &[Goal], team: &Team, out: &mut Advice) {
    let r = &goals[0].data.profile.roster;
    if !r.crafts_known || r.crafts_uncertain {
        out.craft_note = Some(
            if !r.crafts_known {
                "没有精炼库存，未分配材料"
            } else {
                "材料消耗待核对，更新整仓后再分配"
            }
            .into(),
        );
        return;
    }
    if r.skipped_crafts > 0 {
        out.craft_note = Some(format!("略过 {} 组异常材料", r.skipped_crafts))
    }
    let mut stock = r.crafts.clone();
    let mut states = vec![];
    for (i, goal) in goals.iter().enumerate() {
        if let Some(c) = team.assignment.picks[i] {
            let max = c.ids.map(|k| goal.gear(k).clone());
            states.push(State {
                index: i,
                min: max.clone(),
                max,
                low: c,
                high: c,
                used: HashSet::new(),
            })
        }
    }
    loop {
        let Some((idx, op)) = states
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.best(goals, &states, &stock)?)))
            .max_by(|(i, a), (j, b)| a.rank.total_cmp(&b.rank).then(j.cmp(i)))
        else {
            break;
        };
        let state = &mut states[idx];
        let stack = &mut stock[op.stack];
        stack.amount -= 1;
        let old = &state.max[op.slot].subs[op.line];
        out.work.push(Work {
            unit: goals[state.index].unit.id.clone(),
            id: op.upper.id.clone(),
            stack: stack.id.clone(),
            from: old.code,
            before: total(old),
            after: [
                total(&op.lower.subs[op.line]),
                total(&op.upper.subs[op.line]),
            ],
            low: op.min.stats,
            high: op.max.stats,
            optional: !op.guarded,
        });
        state.used.insert((op.slot, op.line));
        state.min[op.slot] = op.lower;
        state.max[op.slot] = op.upper;
        state.low = op.min;
        state.high = op.max;
    }
}
