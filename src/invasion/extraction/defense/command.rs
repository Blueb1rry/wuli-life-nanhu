//! Wave leaders. Effects live only during combat. A broken guard suppresses
//! the whole command aura. Reinforcements never create extra scoreable actors.
use super::*;
// Face the plaza from the paved apron, clear of the court lettering.
pub(super) const COURT: Vec2 = Vec2::new(0., crate::boxue::COURT + 14.);
pub(super) const SHIELD_RADIUS: f32 = 48.;

impl Raid {
    // Before the optional finale, an idle figure watches from the roof of
    // the Boxue arch. Reuse the resident mesh slot on non-leader waves and
    // keep this landmark out of hit tests, drops and the enemy count.
    pub(in crate::invasion) fn lookout(&self) -> Option<frog::FrogRig> {
        let d = self.sortie.as_ref()?.defense.as_ref()?;
        if d.counter || d.break_time > 0. || self.finished() {
            return None;
        }
        let mut rig = self.frog_rig();
        rig.pos = pt(0., crate::boxue::SCREEN_Z - 3.);
        rig.total_scale = 0.39;
        let pivot = rig.scale_pivot();
        rig.bob = 0.11 * (self.time * 1.5).sin();
        rig.origin = pivot + Vec3::Y * ((28.36 - pivot.y) / rig.total_scale + rig.bob);
        rig.yaw = 0.13 * (self.time * 0.47).sin();
        rig.walk_weight = 0.;
        rig.body_pitch = 0.12;
        rig.hand_l = vec3(-9., 8., 3.);
        rig.hand_r = vec3(9., 8., 3.);
        rig.blink = self.time % 4.0 < 0.1;
        rig.laughing = d.wave >= 10;
        rig.enraged = d.wave >= 20;
        Some(rig)
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    #[default]
    Rally,
    Armour,
    Jam,
    Brood,
    Rush,
    Twins,
    Siege,
    Queen,
}

fn order(wave: u32) -> Order {
    match wave % 40 {
        10 => Order::Armour,
        15 => Order::Jam,
        20 => Order::Brood,
        25 => Order::Rush,
        30 => Order::Twins,
        35 => Order::Siege,
        0 => Order::Queen,
        _ => Order::Rally,
    }
}

pub(super) fn title(wave: u32) -> &'static str {
    match order(wave) {
        Order::Rally => "先锋队长",
        Order::Armour => "重甲统领",
        Order::Jam => "干扰工程师",
        Order::Brood => "母体前锋",
        Order::Rush => "暴走先锋",
        Order::Twins => "双子统领",
        Order::Siege => "破阵先锋",
        Order::Queen => "奶蛙之母",
    }
}

pub(super) fn health(wave: u32, relaxed: bool) -> f32 {
    if relaxed {
        return 420.;
    }
    match order(wave) {
        Order::Armour => 590.,
        Order::Brood | Order::Siege => 660.,
        Order::Queen => 920.,
        _ => 420.,
    }
}

#[derive(Default)]
pub(super) struct Command {
    id: Option<u32>,
    partner: Option<u32>,
    paired: bool,
    order: Order,
    pos: Vec2,
    elapsed: f32,
    fraction: f32,
    broken: bool,
    phase: u8,
    relaxed: bool,
    burst: usize,
}

impl Command {
    fn active(&self) -> bool {
        self.id.is_some() && !self.broken
    }
    fn jamming_radius(&self) -> f32 {
        if self.relaxed { 9. } else { 15. }
    }
    fn jamming_order(&self) -> bool {
        matches!(self.order, Order::Jam | Order::Siege)
            || self.order == Order::Queen && self.phase >= 1
    }
    fn jamming(&self) -> bool {
        self.active()
            && self.jamming_order()
            && self.elapsed % 7. >= if self.relaxed { 5.8 } else { 4.5 }
    }
    pub(super) fn jammed(&self, at: Vec2) -> bool {
        self.jamming() && at.distance_squared(self.pos) < self.jamming_radius().powi(2)
    }

    pub(super) fn haste(&self, pos: Vec2, id: u32) -> f32 {
        if !self.active() {
            return 1.;
        }
        let boost = match self.order {
            Order::Twins
                if self.partner.is_some() && (self.id == Some(id) || self.partner == Some(id)) =>
            {
                0.32
            }
            Order::Rush if self.phase >= 1 && self.id == Some(id) => 0.58,
            Order::Rally | Order::Siege | Order::Queen
                if pos.distance_squared(self.pos) < 16. * 16. =>
            {
                0.21
            }
            _ => 0.,
        };
        1. + boost * if self.relaxed { 0.5 } else { 1. }
    }

