//! Library modes only. The live camera applies pending pitch after tracing
//! the round, so the next round follows the raised (or manually lowered) sight.
use super::*;

#[derive(Default)]
pub(super) struct Burst {
    model: Option<usize>,
    shots: u8,
    hold: f32,
    expected_pitch: Option<f32>,
}

impl Raid {
    pub(in crate::invasion) fn sortie_kick(
        &mut self,
        model: Option<usize>,
        ads: f32,
        roll: f32,
    ) -> bool {
        let Some(run) = &mut self.sortie else {
            return false;
        };
        // Radians per shot at the hip and at full ADS, viewmodel travel,
        // maximum uncompensated pitch. MP7 fires nearly 15 rounds per second.
        let (hip, aimed, travel, limit) = match model {
            Some(12) => (0.0125, 0.0058, 0.074, 0.103), // MP7
            Some(23) => (0.0270, 0.0145, 0.135, 0.190), // AK-47
            Some(24) => (0.0200, 0.0100, 0.110, 0.148), // M4A4
            Some(31) => (0.0830, 0.0280, 0.255, 0.120), // AWP
            _ => return false,
        };
        let b = &mut run.burst;
        if b.model != model || b.hold <= 0. {
            b.shots = 0;
        }
        b.model = model;
        b.shots = b.shots.saturating_add(1);
        b.hold = if model == Some(31) { 0.115 } else { 0.15 };
        let gain = match b.shots {
            1..=2 => 1.,
            3..=6 => 1.12,
            7..=10 => 0.84,
            _ => 0.55,
        };
        let height = self.player_eye_h - self.player_h - street::ground(self.player);
        let stance = if self.player_airborne {
            1.15
        } else {
            1. - 0.26 * ((1.52 - height) / 0.45).clamp(0., 1.)
        };
        let motion = travel * stance;
        self.recoil_z = (self.recoil_z + motion * (0.58 - 0.18 * ads)).min(0.11);
        self.recoil_pitch = (self.recoil_pitch + motion * (0.62 - 0.36 * ads)).min(0.14);
        self.recoil_roll =
            (self.recoil_roll + roll * motion * 0.16 * (1. - 0.75 * ads)).clamp(-0.04, 0.04);

        let pitch = self.player_pitch + self.pending_pitch_kick;
        let headroom = pitch + if self.player_first_person { 1.35 } else { 0.82 };
        let available = limit * stance * (1. - 0.25 * ads) - self.recoil_recover;
        let impulse = (hip + (aimed - hip) * ads) * stance * gain;
        let kick = impulse.min(available.min(headroom).max(0.));
        self.pending_pitch_kick -= kick;
        self.recoil_recover += kick;
        b.expected_pitch = (self.aim_cam_fwd.length_squared() > 0.5).then_some(pitch - kick);
        true
    }

