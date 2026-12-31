use autosw::{
    gear::parse,
    rta::{Request, Snapshot, SpeedMode, Target, Tracking},
    score::Role,
    storage::Store,
};
use serde_json::{json, Value};
use std::path::Path;

const W: &str = "960118";
fn demo() -> Value {
    serde_json::from_slice(include_bytes!("../../examples/leo-demo.json")).unwrap()
}
fn zero_piece() -> Value {
    let mut r = demo()["runes"][9].clone();
    r["rune_id"] = json!(2494);
    r["sec_eff"][3] = json!([6, 14, 0, 0]);
    r
}
fn ready() -> Value {
    let mut f = demo();
    f["runes"].as_array_mut().unwrap().push(zero_piece());
    f
}
fn db(f: &Value) -> Store {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    db
}
fn snap(f: &Value) -> Snapshot {
    let store = db(f);
    store
        .rta_snapshot(W, store.report(W, None).unwrap().review.revision)
        .unwrap()
}
fn leo(set: &str) -> Target {
    Target {
        id: "611".into(),
        role: Role::Bruiser,
        sets: vec![set.to_owned(), "封印".into()],
        ..Default::default()
    }
}
fn request() -> Request {
    Request {
        members: vec![leo("绝望")],
        ..Default::default()
    }
}

