use autosw::{
    gear::parse,
    review::millis,
    rta::{Request, Target, Tracking},
    score::{Role, Rule},
    storage::Store,
};
use serde_json::{json, Value};
use std::{path::Path, time::SystemTime};
const W: &str = "960117";
fn fixture() -> Value {
    let mut f: Value =
        serde_json::from_slice(include_bytes!("../../examples/rta-demo.json")).unwrap();
    f["runes"].as_array_mut().unwrap().truncate(6);
    f["runes"][0]["sec_eff"] = json!([[8, 13, 0, 0], [2, 14, 0, 0], [12, 14, 0, 0], [11, 4, 0, 0]]);
    f["unit_list"].as_array_mut().unwrap().truncate(1);
    f["unit_list"][0]["runes"] = json!([]);
    f["world_arena_artifact_equip_list"] = json!([]);
    f["world_arena_rune_equip_list"] = json!([]);
    f
}
fn db(f: &Value) -> Store {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    db
}
fn track() -> Tracking {
    let mut t = Target {
        id: "601".into(),
        role: Role::Lead,
        sets: vec!["迅速".into(), "意志".into()],
        ..Default::default()
    };
    t.min[3] = 228;
    Tracking {
        request: Request {
            members: vec![t],
            ..Default::default()
        },
        excluded: vec![],
    }
}
fn apply(db: &Store, t: Option<Tracking>) {
    let rev = db.report(W, None).unwrap().review.revision;
    db.set_tracking(W, rev, t).unwrap()
}
fn send(db: &Store, mut v: Value, t: u64) {
    v["wizard_id"] = json!(W);
    assert!(db.import_event(&v, t).unwrap().1)
}
#[test]
fn following_is_opt_in_and_reversible_and_never_forces_a_sale_over_a_rule() {
    let db = db(&fixture());
    let initial = db.report(W, None).unwrap();
    let id = "符文-1001";
    assert!(initial.tracking.is_none());
    assert_eq!(initial.items[0].decision.action, "出售");
    apply(&db, Some(track()));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.tracking.as_ref().unwrap().advice.needs.len(), 6);
    assert_eq!(r.items[0].gear.id, id);
    assert_eq!(r.items[0].decision.action, "保留");
    assert!(r.items[0].decision.rta.is_some());
    assert!(db.set_tracking(W, initial.review.revision, None).is_err());
    let mut t = track();
    t.excluded.push(id.into());
    apply(&db, Some(t));
    assert_eq!(db.report(W, None).unwrap().items[0].decision.action, "出售");
    apply(&db, Some(track()));
    let mut cfg = initial.config.clone();
    cfg.rules.push(Rule {
        slot: 1,
        action: "出售".into(),
        ..Default::default()
    });
    let r = db.report(W, Some(cfg)).unwrap();
    assert_eq!(r.items[0].decision.action, "复核");
    assert!(r.items[0]
        .decision
        .reasons
        .iter()
        .any(|s| s.contains("冲突")));
    apply(&db, None);
    assert_eq!(db.report(W, None).unwrap().items[0].decision.action, "出售");
}
#[test]
fn a_missed_last_roll_releases_the_trial_in_both_inventory_and_batch() {
    let mut f = fixture();
    let mut trial = f["runes"][0].clone();
    trial["rune_id"] = json!(1501);
    trial["upgrade_curr"] = json!(9);
    trial["pri_eff"] = json!([3, 94]);
    trial["sec_eff"] = json!([[8, 11, 0, 0], [2, 18, 0, 0], [12, 4, 0, 0], [11, 4, 0, 0]]);
    f["runes"].as_array_mut().unwrap().push(trial.clone());
    let db = db(&f);
    apply(&db, Some(track()));
    let before = db.report(W, None).unwrap();
    let d = &before
        .items
        .iter()
        .find(|r| r.gear.id == "符文-1501")
        .unwrap()
        .decision;
    assert!(d.rta.as_ref().unwrap().trial);
    assert_eq!(d.target, Some(12));
    assert_eq!(d.rta.as_ref().unwrap().mana, 220000);
    trial["upgrade_curr"] = json!(12);
    trial["pri_eff"] = json!([3, 118]);
    trial["sec_eff"][2][1] = json!(8);
    send(
        &db,
        json!({"action":"upgrade_runes","runes":[trial]}),
        millis(SystemTime::now()) + 1,
    );
    let r = db.report(W, None).unwrap();
    let d = &r
        .items
        .iter()
        .find(|r| r.gear.id == "符文-1501")
        .unwrap()
        .decision;
    assert!(d.rta.is_none());
    assert_eq!(d.action, "出售");
    let after = &r.review.sessions[0].entries[0]
        .after
        .as_ref()
        .unwrap()
        .decision;
    assert_eq!(after.action, "出售");
    assert!(after.rta.is_none());
}
#[test]
fn sale_offer_is_recomputed_only_when_listed_affordable_and_uncontested() {
    let f = fixture();
    let db = db(&f);
    let now = millis(SystemTime::now()) + 1;
    apply(&db, Some(track()));
    send(
        &db,
        json!({"action":"sell_rune","rune_id_list":[1001]}),
        now,
    );
    let r = db.report(W, None).unwrap();
    assert!(r.tracking.unwrap().advice.purchases.is_empty());
    assert!(r.review.sales[0].advice.contains("RTA"));
    let mut list = json!({"action":"rune_buyback_list","list":[{"rid":9001,"price":30000,"rune":f["runes"][0]}]});
    send(&db, list.clone(), now + 1);
    let r = db.report(W, None).unwrap();
    let a = r.tracking.unwrap().advice;
    assert_eq!(a.buy_cost, 30000);
    assert_eq!(a.purchases.len(), 1);
    assert_eq!(a.buy_complete, 1);
    assert_eq!(r.items.len(), 7); // five runes and two equipped artifacts
    let mut t = track();
    t.request.budget = Some(29999);
    apply(&db, Some(t));
    let a = db.report(W, None).unwrap().tracking.unwrap().advice;
    assert!(a.purchases.is_empty());
    assert_eq!(a.over_budget, 1);
    apply(&db, Some(track()));
    list["list"][0]["rune"]["sec_eff"][0][1] = json!(30);
    send(&db, list, now + 2);
    let r = db.report(W, None).unwrap();
    assert!(r.review.sales[0].conflict.is_some());
    assert!(r.review.sales[0].listed.is_none());
    assert!(r.tracking.unwrap().advice.purchases.is_empty());
    send(
        &db,
        json!({"action":"repurchase_rune","rid":9001,"rune":f["runes"][0]}),
        now + 3,
    );
    let r = db.report(W, None).unwrap();
    assert!(r.tracking.unwrap().advice.purchases.is_empty());
    assert_eq!(
        r.items
            .iter()
            .find(|r| r.gear.id == "符文-1001")
            .unwrap()
            .decision
            .action,
        "保留"
    );
}

