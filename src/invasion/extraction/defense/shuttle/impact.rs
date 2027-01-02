//! Game-space impulses. The same impulse produces a smaller change in speed
//! for a heavier runner. A speed penalty on the vehicle prevents chain mowing.
use super::*;

#[derive(Default)]
pub(in crate::invasion::extraction::defense) struct Motion {
    flight: Option<Flight>,
    pub(super) immune: f32,
    shove: f32,
}
struct Flight {
    from: Vec2,
    velocity: Vec3,
    peak: f32,
    level: u8,
    rotation: Quat,
    bounces: u8,
    recovery: f32,
    separation: f32,
}

impl Motion {
    pub(in crate::invasion::extraction::defense) fn cart_rotation(&self) -> Option<Quat> {
        self.flight.as_ref().map(|a| {
            a.rotation
                .slerp(Quat::IDENTITY, (a.recovery / RECOVERY).clamp(0., 1.))
        })
    }
}

const RECOVERY: f32 = 0.19;
const GRAVITY: f32 = 15.;

impl Flight {
    // Preserve a clear return segment for the runner after it lands. Query its
    // actual footprint instead of reserving a shuttle-sized parking space.
    fn advance(&mut self, f: &mut MiniFrog, distance: f32, field: &field::Field, towers: &[Tower]) {
        let dir = self.velocity.xz().normalize_or_zero();
        let dst = f.pos + dir * distance;
        let ground = floor(dst);
        let blocked = (ground - f.floor()).abs() > 0.45
            || field
                .footprints()
                .chain(
                    towers
                        .iter()
                        .filter(|t| t.p.distance_squared(dst) < 64.)
                        .flat_map(Tower::solids),
                )
                .any(|s| {
                    s.overlaps(dst, 0.42, ground + 0.19, ground + 1.) && s.gap(dst) < s.gap(f.pos)
                });
        if blocked {
            // Rebound down the same corridor, never cut across its corner.
            self.velocity.x *= -0.44;
            self.velocity.z *= -0.44;
            self.separation = 0.;
        } else {
            f.pos = dst;
        }
    }

    // First touchdown alone converts lost height to damage. Later contacts
    // dissipate velocity and finish the roll, without further hit events.
    fn step(&mut self, f: &mut MiniFrog, dt: f32, field: &field::Field, towers: &[Tower]) -> f32 {
        let mut remaining = dt;
        let mut power = 0.;
        while remaining > 0. {
            if self.bounces >= 3 {
                self.recovery += remaining;
                break;
            }
            let h = remaining.min(1. / 100.);
            remaining -= h;
            let old_y = f.origin().y;
            // Resolve a swept nose contact in short increments so the initial
            // separation itself cannot push the frog through a barricade.
            while self.separation > 0. {
                let step = self.separation.min(0.24);
                self.separation -= step;
                self.advance(f, step, field, towers);
            }
            let speed = self.velocity.xz().length();
            self.advance(f, speed * h, field, towers);
            let axis = Vec3::Y
                .cross(xyz(self.velocity.xz(), 0.))
                .normalize_or_zero();
            if axis != Vec3::ZERO {
                let roll = Quat::from_axis_angle(axis, h * (speed * 0.95).min(19.));
                self.rotation = (roll * self.rotation).normalize();
            }
            let height = old_y + (self.velocity.y - 0.5 * GRAVITY * h) * h;
            self.velocity.y -= GRAVITY * h;
            self.peak = self.peak.max(height);
            let floor = f.floor();
            f.y = (height - floor).max(0.);
            f.hop_phase += h * 10.;
            if f.y <= 0. && self.velocity.y < 0. {
                if self.bounces == 0 {
                    power = ((self.peak - floor - 0.45) * 6.).clamp(0., 22.);
                }
                self.velocity *= 0.68;
                self.velocity.y *= -0.54;
                self.bounces += 1;
                if self.velocity.y < 0.85 {
                    self.bounces = 3;
                }
            }
        }
        power
    }
}

impl Runner {
    pub(in crate::invasion::extraction::defense) fn airborne_cart(&self) -> bool {
        self.impulse.flight.is_some()
    }
    fn shove(&mut self, j: f32) {
        if self.hold_factor() > 0.
            && self.troop != Troop::Boss
            && !self.crew.busy()
            && self.perch == 0.
        {
            self.impulse.shove = (self.impulse.shove + j / self.mass()).min(4.);
        }
    }
    pub(in crate::invasion::extraction::defense) fn book_impulse(&mut self, level: u8) {
        self.shove(0.85 + 0.16 * level as f32);
    }
}

impl Raid {
    pub(in crate::invasion) fn round_impulse(&mut self, id: u32, kind: FirearmKind, damage: f32) {
        let Some(d) = self.sortie.as_mut().and_then(|s| s.defense.as_mut()) else {
            return;
        };
        if d.wave > 1
            && let Some(r) = d.runners.iter_mut().find(|r| r.id == id)
        {
            let j = if kind == FirearmKind::SniperRifle {
                3.5
            } else {
                (damage * 0.025).min(1.1)
            };
            r.shove(j);
        }
    }
}