#[test]
fn zero_applies_to_every_variant_to_both_sets_and_to_old_tracking() {
    // v1.2 stored no speed policy and always used speed as the focus.
    let t:Tracking=serde_json::from_value(json!({"request":{"members":[{"id":"611","sets":["绝望","封印"],"role":"bruiser","focus":3}]}})).unwrap();
    let db = db(&demo());
    let report = db.report(W, None).unwrap();
    assert!(report.roster.members[0].leo);
    db.set_tracking(W, report.review.revision, Some(t)).unwrap();
    let tr = db.report(W, None).unwrap().tracking.unwrap();
    assert_eq!(tr.complete, 0);
    assert!(tr.advice.needs.is_empty());
    db.save(parse(ready().to_string().as_bytes()).unwrap())
        .unwrap();
    let tr = db.report(W, None).unwrap().tracking.unwrap();
    assert_eq!(tr.complete, 1);
    assert!(tr.advice.needs.iter().any(|n| n.id == "符文-2494"));
    assert!(!tr.advice.needs.iter().any(|n| n.id == "符文-2404"));
    let data = snap(&ready());
    for set in ["绝望", "暴走"] {
        let mut q = request();
        q.members[0] = leo(set);
        let p = data.plan(q).unwrap();
        assert_eq!(p.team.met, 1);
        assert_eq!(p.team.turns[0].id, "611");
        assert!(p.team.leo_team);
        assert_eq!(p.previews[0].choices.len(), 3);
        for c in &p.previews[0].choices {
            assert_eq!(c.panel.sets, [set, "封印"]);
            assert_eq!(c.panel.stats[3], 100);
            assert_eq!(c.ids[3], "符文-2494");
        }
        assert!(!p.advice.work.iter().any(|w| w.stack == "9000"));
    }
}
#[test]
fn speed_main_innate_grinds_and_converted_subs_never_leak_into_zero() {
    for (slot, key, val) in [
        (1, "pri_eff", json!([8, 42])),
        (0, "prefix_eff", json!([8, 5])),
        (
            0,
            "sec_eff",
            json!([[2, 14, 0, 0], [8, 10, 0, 5], [9, 10, 0, 0], [10, 12, 0, 0]]),
        ),
        (
            0,
            "sec_eff",
            json!([[2, 14, 0, 0], [8, 8, 1, 0], [9, 10, 0, 0], [10, 12, 0, 0]]),
        ),
    ] {
        let mut f = ready();
        f["runes"][slot][key] = val;
        let data = snap(&f);
        let p = data.plan(request()).unwrap();
        assert_eq!(p.team.complete, 0, "{key}");
        let mut q = request();
        q.members[0].speed = SpeedMode::Normal;
        assert!(
            data.plan(q).unwrap().team.builds[0]
                .as_ref()
                .unwrap()
                .panel
                .stats[3]
                > 100
        );
    }
}
#[test]
fn swift_via_wildcard_and_conflicting_user_choices_are_rejected() {
    let mut q = request();
    q.members[0].sets.clear();
    for wildcard in [false, true] {
        let mut f = ready();
        let runes = f["runes"].as_array_mut().unwrap();
        runes.retain(|r| r["set_id"] != 13 && r["rune_id"] != 2404);
        for (i, r) in runes[..4].iter_mut().enumerate() {
            r["set_id"] = json!(if i == 3 && wildcard { 25 } else { 3 });
        }
        let data = snap(&f);
        assert_eq!(data.plan(q.clone()).unwrap().team.complete, 0);
        let w = data
            .wishes(WishRequest {
                request: q.clone(),
                group: Some("暴走".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(!w.routes[0].choices.is_empty());
        assert!(w.routes[0]
            .choices
            .iter()
            .all(|x| x.missing == 1 && x.after.unwrap()[3] == 100));
        f["runes"][0]["set_id"] = json!(10);
        assert_eq!(snap(&f).plan(q.clone()).unwrap().team.met, 1);
    }
    let data = snap(&ready());
    for i in 0..3 {
        let mut q = q.clone();
        match i {
            0 => q.members[0].sets = vec!["迅速".into()],
            1 => q.members[0].main[0] = 8,
            _ => q.members[0].min[3] = 101,
        }
        assert!(data.plan(q).unwrap_err().contains("速度 +0"));
    }
    q.members[0].locks[3] = Some("符文-2404".into());
    let p = data.plan(q).unwrap();
    assert_eq!(p.team.gaps[0].kind, "pin");
    assert!(p.advice.needs.is_empty());
}
#[test]
fn ids_control_the_passive_and_only_leo_skips_own_spacing() {
    for (master, zero) in [
        (16613, true),
        (16603, true),
        (16611, false),
        (16612, false),
        (16615, false),
        (0, false),
    ] {
        let mut f = demo();
        f["unit_list"][0]["unit_master_id"] = json!(master);
        f["unit_list"][0]["unit_name"] = json!("风龙骑");
        let p = snap(&f).plan(request()).unwrap();
        assert_eq!(p.team.leo_team, zero);
        assert_eq!(p.team.complete, usize::from(!zero));
    }
    let mut f = ready();
    let mut unit = f["unit_list"][0].clone();
    unit["unit_id"] = json!(612);
    unit["unit_master_id"] = json!(16612);
    f["unit_list"].as_array_mut().unwrap().push(unit);
    let mut extra = f["runes"][8].clone();
    extra["rune_id"] = json!(2496);
    f["runes"].as_array_mut().unwrap().push(extra);
    let mut q = request();
    q.spacing = 15;
    q.members.push(leo("暴走"));
    q.members[1].id = "612".into();
    q.members[1].min[3] = 111;
    let p = snap(&f).plan(q.clone()).unwrap();
    assert_eq!(p.team.met, 2);
    assert_eq!(p.team.builds[1].as_ref().unwrap().panel.stats[3], 112);
    assert_eq!(p.team.turns[0].id, "611");
    assert_eq!(p.team.turns[1].id, "612");
    assert_eq!(p.team.turns[1].effective, 115);
    assert_eq!(p.team.turns[1].speed, 127);
    assert_eq!(p.team.spacing_loss, 0);
    assert!(p.team.gaps.is_empty());
    f["unit_list"][0]["unit_master_id"] = json!(16611);
    q.members[0].speed = SpeedMode::Zero;
    let p = snap(&f).plan(q).unwrap();
    assert!(!p.team.turns.is_empty());
    assert_eq!(p.team.spacing_loss, 27);
}

use autosw::rta::WishRequest;
fn wishes() -> WishRequest {
    WishRequest {
        request: request(),
        alternatives: vec![leo("暴走")],
        ..Default::default()
    }
}
#[test]
fn one_event_seal_can_complete_either_plan_and_never_adds_speed() {
    let data = snap(&demo());
    let p = data.clone().wishes(wishes()).unwrap();
    assert_eq!(p.routes.len(), 2);
    for (i, r) in p.routes.iter().enumerate() {
        assert_eq!(r.unit, "611");
        assert_eq!(r.alternative, if i == 0 { None } else { Some(0) });
        assert!(r.zero && r.build.is_none());
        assert!(r.choices.len() >= 3);
        for w in &r.choices {
            assert_eq!((w.group, w.slot, w.missing), ("封印", 4, 1));
            assert_eq!(w.after.unwrap()[3], 100);
            assert_eq!(w.available, 0);
            assert_eq!(w.combat, Some(115));
            assert!(w.subs.iter().all(|&(code, _)| code != 8 && code != w.main));
            assert_eq!(
                w.subs
                    .iter()
                    .map(|x| x.0)
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                4
            );
        }
    }
    let mut q = wishes();
    q.group = Some("暴走".into());
    assert!(data
        .clone()
        .wishes(q)
        .unwrap()
        .routes
        .iter()
        .all(|r| r.choices.is_empty()));
    assert_eq!(data.plan(request()).unwrap().team.complete, 0);
}
#[test]
fn event_does_not_count_unusable_pins_or_pretend_one_piece_fixes_two() {
    let mut q = wishes();
    q.request.members[0].locks[3] = Some("符文-2404".into());
    let p = snap(&demo()).wishes(q).unwrap();
    assert!(p.routes[0].choices.is_empty());
    let mut f = demo();
    f["runes"].as_array_mut().unwrap().remove(8);
    for r in snap(&f).wishes(wishes()).unwrap().routes {
        assert!(!r.choices.is_empty());
        assert!(r
            .choices
            .iter()
            .all(|w| w.missing == 2 && w.after.is_none() && w.combat.is_none() && !w.met));
    }
    let mut q = wishes();
    q.excluded.push("符文-2494".into());
    assert!(snap(&ready())
        .wishes(q)
        .unwrap()
        .routes
        .iter()
        .all(|r| r.build.is_none()));
}
#[test]
fn actual_low_level_piece_is_flagged_before_spending_a_selection() {
    let mut f = ready();
    let extra = &mut f["runes"][10];
    extra["upgrade_curr"] = json!(0);
    extra["pri_eff"] = json!([10, 11]);
    extra["sec_eff"] = json!([[2, 7, 0, 0], [4, 7, 0, 0], [9, 5, 0, 0], [6, 7, 0, 0]]);
    let mut q = wishes();
    q.request.members[0].main[1] = 10;
    let p = snap(&f).wishes(q).unwrap();
    let w = &p.routes[0].choices[0];
    assert!(w.fallback);
    assert_eq!(w.below, ["符文-2494"]);
    let flexible = snap(&f).wishes(wishes()).unwrap();
    assert!(
        flexible.routes[0].choices.len() > 1
            && flexible.routes[0].choices.iter().all(|w| w.fallback)
    );
    assert!(p.routes[0]
        .remedies
        .iter()
        .any(|x| x.kind == "试升" && x.id == "符文-2494"));
}
#[test]
fn ideal_is_separate_from_floor_and_guides_search_and_activity() {
    let mut f = ready();
    let mut extra = f["runes"][10].clone();
    extra["rune_id"] = json!(2495);
    extra["pri_eff"] = json!([9, 58]);
    extra["sec_eff"] = json!([[2, 14, 0, 0], [4, 14, 0, 0], [10, 12, 0, 0], [6, 14, 0, 0]]);
    f["runes"].as_array_mut().unwrap().push(extra);
    let s = snap(&f);
    let mut q = request();
    q.members[0].ideal[4] = 100;
    let p = s.plan(q.clone()).unwrap();
    let c = p.team.builds[0].as_ref().unwrap();
    assert_eq!(c.ids[3], "符文-2495");
    assert_eq!(c.ideal_missing[4], 0);
    q.members[0].ideal[4] = 0;
    q.members[0].ideal[5] = 300;
    let p = s.plan(q.clone()).unwrap();
    assert_eq!(p.team.met, 1);
    let c = p.team.builds[0].as_ref().unwrap();
    assert_eq!(c.ids[3], "符文-2494");
    assert!(c.ideal_missing[5] > 0);
    assert!(p.team.gaps.iter().any(|g| g.kind == "ideal"));
    let list = s
        .clone()
        .wishes(WishRequest {
            request: q.clone(),
            ..Default::default()
        })
        .unwrap();
    assert!(list.routes[0].choices.iter().any(|x| x.ideal_gain > 0.));
    q.members[0].ideal[5] = 100;
    q.members[0].min[5] = 135;
    assert!(s.plan(q).unwrap_err().contains("理想值"));
}

#[test]
fn catalog_uses_real_skill_ids_and_preserves_actual_skill_levels() {
    let db = db(&demo());
    let r = db.report(W, None).unwrap();
    let unit = &r.roster.members[0];
    let e = &r.roster.catalog[&16613];
    assert_eq!(e.unit["name"], "Leo");
    assert!(unit.unit.skills.contains(&[7808, 6]));
    let s = e.skills.iter().find(|v| v["id"] == 7808).unwrap();
    assert_eq!(s["slot"], 2);
    assert_eq!(s["hits"], 1);
    assert_eq!(s["damage"], json!([10, 10, 0, 10, 0]));
    assert_eq!(s["terms"][2][0], "ATTACK_CUR_HP_RATE");
    // The local catalog belongs to the view, not the user's saved snapshot.
    assert!(
        serde_json::to_value(parse(demo().to_string().as_bytes()).unwrap()).unwrap()["roster"]
            .get("catalog")
            .is_none()
    );
}
#[test]
fn switching_artifacts_replaces_static_bonuses_once_and_tracks_explicit_items() {
    let db = db(&ready());
    let rev = db.report(W, None).unwrap().review.revision;
    let data = db.rta_snapshot(W, rev).unwrap();
    let mut q = request();
    let p = data.plan(q.clone()).unwrap();
    let b = p.team.builds[0].as_ref().unwrap();
    assert_eq!(
        b.artifacts,
        [Some("神器-9101".into()), Some("神器-9102".into())]
    );
    assert_eq!(p.advice.needs.len(), 6);
    q.members[0].artifacts[0] = Some("神器-9103".into());
    let trial = data.plan(q.clone()).unwrap();
    let after = &trial.team.builds[0].as_ref().unwrap().panel.stats;
    assert_eq!(after[0], b.panel.stats[0] - 1500);
    assert_eq!(after[1], b.panel.stats[1] + 100);
    assert_eq!(trial.advice.needs.len(), 7);
    assert!(trial
        .advice
        .needs
        .iter()
        .any(|n| n.id == "神器-9103" && n.stage.is_none() && n.mana == 0));
    db.set_tracking(
        W,
        rev,
        Some(Tracking {
            request: q.clone(),
            excluded: vec![],
        }),
    )
    .unwrap();
    let r = db.report(W, None).unwrap();
    let art = r.items.iter().find(|x| x.gear.id == "神器-9103").unwrap();
    assert_ne!(art.decision.action, "出售");
    assert_eq!(
        r.roster.members[0].arena.artifacts,
        ["神器-9101", "神器-9102"]
    );
    for id in ["符文-1001", "神器-9102", "神器-9999"] {
        q.members[0].artifacts[0] = Some(id.into());
        assert!(data.plan(q.clone()).is_err());
    }
}
#[test]
fn no_cross_unit_artifact_reuse_or_mismatched_types() {
    let mut f = ready();
    let mut u = f["unit_list"][0].clone();
    u["unit_id"] = json!(612);
    f["unit_list"].as_array_mut().unwrap().push(u);
    let mut q = request();
    let mut b = q.members[0].clone();
    b.id = "612".into();
    b.artifacts[0] = Some("神器-9101".into());
    q.members.push(b);
    assert!(snap(&f).plan(q.clone()).unwrap_err().contains("不可用"));
    q.borrow = true;
    assert!(snap(&f).plan(q.clone()).unwrap_err().contains("重复使用"));
    q.members[1].artifacts[0] = Some("神器-9103".into());
    f["artifacts"][2]["attribute"] = json!(1);
    assert!(snap(&f).plan(q).is_err());
}

#[test]
fn adopted_artifact_remains_deferred_when_next_import_changes_the_unit_type() {
    let mut f = ready();
    let db = db(&f);
    let rev = db.report(W, None).unwrap().review.revision;
    let mut q = request();
    q.members[0].artifacts[1] = Some("神器-9104".into());
    db.set_tracking(
        W,
        rev,
        Some(Tracking {
            request: q,
            excluded: vec![],
        }),
    )
    .unwrap();
    f["unit_list"][0]["unit_style"] = json!(1);
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    let report = db.report(W, None).unwrap();
    let t = report.tracking.unwrap();
    assert!(t.error.is_some());
    assert!(t.deferred.iter().any(|x| x == "神器-9104"));
    assert_ne!(
        report
            .items
            .iter()
            .find(|x| x.gear.id == "神器-9104")
            .unwrap()
            .decision
            .action,
        "出售"
    );
}

#[test]
fn activity_uses_each_presets_artifacts_and_tower_and_does_not_mutate_inventory() {
    let mut f = demo();
    f["wizard_skill_list"] = json!([{"skill_id":14,"level":19}]);
    let data = snap(&f);
    let mut q = wishes();
    q.request.tower_auto = true;
    q.request.leader = 24;
    q.request.leader_element = 3;
    q.alternatives[0].artifacts[0] = Some("神器-9103".into());
    let w = data.clone().wishes(q.clone()).unwrap();
    assert_eq!(w.routes[0].artifacts[0].as_deref(), Some("神器-9101"));
    assert_eq!(w.routes[1].artifacts[0].as_deref(), Some("神器-9103"));
    let choice = |i: usize| w.routes[i].choices.iter().find(|x| x.main == 10).unwrap();
    for x in [choice(0), choice(1)] {
        assert_eq!(x.combat, Some(139));
        assert_eq!(x.after.unwrap()[3], 100);
    }
    assert_eq!(
        choice(1).after.unwrap()[0],
        choice(0).after.unwrap()[0] - 1500
    );
    assert_eq!(
        choice(1).after.unwrap()[1],
        choice(0).after.unwrap()[1] + 100
    );
    q.request.leader_element = 2;
    q.ancient = true;
    let new = data.wishes(q).unwrap();
    let x = new.routes[0].choices.iter().find(|x| x.main == 10).unwrap();
    assert_eq!(x.combat, Some(115));
    assert!(x.value > choice(0).value);
    assert_eq!(new.routes[0].artifacts[0], w.routes[0].artifacts[0]);
}
