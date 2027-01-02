//! Mass changes displacement, while guard belongs to a single boss.
//! Both are transient. Checkpoints are only taken between assaults.
use super::*;

const OPEN_TIME: f32 = 4.;
const MAX_ASSIST: f32 = 0.65;

#[derive(Default)]
pub(super) struct Guard {
    stress: f32,
    open: f32,
    // Fraction of maximum health recently removed by automatic fire.
    // Shared by every tower, including pollen and book ricochets.
    spent: f32,
    // Independent expiry avoids refreshing a strong debuff from a weaker field.
    pollen: [f32; 5],
    pollen_cd: f32,
}

impl Guard {
    pub(super) fn tick(&mut self, dt: f32, relaxed: bool) {
        for left in &mut self.pollen {
            *left = (*left - dt).max(0.);
        }
        self.open = (self.open - dt).max(0.);
        let recovery = if relaxed { 0.045 } else { 0.022 };
        self.spent = (self.spent - dt * recovery).max(0.);
    }

    fn assist(&mut self, amount: f32) {
        if self.open == 0. && self.stress < MAX_ASSIST {
            self.stress = (self.stress + amount).min(MAX_ASSIST);
        }
    }
}

impl Runner {
    // Several overlapping beds have only one pulse clock per target.
    pub(super) fn pollinate(&mut self, level: u8, dt: f32) -> Option<f32> {
        if self.guard.pollen_cd > 0. {
            self.guard.pollen_cd -= dt;
        }
        if level == 0 {
            self.guard.pollen_cd = self.guard.pollen_cd.max(0.);
            return None;
        }
        let i = usize::from(level.min(5) - 1);
        self.guard.pollen[i] = (2. + i as f32).min(4.);
        if self.guard.pollen_cd > 0.00001 {
            return None;
        }
        self.guard.pollen_cd = (self.guard.pollen_cd + 1.).max(0.);
        Some([6., 10., 15., 20., 25.][i])
    }

    fn pollen_factor(&self) -> f32 {
        self.guard
            .pollen
            .iter()
            .rposition(|&left| left > 0.)
            .map_or(0., |i| [0.15, 0.25, 0.35, 0.4, 0.45][i])
            * if self.troop == Troop::Boss { 0.5 } else { 1. }
    }

    pub(super) fn outgoing(&self) -> f32 {
        1. - self.pollen_factor()
    }

    pub(super) fn incoming(&self) -> f32 {
        1. + self.pollen_factor()
    }

    // Ratios relative to a regular runner.
    pub(super) fn mass(&self) -> f32 {
        match self.troop {
            Troop::Scout => 0.7,
            Troop::Regular => 1.,
            Troop::Medic => 1.2,
            Troop::Sniper => 1.5,
            Troop::Heavy => 3.,
            Troop::Boss => 10.,
        }
    }

    pub(super) fn transportable(&self) -> bool {
        self.resolve >= 0. && self.mass() < 3. && self.step > 0
    }

    pub(super) fn pace_factor(&self) -> f32 {
        if self.slow <= 0. {
            return 1.;
        }
        let effect = match self.troop {
            Troop::Scout | Troop::Regular => 1.,
            Troop::Medic => 0.9,
            Troop::Sniper => 0.8,
            Troop::Heavy => 0.5,
            Troop::Boss => 0.1,
        };
        1. - 0.55 * effect
    }

    pub(super) fn hold_factor(&self) -> f32 {
        if self.resolve < 0. {
            return 0.;
        }
        match self.troop {
            Troop::Heavy => 0.4,
            Troop::Boss if self.guard.open > 0. => 0.25,
            Troop::Boss => 0.,
            _ => 1.,
        }
    }

    pub(super) fn tower_control(&mut self, push: f32, hold: f32) -> bool {
        if self.troop == Troop::Boss {
            self.guard.assist((push + hold) * 0.045);
        }
        let factor = self.hold_factor();
        if factor == 0. {
            return false;
        }
        let push = if self.troop == Troop::Boss {
            0.
        } else {
            push / self.mass()
        };
        self.recoil = self.recoil.max(push);
        self.delay = self.delay.max(hold * factor);
        push > 0. || hold > 0.
    }

    pub(super) fn guard_meter(&self) -> (f32, bool) {
        if self.guard.open > 0. {
            (self.guard.open / OPEN_TIME, true)
        } else {
            (1. - self.guard.stress, false)
        }
    }

