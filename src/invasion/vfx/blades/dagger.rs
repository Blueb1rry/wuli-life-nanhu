//! A single reverse grip from draw to recovery. Coordinates are in the
//! player's shoulder frame. The wrist rolls with the forearm, never with
//! the screen-space angle of the cut.
use super::*;
use crate::invasion::extraction::BladePose;

const SCALE: f32 = 0.95;
const LENGTH: f32 = 0.295 * SCALE;

// The model's +Y exits by the little finger. Seat its sharpened -X
// along the curled fingers (-Z of the hand), fixed even on recovery.
pub(super) fn model_rotation(hand: Quat) -> Quat {
    hand * Quat::from_rotation_z(PI) * Quat::from_rotation_y(-PI * 0.5)
}

#[derive(Clone, Copy)]
struct Grip {
    at: Vec3,
    tip_axis: Vec3,
    roll: f32,
}

impl Grip {
    fn blend(self, to: Self, t: f32) -> Self {
        Self {
            at: self.at.lerp(to.at, t),
            tip_axis: self.tip_axis.lerp(to.tip_axis, t).normalize_or(to.tip_axis),
            roll: self.roll + (to.roll - self.roll) * t,
        }
    }

    fn frame(self) -> Quat {
        // Work in camera space to avoid jitter on distant parts of campus.
        // The elbow supplies the twist around the handle. Limit wrist flex
        // instead of turning the hand upside down at the crossover.
        let mut wrist = self.at + vec3(0.032, -0.035, 0.056);
        let mut rot = Quat::IDENTITY;
        for _ in 0..3 {
            let (_, elbow) = weapon_arm(Vec3::ZERO, Quat::IDENTITY, wrist);
            let fore = (wrist - elbow).normalize();
            let along = -self.tip_axis.dot(fore);
            let side = (-self.tip_axis - fore * along).normalize_or(Vec3::X);
            let bend = along.clamp(-0.045, 0.78);
            let y = fore * bend + side * (1. - bend * bend).sqrt();
            let x = fore.cross(y).normalize();
            let z = x.cross(y);
            rot = Quat::from_mat3(&Mat3::from_cols(x, y, z)) * Quat::from_rotation_y(self.roll);
            wrist = self.at + rot * vec3(0.017, -0.033, 0.069);
        }
        rot
    }
}

