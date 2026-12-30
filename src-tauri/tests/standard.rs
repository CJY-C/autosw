use autosw::{
    gear::{Gear, Profile, Stat},
    score::{Config, Cutoff, Rule},
    storage::Store,
};
use std::path::Path;

fn rune(level: i64, lines: &[(i64, i64)]) -> Gear {
    Gear {
        id: "符文-1".into(),
        kind: "符文".into(),
        group: "暴走".into(),
        slot: 6,
        stars: 6,
        quality: 5,
        level,
        ancient: false,
        main: 4,
        value: if level == 15 {
            63.
        } else {
            (11 + 3 * level) as f64
        },
        innate: None,
        subs: lines
            .iter()
            .map(|&(code, n)| Stat {
                code,
                base: n as f64,
                grind: 0.,
                converted: false,
            })
            .collect(),
        owner: None,
        arena_owner: None,
        protected: vec![],
        warnings: vec![],
    }
}
fn profile(gear: Gear) -> Profile {
    Profile {
        account: "101".into(),
        name: "测试".into(),
        items: vec![gear],
        roster: Default::default(),
    }
}

#[test]
fn normal_runes_have_no_intermediate_keep_and_no_new_potential_after_twelve() {
    for high in [false, true] {
        let mut cfg = Config::default();
        cfg.high_standard.enabled = high;
        for level in 0..=15 {
            let speed = 6 + 6 * (level.min(12) / 3);
            let g = rune(level, &[(8, speed), (2, 5), (9, 4), (6, 5)]);
            let d = cfg.evaluate(&g);
            assert_eq!(
                d.action,
                if level == 15 { "保留" } else { "强化" },
                "+{level} {:?}",
                d.reasons
            );
            assert_eq!(d.target, (level < 15).then_some(3 * (level / 3 + 1)));
            assert_eq!(d.potential.is_some(), level < 12);
            let r = d.rolls.unwrap();
            assert_eq!(r.hits, level.min(12) as u8 / 3);
            assert_eq!(r.hits + r.remaining, 4);
        }
    }
}

#[test]
fn speed_gate_counts_remaining_hits_not_new_lines_grinds_or_innates() {
    let mut cfg = Config::default();
    let g = rune(3, &[(8, 10), (2, 5), (9, 4), (6, 5)]);
    assert_eq!(cfg.evaluate(&g).action, "强化");
    let mut rare = g.clone();
    rare.subs.truncate(2);
    rare.quality = 3;
    rare.subs[0].grind = 5.;
    assert_eq!(cfg.evaluate(&rare).action, "出售");
    cfg.high_standard.speed = [5, 10, 15, 16, 16];
    assert_eq!(cfg.evaluate(&rare).action, "强化");
    rare.subs[0].base = 9.;
    assert_eq!(cfg.evaluate(&rare).action, "出售");
    let mut no_speed = rune(0, &[(1, 200), (2, 5), (11, 4), (6, 5)]);
    no_speed.innate = Some((8, 6.));
    assert_eq!(cfg.evaluate(&no_speed).action, "出售");
    cfg.metrics.get_mut(&8).unwrap().weight = 0.;
    assert_eq!(cfg.evaluate(&g).action, "出售");
}

#[test]
fn quality_and_streak_have_to_match_the_same_effective_line() {
    let mut cfg = Config::default();
    let hp = |v| rune(9, &[(2, v), (9, 6), (6, 8), (11, 4)]);
    // Both have three HP hits. A high initial DEF line cannot rescue poor HP rolls.
    assert_eq!(cfg.evaluate(&hp(28)).action, "出售");
    assert_eq!(cfg.evaluate(&hp(29)).action, "强化");
    // The same 29% with a fourth hit is only 29 / 40. It must not
    // inherit the 29 / 32 ratio of the triple.
    let below = rune(12, &[(2, 29), (11, 4), (6, 5), (1, 200)]);
    assert_eq!(cfg.evaluate(&below).action, "出售");
    cfg.high_standard.quality_pct = 100;
    assert_eq!(cfg.evaluate(&hp(29)).action, "出售");
    assert_eq!(cfg.evaluate(&hp(32)).action, "强化");
    let res = rune(12, &[(11, 40), (9, 4), (6, 5), (1, 200)]);
    assert_eq!(cfg.evaluate(&res).action, "出售");
    cfg.high_standard.effective.push(11);
    assert_eq!(cfg.evaluate(&res).action, "强化");
    cfg.high_standard.chain = 4;
    assert_eq!(cfg.evaluate(&res).action, "强化");
}