    pub(super) fn deployment_gap(&mut self, normal: f32) -> f32 {
        if self.burst == 0 || !self.active() || self.relaxed {
            return normal;
        }
        self.burst -= 1;
        normal.min(0.16)
    }

    fn effect(&self) -> &'static str {
        if self.broken {
            return "破韧 · 集中火力";
        }
        if self.jamming() {
            return "干扰中 · 近处工事停机";
        }
        if self.jamming_order() && self.elapsed % 7. > 3. {
            return "即将干扰工事";
        }
        match self.order {
            Order::Armour => "重甲 · 射击破韧",
            Order::Twins if self.partner.is_some() => "双路加速 · 先打金环护卫",
            Order::Twins => "护卫离队",
            Order::Jam => "干扰充能",
            Order::Brood | Order::Queen if self.phase >= 1 => "召集援军",
            Order::Brood | Order::Queen => "守住两路",
            Order::Rush if self.phase >= 1 => "暴走加速",
            Order::Rush => "半血暴走",
            _ => "周围先锋加速",
        }
    }
}

impl Defense {
    // Run once per update, not once per building. Tracking IDs rather than
    // array slots keeps the correct partner after a kill swaps the last actor.
    pub(super) fn command_step(&mut self, dt: f32, actors: &mut [MiniFrog]) {
        let Some(boss) = self.runners.iter().find(|r| r.troop == Troop::Boss) else {
            self.command = Command::default();
            return;
        };
        let Some(f) = actors.iter().find(|f| f.id == boss.id && f.hp > 0.) else {
            self.command = Command::default();
            return;
        };
        let state = &mut self.command;
        state.id = Some(boss.id);
        state.pos = f.pos;
        state.order = if self.counter {
            Order::Queen
        } else {
            order(self.wave)
        };
        state.relaxed = self.relaxed;
        state.fraction = (f.hp / f.max_hp).clamp(0., 1.);
        state.broken = boss.guard_meter().1;
        if state.broken {
            state.burst = 0;
            return;
        }
        state.elapsed += dt;
        // In relaxed waves the other lane can arrive several seconds later.
        // Once the escort dies, a fresh heavy must not restore the link.
        if state.order == Order::Twins && !state.paired {
            state.partner = self
                .runners
                .iter()
                .find(|r| r.lane != boss.lane && r.troop == Troop::Heavy)
                .map(|r| r.id);
            state.paired = state.partner.is_some();
        }
        if state.partner.is_some()
            && !actors
                .iter()
                .any(|a| Some(a.id) == state.partner && a.hp > 0.)
        {
            state.partner = None;
        }
        let threshold = if state.order == Order::Queen {
            0.67
        } else {
            0.5
        };
        let stage = u8::from(state.fraction <= threshold)
            + u8::from(state.order == Order::Queen && state.fraction <= 0.33);
        if stage > state.phase {
            state.phase = stage;
            if matches!(state.order, Order::Brood | Order::Queen) {
                // Draw from the remaining roster, never duplicate packs or
                // invalidate checkpoint/leaderboard accounting.
                state.burst = self.pending.min(6);
                if !self.relaxed {
                    self.clock = self.clock.min(0.18);
                }
                for a in actors.iter_mut().filter(|a| {
                    a.id != boss.id && a.hp > 0. && a.pos.distance_squared(state.pos) <= 18. * 18.
                }) {
                    a.hp = (a.hp + a.max_hp * 0.22).min(a.max_hp);
                }
            }
        }
    }

    pub(in crate::invasion::extraction) fn leader_panel(
        &self,
        actors: &[MiniFrog],
        player: Vec2,
    ) -> Option<(&'static str, &'static str, f32, f32, bool)> {
        let id = self.command.id?;
        let f = actors.iter().find(|f| f.id == id && f.hp > 0.)?;
        let r = self.runners.iter().find(|r| r.id == id)?;
        let (guard, broken) = r.guard_meter();
        let effect = if self.counter && player.distance(f.pos) > SHIELD_RADIUS {
            "靠近至 48 米内破盾"
        } else {
            self.command.effect()
        };
        Some((
            if self.counter {
                "奶蛙之母"
            } else {
                title(self.wave)
            },
            effect,
            f.hp / f.max_hp,
            guard,
            broken,
        ))
    }