fn collide(c: &mut Cart, r: &mut Runner, f: &MiniFrog, dt: f32) {
    let delta = f.pos - c.p;
    let facing = forward(c.yaw) * c.speed.signum();
    let front = delta.dot(facing);
    let side = delta.dot(facing.perp());
    if c.speed.abs() < 2.
        || front > 2.87
        || front + c.speed.abs() * dt < 0.6
        || side.abs() > 1.4
        || (f.origin().y - floor(c.p)).abs() > 1.25
    {
        return;
    }
    let normal = (facing + facing.perp() * side * 0.55).normalize();
    let mass = r.mass();
    let car_mass = 6.;
    let closing = c.speed.abs() * normal.dot(facing);
    let j = 1.12 * closing / (mass.recip() + 1. / car_mass);
    c.speed = c.speed.signum() * (c.speed.abs() - j / car_mass).max(0.);
    r.impulse.immune = 1.7;
    if r.troop == Troop::Boss {
        c.speed = 0.;
        return;
    }
    if r.hold_factor() == 0. {
        return;
    }
    let speed = j / mass;
    if f.elite || mass >= 3. || speed < 3.5 {
        r.shove(j.min(3.));
        return;
    }
    if c.chase.is_some() {
        c.coast = 0.62;
    }
    r.windup = 0.;
    r.capture = 0.;
    r.recover = 0.;
    // Arcade launch: at a direct hit keep light runners ahead of the
    // braking nose. Off-centre hits carry them sideways past the flank.
    let horizontal = normal * (speed * 1.25).min(26.);
    r.impulse.flight = Some(Flight {
        from: f.pos,
        velocity: xyz(horizontal, (speed * 0.76).min(11.)),
        rotation: Quat::IDENTITY,
        bounces: 0,
        recovery: 0.,
        separation: (2.84 - front).max(0.) / normal.dot(facing),
        peak: f.origin().y,
        level: c.level,
    });
}

impl Defense {
    pub(in crate::invasion::extraction::defense) fn cart_impacts(
        &mut self,
        dt: f32,
        actors: &mut [MiniFrog],
        hits: &mut Vec<(u32, f32)>,
    ) {
        for r in &mut self.runners {
            r.impulse.immune = (r.impulse.immune - dt).max(0.);
            let Some(f) = actors.iter_mut().find(|f| f.id == r.id) else {
                continue;
            };
            if r.impulse.immune == 0. && !r.crew.busy() && !r.airborne_cart() {
                for c in &mut self.fleet.cars {
                    if c.p.distance_squared(f.pos) < (3.3 + c.speed.abs() * dt).powi(2) {
                        collide(c, r, f, dt);
                    }
                    if r.impulse.immune > 0. {
                        break;
                    }
                }
            }
            let Some(a) = &mut r.impulse.flight else {
                // Short pulses use the existing bounded route recoil; never
                // accumulate an unbounded stun with a rapid-fire weapon.
                if r.impulse.shove > 0. {
                    if r.resolve >= 0. {
                        r.recoil = r.recoil.max(r.impulse.shove * 0.012);
                    }
                    r.impulse.shove = 0.;
                }
                continue;
            };
            let power = a.step(f, dt, &self.field, &self.towers);
            let level = a.level;
            if a.recovery >= RECOVERY {
                if a.from != f.pos {
                    r.detour.landing(a.from);
                }
                r.impulse.flight = None;
                r.impulse.immune = r.impulse.immune.max(0.35);
                r.delay = r.delay.max(0.28);
            }
            if power > 0. {
                hits.push((
                    f.id,
                    r.tower_damage(
                        power * r.incoming(),
                        level,
                        f.max_hp,
                        self.wave,
                        self.relaxed,
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impact_case() -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        d.towers.push(Tower::new(9, pt(0., -174.), 0.));
        d.launch();
        let mut actors = Vec::new();
        let mut next = 1;
        d.spawn(0., &mut actors, &mut next);
        d.runners[0].troop = Troop::Regular;
        let c = &mut d.fleet.cars[0];
        // Alongside the fixed bin, inside the old bus clearance exclusion.
        c.p = pt(5.6, -149.);
        c.yaw = 0.;
        c.speed = 12.;
        actors[0].pos = c.p + pt(0., 2.75);
        actors[0].elite = false;
        actors[0].y = 0.;
        (d, actors)
    }

    #[test]
    fn narrow_lane_allows_a_spinning_launch_and_a_single_scored_bounce() {
        for dt in [1. / 30., 1. / 120.] {
            let (mut d, mut actors) = impact_case();
            let start = actors[0].pos;
            d.runners[0].detour.landing(start);
            let mut hits = Vec::new();
            let mut rebound = false;
            for frame in 0..(2.5 / dt) as usize {
                d.cart_impacts(dt, &mut actors, &mut hits);
                d.fleet.cars[0].speed = 0.;
                if frame == (0.14 / dt) as usize {
                    let rot = d.runners[0].impulse.cart_rotation().unwrap();
                    assert!((rot * Vec3::Y).z > 0.6);
                    assert!(actors[0].pos.y - start.y > 1.5);
                }
                rebound |= !hits.is_empty() && actors[0].y > 0.1;
            }
            assert!(rebound);
            assert_eq!(hits.len(), 1);
            assert!(actors[0].pos.y - start.y > 12.);
            assert!(!d.runners[0].airborne_cart());
        }
    }

    #[test]
    fn close_wall_rebounds_and_heavy_runner_keeps_its_feet() {
        for heavy in [false, true] {
            let (mut d, mut actors) = impact_case();
            if heavy {
                d.runners[0].troop = Troop::Heavy;
            }
            actors[0].pos.x = 0.;
            d.fleet.cars[0].p.x = 0.;
            let start = actors[0].pos;
            for _ in 0..25 {
                d.cart_impacts(0.02, &mut actors, &mut Vec::new());
                d.fleet.cars[0].speed = 0.;
                assert!(actors[0].pos.y < -145.9);
            }
            assert_eq!(d.runners[0].airborne_cart(), !heavy);
            assert_eq!(actors[0].pos.y < start.y, !heavy);
        }
    }
}
