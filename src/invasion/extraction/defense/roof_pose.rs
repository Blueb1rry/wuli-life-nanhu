//! Reuse the articulated kaiju, including its two-bone arm solver, for the
//! watcher above the Boxue arch. All motion is sampled from simulation time.
use super::*;
use frog::FrogRig;

const PERCH: Vec2 = Vec2::new(0., crate::boxue::SCREEN_Z - 3.);
const TOP: f32 = 28.36;
const SIZE: f32 = 0.39;

impl Raid {
    pub(in crate::invasion) fn lookout(&self) -> Option<FrogRig> {
        let d = self.sortie.as_ref()?.defense.as_ref()?;
        let pose = d.roof.pose();
        if d.break_time > 0. || self.finished() || d.counter && !matches!(pose, RoofPose::Leap(_)) {
            return None;
        }
        sample(self.frog_rig(), pose, d.wave)
    }
}

fn place(r: &mut FrogRig, feet: f32) {
    let pivot = r.scale_pivot();
    r.origin = pivot + Vec3::Y * ((feet - pivot.y) / r.total_scale + r.bob);
}

fn rest(side: f32) -> Vec3 {
    vec3(side * 9., 8., 3.)
}

fn sample(mut r: FrogRig, pose: RoofPose, wave: u32) -> Option<FrogRig> {
    r.pos = PERCH;
    r.total_scale = SIZE;
    r.bob = 0.11 * (r.time * 1.5).sin();
    r.yaw = 0.13 * (r.time * 0.47).sin();
    r.walk_weight = 0.;
    r.body_pitch = 0.12;
    r.wobble = 0.;
    r.squat = 0.;
    r.hand_l = rest(-1.);
    r.hand_r = rest(1.);
    r.blink = r.time % 4. < 0.1;
    r.laughing = wave >= 10;
    r.enraged = wave >= 20;
    r.staggered = false;
    r.beam_charge = false;
    r.beam_fire = false;
    place(&mut r, TOP);
    match pose {
        RoofPose::Hidden => return None,
        RoofPose::Idle => (),
        RoofPose::Peek(u) => peek(&mut r, u),
        RoofPose::Leap(u) => leap(&mut r, u),
        RoofPose::Fall(u) => {
            // Reel back first, flailing. Sink behind the lip only after
            // the head is moving away from the plaza.
            let recoil = ease(u / 0.59);
            let drop = ease((u - 0.29) / 0.71);
            r.blink = true;
            r.laughing = false;
            r.body_pitch -= 1.35 * recoil;
            r.wobble = -0.28 * (u * PI).sin();
            r.pos.y -= 2.4 * drop;
            r.hand_l = r.hand_l.lerp(vec3(-9., 24., 3.), ease(u / 0.29));
            r.hand_r = r.hand_r.lerp(vec3(10., 22., 4.), ease(u / 0.44));
            place(&mut r, TOP + 0.52 * recoil - 10.8 * drop);
        }
        RoofPose::Ball(u)
        | RoofPose::Drop(u)
        | RoofPose::Laser(u)
        | RoofPose::Roar(u)
        | RoofPose::Crew(u) => cast(&mut r, pose, u),
    }
    Some(r)
}

