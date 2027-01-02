//! Reinforcements come in packets. A lane and a lateral route slot belong
//! to a particular frog for its entire life, even after a swap_remove.
use super::*;
mod detour;
pub(super) use detour::Detour;

const PACKET: usize = 8;
const LIVE_LIMIT: usize = SORTIE_CAP;
const HOLD_TIME: f32 = 2.4;
const GLINT: f32 = 1.45;
const LOCK: f32 = 0.58;
const SIGHT: f32 = 54.;
const RECOVERY: f32 = 0.46;

// Keep the surveyed lane and its knockback path. Height depends on position
// rather than time so a stun half-way across cannot drop a runner into a box.
pub(super) fn vault_height(towers: &[Tower], p: Vec2) -> f32 {
    const RUN_UP: f32 = 2.8;
    let radius = mini_walls::radius(true) + 0.04;
    let mut lift = 0.0f32;
    let mut gate_lift = 0.0f32;
    let mut ceiling = f32::INFINITY;
    let mut canopy = 0.0f32;
    for tower in towers {
        if tower.lift > 0.
            || tower.p.distance_squared(p) > (tower.contact_radius() + radius + RUN_UP).powi(2)
        {
            continue;
        }
        let ground = floor(p);
        // The school gate has a real passage under its suspended crossbar.
        // Only its two uprights require a vault, high enough to clear the roof.
        let arch = tower.kind == 8;
        let mut height = 0.0f32;
        let mut support = 0.0f32;
        let mut roof = 0.0f32;
        for s in tower.solids() {
            let rise = s.top - ground;
            if rise <= 0. || s.base > ground + 4. {
                continue;
            }
            if arch && s.base > floor(tower.p) + 2.65 {
                roof = roof.max(rise);
                if s.gap(p) < radius {
                    ceiling = ceiling.min(s.base - ground);
                    canopy = canopy.max(rise);
                }
                continue;
            }
            let gap = (s.gap(p) - radius).max(0.);
            let ramp = match tower.kind {
                8 => 1.2,
                10 => 0.4, // leave the wide side passages of the turnstile clear
                _ => (rise * 1.5).clamp(0.45, RUN_UP),
            };
            let blend = ease((1. - gap / ramp).max(0.));
            height = height.max(rise * blend);
            if rise > 0.8 {
                support = support.max(blend);
            }
        }
        if arch {
            gate_lift = gate_lift.max(height).max(roof * support);
        } else {
            lift = lift.max(height);
        }
    }
    // Keep the extra margin on oblique jumps over a gate post. A planter
    // under the lintel only needs clearance for the moving actor (the 2.12 m
    // captain plus animation room). Coincident obstacles share a floor.
    let lift = lift.max(gate_lift);
    if gate_lift + 2.55 > ceiling || lift + 2.25 > ceiling {
        lift.max(canopy)
    } else {
        lift
    }
}

// Use actual 3D cover, including gaps and the player's current crouch height.
// Once a sniper locks, both the locked shot and the victim must be exposed.
fn muzzle(f: &MiniFrog, r: &Runner, commander: bool) -> Vec3 {
    if !r.ranged {
        f.center()
    } else if r.troop == Troop::Boss {
        f.origin() + Vec3::Y * 5.
    } else if commander && r.perch == 0. {
        f.origin() + Vec3::Y * 1.32
    } else {
        f.center() + Vec3::Y * 0.24
    }
}

fn blocked_shot(field: &field::Field, towers: &[Tower], from: Vec3, target: Vec3) -> bool {
    field.ray_hit(from, target).is_some()
        || towers
            .iter()
            .any(|tower| tower.ray_hit(from, target).is_some())
}

fn rank(wave: u32, i: usize) -> Troop {
    use Troop::*;
    // Each fifth wave gets exactly one captain, behind the vanguard.
    if wave.is_multiple_of(5) && i == PACKET + (wave as usize / 5) % 2 {
        return Boss;
    }
    let group = match wave {
        2 => [
            Scout, Scout, Regular, Regular, Heavy, Heavy, Regular, Regular,
        ],
        3 => [Scout, Scout, Regular, Regular, Heavy, Heavy, Medic, Medic],
        _ => match wave % 5 {
            1 => [Scout, Regular, Medic, Heavy, Heavy, Medic, Scout, Regular],
            2 => [Scout, Scout, Scout, Regular, Regular, Scout, Sniper, Scout],
            3 => [Heavy, Heavy, Regular, Heavy, Medic, Medic, Sniper, Regular],
            4 => [Scout, Scout, Sniper, Heavy, Regular, Medic, Heavy, Sniper],
            _ => [Regular, Heavy, Scout, Scout, Medic, Regular, Sniper, Medic],
        },
    };
    // Mirror alternate packets. Both lanes get exposed to every role.
    group[(i % PACKET) ^ ((i / PACKET) % 2)]
}