#[test]
fn grind_suggestions_subtract_the_current_grind_and_reserve_the_only_stack() {
    let mut f = fixture();
    f["rune_craft_item_list"] =
        json!([{"craft_type":2,"craft_type_id":30805,"craft_item_id":828,"amount":1}]);
    for g in f["runes"].as_array_mut().unwrap() {
        if g["set_id"] == 3 && g["sec_eff"][0][0] == 8 {
            g["sec_eff"][0][3] = json!(3)
        }
    }
    let db = db(&f);
    let mut t = track();
    t.request.members[0].min[3] = 242;
    apply(&db, Some(t));
    let r = db.report(W, None).unwrap();
    let work = &r.tracking.unwrap().advice.work;
    assert_eq!(work.len(), 1);
    let job = &work[0];
    assert_eq!(job.stack, "828");
    assert_eq!(job.from, 8);
    assert!(!job.optional);
    assert_eq!(job.after, [job.before + 1, job.before + 2]);
    assert_eq!([job.low[3], job.high[3]], [234, 235]);
    assert_eq!(r.roster.info.crafts[0].amount, 1);
}
#[test]
fn a_gem_cannot_change_other_lines_or_overwrite_a_main_or_innate() {
    let mut f = fixture();
    f["rune_craft_item_list"] =
        json!([{"craft_type":1,"craft_type_id":30805,"craft_item_id":8,"amount":2}]);
    for g in f["runes"].as_array_mut().unwrap() {
        if g["set_id"] == 3 && g["slot_no"] != 2 {
            g["sec_eff"][0] = json!([9, 5, 0, 0]);
            g["sec_eff"][3][1] = json!(8);
            g["sec_eff"][3][2] = json!(1);
            if g["slot_no"] != 1 {
                g["prefix_eff"] = json!([8, 5])
            }
        }
    }
    let s = db(&f);
    let mut t = track();
    t.request.members[0].min[3] = 246;
    apply(&s, Some(t));
    let r = s.report(W, None).unwrap();
    let actions = r.tracking.unwrap().advice.work;
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].id, "符文-1001");
    assert_eq!(actions[0].from, 11);
    assert_eq!(actions[0].after, [7, 10]);
}
#[test]
fn allocated_materials_are_shared_across_units_and_recomputed_after_live_changes() {
    let mut f: Value =
        serde_json::from_slice(include_bytes!("../../examples/rta-demo.json")).unwrap();
    f["rune_craft_item_list"] =
        json!([{"craft_type":4,"craft_type_id":990805,"craft_item_id":88,"amount":1}]);
    let s = db(&f);
    let mut t = track();
    t.request.members[0].min[3] = 350;
    let mut next = t.request.members[0].clone();
    next.id = "602".into();
    next.sets = vec!["绝望".into(), "意志".into()];
    t.request.members.push(next);
    apply(&s, Some(t));
    let r = s.report(W, None).unwrap();
    let actions = r.tracking.unwrap().advice.work;
    assert_eq!(actions.len(), 1);
    let mut rune = f["runes"][0].clone();
    rune["sec_eff"][0][3] = json!(4);
    send(
        &s,
        json!({"action":"amplify_rune","craft_id":88,"rune":rune}),
        millis(SystemTime::now()) + 1,
    );
    let r = s.report(W, None).unwrap();
    assert!(r.tracking.unwrap().advice.work.is_empty());
    assert!(r.roster.info.crafts.is_empty());
}
#[test]
fn multiple_paid_repurchases_are_rechecked_as_one_budget() {
    let f = fixture();
    let db = db(&f);
    let mut t = track();
    t.request.budget = Some(250);
    apply(&db, Some(t.clone()));
    let now = millis(SystemTime::now()) + 1;
    send(
        &db,
        json!({"action":"sell_rune","rune_id_list":[1001,1002]}),
        now,
    );
    let a = json!({"rid":91,"price":100,"rune":f["runes"][0]});
    let b = json!({"rid":92,"price":151,"rune":f["runes"][1]});
    send(
        &db,
        json!({"action":"rune_buyback_list","list":[a,b]}),
        now + 1,
    );
    let r = db.report(W, None).unwrap();
    assert!(r.tracking.unwrap().advice.purchases.is_empty());
    t.request.budget = Some(251);
    apply(&db, Some(t));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.tracking.unwrap().advice.buy_cost, 251);
    send(
        &db,
        json!({"action":"rune_buyback_list","list":[]}),
        now + 2,
    );
    assert!(db
        .report(W, None)
        .unwrap()
        .tracking
        .unwrap()
        .advice
        .purchases
        .is_empty());
}