    pub(super) fn tower_damage(
        &mut self,
        power: f32,
        level: u8,
        max_hp: f32,
        wave: u32,
        relaxed: bool,
    ) -> f32 {
        if !matches!(self.troop, Troop::Heavy | Troop::Boss) || self.guard.open > 0. {
            return power;
        }
        // Each missing penetration tier leaves some damage, even late on.
        // The relaxed setting keeps ordinary armor within the initial tiers.
        let tier: u8 = match wave {
            0..=4 => 1,
            5..=9 => 2,
            10..=19 => 3,
            20..=29 => 4,
            _ => 5,
        };
        let tier = if relaxed { tier.min(3) } else { tier };
        let gap = tier.saturating_sub(level);
        let penetrating = power / (1. + 0.6 * gap as f32);
        if self.troop == Troop::Heavy {
            return penetrating;
        }

        // Armored, brood and mother encounters change the shield efficiency.
        let incoming = match wave % 40 {
            10 => 0.5,
            20 => 0.8,
            0 => 0.65,
            _ => 1.,
        };
        let burst = if relaxed { 0.13 } else { 0.06 };
        let available = (burst - self.guard.spent).max(0.);
        let spent = (penetrating / max_hp.max(1.)).min(available);
        self.guard.spent += spent;
        // The shield absorbs the impact before the encounter's health
        // multiplier. Armored captains can still be softened by a barrage.
        self.guard.assist(spent * 3.);
        spent * max_hp * incoming
    }

    fn player_damage(&mut self, power: f32, max_hp: f32, wave: u32) -> f32 {
        if self.troop != Troop::Boss || power <= 0. {
            return power;
        }
        if self.guard.open > 0. {
            return power * 1.35;
        }
        let threshold = match wave % 40 {
            10 => 0.32,
            20 => 0.38,
            0 => 0.42,
            _ => 0.30,
        };
        self.guard.stress += power / (max_hp * threshold).max(1.);
        if self.guard.stress >= 1. {
            self.guard.stress = 0.;
            self.guard.open = OPEN_TIME;
            // Breaking the shield interrupts a capture once. Respect the same
            // short immunity window as any other action during chain stuns.
            if self.resolve >= 0. {
                self.delay = self.delay.max(0.85);
                self.capture = 0.;
                self.windup = 0.;
                self.recover = 0.;
            }
        }
        power
    }
}

impl Raid {
    pub(in crate::invasion) fn guard_player_damage(&mut self, idx: usize, power: f32) -> f32 {
        let Some(d) = self.sortie.as_mut().and_then(|s| s.defense.as_mut()) else {
            return power;
        };
        let Some(f) = self.mini_frogs.get(idx) else {
            return power;
        };
        if f.hp <= 0. {
            return power;
        }
        let Some(r) = d.runners.iter_mut().find(|r| r.id == f.id) else {
            return power;
        };
        let power = power * r.incoming();
        if power > 0. && d.wave > 1 {
            r.detour.alert();
        }
        if d.counter && r.troop == Troop::Boss {
            if self.player.distance_squared(f.pos) > command::SHIELD_RADIUS.powi(2) {
                return 0.;
            }
            return r.player_damage(power, f.max_hp, 40);
        }
        r.player_damage(power, f.max_hp, d.wave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(troop: Troop) -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        d.begin();
        let mut actors = Vec::new();
        let mut next = 1;
        d.spawn(0., &mut actors, &mut next);
        d.pending = 0;
        d.wave = 10;
        d.runners[0].troop = troop;
        d.runners[0].step = 1;
        let f = &mut actors[0];
        f.pos = pt(0., -120.);
        f.elite = matches!(troop, Troop::Heavy | Troop::Boss);
        f.hp = 1000.;
        f.max_hp = f.hp;
        (d, actors)
    }

    #[test]
    fn strongest_bed_wins_one_pulse_and_weaker_pollen_cannot_refresh_it() {
        for levels in [[1, 3, 2], [3, 2, 1]] {
            let (mut d, mut actors) = lane(Troop::Regular);
            for lv in levels {
                let mut bed = Tower::new(4, actors[0].pos, 0.);
                bed.level = lv;
                d.towers.push(bed);
            }
            let hits = d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
            assert_eq!(hits, vec![(actors[0].id, 15.)]);
            assert_eq!(d.runners[0].slow, 0.);
            assert_eq!(d.runners[0].outgoing(), 0.65);
            assert_eq!(d.runners[0].incoming(), 1.35);
            d.towers.retain(|b| b.level == 1);
            assert!(
                d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.)
                    .is_empty()
            );
            assert_eq!(d.runners[0].outgoing(), 0.65);
            for _ in 0..40 {
                d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
            }
            assert_eq!(d.runners[0].outgoing(), 0.85);
            d.towers.clear();
            for _ in 0..21 {
                d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
            }
            assert_eq!(d.runners[0].outgoing(), 1.);
        }
    }

