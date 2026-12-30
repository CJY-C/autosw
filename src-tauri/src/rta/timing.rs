//! Opening rotation only, no enemy, passive or additional turns. In RTA
//! each tick moves the bar by combat speed × 1.5%. Use thousandths of a
//! percentage point to make ties and fractional boosts deterministic.
use super::{panel::percent, plan::Goal, search::Candidate};
use serde::Serialize;

pub(super) fn combat(goal: &Goal, c: &Candidate) -> i32 {
    let swift = if c.active.contains(&3) { 25 } else { 0 };
    let base = goal.base[3];
    c.stats[3] - percent(base, swift)
        + percent(base, swift + goal.request.leader + goal.request.tower)
}

#[derive(Serialize, Debug)]
pub struct Turn {
    pub id: String,
    pub speed: i32,
    pub tick: usize,
    pub bar: f64,
    pub tied: bool,
    pub repeat: bool,
}
pub(super) fn opening(goals: &[Goal], choices: &[Option<Candidate>]) -> Vec<Turn> {
    let speeds: Vec<_> = goals
        .iter()
        .zip(choices)
        .map(|(g, c)| c.as_ref().map_or(0, |c| combat(g, c)))
        .collect();
    let mut bars = vec![0i64; goals.len()];
    let mut acted = vec![false; goals.len()];
    let mut remaining = speeds.iter().filter(|s| **s > 0).count();
    let mut out = vec![];
    for tick in 1..=6667 {
        if remaining == 0 || out.len() >= 2 * goals.len() {
            break;
        }
        let mut next = 0;
        for (i, &speed) in speeds.iter().enumerate() {
            bars[i] += i64::from(speed) * 15;
            if bars[i] > bars[next] {
                next = i
            }
        }
        if bars[next] < 100_000 {
            continue;
        }
        let tied = bars.iter().filter(|v| **v == bars[next]).count() > 1;
        out.push(Turn {
            id: goals[next].unit.id.clone(),
            speed: speeds[next],
            tick,
            bar: bars[next] as f64 / 1000.,
            tied,
            repeat: acted[next],
        });
        bars[next] = 0;
        if !acted[next] {
            let boost = (goals[next].target.boost * 1000.).round() as i64;
            for (i, v) in bars.iter_mut().enumerate() {
                if i != next && speeds[i] > 0 {
                    *v += boost
                }
            }
            acted[next] = true;
            remaining -= 1;
        }
    }
    out
}
