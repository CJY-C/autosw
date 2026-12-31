//! Static monster sheet. No leader, tower, battle, ally, or conditional effects.
use super::Unit;
use crate::gear::{set, Gear};
use serde::Serialize;

pub type Stats = [i32; 8];

/// Use integer arithmetic so a +1 speed boundary is reproducible.
pub(crate) fn percent(n: i32, pct: i32) -> i32 {
    ((i64::from(n) * i64::from(pct) + 99) / 100) as i32
}

#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Bonus {
    flat: Stats,
    pct: [i32; 4],
}
impl Bonus {
    pub fn fixed(unit: &Unit, arts: &[&Gear]) -> Self {
        let mut b = Self::default();
        if let Some([code, value]) = unit.relic {
            b.pct[(code - 100) as usize] += value;
        }
        for g in arts {
            if (100..=102).contains(&g.main) && (1.0..=1e5).contains(&g.value) {
                b.flat[(g.main - 100) as usize] += g.value as i32;
            }
        }
        b
    }
    pub(super) fn add_line(&mut self, code: i64, raw: f64) {
        if !(0.0..=100_000.0).contains(&raw) {
            return;
        }
        let n = raw as i32;
        match code {
            1 | 3 | 5 => self.flat[(code as usize - 1) / 2] += n,
            2 | 4 | 6 if n <= 1000 => self.pct[(code as usize - 2) / 2] += n,
            8..=12 => self.flat[code as usize - 5] += n,
            _ => (),
        }
    }
    pub fn rune(g: &Gear) -> Self {
        let mut b = Self::default();
        b.add_line(g.main, g.value);
        if let Some((code, value)) = g.innate {
            b.add_line(code, value)
        }
        for s in &g.subs {
            b.add_line(s.code, s.base + s.grind)
        }
        b
    }
    pub fn add(&mut self, b: &Self) {
        for (a, v) in self.flat.iter_mut().zip(b.flat) {
            *a += v
        }
        for (a, v) in self.pct.iter_mut().zip(b.pct) {
            *a += v
        }
    }
    pub fn stats(mut self, base: &Stats, active: &[u8]) -> Stats {
        for s in active {
            match s {
                1 => self.pct[0] += 15,
                2 => self.pct[2] += 15,
                3 => self.pct[3] += 25,
                4 => self.flat[4] += 12,
                5 => self.flat[5] += 40,
                6 => self.flat[7] += 20,
                7 => self.flat[6] += 20,
                8 => self.pct[1] += 35,
                _ => (),
            }
        }
        let mut stats = *base;
        for (i, n) in stats.iter_mut().enumerate() {
            if i < 4 {
                *n += percent(*n, self.pct[i]);
            }
            *n += self.flat[i];
        }
        stats
    }
}

pub(crate) fn set_no(name: &str) -> Option<u8> {
    (1..=25).find(|n| set(i64::from(*n)) == Some(name))
}
pub(crate) fn pieces(group: u8) -> u8 {
    if matches!(group, 3 | 5 | 8 | 10 | 11 | 13) {
        4
    } else {
        2
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Sets(pub [u8; 26]);
impl Sets {
    pub fn add(&mut self, n: u8) {
        self.0[n as usize] += 1;
    }
    pub fn active(&self) -> [u8; 3] {
        let mut result = [0; 3];
        let mut count = 0;
        let mut missing = 0;
        let mut last = 0;
        for id in 1..=24u8 {
            let n = self.0[id as usize];
            if n == 0 {
                continue;
            }
            let p = pieces(id);
            for _ in 0..n / p {
                result[count] = id;
                count += 1;
            }
            if n % p > 0 {
                missing += p - n % p;
                last = id;
            }
        }
        // The wildcard does not choose between multiple broken sets.
        if self.0[25] == 1 && missing == 1 {
            result[count] = last;
            result[..=count].sort_unstable();
        }
        result
    }
}
#[derive(Debug, Serialize, Clone)]
pub struct Panel {
    pub stats: Stats,
    pub sets: Vec<&'static str>,
}
pub(crate) fn names(active: &[u8]) -> Vec<&'static str> {
    active.iter().filter_map(|n| set(i64::from(*n))).collect()
}

#[derive(Debug, Serialize)]
pub struct Equipped {
    pub runes: [Option<String>; 6],
    pub artifacts: Vec<String>,
    pub panel: Option<Panel>,
    pub conflict: bool,
}
pub(crate) fn equipped(unit: &Unit, items: &[&Gear]) -> Equipped {
    let mut runes: [Option<String>; 6] = Default::default();
    let mut slots: [bool; 8] = [false; 8];
    let mut arts = vec![];
    let mut sets = Sets::default();
    let mut bonus = Bonus::default();
    let mut conflict = false;
    for &g in items {
        let art = g.kind == "神器";
        if !(1..=if art { 2 } else { 6 }).contains(&g.slot) {
            conflict = true;
            continue;
        }
        let slot = g.slot as usize - 1;
        if std::mem::replace(&mut slots[slot + if art { 6 } else { 0 }], true) {
            conflict = true;
            continue;
        }
        if art {
            conflict |= !(100..=102).contains(&g.main) || !(1.0..=1e5).contains(&g.value);
            arts.push(g);
        } else {
            runes[slot] = Some(g.id.clone());
            if let Some(n) = set_no(&g.group) {
                sets.add(n)
            } else {
                conflict = true
            }
            conflict |= !valid_stats(g);
            bonus.add(&Bonus::rune(g));
        }
    }
    conflict |= sets.0[25] > 1;
    bonus.add(&Bonus::fixed(unit, &arts));
    let active = sets.active();
    Equipped {
        runes,
        artifacts: arts.into_iter().map(|a| a.id.clone()).collect(),
        panel: unit.base.filter(|_| !conflict).map(|base| Panel {
            stats: bonus.stats(&base, &active),
            sets: names(&active),
        }),
        conflict,
    }
}
pub(crate) fn valid_stats(g: &Gear) -> bool {
    let line = |code: i64, v: f64| {
        matches!(code,1..=6|8..=12)
            && (1.0..=if code == 1 { 1e5 } else { 1000. }).contains(&v)
            && v.fract() == 0.
    };
    line(g.main, g.value)
        && g.innate.is_none_or(|(c, v)| line(c, v))
        && g.subs.len() <= 4
        && g.subs
            .iter()
            .all(|s| line(s.code, s.base) && s.grind >= 0. && line(s.code, s.base + s.grind))
        && !g.protected.iter().any(|s| s.contains("属性已调整"))
}
