use crate::{
    gear::{parse, Gear, Profile},
    review::{self, Book, Review},
    score::{Config, Decision},
    sync::{Kind, Receipt},
    Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{collections::HashMap, fs, path::Path};

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub struct Store(Connection);
#[derive(Serialize)]
pub struct Account {
    pub account: String,
    pub name: String,
    pub time: i64,
}
#[derive(Serialize)]
pub struct Change {
    pub time: i64,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}
#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub gear: Gear,
    #[serde(flatten)]
    pub decision: Decision,
}
#[derive(Serialize)]
pub struct Report {
    pub tracking: Option<crate::rta::Tracked>,
    pub roster: crate::rta::View,
    pub review: Review,
    pub items: Vec<Row>,
    pub history: Vec<Change>,
    pub config: Config,
    pub marks: Vec<String>,
}

#[derive(Default, Serialize)]
pub struct RuneTotals {
    pub upgrade: usize,
    pub finish: usize,
    pub keep: usize,
    pub sell: usize,
    pub check: usize,
    pub excluded: usize,
}

#[derive(Serialize)]
pub struct RulePreview {
    pub revision: u64,
    pub basic: RuneTotals,
    pub high: RuneTotals,
}

impl Store {
    pub(crate) fn snapshot_time(&self, account: &str) -> Result<u64> {
        self.0
            .query_row(
                "SELECT time FROM snapshots WHERE account=? ORDER BY id DESC LIMIT 1",
                [account],
                |r| r.get::<_, u64>(0),
            )
            .optional()
            .map_err(err)
            .map(|s| s.unwrap_or(0) * 1000)
    }
    pub fn open(path: &Path) -> Result<Self> {
        let c = Connection::open(path).map_err(err)?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS snapshots(id INTEGER PRIMARY KEY, account TEXT NOT NULL,name TEXT NOT NULL,time INTEGER DEFAULT(unixepoch()),data TEXT NOT NULL,delta TEXT NOT NULL);
 CREATE INDEX IF NOT EXISTS by_account ON snapshots(account,id);
 CREATE TABLE IF NOT EXISTS prefs(key TEXT PRIMARY KEY,value TEXT NOT NULL);").map_err(err)?;
        Ok(Self(c))
    }
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        self.0
            .query_row("SELECT value FROM prefs WHERE key=?", [key], |r| r.get(0))
            .optional()
            .map_err(err)
    }
    pub fn put(&self, key: &str, value: &str) -> Result<()> {
        self.0
            .execute("INSERT OR REPLACE INTO prefs VALUES(?,?)", [key, value])
            .map_err(err)?;
        Ok(())
    }
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut q=self.0.prepare("SELECT account,name,time FROM snapshots WHERE id IN (SELECT max(id) FROM snapshots GROUP BY account) ORDER BY id DESC").map_err(err)?;
        let out = q
            .query_map([], |r| {
                Ok(Account {
                    account: r.get(0)?,
                    name: r.get(1)?,
                    time: r.get(2)?,
                })
            })
            .map_err(err)?;
        out.collect::<rusqlite::Result<_>>().map_err(err)
    }
    pub(crate) fn latest(&self, account: &str) -> Result<Option<String>> {
        self.0
            .query_row(
                "SELECT data FROM snapshots WHERE account=? ORDER BY id DESC LIMIT 1",
                [account],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)
    }
    pub fn import(&self, path: &Path) -> Result<(String, bool)> {
        self.import_record(path, &mut Receipt::new(path))
    }
    pub(crate) fn import_record(
        &self,
        path: &Path,
        receipt: &mut Receipt,
    ) -> Result<(String, bool)> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            return Err("仅支持 JSON 文件".into());
        }
        let meta = fs::metadata(path).map_err(err)?;
        if !meta.is_file() || meta.len() > 128 * 1024 * 1024 {
            return Err("文件无效或超过 128 MB".into());
        }
        let modified = review::millis(meta.modified().map_err(err)?);
        let bytes = fs::read(path).map_err(err)?;
        if meta.len() != bytes.len() as u64
            || fs::metadata(path).and_then(|m| m.modified()).map_err(err)?
                != meta.modified().map_err(err)?
        {
            return Err("文件仍在写入".into());
        }
        if path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s.eq_ignore_ascii_case("live"))
            || (bytes.len() <= 2 * 1024 * 1024 && bytes.windows(8).any(|w| w == b"\"action\""))
        {
            let value: serde_json::Value =
                serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
                    .map_err(|_| "无法读取事件文件")?;
            if let Some(action) = value.get("action").and_then(serde_json::Value::as_str) {
                receipt.kind = match action {
                    "upgrade_rune" => Kind::Single,
                    "upgrade_runes" => Kind::Batch,
                    "review_required" => Kind::Partial,
                    _ => Kind::Other,
                };
                if let Some(id) = value["wizard_id"]
                    .as_u64()
                    .or_else(|| value["wizard_id"].as_str()?.parse().ok())
                {
                    receipt.account = id.to_string();
                }
            }
            if review::is_event(&value) {
                return self.import_event(&value, modified);
            }
            if value.get("action").is_some() && value.get("wizard_id").is_some() {
                return Ok((String::new(), false));
            }
        }
        receipt.kind = Kind::Profile;
        self.save_at(parse(&bytes)?, modified)
    }
    pub fn save(&self, p: Profile) -> Result<(String, bool)> {
        self.save_at(p, review::millis(std::time::SystemTime::now()))
    }
    fn save_at(&self, p: Profile, modified: u64) -> Result<(String, bool)> {
        let data = serde_json::to_string(&p).map_err(err)?;
        let old = self.latest(&p.account)?;
        let mut book = self.book(&p.account)?;
        if modified < book.last_live.max(book.baseline) && old.is_some() {
            return Ok((p.account, false));
        }
        if old.as_ref() == Some(&data) && book.last_live == 0 {
            if book.check_screen_profile(&p, modified) {
                book.baseline = modified;
                self.save_book(&p.account, &mut book)?;
                return Ok((p.account, true));
            }
            // A fresh export with identical content is still a watermark for
            // older, previously unobserved SWEX events.
            if modified > book.baseline {
                book.baseline = modified;
                self.put(
                    &format!("review:{}", p.account),
                    &serde_json::to_string(&book).map_err(err)?,
                )?;
            }
            return Ok((p.account, false));
        }
        let mut prev: Option<Profile> = old
            .map(|v| serde_json::from_str(&v))
            .transpose()
            .map_err(err)?;
        let mut map: HashMap<_, _> = prev
            .iter()
            .flat_map(|p| &p.items)
            .map(|g| (&g.id, g))
            .collect();
        let mut added = vec![];
        let mut changed = vec![];
        for item in &p.items {
            match map.remove(&item.id) {
                None => added.push(&item.id),
                Some(g) if item != g => changed.push(&item.id),
                _ => (),
            }
        }
        let mut removed: Vec<_> = map.into_keys().collect();
        removed.sort();
        let delta = serde_json::to_string(&(added, removed, changed)).map_err(err)?;
        let tx = self.0.unchecked_transaction().map_err(err)?;
        book.profile(prev.as_mut(), &p, modified)?;
        self.save_book(&p.account, &mut book)?;
        self.0
            .execute(
                "INSERT INTO snapshots(account,name,data,delta) VALUES(?,?,?,?)",
                params![p.account, p.name, data, delta],
            )
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok((p.account, true))
    }
    pub(crate) fn inventory(&self, account: &str) -> Result<(Profile, Book, Vec<String>)> {
        let mut p: Profile =
            serde_json::from_str(&self.latest(account)?.ok_or("账号不存在")?).map_err(err)?;
        let book = self.book(account)?;
        book.apply(&mut p);
        let marks = serde_json::from_str(
            &self
                .get(&format!("marks:{account}"))?
                .unwrap_or("[]".into()),
        )
        .map_err(err)?;
        Ok((p, book, marks))
    }
    /// Apply both modes to the exact same live inventory and roll history.
    /// Previewing unsaved thresholds must not mutate the account or its batch.
    pub fn preview_rules(&self, account: &str, mut config: Config) -> Result<RulePreview> {
        config.validate()?;
        let (p, mut book, marks) = self.inventory(account)?;
        book.prepare(&p, &marks);
        let marks: std::collections::HashSet<_> = marks.into_iter().collect();
        let mut totals = |enabled| {
            config.high_standard.enabled = enabled;
            let mut out = RuneTotals::default();
            for g in p.items.iter().filter(|g| g.kind == "符文") {
                if marks.contains(&g.id) {
                    out.excluded += 1;
                    continue;
                }
                let d = book.evaluate(&config, g);
                match d.action.as_str() {
                    "强化" if d.target == Some(15) => out.finish += 1,
                    "强化" => out.upgrade += 1,
                    "保留" => out.keep += 1,
                    "出售" => out.sell += 1,
                    "复核" => out.check += 1,
                    _ => out.excluded += 1,
                }
            }
            out
        };
        Ok(RulePreview {
            revision: book.revision(),
            basic: totals(false),
            high: totals(true),
        })
    }
    pub(crate) fn saved_config(&self, account: &str) -> Result<Config> {
        self.get(&format!("config:{account}"))?
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(err)
            .map(Option::unwrap_or_default)
    }
    pub fn report(&self, account: &str, config: Option<Config>) -> Result<Report> {
        let (p, mut book, marks) = self.inventory(account)?;
        let previous_sets = book.last_sets.clone();
        let tracking = book.prepare(&p, &marks);
        if book.last_sets != previous_sets {
            // Cache only the last complete recommendations. This does not
            // change the inventory or invalidate the current review revision.
            self.store_book(account, &book)?;
        }
        let key = format!("config:{account}");
        let cfg = match config {
            Some(c) => {
                c.validate()?;
                self.put(&key, &serde_json::to_string(&c).map_err(err)?)?;
                c
            }
            None => self
                .get(&key)?
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(err)?
                .unwrap_or_default(),
        };
        cfg.validate()?;
        let marked: std::collections::HashSet<_> = marks.iter().collect();
        let roster = p.roster.view(&p.items);
        let items: Vec<Row> = p
            .items
            .into_iter()
            .map(|gear| {
                let mut decision = book.evaluate(&cfg, &gear);
                if marked.contains(&gear.id) && gear.kind == "符文" {
                    decision.protect(&["本地已标记".to_owned()]);
                }
                Row { decision, gear }
            })
            .collect();
        let mut q = self
            .0
            .prepare("SELECT time,delta FROM snapshots WHERE account=? ORDER BY id DESC")
            .map_err(err)?;
        let records = q
            .query_map([account], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        let mut history = vec![];
        for row in records {
            let (time, json) = row.map_err(err)?;
            let (added, removed, changed) = serde_json::from_str(&json).map_err(err)?;
            history.push(Change {
                time,
                added,
                removed,
                changed,
            });
        }
        Ok(Report {
            tracking,
            roster,
            review: book.view(&cfg, &items, &marks),
            items,
            history,
            config: cfg,
            marks,
        })
    }
}
