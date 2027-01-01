//! The simulation owns the reload clock. Each contact is evaluated in the
//! receiver frame before applying the shared view transform and arm IK.
use super::*;

fn ramp(m: ReloadMotion, a: f32, b: f32) -> f32 {
    smoothstep_f32(a, b, m.elapsed)
}

fn pulse(m: ReloadMotion, event: f32, lead: f32, tail: f32) -> f32 {
    ramp(m, event - lead, event) - ramp(m, event, event + tail)
}

pub(super) fn rack(m: ReloadMotion) -> f32 {
    let Some(contact) = m.chamber else { return 0. };
    ramp(m, contact, m.back) - ramp(m, m.back, m.close)
}

pub(super) fn release(m: ReloadMotion) -> f32 {
    m.chamber.map_or(0., |t| {
        ramp(m, t - 0.047, t) - ramp(m, m.close, m.close + 0.051)
    })
}

// The old magazine comes down in line with the well. Only once it has
// cleared the opening may it swing to the side. The replacement comes
// from a separate point below frame, straightens and seats briskly.
pub(super) fn transfer(mut mag: Magazine, m: ReloadMotion) -> Magazine {
    let (down, old, new, twist) = match m.id {
        12 => (188., vec3(-146., -343., 14.), vec3(-92., -354., -18.), 0.13),
        24 => (
            152.,
            vec3(-226., -393., 28.),
            vec3(-155., -397., -38.),
            0.21,
        ),
        23 => (
            132.,
            vec3(-242., -427., -89.),
            vec3(-201., -425., -117.),
            0.36,
        ),
        31 => (101., vec3(-287., -441., 67.), vec3(-198., -430., 19.), 0.12),
        _ => return mag,
    };
    let leave = m.eject + (m.out - m.eject) * 0.50;
    let align = m.seat - if m.id == 23 { 0.155 } else { 0.114 };
    let swap = ramp(m, m.out, m.enter);
    let hooked = if m.id == 23 { m.seat - 0.093 } else { m.seat };
    let withdraw = ramp(m, m.eject, leave) - ramp(m, align, hooked);
    let arc = ramp(m, m.eject + 0.54 * (leave - m.eject), m.out) - ramp(m, m.enter, align);
    let pitch = if m.id == 23 {
        // Front lip catches first. The same pivot is used when rocking out.
        let rock = ramp(m, m.eject, leave) - ramp(m, m.seat - 0.118, m.seat);
        let pivot = vec3(0., mag.size.y * 0.5, -mag.size.z * 0.5);
        let turn = twist * rock;
        mag.center += Quat::from_rotation_x(mag.angle) * pivot
            - Quat::from_rotation_x(mag.angle + turn) * pivot;
        turn
    } else {
        twist * arc * (1. - swap * 1.45)
    };
    let axial = Quat::from_rotation_x(mag.angle) * Vec3::NEG_Y * down;
    mag.center += axial * withdraw + (old.lerp(new, swap) - axial) * arc;
    mag.angle += pitch;
    mag
}

pub(in crate::invasion::vfx) fn shoulder(load: Option<ReloadMotion>) -> (Vec3, f32, f32) {
    let Some(m) = load else {
        return (Vec3::ZERO, 0., 0.);
    };
    let (carry, yaw, roll, lift_time) = match m.id {
        12 => (vec3(-0.059, 0.137, 0.066), 0.23, 0.44, 0.18),
        24 => (vec3(-0.076, 0.145, 0.039), 0.34, 0.61, 0.29),
        23 => (vec3(-0.096, 0.126, 0.048), 0.38, 0.44, 0.34),
        31 => (vec3(-0.094, 0.112, 0.019), 0.30, 0.49, 0.43),
        _ => {
            let t = (m.progress() * PI).sin();
            return (vec3(-0.075, 0.137, 0.059) * t, 0.36 * t, 0.73 * t);
        }
    };
    let up = ramp(m, 0., lift_time) - ramp(m, m.grip - 0.14, m.duration);
    let weight = ramp(m, m.eject, m.out) - ramp(m, m.enter, m.seat);
    let seat = pulse(m, m.seat, 0.054, 0.103);
    let pull = pulse(m, m.eject + 0.05, 0.049, 0.16);
    let knock = pulse(m, m.close, 0.049, 0.111);
    let mut off = carry * up
        + vec3(-0.011, -0.012, -0.017) * weight
        + vec3(0., 0.015, 0.004) * (seat - 0.48 * pull);
    let mut bank = roll * up + 0.045 * weight - 0.038 * seat;
    let mut turn = yaw * up;
    match m.id {
        23 => {
            let tilted = ramp(m, m.seat - 0.083, m.chamber.unwrap_or(m.seat))
                - ramp(m, m.close, m.duration - 0.015);
            off +=
                vec3(0.011, -0.082, -0.077) * tilted + vec3(0., -0.006, 0.019) * (knock - rack(m));
            bank += 0.98 * tilted;
            turn += 0.26 * tilted;
        }
        31 => {
            off.y -= 0.033 * weight;
            off.z += 0.013 * knock;
            bank += 0.045 * knock;
        }
        _ => {
            off += vec3(0.006, -0.006, 0.011) * knock;
            bank -= if m.empty {
                0.054 * knock
            } else {
                0.017 * knock
            };
        }
    }
    (off, turn, bank)
}

