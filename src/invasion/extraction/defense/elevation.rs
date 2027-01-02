//! Height regressions using the actual combat, collision and pickup paths.
use super::*;

fn run(layout: u8) -> Game {
    let mut g = Game::default();
    g.deploy_defense(0);
    let s = g.raid.sortie.as_mut().unwrap();
    s.defense.as_mut().unwrap().field = field::Field::layout(layout);
    g
}

#[test]
fn sentry_stays_on_the_deck_and_drops_an_accessible_pack() {
    let scene = campus::world();
    for layout in 0..3 {
        let mut g = run(layout);
        g.step_insertion(0., &scene, true);
        let r = &mut g.raid;
        r.player = pt(0., -125.);
        r.player_h = 0.;
        r.player_eye_h = 1.64;
        for _ in 0..24 {
            r.advance_defense(0.1, None, 80);
        }
        let s = r.sortie.as_ref().unwrap();
        let d = s.defense.as_ref().unwrap();
        let posts = d.field.snipers();
        assert!(d.runners.iter().any(|a| a.perch > 0. && a.windup > 0.));
        for p in posts {
            let i = r.mini_frogs.iter().position(|f| f.pos == p.xz()).unwrap();
            assert!((r.mini_frogs[i].origin().y - p.y).abs() < 0.1);
            // A melee hit at the same height can interrupt the lock,
            // without snapping the sentry down into the deck.
            r.player = p.xz() + Vec2::Y * 1.1;
            r.player_h = p.y;
            r.player_eye_h = p.y + 1.64;
            r.aim_cam_fwd = -Vec3::Z;
            r.equipped_firearm = None;
            r.firearm_cd = 0.;
            r.step_blade(
                0.50,
                Input {
                    fire: true,
                    ..Default::default()
                },
            );
            r.step_blade(0.40, Input::default());
            assert!(r.mini_frogs[i].hp < 60.);
            r.stagger_from_blade(i, true);
            assert!((r.mini_frogs[i].origin().y - p.y).abs() < 0.1);
            assert!(r.damage_mini_frog(i, 999.));
            let s = r.sortie.as_ref().unwrap();
            let pack = s.loot.last().unwrap().pos;
            assert!(
                s.defense
                    .as_ref()
                    .unwrap()
                    .field
                    .footprints()
                    .all(|w| w.gap(pack) > 0.65)
            );
            r.player = pack;
            r.player_h = 0.;
            r.player_eye_h = 1.64;
            r.collect_sortie();
            assert!(r.sortie.as_ref().unwrap().loot.is_empty());
        }
    }
}

#[test]
fn elevated_lock_tracks_then_freezes_in_all_three_axes() {
    for drop in [false, true] {
        let mut d = Defense::new();
        let mut actors = vec![];
        d.begin();
        d.spawn(0., &mut actors, &mut 1);
        let f = &mut actors[0];
        f.pos = pt(23., -140.);
        f.attack_cd = 0.;
        let player = f.pos + Vec2::Y * 15.;
        d.runners[0].ranged = true;
        d.runners[0].troop = Troop::Sniper;
        d.garrison_fire(0.1, &mut actors, player, 4., 5.64);
        assert!(d.threat().0);
        d.garrison_fire(1., &mut actors, player, 5., 6.64);
        assert!((d.runners[0].aim_y - 6.0332).abs() < 0.01);
        let feet = if drop { 0. } else { 5. };
        let damage = d.garrison_fire(0.55, &mut actors, player, feet, feet + 1.64);
        assert_eq!(damage > 0., !drop);
    }
}

#[test]
fn gunfire_and_knife_cut_the_same_fence_without_changing_the_campus() {
    for knife in [true, false] {
        let mut r = run(0).raid;
        let p = pt(-5., -132.5);
        let from = xyz(p - Vec2::Y * 1.3, 1.);
        let end = from + Vec3::Z * 2.;
        assert!(r.cover_hit(from, end).is_some());
        if knife {
            r.player = from.xz();
            r.player_h = 0.;
            r.player_eye_h = 1.64;
            r.aim_cam_fwd = Vec3::Z;
            r.equipped_firearm = None;
            r.firearm_cd = 0.;
            for _ in 0..25 {
                r.step_blade(
                    1. / 60.,
                    Input {
                        fire: true,
                        ..Default::default()
                    },
                );
            }
        } else {
            r.firearm_projs.push(FirearmProj {
                origin: from,
                pos: from,
                age: 0.,
                life: 0.4,
                kind: FirearmKind::SniperRifle,
                vel: Vec3::Z * 900.,
            });
            r.step_firearms(1. / 30., 80);
        }
        assert!(r.cover_hit(from, end).is_none(), "knife {knife}");
    }
}

