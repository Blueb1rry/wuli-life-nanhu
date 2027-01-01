//! Close handling foley. Every stage is a separate voice so cancelling a
//! reload cannot play a delayed lock or charging stroke. See docs/MECHANICS.md.
use super::{RATE, firearms::GunCue, foley};

const SLEEVE: &[u8] = include_bytes!("../../assets/foley/step-cloth-1.pcm");
const OPEN: &[u8] = include_bytes!("../../assets/foley/field/awp-open.pcm");
const CLOSE: &[u8] = include_bytes!("../../assets/foley/field/awp-close.pcm");
const CLOTH: &[u8] = include_bytes!("../../assets/foley/step-cloth-2.pcm");
const SLIDE: &[u8] = include_bytes!("../../assets/foley/bolt-mag-out.pcm");
const SEAT: &[u8] = include_bytes!("../../assets/foley/bolt-mag-in.pcm");
const LIFT: &[u8] = include_bytes!("../../assets/foley/bolt-draw.pcm");
const GEAR: &[u8] = include_bytes!("../../assets/foley/field/gear.pcm");
const CHECK: &[u8] = include_bytes!("../../assets/foley/field/check.pcm");

fn ms(n: usize) -> usize {
    RATE as usize * n / 1000
}

struct Set {
    eject: &'static [u8],
    insert: &'static [u8],
    chamber: &'static [u8],
    trigger: &'static [u8],
    pace: f32,
}

fn set(id: usize) -> Set {
    macro_rules! samples {
        ($name:literal, $pace:literal) => {
            Set {
                eject: include_bytes!(concat!("../../assets/foley/field/", $name, "-out.pcm")),
                insert: include_bytes!(concat!("../../assets/foley/field/", $name, "-in.pcm")),
                chamber: include_bytes!(concat!("../../assets/foley/field/", $name, "-rack.pcm")),
                trigger: include_bytes!(concat!(
                    "../../assets/foley/mechanics/",
                    $name,
                    "-dry.pcm"
                )),
                pace: $pace,
            }
        };
    }
    match id {
        12 => samples!("mp7", 1.16),
        23 => samples!("ak", 0.90),
        24 => samples!("m4", 1.04),
        31 => samples!("awp", 0.81),
        _ => unreachable!("only the four featured guns have close handling foley"),
    }
}

// The stock recordings have 20–26 dB crest factors. Bring up the quiet
// handling layers in parallel with the dry transient. Keep the latter's
// exact timing, including the magazine lock 118 ms after the insert event.
fn presence(pcm: &mut [f32], drive: f32) {
    for x in pcm {
        *x *= 0.24 + 0.76 * (1. + drive) / (1. + drive * x.abs());
    }
}

