//! Estimate the allied opening. Combat percentages are applied together to
//! base speed; do not re-use the individually rounded Swift sheet bonus.
use super::{panel::percent, plan::Goal, search::Candidate, Request, Snapshot};
use crate::gear::int;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tower {
    pub level: usize,
    pub tenths: i32,
    pub source: String,
}
// 20-level progression, in tenths of a percent. Intermediate levels can
// be overridden in the UI. See README for the competing historical tables.
const TENTHS: [i32; 21] = [
    0, 10, 20, 25, 30, 40, 50, 55, 60, 70, 80, 85, 90, 100, 110, 115, 120, 130, 140, 145, 150,
];

pub(super) fn tower(data: &Value) -> Option<Tower> {
    let current = data
        .get("wizard_skill_list")
        .or_else(|| data["wizard_info"].get("wizard_skill_list"));
    let (rows, key, id, source) = if let Some(rows) = current {
        (rows, "skill_id", 14, "wizard_skill_list")
    } else {
        (data.get("deco_list")?, "master_id", 6, "deco_list")
    };
    let mut values = rows
        .as_array()
        .into_iter()
        .flatten()
        .chain(rows.as_object().into_iter().flat_map(|m| m.values()))
        .filter(|v| int(&v[key]) == Some(id));
    let level = usize::try_from(int(&values.next()?["level"])?).ok()?;
    if values.next().is_some() {
        return None;
    }
    Some(Tower {
        level,
        tenths: *TENTHS.get(level)?,
        source: source.into(),
    })
}

// Assignment priority and desired opening order are independent. The
// passive, not an extra speed rune, gives Leo precedence over teammates.
pub(super) fn order(data: &Snapshot, request: &Request) -> Vec<usize> {
    let mut indices = (0..request.members.len()).collect::<Vec<_>>();
    if !request.order.is_empty() {
        indices.sort_by_key(|&i| {
            request
                .order
                .iter()
                .position(|s| *s == request.members[i].id)
        });
    }
    indices.retain(|&i| {
        !data
            .profile
            .roster
            .units
            .iter()
            .any(|u| u.id == request.members[i].id && u.is_leo())
    });
    indices
}
impl Goal<'_> {
    pub(super) fn earlier(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.order
            .iter()
            .rev()
            .copied()
            .skip_while(move |&j| j != i)
            .skip(1)
    }
    pub(super) fn later(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.order
            .iter()
            .copied()
            .skip_while(move |&j| j != i)
            .skip(1)
    }
}

pub(super) fn combat(goal: &Goal, c: &Candidate) -> i32 {
    let swift = if c.active.contains(&3) { 25 } else { 0 };
    let base = goal.base[3];
    let tenths = 10 * (swift + goal.leader) + goal.tower_tenths;
    c.stats[3] - percent(base, swift) + (base * tenths + 999) / 1000
}

#[derive(Serialize, Debug)]
pub struct Speed {
    pub base: i32,
    pub flat: i32,
    pub swift: i32,
    pub leader: i32,
    pub tower_tenths: i32,
    pub combat: i32,
    pub effective: i32,
    pub leo: bool,
    pub short: i32,
}
pub(super) fn speeds(goals: &[Goal], choices: &[Option<Candidate>]) -> Vec<Option<Speed>> {
    let speed = |i: usize| choices[i].as_ref().map(|c| combat(&goals[i], c));
    let cap = goals
        .iter()
        .enumerate()
        .filter(|(_, g)| g.unit.is_leo())
        .filter_map(|(i, _)| speed(i))
        .min();
    goals
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let c = choices[i].as_ref()?;
            let base = g.base[3];
            let swift = if c.active.contains(&3) { 25 } else { 0 };
            let flat = c.stats[3] - base - percent(base, swift);
            let combat = speed(i)?;
            let leo = g.unit.is_leo();
            let effective = if leo {
                combat
            } else {
                combat.min(cap.unwrap_or(combat))
            };
            let short = if g.spacing == 0 {
                0
            } else {
                g.later(i)
                    .find_map(speed)
                    .map_or(0, |n| (n + g.spacing - combat).max(0))
            };
            Some(Speed {
                base,
                flat,
                swift,
                leader: g.leader,
                tower_tenths: g.tower_tenths,
                combat,
                effective,
                leo,
                short,
            })
        })
        .collect()
}

#[derive(Serialize, Debug)]
pub struct Turn {
    pub id: String,
    pub speed: i32,
    pub effective: i32,
    pub tick: usize,
    pub bar: f64,
    pub tied: bool,
    pub repeat: bool,
}
pub(super) fn opening(goals: &[Goal], speeds: &[Option<Speed>]) -> Vec<Turn> {
    // Missing members change both caps and attack-bar boosts.
    if speeds.iter().any(Option::is_none) {
        return vec![];
    }
    let speeds = speeds.iter().flatten().collect::<Vec<_>>();
    let tick_rate = if goals[0].request.arena { 70 } else { 15 };
    let mut bars = vec![0i64; goals.len()];
    let mut acted = vec![false; goals.len()];
    let mut remaining = speeds.len();
    let mut out = vec![];
    for tick in 1..=6667 {
        if remaining == 0 || out.len() >= 2 * goals.len() {
            break;
        }
        for (i, speed) in speeds.iter().enumerate() {
            bars[i] += i64::from(speed.effective) * tick_rate;
        }
        // Same bar under Leo: prefer the passive then pre-cap combat
        // speed. Mark ties so users can check placement in game.
        let next = (0..speeds.len())
            .max_by_key(|&i| {
                (
                    bars[i],
                    speeds[i].leo,
                    speeds[i].combat,
                    std::cmp::Reverse(i),
                )
            })
            .unwrap();
        if bars[next] < 100_000 {
            continue;
        }
        let tied = bars.iter().filter(|v| **v == bars[next]).count() > 1;
        out.push(Turn {
            id: goals[next].unit.id.clone(),
            speed: speeds[next].combat,
            effective: speeds[next].effective,
            tick,
            bar: bars[next] as f64 / 1000.,
            tied,
            repeat: acted[next],
        });
        bars[next] = 0;
        if !acted[next] {
            let boost = (goals[next].target.boost * 1000.).round() as i64;
            for (i, v) in bars.iter_mut().enumerate() {
                if i != next {
                    *v += boost
                }
            }
            acted[next] = true;
            remaining -= 1;
        }
    }
    out
}