    #[test]
    fn pollen_multiplies_personal_damage_and_halves_the_modifier_for_captains() {
        let mut game = Game::default();
        game.start_extraction();
        let raid = &mut game.raid;
        for (troop, bonus) in [(Troop::Regular, 0.25), (Troop::Boss, 0.125)] {
            let (mut d, actors) = lane(troop);
            d.runners[0].pollinate(2, 0.);
            assert_eq!(d.runners[0].outgoing(), 1. - bonus);
            raid.sortie.as_mut().unwrap().defense = Some(d);
            raid.mini_frogs = actors;
            assert_eq!(raid.guard_player_damage(0, 100.), 100. * (1. + bonus));
        }
    }

    #[test]
    fn mass_changes_shoves_and_slow_without_hiding_normal_controls() {
        let [scout, regular, heavy, boss] =
            [Troop::Scout, Troop::Regular, Troop::Heavy, Troop::Boss].map(|troop| {
                let mut r = Runner {
                    troop,
                    step: 1,
                    slow: 1.,
                    ..Default::default()
                };
                r.tower_control(1., 1.);
                r
            });
        assert!(scout.recoil > regular.recoil && regular.recoil > heavy.recoil);
        assert_eq!(regular.recoil, 1.);
        assert_eq!(regular.delay, 1.);
        assert!(regular.transportable() && scout.transportable());
        assert!(!heavy.transportable() && !boss.transportable());
        assert!(regular.pace_factor() < heavy.pace_factor());
        assert!(heavy.pace_factor() < boss.pace_factor());
        assert!(boss.pace_factor() > 0.94 && boss.pace_factor() < 1.);
        assert!(heavy.delay > 0. && heavy.delay < regular.delay);
        assert_eq!((boss.delay, boss.recoil), (0., 0.));
    }

    #[test]
    fn broadcast_food_wind_and_transport_respect_the_captain() {
        let (mut d, mut actors) = lane(Troop::Boss);
        let p = actors[0].pos;
        for k in [0, 2, 3, 5, 6, 8, 9, 10] {
            let mut b = Tower::new(k, p - Vec2::Y, 0.);
            b.level = 5;
            d.towers.push(b);
        }
        d.runners[0].windup = 0.6;
        d.runners[0].capture = 1.;
        d.broadcast(&actors);
        d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
        let r = &d.runners[0];
        assert_eq!(actors[0].pos, p);
        assert_eq!((r.recoil, r.delay, r.windup, r.capture), (0., 0., 0.6, 1.));
        assert!(r.slow > 0. && r.guard_meter().0 < 1.);
        assert!(!r.guard_meter().1);
    }

    #[test]
    fn upgraded_books_cross_late_armor_and_relaxed_stays_accessible() {
        let (mut d, _) = lane(Troop::Heavy);
        let r = &mut d.runners[0];
        let damage =
            |r: &mut Runner, wave, level, relaxed| r.tower_damage(26., level, 1000., wave, relaxed);
        assert_eq!(damage(r, 3, 1, false), 26.);
        let low = damage(r, 35, 1, false);
        let mid = damage(r, 35, 3, false);
        assert!(low > 0. && low < mid && mid < 26.);
        assert_eq!(damage(r, 35, 5, false), 26.);
        assert_eq!(damage(r, 35, 3, true), 26.);
        assert_eq!(damage(r, u32::MAX, 5, false), 26.);
    }

