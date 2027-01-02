use super::*;

fn raid(wave: u32) -> Raid {
    let mut game = Game::default();
    game.deploy_defense(2);
    let mut r = game.raid;
    r.mini_frogs.clear();
    r.player = pt(26., -132.);
    r.player_h = floor(r.player);
    r.player_eye_h = r.player_h + 1.64;
    let d = defense(&mut r);
    d.wave = wave - 1;
    d.launch();
    r
}

fn defense(r: &mut Raid) -> &mut Defense {
    r.sortie.as_mut().unwrap().defense.as_mut().unwrap()
}

fn fire(r: &mut Raid, from: Vec3, at: Vec3) {
    r.firearm_projs.push(FirearmProj {
        origin: from,
        pos: from,
        age: 0.,
        life: 0.4,
        kind: FirearmKind::SniperRifle,
        vel: (at - from).normalize() * 900.,
    });
    for _ in 0..13 {
        r.step_firearms(1. / 30., 80);
    }
}

#[test]
fn charge_is_vulnerable_then_hands_return_over_the_last_four_seconds() {
    let mut r = raid(10);
    for _ in 0..31 {
        r.step_roof(0.1);
    }
    let d = defense(&mut r);
    // The first cast in wave 10 is a roar.
    assert!(matches!(d.roof.pose(), RoofPose::Roar(_)));
    let eye = xyz(r.player, r.player_eye_h);
    let chest = r.lookout().unwrap().upper_point(vec3(0., 15.5, 5.2));
    fire(&mut r, eye, chest);
    let d = defense(&mut r);
    assert!(d.roof.stagger > 0. || d.roof.out > 0.);
    assert!(d.roof.cast.is_none());
    for _ in 0..6 {
        if defense(&mut r).roof.out > 0. {
            break;
        }
        fire(&mut r, eye, chest);
    }
    assert!(matches!(defense(&mut r).roof.pose(), RoofPose::Fall(_)));
    r.step_roof(1.3);
    assert!(r.lookout().is_none());
    r.step_roof(26.);
    assert!(matches!(defense(&mut r).roof.pose(), RoofPose::Peek(_)));
    assert!(r.lookout().is_some());
    r.step_roof(2.71);
    assert!(matches!(defense(&mut r).roof.pose(), RoofPose::Idle));
    assert_eq!(r.mini_frogs_defeated, 0);
}

#[test]
fn mortar_chooses_the_stack_and_interception_prevents_all_damage() {
    for intercept in [true, false] {
        let mut r = raid(5);
        let target = pt(24., -129.);
        let d = defense(&mut r);
        for p in [target, target, pt(-21., -128.)] {
            d.towers.push(Tower::new(1, p, 0.));
        }
        for _ in 0..64 {
            r.step_roof(0.1);
        }
        let (p, age) = defense(&mut r).roof.ball.unwrap();
        assert_eq!(p, target);
        if intercept {
            let eye = xyz(r.player, r.player_eye_h);
            let hit = defense(&mut r).roof.ball_pos(p, age);
            fire(&mut r, eye, hit);
            assert!(defense(&mut r).roof.ball.is_none());
        }
        for _ in 0..20 {
            r.step_roof(0.1);
        }
        let d = defense(&mut r);
        assert_eq!(d.towers[0].wear, if intercept { 0. } else { 55. });
        assert_eq!(d.towers[1].wear, d.towers[0].wear);
        assert_eq!(d.towers[2].wear, 0.);
        assert_eq!(r.in_syrup(), !intercept);
    }
}

#[test]
fn sweep_clips_to_barricades_and_hits_each_exposed_machine_once() {
    for fps in [12, 60, 144] {
        let mut r = raid(17);
        let p = r.player;
        let d = defense(&mut r);
        d.towers.push(Tower::new(1, p, 0.));
        d.towers.push(Tower::new(1, p, 0.));
        d.towers.push(Tower::new(1, pt(0., -143.), 0.));
        let beam = |q| Beam {
            target: xyz(q, 1.1),
            end: EYES,
            ..Default::default()
        };
        for (point, expected) in [(p, 26.), (pt(0., -143.), 0.)] {
            r.player = point;
            let d = defense(&mut r);
            d.reset_beam();
            d.roof.beam = Some(beam(point));
            let mut pain = 0.;
            for _ in 0..fps * 2 {
                pain += r.advance_beam(1. / fps as f32);
            }
            assert_eq!(pain, expected);
        }
        let d = defense(&mut r);
        assert_eq!(d.towers[0].wear, 40.);
        assert_eq!(d.towers[1].wear, 40.);
        assert_eq!(d.towers[2].wear, 0.);
    }
}