#[test]
fn incomplete_roster_or_missing_slot_pauses_sale_of_previous_set_until_restored() {
    let mut f = fixture();
    let db = db(&f);
    apply(&db, Some(track()));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.items[0].decision.action, "保留");
    let revision = r.review.revision;
    assert_eq!(revision, db.report(W, None).unwrap().review.revision);
    let units = f["unit_list"].take();
    f["unit_list"] = json!([]);
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    let r = db.report(W, None).unwrap();
    let t = r.tracking.unwrap();
    assert!(t.error.is_some());
    assert_eq!(t.deferred.len(), 6);
    assert_eq!(r.items[0].decision.action, "复核");
    f["unit_list"] = units;
    let missing = f["runes"].as_array_mut().unwrap().pop().unwrap();
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    let r = db.report(W, None).unwrap();
    let t = r.tracking.unwrap();
    assert!(t.error.is_none());
    assert_eq!(t.deferred.len(), 5);
    assert_eq!(r.items[0].decision.action, "复核");
    f["runes"].as_array_mut().unwrap().push(missing);
    db.save(parse(f.to_string().as_bytes()).unwrap()).unwrap();
    let r = db.report(W, None).unwrap();
    assert!(r.tracking.unwrap().deferred.is_empty());
    assert_eq!(r.items[0].decision.action, "保留");
}
#[test]
fn selected_twelve_and_fifteen_have_distinct_advice_and_follow_the_last_upgrade() {
    let mut f = fixture();
    f["runes"][0]["upgrade_curr"] = json!(12);
    f["runes"][0]["pri_eff"][1] = json!(118);
    let s = db(&f);
    assert_eq!(s.report(W, None).unwrap().items[0].decision.action, "出售");
    apply(&s, Some(track()));
    let r = s.report(W, None).unwrap();
    assert_eq!(r.items[0].decision.action, "强化");
    assert_eq!(r.items[0].decision.target, Some(15));
    assert_eq!(r.items[0].decision.rta.as_ref().unwrap().mana, 700000);
    send(
        &s,
        json!({"action":"upgrade_runes","runes":[fixture()["runes"][0]]}),
        millis(SystemTime::now()) + 10,
    );
    let r = s.report(W, None).unwrap();
    assert_eq!(r.items[0].decision.action, "保留");
    let after = &r.review.sessions[0].entries[0]
        .after
        .as_ref()
        .unwrap()
        .decision;
    assert_eq!(after.action, "保留");
    assert_eq!(after.rta.as_ref().unwrap().mana, 0);
    assert!(after.target.is_none());
}

