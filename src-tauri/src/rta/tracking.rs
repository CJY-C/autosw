//! Opt-in, per-account targets. Persist preferences only; recompute the
//! selected runes, trial upgrades and shopping list on the live inventory.
use super::{Advice, Request, Snapshot};
use crate::{
    gear::{Gear, Profile},
    review::Book,
    score::{Config, Decision},
    storage::Store,
    Result,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tracking {
    pub request: Request,
    #[serde(default)]
    pub excluded: Vec<String>,
}
#[derive(Serialize)]
pub struct Tracked {
    pub settings: Tracking,
    pub advice: Advice,
    pub error: Option<String>,
    pub deferred: Vec<String>,
    pub complete: usize,
    pub met: usize,
}
impl Store {
    pub fn set_tracking(
        &self,
        account: &str,
        revision: u64,
        value: Option<Tracking>,
    ) -> Result<()> {
        let (p, mut book, marks) = self.inventory(account)?;
        if book.revision() != revision {
            return Err("仓库已更新，配装目标未更改".into());
        }
        if let Some(t) = &value {
            if t.excluded.len() > 10000
                || t.excluded.iter().any(|id| {
                    id.strip_prefix("符文-")
                        .and_then(|n| n.parse::<u64>().ok())
                        .is_none_or(|n| n == 0)
                })
            {
                return Err("排除的符文编号无效".into());
            }
            t.request.goals(&Snapshot::new(p, &book, &marks))?;
        }
        if book.tracking == value {
            return Ok(());
        }
        if book.tracking.as_ref().map(|v| &v.request) != value.as_ref().map(|v| &v.request) {
            book.last_sets.clear();
        }
        book.tracking = value;
        self.save_book(account, &mut book)
    }
}

impl Book {
    pub(crate) fn prepare(&mut self, p: &Profile, marks: &[String]) -> Option<Tracked> {
        self.stones = crate::score::stock::Index::new(&p.roster);
        self.needs.clear();
        self.deferred.clear();
        let settings = self.tracking.clone()?;
        let mut data = Snapshot::new(p.clone(), self, marks);
        data.blocked.extend(settings.excluded.iter().cloned());
        let (advice, complete, met, error) = match data.plan(settings.request.clone()) {
            Ok(plan) => {
                for (member, build) in settings.request.members.iter().zip(&plan.team.builds) {
                    if let Some(build) = build {
                        self.last_sets.insert(member.id.clone(), build.ids.clone());
                    }
                }
                self.needs
                    .extend(plan.advice.needs.iter().map(|n| (n.id.clone(), n.clone())));
                (plan.advice, plan.team.complete, plan.team.met, None)
            }
            Err(e) => (Advice::default(), 0, 0, Some(e)),
        };
        if complete < settings.request.members.len() {
            let present = p
                .items
                .iter()
                .map(|r| &r.id)
                .collect::<std::collections::HashSet<_>>();
            let pinned_artifacts = settings
                .request
                .members
                .iter()
                .flat_map(|m| m.artifacts.iter().flatten());
            for id in self.last_sets.values().flatten().chain(pinned_artifacts) {
                if !self.needs.contains_key(id)
                    && present.contains(id)
                    && !settings.excluded.contains(id)
                {
                    self.deferred.insert(id.clone());
                }
            }
        }
        Some(Tracked {
            settings,
            advice,
            error,
            complete,
            met,
            deferred: self.deferred.iter().cloned().collect(),
        })
    }
    pub(crate) fn consider_need(&self, cfg: &Config, g: &Gear, d: &mut Decision) {
        if self.deferred.contains(&g.id) && d.action == "出售" {
            d.action = "复核".into();
            d.reasons.insert(
                0,
                "已采用的 RTA 配装涉及此件，当前目标无法配齐，请先核对".into(),
            );
        }
        let Some(n) = self.needs.get(&g.id).filter(|n| n.level == g.level) else {
            return;
        };
        d.rta = Some(n.clone());
        if d.action == "出售" {
            let explicit = cfg.rules.iter().any(|r| r.action == "出售" && r.matches(g))
                || cfg
                    .below_cutoff(g, d.score, d.rolls.as_ref())
                    .is_some_and(|r| r.0 == "出售");
            if explicit {
                d.action = "复核".into();
                d.reasons
                    .insert(0, "配装需求与手动出售规则或止损线冲突".into());
            } else {
                d.action = if n.stage.is_some() {
                    "强化"
                } else {
                    "保留"
                }
                .into();
                d.target = n.stage;
                d.reasons
                    .insert(0, "单枚评分原建议出售，按已采用的配装目标调整".into());
            }
        }
        d.reasons.insert(0, n.reason.clone());
    }
}
