//! Library assault and defense. The original sortie still owns aim, damage,
//! pickup reach and weapons. The only money credited is earned in this run.
use super::*;
#[cfg(not(target_arch = "wasm32"))]
mod preview;

mod art;
mod assault;
mod board;
mod checkpoint;
mod command;
mod crew;
mod field;
mod flow;
mod integrity;
mod roof;
use roof::{Roof, RoofPose};
mod contacts;
mod plan;
mod routing;
mod row;
mod shuttle;
mod stagger;
mod weight;
mod works;
use works::Tower;
const BREAK: f32 = 1.;
pub(super) const LOOT_WINDOW: f32 = 20.;
const TRAVEL: f32 = 0.42;
const HEAL_INTERVAL: f32 = 2.5;
const HEAL_RADIUS: f32 = 14.;
const HEAL_FLASH: f32 = 0.55;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Troop {
    #[default]
    Regular,
    Scout,
    Heavy,
    Medic,
    Sniper,
    Boss,
}

#[derive(Default)]
struct Runner {
    detour: assault::Detour,
    impulse: shuttle::Motion,
    trail: flow::Trail,
    perch: f32,
    ambush: bool,
    aim_y: f32,
    aim_floor: f32,
    crew: crew::Crew,
    lane: usize,
    slot: usize,
    capture: f32,
    aim: Vec2,
    windup: f32,
    recover: f32,
    ranged: bool,
    blocked: bool,
    resolve: f32,
    guard: weight::Guard,
    id: u32,
    troop: Troop,
    step: usize,
    slow: f32,
    recoil: f32,
    delay: f32,
    heal_cd: f32,
    heal_flash: f32,
}

pub(super) struct Defense {
    pub(super) field: field::Field,
    flow: flow::Flow,
    fleet: shuttle::Fleet,
    pub(super) wave: u32,
    pub(super) counter: bool,
    cleared: u32,
    flawless: u32,
    breached: bool,
    kills_at_clear: usize,
    pub(super) relaxed: bool,
    pub(super) hp: f32,
    pub(super) break_time: f32,
    pub(super) loot_time: f32,
    pub(super) cash: u32,
    sunk: u64,
    roof: Roof,
    grants: u32,
    pub(super) plan: plan::Plan,
    pub(super) towers: Vec<Tower>,
    // Carry rounds beyond the shared u16 firearm counter only in this run.
    extra: [u64; WEAPONS.len()],
    bonuses: [u8; 9],
    surge: Option<usize>,
    pub(super) cooldown: f32,
    pub(super) pending: usize,
    pub(super) visited: bool,
    clock: f32,
    runners: Vec<Runner>,
    routes: routing::Reports,
    command: command::Command,

    pulse: f32,
}

pub(super) fn site(kind: usize, lane: usize) -> Vec2 {
    let side = if lane == 0 { -1. } else { 1. };
    match kind {
        0 => approach::front(lane) + pt(0., -1.),
        1 => approach::front(lane) + pt(side * 4., 0.),
        _ => library::CENTER + pt(4.2, -22.),
    }
}

