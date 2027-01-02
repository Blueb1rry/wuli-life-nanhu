//! Reassign ordinary runners without adding enemies, loot or leaderboard kills.
//! Drop points stay on the surveyed approach so surviving units can always finish.
use super::*;

const FLIGHT: f32 = 2.8;
const FALLEN: f32 = 1.;
const STRIKE: f32 = 0.93;
const RECOVER: f32 = 0.39;
const RANGE: f32 = 5.5;
const RELEASE: Vec3 = Vec3::new(1.15, 35.35, crate::boxue::SCREEN_Z + 0.25);

#[derive(Default, Clone, Copy)]
pub(super) enum Crew {
    #[default]
    None,
    Drop {
        age: f32,
        landing: Vec2,
    },
    Landed,
    Sapper {
        target: Option<Vec2>,
        clock: f32,
        blows: u8,
    },
}

impl Crew {
    pub(super) fn airborne(&self) -> bool {
        matches!(self, Self::Drop { age, .. } if *age < FLIGHT)
    }

    pub(super) fn busy(&self) -> bool {
        matches!(
            self,
            Self::Drop { .. }
                | Self::Sapper {
                    target: Some(_),
                    ..
                }
        )
    }
}

fn arc(to: Vec2, age: f32) -> Vec3 {
    let u = (age / FLIGHT).clamp(0., 1.);
    RELEASE.lerp(xyz(to, floor(to)), u) + Vec3::Y * (u * (1. - u) * 82.)
}

fn falling(f: &mut MiniFrog, to: Vec2, age: f32) {
    let point = arc(to, age);
    f.pos = point.xz();
    let t = age - FLIGHT;
    let rebound = 0.32 * (PI * (t / 0.36).clamp(0., 1.)).sin();
    f.y = (point.y - floor(f.pos) + rebound).max(0.);
    f.hop_phase = age * 11.;
}

impl Raid {
    pub(in crate::invasion) fn mini_pose(&self, f: &MiniFrog) -> little::Hop {
        let mut pose = little::Hop::new(f);
        let Some(d) = self.sortie.as_ref().and_then(|s| s.defense.as_ref()) else {
            return pose;
        };
        pose.fury = d.roof.fury();
        let Some(r) = d.runners.iter().find(|r| r.id == f.id) else {
            return pose;
        };
        if let Some(rotation) = r.impulse.cart_rotation() {
            pose.roll(rotation);
        } else if let Crew::Drop { age, .. } = r.crew {
            let t = age - FLIGHT;
            let angle = if t < 0. {
                3.5 * PI * (age / FLIGHT)
            } else {
                let rock = 0.25 * (t * 15.).sin();
                (-0.5 * PI + rock) * (1. - ease((t - 0.55) / 0.45))
            };
            pose.tumble(angle);
        }
        pose
    }
}

impl Sortie {
    // Called once at death, before swap-removed runners are retired. A pack
    // intercepted over hedges or a roof drops at the marked safe landing.
    pub(in crate::invasion) fn crew_reward(&mut self, id: u32, mut pos: Vec2, elite: bool) {
        let mut repaired = false;
        if let Some(d) = &mut self.defense {
            // The supply bag slides off the sentry platform to the nearest
            // open side. It cannot be buried inside a solid plinth.
            if d.runners.iter().any(|r| r.id == id && r.perch > 0.) {
                for distance in 1..=8 {
                    if let Some(p) = (0..8)
                        .map(|i| pos + Vec2::from_angle(i as f32 * PI * 0.25) * distance as f32)
                        .find(|&p| d.field.footprints().all(|s| s.gap(p) > 0.7))
                    {
                        pos = p;
                        break;
                    }
                }
            }
            match d.runners.iter().find(|r| r.id == id).map(|r| r.crew) {
                Some(Crew::Sapper { .. }) => repaired = d.repair_kit(pos),
                Some(Crew::Drop { landing, .. }) => pos = landing,
                _ => {}
            }
        }
        self.drop_pack(pos, elite);
        if repaired {
            self.notify("维修包生效 · 附近工事已修复");
        }
    }
}

