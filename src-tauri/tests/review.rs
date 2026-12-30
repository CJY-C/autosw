use autosw::{
    gear::{parse, Gear},
    review::{millis, Pick},
    rolls::analyze,
    score::{Config, Cutoff, Rule},
    storage::Store,
};
use serde_json::{json, Value};
use std::{path::Path, time::SystemTime};

const ACCOUNT: &str = "1001";
fn rune(id: u64, level: i64, spd: i64, hp: i64, cr: i64) -> Value {
    let main = if level == 15 { 63 } else { 11 + 3 * level };
    json!({"rune_id":id, "slot_no":6, "set_id":13, "class":6, "extra":5,
      "upgrade_curr":level, "pri_eff":[4,main], "prefix_eff":[11,4],
      "sec_eff":[[8,spd,0,0],[2,hp,0,0],[9,cr,0,0],[6,6,0,0]]})
}
fn profile(runes: Vec<Value>) -> autosw::gear::Profile {
    let data = json!({"wizard_info":{"wizard_id":1001},"runes":runes,
       "rune_lock_list":[],"world_arena_rune_equip_list":[],"unit_list":[],"artifacts":[]});
    parse(data.to_string().as_bytes()).unwrap()
}
fn gear(v: Value) -> Gear {
    profile(vec![v]).items.remove(0)
}
fn store(n: u64) -> Store {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile((1..=n).map(|i| rune(i, 0, 6, 5, 4)).collect()))
        .unwrap();
    let mut c = Config::default();
    c.rules.push(Rule {
        action: "强化".into(),
        level: Some(0),
        ..Rule::default()
    });
    db.report(ACCOUNT, Some(c)).unwrap();
    db
}
fn event(r: Value) -> Value {
    json!({"action":"upgrade_rune","wizard_id":ACCOUNT,"rune":r})
}
fn send(db: &Store, v: Value) -> bool {
    db.import_event(&v, millis(SystemTime::now())).unwrap().1
}
fn plan(db: &Store, n: usize) {
    let rev = db.report(ACCOUNT, None).unwrap().review.revision;
    db.plan_review(
        ACCOUNT,
        rev,
        3,
        &(1..=n)
            .map(|i| Pick {
                id: format!("符文-{i}"),
                position: i * 2 - 1,
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();
}

fn carry(db: &Store, number: u64, selected: &[(u64, usize)]) -> autosw::Result<()> {
    let rev = db.report(ACCOUNT, None)?.review.revision;
    db.advance_review(
        ACCOUNT,
        rev,
        number,
        &selected
            .iter()
            .map(|(id, position)| Pick {
                id: format!("符文-{id}"),
                position: *position,
            })
            .collect::<Vec<_>>(),
    )
}

#[test]
fn keep_and_advance_excludes_sold_and_blocked_but_retains_previous_result_positions() {
    let db = store(9);
    plan(&db, 5);
    assert!(carry(&db, 1, &[(1, 1)]).is_err());
    for id in 1..=5 {
        send(&db, event(rune(id, 3, 12, 5, 4)));
    }
    send(
        &db,
        json!({"wizard_id":ACCOUNT,"action":"sell_rune","rune_id_list":[2,4]}),
    );
    db.put("marks:1001", r#"["符文-3"]"#).unwrap();
    for invalid in [
        &[(2, 1), (1, 2)],
        &[(3, 1), (1, 2)],
        &[(5, 1), (1, 1)],
        &[(5, 1), (5, 4)],
        &[(5, 1), (1, 6)],
    ] {
        assert!(carry(&db, 1, invalid).is_err());
    }
    carry(&db, 1, &[(5, 1), (1, 5)]).unwrap();
    assert!(carry(&db, 1, &[(5, 1)]).is_err());
    let r = db.report(ACCOUNT, None).unwrap();
    let b = &r.review.sessions[0];
    assert!(b.open);
    assert_eq!((b.previous, b.goal), (Some(1), Some(6)));
    assert_eq!(b.entries[0].id, "符文-5");
    assert_eq!(b.entries[1].position, Some(5));
    assert_eq!(b.entries[1].before.as_ref().unwrap().gear.level, 3);
    for level in [6, 9, 12, 15] {
        for id in [1, 5] {
            assert!(send(
                &db,
                event(rune(id, level, 6 + level.min(12) * 2, 5, 4))
            ));
        }
        let r = db.report(ACCOUNT, None).unwrap();
        let b = &r.review.sessions[0];
        assert_eq!(b.goal, Some(level));
        assert!(!b.open && !b.unexpected);
        assert_eq!(
            b.entries[0].id,
            if level == 6 { "符文-5" } else { "符文-1" }
        );
        assert_eq!(
            b.entries[0]
                .after
                .as_ref()
                .unwrap()
                .decision
                .rolls
                .as_ref()
                .unwrap()
                .chain,
            [level.min(12) as u8 / 3; 2]
        );
        assert_eq!(carry(&db, b.number, &[(1, 1), (5, 2)]).is_ok(), level < 15);
    }
}

fn screen(level: i64) -> autosw::screen::vision::Reading {
    autosw::screen::vision::Reading {
        title: "暴走符文(6)".into(),
        level,
        main: (4, if level == 15 { 63 } else { 11 + 3 * level }),
        lines: vec![(2, 5), (6, 6), (8, 6 + 2 * level.min(12)), (9, 4), (11, 4)],
    }
}
#[test]
fn read_only_chain_survives_late_swex_and_never_changes_inventory() {
    let db = store(1);
    plan(&db, 1);
    let mut wrong = screen(3);
    wrong.main.1 = 200;
    let revision = db.report(ACCOUNT, None).unwrap().review.revision;
    assert!(db.record_screen(ACCOUNT, revision, 1, &wrong).is_err());
    for n in 1..=5u64 {
        let level = n as i64 * 3;
        let rev = db.report(ACCOUNT, None).unwrap().review.revision;
        assert!(db.record_screen(ACCOUNT, rev, n, &screen(level)).unwrap());
        assert!(db.record_screen(ACCOUNT, rev, n, &screen(level)).is_err());
        let r = db.report(ACCOUNT, None).unwrap();
        let b = &r.review.sessions[0];
        assert!(!b.open && b.entries[0].screen);
        assert_eq!(r.items[0].gear.level, 0);
        assert_eq!(r.review.live, 0);
        let rolls = b.entries[0]
            .after
            .as_ref()
            .unwrap()
            .decision
            .rolls
            .as_ref()
            .unwrap();
        assert_eq!(rolls.maxed, [n.min(4) as u8; 2]);
        assert_eq!(rolls.chain, [n.min(4) as u8; 2]);
        if n < 5 {
            carry(&db, n, &[(1, 1)]).unwrap()
        }
    }
    assert!(send(&db, event(rune(1, 1, 6, 5, 4))));
    assert_eq!(db.report(ACCOUNT, None).unwrap().review.sessions.len(), 5);
    for n in 1..=5 {
        assert!(send(&db, event(rune(1, n * 3, 6 + 6 * n.min(4), 5, 4))));
        let r = db.report(ACCOUNT, None).unwrap();
        assert_eq!(r.items[0].gear.level, n * 3);
        assert_eq!(r.review.sessions.len(), 5);
        assert!(!r.review.sessions[5 - n as usize].entries[0].screen);
    }
}

#[test]
fn newer_unchanged_profile_stops_a_false_screen_estimate() {
    let db = store(1);
    plan(&db, 1);
    let revision = db.report(ACCOUNT, None).unwrap().review.revision;
    db.record_screen(ACCOUNT, revision, 1, &screen(3)).unwrap();
    assert!(db.save(profile(vec![rune(1, 0, 6, 5, 4)])).unwrap().1);
    let r = db.report(ACCOUNT, None).unwrap();
    assert!(r.review.sessions[0].unexpected);
    assert!(r.review.sessions[0].entries[0].issue.is_some());
    assert!(carry(&db, 1, &[(1, 1)]).is_err());
    assert_eq!(r.items[0].gear.level, 0);
}
#[test]
fn late_different_screen_result_flags_next_stage_without_adding_a_duplicate() {
    let db = store(1);
    plan(&db, 1);
    let rev = db.report(ACCOUNT, None).unwrap().review.revision;
    db.record_screen(ACCOUNT, rev, 1, &screen(3)).unwrap();
    carry(&db, 1, &[(1, 1)]).unwrap();
    send(&db, event(rune(1, 3, 11, 5, 4)));
    let r = db.report(ACCOUNT, None).unwrap();
    assert_eq!(r.review.sessions.len(), 2);
    assert!(r.review.sessions[0].unexpected);
    assert!(r.review.sessions[1].unexpected);
    assert!(!r.review.sessions[1].entries[0].screen);
    assert_eq!(
        r.review.sessions[0].entries[0]
            .before
            .as_ref()
            .unwrap()
            .gear
            .subs[0]
            .base,
        11.
    );
}

#[test]
fn review_reads_batch_quote_without_exposing_a_click_target() {
    use autosw::screen::vision::{Frame, Page, Word, H, W};
    let mut frame = Frame {
        rgb: vec![0; W * H * 3],
        words: [
            (775, 218, "强化属性"),
            (730, 314, "已选符文数量："),
            (868, 314, "3个"),
            (775, 450, "+6"),
            (673, 711, "强化费用"),
            (872, 711, "2,100,000"),
            (915, 827, "取消"),
        ]
        .into_iter()
        .map(|(x, y, text)| Word {
            x,
            y,
            text: text.into(),
        })
        .collect(),
    };
    assert_eq!(frame.page(), Page::Unknown);
    let q = frame.review_quote().unwrap();
    assert_eq!((q.count, q.goal, q.cost), (3, 6, 2100000));
    frame.words[5].text = "2,100,00".into();
    assert!(frame.review_quote().is_none());
}

#[test]
fn swex_plugin_to_real_watcher_to_store_across_five_stages() {
    use autosw::{
        sync::{health, install_plugin, Activity, Kind, Outcome},
        watcher::watch,
    };
    use std::{fs, process::Command, sync::mpsc, time::Duration};
    let root = std::env::temp_dir().join(format!(
        "AutoSW 插件 {} {}",
        std::process::id(),
        millis(SystemTime::now())
    ));
    let plugins = root.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let mut activity = Activity::default();
    assert_eq!(health(&root, &activity, ACCOUNT).plugin, "missing");
    install_plugin(&root).unwrap();
    assert!(install_plugin(&root).is_err());
    assert_eq!(health(&root, &activity, ACCOUNT).plugin, "current");
    let (tx, rx) = mpsc::channel();
    let observer = watch(&root, move |file| {
        let _ = tx.send(file);
    })
    .unwrap();
    let db = store(1);
    plan(&db, 1);
    // Run the actual JS file, using SWEX's public plugin contract. Only
    // the game data is synthetic. Both file creation and watching are real.
    let fire = |command: &str, response: Value| {
        let result=Command::new("node").arg("-e").arg(r#"
            const root = process.argv[1];
            const plugin = require(require('node:path').join(root,'plugins','AutoSWReview.js'));
            const proxy = new (require('node:events').EventEmitter)();
            proxy.log = x => { if (x.type==='error') throw Error(x.message); };
            plugin.init(proxy, {Config:{Plugins:{AutoSWReview:{enabled:true}}, App:{filesPath:root}}});
            proxy.emit("apiCommand", {wizard_id:1001,rune_id_list:[1],command:process.argv[2]}, JSON.parse(process.argv[3]));
        "#).arg(&root).arg(command).arg(response.to_string()).output().expect("Node.js required for SWEX plugin integration");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap()
    };
    for n in 1..=5 {
        let file = fire(
            "UpgradeRuneList_v2",
            json!({"rune_info_list":[{"rune":rune(1,n*3,6+6*n.min(4),5,4)}]}),
        );
        let (info, result) = db.observe(&file);
        assert!(result.unwrap());
        assert_eq!(info.kind, Kind::Batch);
        assert_eq!(info.outcome, Outcome::Updated);
        activity.record(info);
        let status = health(&root, &activity, ACCOUNT);
        assert_eq!(status.pulse.unwrap().count, 1);
        assert!(status.live_dir);
        assert!(!status.upgrade.unwrap().different);
        assert!(health(&root, &activity, "other").upgrade.unwrap().different);
        assert_eq!(health(&root.join("live"), &activity, ACCOUNT).root, "child");
        let (cached, replayed) = db.observe(&file);
        assert!(!replayed.unwrap());
        assert_eq!(cached.outcome, Outcome::Updated);
        let r = db.report(ACCOUNT, None).unwrap();
        let b = &r.review.sessions[0];
        assert_eq!(b.goal, Some(n * 3));
        assert!(!b.open && !b.unexpected);
        let after = b.entries[0].after.as_ref().unwrap();
        assert_eq!(after.gear.level, n * 3);
        assert_eq!(after.decision.action, if n == 5 { "保留" } else { "强化" });
        assert_eq!(after.decision.rolls.as_ref().unwrap().hits, n.min(4) as u8);
        if n < 5 {
            carry(&db, n as u64, &[(1, 1)]).unwrap();
        }
    }
    let file = fire("PowerUpRunes", json!({"rune_info_list":[]}));
    let (info, warning) = db.observe(&file);
    assert!(warning.is_err());
    assert_eq!((info.kind, info.outcome), (Kind::Partial, Outcome::Error));
    observer.rescan().unwrap();
    let p = rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    assert!(!db.observe(&p).1.unwrap());
    assert_eq!(db.report(ACCOUNT, None).unwrap().review.sessions.len(), 5);
    drop(observer);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn max_history_and_bounds_never_count_innate_or_grind() {
    let mut g = gear(rune(1, 12, 30, 5, 4));
    g.subs[0].grind = 5.;
    let a = analyze(&g, &[]).unwrap();
    assert_eq!(
        (a.hits, a.maxed, a.chain, a.remaining),
        (4, [4, 4], [4, 4], 0)
    );
    assert_eq!(a.lines[0].ceiling, 30);
    assert_eq!(a.order, vec![Some(8); 4]);
    assert_eq!(a.gains, vec![None; 4]);
    // 16 SPD can be 6 + 5 + 5 or 4 + 6 + 6, or 6 + 4 + 6.
    let g = gear(rune(1, 6, 16, 5, 4));
    let a = analyze(&g, &[]).unwrap();
    assert_eq!(a.maxed, [0, 2]);
    assert_eq!(a.lines[0].hits, [2, 2]);
    assert_eq!((a.lines[0].ceiling, a.lines[1].ceiling), (28, 21));
    assert_eq!(
        analyze(&g, &[gear(rune(1, 0, 6, 5, 4))]).unwrap().maxed,
        [0, 1]
    );
    let a = analyze(&g, &[gear(rune(1, 0, 6, 5, 4)), gear(rune(1, 3, 12, 5, 4))]).unwrap();
    assert_eq!(a.maxed, [1, 1]);
    assert_eq!(a.gains, [Some(6), Some(4)]);
    // Locked and converted have different meanings. A grind isn't a roll.
    let mut converted = g;
    converted.subs[0].converted = true;
    assert!(analyze(&converted, &[]).is_none());
}
#[test]
fn non_speed_quad_and_ancient_base() {
    let g = gear(rune(1, 15, 6, 40, 4));
    let info = analyze(&g, &[]).unwrap();
    assert_eq!(info.lines[1].chain, [4, 4]);
    assert_eq!(info.lines[1].maxed, [4, 4]);
    assert_eq!(info.lines[0].hits, [0, 0]);
    let mut a = rune(1, 12, 31, 6, 5);
    a["class"] = json!(16);
    let info = analyze(&gear(a), &[]).unwrap();
    assert_eq!(info.lines[0].maxed, [4, 4]);
    let g = gear(rune(1, 12, 31, 6, 5));
    assert!(analyze(&g, &[]).is_none());
    assert_eq!(Config::default().evaluate(&g).action, "复核");
}
#[test]
fn rare_only_rolls_twice_and_new_lines_are_not_rolls() {
    let mut a = rune(1, 6, 17, 5, 4);
    a["extra"] = json!(3);
    a["sec_eff"].as_array_mut().unwrap().truncate(2);
    let a = gear(a);
    let mut b = rune(1, 12, 17, 5, 6);
    b["extra"] = json!(3);
    let b = gear(b);
    let x = analyze(&a, &[]).unwrap();
    assert_eq!((x.hits, x.remaining, x.reveals), (2, 0, 2));
    assert_eq!(x.lines[0].ceiling, 17);
    let z = analyze(&b, &[a]).unwrap();
    assert_eq!(
        (z.maxed, z.chain, z.lines[2].hits),
        (x.maxed, [2, 2], [0, 0])
    );
    let mut zero = rune(1, 0, 6, 5, 4);
    zero["extra"] = json!(1);
    zero["sec_eff"] = json!([]);
    let z = analyze(&gear(zero), &[]).unwrap();
    assert_eq!((z.hits, z.maxed, z.remaining, z.reveals), (0, [0, 0], 0, 4));
}

#[test]
fn observing_alternating_stages_distinguishes_chain_and_total() {
    let db = store(1);
    for r in [
        rune(1, 3, 12, 5, 4),
        rune(1, 6, 12, 13, 4),
        rune(1, 9, 16, 13, 4),
    ] {
        assert!(send(&db, event(r)));
    }
    let last = rune(1, 9, 16, 13, 4);
    let now = analyze(&gear(last.clone()), &[]).unwrap();
    assert_eq!(now.chain, [1, 2]);
    let report = db.report(ACCOUNT, None).unwrap();
    let observed = report.items[0].decision.rolls.as_ref().unwrap();
    assert_eq!(
        (observed.lines[0].hits, observed.chain, observed.maxed),
        ([2, 2], [1, 1], [2, 2])
    );
    assert_eq!(observed.order, [Some(8), Some(2), Some(8)]);
    assert_eq!(observed.gains, [Some(6), Some(8), Some(4)]);
    let past = &report.review.sessions[1].entries[0]
        .after
        .as_ref()
        .unwrap()
        .decision;
    assert_eq!(past.rolls.as_ref().unwrap().order, [Some(8), Some(2)]);
    db.save(profile(vec![last])).unwrap();
    let synced = db.report(ACCOUNT, None).unwrap();
    assert_eq!(synced.review.live, 0);
    assert_eq!(synced.review.sessions.len(), 3);
    assert_eq!(synced.items[0].decision.rolls.as_ref(), Some(observed));
    let old = &synced.review.sessions[1].entries[0];
    assert!(old.issue.is_some());
}
#[test]
fn thresholds_defer_ambiguous_rolls_and_keep_custom_protection() {
    let mut c = Config::default();
    let g = gear(rune(1, 6, 16, 5, 4));
    c.cutoffs.push(Cutoff {
        stat: -1,
        minima: [0., 1., 2., 2.],
        ..Default::default()
    });
    assert_eq!(c.evaluate(&g).action, "复核");
    c.cutoffs[0].stat = -2;
    assert_eq!(c.evaluate(&g).action, "强化");
    let g = gear(rune(1, 9, 16, 13, 4));
    assert_eq!(c.evaluate(&g).action, "复核");
    let mut g = gear(rune(1, 9, 12, 13, 10));
    assert_eq!(c.evaluate(&g).action, "出售");
    c.rules.push(Rule {
        action: "保留".into(),
        main: 4,
        ..Default::default()
    });
    assert_eq!(c.evaluate(&g).action, "强化");
    g.protected.push("已装备".into());
    assert_eq!(c.evaluate(&g).action, "保护");
    c.cutoffs[0].minima[3] = 4.5;
    assert!(c.validate().is_err());
    let mut v = serde_json::to_value(Config::default()).unwrap();
    v.as_object_mut().unwrap().remove("cutoffs");
    assert!(serde_json::from_value::<Config>(v)
        .unwrap()
        .cutoffs
        .is_empty());
}

#[test]
fn partial_plan_matches_by_identity_not_arrival_and_sold_cells_stay() {
    let db = store(5);
    plan(&db, 3);
    let rev = db.report(ACCOUNT, None).unwrap().review.revision;
    let pick = Pick {
        id: "符文-4".into(),
        position: 4,
    };
    assert!(db
        .plan_review(ACCOUNT, rev, 3, std::slice::from_ref(&pick))
        .is_err());
    assert!(send(&db, event(rune(2, 1, 6, 5, 4))));
    assert!(db.report(ACCOUNT, None).unwrap().review.sessions[0].open);
    let first = event(rune(2, 3, 12, 5, 4));
    assert!(send(&db, first.clone()));
    assert!(!send(&db, first));
    let batch = json!({"action":"upgrade_runes","wizard_id":ACCOUNT,
       "runes":[rune(3,3,6,5,9),rune(1,3,6,11,4),rune(2,3,12,5,4)], "rune_id_list":[3,2,1]});
    assert!(send(&db, batch.clone()));
    assert!(!send(&db, batch));
    assert!(db.plan_review(ACCOUNT, rev, 3, &[pick]).is_err());
    let r = db.report(ACCOUNT, None).unwrap();
    assert_eq!(r.review.sessions.len(), 1);
    let b = &r.review.sessions[0];
    assert!(!b.open && !b.unexpected);
    assert!(b
        .entries
        .iter()
        .all(|e| e.after.is_some() && e.issue.is_none()));
    assert_eq!(b.submitted, ["符文-3", "符文-2", "符文-1"]);
    assert_eq!(b.entries[1].position, Some(3));
    assert_eq!(b.entries[1].before.as_ref().unwrap().gear.level, 0);
    assert_eq!(b.entries[1].after.as_ref().unwrap().gear.subs[0].base, 12.);
    assert_eq!(r.items.len(), 5);
    assert_eq!(r.review.live, 3);
    assert!(send(
        &db,
        json!({"action":"sell_rune","wizard_id":ACCOUNT,"rune_id_list":[2]})
    ));
    let r = db.report(ACCOUNT, None).unwrap();
    assert_eq!(r.items.len(), 4);
    let b = &r.review.sessions[0];
    assert!(b.entries[1].sold);
    assert_eq!(b.entries[2].id, "符文-3");
    assert!(!send(&db, event(rune(2, 3, 12, 5, 4))));
}
#[test]
fn invalid_events_are_atomic_and_account_scoped() {
    let db = store(5);
    let before = db.report(ACCOUNT, None).unwrap().review.revision;
    let mut wrong = rune(2, 3, 12, 5, 4);
    wrong["wizard_id"] = json!(1002);
    let bad =
        json!({"action":"upgrade_runes","wizard_id":ACCOUNT,"runes":[rune(1,3,12,5,4),wrong]});
    assert!(db.import_event(&bad, u64::MAX).is_err());
    let bad = json!({"action":"upgrade_runes","wizard_id":ACCOUNT,"runes":[rune(1,3,12,5,4)],"rune_id_list":[5,1]});
    assert!(db.import_event(&bad, u64::MAX).is_err());
    assert!(!db.import_event(&event(rune(1, 3, 12, 5, 4)), 0).unwrap().1);
    assert_eq!(db.report(ACCOUNT, None).unwrap().review.revision, before);
    let v = event(rune(1, 3, 12, 13, 4));
    assert!(send(&db, v));
    let r = db.report(ACCOUNT, None).unwrap();
    assert_eq!(r.items[0].decision.action, "复核");
    assert!(r.review.sessions[0].entries[0].issue.is_some());
    assert!(send(
        &db,
        json!({"action":"equip_rune","wizard_id":ACCOUNT,"rune_id":2})
    ));
    assert!(send(&db, event(rune(2, 3, 12, 5, 4))));
    assert_eq!(
        db.report(ACCOUNT, None).unwrap().items[1].decision.action,
        "保护"
    );
}

#[test]
fn full_export_closes_planned_batch_and_surprise_disables_mapping() {
    let db = store(3);
    plan(&db, 2);
    db.save(profile(vec![
        rune(1, 3, 12, 5, 4),
        rune(2, 3, 6, 5, 10),
        rune(3, 3, 12, 5, 4),
    ]))
    .unwrap();
    let r = db.report(ACCOUNT, None).unwrap();
    let b = &r.review.sessions[0];
    assert_eq!(b.source, "整仓对比");
    assert!(b.unexpected && !b.open);
    assert_eq!(b.entries.len(), 3);
    assert_eq!(r.review.live, 0);
    let db = store(1);
    plan(&db, 1);
    db.stop_review(ACCOUNT, 1).unwrap();
    assert!(db.stop_review(ACCOUNT, 1).is_err());
}

#[test]
fn shipped_batch_uses_two_sorts_and_retains_all_positions() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let (account, _) = db
        .import(Path::new("../examples/batch-before.json"))
        .unwrap();
    let event: Value =
        serde_json::from_slice(include_bytes!("../../examples/batch-result.json")).unwrap();
    assert!(db.import_event(&event, u64::MAX).unwrap().1);
    let r = db.report(&account, None).unwrap();
    let batch = &r.review.sessions[0];
    assert_eq!(batch.entries.len(), 10);
    assert_eq!(batch.entries[0].id, "符文-101");
    assert_eq!(
        batch.entries[1]
            .after
            .as_ref()
            .unwrap()
            .decision
            .rolls
            .as_ref()
            .unwrap()
            .maxed,
        [4, 4]
    );
    for e in &batch.entries {
        assert!(e.issue.is_none(), "{} {:?}", e.id, e.issue);
        let a = &e.after.as_ref().unwrap().decision;
        assert_eq!(
            a.action,
            if matches!(
                e.id.as_str(),
                "符文-101" | "符文-102" | "符文-105" | "符文-107"
            ) {
                "强化"
            } else {
                "出售"
            },
            "{} {:?}",
            e.id,
            a.reasons
        );
    }
    let preview = db.preview_rules(&account, r.config.clone()).unwrap();
    assert_eq!((preview.basic.finish, preview.basic.sell), (6, 4));
    assert_eq!((preview.high.finish, preview.high.sell), (4, 6));
    let mut legacy = r.config.clone();
    legacy.high_standard.use_split = false;
    let old = db.preview_rules(&account, legacy).unwrap();
    assert_eq!((old.high.finish, old.high.sell), (3, 7));
    let picks: Vec<_> = [(101, 1), (105, 4), (102, 7), (107, 10)]
        .into_iter()
        .map(|(id, position)| Pick {
            id: format!("符文-{id}"),
            position,
        })
        .collect();
    db.advance_review(&account, r.review.revision, batch.number, &picks)
        .unwrap();
    let event: Value =
        serde_json::from_slice(include_bytes!("../../examples/batch-finished.json")).unwrap();
    assert!(db.import_event(&event, u64::MAX).unwrap().1);
    let result = db.report(&account, None).unwrap();
    let final_batch = &result.review.sessions[0];
    assert_eq!(final_batch.goal, Some(15));
    assert_eq!(final_batch.previous, Some(batch.number));
    assert!(!final_batch.open && !final_batch.unexpected);
    for (pick, e) in picks.iter().zip(&final_batch.entries) {
        assert_eq!(pick.id, e.id);
        assert_eq!(Some(pick.position), e.position);
        assert!(e.issue.is_none());
        let a = e.before.as_ref().unwrap();
        let b = e.after.as_ref().unwrap();
        assert_eq!(a.decision.action, "强化");
        assert_eq!(a.decision.target, Some(15));
        assert_eq!(b.decision.action, "保留");
        assert_eq!(b.decision.target, None);
        assert_eq!(a.decision.rolls, b.decision.rolls);
        assert_eq!(a.decision.effective_pct, b.decision.effective_pct);
    }
    assert!(db
        .advance_review(&account, result.review.revision, final_batch.number, &picks)
        .is_err());
}

#[test]
fn last_stage_rejects_wrong_main_stat_and_changed_substats() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile(vec![rune(1, 12, 30, 5, 4)])).unwrap();
    let revision = db.report(ACCOUNT, None).unwrap().review.revision;
    let one = [Pick {
        id: "符文-1".into(),
        position: 1,
    }];
    assert!(db.plan_review(ACCOUNT, revision, 18, &one).is_err());
    db.plan_review(ACCOUNT, revision, 15, &one).unwrap();
    let revision = db.report(ACCOUNT, None).unwrap().review.revision;
    let mut wrong = screen(15);
    wrong.main.1 = 56; // +15 is not a linear +3 gain.
    assert!(db.record_screen(ACCOUNT, revision, 1, &wrong).is_err());
    wrong = screen(15);
    wrong.lines[0].1 += 5;
    assert!(db.record_screen(ACCOUNT, revision, 1, &wrong).is_err());
    send(&db, event(rune(1, 15, 30, 10, 4)));
    let result = db.report(ACCOUNT, None).unwrap();
    let e = &result.review.sessions[0].entries[0];
    assert!(e.issue.is_some());
    assert_eq!(e.after.as_ref().unwrap().decision.action, "复核");
    assert_eq!(result.items[0].decision.action, "复核");
}

#[test]
fn intermediate_main_stat_levels_wait_for_fifteen_and_can_resume_from_inventory() {
    for start in 12..=14 {
        let db = Store::open(Path::new(":memory:")).unwrap();
        db.save(profile(vec![rune(1, 9, 24, 5, 4)])).unwrap();
        send(&db, event(rune(1, start, 30, 5, 4)));
        carry(&db, 1, &[(1, 1)]).unwrap();
        for step in start + 1..=15 {
            send(&db, event(rune(1, step, 30, 5, 4)));
            let r = db.report(ACCOUNT, None).unwrap();
            let b = &r.review.sessions[0];
            assert_eq!(b.goal, Some(15));
            assert_eq!(b.open, step < 15);
            assert_eq!(b.entries[0].pending, step < 15);
            if step == 15 {
                assert!(b.entries[0].issue.is_none());
                assert_eq!(b.entries[0].after.as_ref().unwrap().decision.action, "保留");
            }
        }
    }
}

#[test]
fn waiting_applies_only_to_selected_ids_and_ends_with_the_batch() {
    let db = store(3);
    plan(&db, 2);
    send(&db, event(rune(1, 1, 6, 5, 4)));
    send(&db, event(rune(3, 1, 6, 5, 4)));
    let r = db.report(ACCOUNT, None).unwrap();
    let b = &r.review.sessions[0];
    assert!(b.unexpected && b.open);
    assert!(b.entries[0].pending && b.entries[0].issue.is_none());
    assert!(b.entries[1].pending && b.entries[1].issue.is_none());
    assert!(!b.entries[2].pending && b.entries[2].issue.is_some());
    db.stop_review(ACCOUNT, b.number).unwrap();
    let r = db.report(ACCOUNT, None).unwrap();
    assert!(r.review.sessions[0]
        .entries
        .iter()
        .all(|e| !e.pending && e.issue.is_some()));
}

#[test]
fn final_stage_main_stats_are_verified_without_a_fifth_roll() {
    for (code, slot, prior, final_value) in [
        (1, 5, 1800, 2448),
        (2, 2, 47, 63),
        (3, 1, 118, 160),
        (5, 3, 118, 160),
        (4, 6, 47, 63),
        (6, 6, 47, 63),
        (8, 2, 31, 42),
        (9, 4, 43, 58),
        (10, 4, 59, 80),
        (11, 6, 48, 64),
        (12, 6, 48, 64),
    ] {
        let db = Store::open(Path::new(":memory:")).unwrap();
        let mut v = rune(1, 12, 30, 5, 4);
        v["prefix_eff"] = json!([0, 0]);
        // Use four max rolls in a different stat from each tested main.
        v["sec_eff"] = if code == 8 {
            json!([[2, 40, 0, 0], [9, 5, 0, 0], [6, 6, 0, 0], [10, 5, 0, 0]])
        } else {
            let mut subs = vec![json!([8, 30, 0, 0])];
            for sub in [2, 9, 10, 11] {
                if sub != code && subs.len() < 4 {
                    subs.push(json!([sub, 5, 0, 0]));
                }
            }
            json!(subs)
        };
        v["pri_eff"] = json!([code, prior]);
        v["slot_no"] = json!(slot);
        db.save(profile(vec![v.clone()])).unwrap();
        let rev = db.report(ACCOUNT, None).unwrap().review.revision;
        db.plan_review(
            ACCOUNT,
            rev,
            15,
            &[Pick {
                id: "符文-1".into(),
                position: 1,
            }],
        )
        .unwrap();
        v["pri_eff"] = json!([code, final_value]);
        v["upgrade_curr"] = json!(15);
        db.save(profile(vec![v])).unwrap();
        let r = db.report(ACCOUNT, None).unwrap();
        assert!(!r.review.sessions[0].open);
        assert!(r.review.sessions[0].entries[0].issue.is_none());
        assert_eq!(r.items[0].decision.action, "保留");
        assert_eq!(r.items[0].decision.rolls.as_ref().unwrap().hits, 4);
    }
}

#[test]
fn batch_ocr_is_read_only_and_never_matches_a_duplicate() {
    use autosw::screen::vision::{Frame, Page, Word, H, W};
    let mut frame = Frame {
        rgb: vec![0; W * H * 3],
        words: [
            (765, 68, "选择强化"),
            (1305, 920, "取消"),
            (389, 302, "＋3 强韧的 暴走符文（6）"),
            (308, 383, "攻击力+20%"),
            (306, 430, "效果抵抗+4%"),
            (190, 510, "攻击速度+12(▲6)"),
            (171, 555, "体力+5%"),
            (180, 600, "暴击率+4%"),
            (174, 645, "防御力+6%"),
        ]
        .into_iter()
        .map(|(x, y, text)| Word {
            x,
            y,
            text: text.into(),
        })
        .collect(),
    };
    assert_eq!(frame.page(), Page::Unknown);
    let read = frame.batch_reading().unwrap();
    assert_eq!(read.title, "暴走符文(6)");
    assert_eq!(read.lines, vec![(2, 5), (6, 6), (8, 12), (9, 4), (11, 4)]);
    let db = store(1);
    plan(&db, 1);
    let rev = db.report(ACCOUNT, None).unwrap().review.revision;
    let preview = db.identify_review(ACCOUNT, rev, &read).unwrap();
    assert!(preview.provisional);
    assert_eq!(preview.row.gear.level, 3);
    assert_eq!(preview.row.decision.rolls.unwrap().maxed, [1, 1]);
    let report = db.report(ACCOUNT, None).unwrap();
    assert_eq!(report.review.revision, rev);
    assert_eq!(report.items[0].gear.level, 0);
    assert!(report.review.sessions[0].entries[0].after.is_none());
    send(&db, event(rune(1, 3, 12, 5, 4)));
    assert!(db.identify_review(ACCOUNT, rev, &read).is_err());
    assert!(
        !db.identify_review(ACCOUNT, rev + 1, &read)
            .unwrap()
            .provisional
    );

    let db = store(2);
    plan(&db, 1);
    let rev = db.report(ACCOUNT, None).unwrap().review.revision;
    assert!(db.identify_review(ACCOUNT, rev, &read).is_err());
    frame.words[5].text = "攻击速度+12garbage".into();
    assert!(frame.batch_reading().is_none());
    frame.words[5].text = "防御力+6%".into();
    assert!(frame.batch_reading().is_none());
    frame.words[5].text = "攻击速度+12".into();
    frame.words[1].text = "??".into();
    assert!(frame.batch_reading().is_none());
}

#[test]
fn plugin_live_folder_can_be_created_after_watch() {
    use autosw::watcher::watch;
    use std::{fs, sync::mpsc, time::Duration};
    let root = std::env::temp_dir().join(format!(
        "autosw-live-{}-{}",
        std::process::id(),
        millis(SystemTime::now())
    ));
    let live = root.join("live");
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("plugins")).unwrap();
    let (tx, rx) = mpsc::channel();
    let observer = watch(&root, move |p| {
        let _ = tx.send(p);
    })
    .unwrap();
    fs::create_dir(&live).unwrap();
    fs::write(root.join("plugins/ignored.json"), b"{}").unwrap();
    let p = live.join("test.json");
    fs::write(&p, b"{").unwrap();
    std::thread::sleep(Duration::from_millis(125));
    fs::write(
        &p,
        serde_json::to_vec(&event(rune(1, 3, 12, 5, 4))).unwrap(),
    )
    .unwrap();
    let received = rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    assert_eq!(received, p);
    let db = Store::open(Path::new(":memory:")).unwrap();
    let before = root.join("before.json");
    fs::write(&before, include_bytes!("../../examples/batch-before.json")).unwrap();
    let (account, _) = db.import(&before).unwrap();
    let file = live.join("results.json");
    fs::write(&file, include_bytes!("../../examples/batch-result.json")).unwrap();
    let mut loaded = false;
    for _ in 0..4 {
        let next = rx.recv_timeout(Duration::from_secs(8)).unwrap().unwrap();
        if next == file {
            assert!(db.import(&next).unwrap().1);
            loaded = true;
            break;
        }
        assert!(next == before || next == p);
    }
    assert!(loaded);
    assert_eq!(db.report(&account, None).unwrap().review.live, 10);
    drop(observer);
    // The monitor closes native handles asynchronously.
    std::thread::sleep(Duration::from_millis(250));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn speed_is_weighted_but_other_stats_can_pass_the_combined_rules() {
    let mut c = Config::default();
    c.cutoffs = vec![
        Cutoff {
            stat: 8,
            raw: true,
            minima: [0., 12., 16., 18.],
            ..Default::default()
        },
        Cutoff {
            stat: -1,
            minima: [0., 1., 2., 2.],
            ..Default::default()
        },
        Cutoff {
            stat: -2,
            minima: [0., 2., 2., 3.],
            ..Default::default()
        },
    ];
    let g = gear(rune(1, 12, 6, 40, 4));
    assert_eq!(c.evaluate(&g).action, "强化");
    c.first_cutoff_only = true;
    assert_eq!(c.evaluate(&g).action, "出售");
    c.first_cutoff_only = false;
    let g = gear(rune(1, 9, 10, 10, 8));
    assert_eq!(c.evaluate(&g).action, "出售");
    let mut g = gear(rune(1, 9, 14, 10, 4));
    c.first_cutoff_only = true;
    g.subs[0].grind = 3.;
    assert_eq!(c.evaluate(&g).action, "出售");
    c.cutoffs[0].raw = false;
    assert_eq!(c.evaluate(&g).action, "出售"); // High speed uses raw values only.
    c.high_standard.enabled = false;
    assert_eq!(c.evaluate(&g).action, "强化");
}

#[test]
fn native_single_events_do_not_shift_the_following_plugin_batch() {
    for count in [1, 3] {
        let db = store(3);
        let entries: Vec<_> = (1..=3).map(|i| rune(i, 3, 12, 5, 4)).collect();
        for value in entries.iter().take(count) {
            assert!(send(&db, event(value.clone())))
        }
        let batch = json!({"wizard_id":ACCOUNT,"action":"upgrade_runes","rune_id_list":[2,1,3],"runes":entries});
        assert!(send(&db, batch.clone()));
        assert!(!send(&db, batch));
        let r = db.report(ACCOUNT, None).unwrap();
        let b = &r.review.sessions[0];
        assert_eq!(b.entries.len(), 3);
        assert_eq!(b.entries[0].id, "符文-2");
        assert!(b
            .entries
            .iter()
            .all(|e| e.before.is_some() && e.issue.is_none()));
        assert_eq!(
            b.entries[0]
                .after
                .as_ref()
                .unwrap()
                .decision
                .rolls
                .as_ref()
                .unwrap()
                .maxed,
            [1, 1]
        );
        assert!(db.save(profile(vec![rune(1, 0, 6, 5, 4)])).is_err());
        assert_eq!(db.report(ACCOUNT, None).unwrap().items.len(), 3);
    }
}

#[test]
fn a_previous_batch_of_the_same_ids_does_not_hide_the_final_batch() {
    let db = store(3);
    let batch = |level| {
        let runes: Vec<_> = (1..=3).map(|id| rune(id, level, 30, 5, 4)).collect();
        json!({"wizard_id":ACCOUNT, "action":"upgrade_runes","rune_id_list":[3,1,2],"runes":runes})
    };
    assert!(send(&db, batch(12)));
    for id in 1..=3 {
        assert!(send(&db, event(rune(id, 15, 30, 5, 4))));
    }
    assert!(send(&db, batch(15)));
    assert!(!send(&db, batch(15)));
    let r = db.report(ACCOUNT, None).unwrap();
    let b = &r.review.sessions[0];
    assert_eq!(b.entries.len(), 3);
    assert_eq!(b.entries[0].id, "符文-3");
    for e in &b.entries {
        assert_eq!(e.before.as_ref().unwrap().gear.level, 12);
        assert_eq!(e.after.as_ref().unwrap().gear.level, 15);
        assert_eq!(e.after.as_ref().unwrap().decision.action, "保留");
    }
}

#[test]
fn complete_thirty_cell_batch_after_burst_or_restart() {
    let db = store(30);
    let mut runes = vec![];
    for i in (1..=30).rev() {
        let r = rune(i, 3, 12, 5, 4);
        assert!(send(&db, event(r.clone())));
        runes.push(r);
    }
    let v = json!({"wizard_id":ACCOUNT,"action":"upgrade_runes","runes":runes});
    assert!(send(&db, v.clone()));
    assert!(!send(&db, v));
    let report = db.report(ACCOUNT, None).unwrap();
    let b = &report.review.sessions[0];
    assert_eq!(b.entries.len(), 30);
    assert!(b
        .entries
        .iter()
        .all(|e| e.before.is_some() && e.after.is_some() && e.issue.is_none()));
    assert_eq!(b.entries[0].id, "符文-30");
    assert_eq!(report.review.sessions.len(), 12);
    let db_path = std::env::temp_dir().join(format!(
        "autosw-{}-{}.sqlite",
        std::process::id(),
        millis(SystemTime::now())
    ));
    {
        let db = Store::open(&db_path).unwrap();
        db.save(profile((1..=30).map(|i| rune(i, 0, 6, 5, 4)).collect()))
            .unwrap();
        let picks = (1..=30)
            .map(|i| Pick {
                id: format!("符文-{i}"),
                position: i,
            })
            .collect::<Vec<_>>();
        let revision = db.report(ACCOUNT, None).unwrap().review.revision;
        db.plan_review(ACCOUNT, revision, 3, &picks).unwrap();
        assert!(send(&db, event(rune(7, 3, 12, 5, 4))));
    }
    let db = Store::open(&db_path).unwrap();
    let r = db.report(ACCOUNT, None).unwrap();
    assert!(r.review.sessions[0].open);
    assert!(r.review.sessions[0].entries[6].after.is_some());
    assert!(send(
        &db,
        json!({"wizard_id":ACCOUNT,"action":"upgrade_runes","runes":runes})
    ));
    let r = db.report(ACCOUNT, None).unwrap();
    assert!(!r.review.sessions[0].open);
    assert!(r.review.sessions[0]
        .entries
        .iter()
        .all(|e| e.issue.is_none()));
    drop(db);
    std::fs::remove_file(db_path).unwrap();
}

#[test]
fn no_real_roll_history_is_excluded_by_inference() {
    // Every 4-stat route, with every combination of low and high rolls.
    let initial = gear(rune(1, 0, 6, 5, 4));
    let bounds = [(4, 6), (5, 8), (4, 6), (5, 8)];
    for route in 0..256u32 {
        for pattern in 0..16u32 {
            let mut trail = vec![];
            let mut g = initial.clone();
            let mut streak = 0;
            let mut longest = 0;
            let mut prev = 4;
            let mut order = vec![];
            let mut hits = [0; 4];
            for step in 0..4 {
                let idx = ((route >> (2 * step)) & 3) as usize;
                trail.push(g.clone());
                let (lo, hi) = bounds[idx];
                g.subs[idx].base += if (pattern >> step) & 1 == 0 { lo } else { hi } as f64;
                hits[idx] += 1;
                order.push(Some(g.subs[idx].code));
                streak = if prev == idx { streak + 1 } else { 1 };
                longest = longest.max(streak);
                prev = idx;
                g.level += 3;
            }
            let exact = analyze(&g, &trail).unwrap();
            let full = pattern.count_ones() as u8;
            assert_eq!(exact.chain, [longest; 2]);
            assert_eq!(exact.maxed, [full; 2]);
            assert_eq!(exact.order, order);
            let partial = analyze(&g, &[]).unwrap();
            assert!(partial.chain[0] <= longest && partial.chain[1] >= longest);
            assert!(partial.maxed[0] <= full && partial.maxed[1] >= full);
            for (i, line) in partial.lines.iter().enumerate() {
                assert!(line.hits[0] <= hits[i] && line.hits[1] >= hits[i]);
                assert!(partial.order[i].is_none() || partial.order[i] == order[i]);
            }
        }
    }
}

#[test]
fn original_warehouse_order_survives_events_and_sparse_slot_grid() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let mut first = rune(99, 0, 6, 5, 4);
    first["slot_no"] = json!(2);
    db.save(profile(vec![
        rune(12, 0, 6, 5, 4),
        first,
        rune(2, 0, 6, 5, 4),
    ]))
    .unwrap();
    for id in [83, 23] {
        assert!(send(
            &db,
            json!({"action":"new_rune","wizard_id":ACCOUNT,"rune":rune(id,0,6,5,4)})
        ));
    }
    let r = db.report(ACCOUNT, None).unwrap();
    assert_eq!(
        r.items
            .iter()
            .map(|r| r.gear.id.as_str())
            .collect::<Vec<_>>(),
        ["符文-12", "符文-99", "符文-2", "符文-83", "符文-23"]
    );
    let pick = Pick {
        id: "符文-12".into(),
        position: 9,
    };
    assert!(db
        .plan_review(
            ACCOUNT,
            r.review.revision,
            3,
            &[Pick {
                position: 13,
                ..pick.clone()
            }]
        )
        .is_err());
    db.plan_review(ACCOUNT, r.review.revision, 3, &[pick])
        .unwrap();
    assert_eq!(
        db.report(ACCOUNT, None).unwrap().review.sessions[0].entries[0].position,
        Some(9)
    );
}

#[test]
fn planned_live_updates_can_gain_an_exact_request_order_once() {
    let db = store(5);
    plan(&db, 3);
    let entries: Vec<_> = (1..=3).map(|i| rune(i, 3, 12, 5, 4)).collect();
    for r in &entries {
        assert!(send(&db, event(r.clone())))
    }
    let prior = db.report(ACCOUNT, None).unwrap();
    let before = &prior.review.sessions[0];
    assert!(!before.open && before.submitted.is_empty());
    let plugin = json!({"wizard_id":ACCOUNT,"action":"upgrade_runes","rune_id_list":[2,3,1],"runes":entries});
    assert!(send(&db, plugin.clone()));
    assert!(!send(&db, plugin));
    let r = db.report(ACCOUNT, None).unwrap();
    let batch = &r.review.sessions[0];
    assert_eq!(before.number, batch.number);
    assert_eq!(batch.submitted, ["符文-2", "符文-3", "符文-1"]);
    for (a, b) in before.entries.iter().zip(&batch.entries) {
        assert_eq!((&a.id, a.position), (&b.id, b.position));
    }
}

#[test]
fn livesync_grind_changes_recompute_the_warehouse_without_creating_rolls_or_batches() {
    let db = store(2);
    assert!(send(&db, event(rune(1, 3, 12, 5, 4))));
    let latest = |db: &Store| db.report(ACCOUNT, None).unwrap();
    let before = latest(&db);
    let mut amplified = rune(1, 3, 12, 5, 4);
    amplified["sec_eff"][0][3] = json!(3);
    let event = json!({"wizard_id":ACCOUNT,"action":"amplify_rune","rune_id":1,"rune":amplified});
    assert!(send(&db, event.clone()));
    assert!(!send(&db, event.clone()));
    let after = latest(&db);
    assert_eq!(before.review.sessions.len(), after.review.sessions.len());
    assert_eq!(
        before.items[0].decision.rolls,
        after.items[0].decision.rolls
    );
    assert_eq!(after.items[0].gear.subs[0].grind, 3.);
    assert!(after.items[0].gear.protected.is_empty());
    assert!(after.items[0].decision.score.unwrap() > before.items[0].decision.score.unwrap());
    assert!(after.review.sessions[0].entries[0].issue.is_some());
    assert!(!send(
        &db,
        json!({"wizard_id":ACCOUNT,"action":"amplify_rune","rune_id":1,"rune":rune(1,3,12,5,4)})
    ));
    assert_eq!(latest(&db).items[0].gear.subs[0].grind, 3.);
    let mut wrong = event.clone();
    wrong["rune_id"] = json!(2);
    assert!(db.import_event(&wrong, u64::MAX).is_err());
    assert!(send(
        &db,
        json!({"wizard_id":ACCOUNT,"action":"amplify_rune","rune_id":2})
    ));
    assert_eq!(latest(&db).items[1].decision.action, "保护");
}
