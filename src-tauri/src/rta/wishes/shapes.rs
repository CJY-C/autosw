//! Find minimum missing slot/set combinations, keeping the other members
//! fixed. This is a structural test; no fabricated item enters inventory.
use super::*;
use crate::rta::panel::{set_no, Sets};

#[derive(Clone, Copy)]
pub(super) struct Shape {
    pub ids: [Option<usize>; 6],
    pub groups: [u8; 6],
    pub missing: usize,
    score: f64,
}

pub(super) type Shapes = BTreeMap<(usize, u8), Shape>;

fn useful_sets(g: &Goal, filter: Option<u8>) -> Vec<u8> {
    let mut groups: Vec<_> = g
        .required
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(i, _)| i as u8)
        .collect();
    if g.required.iter().sum::<u8>() < 6 {
        if let Some(k) = filter {
            groups.push(k);
        } else {
            // Examples only for genuinely unrestricted slots. A player can
            // select any feasible event set and ask for a new comparison.
            groups.extend([13, 15]);
            groups.extend(
                (1..=24).filter(|k| set(i64::from(*k)).is_some_and(|s| g.set_value(s) >= 1.)),
            );
        }
    }
    groups.sort_unstable();
    groups.dedup();
    if g.zero {
        groups.retain(|&k| k != 3);
    }
    groups
}
#[derive(Clone, Copy)]
struct Choice {
    group: u8,
    id: Option<usize>,
    score: f64,
}

pub(super) fn find(
    g: &Goal,
    c: Option<&Candidate>,
    busy: &HashSet<usize>,
    filter: Option<u8>,
) -> Shapes {
    let mut out = Shapes::new();
    let groups = useful_sets(g, filter);
    if let Some(c) = c {
        let original = c.ids.map(|k| set_no(&g.gear(k).group).unwrap());
        for i in 0..6 {
            if g.target.locks[i].is_some() {
                continue;
            }
            for &k in groups.iter().chain([original[i]].iter()) {
                if k == 25 || filter.is_some_and(|x| x != k) {
                    continue;
                }
                let mut shape = Shape {
                    groups: original,
                    ids: c.ids.map(Some),
                    missing: 0,
                    score: 0.,
                };
                shape.groups[i] = k;
                let mut sets = Sets::default();
                for group in shape.groups {
                    sets.add(group);
                }
                if g.accepts(sets.active()) {
                    out.insert((i, k), shape);
                }
            }
        }
        return out;
    }
    let full = g.required.iter().sum::<u8>() == 6;
    let mut inventory: [BTreeMap<u8, Choice>; 6] = Default::default();
    for (i, r) in g.data.profile.items.iter().enumerate() {
        if busy.contains(&i) || !g.permitted(r) {
            continue;
        }
        let Some(k) = set_no(&r.group) else { continue };
        if full && k != 25 && g.required[k as usize] == 0 {
            continue;
        }
        let slot = r.slot as usize - 1;
        let (value, loss) = g.evaluate(g.project(r).0.stats(&g.base, &[]), &[]);
        let score = value - loss;
        let row = &mut inventory[slot];
        if row.get(&k).is_none_or(|v| score > v.score) {
            row.insert(
                k,
                Choice {
                    group: k,
                    id: Some(i),
                    score,
                },
            );
        }
    }
    let options: [Vec<Choice>; 6] = std::array::from_fn(|i| {
        let mut all: Vec<_> = inventory[i].values().copied().collect();
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Keep required groups and wildcards regardless of rank. Bound
        // irrelevant off-set choices in large, unconstrained warehouses.
        let mut free = 0;
        all.retain(|x| {
            if g.required[x.group as usize] > 0 || x.group == 25 {
                return true;
            }
            free += 1;
            free <= 2
        });
        if g.target.locks[i].is_none() {
            // A loose Swift piece can accidentally activate speed and only
            // one Intangible may be worn. In either case an ordinary
            // replacement can be necessary even when every slot is filled.
            let unrestricted = inventory[i].keys().any(|&k| k != 25 && (!g.zero || k != 3));
            for &k in &groups {
                if inventory[i].contains_key(&k) || (g.required[k as usize] == 0 && unrestricted) {
                    continue;
                }
                all.push(Choice {
                    group: k,
                    id: None,
                    score: 0.,
                });
            }
        }
        all
    });
    if options.iter().any(Vec::is_empty) {
        return out;
    }
    let mut order = [0, 1, 2, 3, 4, 5];
    order.sort_by_key(|&i| options[i].len());
    let mut s = Search {
        g,
        options,
        order,
        filter,
        best: 7,
        out,
    };
    s.walk(
        0,
        Sets::default(),
        Shape {
            ids: [None; 6],
            groups: [0; 6],
            missing: 0,
            score: 0.,
        },
    );
    s.out
}
struct Search<'a> {
    g: &'a Goal<'a>,
    options: [Vec<Choice>; 6],
    order: [usize; 6],
    filter: Option<u8>,
    best: usize,
    out: Shapes,
}
impl Search<'_> {
    fn walk(&mut self, depth: usize, sets: Sets, shape: Shape) {
        if shape.missing > self.best || sets.0[25] > 1 || (self.g.zero && sets.0[3] >= 4) {
            return;
        }
        if depth == 6 {
            if !self.g.accepts(sets.active()) {
                return;
            }
            // Keep the smallest structural deficit independent of filters.
            // A filter must never manufacture an extra missing piece.
            if shape.missing < self.best {
                self.out.clear();
                self.best = shape.missing;
            }
            for i in 0..6 {
                let k = shape.groups[i];
                if shape.ids[i].is_some() || self.filter.is_some_and(|x| x != k) {
                    continue;
                }
                if self.out.get(&(i, k)).is_none_or(|v| shape.score > v.score) {
                    self.out.insert((i, k), shape);
                }
            }
            return;
        }
        let slot = self.order[depth];
        for j in 0..self.options[slot].len() {
            let piece = self.options[slot][j];
            let k = piece.group;
            let mut counts = sets;
            counts.add(k);
            let needed: u8 = self
                .g
                .required
                .iter()
                .zip(counts.0)
                .map(|(n, c)| n.saturating_sub(c))
                .sum();
            if needed > 5 - depth as u8 + counts.0[25] {
                continue;
            }
            let mut next = shape;
            next.score += piece.score;
            next.ids[slot] = piece.id;
            next.groups[slot] = k;
            next.missing += usize::from(piece.id.is_none());
            self.walk(depth + 1, counts, next);
        }
    }
}