impl Defense {
    pub(crate) fn theme(wave: u32) -> &'static str {
        match wave {
            1 => "夺回图书馆",
            2 => "双路先锋",
            3 => "医护支援",
            _ if wave.is_multiple_of(5) => command::title(wave),
            _ => match wave % 5 {
                1 => "混合编队",
                2 => "先锋突袭",
                3 => "重装护卫",
                4 => "狙击压制",
                _ => "首领来袭",
            },
        }
    }

    pub(crate) fn count_for(wave: u32) -> usize {
        if wave < 2 {
            return 0;
        }
        12 + 4 * wave.saturating_sub(2).min(18) as usize
    }

    pub(in crate::invasion::extraction) fn first_lane(wave: u32) -> usize {
        (wave % 2) as usize
    }

    // Reorder the same roster, including its route slots, medics and captain.
    // The opening wave of reinforcements gives the player 17 s to change
    // flanks. Split bigger waves into alternating groups of up to eight.
    fn deployment(&self, sent: usize) -> (usize, f32) {
        let pace = 1. - 0.023 * (self.wave.saturating_sub(2) as f32).min(20.);
        if !self.relaxed {
            let gap = if (sent + 1).is_multiple_of(PACKET) {
                2.3
            } else if sent.is_multiple_of(2) {
                0.31
            } else {
                0.68
            };
            return (sent, gap * pace);
        }
        let per_lane = Self::count_for(self.wave) / 2;
        let group = per_lane.div_ceil(per_lane.div_ceil(PACKET));
        let base = sent / (2 * group) * (2 * group);
        let size = group.min(per_lane - base / 2);
        let offset = sent - base;
        let lane = Self::first_lane(self.wave) ^ usize::from(offset >= size);
        let index = base + 2 * (offset % size) + lane;
        let gap = if !(offset + 1).is_multiple_of(size) {
            0.6 * pace
        } else {
            match self.wave {
                2 => 14.,
                3 => 11.,
                4 => 6.,
                5 => 5.,
                _ => (24. / self.wave as f32).max(1.6) + pace,
            }
        };
        (index, gap)
    }

    pub(in crate::invasion::extraction) fn lane(&self, id: u32) -> Option<usize> {
        self.runners.iter().find(|r| r.id == id).map(|r| r.lane)
    }

    pub(in crate::invasion::extraction) fn pending_lane(&self) -> Option<usize> {
        (self.wave > 1 && self.pending > 0)
            .then(|| self.deployment(Self::count_for(self.wave) - self.pending).0 % 2)
    }

    // Predict only the next change of flank. If the active-actor cap can
    // intervene, a countdown would promise a spawn time we cannot guarantee.
    pub(in crate::invasion::extraction) fn next_flank(&self, alive: usize) -> Option<(usize, u32)> {
        if !self.relaxed || self.wave < 2 || self.pending == 0 {
            return None;
        }
        let total = Self::count_for(self.wave);
        let sent = total - self.pending;
        let current = self.deployment(sent.saturating_sub(1)).0 % 2;
        let mut seconds = self.clock.max(0.);
        for i in sent..total {
            if alive + i - sent >= LIVE_LIMIT {
                break;
            }
            let (index, gap) = self.deployment(i);
            if index % 2 != current {
                return Some((index % 2, seconds.ceil() as u32));
            }
            seconds += gap;
        }
        None
    }

    pub(super) fn begin(&mut self) {
        self.wave = self.wave.saturating_add(1);
        self.breached = false;
        self.pending = Self::count_for(self.wave);
        self.clock = 0.;
        self.command = Default::default();
        self.routes.next_wave();
        self.runners.clear();
        self.cooldown = 0.;
        self.pulse = 0.;
        self.break_time = 0.;
    }

    pub(super) fn spawn(&mut self, dt: f32, actors: &mut Vec<MiniFrog>, next: &mut u32) {
        self.retire_runners(actors);
        if self.pending == 0 {
            return;
        }
        // Don't accumulate a burst of missed spawns while the field is full.
        self.clock = self.clock.max(0.) - dt;
        let difficulty = self.wave.saturating_sub(2) as f32;
        let scale = 1. + 0.052 * difficulty.min(18.) + 0.19 * (difficulty - 18.).max(0.).sqrt();
        // Late waves scale in durability, not simultaneous actor count or speed.
        let growth = if self.relaxed {
            1.
        } else {
            1. + (difficulty - 6.).clamp(0., 100.) * 0.012
        };
        while self.pending > 0 && self.clock <= 0. && actors.len() < LIVE_LIMIT {
            let (index, gap) = self.deployment(Self::count_for(self.wave) - self.pending);
            let lane = index % 2;
            // approach.rs has six surveyed and collision-checked tracks per side.
            let slot = (index / 2) % 6;
            let mut troop = rank(self.wave, index);
            if self.counter {
                if self.pending == Self::count_for(self.wave) {
                    troop = Troop::Boss;
                } else if troop == Troop::Boss {
                    troop = Troop::Heavy;
                }
            }
            let mother = self.counter && troop == Troop::Boss;
            let hp = scale
                * growth
                * match troop {
                    Troop::Regular => 54.,
                    Troop::Scout => 36.,
                    Troop::Heavy => 130.,
                    Troop::Medic => 48.,
                    Troop::Sniper => 64.,
                    Troop::Boss if mother => {
                        if self.relaxed {
                            620.
                        } else {
                            925.
                        }
                    }
                    Troop::Boss => command::health(self.wave, self.relaxed),
                };
            actors.push(MiniFrog {
                student: usize::MAX,
                id: *next,
                pos: if mother {
                    command::COURT
                } else {
                    approach::spawn(lane, slot)
                },
                y: 0.,
                yaw: 0.,
                hp,
                max_hp: hp,
                hop_phase: index as f32 * 1.7,
                attack_cd: 0.8,
                elite: matches!(troop, Troop::Heavy | Troop::Boss),
                hit_flash: 0.,
            });
            self.runners.push(Runner {
                id: *next,
                troop,
                lane,
                slot,
                ranged: troop == Troop::Sniper || mother,
                heal_cd: HEAL_INTERVAL,
                ..Default::default()
            });
            *next = next.wrapping_add(1).max(1);
            self.pending -= 1;
            self.clock += self.command.deployment_gap(gap);
        }
    }

    pub(crate) fn threat(&self) -> (bool, f32) {
        let mut scope = false;
        let mut capture: f32 = 0.;
        for r in &self.runners {
            scope |= r.ranged && r.windup > 0.;
            capture = capture.max(r.capture / HOLD_TIME);
        }
        (scope, capture)
    }

    // Do the same segment test at both ends of the windup. A target can
    // duck behind a wall after the warning appears and still avoid the hit.
    pub(super) fn check_lines(
        &mut self,
        actors: &[MiniFrog],
        player: Vec2,
        outside: Option<&mini_walls::Grid>,
        inside: Option<&mini_walls::Grid>,
    ) {
        let indoor = hall::inside(player);
        let grid = if indoor { inside } else { outside };
        let mut hunting = self.runners.iter().filter(|r| r.detour.hunting()).count();
        for r in &mut self.runners {
            let Some(f) = actors.iter().find(|f| f.id == r.id) else {
                r.windup = 0.;
                r.capture = 0.;
                continue;
            };
            if self.wave > 1 && r.detour.ready() && !r.airborne_cart() {
                let quota = if self.relaxed { 1 } else { 3 };
                if r.divert(
                    f,
                    (hunting < quota && !indoor).then_some(player),
                    outside,
                    &self.field,
                    &self.towers,
                ) {
                    hunting += 1;
                }
            }
            let range = if r.ranged { SIGHT } else { 3. };
            r.blocked = f.pos.distance_squared(player) > range * range
                || hall::inside(f.pos) != indoor
                || grid.is_some_and(|g| !g.sight(f.pos, player));
        }
    }

    // Both the indoor garrison and the advancing troops use this windup.
    // The caller owns movement and the ordinary attack cooldown in each mode.
    pub(super) fn garrison_fire(
        &mut self,
        dt: f32,
        actors: &mut [MiniFrog],
        player: Vec2,
        feet: f32,
        eye: f32,
    ) -> f32 {
        // Keep the original single warning per class in the relaxed preset.
        let limits = if self.relaxed { [1, 1] } else { [3, 2] };
        let mut attacking = [0_usize; 2];
        for r in &self.runners {
            attacking[usize::from(r.ranged)] += usize::from(r.windup > 0.);
        }
        let mut damage: f32 = 0.;
        for f in actors {
            let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) else {
                continue;
            };
            r.recover = (r.recover - dt).max(0.);
            if r.crew.busy()
                || r.airborne_cart()
                || r.detour.lured()
                || r.recoil > 0.
                || r.delay > 0.
                || f.hp <= 0.
            {
                r.windup = 0.;
                r.recover = 0.;
                continue;
            }
            if r.recover > 0. {
                if !r.ranged {
                    // The bounce decays after contact; the damage window is closed.
                    let fall = (r.recover / RECOVERY).powi(2);
                    f.y = r.walking_lift(&self.towers, f.pos) + 0.46 * fall;
                    f.hop_phase = PI * 0.5 * fall;
                }
                continue;
            }
            let from = muzzle(f, r, self.wave == 1);
            let target = xyz(player, feet + (eye - feet) * 0.63);
            let reachable = if r.ranged {
                from.distance_squared(target) <= SIGHT * SIGHT
            } else {
                player_overlaps_height(feet, eye, f.vertical_span())
            };
            let radius = match r.troop {
                Troop::Boss if self.counter => SIGHT,
                Troop::Boss => 2.55,
                Troop::Heavy => 2.1,
                Troop::Sniper => SIGHT,
                _ => 1.85,
            };
            let busy = &mut attacking[usize::from(r.ranged)];
            let locked = r.ranged && r.windup > 0. && r.windup <= LOCK;
            let blocked = r.blocked
                || !reachable
                || f.pos.distance_squared(player) > radius * radius
                || blocked_shot(&self.field, &self.towers, from, target)
                || (locked && blocked_shot(&self.field, &self.towers, from, xyz(r.aim, r.aim_y)));
            if r.windup <= 0. {
                if *busy >= limits[usize::from(r.ranged)] || f.attack_cd > 0. || blocked {
                    continue;
                }
                *busy += 1;
                r.aim = player;
                r.aim_y = target.y;
                r.aim_floor = feet;
                r.windup = r.windup_time();
            } else if blocked {
                r.windup = 0.;
                f.attack_cd = 0.85;
                continue;
            } else {
                // Freeze the reticle before impact. A late sidestep works.
                if r.ranged && r.windup > LOCK {
                    r.aim = player;
                    r.aim_y = target.y;
                    r.aim_floor = feet;
                }
                r.windup = (r.windup - dt).max(0.);
            }
            turn(f, r.aim - f.pos, dt);
            f.hop_phase = PI * 0.5 * (r.windup / r.windup_time());
            let lift = r.perch.max(r.walking_lift(&self.towers, f.pos));
            f.y = lift + 0.08 * f.hop_phase.sin();
            if !r.ranged && r.windup < 0.18 {
                // Start the hop *before* testing the hit, without moving
                // the navigation anchor through a door or off the stairs.
                f.hop_phase = PI * 0.5 * (1. - r.windup / 0.18);
                f.y = lift + 0.46 * f.hop_phase.sin();
            }
            if r.windup > 0. {
                continue;
            }
            let (spread, power, cooldown) = match r.troop {
                Troop::Boss if self.counter => (0.78, 24., 3.4),
                Troop::Sniper => (0.78, 24., 3.8),
                Troop::Boss => (1.55, 26., 2.5),
                Troop::Heavy => (1.24, 17., 2.3),
                _ => (1.05, 11., 1.95),
            };
            r.recover = RECOVERY;
            f.attack_cd = cooldown;
            if reachable
                && player.distance_squared(r.aim) <= spread * spread
                && f.pos.distance_squared(player) <= radius * radius
                && (!r.ranged || (feet..=eye + 0.18).contains(&r.aim_y))
            {
                // If two telegraphs coincide, only the stronger one counts.
                damage = damage.max(power * r.outgoing());
            }
        }
        damage
    }

    pub(super) fn march(
        &mut self,
        dt: f32,
        actors: &mut [MiniFrog],
        player: Vec2,
        feet: f32,
        eye: f32,
    ) -> f32 {
        // Chaining stun and knockback must not turn an otherwise harmless
        // layout into an endless soft lock. Negative resolve is a brief,
        // visible immunity window. Slow fields still work during it.
        let fury = self.roof.fury();
        for r in &mut self.runners {
            r.detour.tick(dt);
            if fury && r.troop == Troop::Heavy {
                // Keep the ordinary blue resistance ring and preserve any
                // longer immunity already earned by repeated interrupts.
                r.resolve = r.resolve.min(-dt - 0.08);
            }
            if r.resolve < 0. {
                r.resolve = (r.resolve + dt).min(0.);
                r.delay = 0.;
                r.recoil = 0.;
            } else if r.recoil > 0. || r.delay > 0. {
                r.resolve += dt;
                if r.resolve >= 3. {
                    r.resolve = -4.;
                }
            } else {
                r.resolve = (r.resolve - dt * 0.15).max(0.);
            }
        }
        self.step_crew(actors, dt);
        let mut positions = [(Vec2::ZERO, 0, 0); ACTOR_CAP];
        for (i, f) in actors.iter_mut().enumerate() {
            let step = self
                .runners
                .iter()
                .find(|r| r.id == f.id)
                .map_or(0, |r| r.step);
            positions[i] = (f.pos, step, f.id);
            f.attack_cd = (f.attack_cd - dt).max(0.);
            f.hit_flash = (f.hit_flash - dt).max(0.);
        }
        let damage = self.garrison_fire(dt, actors, player, feet, eye);
        self.choose_routes(actors);
        self.pick_trails(actors, dt);
        self.command_step(dt, actors);
        let positions = &positions[..actors.len()];
        // Resolve support only after everyone has moved. Multiple nearby
        // medics can pulse, but a given ally can receive only one heal per tick.
        let mut pulses = [None; ACTOR_CAP];
        let mut breaches = [None; ACTOR_CAP];
        for (i, f) in actors.iter_mut().enumerate() {
            let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) else {
                continue;
            };
            if r.airborne_cart() {
                continue;
            }
            let speed = if f.pos.y < -166. {
                13.5
            } else {
                6.2 + 0.36 * self.wave.min(14) as f32
            };
            let (stride, breach) = match r.troop {
                Troop::Regular => (1., 7.),
                Troop::Scout => (1.21, 4.),
                Troop::Heavy => (0.84, 15.),
                Troop::Medic => (0.86, 4.),
                Troop::Sniper => (0.95, 6.),
                Troop::Boss => (0.81, 22.),
            };
            let pace = if self.counter && r.troop == Troop::Boss {
                0.
            } else {
                stride
                    * r.pace_factor()
                    * self.command.haste(f.pos, f.id)
                    * self.roof.flank(r.lane)
                    * if fury { 1.3 } else { 1. }
            };
            let back = r.recoil.min(dt);
            let halted = r.delay > 0. || back > 0.;
            r.recoil -= back;
            r.slow = (r.slow - dt).max(0.);
            r.delay = (r.delay - dt).max(0.);
            r.heal_flash = (r.heal_flash - dt / HEAL_FLASH).max(0.);
            if r.crew.busy() {
                r.capture = 0.;
                continue;
            }
            if r.windup <= 0. && r.recover <= 0. {
                let old = f.pos;
                let distance = if back > 0. {
                    -18. * back
                } else if halted {
                    0.
                } else {
                    speed * pace * dt
                };
                if r.detour.travel(f, distance, dt) {
                    r.capture = 0.;
                    continue;
                }
                let mut center = None;
                let distance = r.passage(&self.towers, old, distance, dt, &mut center);
                breaches[i] = center.map(|p| (p, r.outgoing()));
                if distance != 0. {
                    let (step, cursor) = (r.step, r.trail.cursor);
                    r.follow(&mut f.pos, distance);
                    let delta = f.pos - old;
                    // Brake behind a slower runner without stepping sideways
                    // off the side stairs or through a glass panel.
                    // Later route segments have priority. At the same bend
                    // break ties by spawn ID, so no pair can wait on each other.
                    let blocked = distance > 0.
                        && positions.iter().any(|(p, segment, id)| {
                            let offset = *p - old;
                            (*segment > step || (*segment == step && *id < f.id))
                                && offset.dot(delta) > 0.
                                && p.distance_squared(f.pos) < 1.25 * 1.25
                        });
                    if blocked {
                        f.pos = old;
                        (r.step, r.trail.cursor) = (step, cursor);
                    } else {
                        turn(f, delta * distance.signum(), dt);
                    }
                }
                let moving = f.pos != old;
                f.hop_phase += dt * if moving { 8.3 * pace } else { 3.2 };
                f.y = r.walking_lift(&self.towers, f.pos)
                    + f.hop_phase.sin().abs() * if moving { 0.46 } else { 0.12 };
            }
            if self.roof.landed > 0.47 && r.troop != Troop::Boss && r.delay > 0. {
                let u = (1.15 - self.roof.landed) / 0.68;
                f.y += 7. * u * (1. - u);
            }
            if r.troop == Troop::Medic && !halted && f.hp > 0. {
                r.heal_cd -= dt;
                if r.heal_cd <= 0. {
                    r.heal_cd = HEAL_INTERVAL;
                    pulses[i] = Some((f.id, f.pos, r.lane));
                }
            }
            // A short capture radius leaves room to contest from both lanes.
            // Knockback or stun cancels the channel instead of pausing it.
            if !halted && f.pos.distance_squared(approach::GOAL) <= 3.5 * 3.5 {
                r.capture += dt;
                if r.capture >= HOLD_TIME {
                    r.capture = 0.;
                    // Repairs must not turn a breached wave back into a flawless one.
                    self.breached = true;
                    self.hp = (self.hp - breach * r.outgoing()).max(0.);
                }
            } else {
                r.capture = 0.;
            }
        }
        for (center, factor) in breaches.into_iter().flatten() {
            self.damage_if(38. * factor, |b| {
                b.lift == 0. && b.p.distance_squared(center) < 0.12
            });
        }
        for f in actors {
            if f.hp > 0.
                && f.hp < f.max_hp
                && pulses.iter().flatten().any(|&(id, center, lane)| {
                    f.id != id
                        && self.runners.iter().any(|r| r.id == f.id && r.lane == lane)
                        && f.pos.distance_squared(center) <= HEAL_RADIUS * HEAL_RADIUS
                })
            {
                f.hp = (f.hp + 10.).min(f.max_hp);
                if let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) {
                    r.heal_flash = 1.;
                }
            }
        }
        damage
    }
}