pub(super) fn pose(raid: &Raid, b: &BladePose, eye: Vec3, basis: Quat, first: bool) -> WeaponPose {
    let m = b.flourish;
    let pace = (raid.speed / 6.).clamp(0., 1.);
    let run = if first { raid.run_pose() } else { 0. };
    let (s, c) = raid.stride.sin_cos();
    let swing = vec3(-0.022 * s, 0.021 * s, -0.039 * s) * run;
    let idle = vec3(
        0.011 * c * pace + raid.sway.x,
        0.006 * (2. * raid.stride).sin() * pace + raid.sway.y + 0.003 * (raid.time * 2.4).sin(),
        0.,
    );
    let turn = Quat::from_rotation_z(m.bank + run * (0.16 + 0.09 * s))
        * Quat::from_rotation_x(m.pitch)
        * Quat::from_rotation_y(m.yaw);
    let ready = Grip {
        at: vec3(0.274, -0.112, -0.419)
            + idle
            + swing
            + m.shift
            + run * vec3(-0.015, 0.017, -0.026),
        tip_axis: turn * vec3(-0.91, -0.36, -0.20).normalize(),
        // As the draw or inspection lifts the handle out of its resting
        // position, let the forearm return to its neutral twist.
        roll: 0.38 - 0.17 * smoothstep_f32(0., 0.08, m.shift.length()),
    };
    let chest = Grip {
        at: vec3(-0.202, -0.103, -0.332),
        tip_axis: vec3(0.55, 0.04, -0.81).normalize(),
        roll: 0.21,
    };
    let ramp = |lo, hi| smoothstep_f32(lo, hi, b.phase);
    let (grip, guard) = if b.phase <= 0. {
        (ready.blend(chest, b.chest), b.chest)
    } else if b.side < 0. {
        // Spend the first part of the stroke drawing the fist towards the sternum.
        // This is part of the buffered follow-up, so a single cut can
        // still recover directly from the left side.
        let tucked = Grip {
            at: vec3(-0.133, -0.099, -0.237),
            tip_axis: vec3(0.32, -0.12, -0.94).normalize(),
            roll: chest.roll,
        };
        let release = BladePose::STAB_CONTACT.1;
        let extension = BladePose::STAB_EXTENSION;
        let draw = ramp(0., 0.24);
        let drive = ramp(0.24, extension);
        // Keep the physical point on the sight through the short stop.
        // Let the elbow give a little at impact without tipping the blade.
        let xy = vec2(-0.211, -0.061);
        let thrust = Grip {
            at: xy.extend(-0.439 + 0.008 * ramp(extension, release)),
            tip_axis: (-xy / LENGTH).extend(-(1. - xy.length_squared() / LENGTH.powi(2)).sqrt()),
            roll: chest.roll,
        };
        let recoil = Grip {
            at: vec3(-0.068, -0.115, -0.387),
            tip_axis: vec3(0.12, -0.86, -0.49).normalize(),
            roll: chest.roll,
        };
        let reset = ramp(0.65, 1.);
        (
            chest
                .blend(tucked, draw)
                .blend(thrust, drive * (0.55 + 0.45 * drive))
                .blend(recoil, ramp(release, 0.795))
                .blend(ready, reset),
            1. - reset,
        )
    } else {
        let wind = Grip {
            at: vec3(0.334, -0.160, -0.399),
            tip_axis: vec3(-0.56, -0.43, -0.72).normalize(),
            roll: ready.roll,
        };
        let peak = Grip {
            // Let the knuckles carry the lift. Keep the point below the
            // fist in 3D until the elbow folds back across the chest.
            at: vec3(-0.026, 0.166, -0.439),
            tip_axis: vec3(-0.88, 0.087, 0.217).normalize(),
            roll: 0.26,
        };
        // The forearm leads out of the low wind-up. Let the point trail,
        // then catch up as the blade crosses the sight at the sound peak.
        let load = ramp(0., 0.26);
        let loaded = ready.blend(chest, b.chest).blend(wind, load);
        let lift = 0.18 * ramp(0.21, 0.53) + 0.82 * ramp(0.335, 0.581);
        let mut grip = loaded.blend(peak, lift);
        grip.tip_axis = loaded
            .tip_axis
            .lerp(peak.tip_axis, ramp(0.35, 0.586))
            .normalize();
        // Bow the hand outwards so the edge clears the sight before the guard.
        grip.at += vec3(0.047, -0.016, -0.106) * (4. * lift * (1. - lift));
        // Carry past the high point and absorb the stop with the elbow.
        let carry = ramp(0.48, 0.59) - ramp(0.59, 0.71);
        grip.at += vec3(-0.012, 0.006, 0.008) * carry;
        // Continue past the cut to chamber the reverse stab. Roll below
        // the wrist on the way in, keeping the point outside the sleeve.
        let fold = ramp(0.61, 1.);
        grip.roll += (chest.roll - grip.roll) * fold;
        grip.at =
            grip.at.lerp(chest.at, fold) + vec3(-0.026, 0.012, 0.012) * (4. * fold * (1. - fold));
        grip.tip_axis = (grip.tip_axis.lerp(chest.tip_axis, fold)
            - Vec3::Y * (3.1 * fold * (1. - fold)))
            .normalize();
        // The free hand comes up during the wind-up and clears the cut.
        let brace = load - ramp(0.26, 0.41);
        let guard = ramp(0.30, 0.49) - 0.34 * brace;
        (grip, b.chest + (1. - b.chest) * guard)
    };
    let origin = eye + basis * grip.at;
    let rot = basis * grip.frame();
    let left =
        vec3(-0.217, -0.212, -0.417) - swing + idle * 0.37 + guard * vec3(-0.10, -0.067, -0.015);
    WeaponPose {
        origin,
        rot,
        scale: SCALE,
        muzzle: origin - rot * Vec3::Y * LENGTH,
        grip_r: origin,
        grip_l: eye + basis * left,
        optic: None,
        pump_slide: 0.,
    }
}

#[cfg(test)]
#[test]
fn dagger_point_matches_the_rendered_mesh_with_every_finish() {
    let camera = Some((Vec3::ZERO, Vec3::NEG_Z, Vec3::X, Vec3::Y));
    for skin in 0..crate::wardrobe::SKINS.len() as u8 {
        let raid = Raid::fitting(0, 0, skin, None);
        let p = super::pose(&raid, true, camera);
        let mut batch = VfxBatch::new_collector(None);
        super::render(&mut batch, &raid, true, camera);
        let axis = (p.muzzle - p.origin).normalize();
        let meshes = batch.finish_collected();
        let tip = meshes
            .iter()
            .flat_map(|mesh| &mesh.vertices)
            .map(|v| v.position)
            .max_by(|a, b| a.dot(axis).total_cmp(&b.dot(axis)))
            .unwrap();
        assert!(tip.distance(p.muzzle) < 0.0001, "finish {skin}");
    }
}

