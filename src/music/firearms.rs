//! Original field mixes for the solo modes. See docs/FIELD_AUDIO.md.
//! The same little-endian mono PCM is embedded on native and web.
use super::{RATE, foley, sniper};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GunCue {
    Draw,
    Inspect,
    Reach,
    Eject,
    Stow,
    Retrieve,
    Insert,
    Touch,
    Pull,
    Chamber,
    BoltOpen,
    Casing,
    BoltClose,
    Settle,
    AimIn,
    AimOut,
    DryFire,
}

impl GunCue {
    /// Time from the sample start to the contact the animator keyed.
    /// Soft gestures without a precise contact start on the gesture itself.
    pub(crate) fn lead_ms(self, id: usize) -> usize {
        use GunCue::*;
        match (self, id) {
            (Eject, 23) => 27,
            (Eject, 24) => 34,
            (Eject, 12) => 28,
            (Eject, 31) => 53,
            (Insert, _) => 118,
            (Touch, _) => 15,
            (Pull, _) => 30,
            (Chamber, 23) | (BoltOpen | BoltClose, _) => 35,
            (Chamber, 24) => 77,
            (Chamber, 12) => 49,
            (Settle, _) => 90,
            _ => 0,
        }
    }
}

fn ms(n: usize) -> usize {
    RATE as usize * n / 1000
}

macro_rules! field {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/foley/field/", $name, ".pcm")).as_slice()
    };
}

// Each bank stores three equal-length takes without headers or padding.
// Decode exactly one. Never interpolate across a take boundary.
fn take(bank: &[u8], variant: u16) -> Vec<f32> {
    let bytes = bank.len() / 3;
    debug_assert_eq!(bank.len() % 6, 0);
    let start = usize::from(variant % 3) * bytes;
    foley::recording(&bank[start..start + bytes], 1., 1.)
}

pub(super) fn heavy(variant: u16) -> Vec<f32> {
    take(field!("awp"), variant)
}

// Pre-rendered diffuse returns from our field takes. The stored PCM omits
// pre-delay. The low level signal was scaled up 6.5x before quantization.
pub(super) fn echo(id: usize, indoors: bool) -> Option<(usize, &'static [u8])> {
    macro_rules! room {
        ($name:literal) => {
            if indoors {
                include_bytes!(concat!("../../assets/foley/echo/", $name, "-hall.pcm")).as_slice()
            } else {
                include_bytes!(concat!("../../assets/foley/echo/", $name, "-plaza.pcm")).as_slice()
            }
        };
    }
    let start = ms(if indoors { 125 } else { 185 });
    Some(match id {
        12 => (start, room!("mp7")),
        23 => (start, room!("ak")),
        24 => (start, room!("m4")),
        31 => (ms(if indoors { 170 } else { 235 }), room!("awp")),
        _ => return None,
    })
}

pub(super) fn report(id: usize, variant: u16) -> Option<(Vec<f32>, f32, f32)> {
    let (bank, peak, send) = match id {
        12 => (field!("mp7"), 0.326, 0.53),
        23 => (field!("ak"), 0.40, 0.76),
        24 => (field!("m4"), 0.366, 0.66),
        25 => (field!("m4s"), 0.19, 0.25),
        _ => return None,
    };
    Some((take(bank, variant), peak, send))
}

// Damped delays run independently of the current frame and never feed
// the next shot. Reuse one scratch buffer for all four diffuse returns.
pub(super) fn ambience(dry: &[f32], out: &mut [f32], indoors: bool, send: f32) {
    let (decay, wet) = if indoors {
        (0.73, 0.157)
    } else {
        (0.61, 0.095)
    };
    let mut line = [0.; 1459];
    for delay in [733, 971, 1153, 1459] {
        let mut h = 0.;
        line[..delay].fill(0.);
        for (i, y) in out.iter_mut().enumerate() {
            let a = &mut line[i % delay];
            h += (*a - h) * 0.41;
            *a = dry.get(i).copied().unwrap_or(0.) - h * decay;
            *y += h * wet * send;
        }
    }
}