#[test]
fn unknown_triplet_order_is_not_a_sale_or_a_confirmed_streak() {
    let cfg = Config::default();
    let piece = |l, hp, cr| rune(l, &[(2, hp), (9, cr), (11, 4), (1, 200)]);
    let final_rune = piece(12, 32, 10);
    assert_eq!(cfg.evaluate(&final_rune).action, "复核");
    for (levels, action) in [
        ([(16, 4), (24, 4), (32, 4)], "强化"),
        ([(16, 4), (16, 10), (24, 10)], "出售"),
    ] {
        let db = Store::open(Path::new(":memory:")).unwrap();
        db.save(profile(piece(0, 8, 4))).unwrap();
        for (i, (hp, cr)) in levels.into_iter().enumerate() {
            db.save(profile(piece((i as i64 + 1) * 3, hp, cr))).unwrap();
        }
        db.save(profile(final_rune.clone())).unwrap();
        assert_eq!(
            db.report("101", None).unwrap().items[0].decision.action,
            action
        );
        db.save(profile(piece(15, 32, 10))).unwrap();
        let r = db.report("101", None).unwrap();
        assert_eq!(
            r.items[0].decision.action,
            if action == "强化" {
                "保留"
            } else {
                "出售"
            }
        );
    }
}

#[test]
fn no_speed_balanced_rolls_can_qualify_without_a_streak() {
    let mut cfg = Config::default();
    let mut g = rune(12, &[(2, 14), (6, 14), (9, 11), (10, 12)]);
    let d = cfg.evaluate(&g);
    assert_eq!(d.action, "强化");
    assert!(d.reasons[0].contains("多属性"));
    assert_eq!(d.rolls.unwrap().chain, [1, 1]);
    let pct = d.effective_pct.unwrap();
    assert!((88.0..89.).contains(&pct));
    cfg.high_standard.efficiency_pct = 89;
    g.subs[0].grind = 10.;
    assert_eq!(cfg.evaluate(&g).action, "出售");
    assert_eq!(cfg.evaluate(&g).effective_pct, Some(pct));
    cfg.high_standard.enabled = false;
    assert_eq!(cfg.evaluate(&g).action, "强化");
}

#[test]
fn final_cutoff_is_shared_and_custom_keep_is_an_upgrade_until_fifteen() {
    let mut cfg = Config::default();
    cfg.cutoffs.push(Cutoff {
        stat: 8,
        raw: true,
        minima: [0., 0., 0., 25.],
        ..Default::default()
    });
    for level in 12..=15 {
        let mut g = rune(level, &[(8, 24), (2, 10), (9, 4), (6, 5)]);
        assert_eq!(cfg.evaluate(&g).action, "出售");
        let mut custom = cfg.clone();
        custom.rules.push(Rule {
            main: 4,
            action: "保留".into(),
            ..Default::default()
        });
        assert_eq!(
            custom.evaluate(&g).action,
            if level == 15 { "保留" } else { "强化" }
        );
        g.protected.push("已锁定".into());
        assert_eq!(custom.evaluate(&g).action, "保护");
    }
}

#[test]
fn migration_preview_and_opt_out_keep_account_settings() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile(rune(12, &[(8, 16), (2, 13), (9, 10), (6, 6)])))
        .unwrap();
    let mut legacy = Config::default();
    legacy.tier = 4;
    legacy.metrics.get_mut(&8).unwrap().weight = 2.;
    legacy.rules.push(Rule {
        slot: 1,
        action: "保留".into(),
        ..Default::default()
    });
    legacy.cutoffs.push(Cutoff {
        stat: 8,
        minima: [0., 0., 0., 10.],
        ..Default::default()
    });
    let mut value = serde_json::to_value(legacy).unwrap();
    value.as_object_mut().unwrap().remove("high_standard");
    db.put("config:101", &value.to_string()).unwrap();
    let r = db.report("101", None).unwrap();
    assert!(r.config.high_standard.enabled);
    assert_eq!(r.config.tier, 4);
    assert_eq!(r.config.metrics[&8].weight, 2.);
    assert_eq!(r.config.rules.len(), 1);
    assert_eq!(r.config.cutoffs.len(), 1);
    assert_eq!(r.items[0].decision.action, "出售");
    let mut edit = r.config;
    edit.high_standard.efficiency_pct = 80;
    let preview = db.preview_rules("101", edit.clone()).unwrap();
    assert_eq!(preview.revision, r.review.revision);
    assert_eq!((preview.high.finish, preview.basic.finish), (1, 1));
    assert_eq!(db.get("config:101").unwrap().unwrap(), value.to_string());
    db.put("marks:101", r#"["符文-1"]"#).unwrap();
    let marked = db.preview_rules("101", edit.clone()).unwrap();
    assert_eq!((marked.high.excluded, marked.basic.excluded), (1, 1));
    db.put("marks:101", "[]").unwrap();
    edit.high_standard.enabled = false;
    db.report("101", Some(edit)).unwrap();
    let r = db.report("101", None).unwrap();
    assert!(!r.config.high_standard.enabled);
    assert_eq!(r.items[0].decision.action, "强化");
    let mut invalid = r.config;
    invalid.high_standard.enabled = true;
    invalid.high_standard.speed[1] = 1;
    assert!(db.report("101", Some(invalid.clone())).is_err());
    invalid.high_standard.speed[1] = 10;
    invalid.high_standard.effective.clear();
    assert!(db.preview_rules("101", invalid).is_err());
    assert!(!db.report("101", None).unwrap().config.high_standard.enabled);
}

