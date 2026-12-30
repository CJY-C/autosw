//! Optional, per-account rune selection after protection, explicit rules,
//! stop-loss checks and the weighted score floor. Never count grinds as rolls.
use super::{Config, Gear, Result, Role, Rolls, ROLES};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HighStandard {
    pub enabled: bool,
    /// +0, +3, +6, +9, +12. The last value also applies through +15.
    pub speed: [u8; 5],
    pub chain: u8,
    pub quality_pct: u8,
    pub efficiency_pct: u8,
    pub effective: Vec<i64>,
    pub use_split: bool,
    pub split_pct: u8,
    pub roles: Vec<Role>,
    pub combo_accuracy: bool,
    pub use_grind: bool,
    pub grind_speed: u8,
    pub grind_pct: u8,
}
impl Default for HighStandard {
    fn default() -> Self {
        Self {
            enabled: true,
            use_split: true,
            split_pct: 90,
            roles: ROLES.to_vec(),
            combo_accuracy: true,
            use_grind: true,
            grind_speed: 27,
            grind_pct: 130,
            speed: [5, 10, 15, 19, 22],
            chain: 3,
            quality_pct: 90,
            efficiency_pct: 85,
            effective: vec![2, 4, 6, 8, 9, 10],
        }
    }
}

impl HighStandard {
    pub(super) fn validate(&self, cfg: &Config) -> Result<()> {
        if self
            .speed
            .iter()
            .enumerate()
            .any(|(i, &v)| v == 0 || v as usize > 7 + 6 * i || (i > 0 && v < self.speed[i - 1]))
        {
            return Err("请按档位递增或持平设置速度，初速最高 7，每次最多增加 6".into());
        }
        if !(1..=100).contains(&self.split_pct)
            || (self.use_split && self.roles.is_empty())
            || self.roles.len() > ROLES.len()
            || self
                .roles
                .iter()
                .enumerate()
                .any(|(i, r)| self.roles[..i].contains(r))
        {
            return Err("分跳强度需在 1 到 100，至少选择一个不重复的角色".into());
        }
        if !(2..=4).contains(&self.chain)
            || !(1..=100).contains(&self.quality_pct)
            || !(1..=100).contains(&self.efficiency_pct)
        {
            return Err("连跳目标须为 2 至 4，百分比须为 1 至 100 的整数".into());
        }
        if !(1..=37).contains(&self.grind_speed) || !(1..=200).contains(&self.grind_pct) {
            return Err("满精炼速度须为 1 至 37，满精炼效率须为 1 至 200 的整数".into());
        }
        if self.effective.is_empty()
            || self.effective.iter().enumerate().any(|(i, k)| {
                *k >= 100 || !cfg.metrics.contains_key(k) || self.effective[..i].contains(k)
            })
        {
            return Err("请至少选择一条有效符文副属性，且不要重复".into());
        }
        Ok(())
    }
    pub(super) fn counts(&self, cfg: &Config, code: i64) -> bool {
        self.effective.contains(&code) && cfg.metrics.get(&code).is_some_and(|m| m.weight > 0.)
    }

    /// Compare with four initial max lines and one max roll per completed
    /// substat milestone. A newly revealed stat fills a line, never a fifth hit.
    pub(super) fn efficiency(&self, cfg: &Config, g: &Gear, rolls: &Rolls) -> f64 {
        let units: f64 = g
            .subs
            .iter()
            .zip(&rolls.lines)
            .filter(|(s, _)| self.counts(cfg, s.code))
            .map(|(s, line)| s.base / f64::from(line.cap))
            .sum();
        100. * units / (4 + g.level.min(12) / 3) as f64
    }

