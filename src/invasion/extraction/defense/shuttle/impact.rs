//! Game-space impulses. The same impulse produces a smaller change in speed
//! for a heavier runner. A speed penalty on the vehicle prevents chain mowing.
use super::*;

#[derive(Default)]
pub(in crate::invasion::extraction::defense) struct Motion {
    flight: Option<Flight>,
    immune: f32,
    shove: f32,
}
struct Flight {
    from: Vec2,
    velocity: Vec3,
    peak: f32,
    level: u8,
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

fn collide(c: &mut Cart, r: &mut Runner, f: &MiniFrog) {
    let delta = f.pos - c.p;
    let facing = forward(c.yaw) * c.speed.signum();
    let front = delta.dot(facing);
    let side = delta.dot(facing.perp());
    if c.speed.abs() < 2.
        || !(0.6..=2.98).contains(&front)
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
    r.windup = 0.;
    r.capture = 0.;
    r.recover = 0.;
    let horizontal = if r.detour.off_route() {
        Vec2::ZERO
    } else {
        normal * speed * 0.49
    };
    r.impulse.flight = Some(Flight {
        from: f.pos,
        velocity: xyz(horizontal, speed * 0.74),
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
                    if c.p.distance_squared(f.pos) < 12. {
                        collide(c, r, f);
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
            let old = f.origin();
            let dst = f.pos + a.velocity.xz() * dt;
            if self.fleet.nav.clear(f.pos, dst) {
                f.pos = dst;
            } else {
                a.velocity.x = 0.;
                a.velocity.z = 0.;
            }
            let height = old.y + a.velocity.y * dt - 0.5 * 15. * dt * dt;
            a.velocity.y -= 15. * dt;
            a.peak = a.peak.max(height);
            f.y = (height - floor(f.pos)).max(0.);
            f.hop_phase += dt * 10.;
            if f.y <= 0. && a.velocity.y < 0. {
                let fall = (a.peak - floor(f.pos) - 0.45).max(0.);
                let power = (fall * 6.).min(22.);
                let level = a.level;
                if a.from != f.pos {
                    r.detour.landing(a.from);
                }
                r.impulse.flight = None;
                r.delay = r.delay.max(0.28);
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
}