// Cast at 1.0; allow another fifth of a beat to recover the hands.
fn cast(r: &mut FrogRig, pose: RoofPose, u: f32) {
    let wind = ease(u / 0.52) * (1. - ease((u - 1.) / 0.2));
    let snap = ease((u - 0.75) / 0.25);
    r.yaw *= 1. - wind;
    r.bob *= 1. - wind;
    let arm = |side: f32, x, y, z| rest(side).lerp(vec3(side * x, y, z), wind);
    match pose {
        RoofPose::Ball(_) => {
            // Scoop with both hands, draw up against the belly, then shove.
            r.bob -= 1.35 * wind * (1. - snap);
            r.body_pitch += wind * (-0.14 + 0.22 * snap);
            let palm = |side| arm(side, 3.4, 13.3 + 5.1 * snap, 6. + 2. * snap);
            r.hand_l = palm(-1.);
            r.hand_r = palm(1.);
        }
        RoofPose::Drop(_) => {
            // Wind one arm over the shoulder before the overhand throw.
            r.wobble = wind * (0.22 - 0.32 * snap);
            r.body_pitch += wind * (-0.22 + 0.42 * snap);
            r.hand_r = arm(1., 5. - 2. * snap, 25. - 6. * snap, -2. + 10. * snap);
            r.hand_l = arm(-1., 11., 15. - 4. * snap, 3.);
        }
        RoofPose::Roar(_) => {
            r.body_pitch += wind * (-0.37 + 0.55 * snap);
            r.bob += wind * (0.58 - 1.6 * snap);
            r.wobble = wind * snap * (r.time * 34.).sin() * 0.058;
            r.laughing = u > 0.8;
            r.hand_l = arm(-1., 11., 17. - 4. * snap, 2.);
            r.hand_r = arm(1., 11., 17. - 4. * snap, 2.);
        }
        RoofPose::Laser(_) => {
            r.blink = false;
            r.laughing = false;
            r.beam_charge = u < 1.;
            r.beam_fire = !r.beam_charge;
            r.body_pitch += 0.12 * wind;
            r.hand_l = arm(-1., 5.3, 21.7, 3.9);
            r.hand_r = arm(1., 5.3, 21.7, 3.9);
        }
        RoofPose::Crew(_) => {
            r.body_pitch += 0.15 * snap * wind;
            r.hand_l = arm(-1., 7., 12., 2.);
            r.hand_r = arm(1., 7., 24. - 9. * snap, 2. + 5. * snap);
        }
        _ => unreachable!(),
    }
    place(r, TOP);
}

// Portal coping projects 0.12 m out from the facade, just above the screen.
// Keep the palms locked to that edge as the shoulders turn and lift.
fn grip(side: f32) -> Vec3 {
    vec3(1.78 * side, TOP + 0.13, crate::boxue::SCREEN_Z - 0.33)
}

fn peek(r: &mut FrogRig, u: f32) {
    let reach = ease(u / 0.16);
    let eyes = ease((u - 0.26) / 0.21);
    let pull = ease((u - 0.7) / 0.27);
    let settle = ease((u - 0.95) / 0.05);
    let release = ease((u - 0.79) / 0.11);
    let glance = ease((u - 0.42) / 0.08) - 2. * ease((u - 0.54) / 0.09) + ease((u - 0.66) / 0.08);
    r.yaw = 0.29 * glance + release * r.yaw;
    r.wobble = -0.38 * reach * (1. - ease((u - 0.16) / 0.1));
    r.body_pitch = 0.18 + 0.065 * eyes - 0.125 * release;
    r.pos.x = 3. * r.wobble;
    r.pos.y += 0.13 * (1. - release);
    r.bob *= release;
    r.laughing &= u > 0.84;
    r.blink = u < 0.32 || (0.53..0.56).contains(&u);
    let feet = 17.6 + 1.05 * reach + 0.42 * ease((u - 0.16) / 0.1) + 1.45 * eyes + 8.09 * pull
        - 0.25 * settle;
    place(r, feet);
    // Invert upper_point into the existing IK solver's local space. One
    // hand hooks over the lip first, then the other. Do not slide the grips.
    let inverse = (r.yaw_quat() * r.upper_rot_local()).conjugate();
    let origin = r.upper_point(Vec3::ZERO);
    let palm = |side, start| {
        let target = inverse * (grip(side) - origin) / SIZE;
        let enter = ease((u - start) / 0.10);
        let arc = vec3(0., 1.75, -1.8) * ((enter * PI).sin() / SIZE);
        rest(side).lerp(target, enter * (1. - release)) + inverse * arc
    };
    r.hand_l = palm(-1., 0.055);
    r.hand_r = palm(1., 0.155);
}

