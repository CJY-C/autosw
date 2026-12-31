//! Assignment is a second optimization over complete, legal six-slot builds.
//! Reserve explicit pins before generating alternatives for any teammate.
use super::{
    gaps::{self, Gap},
    plan::{Build, Goal},
    search::{self, Candidate, Pool},
    timing::{self, Turn},
};
use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
};

pub(super) const MAX: usize = 6;
const WIDTH: usize = 80;

#[derive(Serialize, Debug)]
pub struct Contest {
    pub rune: String,
    pub members: Vec<usize>,
    pub assigned: Option<usize>,
}
#[derive(Serialize, Debug)]
pub struct Team {
    pub builds: Vec<Option<Build>>,
    pub complete: usize,
    pub met: usize,
    pub spacing_loss: i32,
    pub leo_team: bool,
    pub speeds: Vec<Option<timing::Speed>>,
    pub turns: Vec<Turn>,
    pub contests: Vec<Contest>,
    pub gaps: Vec<Gap>,
    pub compared: usize,
    #[serde(skip)]
    pub(super) assignment: Assignment,
}

pub(super) fn pins(goals: &[Goal], index: usize) -> HashSet<usize> {
    let mut ids = HashSet::new();
    for (i, g) in goals.iter().enumerate() {
        if i != index {
            ids.extend(g.target.locks.iter().flatten().map(String::as_str))
        }
    }
    if ids.is_empty() {
        return HashSet::new();
    }
    goals[0]
        .data
        .profile
        .items
        .iter()
        .enumerate()
        .filter_map(|(i, r)| ids.contains(r.id.as_str()).then_some(i))
        .collect()
}

pub(super) fn search_all(goals: &[Goal]) -> Vec<Pool> {
    let count = std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 3));
    let run = |i: usize| search::candidates(&goals[i], &pins(goals, i));
    if goals.len() == 1 || count == 1 {
        return (0..goals.len()).map(run).collect();
    }
    let mut pools = Vec::with_capacity(goals.len());
    std::thread::scope(|scope| {
        for first in (0..goals.len()).step_by(count) {
            let jobs: Vec<_> = (first..goals.len().min(first + count))
                .map(|i| scope.spawn(move || run(i)))
                .collect();
            for job in jobs {
                pools.push(job.join().expect("RTA candidate worker"))
            }
        }
    });
    pools
}

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Assignment {
    pub picks: [Option<Candidate>; MAX],
    met: usize,
    complete: usize,
    mask: u8,
    speeds: [i32; MAX],
    spacing_loss: i32,
    loss: f64,
    distance: f64,
    score: f64,
    changes: usize,
}
impl Assignment {
    fn conflicts(&self, c: &Candidate) -> bool {
        // A rune has one immutable slot, so only equal slots can collide.
        self.picks
            .iter()
            .flatten()
            .any(|p| p.ids.iter().zip(&c.ids).any(|(x, y)| x == y))
    }
    fn add(mut self, i: usize, goal: &Goal, c: &Candidate) -> Self {
        self.speeds[i] = timing::combat(goal, c);
        if goal.spacing > 0 {
            self.spacing_loss = 0;
            let mut prev = 0;
            for &j in &goal.order {
                let speed = self.speeds[j];
                if speed == 0 {
                    continue;
                }
                if prev > 0 {
                    self.spacing_loss += (speed + goal.spacing - prev).max(0);
                }
                prev = speed;
            }
        }
        self.picks[i] = Some(*c);
        self.complete += 1;
        if c.loss == 0. {
            self.met += 1;
            self.mask |= 1 << (MAX - 1 - i)
        }
        self.loss += c.loss;
        self.distance += c.distance;
        self.score += c.score;
        self.changes += c.changes as usize;
        self
    }
    fn compare(&self, other: &Self) -> Ordering {
        other
            .met
            .cmp(&self.met)
            .then(other.complete.cmp(&self.complete))
            .then(other.mask.cmp(&self.mask))
            .then(self.spacing_loss.cmp(&other.spacing_loss))
            .then_with(|| self.loss.total_cmp(&other.loss))
            .then_with(|| self.distance.total_cmp(&other.distance))
            .then_with(|| other.score.total_cmp(&self.score))
            .then(self.changes.cmp(&other.changes))
            .then_with(|| {
                self.picks
                    .iter()
                    .map(|c| c.map(|p| p.ids))
                    .cmp(other.picks.iter().map(|c| c.map(|p| p.ids)))
            })
    }
    pub fn busy(&self, except: usize) -> HashSet<usize> {
        self.picks
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != except)
            .filter_map(|(_, c)| c.as_ref())
            .flat_map(|c| c.ids)
            .collect()
    }
}