#[test]
fn holding_jump_reaches_the_top_of_player_works() {
    let scene = Scene::default();
    let mut failed = vec![];
    for kind in [1, 2, 3, 4, 5, 6, 7, 9] {
        let mut g = run(0);
        let s = g.raid.sortie.as_mut().unwrap();
        s.landing = None;
        let center = pt(23., -130.);
        let tower = Tower::new(kind, center, 0.);
        // Climb the awning or vehicle roof, not the raised centre
        // sign on the awning or the bus stop pole beside the vehicle.
        let offset = if kind == 6 { 0.67 } else { 0. };
        let top = tower
            .solids()
            .filter(|s| (s.p.x - center.x - offset).abs() <= s.radius.x)
            .map(|s| s.top)
            .fold(0., f32::max);
        s.defense.as_mut().unwrap().towers.push(tower);
        g.p = center + pt(offset, -1.85);
        g.yaw = PI;
        g.face = PI;
        g.motion.grounded = true;
        g.nearby_solids(&scene);
        let mut high = 0_f32;
        for tick in 0..100 {
            // Release forward over the lid. Holding it at full speed can
            // overshoot a low obstacle before a normal jump lands.
            let forward = if g.p.y < center.y + 0.15 {
                Vec2::Y
            } else {
                Vec2::ZERO
            };
            g.velocity = forward * 5.2;
            g.foot_step_with_input(1. / 60., tick == 14, tick >= 14, forward);
            if g.motion.grounded {
                high = high.max(g.h);
            }
        }
        if high < top - 0.1 {
            failed.push((kind, top, high, g.p));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn ambush_uses_the_library_side_and_breaks_on_close_approach() {
    let scene = campus::world();
    for layout in 0..3 {
        let mut g = run(layout);
        g.step_insertion(0., &scene, true);
        let r = &mut g.raid;
        let d = r.sortie.as_ref().unwrap().defense.as_ref().unwrap();
        let positions: Vec<_> = d.field.panels().take(2).map(|(_, p)| p.unwrap()).collect();
        for panel in positions {
            let pos = panel + Vec2::Y * 2.55;
            let f = r.mini_frogs.iter().find(|f| f.pos == pos).unwrap();
            let id = f.id;
            assert!(
                r.cover_hit(xyz(panel - Vec2::Y * 12., 1.64), f.center())
                    .is_some()
            );
            assert!(r.sortie.as_ref().unwrap().holding_attack(id));
        }
        let pos = r
            .mini_frogs
            .iter()
            .find(|f| d.runners.iter().any(|a| a.ambush && a.id == f.id))
            .unwrap()
            .pos;
        r.player = pos + Vec2::Y * 4.;
        r.advance_defense(0.1, None, 80);
        assert!(!r.mini_frogs.iter().any(|f| f.pos == pos));
    }
}

#[test]
fn rooftop_launcher_can_fire_down_but_the_bike_cannot_snare_below() {
    let mut d = Defense::new();
    d.field = field::Field::layout(0);
    let mut actors = vec![];
    d.begin();
    d.spawn(0., &mut actors, &mut 1);
    let platform = d.field.snipers()[0];
    let p = platform.xz() + Vec2::Y * 2.;
    actors[0].pos = p + Vec2::X * 3.;
    actors[0].y = 0.;
    for kind in [1, 5] {
        let mut b = Tower::new(kind, p, 0.);
        b.lift = platform.y;
        d.towers.push(b);
    }
    d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
    assert!(d.towers[0].shot.is_some());
    assert_eq!(d.towers[1].flash, 0.);
    assert_eq!(d.runners[0].delay, 0.);
    assert_eq!(
        d.operate(TRAVEL, &mut actors, Vec2::ZERO, &mut 100.).len(),
        1
    );
}
