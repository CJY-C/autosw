use autosw::{
    gear::{parse, Profile},
    score::{Config, Rule, CUTS},
    storage::Store,
    watcher::watch,
};
use serde_json::{json, Value};
use std::{fs, path::Path, sync::mpsc, time::Duration};
const DEMO: &[u8] = include_bytes!("../../examples/demo.json");
fn sample() -> Value {
    serde_json::from_slice(DEMO).unwrap()
}
fn parse_value(v: Value) -> Profile {
    parse(v.to_string().as_bytes()).unwrap()
}
fn config() -> Config {
    Config::default()
}
#[test]
fn sample_decisions_and_formula() {
    let p = parse(DEMO).unwrap();
    assert_eq!(p.items.len(), 8);
    let row = |id: &str| config().evaluate(p.items.iter().find(|g| g.id == id).unwrap());
    let first = row("符文-1");
    assert_eq!(first.action, "出售");
    assert_eq!(first.potential, None);
    assert!(first.effective_pct.unwrap() < 85.);
    assert_eq!(first.parts[0], Some(6.));
    assert!((first.score.unwrap() - 10.123076923).abs() < 0.00001);
    assert_eq!(row("符文-2").action, "出售");
    assert_eq!(row("符文-2").target, None);
    assert_eq!(row("符文-3").action, "出售");
    assert_eq!(row("符文-4").action, "保护");
    assert_eq!(row("符文-5").action, "复核");
    assert_eq!(row("符文-5").score, None);
    assert_eq!(row("符文-6").action, "保护");
    assert_eq!(row("神器-1").target, None);
    assert_eq!(row("神器-1").action, "保留");
    assert_eq!(row("神器-2").action, "出售");
}
#[test]
fn each_cut_includes_exact_match() {
    let mut c = config();
    c.high_standard.enabled = false;
    for g in parse(DEMO)
        .unwrap()
        .items
        .into_iter()
        .filter(|g| g.id.ends_with("-1"))
    {
        let art = g.kind == "神器";
        for tier in 0..5 {
            c.tier = tier;
            let cut = CUTS[art as usize][tier];
            for s in &g.subs {
                c.metrics.get_mut(&s.code).unwrap().weight = 0.;
            }
            let stat = &g.subs[0];
            let m = c.metrics.get_mut(&stat.code).unwrap();
            m.avg = 1.;
            m.weight = cut / stat.base;
            assert_eq!(c.evaluate(&g).action, if art { "保留" } else { "强化" });
            c.metrics.get_mut(&stat.code).unwrap().weight -= 0.01;
            assert_eq!(c.evaluate(&g).action, "出售");
        }
    }
}
#[test]
fn protection_overrides_custom_rules() {
    let mut data = sample();
    data["rune_lock_list"] = json!([{"rune_id":1}]);
    data["world_arena_rune_equip_list"] = json!([{"rune_id":2}]);
    data["artifacts"][0]["sec_effects"][0][4] = json!(1);
    data["artifacts"][1]["locked"] = json!(true);
    let mut c = config();
    for action in ["保留", "出售"] {
        c.rules.push(Rule {
            action: action.into(),
            quality: 3,
            ..Default::default()
        })
    }
    for g in parse_value(data).items {
        assert_eq!(
            c.evaluate(&g).action,
            match g.id.as_str() {
                "符文-3" => "强化",
                "符文-5" => "复核",
                _ => "保护",
            }
        );
    }
    let mut v = sample();
    v["world_arena_rune_equip_list"] = Value::Null;
    v["artifact_lock_list"] = Value::Null;
    assert!(parse_value(v)
        .items
        .iter()
        .all(|g| c.evaluate(g).action != "出售"));
}
#[test]
fn snapshots_are_atomic_and_account_scoped() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let (id, changed) = db.save(parse(DEMO).unwrap()).unwrap();
    assert!(changed);
    assert!(!db.save(parse(DEMO).unwrap()).unwrap().1);
    let mut p = parse(DEMO).unwrap();
    p.items.remove(0);
    p.items[0].level += 1;
    db.save(p).unwrap();
    assert!(parse(b"{").is_err());
    assert!(parse(b"{}").is_err());
    let mut c = config();
    c.tier = 4;
    let report = db.report(&id, Some(c)).unwrap();
    assert_eq!(report.history.len(), 2);
    assert_eq!(report.history[0].removed.len(), 1);
    assert_eq!(report.history[0].changed.len(), 1);
    let mut p = parse(DEMO).unwrap();
    p.account = "2".into();
    db.save(p).unwrap();
    assert_eq!(db.accounts().unwrap().len(), 2);
    assert_eq!(db.report("2", None).unwrap().config.tier, 2);
    assert_eq!(db.report(&id, None).unwrap().config.tier, 4);
    let mut invalid = config();
    invalid.metrics.get_mut(&8).unwrap().avg = 0.;
    assert!(db.report(&id, Some(invalid)).is_err());
}
#[test]
fn directory_waits_for_complete_json() {
    let root = std::env::temp_dir().join(format!("autosw-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let (tx, rx) = mpsc::channel();
    let monitor = watch(&root, move |path| {
        tx.send(fs::read(path.unwrap()).unwrap()).unwrap()
    })
    .unwrap();
    fs::write(root.join("other.txt"), "ignored").unwrap();
    let path = root.join("test.JSON");
    fs::write(&path, "{").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    fs::write(&path, DEMO).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(6)).unwrap(), DEMO);
    drop(monitor);
    fs::remove_file(path).unwrap();
    fs::remove_file(root.join("other.txt")).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn set_ids_and_duplicate_inventory_protection() {
    let mut v = sample();
    let mut copy = v["runes"][3].clone();
    copy["locked"] = json!(true);
    v["runes"].as_array_mut().unwrap().insert(0, copy);
    for (i, set) in [15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25]
        .iter()
        .enumerate()
    {
        let mut rune = v["runes"][1].clone();
        rune["rune_id"] = json!(i + 200);
        rune["set_id"] = json!(set);
        v["runes"].as_array_mut().unwrap().push(rune);
    }
    let p = parse_value(v);
    assert_eq!(p.items.len(), 19);
    assert!(p
        .items
        .iter()
        .find(|g| g.id == "符文-4")
        .unwrap()
        .protected
        .iter()
        .any(|r| r.contains("锁定")));
    for (i, name) in [
        "意志", "保护", "反击", "覆灭", "斗志", "决心", "发扬", "命中", "韧性", "封印", "无形",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            p.items
                .iter()
                .find(|g| g.id == format!("符文-{}", 200 + i))
                .unwrap()
                .group,
            *name
        );
    }
}