// Pick both high-scoring solutions and dissimilar fallbacks. Otherwise the
// first hundred alternatives can all depend on the very same speed rune.
fn alternatives(goal: &Goal, pool: &Pool) -> Vec<Candidate> {
    let mut ranked = pool.choices.iter().collect::<Vec<_>>();
    ranked.sort_unstable_by(|a, b| goal.compare(a, b, 0));
    let mut out = vec![];
    let mut used = HashSet::new();
    let mut seen = HashSet::new();
    let mut speeds = HashSet::new();
    for (i, &c) in ranked.iter().enumerate() {
        let novel = c.ids.iter().any(|k| !used.contains(k));
        let speed = goal.spacing != 0 && speeds.insert(timing::combat(goal, c) / 3);
        if i < 32 || novel || speed {
            out.push(*c);
            used.extend(c.ids);
            seen.insert(c.ids);
        }
        if out.len() >= 100 {
            break;
        }
    }
    for mode in [1, 2] {
        let n = ranked.len().min(12);
        if n < ranked.len() {
            ranked.select_nth_unstable_by(n, |a, b| goal.compare(a, b, mode));
        }
        for &c in &ranked[..n] {
            if seen.insert(c.ids) {
                out.push(*c)
            }
        }
    }
    out
}

fn beam(goals: &[Goal], options: &[Vec<Candidate>], compared: &mut usize) -> Assignment {
    let mut states = vec![Assignment::default()];
    for (i, choices) in options.iter().enumerate() {
        let mut next = Vec::new();
        for state in states {
            next.push(state);
            for c in choices {
                if state.conflicts(c) {
                    continue;
                }
                next.push(state.add(i, &goals[i], c));
            }
        }
        *compared += next.len();
        if next.len() > WIDTH {
            next.select_nth_unstable_by(WIDTH, Assignment::compare);
            next.truncate(WIDTH);
        }
        states = next;
    }
    states
        .into_iter()
        .min_by(Assignment::compare)
        .unwrap_or_default()
}

fn reserve_order(
    goals: &[Goal],
    pools: &[Pool],
    order: &[usize],
    compared: &mut usize,
) -> Assignment {
    let mut picks = [None; MAX];
    let mut used = HashSet::new();
    for &i in order {
        let goal = &goals[i];
        let pool = &pools[i];
        let mut best = pool
            .choices
            .iter()
            .filter(|c| !c.ids.iter().any(|k| used.contains(k)))
            .min_by(|a, b| goal.compare(a, b, 0))
            .copied();
        if pool.trimmed
            && !used.is_empty()
            && best.as_ref().is_none_or(|c| c.loss > 0. || c.distance > 0.)
        {
            let mut blocked = pins(goals, i);
            blocked.extend(&used);
            let alt = search::candidates(goal, &blocked);
            *compared += alt.choices.len();
            if let Some(candidate) = alt.best(goal, 0) {
                if best
                    .as_ref()
                    .is_none_or(|c| goal.compare(candidate, c, 0) == Ordering::Less)
                {
                    best = Some(*candidate)
                }
            }
        }
        if let Some(c) = best {
            used.extend(c.ids);
            picks[i] = Some(c)
        }
    }
    let mut a = Assignment::default();
    for (i, pick) in picks.iter().enumerate() {
        if let Some(c) = pick {
            a = a.add(i, &goals[i], c);
        }
    }
    a
}