#[test]
fn full_grinds_are_replacements_and_never_create_rolls() {
    let cfg = Config::default();
    let mut g = rune(15, &[(8, 18), (2, 12), (9, 10), (6, 6)]);
    let bare = cfg.evaluate(&g);
    g.subs[0].grind = 3.;
    g.subs[1].grind = 10.;
    let now = cfg.evaluate(&g);
    assert_eq!(bare.rolls, now.rolls);
    assert_eq!(bare.effective_pct, now.effective_pct);
    let b = bare.grind.unwrap();
    let n = now.grind.unwrap();
    assert_eq!(n.caps, [5, 10, 0, 10]);
    assert!((n.max_score - b.max_score).abs() < 1e-8);
    assert!((n.max_pct - b.max_pct).abs() < 1e-8);
    assert!(n.current_pct > b.current_pct);
    assert!((n.max_score - now.score.unwrap() - 2. / 5. * 1.5 - 10. / 6.5).abs() < 1e-8);
    g.subs[2].grind = 1.;
    let invalid = cfg.evaluate(&g);
    assert_eq!(invalid.action, "复核");
    assert!(invalid.grind.is_none());
    g.subs[2].grind = 0.;
    g.subs[0].grind = 6.;
    assert_eq!(cfg.evaluate(&g).action, "复核");
}

#[test]
fn ancient_speed_can_be_saved_by_theoretical_grind_but_not_by_an_innate() {
    let mut c = Config::default();
    for level in 12..=15 {
        let mut g = rune(level, &[(8, 21), (2, 12), (11, 6), (9, 5)]);
        g.subs[0].grind = 3.;
        let normal = c.evaluate(&g);
        assert_eq!(normal.action, "出售", "{:?}", normal.reasons);
        assert_eq!(normal.grind.unwrap().caps, [5, 10, 0, 0]);
        g.ancient = true;
        let old = c.evaluate(&g);
        assert_eq!(
            old.action,
            if level == 15 { "保留" } else { "强化" },
            "{:?}",
            old.reasons
        );
        let full = old.grind.unwrap();
        assert_eq!(full.caps, [6, 12, 0, 0]);
        assert!(full.required);
        c.high_standard.use_grind = false;
        assert_eq!(c.evaluate(&g).action, "出售");
        c.high_standard.use_grind = true;
        g.subs[0].grind = 6.;
        assert!(!c.evaluate(&g).grind.unwrap().required);
    }
    let mut g = rune(15, &[(1, 900), (2, 12), (11, 6), (9, 5)]);
    g.innate = Some((8, 6.));
    c.high_standard.grind_speed = 6;
    assert_eq!(c.evaluate(&g).action, "出售");
}

#[test]
fn effective_grind_route_keeps_explicit_stop_losses_and_protections() {
    let mut cfg = Config::default();
    let mut g = rune(15, &[(8, 16), (2, 13), (9, 10), (6, 6)]);
    let prior = cfg.evaluate(&g);
    assert_eq!(prior.action, "出售");
    let p = prior.grind.unwrap();
    assert!(p.max_pct > 110. && p.max_pct < 130.);
    cfg.high_standard.grind_pct = 110;
    let potential = cfg.evaluate(&g);
    assert_eq!(potential.action, "保留");
    assert!(potential.grind.unwrap().required);
    cfg.cutoffs.push(Cutoff {
        stat: 8,
        raw: true,
        minima: [0., 0., 0., 17.],
        ..Default::default()
    });
    assert_eq!(cfg.evaluate(&g).action, "出售");
    g.protected.push("已装备".into());
    let safe = cfg.evaluate(&g);
    assert_eq!(safe.action, "保护");
    assert_eq!(safe.assessment.as_deref(), Some("出售"));
    assert!(safe.target.is_none());
    g.protected.clear();
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile(g)).unwrap();
    db.put("marks:101", r#"["符文-1"]"#).unwrap();
    let r = db.report("101", None).unwrap();
    assert_eq!(r.items[0].decision.action, "保护");
    assert_eq!(r.items[0].decision.assessment.as_deref(), Some("出售"));
    db.put("marks:101", "[]").unwrap();
    assert_eq!(
        db.report("101", None).unwrap().items[0].decision.action,
        "出售"
    );
}