impl Defense {
    pub(super) fn score(&self, kills: usize) -> leaderboard::DefenseScore {
        let partial = if self.counter || self.cleared == 0 || self.wave == self.cleared {
            0
        } else {
            kills
                .saturating_sub(self.kills_at_clear)
                .min(Self::count_for(self.wave)) as u32
        };
        leaderboard::DefenseScore {
            cleared: self.cleared,
            wave_kills: partial,
            flawless: self.flawless,
        }
    }
    fn wave_reward(&self) -> u32 {
        500 * self.wave.min(20)
    }
    pub(crate) fn troop(&self, id: u32) -> Troop {
        self.runners
            .iter()
            .find(|r| r.id == id)
            .map_or(Troop::Regular, |r| r.troop)
    }
    pub(crate) fn heal_flash(&self, id: u32) -> f32 {
        self.runners
            .iter()
            .find(|r| r.id == id)
            .map_or(0., |r| r.heal_flash)
    }
    fn new() -> Self {
        Self {
            field: Default::default(),
            flow: Default::default(),
            fleet: Default::default(),
            wave: 1,
            counter: false,
            cleared: 0,
            flawless: 0,
            breached: false,
            kills_at_clear: 0,
            relaxed: false,
            hp: 100.,
            break_time: 0.,
            loot_time: 0.,
            cash: 0,
            sunk: 0,
            roof: Roof::default(),
            grants: 0,
            plan: Default::default(),
            towers: Vec::new(),
            extra: [0; WEAPONS.len()],
            bonuses: [0; 9],
            surge: None,
            cooldown: 0.,
            pending: 0,
            visited: false,
            clock: 0.,
            runners: Vec::with_capacity(12),
            routes: Default::default(),
            command: Default::default(),

            pulse: 0.,
        }
    }
    pub(super) fn draw(&self, s: &mut Scene, t: f32, actors: &[MiniFrog], player: Vec2) {
        self.field.draw_for(s, self.cleared == 0);
        fixtures::objective(s, approach::GOAL, self.hp / 100., t);
        for (i, b) in self.towers.iter().enumerate() {
            // Only the preview follows the pointer. Invalid drops leave both
            // the live collider and the last saved layout at the old position.
            let pos = match (self.plan.selected, self.plan.ghost) {
                (Some(selected), Some((target, true))) if selected == i => target,
                _ => b.p,
            };
            art::draw(
                s,
                b.kind,
                art::Anchor(
                    pos,
                    self.preview_lift(i, pos),
                    b.shot
                        .and_then(|(id, _)| actors.iter().find(|f| f.id == id))
                        .map_or(0., |f| f.y),
                ),
                b.level,
                b.yaw,
                b.flash / TRAVEL,
                t,
                b.shot.map(|(_, p)| p),
            );
            if self.break_time == 0. {
                b.draw_integrity(s, pos, player);
            }
        }
        if self.break_time == 0. {
            self.fleet.draw(s);
        }
        self.crew_fx(s, actors, t);
        self.roof.draw(s, t);
        self.warning(s, actors, player, t);
        self.draw_command(s, t, actors, player);
    }
    pub(super) fn speaker(&self) -> u8 {
        self.towers
            .iter()
            .filter(|b| b.kind == 3)
            .map(|b| b.level)
            .max()
            .unwrap_or(0)
    }
    fn broadcast(&mut self, actors: &[MiniFrog]) -> &'static str {
        let level = self.speaker();
        if level == 0 {
            return "建造广场舞音响后可用";
        }
        if self.cooldown > 0. {
            return "广播正在冷却";
        }
        let mut active = false;
        let mut moved = false;
        for runner in &mut self.runners {
            if actors.iter().any(|f| f.id == runner.id && f.pos.y > -160.) {
                moved |= runner.tower_control(0.58 + 0.15 * level as f32, 1.35);
                active = true;
            }
        }
        if !active {
            return "等奶蛙进入广场再开广播";
        }
        self.pulse = TRAVEL;
        for b in &mut self.towers {
            if b.kind == 3 {
                b.flash = TRAVEL;
            }
        }
        self.cooldown = 21. - 3. * level as f32;
        if moved {
            "请保持安静 · 奶蛙已震退"
        } else {
            "来敌抵抗震退"
        }
    }
    pub(super) fn resupply(
        &mut self,
        ammo: &mut [u16; FirearmKind::COUNT],
        unlocked: &[bool; FirearmKind::COUNT],
        magazine: &mut touch::Magazine,
        rounds: [u16; 2],
    ) {
        for (i, k) in WEAPONS.into_iter().enumerate() {
            if unlocked[k.index()] {
                let total = &mut ammo[k.index()];
                magazine.preserve_loaded(k, *total);
                let added = rounds[i].min(u16::MAX - *total);
                *total += added;
                self.extra[i] = self.extra[i].saturating_add(u64::from(rounds[i] - added));
            }
        }
    }

    fn launch(&mut self) {
        self.break_time = 0.;
        self.plan.returning = false;
        // Establish links at launch. Destruction can change them during combat.
        for i in 0..self.towers.len() {
            self.towers[i].linked = self.bonuses[3] > 0 && self.linked(i);
            self.towers[i].reset();
        }
        self.begin();
        self.fleet.deploy(&self.field, &self.towers);
        self.roof.start(self.wave, self.counter, self.relaxed);
    }
}

