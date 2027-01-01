//! Blade interrupts share the towers' stun and resistance on defense.
use super::*;

// Even a runner already at the objective gets a full capture window before
// the next blade interrupt. Repeated hits still deal their normal damage.
pub(super) const IMMUNITY: f32 = 2.6;

impl Raid {
    pub(in crate::invasion) fn stagger_from_blade(&mut self, idx: usize, heavy: bool) {
        let (Some(f), Some(s)) = (self.mini_frogs.get_mut(idx), self.sortie.as_mut()) else {
            return;
        };
        // Same local +Z forward as the animated target, including mid-turn.
        let forward = vec2(-f.yaw.sin(), f.yaw.cos());
        let from = (self.player - f.pos).normalize_or_zero();
        if (!heavy && forward.dot(from) > -0.5)
            || s.blade_staggers.iter().any(|&(id, _)| id == f.id)
        {
            return;
        }
        let mut duration: f32 = if heavy { 0.60 } else { 0.46 };
        if let Some(d) = &mut s.defense {
            let Some(r) = d.runners.iter_mut().find(|r| r.id == f.id) else {
                return;
            };
            duration *= r.hold_factor();
            if duration == 0. {
                return;
            }
            r.delay = r.delay.max(duration);
            r.windup = 0.;
            r.recover = 0.;
            r.capture = 0.;
        }
        // Ground the interrupted hop without moving the actor off its route.
        f.hop_phase = 0.;
        f.y = s
            .defense
            .as_ref()
            .map_or(0., |d| assault::vault_height(&d.towers, f.pos));
        s.blade_staggers.push((f.id, duration + IMMUNITY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duel(wave: u32) -> Game {
        let mut g = Game::default();
        g.start_extraction();
        let raid = &mut g.raid;
        let mut d = Defense::new();
        d.begin();
        d.spawn(0., &mut raid.mini_frogs, &mut raid.next_entity_id);
        d.pending = 0;
        let f = &mut raid.mini_frogs[0];
        f.pos = raid.player + Vec2::X * 1.5;
        f.yaw = PI * 0.5;
        f.attack_cd = 0.;
        if wave > 0 {
            d.wave = wave;
            d.runners[0].troop = Troop::Sniper;
            d.runners[0].ranged = true;
            raid.sortie.as_mut().unwrap().defense = Some(d);
        }
        g
    }

    fn runner(raid: &Raid) -> &Runner {
        &raid
            .sortie
            .as_ref()
            .unwrap()
            .defense
            .as_ref()
            .unwrap()
            .runners[0]
    }

    #[test]
    fn back_hit_interrupts_solo_contact_then_allows_a_counterattack() {
        let raid = &mut duel(0).raid;
        let pos = raid.mini_frogs[0].pos;
        let life = raid.life;
        for angle in [PI * 0.5, 0.] {
            raid.mini_frogs[0].yaw = angle;
            raid.stagger_from_blade(0, false);
            assert!(raid.sortie.as_ref().unwrap().blade_staggers.is_empty());
        }
        raid.mini_frogs[0].yaw = -PI * 0.5;
        raid.stagger_from_blade(0, false);
        for _ in 0..4 {
            raid.step_sortie(0.1, Input::default(), 100);
            assert_eq!((raid.mini_frogs[0].pos, raid.life), (pos, life));
            raid.stagger_from_blade(0, true);
        }
        raid.step_sortie(0.1, Input::default(), 100);
        assert!(raid.life < life);
    }

    #[test]
    fn heavy_interrupts_lock_in_both_defense_phases_but_cannot_prevent_relock() {
        for wave in [1, 2] {
            let raid = &mut duel(wave).raid;
            raid.step_sortie(0.05, Input::default(), 100);
            assert!(runner(raid).windup > 0.);
            raid.stagger_from_blade(0, true);
            assert_eq!(runner(raid).windup, 0.);
            let life = raid.life;
            for _ in 0..5 {
                raid.step_sortie(0.1, Input::default(), 100);
                assert_eq!(runner(raid).windup, 0.);
            }
            for _ in 0..18 {
                raid.stagger_from_blade(0, true);
                raid.step_sortie(0.1, Input::default(), 100);
            }
            assert!(raid.life < life);
        }
    }

    #[test]
    fn tower_resistance_protects_the_capture_channel_from_blade_stun() {
        let raid = &mut duel(2).raid;
        let d = raid.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        let r = &mut d.runners[0];
        r.capture = 2.;
        r.resolve = -0.2;
        raid.stagger_from_blade(0, true);
        assert_eq!(runner(raid).capture, 2.);
        let d = raid.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        d.runners[0].resolve = 0.;
        raid.stagger_from_blade(0, true);
        assert_eq!(runner(raid).capture, 0.);
        assert!(runner(raid).delay > 0.);
    }
}