// The first pass trims candidates without knowing which pieces the rest of
// the team will take. Try each member again with all real neighbours fixed,
// including the two adjacent speed constraints.
fn refine(
    goals: &[Goal],
    pools: &[Pool],
    mut winner: Assignment,
    compared: &mut usize,
) -> Assignment {
    for pass in 0..2 {
        let mut improved = false;
        for pos in 0..goals.len() {
            let i = if pass == 0 {
                goals.len() - 1 - pos
            } else {
                pos
            };
            let g = &goals[i];
            let mut busy = winner.busy(i);
            busy.extend(pins(goals, i));
            let mut best = winner;
            let mut test = |pool: &Pool| {
                for c in &pool.choices {
                    if c.ids.iter().any(|id| busy.contains(id)) {
                        continue;
                    }
                    *compared += 1;
                    let mut next = Assignment::default();
                    for (j, goal) in goals.iter().enumerate() {
                        if j == i {
                            next = next.add(j, goal, c)
                        } else if let Some(fixed) = &winner.picks[j] {
                            next = next.add(j, goal, fixed)
                        }
                    }
                    if next.compare(&best) == Ordering::Less {
                        best = next
                    }
                }
            };
            test(&pools[i]);
            let full = pools[i].best(g, 0);
            if pass == 0
                && pools[i].trimmed
                && !busy.is_empty()
                && (winner.spacing_loss > 0
                    || winner.picks[i].is_none_or(|pick| {
                        full.is_some_and(|ideal| {
                            pick.score + 0.1 < ideal.score
                                || pick.loss > ideal.loss
                                || pick.distance > ideal.distance
                        })
                    }))
            {
                test(&search::candidates(g, &busy));
            }
            if best.compare(&winner) == Ordering::Less {
                winner = best;
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    winner
}

pub(super) fn assign(goals: &[Goal], pools: &[Pool]) -> Team {
    let mut compared = 0;
    let mut winner = Assignment::default();
    let mut wanted = BTreeMap::<usize, Vec<usize>>::new();
    for (i, (goal, pool)) in goals.iter().zip(pools).enumerate() {
        if let Some(c) = pool.best(
            goal,
            if goals.len() == 1 {
                goal.request.variant
            } else {
                0
            },
        ) {
            for k in c.ids {
                wanted.entry(k).or_default().push(i)
            }
            if goals.len() == 1 {
                winner = winner.add(i, goal, c);
                compared = pool.choices.len();
            }
        }
    }
    if goals.len() > 1 {
        let mut options: Vec<_> = goals
            .iter()
            .zip(pools)
            .map(|(g, p)| alternatives(g, p))
            .collect();
        winner = beam(goals, &options, &mut compared);
        if winner.met < goals.len() || winner.spacing_loss > 0 || winner.distance > 0. {
            let mut order = (0..goals.len()).collect::<Vec<_>>();
            let mut tried = HashSet::new();
            for attempt in 0..3 {
                match attempt {
                    1 => order.reverse(),
                    2 => order.sort_by_key(|&i| {
                        (
                            pools[i].counts.iter().min().copied().unwrap_or(0),
                            pools[i].choices.len(),
                        )
                    }),
                    _ => (),
                }
                if !tried.insert(order.clone()) {
                    continue;
                }
                let a = reserve_order(goals, pools, &order, &mut compared);
                for (i, c) in a.picks.iter().enumerate() {
                    if let Some(c) = c {
                        if !options[i].iter().any(|x| x.ids == c.ids) {
                            options[i].push(*c)
                        }
                    }
                }
                if a.compare(&winner) == Ordering::Less {
                    winner = a;
                }
            }
            let retry = beam(goals, &options, &mut compared);
            if retry.compare(&winner) == Ordering::Less {
                winner = retry
            }
        }
    }
    if goals.len() > 1 {
        winner = refine(goals, pools, winner, &mut compared);
    }
    let contests = wanted
        .into_iter()
        .filter(|(_, users)| users.len() > 1)
        .map(|(k, members)| Contest {
            rune: goals[0].gear(k).id.clone(),
            members,
            assigned: winner
                .picks
                .iter()
                .position(|v| v.is_some_and(|p| p.ids.contains(&k))),
        })
        .collect();
    let speeds = timing::speeds(goals, &winner.picks);
    let turns = timing::opening(goals, &speeds);
    let builds = goals
        .iter()
        .zip(&winner.picks)
        .map(|(g, c)| c.as_ref().map(|c| g.build(c)))
        .collect();
    let gaps = gaps::find(goals, &winner);
    Team {
        builds,
        met: winner.met,
        complete: winner.complete,
        spacing_loss: winner.spacing_loss,
        leo_team: goals[0].order.len() != goals.len(),
        speeds,
        turns,
        contests,
        gaps,
        compared,
        assignment: winner,
    }
}