#[cfg(test)]
#[test]
fn dagger_cut_gathers_low_then_accelerates_through_the_sight() {
    let raid = Raid::fitting(0, 0, 0, None);
    let mut blade = raid.blade_pose().unwrap();
    let mut sample = |phase| {
        blade.phase = phase;
        pose(&raid, &blade, Vec3::ZERO, Quat::IDENTITY, true)
    };
    let ready = sample(0.);
    let wind = sample(0.25);
    assert!(wind.grip_r.y < ready.grip_r.y - 0.035);
    assert!(wind.grip_l.y > ready.grip_l.y);
    // At the sound peak the sight meets the blade past the guard.
    let hit = sample(0.48);
    let edge = hit.muzzle - hit.origin;
    let along = -hit.origin.x / edge.x;
    assert!((0.33..0.80).contains(&along));
    assert!((hit.origin + along * edge).y.abs() < 0.015);
    // Compare equal spans before and around contact in the camera plane.
    let mut point = |phase| {
        let tip = sample(phase).muzzle;
        tip.xy() / -tip.z
    };
    let start = point(0.30);
    let entry = point(0.42);
    let exit = point(0.54);
    assert!(entry.y < 0. && exit.y > 0. && exit.x < entry.x);
    assert!(entry.distance(exit) > 2. * start.distance(entry));
}

#[cfg(test)]
#[test]
fn dagger_cut_leads_with_the_sharpened_edge_through_the_rise() {
    let raid = Raid::fitting(0, 0, 0, None);
    let mut blade = raid.blade_pose().unwrap();
    let mut sample = |phase| {
        blade.phase = phase;
        let p = pose(&raid, &blade, Vec3::ZERO, Quat::IDENTITY, true);
        let q = model_rotation(p.rot);
        // At 180 mm the factory bevel is on -X, with teeth across on +X.
        let middle = p.origin + q * Vec3::Y * (0.180 * p.scale);
        (middle, q * Vec3::NEG_X, p.muzzle - p.origin)
    };
    let project = |p: Vec3| p.xy() / -p.z;
    for tick in 37..=58 {
        let t = tick as f32 / 100.;
        let (middle, edge, axis) = sample(t);
        let before = sample(t - 0.005).0;
        let after = sample(t + 0.005).0;
        assert!(axis.y < 0., "tip above the fist at {t}");
        assert!(edge.dot(after - before) > 0., "spine leads at {t}");
        let bevel = project(middle + edge * 0.025);
        let spine = project(middle - edge * 0.020);
        let travel = project(after) - project(before);
        assert!(
            bevel.y > spine.y && (bevel - spine).dot(travel) > 0.,
            "flipped at {t}"
        );
    }
}

#[cfg(test)]
#[test]
fn reverse_cut_rises_left_then_the_tip_reaches_the_sight() {
    let r = Raid::fitting(0, 0, 0, None);
    let mut b = r.blade_pose().unwrap();
    let mut last: Option<Quat> = None;
    let cam = hands::Frame {
        x: Vec3::X,
        y: Vec3::Y,
        z: Vec3::Z,
    };
    for stab in [false, true] {
        b.side = if stab { -1. } else { 1. };
        b.chest = if stab { 1. } else { 0. };
        for tick in 0..=120 {
            b.phase = tick as f32 / 120.;
            let p = pose(&r, &b, Vec3::ZERO, Quat::IDENTITY, true);
            let hand = hands::Hand::new(&p, p.grip_r, p.grip_r, true, cam, Some(&b));
            let (_, elbow) = weapon_arm(Vec3::ZERO, Quat::IDENTITY, hand.wrist);
            let fore = (hand.wrist - elbow).normalize();
            assert!(
                hand.axis().dot(fore) > 33_f32.to_radians().cos(),
                "{stab} {tick}"
            );
            assert!((p.muzzle - p.origin).dot(p.rot * Vec3::Y) < -0.27);
            assert!(p.muzzle.z < -0.13);
            if let Some(q) = last {
                let change = q.angle_between(p.rot).to_degrees();
                assert!(change < 22., "jump {change} at {stab} {tick}");
            }
            last = Some(p.rot);
            match (stab, tick) {
                (false, 26) => assert!(p.muzzle.x > 0.08 && p.muzzle.y < -0.12),
                (false, 74) => {
                    // Bound the projected apex independently of the viewport.
                    let ray = p.muzzle.xy() / -p.muzzle.z;
                    assert!(ray.x < -0.82 && ray.y > 0.40, "{ray:?}");
                }
                (false, 79) => assert!(p.muzzle.x < -0.12 && p.muzzle.y > 0.04),
                (true, 0) => assert!(p.origin.x < -0.16 && p.origin.y < -0.07),
                (true, 28..=30) => {
                    assert!(p.origin.z > -0.24 && p.origin.x < -0.12);
                    assert!(p.muzzle.y < -0.09);
                }
                (true, 54..=63) => {
                    assert!(p.origin.z < -0.43);
                    assert!(p.muzzle.xy().length() < 0.001, "{:?}", p.muzzle);
                }
                _ => {}
            }
        }
    }
}