#[test]
fn flat_grind_limits_and_upgrade_from_v06_config() {
    let mut cfg = serde_json::to_value(Config::default()).unwrap();
    for k in ["grind_pct", "grind_speed", "use_grind"] {
        cfg["high_standard"].as_object_mut().unwrap().remove(k);
    }
    let c: Config = serde_json::from_value(cfg).unwrap();
    assert!(c.high_standard.use_grind);
    for ancient in [false, true] {
        let mut g = rune(0, &[(1, 300), (3, 15), (5, 15), (10, 6)]);
        g.ancient = ancient;
        assert_eq!(
            c.evaluate(&g).grind.unwrap().caps,
            if ancient {
                [610, 34, 34, 0]
            } else {
                [550, 30, 30, 0]
            }
        );
    }
    let mut c = c;
    c.high_standard.grind_pct = 201;
    assert!(c.validate().is_err());
    c.high_standard.grind_pct = 130;
    c.high_standard.grind_speed = 0;
    assert!(c.validate().is_err());
}
#[test]
fn converted_lines_still_have_grind_values_without_fabricating_hits() {
    let mut g = rune(15, &[(8, 21), (2, 12), (11, 6), (9, 5)]);
    g.protected.push("已转换或使用宝石".into());
    g.subs[1].converted = true;
    let d = Config::default().evaluate(&g);
    assert!(d.rolls.is_none());
    assert_eq!(d.action, "保护");
    assert_eq!(d.grind.unwrap().caps, [5, 10, 0, 0]);
}

fn tank(l: i64, h: i64, d: i64) -> Gear {
    let mut g = rune(l, &[(2, h), (6, d), (11, 8), (12, 8)]);
    g.slot = 2;
    g.main = 8;
    g.value = if l == 15 { 42. } else { (7 + 2 * l) as f64 };
    g
}
#[test]
fn split_strength_is_independent_of_hit_order_and_does_not_count_grinds() {
    let cfg = Config::default();
    for increments in [[8, 8, 8, 8], [8, 6, 7, 7], [5, 5, 5, 5]] {
        for route in [[0, 1, 0, 1], [0, 0, 1, 1], [1, 0, 0, 1], [1, 1, 0, 0]] {
            let db = Store::open(Path::new(":memory:")).unwrap();
            db.save(profile(tank(0, 8, 8))).unwrap();
            let mut subs = [8, 8];
            let mut seen = [0, 0];
            for (i, dest) in route.iter().enumerate() {
                subs[*dest] += increments[i];
                seen[*dest] += 1;
                let level = 3 * (i as i64 + 1);
                db.save(profile(tank(level, subs[0], subs[1]))).unwrap();
                let r = db.report("101", None).unwrap();
                let d = &r.items[0].decision;
                if seen[0] > 0 && seen[1] > 0 {
                    let split = d.split.as_ref().unwrap();
                    assert!(split.certain);
                    assert_eq!(split.passes, increments[0] == 8);
                    assert_eq!(
                        d.action,
                        if increments[0] == 8 {
                            "强化"
                        } else {
                            "出售"
                        }
                    );
                    if level == 12 {
                        assert_eq!(split.pattern, "2+2");
                    }
                }
            }
            let mut finish = tank(15, subs[0], subs[1]);
            finish.subs[0].grind = 10.;
            let d = cfg.evaluate(&finish);
            assert_eq!(
                d.action,
                if increments[0] == 8 {
                    "保留"
                } else {
                    "出售"
                }
            );
            assert_eq!(d.fits.len(), 6);
            assert!(
                (d.split.unwrap().strength - 100. * (subs[0] + subs[1]) as f64 / 48.).abs() < 0.001
            );
        }
    }
}
#[test]
fn tank_example_does_not_die_at_plus_six_or_lose_its_role_at_fifteen() {
    let mut c = Config::default();
    for (level, hp, def) in [
        (0, 8, 8),
        (3, 16, 8),
        (6, 16, 16),
        (9, 24, 16),
        (12, 24, 24),
        (15, 24, 24),
    ] {
        let d = c.evaluate(&tank(level, hp, def));
        assert_eq!(d.action, if level == 15 { "保留" } else { "强化" });
        let split = d.split.unwrap();
        assert!(split.passes);
        assert_eq!(split.strength, 100.);
        assert_eq!(split.role, autosw::score::Role::Support);
    }
    c.high_standard.use_split = false;
    assert_eq!(c.evaluate(&tank(6, 16, 16)).action, "出售");
    c.high_standard.use_split = true;
    c.high_standard.split_pct = 95;
    assert_eq!(c.evaluate(&tank(15, 23, 21)).action, "出售");
    c.high_standard.split_pct = 90;
    let mut ancient = tank(12, 23, 21);
    ancient.ancient = true;
    let d = c.evaluate(&ancient);
    assert!(!d.split.unwrap().passes);
    assert_eq!(d.action, "出售");
    c.metrics.get_mut(&6).unwrap().weight = 0.;
    assert_eq!(c.evaluate(&tank(15, 24, 24)).action, "出售");
}
#[test]
fn different_combinations_include_critical_damage_control_and_three_lines() {
    let mut cfg = Config::default();
    let a = cfg.evaluate(&rune(12, &[(9, 18), (10, 21), (11, 5), (1, 240)]));
    assert_eq!(a.split.unwrap().pattern, "2+2");
    assert_eq!(a.action, "强化");
    let mut control = rune(12, &[(8, 18), (12, 24), (6, 5), (11, 5)]);
    control.main = 2;
    assert!(cfg.evaluate(&control).split.unwrap().passes);
    cfg.high_standard.combo_accuracy = false;
    assert!(cfg.evaluate(&control).split.is_none());
    let three = rune(12, &[(9, 18), (10, 14), (8, 12), (1, 240)]);
    assert_eq!(cfg.evaluate(&three).split.unwrap().pattern, "2+1+1");
    cfg.cutoffs.push(Cutoff {
        stat: 8,
        raw: true,
        minima: [0., 0., 0., 22.],
        ..Default::default()
    });
    assert_eq!(cfg.evaluate(&three).action, "出售");
}

