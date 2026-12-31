use autosw::{
    gear::parse,
    rta::{Request, Snapshot, Target},
    score::Role,
    storage::Store,
};
use std::path::Path;
const DATA: &[u8] = include_bytes!("../../examples/rta-demo.json");
const W: &str = "960117";
fn store() -> Store {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(parse(DATA).unwrap()).unwrap();
    db
}
fn snapshot(db: &Store) -> Snapshot {
    db.rta_snapshot(W, db.report(W, None).unwrap().review.revision)
        .unwrap()
}
fn request() -> Request {
    Request {
        members: vec![Target {
            id: "601".into(),
            role: Role::Lead,
            sets: vec!["迅速".into(), "意志".into()],
            ..Default::default()
        }],
        ..Default::default()
    }
}
#[test]
fn current_and_recommendations_have_real_disjoint_slots_and_all_sets() {
    let db = store();
    let data = snapshot(&db);
    let a = data.plan(request()).unwrap();
    let r = &a.previews[0];
    assert_eq!(r.choices.len(), 3);
    assert!(r.checked > 0);
    let before = db.report(W, None).unwrap();
    let old = &before.roster.members[0].arena;
    assert_eq!(r.choices[2].changes, 0);
    assert_eq!(r.choices[2].panel.stats, old.panel.as_ref().unwrap().stats);
    assert!(r.choices[1].panel.stats[3] > 300);
    assert!(r.choices[1].panel.stats[3] >= r.choices[0].panel.stats[3]);
    for c in &r.choices {
        assert_eq!(c.panel.sets, ["迅速", "意志"]);
        assert_eq!(c.borrowed, 0);
        for (i, id) in c.ids.iter().enumerate() {
            let g = &before.items.iter().find(|x| &x.gear.id == id).unwrap().gear;
            assert_eq!(g.slot as usize, i + 1);
            assert!(g.arena_owner.as_deref().is_none_or(|v| v == "601"));
        }
    }
    let b = data.plan(request()).unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
}
#[test]
fn floors_before_focus_and_minimal_changes_are_real() {
    let data = snapshot(&store());
    let mut q = request();
    let m = &mut q.members[0];
    m.min[3] = 296;
    m.main = [8, 2, 2];
    m.locks[0] = Some("符文-1041".into());
    let p = data.plan(q.clone()).unwrap();
    for c in &p.previews[0].choices {
        assert_eq!(c.ids[0], "符文-1041");
        assert!(c.panel.stats[3] >= 296);
        assert!(c.changes > 0);
    }
    assert_eq!(p.previews[0].choices.len(), 3);
    q.members[0].min[3] = 400;
    let p = data.plan(q).unwrap();
    let best = &p.previews[0].choices[0];
    assert!(best.missing[3] > 0);
    assert_eq!(best.missing[3] + best.panel.stats[3], 400);
}
#[test]
fn borrowed_locks_and_marked_runes_are_not_silent_fallbacks() {
    let db = store();
    let mut q = request();
    q.members[0].sets.clear();
    q.members[0].locks[0] = Some("符文-1011".into());
    let data = snapshot(&db);
    assert!(data.plan(q.clone()).unwrap().previews[0].choices.is_empty());
    q.borrow = true;
    assert!(data.plan(q.clone()).unwrap().previews[0].choices[0].borrowed > 0);
    db.put(&format!("marks:{W}"), r#"["符文-1011"]"#).unwrap();
    let p = snapshot(&db).plan(q).unwrap();
    assert!(p.previews[0].choices.is_empty());
    assert!(p.previews[0].notes[0].contains("1 号"));
}
#[test]
fn projected_main_does_not_change_substats_or_save_in_inventory() {
    let db = store();
    let data = snapshot(&db);
    let mut q = request();
    q.members[0].sets[1] = "集中".into();
    for (i, k) in q.members[0].locks.iter_mut().enumerate() {
        *k = Some(format!("符文-{}", 1081 + i))
    }
    let a = data.plan(q.clone()).unwrap();
    q.finish = true;
    let b = data.plan(q).unwrap();
    let a = &a.previews[0].choices[0];
    let b = &b.previews[0].choices[0];
    assert_eq!(b.ids, a.ids);
    assert_eq!(b.upgrades, 6);
    assert_eq!(a.upgrades, 0);
    assert_eq!(b.panel.stats[3] - a.panel.stats[3], 11);
    assert_eq!(b.panel.stats[4], a.panel.stats[4]);
    assert!(
        db.report(W, None)
            .unwrap()
            .items
            .iter()
            .find(|r| r.gear.id == "符文-1082")
            .unwrap()
            .gear
            .level
            == 12
    );
}
#[test]
fn invalid_target_stale_inventory_and_illegal_wildcard_are_rejected() {
    let db = store();
    assert!(db.rta_snapshot(W, 0).is_err());
    let data = snapshot(&db);
    for sets in [vec!["迅速", "暴走"], vec!["无形"], vec!["未知"]] {
        let mut q = request();
        q.members[0].sets = sets.into_iter().map(String::from).collect();
        assert!(data.plan(q).is_err());
    }
    let mut q = request();
    q.members[0].main[1] = 8;
    assert!(data.plan(q).is_err());
}

fn contested(keep_slow: bool) -> (Snapshot, Request) {
    use serde_json::{json, Value};
    let mut f: Value = serde_json::from_slice(DATA).unwrap();
    let ids = |p: i64| [p + 1, p + 2, p + 3, p + 4, p + 5, p + 6];
    let mut two: Vec<Value> = f["runes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["rune_id"].as_i64().unwrap() <= 1016 && r["slot_no"] != 1)
        .cloned()
        .collect();
    for r in &mut two {
        r["set_id"] = json!(13)
    }
    for n in [1001, 1041] {
        if !keep_slow && n == 1001 {
            continue;
        }
        let mut rune = f["runes"]
            .as_array()
            .unwrap()
            .iter()
            .chain(f["unit_list"][1]["runes"].as_array().unwrap())
            .find(|r| r["rune_id"] == n)
            .unwrap()
            .clone();
        rune["set_id"] = json!(13);
        two.push(rune);
    }
    for u in f["unit_list"].as_array_mut().unwrap() {
        u["runes"] = json!([])
    }
    f["runes"] = json!(two);
    f["world_arena_rune_equip_list"] = json!([]);
    let s = Store::open(Path::new(":memory:")).unwrap();
    s.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    let mut q = request();
    q.members.push(q.members[0].clone());
    q.members[1].id = "602".into();
    for (i, t) in q.members.iter_mut().enumerate() {
        t.sets = vec!["暴走".into()];
        t.min[3] = [195, 215][i];
        for (k, n) in ids(1000 + i as i64 * 10).into_iter().enumerate().skip(1) {
            t.locks[k] = Some(format!("符文-{n}"));
        }
    }
    (snapshot(&s), q)
}

#[test]
fn team_sacrifices_individual_peak_for_two_passes() {
    let (data, q) = contested(true);
    let p = data.plan(q).unwrap();
    assert_eq!(p.previews[0].choices[0].ids[0], "符文-1041");
    assert_eq!(p.team.met, 2);
    assert_eq!(p.team.builds[0].as_ref().unwrap().ids[0], "符文-1001");
    assert_eq!(p.team.builds[1].as_ref().unwrap().ids[0], "符文-1041");
    assert_eq!(p.team.contests.len(), 1);
    assert_eq!(p.team.contests[0].assigned, Some(1));
    assert!(p.team.gaps.is_empty());
}

#[test]
fn ties_use_priority_and_never_reuse_a_rune_or_silently_replace_a_pin() {
    let (data, mut q) = contested(true);
    q.members[0].min[3] = 209;
    for _ in 0..2 {
        let t = data.plan(q.clone()).unwrap().team;
        assert_eq!(t.met, 1);
        assert_eq!(t.complete, 2);
        assert_eq!(t.builds[0].as_ref().unwrap().ids[0], "符文-1041");
        assert_eq!(t.builds[1].as_ref().unwrap().ids[0], "符文-1001");
        assert_eq!(t.gaps[0].member, 1);
        assert_eq!(t.gaps[0].slot, 1);
        assert_eq!(t.gaps[0].stat, Some(3));
        assert_eq!(t.gaps[0].current, 10);
        assert_eq!(t.gaps[0].need, 10 + t.gaps[0].short);
        assert_eq!(t.gaps[0].busy, 1);
        q.members.reverse();
    }
    q.members[1].locks[0] = Some("符文-1041".into());
    let p = data.plan(q.clone()).unwrap();
    assert_eq!(p.team.builds[1].as_ref().unwrap().ids[0], "符文-1041");
    q.members[0].locks[0] = Some("符文-1041".into());
    assert!(data.plan(q).unwrap_err().contains("重复固定"));
}
#[test]
fn missing_slot_and_forced_main_are_reported_without_ghost_builds() {
    let (data, q) = contested(false);
    let t = data.plan(q).unwrap().team;
    assert_eq!(t.complete, 1);
    assert_eq!(t.gaps.len(), 1);
    let g = &t.gaps[0];
    assert_eq!(g.kind, "slot");
    assert_eq!(g.slot, 1);
    assert_eq!(g.main, 3);
    assert_eq!(g.busy, 1);
}

#[test]
fn speed_rounds_once_and_boost_changes_the_opening_tick() {
    let s = snapshot(&store());
    let mut q = request();
    for (i, n) in (1001..=1006).enumerate() {
        q.members[0].locks[i] = Some(format!("符文-{n}"))
    }
    q.leader = 24;
    let p = s.plan(q).unwrap();
    let t = &p.team.turns[0];
    assert_eq!(t.speed, 103 + 42 + 50 + 66); // ceil(103×(25+15+24)%)
    assert_eq!(t.tick, 26);
    let (s, mut q) = contested(true);
    let before = s.plan(q.clone()).unwrap().team;
    assert_eq!(before.turns[0].id, "602");
    let slow_tick = before.turns[1].tick;
    q.members[1].boost = 34.5;
    let after = s.plan(q.clone()).unwrap().team;
    assert_eq!(after.turns[1].tick, after.turns[0].tick + 1);
    assert!(after.turns[1].tick < slow_tick);
    q.spacing = 10;
    assert!(s.plan(q).unwrap().team.spacing_loss > 0);
}

#[test]
fn four_way_coordination_satisfies_order_without_duplicate_ids() {
    let data = snapshot(&store());
    let mut q:Request=serde_json::from_str(r#"{"members":[{"id":"601","role":"lead","boost":30},{"id":"602","role":"control","min":[0,0,0,298,0,0,0,60]},{"id":"603","role":"defense"},{"id":"604","role":"attack"}],"leader":24,"spacing":1}"#).unwrap();
    let team = data.plan(q.clone()).unwrap().team;
    assert_eq!((team.met, team.complete, team.spacing_loss), (4, 4, 0));
    assert!(team.gaps.is_empty());
    assert_eq!(
        team.builds
            .iter()
            .flatten()
            .flat_map(|b| &b.ids)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        24
    );
    for (t, u) in team.turns.iter().zip(&q.members) {
        assert_eq!(t.id, u.id)
    }
    q.members[1].min[3] = 500;
    let team = data.plan(q).unwrap().team;
    assert!(team
        .gaps
        .iter()
        .any(|g| g.member == 1 && g.need > g.ancient_limit));
}
#[test]
fn cannot_repeat_instances_or_exceed_accepted_boost_and_tower_bounds() {
    let mut q = request();
    let data = snapshot(&store());
    q.members.push(q.members[0].clone());
    assert!(data.plan(q.clone()).is_err());
    q.members.pop();
    q.members[0].boost = 105.;
    assert!(data.plan(q.clone()).is_err());
    q.members[0].boost = 0.;
    q.tower = 40;
    assert!(data.plan(q).is_err());
}

#[test]
fn independent_opening_order_moves_only_the_spacing_constraint() {
    let (s, mut q) = contested(true);
    q.spacing = 1;
    let first = s.plan(q.clone()).unwrap().team;
    assert!(first.spacing_loss > 0);
    assert!(first
        .gaps
        .iter()
        .any(|g| g.kind == "order" && g.member == 0));
    q.order = vec!["602".into(), "601".into()];
    let second = s.plan(q.clone()).unwrap().team;
    assert_eq!(second.spacing_loss, 0);
    assert_eq!(second.met, 2);
    assert_eq!(second.builds[0].as_ref().unwrap().ids[0], "符文-1001");
    assert_eq!(second.turns[0].id, "602");
    q.order = vec!["601".into(), "601".into()];
    assert!(s.plan(q.clone()).unwrap_err().contains("出手顺序"));
    q.order = vec!["601".into()];
    assert!(s.plan(q).is_err());
}

#[test]
fn account_speed_bonus_reads_modern_and_legacy_rows_without_double_counting() {
    use serde_json::{json, Value};
    let mut f: Value = serde_json::from_slice(DATA).unwrap();
    let mut q = request();
    for (i, n) in (1001..=1006).enumerate() {
        q.members[0].locks[i] = Some(format!("符文-{n}"))
    }
    q.tower_auto = true;
    q.leader = 24;
    f["deco_list"] = json!([{"master_id":6,"level":20}]);
    for (field, expected) in [
        (None, Some(150)),
        (Some(json!({"14":{"skill_id":"14","level":"3"}})), Some(25)),
        (Some(json!([{"skill_id":14,"level":19}])), Some(145)),
        (Some(json!([{"skill_id":14,"level":21}])), None),
        (
            Some(json!([{"skill_id":14,"level":10},{"skill_id":14,"level":19}])),
            None,
        ),
        (Some(json!([{"skill_id":4,"level":20}])), None),
        (Some(json!([{"skill_id":14,"level":0}])), Some(0)),
    ] {
        if let Some(field) = field {
            f["wizard_skill_list"] = field;
        }
        let s = Store::open(Path::new(":memory:")).unwrap();
        s.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
        assert_eq!(
            s.report(W, None)
                .unwrap()
                .roster
                .info
                .speed_tower
                .map(|x| x.tenths),
            expected
        );
        let data = snapshot(&s);
        let p = data.plan(q.clone()).unwrap();
        let v = p.team.speeds[0].as_ref().unwrap();
        assert_eq!(
            (v.base, v.flat, v.swift, v.leader, v.tower_tenths),
            (103, 92, 25, 24, expected.unwrap_or(0))
        );
        assert_eq!(
            v.combat,
            195 + (103 * (490 + expected.unwrap_or(0)) + 999) / 1000
        );
        let mut custom = q.clone();
        custom.tower_auto = false;
        custom.tower = 10;
        custom.tower_half = true;
        custom.leader_element = 3;
        custom.arena = true;
        let a = data.plan(custom).unwrap().team;
        assert_eq!(a.speeds[0].as_ref().unwrap().leader, 0);
        assert_eq!(a.turns[0].speed, 232);
        assert_eq!(a.turns[0].tick, 7);
        assert!(a.turns[0].tick < p.team.turns[0].tick);
    }
}