impl Sortie {
    pub(in crate::invasion) fn on_watchtower(&self, id: u32) -> bool {
        self.defense
            .as_ref()
            .is_some_and(|d| d.wave == 1 && d.runners.iter().any(|r| r.id == id && r.perch > 0.))
    }

    pub(in crate::invasion) fn holding_attack(&self, id: u32) -> bool {
        if let Some(d) = &self.defense {
            d.runners.iter().any(|r| {
                r.id == id
                    && (r.ambush || r.ranged || r.windup > 0. || r.recover > 0. || r.delay > 0.)
            })
        } else {
            self.blade_staggers
                .iter()
                .any(|&(actor, left)| actor == id && left > stagger::IMMUNITY)
        }
    }
}
impl Game {
    pub(crate) fn deploy_defense(&mut self, index: usize) {
        self.start_extraction_at(index);
        let r = &mut self.raid;
        r.apply_kit(self.store.library().defense_bag());
        let s = r.sortie.as_mut().unwrap();
        s.loot.clear();
        let mut d = Defense::new();
        let roll = macroquad::rand::gen_range(0_u32, 3);
        d.field = field::Field::layout(((self.time.to_bits() % 3 + roll) % 3) as u8);
        d.cash = s.bank;
        d.relaxed = self.guard.relaxed;
        s.defense = Some(d);
        s.notify("第一波 · 攻入图书馆，清除奶蛙");
    }
}

impl Raid {
    pub(super) fn close_to_mother(&self, pos: Vec2) -> bool {
        self.sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .is_some_and(|d| {
                d.counter && self.player.distance_squared(pos) <= command::SHIELD_RADIUS.powi(2)
            })
    }

