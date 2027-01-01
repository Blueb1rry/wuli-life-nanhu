//! Trimmed mono field recordings. See docs/NANHU_FOLEY.md for provenance.
//! Bytes are embedded for both native and web builds; no file I/O on a shot.
const RIFLES: [&[u8]; 3] = [
    include_bytes!("../../assets/foley/rifle-a.pcm"),
    include_bytes!("../../assets/foley/rifle-b.pcm"),
    include_bytes!("../../assets/foley/rifle-c.pcm"),
];
pub(super) const HEAVY: &[u8] = include_bytes!("../../assets/foley/heavy.pcm");
pub(super) const SCATTER: &[u8] = include_bytes!("../../assets/foley/scatter.pcm");
pub(super) const BRASS: &[u8] = include_bytes!("../../assets/foley/brass.pcm");
pub(super) const TINK: &[u8] = include_bytes!("../../assets/foley/tink.pcm");
pub(super) const SLAP: &[u8] = include_bytes!("../../assets/foley/slap.pcm");
pub(super) const THUMP: &[u8] = include_bytes!("../../assets/foley/thump.pcm");
pub(super) const RUBBLE: &[u8] = include_bytes!("../../assets/foley/rubble.pcm");

pub(super) fn rifle(variant: u16) -> &'static [u8] {
    RIFLES[variant as usize % RIFLES.len()]
}

pub(super) fn effect_gain(gain: f32) -> f32 {
    let gain = gain.clamp(0., 0.54);
    1.5 * gain / (0.27 + gain)
}

// Leave headroom for the soundtrack (0.30) and simultaneous cues. Scale
// the entire waveform together so the sharp attack never hard-clips.
pub(super) fn level(mut pcm: Vec<f32>, gain: f32, ceiling: f32) -> Vec<f32> {
    let fade = (super::RATE * 6 / 1000) as f32;
    let end = pcm.len() - 1;
    let mut peak = 0.001_f32;
    for (i, x) in pcm.iter_mut().enumerate() {
        *x *= (i as f32 / 9.).min(1.) * ((end - i) as f32 / fade).min(1.);
        peak = peak.max(x.abs());
    }
    let scale = ceiling * effect_gain(gain) / peak;
    for x in &mut pcm {
        *x *= scale;
    }
    pcm
}

// Linear sample-rate conversion with little-endian reads. The output mix
// uses 24 kHz everywhere. A short ramp prevents clicks after trimming.
pub(super) fn recording(bytes: &[u8], rate: f32, gain: f32) -> Vec<f32> {
    let (pcm, tail) = bytes.as_chunks::<2>();
    debug_assert!(tail.is_empty() && pcm.len() > 1 && (0.25..=4.).contains(&rate));
    let len = (pcm.len() as f32 / rate).round() as usize;
    let mut out = vec![0.; len];
    if gain > 0. {
        mix(&mut out, bytes, rate, gain);
    }
    out
}
pub(super) fn mix(out: &mut [f32], bytes: &[u8], rate: f32, gain: f32) {
    let frames = bytes.as_chunks::<2>().0;
    let len = out.len().min((frames.len() as f32 / rate).round() as usize);
    for (i, sample) in out.iter_mut().take(len).enumerate() {
        let at = (i as f32 * rate).min((frames.len() - 1) as f32);
        let j = at as usize;
        let a = i16::from_le_bytes(frames[j]) as f32;
        let b = i16::from_le_bytes(frames[(j + 1).min(frames.len() - 1)]) as f32;
        let ramp = (i as f32 / 6.).min(1.) * ((len - 1 - i) as f32 / 96.).min(1.);
        *sample += (a + (b - a) * (at - j as f32)) * (gain / 32768.) * ramp;
    }
}

pub(super) fn impact(surface: super::invasion::ImpactSound, gain: f32) -> Vec<f32> {
    use super::invasion::ImpactSound::*;
    let gain = gain.clamp(0., 0.54);
    match surface {
        Dirt => recording(THUMP, 0.91, 0.29 * gain),
        Masonry => recording(RUBBLE, 1.14, 0.43 * gain),
        Target => recording(SLAP, 0.87, 0.38 * gain),
        Blast => recording(SCATTER, 0.73, 0.78 * gain),
    }
}

// Three different wet transients. A normal hit resolves before the next
// MP7 round. A defeat has a second, longer splash. No game RNG consumed.
pub(super) fn hit(killed: bool, gain: f32, take: usize) -> Vec<f32> {
    let (bank, peak): (&[u8], f32) = if killed {
        (include_bytes!("../../assets/foley/plaza/kill.pcm"), 0.19)
    } else {
        (include_bytes!("../../assets/foley/plaza/hit.pcm"), 0.158)
    };
    let stride = bank.len() / 3;
    let start = (take % 3) * stride;
    level(recording(&bank[start..start + stride], 1., 1.), gain, peak)
}

#[test]
fn splashes_rotate_and_leave_room_between_rounds() {
    for killed in [true, false] {
        let clips = [0, 1, 2].map(|i| hit(killed, 0.24, i));
        for (i, clip) in clips.iter().enumerate() {
            assert!(!clips[..i].contains(clip));
            assert_eq!(clip, &hit(killed, 0.24, i + 3));
            assert_eq!((clip[0], clip.last().copied()), (0., Some(0.)));
            assert!(hit(killed, 0., i).iter().all(|v| *v == 0.));
            assert!(clip.iter().all(|v| v.abs() < 0.15));
            assert!(clip.iter().any(|v| v.abs() > 0.1));
            assert_eq!(clip.len(), if killed { 277 * 24 } else { 80 * 24 });
        }
    }
}

#[test]
fn field_clips_do_not_click_or_leak_when_muted() {
    for src in [
        HEAVY,
        SCATTER,
        BRASS,
        TINK,
        SLAP,
        THUMP,
        RUBBLE,
        rifle(0),
        rifle(1),
        rifle(2),
    ] {
        for rate in [0.75, 1., 1.29] {
            let samples = recording(src, rate, 0.48);
            assert_eq!(samples.first(), Some(&0.));
            assert_eq!(samples.last(), Some(&0.));
            assert!(samples.iter().any(|s| s.abs() > 0.16));
            assert!(samples.iter().all(|s| s.abs() <= 0.48));
            assert!(recording(src, rate, 0.).iter().all(|&s| s == 0.));
        }
    }
}