#[test]
fn counter_hands_off_a_single_leader_with_no_score_or_wave_skip() {
    let mut r = raid(20);
    let d = defense(&mut r);
    d.counter = true;
    d.cleared = 20;
    d.launch();
    for _ in 0..15 {
        r.advance_defense(0.1, None, 80);
    }
    assert!(r.mother_airborne() && r.finale_music());
    assert!(r.leader_rig().unwrap().1.upper_point(Vec3::ZERO).y > 25.);
    for _ in 0..17 {
        r.advance_defense(0.1, None, 80);
    }
    assert!(!r.mother_airborne());
    assert!(r.roof_shake() > 0.);
    assert!(r.lookout().is_none());
    let d = defense(&mut r);
    assert_eq!(
        d.runners.iter().filter(|a| a.troop == Troop::Boss).count(),
        1
    );
    assert_eq!(d.score(0).cleared, 20);
}

fn aimed_round(r: &mut Raid, id: usize, at: Vec3, fps: u32) {
    let mut a = crate::armory::Armory::default();
    a.borrow_gun(id);
    r.apply_kit(a.defense_bag());
    let k = WEAPONS[crate::armory::slot(id)];
    r.equipped_firearm = Some(k);
    r.player_first_person = true;
    r.aim_assist = false;
    r.player_airborne = false;
    r.speed = 0.;
    r.ads = 1.;
    r.equip_anim = 1.;
    r.aim_cam_pos = xyz(r.player, r.player_eye_h);
    r.aim_cam_fwd = (at - r.aim_cam_pos).normalize();
    r.player_pitch = -r.aim_cam_fwd.y.asin() - 0.06;
    r.player_yaw = r.aim_cam_fwd.x.atan2(r.aim_cam_fwd.z);
    assert_eq!(r.gun_id(k), Some(id));
    r.fire_firearm(k);
    if id == 12 {
        let p = r.firearm_projs.last().unwrap();
        assert!((p.vel.length() - 450.).abs() < 0.001);
        assert!((p.vel.length() * p.life - 177.1).abs() < 0.001);
    }
    for _ in 0..fps {
        r.step_firearms(1. / fps as f32, 80);
    }
    assert!(r.firearm_projs.is_empty());
}

#[test]
fn library_loadout_can_stagger_the_rooftop_from_the_steps() {
    for id in [31, 23, 24, 12] {
        for fps in [30, 120] {
            let mut r = raid(10);
            defense(&mut r).field = field::Field::layout(0);
            for _ in 0..31 {
                r.step_roof(0.1);
            }
            let at = r.lookout().unwrap().upper_point(vec3(0., 15.5, 5.2));
            aimed_round(&mut r, id, at, fps);
            let d = defense(&mut r);
            assert!(d.roof.stagger > 0. || d.roof.out > 0., "gun {id} fps {fps}");
        }
    }
}

#[test]
fn mp7_obeys_the_ground_mother_shield() {
    for distance in [40., 55.] {
        let mut r = raid(20);
        let d = defense(&mut r);
        d.field = field::Field::layout(0);
        d.counter = true;
        d.cleared = 20;
        d.launch();
        for _ in 0..32 {
            r.advance_defense(0.1, None, 80);
        }
        let (id, rig) = r.leader_rig().unwrap();
        let at = rig.upper_point(vec3(0., 15.5, 5.2));
        let f = r.mini_frogs.iter().find(|f| f.id == id).unwrap();
        let hp = f.hp;
        r.player = f.pos + pt(0., distance);
        r.player_h = floor(r.player);
        r.player_eye_h = r.player_h + 1.64;
        aimed_round(&mut r, 12, at, 60);
        let after = r.mini_frogs.iter().find(|f| f.id == id).unwrap().hp;
        assert_eq!(after < hp, distance <= 48.);
    }
}