impl Defense {
    pub(in crate::invasion::extraction) fn deploy_crew(
        &mut self,
        actors: &mut [MiniFrog],
        drop: bool,
    ) -> usize {
        let mut count = 0;
        for lane in [Self::first_lane(self.wave), Self::first_lane(self.wave) ^ 1] {
            // Prefer newly dispatched recruits. Never recall a unit from inside
            // the library, interrupt a capture or take away a captain's escort.
            let Some(r) = self.runners.iter_mut().rev().find(|r| {
                r.lane == lane
                    && r.step < approach::JOIN
                    && !r.airborne_cart()
                    && !r.detour.off_route()
                    && matches!(r.crew, Crew::None)
                    && matches!(r.troop, Troop::Regular | Troop::Scout)
                    && actors.iter().any(|f| f.id == r.id && f.hp > 0.)
            }) else {
                continue;
            };
            let f = actors.iter_mut().find(|f| f.id == r.id).unwrap();
            if drop {
                let path = approach::path(lane, r.slot);
                // Try the outer landing, then the foot of the same flight.
                // Never place a runner inside a pile of stacked machines.
                let choices = if self.relaxed {
                    [14, 13, 12]
                } else {
                    [15, 14, 12]
                };
                let Some(step) = choices
                    .into_iter()
                    .find(|&i| assault::vault_height(&self.towers, path[i]) <= 0.)
                else {
                    continue;
                };
                let landing = path[step];
                r.detour = Default::default();
                r.step = step;
                r.crew = Crew::Drop { age: 0., landing };
                r.recoil = 0.;
                r.delay = 0.;
                r.windup = 0.;
                r.recover = 0.;
                f.yaw = (RELEASE.x - landing.x).atan2(landing.y - RELEASE.z);
                falling(f, landing, 0.);
            } else {
                r.crew = Crew::Sapper {
                    target: None,
                    clock: 0.,
                    blows: 4,
                };
                // Seek the busiest crossing before committing at the fork.
                // A runner already on a branch stays on that safe track.
                if r.step < approach::FORK && approach::route(r.slot).is_none() {
                    let mut most = 0;
                    let file = r.slot;
                    for crossing in 0..approach::ROUTES {
                        let slot = approach::routed_slot(file, crossing);
                        let route = approach::path(lane, slot);
                        let legs = &route[approach::FORK..=approach::JOIN];
                        let stacks = self
                            .towers
                            .iter()
                            .filter(|b| {
                                legs.windows(2)
                                    .any(|v| segment_hits_circle(v[0], v[1], b.p, RANGE))
                            })
                            .count();
                        if stacks > most {
                            most = stacks;
                            r.slot = slot;
                        }
                    }
                }
            }
            // Use the unadorned mesh in place of a scout's upright outfit.
            r.troop = Troop::Regular;
            count += 1;
            if self.relaxed {
                break;
            }
        }
        count
    }