    #[test]
    fn stacked_books_and_pollen_share_one_shield_until_a_player_breaks_it() {
        let (mut d, mut actors) = lane(Troop::Boss);
        let p = actors[0].pos;
        for k in [1, 4].into_iter().cycle().take(64) {
            let mut b = Tower::new(k, p, 0.);
            b.level = 5;
            d.towers.push(b);
        }
        let mut total = 0.;
        for _ in 0..100 {
            let ticks = d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
            total += ticks.iter().map(|(_, amount)| amount).sum::<f32>();
        }
        // Wave 10 armor halves automatic fire, even with 64 overlapping towers.
        assert!(total > 100. && total <= 141., "{total}");
        let r = &mut d.runners[0];
        assert!((r.guard_meter().0 - 0.35).abs() < 0.001);
        assert!(!r.guard_meter().1);
        r.windup = 0.75;
        r.capture = 1.3;
        assert_eq!(r.player_damage(115., 1000., 10), 115.);
        assert_eq!(r.guard_meter(), (1., true));
        assert_eq!((r.windup, r.capture), (0., 0.));
        assert!(r.delay > 0.);
        assert_eq!(r.player_damage(100., 1000., 10), 135.);
        assert_eq!(r.tower_damage(58., 5, 1000., 10, false), 58.);
        r.guard.tick(OPEN_TIME, false);
        assert_eq!(r.guard_meter(), (1., false));
        assert_eq!(r.player_damage(100., 1000., 10), 100.);
        assert!(r.tower_damage(58., 5, 1000., 10, false) < 58.);
    }

    #[test]
    fn personal_hits_can_break_alone_and_do_not_count_tower_hits_twice() {
        let (d, actors) = lane(Troop::Boss);
        let mut game = Game::default();
        game.start_extraction();
        let raid = &mut game.raid;
        raid.sortie.as_mut().unwrap().defense = Some(d);
        raid.mini_frogs = actors;
        let meter = |raid: &Raid| {
            raid.sortie
                .as_ref()
                .unwrap()
                .defense
                .as_ref()
                .unwrap()
                .runners[0]
                .guard_meter()
        };
        assert!(!raid.apply_mini_frog_damage(0, 12.));
        assert_eq!(meter(raid), (1., false));
        raid.stagger_from_blade(0, true);
        assert!(raid.sortie.as_ref().unwrap().blade_staggers.is_empty());
        assert!(!raid.damage_mini_frog(0, 310.));
        assert!(!meter(raid).1);
        assert!(!raid.damage_mini_frog(0, 11.));
        assert!(meter(raid).1);
        assert!(!raid.damage_mini_frog(0, 100.));
        assert_eq!(raid.mini_frogs[0].hp, 532.);
    }

    fn stacked_line(wave: u32) -> Defense {
        let mut d = Defense::new();
        d.cash = 100_000;
        d.wave = wave - 1;
        d.bonuses[8] = 2;
        for _ in 0..5 {
            d.quick(0);
        }
        for _ in 0..8 {
            for lane in 0..2 {
                d.place(1, site(1, lane), PI);
            }
            for _ in 1..5 {
                d.quick(1);
            }
        }
        assert_eq!(d.towers.len(), 18);
        assert!(d.towers.iter().all(|b| b.level == 5));
        d.launch();
        d
    }

    #[test]
    fn wave_ten_stacked_library_needs_a_player_to_break_the_captain() {
        // Use the actual gate and book presets. Isolate the spawned captain
        // so other units cannot absorb books or interrupt his march. The
        // active run scripts body hits at the weapon cadence until one break.
        let gun = crate::armory::GUNS
            .iter()
            .find(|g| g.name == "AK-47")
            .unwrap();
        for active in [false, true] {
            let mut game = Game::default();
            game.start_extraction();
            let raid = &mut game.raid;
            raid.player = pt(50., -124.);
            raid.mini_frogs.clear();
            let mut d = stacked_line(10);
            for _ in 0..24 {
                d.spawn(0.5, &mut raid.mini_frogs, &mut raid.next_entity_id);
                if d.runners.iter().any(|r| r.troop == Troop::Boss) {
                    break;
                }
            }
            d.runners.retain(|r| r.troop == Troop::Boss);
            assert_eq!(d.runners.len(), 1);
            raid.mini_frogs.retain(|f| f.id == d.runners[0].id);
            d.pending = 0;
            raid.sortie.as_mut().unwrap().defense = Some(d);
            let initial = raid.mini_frogs[0].hp;
            let dt = 1. / 60.;
            let mut next = 0.;
            let mut hits = 0;
            let mut broken = false;
            let mut entered = false;
            let mut elapsed = 0.;
            for step in 0..3600 {
                elapsed = step as f32 * dt;
                let f = raid.mini_frogs[0];
                entered |= hall::inside(f.pos);
                if active && !broken && f.pos.y >= -137. && elapsed >= next && hits < gun.mag {
                    hits += 1;
                    next = elapsed + gun.interval;
                    assert!(!raid.damage_mini_frog(0, gun.damage));
                }
                raid.advance_defense(dt, None, 80);
                let d = raid.sortie.as_ref().unwrap().defense.as_ref().unwrap();
                broken |= d.runners.iter().any(|r| r.guard_meter().1);
                if d.breached || raid.mini_frogs.is_empty() {
                    break;
                }
            }
            let control = raid.sortie.as_ref().unwrap().defense.as_ref().unwrap().hp;
            let hp = raid.mini_frogs.first().map_or(0., |f| f.hp);
            println!(
                "wave 10, active {active}, {elapsed:.2}s, scripted hits {hits}, hp {hp:.1}/{initial:.1}, entered {entered}, control {control:.0}, broken {broken}"
            );
            assert_eq!(broken, active);
            assert_ne!(entered, active);
            assert_eq!(raid.mini_frogs.is_empty(), active);
            assert_eq!(control == 100., active);
        }
    }