pub(super) fn handling(id: usize, cue: GunCue, gain: f32) -> Vec<f32> {
    use GunCue::*;
    let bank = set(id);
    let pace = bank.pace;
    let (length, peak, drive) = match cue {
        Draw => (340, 0.126, 4.),
        Inspect => (355, 0.093, 4.),
        Reach => (205, 0.050, 2.),
        Eject if id == 23 => (258, 0.147, 5.),
        Eject if id == 12 => (225, 0.145, 5.),
        Eject => (310, 0.147, 5.),
        Stow => (218, 0.061, 2.),
        Retrieve => (230, 0.072, 2.),
        Insert => (256, 0.156, 6.),
        Touch => (if id == 31 { 265 } else { 144 }, 0.089, 2.),
        Pull => (92, 0.122, 2.5),
        Chamber if id == 23 => (158, 0.157, 3.),
        BoltOpen => (176, 0.158, 2.),
        BoltClose => (214, 0.158, 2.),
        Casing => (438, 0.066, 1.),
        Settle => (179, 0.058, 2.),
        Chamber => (195, 0.152, if id == 31 { 3. } else { 6. }),
        AimIn => (156, 0.088, 3.),
        AimOut => (147, 0.073, 3.),
        DryFire => (141, 0.116, 6.),
    };
    let mut pcm = vec![0.; ms(length)];
    let mut add = |at, sample: &[u8], speed, level| {
        foley::mix(&mut pcm[ms(at)..], sample, speed, level);
    };
    match cue {
        Reach => {
            add(0, SLEEVE, 1.12 * pace, 0.56);
            add(23, &GEAR[..2 * ms(100)], pace, 0.23);
        }
        Eject => {
            add(0, bank.eject, 1., 1.);
            // Metal heel against the curved magazine, straight magazine
            // well, short polymer sleeve, or the weight of the sniper box.
            let (at, layer, weight) = match id {
                23 => (102, SLIDE, 0.57),
                24 => (62, LIFT, 0.30),
                12 => (48, SLEEVE, 0.36),
                _ => (119, SEAT, 0.50),
            };
            add(at, layer, pace, weight);
            add(at + 41, CLOTH, pace * 1.18, 0.32);
        }
        Stow => {
            add(0, CLOTH, pace, 0.68);
            add(11, &GEAR[ms(63) * 2..], 0.95 * pace, 0.39);
            add(81, &SLIDE[ms(65) * 2..], pace, 0.23);
        }
        Retrieve => {
            add(0, &LIFT[..2 * ms(110)], 0.90 * pace, 0.34);
            add(33, SLEEVE, pace, 0.56);
            add(69, &bank.insert[..2 * ms(66)], pace, 0.46);
        }
        Insert => {
            add(0, bank.insert, 1., 1.);
            // Keep the lock at 118 ms. Layer the approach and the palm
            // seating the magazine on opposite sides of that transient.
            let (guide, pressure, after) = match id {
                23 => (SLIDE, 0.47, 0.12),
                24 => (LIFT, 0.33, 0.35),
                12 => (CLOTH, 0.31, 0.22),
                _ => (SEAT, 0.40, 0.48),
            };
            add(3, &guide[..2 * ms(77)], pace, pressure);
            add(
                if id == 31 { 183 } else { 166 },
                &SEAT[..2 * ms(74)],
                pace,
                after,
            );
            add(115, CLOTH, 1.17 * pace, 0.28);
        }
        Touch => {
            add(0, &CHECK[2 * ms(95)..], 1., 1.);
            if id == 31 {
                // Long forward travel, leaving the actual lock to BoltClose.
                add(36, &CLOSE[..2 * ms(125)], 0.78, 0.54);
                add(86, SLEEVE, pace, 0.35);
            } else if id == 23 {
                add(17, &LIFT[..2 * ms(97)], 0.91, 0.53);
                add(19, SLEEVE, pace, 0.43);
            } else {
                add(19, &bank.chamber[..2 * ms(42)], pace, 0.53);
            }
        }
        Pull => {
            // Cut before the return; a separate animation event owns it.
            add(5, &bank.chamber[..2 * ms(63)], 1., 1.);
            add(29, &CLOTH[..2 * ms(46)], 1.16, 0.27);
        }
        Chamber if id == 23 => {
            add(0, &bank.chamber[2 * ms(63)..], 1., 1.);
            add(39, SLEEVE, 1.18, 0.32);
        }
        Chamber => {
            add(0, bank.chamber, 1., 1.);
            if id == 24 {
                add(89, &LIFT[..2 * ms(99)], 1.11, 0.36);
            } else {
                add(54, &GEAR[..2 * ms(108)], pace, 0.30);
            }
        }
        BoltOpen => {
            add(0, &OPEN[2 * ms(130)..], 1., 1.);
            add(48, &LIFT[..2 * ms(101)], pace, 0.43);
        }
        BoltClose => {
            add(0, &CLOSE[2 * ms(143)..], 1., 1.);
            add(72, &SEAT[..2 * ms(94)], pace, 0.27);
        }
        Casing => {
            add(0, foley::BRASS, 0.96, 0.64);
            add(153, foley::TINK, 0.89, 0.42);
        }
        Settle => {
            add(0, &GEAR[2 * ms(42)..], 1., 0.64);
            add(3, &CLOTH[..2 * ms(100)], pace, 0.31);
            add(104, &LIFT[..2 * ms(80)], 1.08 * pace, 0.24);
        }
        Draw => {
            add(0, LIFT, pace, 0.62);
            add(23, GEAR, pace, 0.76);
            add(131, &bank.chamber[..2 * ms(84)], 1., 0.43);
        }
        Inspect => {
            add(0, CLOTH, pace, 0.39);
            add(65, CHECK, pace, 0.72);
            add(174, &bank.eject[..2 * ms(102)], pace, 0.42);
        }
        AimIn => {
            add(0, &LIFT[..2 * ms(111)], 1.07 * pace, 0.60);
            add(12, &bank.insert[..2 * ms(63)], 1., 0.33);
            add(0, &GEAR[..2 * ms(110)], pace, 0.34);
        }
        AimOut => {
            add(0, CLOTH, 1.42 * pace, 0.52);
            add(6, &bank.eject[..2 * ms(78)], 1., 0.23);
        }
        DryFire => add(0, bank.trigger, 1., 1.),
    }
    presence(&mut pcm, drive);
    foley::level(pcm, gain, peak)
}

/// Preserve the contact when a slow frame has already passed the cue.
/// Only trim the lead-in. The first two milliseconds before the impact
/// give the edge ramp room without cutting into the attack.
pub(super) fn reload_sound(id: usize, cue: GunCue, late: f32, gain: f32) -> Vec<f32> {
    if !matches!(id, 12 | 23 | 24 | 31) {
        return super::firearms::handling(id, cue, gain);
    }
    let mut pcm = handling(id, cue, gain);
    let trim = ((late * RATE as f32).round() as usize).min(ms(cue.lead_ms(id).saturating_sub(2)));
    if trim > 0 {
        pcm.drain(..trim);
        for (i, sample) in pcm.iter_mut().take(12).enumerate() {
            *sample *= i as f32 / 12.;
        }
    }
    pcm
}

