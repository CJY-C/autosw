use crate::{
    gear::{parse, Gear, Profile},
    score::{Config, Decision},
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
    pub items: Vec<Row>,
    pub history: Vec<Change>,
    pub config: Config,
    pub marks: Vec<String>,
}

impl Store {
    pub fn snapshot_id(&self, account: &str) -> Result<i64> {
        self.0
            .query_row(
                "SELECT id FROM snapshots WHERE account=? ORDER BY id DESC LIMIT 1",
                [account],
                |r| r.get(0),
            )
            .map_err(err)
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
    fn latest(&self, account: &str) -> Result<Option<String>> {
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
        self.save(parse(&fs::read(path).map_err(err)?)?)
    }
    pub fn save(&self, p: Profile) -> Result<(String, bool)> {
        let data = serde_json::to_string(&p).map_err(err)?;
        let old = self.latest(&p.account)?;
        if old.as_ref() == Some(&data) {
            return Ok((p.account, false));
        }
        let prev: Option<Profile> = old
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
        self.0
            .execute(
                "INSERT INTO snapshots(account,name,data,delta) VALUES(?,?,?,?)",
                params![p.account, p.name, data, delta],
            )
            .map_err(err)?;
        Ok((p.account, true))
    }
    pub fn report(&self, account: &str, config: Option<Config>) -> Result<Report> {
        let p: Profile =
            serde_json::from_str(&self.latest(account)?.ok_or("账号不存在")?).map_err(err)?;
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
        let marks = serde_json::from_str(
            &self
                .get(&format!("marks:{account}"))?
                .unwrap_or("[]".into()),
        )
        .map_err(err)?;
        let items = p
            .items
            .into_iter()
            .map(|gear| Row {
                decision: cfg.evaluate(&gear),
                gear,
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
            items,
            history,
            config: cfg,
            marks,
        })
    }
}
