use super::*;

#[test]
fn layouts_preserve_the_bins_drops_quick_sites_and_through_lanes() {
    let old = Field::default();
    assert!(old.valid() && old.snipers().is_empty());
    assert!(old.solids().eq(barricades()));
    assert_eq!(old.panels().count(), 0);
    for id in 0..3 {
        let field = Field::layout(id);
        assert!(field.valid(), "layout {id}");
        assert!(field.solids().take(7).eq(barricades()));
        let open = |p, r| field.footprints().all(|s| s.gap(p) > r);
        for p in [
            pt(0., -176.),
            pt(-33., -152.),
            pt(33., -152.),
            pt(0., -136.),
            pt(-8., -118.),
            pt(9., -112.),
        ] {
            assert!(open(p, 0.71), "layout {id}, spawn {p:?}");
        }
        for lane in 0..2 {
            for (slot, kind) in [(0, 10), (1, 1)] {
                let tower = Tower::new(kind, site(slot, lane), PI);
                assert!(field.footprints().all(|s| !tower.hits_fixture(s)));
            }
            for z in -181..=-79 {
                assert!(open(pt(approach::front(lane).x, z as f32), 1.7));
            }
        }
    }
}

#[test]
fn stairs_walk_both_ways_and_the_platform_fits_a_launcher() {
    for id in 0..3 {
        let field = Field::layout(id);
        for stand in field.stands() {
            let mut game = Game::default();
            game.deploy_defense(0);
            let run = game.raid.sortie.as_mut().unwrap();
            run.landing = None;
            run.defense.as_mut().unwrap().field = field.clone();
            let flight = stand.flight();
            let start = flight.p - Vec2::Y * (flight.radius.y + 0.85);
            game.p = start;
            game.motion.grounded = true;
            game.nearby_solids(&Scene::default());
            let frames = ((stand.p.y - start.y) * 60. / 5.2).round() as usize;
            for direction in [Vec2::Y, Vec2::NEG_Y] {
                for _ in 0..frames {
                    game.velocity = direction * 5.2;
                    game.foot_step_with_input(1. / 60., false, false, direction);
                    assert!(game.motion.grounded && !game.motion.climbing());
                }
                if direction == Vec2::Y {
                    assert!(game.p.distance(stand.p) < 0.1);
                    let mut launcher = Tower::new(1, game.p, PI);
                    launcher.lift = game.h;
                    assert!(launcher.supported(&field));
                }
            }
            assert!(game.p.distance(start) < 0.1 && game.h.abs() < 0.01);
        }
    }
}

#[test]
fn timber_breaks_at_the_first_hit_and_edits_roundtrip() {
    let mut field = Field::layout(0);
    let wood = field.fences().next().unwrap().1;
    let from = xyz(wood.p - Vec2::Y, 1.);
    let to = from + Vec3::Z * 2.;
    let hit = field.ray_hit(from, to).unwrap();
    let revision = field.revision;
    assert!(!field.strike(hit + Vec3::Y, 100.));
    assert!(field.strike(hit, 30.));
    assert_eq!(field.revision, revision);
    assert!(field.strike(hit, 60.));
    assert_ne!(field.revision, revision);
    assert!(field.ray_hit(from, to).is_none());
    let platform = field.stands().next().unwrap().p;
    let original = field.panels().next().unwrap().1.unwrap();
    let other = field.panels().nth(1).unwrap().1.unwrap();
    assert!(field.move_panel(0, None));
    assert!(field.support(original).is_none());
    for bad in [
        platform,
        other,
        pt(23., -112.),
        pt(30., -152.),
        pt(0., -176.),
        Vec2::NAN,
    ] {
        assert!(!field.move_panel(0, Some(bad)));
    }
    assert!(field.move_panel(0, Some(original + Vec2::Y)));
    let json = serde_json::to_string(&field).unwrap();
    let mut restored: Field = serde_json::from_str(&json).unwrap();
    assert!(restored.valid());
    assert!(field.solids().eq(restored.solids()));
    restored.panels[0] = Some(platform.to_array());
    assert!(!restored.valid());
}

#[test]
fn rendering_has_finite_geometry_and_leaves_no_permanent_walls() {
    let mut s = Scene::default();
    for i in 0..3 {
        let field = Field::layout(i);
        field.draw(&mut s);
        field.draw_for(&mut s, true);
    }
    assert!(s.walls.is_empty());
    assert!(!s.parts.is_empty());
    assert!(
        s.parts
            .iter()
            .flat_map(|m| m.vertices.iter())
            .all(|v| v.position.is_finite() && v.normal.is_finite())
    );
}

#[test]
fn both_side_drops_and_every_perch_can_see_the_center() {
    let center = vec3(0., 1.03, -125.);
    for id in 0..3 {
        let field = Field::layout(id);
        for x in [-33., 33.] {
            let eye = vec3(x, 1.64, -152.);
            assert!(
                field.ray_hit(eye, center).is_none(),
                "layout {id}, drop {x}"
            );
        }
        for feet in field.snipers() {
            assert_eq!(field.support(feet.xz()), Some(feet.y));
            let muzzle = feet + Vec3::Y * 0.69;
            for z in [-136., -125., -115., -108.] {
                let target = vec3(0., 1.03, z);
                assert!(muzzle.distance(target) < 54.);
                assert!(
                    field.ray_hit(muzzle, target).is_none(),
                    "layout {id}, perch {feet:?} to {z}"
                );
            }
        }
    }
}

#[test]
fn flanks_round_trip_and_old_checkpoints_never_gain_obstacles() {
    let mut f = Field::layout(1);
    assert!(f.move_panel(4, None));
    let mut json = serde_json::to_value(&f).unwrap();
    let loaded: Field = serde_json::from_value(json.clone()).unwrap();
    assert!(loaded.valid() && loaded.panels().eq(f.panels()));
    json.as_object_mut().unwrap().remove("wings");
    let old: Field = serde_json::from_value(json).unwrap();
    assert!(old.valid() && old.panels().count() == 4);
    assert!(old.panels().eq(f.panels().take(4)));
}
