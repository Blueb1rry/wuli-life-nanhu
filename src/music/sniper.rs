//! Solo sniper cues. All timings are in the same mono PCM clock as the
//! campus effects. The bolt events are triggered by the weapon animation.
use super::{RATE, firearms, foley, invasion, recording};
use foley::level;

fn ms(n: usize) -> usize {
    RATE as usize * n / 1000
}

// A pressure front followed by a brief, falling burst of air. Keeping it
// within the first 36 ms separates the crack from the courtyard reflections.
fn crack(t: f32, hiss: f32) -> f32 {
    let u = (t - 0.008) / 0.028;
    if !(0. ..1.).contains(&u) {
        return 0.;
    }
    let v = (u * 20.).min(1.);
    let front = (1. - 2. * v) * (v * 6.).min(1.) * ((1. - v) * 6.).min(1.);
    0.67 * front + 0.68 * hiss * v * (1. - u).powi(2)
}

// Only the AWP gets the selected low-frequency layer. Each take is the
// difference from the original report at full effects gain, encoded at 2x.
// The last 4 ms are silence for the PCM mixer's end ramp.
pub(super) fn shot(gain: f32, indoors: bool, variant: u16) -> Vec<f32> {
    const LEN: usize = RATE as usize * 214 / 1000 * 2;
    const BODY: &[u8; 6 * LEN] = include_bytes!("../../assets/foley/awp-body.pcm");
    let take = 3 * usize::from(indoors) + usize::from(variant % 3);
    let mut pcm = report(gain, indoors, variant);
    let body = &BODY[take * LEN..(take + 1) * LEN];
    foley::mix(&mut pcm, body, 1., foley::effect_gain(gain) * 0.5);
    pcm
}

// The SSG 08 still uses this unmodified layer. The long AWP return
// is mixed separately by arsenal::shot, after the report is levelled.
pub(super) fn report(gain: f32, indoors: bool, variant: u16) -> Vec<f32> {
    let mut dry = firearms::heavy(variant);
    let mut prev = 0.;
    for (i, x) in dry.iter_mut().take(ms(36)).enumerate() {
        let edge = *x - prev;
        prev = *x;
        *x += 0.22 * crack(i as f32 / RATE as f32, edge);
    }
    let mut pcm = vec![0.; ms(if indoors { 875 } else { 820 })];
    pcm[..dry.len()].copy_from_slice(&dry);
    let taps: &[(usize, f32)] = if indoors {
        &[
            (11, 0.27),
            (19, -0.21),
            (33, 0.17),
            (58, -0.13),
            (95, 0.088),
        ]
    } else {
        &[(83, 0.13), (161, -0.09), (246, 0.058)]
    };
    let mut reflected = 0.;
    for (i, &x) in dry.iter().take(ms(325)).enumerate() {
        reflected += (x - reflected) * if indoors { 0.68 } else { 0.31 };
        for &(delay, amp) in taps {
            pcm[i + ms(delay)] += reflected * amp;
        }
    }
    firearms::ambience(&dry, &mut pcm, indoors, if indoors { 0.92 } else { 0.43 });
    for (i, x) in pcm.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let dip = |at: f32| (1. - (t - at).abs() * 26.).max(0.);
        *x *= 1. - 0.49 * (dip(0.294) + dip(0.421) + dip(0.551));
    }
    level(pcm, gain, 0.534)
}

pub(super) fn surface(surface: invasion::ImpactSound, gain: f32) -> Vec<f32> {
    level(foley::impact(surface, 0.25), gain, 0.12)
}

pub(super) fn confirmation(killed: bool, gain: f32, take: usize) -> Vec<f32> {
    foley::hit(killed, gain, take)
}

pub(super) fn bolt(closing: bool, gain: f32) -> Vec<f32> {
    // The two sounds are started by the bolt animation. Case contact is
    // delayed from the closing stroke, never baked into a gunshot.
    let clip: &[u8] = if closing {
        include_bytes!("../../assets/foley/field/awp-close.pcm")
    } else {
        include_bytes!("../../assets/foley/field/awp-open.pcm")
    };
    let mut pcm = recording(clip, 1., 1.);
    if closing {
        pcm.resize(ms(624), 0.);
        foley::mix(&mut pcm[ms(301)..], foley::BRASS, 0.96, 0.134);
        foley::mix(&mut pcm[ms(454)..], foley::TINK, 0.89, 0.088);
    }
    level(pcm, gain, if closing { 0.158 } else { 0.163 })
}