    pub(super) fn draw_command(&self, s: &mut Scene, t: f32, actors: &[MiniFrog], _player: Vec2) {
        let state = &self.command;
        if !state.active() {
            return;
        }
        if self.counter {
            assault::band(
                s,
                xyz(COURT, floor(COURT) + 0.14),
                SHIELD_RADIUS,
                1.,
                0.,
                0xffbb55,
            );
        }
        if state.jamming_order() && state.elapsed % 7. > 3. {
            let tint = if state.jamming() { 0xff5056 } else { 0xffb048 };
            let center = xyz(state.pos, floor(state.pos) + 0.15);
            assault::band(s, center, state.jamming_radius(), 1., t, tint);
            for b in self.towers.iter().filter(|b| state.jammed(b.p)) {
                assault::band(s, xyz(b.p, floor(b.p) + 0.2), 1.75, 0.82, t * 2., tint);
            }
        }
        for f in actors {
            let mark = if state.partner == Some(f.id) {
                0xffce48
            } else if state.haste(f.pos, f.id) > 1. && state.id != Some(f.id) {
                0xff9252
            } else {
                continue;
            };
            assault::band(s, xyz(f.pos, floor(f.pos) + 0.12), 0.86, 0.76, t * 2., mark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jammer_has_a_warning_local_range_recovery_and_interrupt() {
        let mut c = Command {
            id: Some(5),
            order: Order::Jam,
            elapsed: 3.6,
            ..Default::default()
        };
        assert!(!c.jammed(Vec2::ZERO));
        c.elapsed = 5.;
        assert!(c.jammed(Vec2::ZERO));
        assert!(!c.jammed(Vec2::X * 18.));
        c.broken = true;
        assert!(!c.jammed(Vec2::ZERO));
        c.broken = false;
        c.elapsed = 7.1;
        assert!(!c.jammed(Vec2::ZERO));
    }

    #[test]
    fn twins_wait_for_the_other_lane_but_do_not_replace_a_lost_escort() {
        for relaxed in [false, true] {
            let mut d = Defense::new();
            d.wave = 29;
            d.relaxed = relaxed;
            d.begin();
            let mut actors = Vec::new();
            let mut next = 1;
            for _ in 0..180 {
                d.spawn(0.1, &mut actors, &mut next);
                d.command_step(0.1, &mut actors);
                if d.command.partner.is_some() {
                    break;
                }
            }
            let partner = d.command.partner.unwrap();
            assert!(d.command.haste(Vec2::ZERO, partner) > 1.);
            actors.retain(|f| f.id != partner);
            d.spawn(10., &mut actors, &mut next);
            d.command_step(0.1, &mut actors);
            d.command_step(0.1, &mut actors);
            assert!(d.command.partner.is_none());
        }
    }

    #[test]
    fn jammer_prevents_a_new_launch_but_does_not_stop_a_flying_book() {
        let mut d = Defense::new();
        d.begin();
        let mut actors = Vec::new();
        d.spawn(0.01, &mut actors, &mut 1);
        let p = actors[0].pos;
        d.towers.push(Tower::new(1, p, 0.));
        let mut life = 100.;
        d.operate(0.01, &mut actors, p, &mut life);
        assert!(d.towers[0].shot.is_some());
        d.command = Command {
            id: Some(8),
            order: Order::Jam,
            pos: p,
            elapsed: 5.,
            ..Default::default()
        };
        let reload = d.towers[0].reload;
        assert_eq!(d.operate(0.8, &mut actors, p, &mut life).len(), 1);
        assert_eq!(d.towers[0].reload, reload);
        assert!(d.towers[0].shot.is_none());
    }

    #[test]
    fn mother_orders_only_existing_reserves_and_never_accelerates_relaxed_spawns() {
        for relaxed in [false, true] {
            let mut d = Defense::new();
            d.relaxed = relaxed;
            d.wave = 39;
            d.begin();
            let mut actors = Vec::new();
            let mut next = 1;
            for _ in 0..20 {
                d.spawn(5., &mut actors, &mut next);
                if actors.iter().any(|f| d.troop(f.id) == Troop::Boss) {
                    break;
                }
            }
            let i = actors
                .iter()
                .position(|f| d.troop(f.id) == Troop::Boss)
                .unwrap();
            let before = d.pending + actors.len();
            for (phase, fraction) in [(1, 0.6), (2, 0.2)] {
                actors[i].hp = actors[i].max_hp * fraction;
                d.command_step(0.05, &mut actors);
                assert_eq!(d.command.phase, phase);
                assert_eq!(
                    d.command.deployment_gap(1.),
                    if relaxed { 1. } else { 0.16 }
                );
            }
            assert_eq!(d.pending + actors.len(), before);
            actors.remove(i);
            d.command_step(0.05, &mut actors);
            assert!(d.command.id.is_none());
        }
    }
}