    #[test]
    fn full_assault_stacked_library_tracks_the_roster_and_player_breaks() {
        // Release the entire standard roster at its normal cadence. The player
        // stays on the north landing. Only the active case injects body hits,
        // at the AK interval and only until the first break. No reset, healing,
        // scripted kills of escorts, additional towers or control inputs.
        let gun = crate::armory::GUNS
            .iter()
            .find(|g| g.name == "AK-47")
            .unwrap();
        for wave in [10, 20] {
            let total = Defense::count_for(wave);
            for active in [false, true] {
                let mut game = Game::default();
                game.start_extraction();
                let raid = &mut game.raid;
                raid.player = library::CENTER + pt(0., library::NORTH_LANDING_Z);
                raid.player_h = floor(raid.player);
                raid.player_eye_h = raid.player_h + 1.64;
                raid.mini_frogs.clear();
                let mut d = stacked_line(wave);
                // Two normal book ricochets for the groups behind the captain.
                d.bonuses[1] = 2;
                raid.sortie.as_mut().unwrap().defense = Some(d);
                let mut entered = std::collections::BTreeSet::new();
                let mut boss_id = None;
                let mut broken = false;
                let mut hits = 0;
                let mut next = 0.;
                let dt = 1. / 60.;
                let mut elapsed = 0.;
                for step in 0..(180 * 60) {
                    elapsed = step as f32 * dt;
                    if active
                        && !broken
                        && hits < gun.mag
                        && elapsed >= next
                        && let Some(i) = raid
                            .mini_frogs
                            .iter()
                            .position(|f| Some(f.id) == boss_id && f.pos.y >= -137.)
                    {
                        raid.damage_mini_frog(i, gun.damage);
                        hits += 1;
                        next = elapsed + gun.interval;
                    }
                    raid.advance_defense(dt, None, 80);
                    raid.time += dt;
                    let d = raid.sortie.as_ref().unwrap().defense.as_ref().unwrap();
                    if let Some(r) = d.runners.iter().find(|r| r.troop == Troop::Boss) {
                        boss_id = Some(r.id);
                        broken |= r.guard_meter().1;
                    }
                    for f in &raid.mini_frogs {
                        if hall::inside(f.pos) {
                            entered.insert(f.id);
                        }
                    }
                    assert_eq!(
                        raid.mini_frogs_defeated + raid.mini_frogs.len() + d.pending,
                        total
                    );
                    if d.hp <= 0. || raid.life <= 0. || raid.mini_frogs_defeated == total {
                        break;
                    }
                }
                let d = raid.sortie.as_ref().unwrap().defense.as_ref().unwrap();
                let defeated = raid.mini_frogs_defeated;
                let leader = boss_id.expect("captain was never deployed");
                let boss_hp = raid
                    .mini_frogs
                    .iter()
                    .find(|f| f.id == leader)
                    .map_or(0., |f| f.hp);
                println!(
                    "full wave {wave}, active {active}, {elapsed:.2}s, scripted hits {hits}, eliminated {defeated}/{total}, pending {}, entered {}, boss entered {}, boss hp {boss_hp:.1}, control {:.0}, life {:.0}, broken {broken}",
                    d.pending,
                    entered.len(),
                    entered.contains(&leader),
                    d.hp,
                    raid.life
                );
                assert!(
                    d.hp <= 0. || raid.life <= 0. || defeated == total,
                    "stalled at wave {wave}"
                );
                assert_eq!(hits > 0, active);
                assert_eq!(broken, active);
            }
        }
    }
}