#[test]
fn single_rune_stock_matches_types_subtracts_existing_grind_and_never_assumes_purchase() {
    use autosw::rta::Craft;
    for (target, available, verdict) in [
        (27, false, "现有石不足"),
        (27, true, "现有石需出高值"),
        (25, true, "现有石最低值可达标"),
    ] {
        let mut g = rune(15, &[(8, 21), (2, 12), (11, 6), (9, 5)]);
        g.ancient = true;
        g.subs[0].grind = 3.;
        let mut p = profile(g);
        p.roster.crafts_known = true;
        let stone = Craft {
            id: "123".into(),
            group: "暴走".into(),
            code: 8,
            quality: 5,
            ancient: true,
            universal: false,
            gem: false,
            amount: 2,
            range: [4, 6],
        };
        p.roster.crafts = vec![
            Craft {
                id: "1".into(),
                ancient: false,
                universal: true,
                group: "万能".into(),
                ..stone.clone()
            },
            Craft {
                id: "2".into(),
                gem: true,
                range: [7, 11],
                ..stone.clone()
            },
            Craft {
                id: "3".into(),
                group: "迅速".into(),
                ..stone.clone()
            },
        ];
        if available {
            p.roster.crafts.push(stone)
        }
        let s = Store::open(Path::new(":memory:")).unwrap();
        s.save(p).unwrap();
        let mut cfg = Config::default();
        cfg.high_standard.grind_speed = target;
        let r = s.report("101", Some(cfg)).unwrap();
        let d = &r.items[0].decision;
        assert_eq!(d.action, "保留");
        let stock = d.grind.as_ref().unwrap().stock.as_ref().unwrap();
        assert_eq!(stock.verdict, Some(verdict));
        assert!(d.reasons.iter().any(|r| r.contains(verdict)));
        assert!(d.reasons.iter().all(|r| !r.contains("未核对")));
        if available {
            let line = stock.lines[0].as_ref().unwrap();
            assert_eq!(line.stack, "123");
            assert_eq!(line.after, [25, 27]);
            assert!((stock.scores[0] - d.score.unwrap() - 0.3).abs() < 1e-9);
            assert!((stock.scores[1] - d.score.unwrap() - 0.9).abs() < 1e-9);
        } else {
            assert!(stock.lines.iter().all(Option::is_none));
            assert_eq!(stock.scores, [d.score.unwrap(); 2]);
        }
    }
}