    // The campus already ships two separately licensed meshes. One articulated
    // leader can reuse the resident large rig without instancing a second swarm.
    pub(in crate::invasion) fn leader(&self) -> Option<u32> {
        let d = self.sortie.as_ref()?.defense.as_ref()?;
        let id = d
            .runners
            .iter()
            .find(|r| r.troop == Troop::Boss || (d.wave == 1 && r.ranged && r.perch == 0.))?
            .id;
        self.mini_frogs.iter().any(|f| f.id == id).then_some(id)
    }
    pub(in crate::invasion) fn leader_rig(&self) -> Option<(u32, frog::FrogRig)> {
        let id = self.leader()?;
        let f = self.mini_frogs.iter().find(|f| f.id == id)?;
        let d = self.sortie.as_ref()?.defense.as_ref()?;
        if self.mother_airborne() {
            return self.lookout().map(|rig| (id, rig));
        }
        let r = d.runners.iter().find(|r| r.id == id)?;
        let mut rig = self.frog_rig();
        let attack = r.windup > 0.;
        let stride = if attack || r.ranged || r.recover > 0. || r.delay > 0. {
            0.
        } else {
            1.
        };
        let phase = f.hop_phase;
        let lift = if attack {
            1. - r.windup / if r.ranged { 1.45 } else { 0.82 }
        } else {
            0.
        };
        let strike = (r.recover / 0.46).clamp(0., 1.);
        let scale = if d.counter {
            6.4
        } else if r.ranged {
            1.76
        } else {
            2.12
        } / 26.;
        rig.pos = f.pos;
        rig.yaw = f.yaw;
        rig.total_scale = scale;
        rig.bob = 0.29 * phase.sin().abs() * stride - 0.85 * lift;
        let pivot = rig.scale_pivot();
        rig.origin = pivot
            + Vec3::Y
                * ((f.floor() + assault::vault_height(&d.towers, f.pos) - pivot.y) / scale
                    + rig.bob);
        rig.walk_phase = phase;
        rig.walk_weight = stride;
        rig.squat = lift;
        rig.body_pitch = 0.05 * stride - 0.19 * lift + 0.26 * strike;
        rig.wobble = 0.056 * phase.sin() * stride;
        rig.enraged = d.counter && f.hp < f.max_hp * 0.67;
        rig.staggered = r.delay > 0.;
        rig.laughing = attack && !r.ranged;
        rig.blink = self.time % 4.3 < 0.10;
        rig.beam_charge = attack && r.ranged;
        rig.beam_fire = false;
        rig.belly_clutch = false;
        rig.laugh_shudder = (self.time * 24.).sin();
        rig.hit_flash = f.hit_flash * 3.;
        let arm = |side: f32| {
            let swing = phase.sin() * stride * side;
            let idle = vec3(6.55 * side, 10.4 + 0.6 * swing.abs(), 2.15 - 3.2 * swing);
            let ready = if r.ranged {
                vec3(3.36 * side, 18.65, 7.4)
            } else {
                vec3(8.4 * side, 20.5 + 3. * lift, 2.4)
            };
            if attack {
                idle.lerp(ready, (lift * 3. + 0.12).min(1.))
            } else {
                idle.lerp(vec3(4.8 * side, 15.8, 8.3), strike)
            }
        };
        rig.hand_l = arm(-1.);
        rig.hand_r = arm(1.);
        Some((id, rig))
    }
    pub(in crate::invasion) fn leader_target(&self) -> Option<(u32, naiwa::Targets)> {
        self.leader_rig()
            .map(|(id, rig)| (id, naiwa::Targets::posed(&rig, None)))
    }
    pub(in crate::invasion) fn round_counts(&self, kind: FirearmKind) -> (u16, u64) {
        let (loaded, reserve) = self.magazine.counts(kind, self.ammo[kind.index()]);
        let extra = self
            .sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .and_then(|d| WEAPONS.iter().position(|k| *k == kind).map(|i| d.extra[i]))
            .unwrap_or(0);
        (loaded, extra.saturating_add(u64::from(reserve)))
    }

    // Transfer in batches, so shots still advance the ordinary weapon counter.
    pub(super) fn feed_reserve(&mut self, kind: FirearmKind) {
        let total = &mut self.ammo[kind.index()];
        if *total <= u16::MAX / 2
            && let Some(d) = self.sortie.as_mut().and_then(|s| s.defense.as_mut())
            && let Some(i) = WEAPONS.iter().position(|&k| k == kind)
            && d.extra[i] > 0
        {
            let transfer = d.extra[i].min(u64::from(u16::MAX - *total));
            *total += transfer as u16;
            d.extra[i] -= transfer;
        }
    }