    pub(in crate::invasion) fn recover_sortie_kick(&mut self, dt: f32) -> bool {
        let Some(run) = &mut self.sortie else {
            return false;
        };
        let b = &mut run.burst;
        let Some(model) = b.model else {
            return false;
        };
        // A downward drag has already taken back part of the kick. Do not
        // automatically pull the reticle below the player's point of aim.
        if let Some(expected) = b.expected_pitch {
            let drag = (self.player_pitch - expected).max(0.);
            self.recoil_recover = (self.recoil_recover - drag).max(0.);
        }
        // Spend only the portion of this frame past the burst hold time.
        let elapsed = (dt - b.hold).max(0.);
        b.hold = (b.hold - dt).max(0.);
        let rate = match model {
            31 => 10.,
            12 => 9.,
            _ => 7.5,
        };
        let mut remaining = self.recoil_recover * (-rate * elapsed).exp();
        if remaining < 0.00005 && b.hold <= 0. {
            remaining = 0.;
            *b = Burst::default();
        }
        self.pending_pitch_kick += self.recoil_recover - remaining;
        self.recoil_recover = remaining;
        if b.expected_pitch.is_some() {
            b.expected_pitch = Some(self.player_pitch + self.pending_pitch_kick);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn equipped(id: usize) -> Game {
        let mut g = Game::default();
        g.start_extraction();
        let mut stash = crate::armory::Armory::default();
        stash.guns[id] = 1;
        stash.equip(id);
        let r = &mut g.raid;
        r.apply_kit(stash.issue());
        r.equipped_firearm = Some(WEAPONS[crate::armory::slot(id)]);
        r.player_first_person = true;
        r.player_pitch = -0.06;
        r.player_h = 45.;
        r.player_eye_h = r.player_h + 1.66;
        r.aim_cam_fwd = Vec3::ZERO;
        r.aim_assist = false;
        r.equip_anim = 1.;
        r.ads = 1.;
        r.speed = 0.;
        r.player_airborne = false;
        g
    }

    #[test]
    fn first_round_follows_sight_and_the_next_round_tracks_recoil() {
        for (id, aimed) in [(12, 0.0058), (23, 0.0145), (24, 0.010), (31, 0.028)] {
            let mut g = equipped(id);
            let r = &mut g.raid;
            let kind = r.equipped_firearm.unwrap();
            for i in 0..if id == 31 { 1 } else { 2 } {
                let (eye, dir) = r.aim_ray();
                let target = r.resolve_aim_point(eye, dir).0;
                r.fire_firearm(kind);
                let shot = r.firearm_projs.last().unwrap();
                let actual = shot.vel.normalize();
                let towards_sight = (target - shot.pos).normalize();
                assert!(
                    actual.distance(towards_sight) < 0.0045,
                    "gun {id}, round {i}"
                );
                assert!((dir.y - i as f32 * aimed).abs() < 0.00001);
                let pitch = r.take_pitch_kick();
                assert!((pitch + aimed).abs() < 0.00001);
                r.player_pitch += pitch;
                r.recover_recoil(crate::armory::GUNS[id].interval);
                r.player_pitch += r.take_pitch_kick();
            }
        }
    }

    #[test]
    fn bracing_and_aiming_reduce_climb_and_drag_cancels_auto_return() {
        for id in crate::armory::FIELD_GUNS {
            let mut g = equipped(id);
            let r = &mut g.raid;
            r.aim_cam_fwd = Vec3::Z;
            let mut shot = |height, ads| {
                r.player_eye_h = r.player_h + height;
                assert!(r.sortie_kick(Some(id), ads, 0.));
                let kick = -r.take_pitch_kick();
                // Player exactly counters the camera movement before the next frame.
                r.recover_recoil(0.3);
                assert!(r.take_pitch_kick().abs() < 0.00001);
                kick
            };
            let hip = shot(1.66, 0.);
            let aimed = shot(1.66, 1.);
            let braced = shot(1.07, 1.);
            assert!(hip > aimed && aimed > braced && braced > 0.);
        }
    }

    #[test]
    fn full_auto_plateaus_then_returns_to_zero_at_different_frame_rates() {
        for (id, limit) in [(23, 0.190), (24, 0.148), (12, 0.103)] {
            for hz in [30., 60., 144.] {
                let mut g = equipped(id);
                let r = &mut g.raid;
                r.aim_cam_fwd = Vec3::Z;
                let start = r.player_pitch;
                let frames = (crate::armory::GUNS[id].interval * hz).ceil() as usize;
                for _ in 0..30 {
                    assert!(r.sortie_kick(Some(id), 1., 0.));
                    r.player_pitch += r.take_pitch_kick();
                    for _ in 0..frames {
                        r.recover_recoil(1. / hz);
                        r.player_pitch += r.take_pitch_kick();
                    }
                }
                assert!((start - r.player_pitch - limit * 0.75).abs() < 0.00001);
                for _ in 0..(hz as usize * 2) {
                    r.recover_recoil(1. / hz);
                    r.player_pitch += r.take_pitch_kick();
                }
                assert!((start - r.player_pitch).abs() < 0.00001);
            }
        }
    }
}