    pub(super) fn step_crew(&mut self, actors: &mut [MiniFrog], dt: f32) {
        if !self
            .runners
            .iter()
            .any(|r| matches!(r.crew, Crew::Drop { .. } | Crew::Sapper { .. }))
        {
            return;
        }
        let mut blows = [None; ACTOR_CAP];
        for (f, impact) in actors.iter_mut().zip(&mut blows) {
            let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) else {
                continue;
            };
            if r.airborne_cart() {
                continue;
            }
            let factor = r.outgoing();
            match &mut r.crew {
                Crew::Drop { age, landing } => {
                    // Once grounded, a gate or bus may move the actor. Let
                    // that displacement win over the old landing animation.
                    if *age >= FLIGHT && f.pos.distance_squared(*landing) > 0.01 {
                        r.crew = Crew::Landed;
                        continue;
                    }
                    *age += dt;
                    falling(f, *landing, *age);
                    if *age >= FLIGHT + FALLEN {
                        r.crew = Crew::Landed;
                    }
                }
                Crew::Sapper {
                    target,
                    clock,
                    blows,
                } => {
                    if r.delay > 0. || r.recoil > 0. {
                        *target = None;
                        *clock = 0.;
                        continue;
                    }
                    if let Some(p) = *target {
                        // A gate or a broadcast can interrupt a windup.
                        if f.pos.distance_squared(p) > RANGE * RANGE {
                            *target = None;
                            *clock = 0.;
                            continue;
                        }
                        assault::turn(f, p - f.pos, dt);
                        f.y = assault::vault_height(&self.towers, f.pos);
                        f.hop_phase = 0.;
                        if *clock < STRIKE && *clock + dt >= STRIKE {
                            *impact = Some((p, factor));
                            *blows -= 1;
                        }
                        *clock += dt;
                        if *clock >= STRIKE + RECOVER {
                            *target = None;
                            *clock = 0.;
                        }
                    } else if *blows > 0 {
                        // Stay on the surveyed route. A hammer ripple can hit
                        // a nearby stack without walking through campus walls.
                        *clock -= dt;
                        if *clock > 0. {
                            continue;
                        }
                        *clock = 0.12;
                        if let Some(b) = self
                            .towers
                            .iter()
                            .filter(|b| {
                                b.p.distance_squared(f.pos) <= RANGE * RANGE
                                    && (floor(b.p) + b.lift - f.origin().y).abs() < 1.25
                                    && hall::inside(b.p) == hall::inside(f.pos)
                            })
                            .min_by(|a, b| {
                                a.p.distance_squared(f.pos)
                                    .total_cmp(&b.p.distance_squared(f.pos))
                            })
                        {
                            *target = Some(b.p);
                            *clock = 0.;
                        }
                    }
                }
                _ => {}
            }
        }
        let damage = if self.wave >= 15 { 36. } else { 30. };
        for (p, factor) in blows.into_iter().flatten() {
            // A previous hit or a beam may already have removed this tower.
            // Keep spatial coordinates, never indices into the mutable list.
            self.damage_works(p, 1.6, damage * factor);
        }
    }

    pub(in crate::invasion::extraction) fn crew_fx(
        &self,
        s: &mut Scene,
        actors: &[MiniFrog],
        time: f32,
    ) {
        for r in &self.runners {
            if matches!(r.crew, Crew::None | Crew::Landed) {
                continue;
            }
            let Some(f) = actors.iter().find(|f| f.id == r.id) else {
                continue;
            };
            match r.crew {
                Crew::Drop { age, landing } => {
                    let u = (age / FLIGHT).min(1.);
                    let p = xyz(landing, floor(landing) + 0.11);
                    assault::band(s, p, 1.15, 1., 0., 0xff9550);
                    assault::band(s, p, 1.25 + (1. - u) * 2., 0.87, time * 4., 0xffec86);
                    if age < FLIGHT {
                        // Twin streaks taper behind the actual projectile.
                        for sign in [-1., 1.] {
                            let shift = Vec3::Y * 0.46 + Vec3::X * (0.18 * sign);
                            let tail = arc(landing, age - 0.19) + shift;
                            let head = arc(landing, age) + shift;
                            s.quad(
                                [
                                    head - Vec3::Y * 0.07,
                                    head + Vec3::Y * 0.07,
                                    tail,
                                    tail - Vec3::Y * 0.01,
                                ],
                                c(0xffc162),
                                32.,
                            );
                        }
                    } else {
                        let progress = (age - FLIGHT) / FALLEN;
                        assault::band(
                            s,
                            p,
                            0.4 + 2.6 * progress,
                            1. - progress,
                            -time * 4.,
                            0xffefd2,
                        );
                    }
                }
                Crew::Sapper { target, clock, .. } => {
                    hardhat(s, f, target.map(|_| clock));
                    if let Some(p) = target {
                        let end = xyz(p, floor(p) + 0.17);
                        let u = (clock / STRIKE).min(1.);
                        assault::band(s, end, 1.6, u, -PI * 0.5, 0xff683a);
                        if clock >= STRIKE {
                            let phase = (clock - STRIKE) / RECOVER;
                            assault::band(
                                s,
                                end + Vec3::Y * 0.08,
                                0.22 + phase * 2.4,
                                1. - phase,
                                0.,
                                0xffdd83,
                            );
                        } else if u > 0.68 {
                            let at = f.pos.lerp(p, (u - 0.68) / 0.32);
                            assault::band(s, xyz(at, floor(at) + 0.18), 0.64, 1., 0., 0xffbf24);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

// Render-only helmet and tools. Unlike Scene::rod, these never add contacts.
fn hardhat(s: &mut Scene, f: &MiniFrog, clock: Option<f32>) {
    let up = Vec3::Y;
    let yaw = Quat::from_rotation_y(-f.yaw);
    let right = yaw * Vec3::X;
    let front = yaw * Vec3::Z;
    let head = f.origin() + up * (f.height() * 0.91) + front * (0.068 * f.hop_phase.sin().abs());
    let mut shell = |a: Vec3, b: Vec3, lo: f32, hi: f32, color: u32| {
        let axis = (b - a).normalize_or_zero();
        let x = axis.any_orthonormal_vector();
        let z = x.cross(axis);
        let mut last = x;
        for (sin, cos) in crate::geometry::circle(10).skip(1) {
            let next = x * cos + z * sin;
            s.quad(
                [a + next * lo, a + last * lo, b + last * hi, b + next * hi],
                c(color),
                31.,
            );
            last = next;
        }
    };
    shell(head, head + up * 0.06, 0.32, 0.32, 0xffb618);
    shell(head + up * 0.06, head + up * 0.18, 0.26, 0.19, 0xffd02f);
    shell(head + up * 0.18, head + up * 0.21, 0.19, 0., 0xffc32c);
    shell(head + up * 0.06, head + up * 0.074, 0.32, 0.24, 0x312d29);
    let grip = f.center() + right * 0.4 + front * 0.064;
    let swing = clock.map_or(0.3, |t| {
        -0.85 + 3.1 * ease((t / STRIKE - 0.5) / 0.23) - 1.95 * ease((t - STRIKE) / RECOVER)
    });
    let shaft = up * swing.cos() + front * swing.sin();
    let hammer = grip + shaft * 0.63;
    shell(grip - shaft * 0.22, hammer, 0.042, 0.038, 0xb36633);
    shell(
        hammer - right * 0.21,
        hammer + right * 0.21,
        0.11,
        0.11,
        0x405269,
    );
    for side in [-1., 1.] {
        shell(
            hammer + right * (0.20 * side),
            hammer + right * (0.25 * side),
            0.115,
            0.,
            0xff9e27,
        );
    }
    let drill = f.center() - right * 0.4 + front * 0.06;
    shell(drill, drill + front * 0.3, 0.105, 0.08, 0xffa12b);
    shell(
        drill + front * 0.3,
        drill + front * 0.53,
        0.065,
        0.,
        0x36536b,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave() -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        d.wave = 14;
        d.begin();
        let mut actors = vec![];
        let mut next = 1;
        d.spawn(30., &mut actors, &mut next);
        (d, actors)
    }

    #[test]
    fn drops_keep_the_roster_then_rejoin_the_walkable_route_after_one_second() {
        let (mut d, mut actors) = wave();
        let before = (d.pending, actors.len(), d.runners.len());
        let boss = actors
            .iter()
            .find(|f| d.troop(f.id) == Troop::Boss)
            .unwrap()
            .id;
        assert_eq!(d.deploy_crew(&mut actors, true), 2);
        assert_eq!(before, (d.pending, actors.len(), d.runners.len()));
        assert_eq!(d.troop(boss), Troop::Boss);
        actors.retain(|f| d.runners.iter().any(|r| r.id == f.id && r.crew.airborne()));
        d.retire_runners(&actors);
        assert!(actors.iter().all(|f| f.origin().distance(RELEASE) < 0.001));
        let tick = |d: &mut Defense, actors: &mut [MiniFrog], dt| {
            d.march(dt, actors, Vec2::splat(500.), 0., 1.64);
        };
        tick(&mut d, &mut actors, FLIGHT);
        for f in &actors {
            let r = d.runners.iter().find(|r| r.id == f.id).unwrap();
            assert!(!r.crew.airborne() && r.crew.busy());
            assert!(f.pos.distance(approach::path(r.lane, r.slot)[r.step]) < 0.001);
        }
        let at = actors[0].pos;
        tick(&mut d, &mut actors, FALLEN - 0.01);
        assert!(at.distance(actors[0].pos) < 0.001);
        tick(&mut d, &mut actors, 0.05);
        assert!(at.distance(actors[0].pos) > 0.1);
        for _ in 0..200 {
            tick(&mut d, &mut actors, 0.1);
        }
        assert!(d.breached);
    }

    #[test]
    fn landing_avoids_stacks_and_a_shuttle_stop_does_not_teleport_the_runner() {
        let (mut d, mut actors) = wave();
        d.relaxed = true;
        for r in &d.runners {
            let path = approach::path(r.lane, r.slot);
            d.towers.push(Tower::new(1, path[14], 0.));
        }
        assert_eq!(d.deploy_crew(&mut actors, true), 1);
        let r = d.runners.iter().find(|r| r.crew.airborne()).unwrap();
        let id = r.id;
        let landing = approach::path(r.lane, r.slot)[r.step];
        assert_ne!(r.step, 14);
        assert_eq!(assault::vault_height(&d.towers, landing), 0.);
        actors.retain(|f| f.id == id);
        d.retire_runners(&actors);
        d.towers.push(Tower::new(9, landing, 0.));
        d.step_crew(&mut actors, FLIGHT);
        d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
        d.step_crew(&mut actors, 0.1);
        assert_ne!(d.runners[0].step, 0);
        assert!(actors[0].pos.distance(landing) < 0.001);
        assert!(d.runners[0].crew.busy());
        // An old saved school gate can still displace a landed unit.
        d.towers.push(Tower::new(8, landing, 0.));
        d.operate(0.1, &mut actors, Vec2::ZERO, &mut 100.);
        d.step_crew(&mut actors, 0.1);
        assert!(actors[0].pos.distance(landing) > 5.);
        assert!(!d.runners[0].crew.busy());
    }

    #[test]
    fn shooting_an_airdrop_midflight_puts_the_pack_on_its_walkable_landing() {
        let (mut d, mut actors) = wave();
        d.deploy_crew(&mut actors, true);
        let r = d.runners.iter().find(|r| r.crew.airborne()).unwrap();
        let landing = approach::path(r.lane, r.slot)[r.step];
        actors.retain(|f| f.id == r.id);
        d.step_crew(&mut actors, 1.6);
        let mut game = Game::default();
        game.start_extraction();
        let raid = &mut game.raid;
        raid.mini_frogs = actors;
        raid.sortie.as_mut().unwrap().defense = Some(d);
        let f = raid.mini_frogs[0];
        assert!(f.origin().y > 20.);
        let pose = raid.mini_pose(&f);
        assert!(
            pose.first_hit(f.center() - Vec3::Y, f.center() + Vec3::Y)
                .is_some()
        );
        assert!(raid.apply_mini_frog_damage(0, 9999.));
        assert_eq!(
            raid.sortie.as_ref().unwrap().loot.last().unwrap().pos,
            landing
        );
    }

    #[test]
    fn sapper_targets_stacks_warns_then_hits_and_resumes_after_destruction() {
        let (mut d, mut actors) = wave();
        let p = approach::front(0);
        for _ in 0..3 {
            d.towers.push(Tower::new(1, p, 0.));
        }
        assert_eq!(d.deploy_crew(&mut actors, false), 2);
        let r = d
            .runners
            .iter()
            .find(|r| r.lane == 0 && matches!(r.crew, Crew::Sapper { .. }))
            .unwrap();
        assert_eq!(approach::route(r.slot), Some(0));
        let id = r.id;
        actors.retain(|f| f.id == id);
        d.retire_runners(&actors);
        let r = &mut d.runners[0];
        r.step = 7;
        actors[0].pos = approach::path(r.lane, r.slot)[8] - Vec2::Y * 2.;
        d.step_crew(&mut actors, 0.1);
        d.step_crew(&mut actors, STRIKE - 0.01);
        assert!(d.towers.iter().all(|b| b.wear == 0.));
        d.step_crew(&mut actors, 0.02);
        assert!(d.towers.iter().all(|b| b.wear == 36.));
        for _ in 0..230 {
            d.march(0.1, &mut actors, Vec2::splat(500.), 0., 1.64);
        }
        assert!(d.towers.is_empty());
        assert!(d.breached);
    }

    #[test]
    fn sapper_death_repairs_locally_without_creating_extra_loot() {
        let (mut d, mut actors) = wave();
        d.deploy_crew(&mut actors, false);
        let mut g = Game::default();
        g.start_extraction();
        let raid = &mut g.raid;
        let id = d
            .runners
            .iter()
            .find(|r| matches!(r.crew, Crew::Sapper { .. }))
            .unwrap()
            .id;
        actors.retain(|f| f.id == id);
        let pos = actors[0].pos;
        d.towers.push(Tower::new(1, pos, 0.));
        d.damage_works(pos, 1., 42.);
        let s = raid.sortie.as_mut().unwrap();
        s.defense = Some(d);
        let n = s.loot.len();
        raid.mini_frogs = actors;
        assert!(raid.apply_mini_frog_damage(0, 9999.));
        let s = raid.sortie.as_ref().unwrap();
        assert_eq!(s.loot.len(), n + 1);
        assert_eq!(s.defense.as_ref().unwrap().towers[0].wear, 0.);
    }
}