#[derive(Clone, Copy)]
pub(in crate::invasion::vfx) struct Support {
    pub(in crate::invasion::vfx) palm: Vec3,
    grip: f32,
    pitch: f32,
    over: f32,
    press: f32,
}
impl Support {
    pub(in crate::invasion::vfx) fn pose(self, hand: &mut hands::Hand, pose: &WeaponPose) {
        hand.hold_magazine(pose, self.palm, self.grip, self.pitch, self.press);
        hand.turn_over(pose, self.palm, self.over);
    }
}

pub(in crate::invasion::vfx) fn support(
    pose: &WeaponPose,
    id: usize,
    load: Option<ReloadMotion>,
) -> Support {
    let world = |p| pose.origin + pose.rot * (p * (0.001 * pose.scale));
    let home = match id {
        23 => world(vec3(-27., 17., -271.)),
        12 | 24 => pose.grip_l - pose.rot * vec3(0.03, 0.005, 0.),
        3 => world(LEFT + vec3(-17., -63., 140.)),
        0..=9 | 34 => world(vec3(-33., -66., 97.)),
        16 => world(vec3(-22., -84., -229.)),
        _ => pose.grip_l - pose.rot * vec3(0.022, 0.026, 0.),
    };
    let mut hand = Support {
        palm: home,
        grip: if matches!(id, 12 | 24) { 1. } else { 0. },
        pitch: 0.,
        over: 0.,
        press: 0.,
    };
    let Some(m) = load.filter(|_| id != 3) else {
        return hand;
    };
    let mag = magazine(id, load);
    let grip = mag.center + vec3(-0.5 * mag.size.x - 13., -0.24 * mag.size.y, 0.);
    if !crate::armory::FIELD_GUNS.contains(&id) {
        let t = m.progress();
        let reach = smoothstep_f32(0., 0.18, t) - smoothstep_f32(0.82, 1., t);
        hand.palm = home.lerp(world(grip), reach);
        return hand;
    }
    // MP7 magazine sits within the trigger grip: grasp its exposed base.
    // Keep the index row aligned to the magazine as it tilts.
    let offset = match id {
        12 => -0.354,
        31 => -0.165,
        _ => -0.211,
    };
    let local = vec3(-mag.size.x * 0.5 - 13., mag.size.y * offset, 0.);
    let grab = world(mag.center + Quat::from_rotation_x(mag.angle) * local);
    let two_hands = id == 31 && m.empty;
    let start = if two_hands {
        m.back + 0.07
    } else {
        (m.eject - 0.35).max(0.)
    };
    let arrive = ramp(m, start, m.eject);
    let leave = if m.id == 31 && m.empty {
        m.seat + 0.055
    } else {
        m.close + 0.009
    };
    let home_at = if two_hands {
        m.chamber.unwrap_or(m.grip)
    } else {
        m.grip
    };
    let back = ramp(m, leave, home_at);
    let lift = arrive - back;
    let arc = (PI * lift).sin();
    hand.palm = home.lerp(grab, lift) + pose.rot * vec3(-0.055, -0.038, 0.013) * arc;
    hand.pitch = mag.angle;
    hand.grip =
        ramp(m, start.max(0.37 * m.eject), m.eject) - ramp(m, m.seat + 0.015, m.seat + 0.16);
    if matches!(id, 12 | 24) {
        // Both have a vertical front grip. Keep the palm facing the same
        // direction between it and the magazine, loosening in transit.
        hand.grip = hand.grip.max(1. - lift);
        hand.pitch *= lift;
    }
    if id == 23
        && let Some(contact) = m.chamber
    {
        hand.over = ramp(m, m.seat + 0.041, contact) - ramp(m, m.back + 0.038, m.grip);
        let pull = ramp(m, contact, m.back) + 0.19 * ramp(m, m.back, m.close);
        let touch = world(ak::handle(pull)) + pose.rot * vec3(-0.037, 0.053, -0.043);
        let above = (PI * hand.over).sin();
        // Return straight to the handguard. Going back through the
        // magazine grip would dip the wrist below the bottom of the view.
        let (rest, clearance) = if m.elapsed > m.back {
            (home, vec3(-0.073, 0.111, 0.037))
        } else {
            (hand.palm, vec3(-0.107, 0.132, 0.023))
        };
        hand.palm = rest.lerp(touch, hand.over) + pose.rot * clearance * above;
    } else if matches!(id, 12 | 24)
        && let Some(contact) = m.chamber
    {
        hand.press = ramp(m, m.seat + 0.045, contact) - ramp(m, m.close, m.grip);
        let latch = if id == 12 {
            vec3(-42., 44. - 7. * release(m), 40.)
        } else {
            vec3(-40. + 5. * release(m), 45., -4.)
        };
        let rest = if m.elapsed > contact { home } else { hand.palm };
        let target = world(latch) + pose.rot * vec3(-0.035, -0.037, 0.016);
        hand.palm = rest.lerp(target, hand.press)
            + pose.rot * vec3(-0.041, 0., 0.) * (PI * hand.press).sin();
    } else if id == 31 {
        hand.palm += pose.rot * Vec3::Y * 0.011 * pulse(m, m.seat + 0.08, 0.06, 0.09);
    }
    hand
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(id: usize) -> WeaponPose {
        let k = if id == 31 {
            FirearmKind::SniperRifle
        } else {
            FirearmKind::Smg
        };
        let (grip_r, grip_l) = k.grip_locals();
        WeaponPose {
            origin: Vec3::ZERO,
            rot: Quat::IDENTITY,
            scale: 1.,
            muzzle: muzzle(id),
            grip_l,
            grip_r,
            optic: k.optic_local(),
            pump_slide: 0.,
        }
    }

    #[test]
    fn reload_hands_and_magazines_agree_on_all_eight_timelines() {
        for id in crate::armory::FIELD_GUNS {
            let gun = pose(id);
            let home = support(&gun, id, None).palm;
            let seated = magazine(id, None);
            for empty in [false, true] {
                let m = ReloadMotion::new(id, empty);
                let at = |elapsed| Some(ReloadMotion { elapsed, ..m });
                let mag = |t| magazine(id, at(t));
                let hand = |t| support(&gun, id, at(t));
                for t in [0., m.grip, m.duration] {
                    assert!(hand(t).palm.distance(home) < 0.0001, "{id} {empty} {t}");
                }
                for t in [m.eject, m.seat, m.grip, m.duration] {
                    assert!(mag(t).center.distance(seated.center) < 0.001);
                    assert!((mag(t).angle - seated.angle).abs() < 0.001);
                }
                assert_eq!(shoulder(at(0.)), shoulder(at(m.duration)));
                assert!(mag(m.out).center.distance(mag(m.enter).center) > 40.);
                for t in [m.eject, m.out, m.enter, m.seat] {
                    assert_eq!(hand(t).grip, 1.);
                    let local = Quat::from_rotation_x(-mag(t).angle)
                        * (hand(t).palm * 1000. - mag(t).center);
                    assert!((local.x + mag(t).size.x * 0.5 + 13.).abs() < 0.01);
                    assert!(local.y.abs() < mag(t).size.y * 0.5);
                }
                for t in [m.out, m.enter] {
                    assert!(mag(t).center.y < seated.center.y - 300.);
                }
                if matches!(id, 12 | 24) {
                    if let Some(t) = m.chamber {
                        assert_eq!(hand(t).press, 1.);
                        assert_eq!(release(at(t).unwrap()), 1.);
                        assert_eq!(release(at(m.grip).unwrap()), 0.);
                    } else {
                        assert_eq!(hand(m.close).press, 0.);
                    }
                }
                let mut previous = home;
                for i in 0..=(m.duration * 120.).round() as usize {
                    let t = i as f32 / 120.;
                    let p = hand(t).palm;
                    assert!(
                        p.is_finite() && p.distance(previous) < 0.065,
                        "{id} {empty} at {t}: {} m",
                        p.distance(previous)
                    );
                    previous = p;
                }
            }
        }
    }

    #[test]
    fn ak_magazine_locks_before_the_overhand_pull_and_spring_return() {
        for empty in [false, true] {
            let m = ReloadMotion::new(23, empty);
            let gun = pose(23);
            let at = |elapsed| ReloadMotion { elapsed, ..m };
            let rest = magazine(23, None).center;
            assert!(magazine(23, Some(at(m.out))).center.y < rest.y - 350.);
            let contact = m.chamber.unwrap();
            for t in [m.seat, contact, m.back, m.close, m.duration] {
                assert!(magazine(23, Some(at(t))).center.distance(rest) < 0.001);
            }
            for t in [contact, (contact + m.back) * 0.5, m.back] {
                let hand = support(&gun, 23, Some(at(t)));
                assert_eq!(hand.over, 1.);
                let knob = ak::handle(rack(at(t))) * 0.001;
                assert!(hand.palm.distance(knob + vec3(-0.037, 0.053, -0.043)) < 0.0001);
            }
            assert_eq!(rack(at(contact)), 0.);
            assert_eq!(rack(at(m.back)), 1.);
            assert_eq!(rack(at(m.close)), 0.);
            assert!(support(&gun, 23, Some(at(m.close))).over > 0.5);
            assert_eq!(support(&gun, 23, Some(at(m.grip))).over, 0.);
        }
    }
}
