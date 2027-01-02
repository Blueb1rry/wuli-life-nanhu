//! A rooftop opponent, separate from the scored roster and the finale.
use super::*;

mod effects;
mod shots;
const FLIGHT: f32 = 3.;
const BLAST: f32 = 8.;
const RECOVERY: f32 = 30.;
const SCAN: usize = 60;
const SWEEP: f32 = 1.25;
const PALMS: Vec3 = vec3(0., 36., -279.);
const EYES: Vec3 = vec3(0., 37.45, -281.25);

#[derive(Clone, Copy, Debug)]
pub(super) enum RoofPose {
    Idle,
    Ball(f32),
    Drop(f32),
    Roar(f32),
    Laser(f32),
    Crew(f32),
    Fall(f32),
    Hidden,
    Peek(f32),
    Leap(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skill {
    Ball,
    Drop,
    Roar,
    Laser,
    Crew,
}

#[derive(Clone, Copy)]
struct Cast {
    skill: Skill,
    elapsed: f32,
    duration: f32,
    target: Vec2,
}

#[derive(Default)]
struct Beam {
    target: Vec3,
    end: Vec3,
    age: f32,
    next: usize,
    player_hit: bool,
    victims: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Roof {
    active: bool,
    next: f32,
    turn: u32,
    cast: Option<Cast>,
    pub(super) stagger: f32,
    pub(super) out: f32,
    pub(super) leap: f32,
    rage: f32,
    target_lift: f32,
    puddle_lift: f32,
    ball: Option<(Vec2, f32)>,
    puddle: Option<(Vec2, f32)>,
    beam: Option<Beam>,
    quake: f32,
    pub(super) landed: f32,
    cue: u8,
    // Advance the finale independently of the regular wave cycle.
    phase: u8,
    marked: Option<usize>,
    boost: bool,
}

impl Roof {
    pub(super) fn start(&mut self, wave: u32, counter: bool, relaxed: bool) {
        *self = Self {
            active: wave >= 5 && !counter,
            leap: if counter { 3. } else { 0. },
            next: if relaxed { 6. } else { 3. },
            turn: wave.saturating_sub(5),
            out: if counter { 0. } else { self.out },
            stagger: if counter { 0. } else { self.stagger },
            ..Default::default()
        };
    }
    pub(super) fn end_wave(&mut self) {
        *self = Self {
            out: self.out,
            stagger: self.stagger,
            ..Default::default()
        };
    }
    pub(super) fn fury(&self) -> bool {
        self.rage > 0.
    }
    pub(super) fn leaping(&self) -> bool {
        self.leap > 0.
    }
    pub(super) fn pose(&self) -> RoofPose {
        if self.leap > 0. {
            return RoofPose::Leap(1. - self.leap / 3.);
        }
        if self.out > RECOVERY - 1.2 {
            return RoofPose::Fall((RECOVERY - self.out) / 1.2);
        }
        if self.out > 4. {
            return RoofPose::Hidden;
        }
        if self.out > 0. {
            return RoofPose::Peek(1. - self.out / 4.);
        }
        let Some(c) = self.cast else {
            return RoofPose::Idle;
        };
        let u = if c.elapsed < c.duration {
            c.elapsed / c.duration
        } else {
            1. + (c.elapsed - c.duration) * 0.2 / 0.35
        };
        match c.skill {
            Skill::Ball => RoofPose::Ball(u),
            Skill::Roar => RoofPose::Roar(u),
            Skill::Laser => RoofPose::Laser(u),
            Skill::Drop => RoofPose::Drop(u),
            Skill::Crew => RoofPose::Crew(u),
        }
    }
    fn ball_pos(&self, target: Vec2, age: f32) -> Vec3 {
        let u = (age / FLIGHT).min(1.);
        PALMS.lerp(xyz(target, floor(target) + self.target_lift + 0.25), u)
            + Vec3::Y * (60. * u * (1. - u))
    }
    fn advance(&mut self, dt: f32) {
        self.quake = (self.quake - dt).max(0.);
        self.landed = (self.landed - dt).max(0.);
        self.rage = (self.rage - dt).max(0.);
        self.out = (self.out - dt).max(0.);
        if let Some((_, left)) = &mut self.puddle {
            *left -= dt;
            if *left <= 0. {
                self.puddle = None;
            }
        }
        if self.out <= 0. {
            self.next = (self.next - dt).max(0.);
        }
    }
    fn interrupt(&mut self) {
        self.out = RECOVERY;
        self.stagger = 0.;
        self.cast = None;
        self.rage = 0.;
        self.beam = None;
        self.marked = None;
        self.cue = 6;
        self.next = 2.;
    }
}

impl Defense {
    // Sample a limited number of real centres. Even with unlimited stacked
    // towers we only scan them when the warning starts, never every frame.
    fn battery(&self, player: Vec2) -> Vec2 {
        self.towers
            .iter()
            .step_by(self.towers.len().div_ceil(32).max(1))
            .filter(|b| !hall::inside(b.p))
            .max_by_key(|b| {
                self.towers
                    .iter()
                    .filter(|a| a.p.distance_squared(b.p) <= BLAST * BLAST)
                    .count()
            })
            .map_or(player, |b| b.p)
    }

    fn begin_cast(&mut self, player: Vec2) {
        use Skill::*;
        let n = self.roof.turn;
        let mut skill = match self.wave {
            0..=9 => Ball,
            10..=14 => [Ball, Drop, Roar][n as usize % 3],
            _ => [Ball, Crew, Laser, Drop, Roar][n as usize % 5],
        };
        if skill == Crew && self.towers.is_empty() {
            skill = Drop;
        }
        let target = if skill == Ball {
            self.battery(player)
        } else {
            player
        };
        // A mortar cannot reach through the library roof.
        let target = if hall::inside(target) {
            library::CENTER
                + pt(
                    (target.x - library::CENTER.x).clamp(-32., 32.),
                    -library::DOOR - 3.,
                )
        } else {
            target
        };
        let boost = self.wave >= 40
            && !self.relaxed
            && (n.wrapping_mul(2654435761) ^ self.wave.rotate_left(16) ^ self.cash.rotate_left(7))
                .count_ones()
                >= 16;
        self.roof.target_lift = self.field.support(target).map_or(0., |h| h - floor(target));
        self.roof.boost = boost;
        self.roof.turn = n.wrapping_add(1);
        self.roof.cast = Some(Cast {
            skill,
            elapsed: 0.,
            duration: match skill {
                Ball => 1.8,
                Drop | Crew => 1.65,
                Roar => 2.6,
                Laser => 3.2,
            } + if self.relaxed { 0.9 } else { 0. },
            target,
        });
        self.roof.cue = 1;
        if self.wave >= 10 && !self.relaxed {
            let coverage = |lane| {
                self.towers
                    .iter()
                    .filter(|b| b.p.x.is_sign_negative() == (lane == 0))
                    .map(|b| b.level as usize)
                    .sum::<usize>()
            };
            let (w, e) = (coverage(0), coverage(1));
            self.roof.marked = (w != e).then_some(usize::from(e < w));
        }
    }

    fn cast_step(&mut self, dt: f32, player: Vec2, actors: &mut [MiniFrog]) {
        if !self.roof.active || self.roof.out > 0. {
            return;
        }
        if self.roof.cast.is_none()
            && self.roof.next <= 0.
            && (self.pending > 0 || !actors.is_empty())
        {
            self.begin_cast(player);
        }
        let Some(c) = &mut self.roof.cast else { return };
        let before = c.elapsed;
        c.elapsed += dt;
        let c = *c;
        if c.elapsed >= c.duration + 0.35 {
            self.roof.cast = None;
        }
        if before >= c.duration || c.elapsed < c.duration {
            return;
        }
        let strong = self.roof.boost;
        let combo = self.wave >= 20 && !self.relaxed;
        self.roof.next = if self.relaxed {
            14.
        } else if self.wave >= 30 {
            4.
        } else if combo {
            6.
        } else {
            10.
        };
        self.roof.cue = 2;
        match c.skill {
            Skill::Drop | Skill::Crew => {
                self.deploy_crew(actors, c.skill == Skill::Drop);
                if c.skill == Skill::Drop {
                    self.roof.cue = 8;
                }
                if strong {
                    self.roof.rage = 5.;
                }
            }
            Skill::Roar => {
                self.roof.rage = if strong { 11. } else { 8. };
                self.roof.quake = 0.48;
                self.roof.cue = 3;
            }
            Skill::Laser => {
                self.reset_beam();
                self.roof.beam = Some(Beam {
                    target: xyz(c.target, floor(c.target) + self.roof.target_lift + 1.1),
                    end: EYES,
                    ..Default::default()
                });
                self.roof.cue = 4;
            }
            Skill::Ball => self.roof.ball = Some((c.target, 0.)),
        }
        if combo && matches!(c.skill, Skill::Laser | Skill::Ball | Skill::Roar) {
            self.deploy_crew(actors, c.skill != Skill::Ball);
        }
    }

    pub(in crate::invasion::extraction) fn roof_panel(&self) -> Option<(&'static str, f32, f32)> {
        let r = &self.roof;
        if r.leaping() {
            return Some(("奶蛙之母  /  跃下主楼", r.leap, 1. - r.leap / 3.));
        }
        if !r.active {
            return None;
        }
        let (text, seconds) = if let Some((_, age)) = r.ball {
            ("奶球来袭  /  射击拦截", FLIGHT - age)
        } else if let Some(b) = &r.beam {
            ("激光扫射  /  躲到掩体后", SWEEP - b.age)
        } else if r.out > 0. {
            (
                if r.out <= 4. {
                    "主楼  /  母体在探头"
                } else {
                    "母体失衡  /  暂停指挥"
                },
                r.out,
            )
        } else if let Some(c) = r.cast.filter(|c| c.elapsed < c.duration) {
            (
                match c.skill {
                    Skill::Ball => "奶球蓄力  /  注意工事",
                    Skill::Drop => "空投  /  留意后方",
                    Skill::Roar => "号令蓄力  /  射击弱点",
                    Skill::Crew => "拆迁队  /  保护工事",
                    Skill::Laser => "激光锁定  /  离开黄线",
                },
                c.duration - c.elapsed,
            )
        } else if r.fury() {
            ("狂暴  /  全队加速", r.rage)
        } else if r.stagger > 0. {
            ("主楼母体  /  射击失衡", 0.)
        } else {
            return None;
        };
        Some((
            text,
            seconds,
            if r.out > 0. {
                r.out / RECOVERY
            } else {
                r.stagger
            },
        ))
    }
}

impl Roof {
    pub(super) fn flank(&self, lane: usize) -> f32 {
        if self.marked == Some(lane) { 1.16 } else { 1. }
    }
}
impl Raid {
    fn roof_state(&self) -> Option<&Roof> {
        Some(&self.sortie.as_ref()?.defense.as_ref()?.roof)
    }
    pub(in crate::invasion) fn mother_airborne(&self) -> bool {
        self.roof_state().is_some_and(Roof::leaping)
    }
    pub(in crate::invasion) fn roof_shake(&self) -> f32 {
        self.roof_state().map_or(0., |r| 0.16 * r.quake)
    }
    pub(in crate::invasion) fn in_syrup(&self) -> bool {
        self.roof_state()
            .and_then(|r| r.puddle.map(|(p, _)| (p, r.puddle_lift)))
            .is_some_and(|(p, lift)| {
                self.player.distance_squared(p) < BLAST * BLAST
                    && (self.player_h - floor(self.player) - lift).abs() < 0.45
            })
    }
    pub(crate) fn finale_music(&self) -> bool {
        self.sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .is_some_and(|d| d.counter && !self.finished())
    }
    pub(crate) fn take_roof_sound(&mut self) -> u8 {
        self.sortie
            .as_mut()
            .and_then(|s| s.defense.as_mut())
            .map_or(0, |d| std::mem::take(&mut d.roof.cue))
    }

    pub(super) fn step_roof(&mut self, dt: f32) {
        let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        d.roof.advance(dt);
        if d.counter {
            if d.roof.leaping() {
                d.roof.leap = (d.roof.leap - dt).max(0.);
                if !d.roof.leaping() {
                    d.roof.landed = 1.15;
                    d.roof.quake = 0.85;
                    d.roof.cue = 7;
                    for r in d.runners.iter_mut().filter(|r| r.troop != Troop::Boss) {
                        r.recoil = 0.38;
                        r.delay = 0.68;
                    }
                }
            } else if let Some(f) = self
                .mini_frogs
                .iter()
                .find(|f| d.troop(f.id) == Troop::Boss)
            {
                let ratio = f.hp / f.max_hp;
                let stage = u8::from(ratio <= 0.67) + u8::from(ratio <= 0.33);
                if stage > d.roof.phase {
                    d.roof.phase = stage;
                    d.roof.quake = 0.52;
                    d.roof.cue = 3;
                    if !d.relaxed {
                        d.roof.rage = 8.;
                    }
                    d.deploy_crew(&mut self.mini_frogs, stage == 2);
                }
            }
            return;
        }
        if !d.roof.active {
            return;
        }
        d.cast_step(dt, self.player, &mut self.mini_frogs);
        let mut damage = 0.;
        if let Some((p, age)) = &mut d.roof.ball {
            *age += dt;
            if *age >= FLIGHT {
                let p = *p;
                d.roof.ball = None;
                d.roof.puddle = Some((p, 5.));
                d.roof.puddle_lift = d.roof.target_lift;
                let h = floor(p) + d.roof.puddle_lift;
                d.roof.cue = 7;
                d.damage_works(p, BLAST, if d.roof.boost { 74. } else { 55. });
                if xyz(self.player, self.player_h).distance_squared(xyz(p, h)) < BLAST * BLAST
                    && (self.player_h - h).abs() < 4.
                {
                    damage = if d.relaxed { 12. } else { 24. };
                    d.roof.quake = 0.48;
                }
                self.push_burst(xyz(p, h + 0.6), 0.54, BLAST, 0xffcd49, BurstKind::Starburst);
            }
        }
        damage += self.advance_beam(dt);
        if damage > 0. {
            self.hurt_typed(damage, DamageType::Physical, "奶蛙之母");
        }
    }
}
#[cfg(test)]
mod tests;
