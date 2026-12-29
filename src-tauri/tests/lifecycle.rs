use autosw::{
    gear::parse,
    review::{millis, Pick},
    score::{Config, Rule},
    storage::Store,
};
use serde_json::{json, Value};
use std::{path::Path, time::SystemTime};
const W: &str = "412";
fn g(id: u64, stage: i64) -> Value {
    json!({"rune_id":id,"set_id":13,"slot_no":2,"class":6,"extra":5,
        "upgrade_curr":stage*3,"pri_eff":[8,7+6*stage],"prefix_eff":[0,0],
        "sec_eff":[[2,8+8*((stage+1)/2),0,0],[6,8+8*(stage/2),0,0],[11,8,0,0],[12,8,0,0]]})
}
fn profile(r: Vec<Value>) -> autosw::gear::Profile {
    parse(json!({"wizard_info":{"wizard_id":W},"runes":r,"unit_list":[],"artifacts":[],"world_arena_rune_equip_list":[],"rune_lock_list":[]}).to_string().as_bytes()).unwrap()
}
fn init() -> (Store, u64) {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile((1..=30).map(|i| g(i, 0)).collect()))
        .unwrap();
    let t = millis(SystemTime::now());
    (db, t)
}
fn send(db: &Store, t: u64, mut event: Value) -> bool {
    event["wizard_id"] = json!(W);
    db.import_event(&event, t).unwrap().1
}
fn sell() -> Value {
    json!({"action":"sell_rune","rune_id_list":[1]})
}
fn buy() -> Value {
    json!({"action":"repurchase_rune","rid":123,"rune":g(1,1)})
}
fn batch() -> Value {
    json!({"action":"upgrade_runes","rune_id_list":(1..=30).collect::<Vec<_>>(),"runes":(1..=30).rev().map(|i|g(i,2)).collect::<Vec<_>>()})
}
fn start(db: &Store, t: u64) {
    assert!(send(
        db,
        t,
        json!({"action":"upgrade_runes","runes":(1..=30).map(|i|g(i,1)).collect::<Vec<_>>()})
    ));
    assert!(send(db, t + 10, sell()));
}
#[test]
fn listing_does_not_resurrect_and_repurchase_preserves_exact_rolls() {
    let (db, t) = init();
    start(&db, t);
    assert!(send(
        &db,
        t + 20,
        json!({"action":"rune_buyback_list","list":[{"rid":123,"price":4567,"rune":g(1,1)}]})
    ));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.items.len(), 29);
    assert_eq!(r.review.sales[0].price, Some(4567));
    assert!(r.review.sales[0].listed.is_some());
    assert!(!send(&db, t + 1, buy()));
    assert!(send(&db, t + 30, buy()));
    assert!(!send(&db, t + 30, buy()));
    assert!(!send(&db, t + 10, sell()));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.items.len(), 30);
    assert!(r.review.sessions[0].entries[0].repurchased && r.review.sessions[0].entries[0].sold);
    assert!(r.review.sales[0].guard && r.review.sales[0].listed.is_none());
    assert!(send(&db, t + 40, batch()));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.review.sessions.len(), 2);
    assert!(r.review.sessions[0]
        .entries
        .iter()
        .all(|e| !e.sold && e.issue.is_none()));
    assert!(!r.review.sales[0].guard);
    let rolls = r.items[0].decision.rolls.as_ref().unwrap();
    assert_eq!(rolls.order, [Some(2), Some(6)]);
    assert_eq!(rolls.gains, [Some(8), Some(8)]);
    assert!(send(&db, t + 50, sell()));
    assert_eq!(db.report(W, None).unwrap().review.sales[0].count, 2);
}
#[test]
fn lost_purchase_isolated_in_thirty_and_late_notification_fills_its_own_cell() {
    let (db, t) = init();
    start(&db, t);
    assert!(send(&db, t + 40, batch()));
    assert!(!send(&db, t + 41, batch()));
    let report = db.report(W, None).unwrap();
    assert_eq!(report.items.len(), 29);
    assert!(report.items.iter().all(|r| r.gear.level == 6));
    let b = &report.review.sessions[0];
    assert_eq!(b.entries.len(), 30);
    assert_eq!(b.entries[0].id, "符文-1");
    assert!(b.entries[0].issue.as_ref().unwrap().contains("回购"));
    assert_eq!(b.entries.iter().filter(|e| e.issue.is_some()).count(), 1);
    assert!(send(&db, t + 30, buy()));
    let report = db.report(W, None).unwrap();
    assert_eq!(report.items.len(), 30);
    assert!(report.items.iter().all(|r| r.gear.level == 6));
    assert_eq!(report.review.sessions.len(), 2);
    assert!(report.review.sessions[0]
        .entries
        .iter()
        .all(|e| e.issue.is_none()));
    assert_eq!(
        report.items[0].decision.rolls.as_ref().unwrap().order,
        [Some(2), Some(6)]
    );
}
#[test]
fn newer_profile_recovers_missing_purchase_and_hold_without_extra_result() {
    let (db, t) = init();
    start(&db, t);
    assert!(send(&db, t + 12, batch()));
    std::thread::sleep(std::time::Duration::from_millis(22));
    assert!(
        db.save(profile((1..=30).map(|i| g(i, 2)).collect()))
            .unwrap()
            .1
    );
    let r = db.report(W, None).unwrap();
    assert_eq!(r.review.sessions.len(), 2);
    assert!(r.review.sessions[0]
        .entries
        .iter()
        .all(|e| e.issue.is_none()));
    assert!(r.review.sales[0].restored.is_some());
    assert_eq!(
        r.items[0].decision.rolls.as_ref().unwrap().order,
        [Some(2), Some(6)]
    );
}
#[test]
fn protect_a_repurchased_sale_until_explicit_release() {
    let (db, t) = init();
    let mut cfg = Config::default();
    cfg.rules.push(Rule {
        action: "出售".into(),
        slot: 2,
        ..Rule::default()
    });
    db.report(W, Some(cfg)).unwrap();
    start(&db, t);
    assert!(send(&db, t + 20, buy()));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.items[0].decision.action, "保护");
    assert_eq!(r.review.sales[0].row.decision.action, "出售");
    db.release_buyback(W, "符文-1", r.review.revision).unwrap();
    assert_eq!(db.report(W, None).unwrap().items[0].decision.action, "出售");
}
#[test]
fn equipment_and_rta_ownership_are_separate_and_batch_eligibility_is_rechecked() {
    let (db, t) = init();
    let pick = Pick {
        id: "符文-1".into(),
        position: 1,
    };
    let plan = || {
        db.plan_review(
            W,
            db.report(W, None).unwrap().review.revision,
            3,
            std::slice::from_ref(&pick),
        )
    };
    for (index, arena) in [true, false].into_iter().enumerate() {
        assert!(send(
            &db,
            t + index as u64,
            json!({"action":"equip_rune_list","arena":arena,"mob_id":100+index,"equip_rune_id_list":[1],"unequip_rune_id_list":[]})
        ));
        assert!(plan().is_err());
    }
    assert!(send(
        &db,
        t + 10,
        json!({"action":"unequip_rune","rune_id":1})
    ));
    let r = db.report(W, None).unwrap();
    assert_eq!(r.items[0].gear.owner, None);
    assert_eq!(r.items[0].gear.arena_owner.as_deref(), Some("100"));
    assert!(plan().is_err());
    assert!(send(
        &db,
        t + 20,
        json!({"action":"equip_rune_list","arena":true,"equip_rune_id_list":[],"unequip_rune_id_list":[1]})
    ));
    assert!(!send(
        &db,
        t + 9,
        json!({"action":"equip_rune","rune_id":1,"mob_id":777})
    ));
    plan().unwrap();
}
#[test]
fn failed_or_cross_account_restore_and_mismatched_ids_never_restore_a_rune() {
    let (db, t) = init();
    start(&db, t);
    for mut event in [
        json!({"action":"repurchase_rune","rune":g(1,4)}),
        json!({"action":"repurchase_rune","rune":g(1,1)}),
    ] {
        if event["rune"]["upgrade_curr"] == 3 {
            event["rune"]["wizard_id"] = json!(111);
        }
        event["wizard_id"] = json!(W);
        assert!(db.import_event(&event, t + 40).is_err());
        assert_eq!(db.report(W, None).unwrap().items.len(), 29);
    }
    assert!(send(
        &db,
        t + 50,
        json!({"action":"rune_buyback_list","list":[{"rune":g(1,1),"rid":998}]})
    ));
    let mut purchase = buy();
    purchase["wizard_id"] = json!(W);
    assert!(db.import_event(&purchase, t + 55).is_err());
    assert!(send(
        &db,
        t + 60,
        json!({"action":"rune_buyback_list","list":[]})
    ));
    assert!(db.report(W, None).unwrap().review.sales[0].listed.is_none());
}