pub(super) fn handling(event: u8, gain: f32) -> Vec<f32> {
    let (bytes, ceiling): (&[u8], _) = match event {
        1 => (include_bytes!("../../assets/foley/bolt-draw.pcm"), 0.054),
        2 => (include_bytes!("../../assets/foley/bolt-mag-out.pcm"), 0.074),
        3 => (include_bytes!("../../assets/foley/bolt-mag-in.pcm"), 0.087),
        _ => return Vec::new(),
    };
    level(recording(bytes, 1., 1.), gain, ceiling)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(pcm: &[f32]) -> f32 {
        pcm.iter().fold(0.0_f32, |p, x| p.max(x.abs()))
    }

    #[test]
    fn awp_body_adds_weight_without_changing_the_attack_or_decay() {
        for inside in [false, true] {
            for v in 0..3 {
                for gain in [0.24, 0.54] {
                    let old = report(gain, inside, v);
                    let new = shot(gain, inside, v);
                    assert_eq!(&old[..ms(11)], &new[..ms(11)]);
                    assert_eq!(&old[ms(210)..], &new[ms(210)..]);
                    // Compare the energy of short averages to measure the low end.
                    let low = |x: &[f32]| {
                        x[ms(43)..ms(159)]
                            .as_chunks::<24>()
                            .0
                            .iter()
                            .map(|block| block.iter().sum::<f32>().powi(2))
                            .sum::<f32>()
                    };
                    assert!(low(&new) > low(&old) * 1.5);
                    assert!(peak(&new) < 0.535);
                }
            }
        }
    }

    #[test]
    fn sniper_edge_gives_way_to_a_lower_body_before_the_bolt() {
        let energy = |x: &[f32]| {
            let slope = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
            let power = x.iter().map(|s| s * s).sum::<f32>();
            (slope / power, power / x.len() as f32)
        };
        for variant in [0, 1, 7, 19, 255, u16::MAX] {
            for inside in [true, false] {
                let pcm = shot(0.54, inside, variant);
                let edge = energy(&pcm[..ms(28)]);
                let body = energy(&pcm[ms(75)..ms(155)]);
                let tail = energy(&pcm[ms(270)..ms(330)]);
                assert!(edge.0 > body.0 * 1.8);
                assert!(body.1 > tail.1 * 2. && body.1 > 0.002);
                assert!(peak(&pcm) < 0.535 && pcm.iter().all(|x| x.is_finite()));
            }
        }
    }

    #[test]
    fn sniper_attack_air_crack_and_reflections_end_before_the_next_shot() {
        let pcm = shot(0.54, false, 2);
        assert!(peak(&pcm[..ms(8)]) > 0.2);
        assert_eq!(crack(0.006, 1.), 0.);
        assert!(crack(0.0084, 0.).abs() > 0.1);
        assert_eq!(crack(0.037, 1.), 0.);
        assert!(peak(&pcm[ms(217)..ms(260)]) > 0.005);
        let room = shot(0.54, true, 2);
        assert_ne!(pcm, room);
        assert_ne!(pcm, shot(0.54, false, 1));
        assert!(peak(&pcm[ms(160)..ms(260)]) > 0.038);
        for x in [pcm, room] {
            assert!(x.len() < ms(900));
            assert!(peak(&x[ms(680)..]) < 0.023);
            assert!(peak(&x) <= 0.535);
        }
    }

    #[test]
    fn outdoor_returns_leave_a_window_for_the_bolt_stop() {
        for variant in 0..6 {
            let clip = shot(0.54, false, variant);
            let power = |start, end| {
                let samples = &clip[ms(start)..ms(end)];
                samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32
            };
            assert!(power(336, 382) > power(407, 435));
            assert!(power(468, 515) > power(407, 435));
            assert!(power(468, 515) > 0.0005);
            assert!(power(640, 710) < 0.00005);
        }
    }

    #[test]
    fn sniper_bolt_and_hit_patterns_are_distinct() {
        let hit = confirmation(false, 0.54, 0);
        let kill = confirmation(true, 0.54, 0);
        assert!(hit.len() < ms(81) && peak(&kill[ms(81)..]) > 0.05);
        let open = bolt(false, 0.54);
        let close = bolt(true, 0.54);
        assert!(peak(&open[..ms(22)]) > peak(&open[ms(32)..ms(72)]));
        assert!(peak(&close[..ms(22)]) < peak(&close[ms(80)..]));
        assert!(open.len() < ms(440) && close.len() < ms(650) && peak(&close[ms(384)..]) > 0.009);
    }

    #[test]
    fn sniper_overlap_leaves_room_for_music_at_maximum_volume() {
        use invasion::ImpactSound::{Dirt, Masonry};
        let sounds = |gain| {
            [
                shot(gain, false, 2),
                confirmation(false, gain, 0),
                confirmation(true, gain, 0),
                surface(Dirt, gain),
                surface(Masonry, gain),
                bolt(false, gain),
                bolt(true, gain),
            ]
        };
        let full = sounds(0.54);
        for ((loud, soft), muted) in full.iter().zip(sounds(0.24)).zip(sounds(0.)) {
            assert_eq!(loud[0], 0.);
            assert_eq!(loud.last(), Some(&0.));
            assert!(loud.iter().all(|x| x.is_finite()));
            assert!(peak(loud) > peak(&soft) && peak(&soft) > 0.);
            assert_eq!(peak(&muted), 0.);
        }
        // Validate the actual offsets rather than summing independent
        // peaks that occur hundreds of milliseconds apart.
        for room in [true, false] {
            for dt in [0, 12, 91, 162, 281, 590, 742] {
                let mut mix = vec![0.; ms(2200)];
                let bang = shot(0.54, room, 1);
                for base in [0, 900] {
                    for (at, cue) in [(0, &bang), (dt, &full[2]), (280, &full[5]), (535, &full[6])]
                    {
                        for (a, b) in mix[ms(base + at)..].iter_mut().zip(cue) {
                            *a += *b;
                        }
                    }
                }
                assert!(peak(&mix) + 0.30 < 1.);
            }
        }
        for action in 1..=3 {
            assert_eq!(peak(&handling(action, 0.)), 0.);
            assert!(peak(&handling(action, 0.54)) < 0.09);
        }
    }
}