pub(super) fn handling(id: usize, cue: GunCue, gain: f32) -> Vec<f32> {
    use GunCue::*;
    if matches!(id, 12 | 23 | 24 | 31) {
        return super::mechanics::handling(id, cue, gain);
    }
    let (out, insert, rack, pace) = match id {
        25 => (field!("m4-out"), field!("m4-in"), field!("m4-rack"), 1.05),
        _ => {
            return sniper::handling(
                match cue {
                    Eject => 2,
                    Insert => 3,
                    _ => 1,
                },
                gain,
            );
        }
    };
    // Preserve magazine timing. The lock transient is edited to 118 ms
    // after the insertion cue for every weapon, independently of pitch.
    let (clip, rate, ceiling) = match cue {
        Eject => (out, 1., 0.106),
        DryFire => (&rack[..ms(72) * 2], pace, 0.068),
        Insert => (insert, 1., 0.126),
        Chamber => (rack, 1., 0.137),
        Draw => (field!("gear"), pace, 0.094),
        Inspect => (field!("check"), pace, 0.071),
        AimIn => (&field!("gear")[..ms(116) * 2], pace * 1.09, 0.052),
        AimOut => (&field!("gear")[ms(143) * 2..], pace * 0.92, 0.045),
        _ => return Vec::new(),
    };
    let mut pcm = foley::recording(clip, rate, 1.);
    // Small movements of the same gun, no full reload while sighting.
    match cue {
        Draw => foley::mix(&mut pcm[ms(62)..], &rack[..ms(61) * 2], 1., 0.52),
        Inspect => foley::mix(&mut pcm[ms(85)..], &out[..ms(77) * 2], 1., 0.31),
        AimIn => foley::mix(&mut pcm, &insert[..ms(69) * 2], 1., 0.14),
        AimOut => foley::mix(&mut pcm, &out[..ms(73) * 2], 0.96, 0.18),
        _ => {}
    }
    foley::level(pcm, gain, ceiling)
}

#[cfg(test)]
mod tests {
    use super::{super::arsenal, *};
    use crate::armory::GUNS;

    fn peak(signal: &[f32]) -> f32 {
        signal.iter().fold(0_f32, |p, x| p.max(x.abs()))
    }

    #[test]
    fn field_takes_rotate_without_recutting_or_losing_the_start_of_the_shot() {
        for id in [12, 23, 24, 25, 31] {
            let render = |round| arsenal::shot(id, 0.54, false, round);
            let takes = [render(0), render(1), render(2)];
            assert_eq!(takes[0], render(3));
            for (i, take) in takes.iter().enumerate() {
                assert!(peak(&take[..ms(8)]) > 0.09, "{} take {i}", GUNS[id].name);
                assert!(takes[..i].iter().all(|previous| previous != take));
            }
            let lock = handling(id, GunCue::Insert, 0.54);
            let contact = lock
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
                .unwrap()
                .0;
            assert!(contact.abs_diff(ms(118)) <= ms(1));
        }
    }

    #[test]
    fn handling_has_distinct_latches_and_silent_edges() {
        use GunCue::*;
        for id in [12, 23, 24, 25, 31] {
            let mut played = Vec::new();
            for cue in [Draw, Inspect, Eject, Insert, Chamber, AimIn, AimOut] {
                let sound = handling(id, cue, 0.54);
                assert!(sound.iter().all(|x| x.is_finite()));
                assert_eq!(sound.first(), Some(&0.));
                assert_eq!(sound.last(), Some(&0.));
                assert!((0.03..0.16).contains(&peak(&sound)));
                assert_eq!(peak(&handling(id, cue, 0.)), 0.);
                assert!(played.iter().all(|p| p != &sound));
                played.push(sound);
            }
        }
    }

    #[test]
    fn voices_have_different_envelopes_at_the_same_playback_rate() {
        // Compare the fraction of late energy. Changing only the master
        // gain cannot make a rifle pass for a short SMG or a bolt action.
        let power = |samples: &[f32]| samples.iter().map(|x| x * x).sum::<f32>();
        let fraction = |id| {
            let mut early = 0.;
            let mut late = 0.;
            for v in 0..6 {
                let pcm = arsenal::shot(id, 0.54, false, v);
                early += power(&pcm[..ms(50)]);
                late += power(&pcm[ms(50)..]);
            }
            late / early
        };
        assert!(fraction(12) < fraction(24));
        assert!(fraction(24) < fraction(23));
        assert!(fraction(23) < fraction(31));
    }

    #[test]
    fn bursts_with_wet_hits_leave_room_for_the_soundtrack() {
        for id in [12, 23, 24, 25] {
            let interval = (GUNS[id].interval * RATE as f32).round() as usize;
            for room in [true, false] {
                let mut mix = vec![0.; ms(2600)];
                for n in 0..16 {
                    let start = n * interval;
                    let shot = arsenal::shot(id, 0.54, room, (15 - n) as u16);
                    let hit = foley::hit(n % 3 == 2, 0.54, n);
                    for (at, clip) in [(start, shot), (start + ms(17), hit)] {
                        for (x, y) in mix[at..].iter_mut().zip(clip) {
                            *x += y;
                        }
                    }
                }
                assert!(peak(&mix) < 0.70, "{} peak {}", GUNS[id].name, peak(&mix));
            }
        }
    }
}