    /// None means at least one path passed. If only the order of previous
    /// rolls could change the verdict, an incomplete history cannot justify sale.
    pub(super) fn check(
        &self,
        cfg: &Config,
        g: &Gear,
        rolls: &Rolls,
        pct: f64,
        reasons: &mut Vec<String>,
    ) -> Option<&'static str> {
        let stage = (g.level.min(12) / 3) as usize;
        let mut failed = Vec::new();
        if self.counts(cfg, 8) {
            let speed = g.subs.iter().find(|s| s.code == 8).map_or(0., |s| s.base);
            // Hero and rare runes run out of actual hits earlier. Do not
            // suggest a power-up on the strength of an unreachable speed.
            let need = self.speed[stage..]
                .iter()
                .enumerate()
                .map(|(i, n)| n.saturating_sub(6 * rolls.remaining.min(i as u8)))
                .max()
                .unwrap_or_default();
            if speed >= f64::from(need) {
                reasons.push(format!("高速 · 精炼前速度 {speed} ≥ {need}"));
                return None;
            }
            failed.push(format!("精炼前速度 {speed} < {need}"));
        }

        let hits = self.chain.min(stage as u8);
        let mut uncertain = None;
        let mut best = 0;
        let mut closest = 0.;
        let mut count = 0;
        for (s, line) in g.subs.iter().zip(&rolls.lines) {
            if !self.counts(cfg, s.code) {
                continue;
            }
            count += 1;
            if s.code == 8 || rolls.hits + rolls.remaining < self.chain {
                continue;
            }
            best = best.max(line.chain[1]);
            if line.chain[1] < hits {
                continue;
            }
            // The initial value contributes to line strength, never to
            // consecutive hits. Test both conditions on the SAME line.
            let start = crate::rolls::initial_cap(s.code, g.ancient).unwrap_or(line.cap);
            let full = |n: u8| f64::from(start) + f64::from(line.cap) * f64::from(n);
            let ratio = 100. * s.base / full(hits.max(line.hits[0]));
            if ratio + 1e-9 < f64::from(self.quality_pct) {
                closest = f64::max(closest, ratio);
                continue;
            }
            let name = &cfg.metrics[&s.code].name;
            let max = full(line.hits[1]);
            if line.chain[0] < hits || 100. * s.base / max + 1e-9 < f64::from(self.quality_pct) {
                uncertain = Some(format!("{name} 的命中次数或顺序不确定，需核对逐档记录"));
                continue;
            }
            let hit = match line.chain[0] {
                0 => "初值".into(),
                1 => "首跳".into(),
                n => format!("{n} 连跳"),
            };
            reasons.push(format!(
                "有效连跳 · {name} {hit}，精炼前 {} ≥ {}",
                s.base,
                (max * f64::from(self.quality_pct) / 100.).ceil()
            ));
            return None;
        }
        if self
            .effective
            .iter()
            .any(|&k| k != 8 && self.counts(cfg, k))
        {
            failed.push(if rolls.hits + rolls.remaining < self.chain {
                format!(
                    "该品质最多强化已有词条 {} 次，达不到 {} 连跳",
                    rolls.hits + rolls.remaining,
                    self.chain
                )
            } else if closest > 0. {
                format!("单条强度 {closest:.1}% < {}%", self.quality_pct)
            } else if hits == 0 {
                "没有有效的非速度初值".into()
            } else {
                format!("其他有效属性最多连续命中 {best} 次，要求 {hits} 次")
            });
        }
        if count >= 3 && pct + 1e-9 >= f64::from(self.efficiency_pct) {
            reasons.push(format!(
                "多属性 · {count} 条有效，效率 {pct:.1}% ≥ {}%",
                self.efficiency_pct
            ));
            return None;
        }
        if let Some(reason) = uncertain {
            reasons.push(reason);
            return Some("复核");
        }
        failed.push(if count < 3 {
            format!("仅 {count} 条有效副属性，少于 3 条")
        } else {
            format!("多属性效率 {pct:.1}% < {}%", self.efficiency_pct)
        });
        reasons.push(format!("高标准未通过 · {}", failed.join("，")));
        Some("出售")
    }
}
