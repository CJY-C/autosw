//! Compare a legal, explicitly hypothetical +15 six-star legend with
//! the item in one slot. Enumerate four different lines, with four rolls
//! distributed at most twice per line. No gem, grind or innate assumed.
use super::{shapes::Shape, *};
use crate::{
    gear::main_stat,
    rolls,
    rta::{gaps::CODES, panel::Sets, plan::main_allowed, timing},
};

pub(super) fn mains(g: &Goal, slot: usize) -> Vec<i64> {
    let fixed = if slot % 2 == 1 {
        g.target.main[slot / 2]
    } else {
        [3, 5, 1][slot / 2]
    };
    if fixed != 0 {
        return vec![fixed];
    }
    CODES
        .into_iter()
        .filter(|&c| main_allowed((slot + 1) as i64, c) && (!g.zero || c != 8))
        .collect()
}

pub(super) struct Example {
    pub subs: [(i64, i32); 4],
    pub stats: Option<Stats>,
    pub short: Option<i32>,
    pub gain: f64,
    pub relief: f64,
    pub ideal_gain: f64,
    pub met: bool,
    pub score: f64,
    pub combat: Option<i32>,
}
fn key(goal: &Goal, s: &Example) -> (bool, i32, i32, i32, i32) {
    (
        s.met,
        (s.relief * 1000.).round() as i32,
        (s.ideal_gain * 1000.).round() as i32,
        (s.score * 1000.).round() as i32,
        s.stats.map_or(0, |a| a[goal.focus]),
    )
}
pub(super) fn example(
    goal: &Goal,
    shape: &Shape,
    slot: usize,
    main: i64,
    before: Option<&Candidate>,
    bounds: &Bounds,
    ancient: bool,
) -> Option<Example> {
    let mut bonus = goal.fixed;
    let mut sets = Sets::default();
    for (i, &id) in shape.ids.iter().enumerate() {
        sets.add(shape.groups[i]);
        if i != slot {
            if let Some(k) = id {
                bonus.add(&goal.project(goal.gear(k)).0);
            }
        }
    }
    let active = sets.active();
    if !goal.accepts(active) {
        return None;
    }
    bonus.add_line(main, main_stat(main, 15)?);
    let options = CODES
        .into_iter()
        .filter(|&code| {
            code != main && !(goal.zero && code == 8) && !matches!((slot, code), (0, 6) | (2, 4))
        })
        .collect::<Vec<_>>();
    let mut best = None;
    let old_order = before.map_or([0, 0], |c| bounds.gaps(goal, c));
    let old_loss = before.map_or(0., |c| c.loss) + f64::from(old_order[0] + old_order[1]) / 6.;
    let gap = shape.missing > 1;
    for mask in 0u16..(1 << options.len()) {
        if mask.count_ones() != 4 {
            continue;
        }
        let mut codes = [0; 4];
        let mut j = 0;
        for (i, &code) in options.iter().enumerate() {
            if mask & (1 << i) != 0 {
                codes[j] = code;
                j += 1;
            }
        }
        let start = codes.map(|c| rolls::initial_cap(c, ancient).unwrap() - 1);
        let hit = codes.map(|c| rolls::roll_cap(c).unwrap() - 1);
        for a in 0..=2 {
            for b in 0..=2 {
                for d in 0..=2 {
                    let e = 4 - a - b - d;
                    if !(0..=2).contains(&e) {
                        continue;
                    }
                    let rolls = [a, b, d, e];
                    let mut plus = bonus;
                    let mut subs = std::array::from_fn(|i| {
                        let v = start[i] + rolls[i] * hit[i];
                        plus.add_line(codes[i], f64::from(v));
                        (codes[i], v)
                    });
                    let stats = plus.stats(&goal.base, &active);
                    let (score, loss) = goal.evaluate(stats, &active);
                    let c = Candidate {
                        stats,
                        score,
                        active,
                        loss,
                        distance: goal.distance(stats),
                        ids: [0; 6],
                        changes: 0,
                        borrowed: 0,
                        upgrades: 0,
                    };
                    let order = if gap { [0, 0] } else { bounds.gaps(goal, &c) };
                    if let Some(old) = before {
                        if !crate::rta::advice::no_new_deficit(goal, old, &c)
                            || (0..2).any(|i| order[i] > old_order[i])
                            || (goal.request.members.len() == 1
                                && goal.request.variant == 1
                                && stats[goal.focus] < old.stats[goal.focus])
                        {
                            continue;
                        }
                    }
                    let short = order[0] + order[1];
                    let relief = old_loss - loss - f64::from(short) / 6.;
                    let ideal_gain = before.map_or(0., |p| p.distance) - c.distance;
                    if before.is_some() && ideal_gain < -0.0001 && relief <= 0.0001 {
                        continue;
                    }
                    let gain = before.map_or(0., |p| score - p.score);
                    if before.is_some() && relief <= 0.0001 && ideal_gain <= 0.0001 && gain < 0.4 {
                        continue;
                    }
                    let met = !gap && loss == 0. && short == 0;
                    let candidate = Example {
                        stats: (!gap).then_some(stats),
                        gain,
                        relief,
                        ideal_gain,
                        short: (!gap).then_some(short),
                        combat: (!gap).then(|| timing::combat(goal, &c)),
                        score,
                        met,
                        subs,
                    };
                    if best
                        .as_ref()
                        .is_none_or(|old| key(goal, &candidate) > key(goal, old))
                    {
                        subs.sort_by_key(|&(code, val)| std::cmp::Reverse((val, code)));
                        best = Some(Example { subs, ..candidate });
                    }
                }
            }
        }
    }
    best
}