#[test]
fn desktop_payload_round_trip_and_persisted_rules() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let (id, _) = db.import(Path::new("../examples/demo.json")).unwrap();
    let mut options = serde_json::to_value(config()).unwrap();
    options["metrics"]["8"]["weight"] = json!(2.0);
    options["rules"] = json!([{"action":"忽略","group":"迅速","slot":6,"main":4,"sub":8,"min":10,"quality":3,"level":3}]);
    let custom = serde_json::from_value(options).unwrap();
    let r = db.report(&id, Some(custom)).unwrap();
    let ui = serde_json::to_value(r).unwrap();
    let items = ui["items"].as_array().unwrap();
    let rune = items.iter().find(|g| g["id"] == "符文-2").unwrap();
    assert_eq!(rune["parts"][0], 4.);
    assert_eq!(rune["action"], "忽略");
    assert_eq!(db.report(&id, None).unwrap().config.rules.len(), 1);
}

#[test]
fn legacy_snapshot_and_rule_use_current_game_names() {
    for (old, new) in [
        ("元气", "祝福"),
        ("破坏", "覆灭"),
        ("强化", "发扬"),
        ("宽容", "韧性"),
    ] {
        let mut g = serde_json::to_value(parse(DEMO).unwrap().items[0].clone()).unwrap();
        g["group"] = json!(old);
        let g: autosw::gear::Gear = serde_json::from_value(g).unwrap();
        let rule: Rule = serde_json::from_value(json!({"action":"强化","group":old})).unwrap();
        assert_eq!(g.group, new);
        assert_eq!(rule.group, new);
        assert_eq!(rule.action, "强化");
    }
}