fn leap(r: &mut FrogRig, u: f32) {
    let coil = ease(u / 0.15) * (1. - ease((u - 0.15) / 0.09));
    let air = unit((u - 0.2) / 0.8);
    let spread = ease(air / 0.26) * (1. - ease((air - 0.71) / 0.29));
    r.pos = PERCH.lerp(COURT, air);
    r.total_scale = SIZE + (6.4 / 26. - SIZE) * ease(air);
    r.squat = 2.5 * coil;
    r.bob = r.bob * (1. - ease(u / 0.15)) - r.squat;
    r.body_pitch = (0.12 + 0.32 * coil - 0.28 * spread) * (1. - air);
    r.yaw *= 1. - ease(u / 0.2);
    let hand = |side| {
        rest(side)
            .lerp(vec3(side * 10., 23., 3.), spread)
            .lerp(vec3(side * 6.55, 10.4, 2.15), ease((air - 0.85) / 0.15))
    };
    r.hand_l = hand(-1.);
    r.hand_r = hand(1.);
    let height = TOP + (floor(COURT) - TOP) * air + 72. * air * (1. - air);
    place(r, height);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_grab_in_turn_and_stay_planted_while_the_eyes_look_around() {
        let raid = Raid::default();
        let at = |u| sample(raid.frog_rig(), RoofPose::Peek(u), 20).unwrap();
        let hand = |r: &FrogRig, side| r.upper_point(naiwa::Arm::new(r, side).palm);
        let first = at(0.16);
        assert!(hand(&first, -1.).distance(grip(-1.)) < 0.01);
        assert!(hand(&first, 1.).y < TOP);
        let eyes = |r: &FrogRig| r.upper_point(vec3(0., 24.16, 2.15)).y;
        assert!(eyes(&at(0.26)) < TOP);
        assert!(eyes(&at(0.5)) > TOP + 1.);
        assert!(at(0.5).yaw * at(0.65).yaw < 0.);
        for tick in 26..=79 {
            let r = at(tick as f32 / 100.);
            for side in [-1., 1.] {
                assert!(hand(&r, side).distance(grip(side)) < 0.01);
            }
        }
        assert!((at(1.).lower_point(Vec3::ZERO).y - TOP).abs() < 0.001);
    }

    #[test]
    fn fall_hides_the_crown_and_leap_hands_off_at_the_court() {
        let raid = Raid::default();
        let at = |pose| sample(raid.frog_rig(), pose, 20);
        assert!(at(RoofPose::Fall(1.)).unwrap().vertical_span().1 < TOP);
        assert!(at(RoofPose::Hidden).is_none());
        let leap = |u| at(RoofPose::Leap(u)).unwrap();
        assert_eq!(leap(0.2).pos, PERCH);
        assert!(leap(0.45).vertical_span().0 > TOP + 5.);
        let landing = leap(1.);
        assert!(landing.pos.distance(COURT) < 0.001);
        assert!((landing.vertical_span().0 - floor(COURT)).abs() < 0.001);
        assert!((landing.total_scale * 26. - 6.4).abs() < 0.001);
    }

    #[test]
    fn each_cast_recovers_both_hands() {
        let raid = Raid::default();
        for cast in [
            RoofPose::Ball,
            RoofPose::Drop,
            RoofPose::Roar,
            RoofPose::Laser,
            RoofPose::Crew,
        ] {
            let release = sample(raid.frog_rig(), cast(1.), 10).unwrap();
            assert!(release.hand_r.distance(rest(1.)) > 3.);
            let idle = sample(raid.frog_rig(), cast(1.2), 10).unwrap();
            assert!(idle.hand_l.distance(rest(-1.)) < 0.001);
            assert!(idle.hand_r.distance(rest(1.)) < 0.001);
        }
    }
}