impl Runner {
    fn windup_time(&self) -> f32 {
        match self.troop {
            _ if self.ranged => GLINT,
            Troop::Heavy | Troop::Boss => 0.82,
            Troop::Scout => 0.5,
            _ => 0.63,
        }
    }
}

pub(super) fn turn(f: &mut MiniFrog, direction: Vec2, dt: f32) {
    if direction.length_squared() > 0.000001 {
        let a = (-direction.x).atan2(direction.y) - f.yaw;
        f.yaw += a.sin().atan2(a.cos()) * (1. - (-14. * dt).exp());
    }
}

// Only emit unlit actor geometry. No invisible hitboxes in the attack cues.
pub(super) fn band(s: &mut Scene, p: Vec3, r: f32, progress: f32, start: f32, color: u32) {
    let arc = TAU * progress.clamp(0., 1.);
    let point = |i: i32| {
        let (sn, cs) = (start + arc * i as f32 / 20.).sin_cos();
        vec3(cs, 0., sn)
    };
    let mut a = point(0);
    for i in 1..=20 {
        let b = point(i);
        let inner = r - 0.075;
        s.quad(
            [p + a * inner, p + b * inner, p + b * r, p + a * r],
            c(color),
            32.,
        );
        a = b;
    }
}

fn gleam(s: &mut Scene, p: Vec3, right: Vec3, size: f32, tint: u32) {
    for (v, w) in [(right, Vec3::Y), (Vec3::Y, right)] {
        let a = v * size;
        let b = w * (size * 0.19);
        s.quad([p - a, p - b, p + a, p + b], c(tint), 32.);
    }
}