    // A break commits the live balance. The checkpoint never owns a copy
    // of the wallet, so shopping between sessions is safe.
    pub(crate) fn defense_wallet(&self) -> Option<u32> {
        Some(self.sortie.as_ref()?.defense.as_ref()?.cash)
    }
    pub(crate) fn defending(&self) -> bool {
        self.sortie.as_ref().is_some_and(|s| s.defense.is_some())
    }
    pub(crate) fn scavenging(&self) -> bool {
        !self.finished()
            && self
                .sortie
                .as_ref()
                .and_then(|s| s.defense.as_ref())
                .is_some_and(|d| d.loot_time > 0.)
    }
    pub(crate) fn defense_score(&self) -> leaderboard::DefenseScore {
        self.sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .map_or_else(Default::default, |d| d.score(self.mini_frogs_defeated))
    }
    pub(crate) fn cleared_waves(&self) -> u32 {
        self.defense_score().cleared
    }
    pub(in crate::invasion) fn strike_fence(&mut self, at: Vec3, damage: f32) -> bool {
        self.sortie
            .as_mut()
            .and_then(|s| s.defense.as_mut())
            .is_some_and(|d| d.field.strike(at, damage))
    }
    pub(super) fn occupy_library(&mut self) {
        for (x, z) in [
            (0., -14.),
            (0., 0.),
            (0., 14.),
            (-5., -24.),
            (5., -24.),
            (-5., -7.),
            (5., 7.),
            (-4., 22.),
            (4., -3.),
        ] {
            self.try_sortie_spawn(library::CENTER + pt(x, z), z == 7., false);
        }
        for (x, z) in [(0., -136.), (-8., -118.), (9., -112.)] {
            self.try_sortie_spawn(pt(x, z), false, false);
        }
        // Guard the library-facing side of the two front emplacements.
        // Their exposed sides face the three rope drops to the north.
        let front: Vec<_> = self
            .sortie
            .as_ref()
            .unwrap()
            .defense
            .as_ref()
            .unwrap()
            .field
            .panels()
            .take(2)
            .filter_map(|(_, p)| p.map(|p| p + Vec2::Y * 2.55))
            .collect();
        for &p in &front {
            self.try_sortie_spawn(p, false, false);
        }
        let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        // Keep the patrol at ground level. Sentries stand on the actual
        // platforms and do not claim the hall commander's rig.
        for feet in d.field.snipers() {
            let id = self.next_entity_id;
            self.next_entity_id += 1;
            let pos = feet.xz();
            let dir = self.player - pos;
            self.mini_frogs.push(MiniFrog {
                student: usize::MAX,
                id,
                pos,
                y: feet.y - floor(pos),
                yaw: (-dir.x).atan2(dir.y),
                hp: 60.,
                max_hp: 60.,
                hop_phase: 0.,
                attack_cd: 1.6,
                elite: false,
                hit_flash: 0.,
            });
        }
        for f in &self.mini_frogs {
            let ranged =
                f.y > 0. || hall::inside(f.pos) && (f.pos.y - library::CENTER.y).abs() < 0.1;
            d.runners.push(Runner {
                id: f.id,
                perch: f.y,
                ambush: front.contains(&f.pos),
                ranged,
                troop: if ranged {
                    Troop::Sniper
                } else if f.elite {
                    Troop::Heavy
                } else {
                    Troop::Regular
                },
                ..Default::default()
            });
        }
    }
    pub(super) fn advance_defense(&mut self, dt: f32, cast: Option<usize>, cap: usize) {
        if self.planning() || self.scavenging() {
            return;
        }
        let first = self.sortie.as_ref().unwrap().defense.as_ref().unwrap().wave == 1;
        if first {
            let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
            for guard in d.runners.iter_mut().filter(|r| r.ambush) {
                // Don't abandon cover just because the player entered the
                // normal aggro radius. Break concealment for a flank, a
                // close approach, or incoming fire.
                let Some(f) = self.mini_frogs.iter().find(|f| f.id == guard.id) else {
                    continue;
                };
                let towards = self.player - f.pos;
                guard.ambush = f.hp == f.max_hp
                    && towards.length_squared() > 8. * 8.
                    && d.field
                        .ray_hit(f.center(), xyz(self.player, self.player_eye_h))
                        .is_some();
            }
            self.guard_minions(dt, cap);
        } else {
            self.step_roof(dt);
        }
        let s = self.sortie.as_mut().unwrap();
        let d = s.defense.as_mut().unwrap();
        let inside = s.hall.as_ref().map(|h| &h.grid);
        if first {
            d.visited |= hall::inside(self.player) && (self.player_h - library::DECK).abs() < 2.;
            d.check_lines(
                &self.mini_frogs,
                self.player,
                self.mini_walls.as_ref(),
                inside,
            );
            let damage = d.garrison_fire(
                dt,
                &mut self.mini_frogs,
                self.player,
                self.player_h,
                self.player_eye_h,
            );
            // Only the later waves tick their stun in march().
            for r in &mut d.runners {
                r.delay = (r.delay - dt).max(0.);
            }
            if damage > 0. {
                self.hurt_typed(damage, DamageType::Physical, "守馆奶蛙");
            }
            return;
        }
        d.cooldown = (d.cooldown - dt).max(0.);
        d.pulse = (d.pulse - dt).max(0.);
        d.spawn(dt, &mut self.mini_frogs, &mut self.next_entity_id);
        if d.roof.leaping() {
            // Reserve the leader's roster slot immediately, but keep it
            // out of ground combat throughout the jump.
            return;
        }
        d.check_lines(
            &self.mini_frogs,
            self.player,
            self.mini_walls.as_ref(),
            inside,
        );
        let msg = (cast == Some(5)).then(|| d.broadcast(&self.mini_frogs));
        let mut hits = d.operate_at(
            dt,
            &mut self.mini_frogs,
            xyz(self.player, self.player_h),
            &mut self.life,
        );
        d.cart_impacts(dt, &mut self.mini_frogs, &mut hits);
        let damage = d.march(
            dt,
            &mut self.mini_frogs,
            self.player,
            self.player_h,
            self.player_eye_h,
        );
        if let Some(msg) = msg {
            s.notify(msg);
        }
        if damage > 0. {
            self.hurt_typed(damage, DamageType::Physical, "小奶蛙");
        }
        for (id, damage) in hits {
            if let Some(i) = self.mini_frogs.iter().position(|f| f.id == id) {
                let previous = (self.hit_flash, self.hitmarker_crit);
                self.apply_mini_frog_damage(i, damage);
                (self.hit_flash, self.hitmarker_crit) = previous;
            }
        }
    }
    pub(super) fn finish_defense(&mut self, won: bool) {
        if self.finished() {
            return;
        }
        let s = self.sortie.as_mut().unwrap();
        if let Some(d) = s.defense.as_mut() {
            s.bank = d.cash;
            d.break_time = 0.;
        }
        self.outcome = if won { Result::Won } else { Result::Lost };
        self.cancel_weapon_actions();
    }
    pub(super) fn defense_progress(&mut self, dt: f32, skip_loot: bool) {
        if self.finished() {
            return;
        }
        let s = self.sortie.as_mut().unwrap();
        let d = s.defense.as_mut().unwrap();
        if self.life <= 0. || d.hp <= 0. {
            self.finish_defense(false);
            return;
        }
        if d.counter {
            // A sortie is a voluntary finale. Never count its escort kills
            // towards the endless ranking or pay an extra clear reward.
            if d.break_time <= 0.
                && d.pending < Defense::count_for(d.wave)
                && !self
                    .mini_frogs
                    .iter()
                    .any(|f| d.troop(f.id) == Troop::Boss && f.hp > 0.)
            {
                self.finish_defense(true);
            }
            return;
        }
        if !d.visited || d.break_time > 0. || d.pending > 0 || !self.mini_frogs.is_empty() {
            return;
        }
        // The final pickup for this frame has already been credited. Keep the
        // player in control until they are done, then pay the wave exactly once.
        // Ignore an Enter tap on the kill frame (e.g. an insertion skip).
        d.roof.end_wave();
        if d.loot_time > 0. {
            d.loot_time = (d.loot_time - dt).max(0.);
            if !skip_loot && !s.loot.is_empty() && d.loot_time > 0. {
                return;
            }
            d.loot_time = 0.;
        } else if !s.loot.is_empty() {
            // The wave already counts while the player is collecting packs.
            // Rewards and the draft still wait for the end of scavenging.
            d.record_clear(self.mini_frogs_defeated);
            d.loot_time = LOOT_WINDOW;
            return;
        }
        let reward = d.wave_reward();
        s.value = s.value.saturating_add(reward);
        d.cash = d.cash.saturating_add(reward);
        d.fleet.park();
        d.reward(self.mini_frogs_defeated as u32);
        self.ads = 0.;
        self.ads_toggled = false;
        self.life = (self.life + 45.).min(100.);
        self.armor = (self.armor + 35.).min(MAX_ARMOR);
        s.kit.meds = (s.kit.meds + 1).min(crate::armory::CAPS[2]);
        d.resupply(
            &mut self.ammo,
            &self.unlocked,
            &mut self.magazine,
            [120, 20],
        );
        s.notify("本波已守住 · 弹药、生命和护甲已补充");
    }
}

#[cfg(test)]
mod elevation;
#[cfg(test)]
mod tests;