#[cfg(test)]
mod tests {
    use super::{GunCue::*, *};

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn handling_survives_the_default_mix_and_respects_mute() {
        for cue in [
            Draw, Inspect, Eject, Insert, Chamber, AimIn, AimOut, DryFire,
        ] {
            let mut voices = Vec::new();
            for id in [12, 23, 24, 31] {
                let pcm = handling(id, cue, 0.24);
                let floor = match cue {
                    Eject | Insert | Chamber => 0.015,
                    _ => 0.007,
                };
                assert!(rms(&pcm) > floor, "{id} {cue:?}");
                assert_eq!(pcm[0], 0.);
                assert_eq!(pcm.last(), Some(&0.));
                assert!(pcm.iter().all(|s| s.abs() < 0.12));
                assert!(handling(id, cue, 0.).iter().all(|&s| s == 0.));
                assert!(!voices.contains(&pcm));
                voices.push(pcm);
            }
        }
    }

    #[test]
    fn full_reload_contacts_follow_the_hand_and_leave_room_for_the_last_shot() {
        use crate::invasion::reload::ReloadMotion;
        for id in [23, 24, 12, 31] {
            for empty in [false, true] {
                let motion = ReloadMotion::new(id, empty);
                for fps in [15., 24., 30., 60., 120., 144.] {
                    let mut mix = vec![0.; (motion.duration * RATE as f32).round() as usize];
                    for (start, cue) in motion.events() {
                        let tick = (start * fps).ceil() / fps;
                        let voice = reload_sound(id, cue, tick - start, 0.54);
                        assert!(voice.iter().all(|x| x.is_finite()));
                        assert!(
                            reload_sound(id, cue, tick - start, 0.)
                                .iter()
                                .all(|&x| x == 0.)
                        );
                        if cue.lead_ms(id) > 0 {
                            let contact = start + cue.lead_ms(id) as f32 / 1000.;
                            let peak = tick + at_peak(&voice) as f32 / RATE as f32;
                            assert!(
                                (contact - peak).abs() <= 1. / fps + 0.001,
                                "{id} {cue:?} at {fps}"
                            );
                        }
                        let frame = (tick * RATE as f32).round() as usize;
                        assert!(frame + voice.len() <= mix.len());
                        for (out, sample) in mix[frame..].iter_mut().zip(voice) {
                            *out += sample;
                        }
                    }
                    for indoors in [false, true] {
                        let shot = crate::music::arsenal::shot(id, 0.54, indoors, 0);
                        let peak = mix
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| (x + shot.get(i).copied().unwrap_or(0.)).abs())
                            .fold(0_f32, f32::max);
                        assert!(peak + 0.30 < 1., "{id} {fps} mixed peak {peak}");
                    }
                }
            }
        }
    }

    fn at_peak(pcm: &[f32]) -> usize {
        pcm.iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
            .unwrap()
            .0
    }

    #[test]
    fn every_contact_preserves_its_transient_on_a_late_frame() {
        for id in [23, 24, 12, 31] {
            for cue in [
                Eject, Insert, Settle, Touch, Pull, Chamber, BoltOpen, BoltClose,
            ] {
                if matches!(cue, Pull) && id != 23
                    || matches!(cue, BoltOpen | BoltClose) && id != 31
                    || matches!(cue, Chamber) && id == 31
                {
                    continue;
                }
                for late in [0., 1. / 60., 1. / 15., 0.45] {
                    let pcm = reload_sound(id, cue, late, 0.24);
                    let expected = ms(cue.lead_ms(id))
                        .saturating_sub((late * RATE as f32).round() as usize)
                        .max(ms(2));
                    let peak = at_peak(&pcm);
                    assert!(
                        peak.abs_diff(expected) <= ms(1),
                        "{id} {cue:?} peak {peak}, expected {expected}"
                    );
                    assert_eq!(pcm[0], 0.);
                    assert_eq!(pcm.last(), Some(&0.));
                }
            }
        }
    }

    #[test]
    fn ak_catch_pull_and_return_stay_aligned() {
        // Pull and return are now independent. Verify both the 100 ms and
        // 110 ms spacing against the intended quiet valley, in real time.
        for spacing in [100, 110] {
            let mut rack = handling(23, Pull, 0.24);
            let stop_at = spacing + Pull.lead_ms(23) - Chamber.lead_ms(23);
            rack.resize(ms(stop_at), 0.);
            rack.extend(handling(23, Chamber, 0.24));
            let pull = rms(&rack[ms(19)..ms(42)]);
            let gap = rms(&rack[ms(75)..ms(91)]);
            let stop = rms(&rack[ms(spacing + 25)..ms(spacing + 51)]);
            assert!(pull > gap * 1.75 && stop > pull);
            assert!(rack.len() <= ms(320));
        }
    }
}