impl Defense {
    pub(super) fn warning(&self, s: &mut Scene, actors: &[MiniFrog], player: Vec2, t: f32) {
        for r in &self.runners {
            let pollen = r.outgoing() < 1.;
            if !pollen
                && !r.detour.lured()
                && r.windup <= 0.
                && r.capture <= 0.
                && r.recover <= 0.
                && r.troop != Troop::Boss
                && r.resolve >= 0.
            {
                continue;
            }
            let Some(f) = actors.iter().find(|a| a.id == r.id) else {
                continue;
            };
            let base = floor(f.pos) + r.perch.max(r.walking_lift(&self.towers, f.pos));
            let foot = xyz(f.pos, base + 0.07);
            let forward = (player - f.pos).normalize_or(Vec2::Y);
            let right = xyz(forward.perp(), 0.);
            if pollen {
                // Pale drifting grains linger until the last weakening effect ends.
                for i in 0..3 {
                    let u = (t * 0.76 + i as f32 / 3. + (r.id % 7) as f32 * 0.14).fract();
                    let side = (u * TAU).cos() * 0.78;
                    let point = f.origin() + right * side + Vec3::Y * (0.37 + u * f.height());
                    gleam(s, point, right, 0.105 * (u * PI).sin(), 0xffefab);
                }
            }
            if r.detour.lured() {
                let note = f.origin() + Vec3::Y * (f.height() + 0.23 + 0.08 * (t * 9.).sin());
                for (p, x, y) in [
                    (note, 0.08, 0.055),
                    (note + right * 0.06 + Vec3::Y * 0.12, 0.018, 0.12),
                    (note + right * 0.12 + Vec3::Y * 0.22, 0.075, 0.026),
                ] {
                    let a = right * x;
                    let b = Vec3::Y * y;
                    s.quad(
                        [p - a - b, p + a - b, p + a + b, p - a + b],
                        c(0xff6498),
                        32.,
                    );
                }
            }
            if r.resolve < 0. {
                band(s, foot, 0.74, -r.resolve * 0.25, -t * 4., 0xa8e7ff);
            }
            if r.troop == Troop::Boss {
                // The captain carries an orbiting gold crown and a health pip.
                band(s, foot, 1.04, 0.77, t * 2., 0xffa223);
                let top = xyz(f.pos, base + if self.counter { 6.75 } else { 2.50 });
                let fill = (f.hp / f.max_hp).clamp(0., 1.);
                for i in 0..3 {
                    let a = t * 2. + i as f32 * TAU / 3.;
                    let gem = top + vec3(a.cos(), 0., a.sin()) * 0.36;
                    gleam(s, gem, right, 0.19, 0xffd247);
                }
                let bar = top + Vec3::Y * 0.36 - right * 0.81;
                let dy = Vec3::Y * 0.065;
                let end = bar + right * (1.62 * fill);
                s.quad([bar - dy, end - dy, end + dy, bar + dy], c(0xff6744), 32.);
                let (ratio, broken) = r.guard_meter();
                let base = bar - Vec3::Y * 0.15;
                let h = dy * 0.58;
                for (width, tone, depth) in [
                    (1., 0x132231, 0.),
                    (ratio, if broken { 0xffd159 } else { 0x5acbff }, 0.012),
                ] {
                    let start = base + xyz(forward, 0.) * depth;
                    let end = start + right * (1.62 * width);
                    s.quad([start - h, end - h, end + h, start + h], c(tone), 32.);
                }
            }
            if r.capture > 0. {
                band(
                    s,
                    foot + Vec3::Y * 0.01,
                    0.86,
                    r.capture / HOLD_TIME,
                    -PI * 0.5,
                    0xff4c36,
                );
            }
            if r.windup <= 0. && r.recover <= 0. {
                continue;
            }
            let at = xyz(r.aim, r.aim_floor);
            if r.ranged {
                // Gold while tracking, red once the shot can be sidestepped.
                let flash = r.recover > 0.36;
                if !flash && r.windup <= 0. {
                    continue;
                }
                let tint = if flash {
                    0xfff8cd
                } else if r.windup > LOCK {
                    0xffac26
                } else {
                    0xff3038
                };
                let src = muzzle(f, r, self.wave == 1) + xyz(forward, 0.) * 0.47;
                let size = 0.16 + 0.12 * (1. - r.windup / GLINT) + 0.05 * (t * 29.).sin();
                gleam(s, src, right, size, tint);
                let end = xyz(r.aim, r.aim_y);
                for axis in [right, Vec3::Y] {
                    let w = axis * if flash { 0.055 } else { 0.014 };
                    s.quad([src - w, src + w, end + w, end - w], c(tint), 32.);
                }
                band(s, at + Vec3::Y * 0.08, 0.78, 1., 0., tint);
            } else if r.windup > 0. {
                let progress = 1. - r.windup / r.windup_time();
                let spread = match r.troop {
                    Troop::Boss => 1.55,
                    Troop::Heavy => 1.24,
                    _ => 1.05,
                };
                band(
                    s,
                    at + Vec3::Y * 0.08,
                    spread,
                    progress.max(0.06),
                    -PI * 0.5,
                    0xff7138,
                );
                let top = f.origin() + Vec3::Y * (f.height() + 0.24);
                gleam(s, top, right, 0.11 + progress * 0.12, 0xff8429);
            } else if r.recover > 0.28 {
                let height = 0.1 + 0.6 * (RECOVERY - r.recover);
                band(
                    s,
                    at + Vec3::Y * height,
                    0.4 + height * 3.,
                    1.,
                    0.,
                    0xffd467,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single(role: Troop) -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        let mut actors = Vec::new();
        d.begin();
        let mut next = 1;
        d.spawn(0., &mut actors, &mut next);
        d.runners[0].troop = role;
        d.runners[0].ranged = role == Troop::Sniper;
        // An unobstructed lane for isolated windup tests. The centre line
        // now has a physical barricade at z = -145 even without a grid.
        actors[0].pos = pt(22., -150.);
        actors[0].attack_cd = 0.;
        (d, actors)
    }

    #[test]
    fn a_scout_can_pursue_but_returns_to_its_lane_without_cutting_through_cover() {
        let (mut d, mut actors) = single(Troop::Scout);
        let start = actors[0].pos;
        let player = start + Vec2::X * 6.;
        d.towers.push(Tower::new(1, start.lerp(player, 0.5), 0.3));
        d.check_lines(&actors, player, None, None);
        assert!(!d.runners[0].detour.off_route());
        d.towers.clear();
        d.runners[0].detour.tick(0.3);
        d.check_lines(&actors, player, None, None);
        assert!(d.runners[0].detour.hunting());
        d.march(0.1, &mut actors, player, 0., 1.64);
        assert!(actors[0].pos.x > start.x + 0.4);
        for _ in 0..50 {
            d.march(0.1, &mut actors, Vec2::splat(500.), 0., 1.64);
            if !d.runners[0].detour.off_route() {
                break;
            }
        }
        assert_eq!(actors[0].pos, start);
        assert!(!d.runners[0].detour.ready());
    }

    #[test]
    fn volley_limits_preserve_relaxed_and_use_the_strongest_telegraphed_hit() {
        for relaxed in [false, true] {
            let mut d = Defense::new();
            d.relaxed = relaxed;
            d.begin();
            let mut actors = vec![];
            d.spawn(40., &mut actors, &mut 1);
            let player = pt(22., -149.);
            for (i, (r, f)) in d.runners.iter_mut().zip(&mut actors).enumerate() {
                r.troop = if i < 4 { Troop::Regular } else { Troop::Sniper };
                r.ranged = i >= 4;
                r.pollinate(2, 0.);
                f.pos = player - Vec2::Y;
                f.attack_cd = 0.;
                f.elite = false;
            }
            assert_eq!(d.garrison_fire(0.1, &mut actors, player, 0., 1.64), 0.);
            let mut counts = [0; 2];
            for r in &d.runners {
                if r.windup > 0. {
                    counts[usize::from(r.ranged)] += 1;
                }
            }
            assert_eq!(counts, if relaxed { [1, 1] } else { [3, 2] });
            assert_eq!(
                d.garrison_fire(1.5, &mut actors, player, 0., 1.64),
                24. * 0.75
            );
        }
    }

    #[test]
    fn speaker_lures_a_rifleman_but_not_a_captain() {
        for role in [Troop::Sniper, Troop::Boss] {
            let (mut d, mut actors) = single(role);
            let start = actors[0].pos;
            d.towers.push(Tower::new(3, start + Vec2::X * 7., 0.));
            let player = Vec2::splat(500.);
            d.operate(0.1, &mut actors, player, &mut 100.);
            d.check_lines(&actors, player, None, None);
            assert_eq!(d.runners[0].detour.lured(), role == Troop::Sniper);
            if role == Troop::Sniper {
                d.march(0.1, &mut actors, player, 0., 1.64);
                assert!(actors[0].pos.x > start.x);
                assert_eq!(d.runners[0].windup, 0.);
            }
        }
    }

    #[test]
    fn relaxed_second_wave_separates_arrivals_at_the_real_stairs() {
        for relaxed in [false, true] {
            let mut d = Defense::new();
            d.relaxed = relaxed;
            d.begin();
            let mut actors = Vec::new();
            let mut next = 1;
            let mut arrival = [None; 2];
            for i in 0..600 {
                d.spawn(0.1, &mut actors, &mut next);
                if i == 35 && relaxed {
                    assert_eq!(actors.len(), 6);
                    assert!(d.runners.iter().all(|r| r.lane == 0));
                    assert_eq!(d.pending_lane(), Some(1));
                    assert_eq!(d.next_flank(actors.len()), Some((1, 14)));
                }
                d.march(0.1, &mut actors, pt(500., 500.), 0., 1.64);
                for f in &actors {
                    if approach::stair_height(f.pos).is_some() {
                        arrival[d.lane(f.id).unwrap()].get_or_insert(i as f32 * 0.1);
                    }
                }
                if arrival.iter().all(Option::is_some) {
                    break;
                }
            }
            let [west, east] = arrival.map(Option::unwrap);
            println!(
                "wave 2, relaxed={relaxed}, first stair arrival: west {west:.1}s, east {east:.1}s"
            );
            if relaxed {
                assert!((14.0..=20.0).contains(&(east - west)), "{west} / {east}");
            } else {
                assert!((east - west).abs() < 2., "{west} / {east}");
            }
        }
    }

    #[test]
    fn relaxed_groups_alternate_without_changing_roles_or_lane_slots() {
        let mut d = Defense::new();
        d.relaxed = true;
        for wave in (2..=24).chain([500, u32::MAX]) {
            d.wave = wave - 1;
            d.begin();
            let count = d.pending;
            let first = usize::from(wave % 2 == 1);
            assert_eq!(d.pending_lane(), Some(first));
            assert_eq!(d.next_flank(0).unwrap().0, 1 - first);
            assert_eq!(d.next_flank(LIVE_LIMIT), None);
            let mut indices = Vec::new();
            let mut last = first;
            let mut length = 0;
            for sent in 0..count {
                let (index, gap) = d.deployment(sent);
                assert!(gap.is_finite() && gap > 0.);
                if last != index % 2 {
                    last = index % 2;
                    length = 0;
                }
                length += 1;
                assert!(length <= PACKET);
                indices.push(index);
            }
            // The original index fully determines rank, route slot and lane.
            indices.sort_unstable();
            assert_eq!(indices, (0..count).collect::<Vec<_>>());
        }
    }

    #[test]
    fn relaxed_late_wave_replenishes_both_routes_after_actor_cap() {
        let mut d = Defense::new();
        d.relaxed = true;
        d.wave = 19;
        d.begin();
        let mut actors = Vec::new();
        let mut next = 1;
        let mut reached = [0, 0];
        let mut bosses = 0;
        for _ in 0..2400 {
            d.spawn(0.1, &mut actors, &mut next);
            assert!(actors.len() <= LIVE_LIMIT);
            d.march(0.1, &mut actors, pt(500., 500.), 0., 1.64);
            actors.retain(|f| {
                if !hall::inside(f.pos) {
                    return true;
                }
                reached[d.lane(f.id).unwrap()] += 1;
                bosses += usize::from(d.troop(f.id) == Troop::Boss);
                false
            });
            if d.pending == 0 && actors.is_empty() {
                break;
            }
        }
        assert_eq!(reached, [Defense::count_for(20) / 2; 2]);
        assert_eq!(bosses, 1);
        assert_eq!(d.pending_lane(), None);
        assert_eq!(d.next_flank(0), None);
    }

    #[test]
    fn both_attacks_telegraph_hit_or_miss_and_have_recovery() {
        for role in [Troop::Regular, Troop::Sniper] {
            for dodge in [true, false] {
                let (mut d, mut actors) = single(role);
                let range = if role == Troop::Sniper { 32. } else { 1. };
                let player = actors[0].pos + Vec2::Y * range;
                assert_eq!(d.garrison_fire(0.1, &mut actors, player, 0., 1.64), 0.);
                assert!(d.runners[0].windup > 0.);
                assert_eq!(d.threat().0, role == Troop::Sniper);
                let mut damage = 0.;
                for _ in 0..20 {
                    let p = if dodge && d.runners[0].windup < 0.4 {
                        player + Vec2::X * 1.25
                    } else {
                        player
                    };
                    damage += d.garrison_fire(0.1, &mut actors, p, 0., 1.64);
                    if d.runners[0].recover > 0. {
                        break;
                    }
                }
                assert!(d.runners[0].recover > 0. && actors[0].attack_cd > 0.);
                assert_eq!(damage > 0., !dodge);
            }
        }
    }

    #[test]
    fn breaking_sight_cancels_a_live_sniper_lock() {
        let (mut d, mut actors) = single(Troop::Sniper);
        let player = actors[0].pos + Vec2::Y * 20.;
        let mut stage = Scene::default();
        stage.wall(player.x, -145., 3., 1.);
        let grid = mini_walls::Grid::from_walls(&stage.walls);
        d.garrison_fire(0.1, &mut actors, player, 0., 1.64);
        assert!(d.threat().0);
        d.check_lines(&actors, player, Some(&grid), None);
        assert_eq!(d.garrison_fire(1.5, &mut actors, player, 0., 1.64), 0.);
        assert!(!d.threat().0);
    }

    #[test]
    fn deployed_cover_blocks_swipes_and_cancels_a_live_sniper_lock() {
        for role in [Troop::Regular, Troop::Sniper] {
            let (mut d, mut actors) = single(role);
            let start = actors[0].pos;
            let distance = if role == Troop::Sniper { 16. } else { 1.8 };
            let player = start + Vec2::Y * distance;
            assert_eq!(d.garrison_fire(0.1, &mut actors, player, 0., 1.64), 0.);
            assert!(d.runners[0].windup > 0.);
            d.towers.push(Tower::new(1, start.lerp(player, 0.5), 0.3));
            assert_eq!(d.garrison_fire(1.6, &mut actors, player, 0., 1.64), 0.);
            assert_eq!(d.runners[0].windup, 0.);
            assert_eq!(d.runners[0].recover, 0.);
            actors[0].attack_cd = 0.;
            d.garrison_fire(0.1, &mut actors, player, 0., 1.64);
            assert_eq!(d.runners[0].windup, 0.);
            d.towers[0] = Tower::new(8, start.lerp(player, 0.5), 0.);
            d.garrison_fire(0.1, &mut actors, player, 0., 1.64);
            assert!(d.runners[0].windup > 0.);
        }
    }

    #[test]
    fn vault_respects_open_gate_turnstile_lanes_and_low_bumps() {
        let p = approach::front(0);
        let yaw = PI * 0.25;
        let across = Vec2::from_angle(-yaw);
        let gate = [Tower::new(8, p, yaw)];
        assert_eq!(vault_height(&gate, p), 0.);
        assert!(vault_height(&gate, p + across * 2.42) > 3.3);
        for i in -60..=60 {
            let q = p + across * (i as f32 * 0.05);
            let feet = floor(q) + vault_height(&gate, q);
            for s in gate[0].solids() {
                assert!(!s.overlaps(q, mini_walls::radius(true), feet, feet + 2.55));
            }
        }
        let lanes = [Tower::new(10, p, yaw)];
        for sign in [-1., 1.] {
            assert_eq!(vault_height(&lanes, p + across * (1.75 * sign)), 0.);
        }
        let bump = [Tower::new(0, p, yaw)];
        assert!((0.1..=0.25).contains(&vault_height(&bump, p)));
    }

    #[test]
    fn overlapping_gates_keep_the_low_path_unless_the_opening_is_blocked() {
        let p = approach::front(0);
        let yaw = 0.37;
        let forward = Vec2::from_angle(-yaw).perp();
        let mut towers = vec![Tower::new(8, p, yaw), Tower::new(8, p, yaw + PI)];
        for kind in [0, 4] {
            towers.push(Tower::new(kind, p, yaw));
            let mut last = 0.;
            for i in -60..=60 {
                let q = p + forward * (i as f32 * 0.05);
                let lift = vault_height(&towers, q);
                assert_eq!(lift, vault_height(&towers[2..], q));
                assert!((lift - last).abs() < 0.08);
                last = lift;
                let feet = floor(q) + lift;
                for s in towers.iter().flat_map(Tower::solids) {
                    assert!(!s.overlaps(q, mini_walls::radius(true), feet, feet + 2.25));
                }
            }
        }
        let low = vault_height(&towers, p);
        assert!((0.60..0.65).contains(&low));
        towers.reverse();
        assert_eq!(vault_height(&towers, p), low);
        towers.push(Tower::new(8, p, yaw + PI * 0.5));
        assert_eq!(vault_height(&towers, p), low);
        towers.push(Tower::new(1, p, yaw));
        assert!(vault_height(&towers, p) > 3.96);
    }

    #[test]
    fn rotated_obstacles_allow_progress_without_clipping_even_when_stunned() {
        for kind in 0..works::NAMES.len() {
            let (mut d, mut actors) = single(Troop::Heavy);
            let p = approach::front(0) + pt(1.5, 0.); // lane zero, first route slot
            d.towers.push(Tower::new(kind, p, 0.28));
            let r = &mut d.runners[0];
            let f = &mut actors[0];
            f.elite = true;
            f.pos = p;
            r.step = 8;
            approach::advance(&mut f.pos, r.lane, r.slot, &mut r.step, -7.);
            let mut stunned = false;
            for _ in 0..210 {
                if !stunned && actors[0].pos.distance(p) < 0.4 {
                    d.runners[0].delay = 0.3;
                    stunned = true;
                }
                d.march(0.02, &mut actors, pt(500., 500.), 0., 1.64);
                let f = &actors[0];
                let (feet, head) = f.vertical_span();
                for s in d.towers[0].solids() {
                    assert!(
                        !s.overlaps(f.pos, mini_walls::radius(true), feet, head),
                        "kind {kind}, position {:?}, height {feet}..{head}, {s:?}",
                        f.pos,
                    );
                }
            }
            assert!(stunned && actors[0].pos.y > p.y + 6., "kind {kind}");
            assert_eq!(vault_height(&d.towers, actors[0].pos), 0.);
        }
    }

    #[test]
    fn occupation_must_be_continuous_and_stuns_cannot_lock_forever() {
        let (mut d, mut actors) = single(Troop::Regular);
        let r = &mut d.runners[0];
        let f = &mut actors[0];
        f.pos = approach::spawn(r.lane, r.slot);
        assert!(approach::advance(
            &mut f.pos,
            r.lane,
            r.slot,
            &mut r.step,
            900.
        ));
        let advance = |d: &mut Defense, actors: &mut [MiniFrog]| {
            d.march(0.1, actors, Vec2::ZERO, 0., 1.64);
        };
        for _ in 0..19 {
            advance(&mut d, &mut actors);
        }
        assert_eq!(d.hp, 100.);
        assert!(d.threat().1 > 0.7);
        d.runners[0].delay = 1.;
        advance(&mut d, &mut actors);
        assert_eq!(d.threat().1, 0.);
        for _ in 0..65 {
            d.runners[0].delay = 1.;
            advance(&mut d, &mut actors);
        }
        assert!(d.hp < 100.);
    }

    #[test]
    fn packets_replenish_with_bounded_live_actors_and_no_overflow() {
        let mut d = Defense::new();
        let mut actors = Vec::new();
        let mut next = u32::MAX - 1;
        for wave in [2, 3, 5, 6, 10, 255, 256, 10_000, u32::MAX] {
            d.wave = wave - 1;
            d.begin();
            let mut bosses = 0;
            let mut count = 0;
            while d.pending > 0 {
                d.spawn(100., &mut actors, &mut next);
                assert!(!actors.is_empty() && actors.len() <= LIVE_LIMIT);
                assert_eq!(d.runners.len(), actors.len());
                for (i, f) in actors.iter().enumerate() {
                    assert!(f.hp.is_finite() && f.hp > 0.);
                    assert!(!actors[..i].iter().any(|other| other.id == f.id));
                    bosses += usize::from(d.troop(f.id) == Troop::Boss);
                    count += 1;
                }
                actors.clear();
            }
            assert_eq!(count, Defense::count_for(wave));
            assert_eq!(bosses, usize::from(wave.is_multiple_of(5)));
        }
    }

    #[test]
    fn every_unguarded_formation_reaches_the_lobby_even_if_the_player_leaves() {
        let mut d = Defense::new();
        for wave in [2, 3, 4, 5, 6, 7, 8, 9, 10, 500] {
            let mut actors = Vec::new();
            let mut next = 1;
            d.wave = wave - 1;
            d.hp = 100.;
            d.begin();
            for _ in 0..800 {
                d.spawn(0.1, &mut actors, &mut next);
                d.march(0.1, &mut actors, pt(500., 500.), 0., 1.64);
                if d.hp == 0. {
                    break;
                }
            }
            assert_eq!(d.hp, 0., "wave {wave} never captured the objective");
        }
    }
}
