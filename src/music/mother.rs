//! Original mono cues and a 16-beat ostinato for the optional finale.
use super::RATE;
use std::f32::consts::TAU;

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 8388608. - 1.
}
pub(super) fn score() -> Vec<f32> {
    let mut seed = 345;
    let mut air = 0.;
    const ROOTS: [f32; 4] = [55., 51.913, 43.654, 49.];
    (0..RATE * 8)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let beat = (t * 2.) as usize;
            let root = ROOTS[beat / 4];
            let a = t % 0.5;
            let step = t % 0.25;
            let pulse = TAU * root * a;
            let bass = (pulse.sin() + 0.24 * (2. * pulse).sin() + 0.13 * (3. * pulse).sin())
                * (1. - a * 2.).powi(2);
            let octave = if beat % 4 == 3 { 3. } else { 2. };
            let brass = (pulse * octave).sin() * (a * 30.).min(1.) * (1. - a * 2.);
            let kick = (TAU * (43. * a + 2.6 * (1. - (-38. * a).exp()))).sin() * (-14. * a).exp();
            let raw = noise(&mut seed);
            air += 0.28 * (raw - air);
            let drum = if beat % 4 == 2 {
                air * (-13. * a).exp()
            } else {
                0.
            };
            let tick = (raw - air) * (-65. * step).exp();
            0.31 * bass + 0.17 * brass + 0.34 * kick + 0.36 * drum + 0.06 * tick
        })
        .collect()
}
pub(super) fn cue(id: u8, gain: f32) -> Vec<f32> {
    let mut seed = 55;
    let mut air = 0.;
    let len = match id {
        8 => 2.8,
        1 => 1.4,
        2 => 0.74,
        3 => 1.65,
        4 => 1.25,
        5 => 0.37,
        6 => 1.1,
        _ => 0.84,
    };
    (0..(RATE as f32 * len) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let u = t / len;
            let a = TAU * t;
            let raw = noise(&mut seed);
            air += 0.13 * (raw - air);
            let s = match id {
                8 => ((a * (740. - u * 166.) + 0.35 * (a * 9.).sin()).sin() * 0.38 + air) * u,
                1 => {
                    ((a * (108. + u * 92.)).sin() + 0.56 * (a * (163. + u * 138.)).sin()) * u * 0.29
                }
                2 => air * 1.45 + (a * (410. - u * 158.)).sin() * 0.29,
                3 => {
                    let p = a * (77. - u * 19.) + 1.4 * (a * 7.).sin();
                    0.56 * p.sin() + 0.3 * (2.04 * p).sin() + 0.21 * (3.1 * p).sin() + air
                }
                4 => {
                    0.32 * (a * (332. - 120. * u) + 2. * (a * 32.).sin()).sin()
                        + 0.3 * (a * 84.).sin()
                        + 0.8 * air
                }
                5 => (a * (350. - u * 155.)).sin() * 0.44 + 0.55 * raw,
                6 => (a * (248. - u * 104.) + 1.5 * (a * 4.).sin()).sin() * 0.52,
                _ => (a * (70. - 22. * u)).sin() * 0.79 + air * 1.5,
            };
            gain * s.tanh()
                * (t * 125.).min(1.)
                * ((1. - u) * if id == 4 { 8. } else { 1.5 }).min(1.)
        })
        .collect()
}

#[test]
fn score_and_attacks_have_headroom() {
    for clip in std::iter::once(score()).chain((1..=8).map(|n| cue(n, 0.54))) {
        assert!(clip.iter().all(|v| v.abs() < 1.));
        assert!(clip.iter().any(|v| v.abs() > 0.08));
        assert!(clip.last().unwrap().abs() < 0.03);
    }
}