#[test]
fn tracking_the_fewest_swaps_preserves_that_variant_instead_of_picking_the_fastest() {
    let f: Value = serde_json::from_slice(include_bytes!("../../examples/rta-demo.json")).unwrap();
    let s = db(&f);
    let mut t = track();
    t.request.members[0].min = [0; 8];
    t.request.variant = 2;
    let r = s.report(W, None).unwrap();
    let p = s
        .rta_snapshot(W, r.review.revision)
        .unwrap()
        .plan(t.request.clone())
        .unwrap();
    assert_ne!(p.previews[0].choices[0].ids, p.previews[0].choices[2].ids);
    let wanted = &p.previews[0].choices[2].ids;
    assert_eq!(&p.team.builds[0].as_ref().unwrap().ids, wanted);
    apply(&s, Some(t));
    let t = s.report(W, None).unwrap().tracking.unwrap();
    assert_eq!(
        t.advice.needs.iter().map(|n| &n.id).collect::<Vec<_>>(),
        wanted.iter().collect::<Vec<_>>()
    );
}
#[test]
fn impossible_rolls_or_conversion_values_do_not_displace_valid_runes() {
    let mut f = fixture();
    for (i, lines) in [
        json!([[8, 30, 0, 0], [2, 24, 0, 0], [12, 8, 0, 0], [11, 4, 0, 0]]),
        json!([[8, 29, 1, 0], [2, 8, 0, 0], [12, 8, 0, 0], [11, 4, 0, 0]]),
        json!([[8, 29, 0, 0], [2, 8, 2, 0], [12, 8, 0, 0], [11, 4, 0, 0]]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut fake = f["runes"][0].clone();
        fake["rune_id"] = json!(1200 + i);
        fake["sec_eff"] = lines;
        f["runes"].as_array_mut().unwrap().push(fake);
    }
    let s = db(&f);
    apply(&s, Some(track()));
    let r = s.report(W, None).unwrap();
    assert_eq!(r.tracking.unwrap().advice.needs[0].id, "符文-1001");
}

#[test]
fn grinds_preserve_spacing_even_when_the_leader_rolls_low_and_the_follower_high() {
    for lead_base in [100, 101] {
        let mut f = fixture();
        f["rune_craft_item_list"] =
            json!([{"craft_type":4,"craft_type_id":990805,"craft_item_id":704,"amount":2}]);
        let mut other = f["unit_list"][0].clone();
        other["unit_id"] = json!(602);
        other["spd"] = json!(99);
        other["artifacts"] = json!([]);
        f["unit_list"][0]["spd"] = json!(lead_base);
        f["unit_list"].as_array_mut().unwrap().push(other);
        let mut t = track();
        t.request.members[0].min = [0; 8];
        t.request.members.push(t.request.members[0].clone());
        t.request.members[1].id = "602".into();
        t.request.spacing = 1;
        t.request.tower = 0;
        for i in 0..6 {
            let mut r = f["runes"][i].clone();
            r["rune_id"] = json!(1011 + i);
            f["runes"].as_array_mut().unwrap().push(r);
            for n in 0..2 {
                t.request.members[n].locks[i] = Some(format!("符文-{}", 1001 + n * 10 + i));
            }
        }
        let s = db(&f);
        let rev = s.report(W, None).unwrap().review.revision;
        let p = s.rta_snapshot(W, rev).unwrap().plan(t.request).unwrap();
        let mut low = p.team.builds[0].as_ref().unwrap().panel.stats[3];
        let mut high = p.team.builds[1].as_ref().unwrap().panel.stats[3];
        assert_eq!(low - high, if lead_base == 100 { 1 } else { 3 });
        assert_eq!(p.advice.work.len(), if lead_base == 100 { 1 } else { 2 });
        for action in p.advice.work {
            if action.unit == "601" {
                low = action.low[3]
            } else {
                high = action.high[3]
            }
            assert!(low > high);
        }
    }
}
