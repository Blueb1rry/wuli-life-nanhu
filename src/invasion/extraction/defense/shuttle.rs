//! A station is persistent. The vehicles, routes and contacts live for one wave.
use super::*;
mod impact;
mod nav;
pub(super) use impact::Motion;

#[derive(Default)]
pub(super) struct Fleet {
    nav: nav::Nav,
    cars: Vec<Cart>,
    sites: usize,
    driver: Option<usize>,
}
struct Cart {
    site: Vec2,
    home: Vec2,
    p: Vec2,
    yaw: f32,
    speed: f32,
    level: u8,
    path: Vec<Vec2>,
    target: Option<Vec2>,
    // A porter covers the last few metres at stairs, inside and behind walls.
    relay: Option<(Vec2, f32)>,
    cooldown: f32,
}

fn forward(yaw: f32) -> Vec2 {
    pt(yaw.sin(), yaw.cos())
}

impl Fleet {
    pub(super) fn park(&mut self) {
        self.driver = None;
        self.cars.clear();
    }
    pub(super) fn deploy(&mut self, field: &field::Field, towers: &[Tower]) {
        self.park();
        self.sites = towers.len();
        if !towers.iter().any(|b| b.kind == 9) {
            return;
        }
        self.nav.rebuild(field, towers);
        for b in towers.iter().filter(|b| b.kind == 9) {
            let p = self.nav.nearest(b.p);
            if !self.nav.clear(p, p) {
                continue;
            }
            self.cars.push(Cart {
                site: b.p,
                home: p,
                p,
                yaw: b.yaw,
                speed: 0.,
                level: b.level,
                path: Vec::new(),
                target: None,
                relay: None,
                cooldown: 0.,
            });
        }
    }
    pub(super) fn draw(&self, s: &mut Scene) {
        for (i, c) in self.cars.iter().enumerate() {
            if self.driver != Some(i) {
                art::ding_cart(s, c.p, floor(c.p), c.yaw, c.level, false);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start_position(&self) -> Option<Vec2> {
        self.cars.first().map(|c| c.p)
    }
    fn seat(&self) -> Option<&Cart> {
        self.cars.get(self.driver?)
    }
    fn nearby(&self, p: Vec2, h: f32) -> Option<usize> {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| (floor(c.p) - h).abs() < 1.4 && c.p.distance_squared(p) < 3.6 * 3.6)
            .min_by(|(_, a), (_, b)| a.p.distance_squared(p).total_cmp(&b.p.distance_squared(p)))
            .map(|(i, _)| i)
    }
    fn tick(&mut self, dt: f32, loot: &[Loot], boost: u8, field: &field::Field, towers: &[Tower]) {
        if self.cars.is_empty() {
            return;
        }
        self.nav.rebuild(field, towers);
        if self.sites != towers.len() {
            self.sites = towers.len();
            // A demolished stop cannot keep collecting. A driver is safely
            // dropped on the previously passable road when its stop is lost.
            for i in (0..self.cars.len()).rev() {
                if !towers
                    .iter()
                    .any(|b| b.kind == 9 && b.p == self.cars[i].site)
                {
                    self.cars.remove(i);
                    self.driver = self.driver.and_then(|k| {
                        if k == i {
                            None
                        } else {
                            Some(k - usize::from(k > i))
                        }
                    });
                }
            }
        }
        let mut targets: Vec<_> = loot
            .iter()
            .filter(|l| l.kind != Kind::Supply)
            .map(|l| l.pos)
            .collect();
        for (i, c) in self.cars.iter_mut().enumerate() {
            if self.driver == Some(i) {
                continue;
            }
            c.cooldown -= dt;
            if let Some((p, time)) = &mut c.relay {
                if targets.contains(p) {
                    *time -= dt;
                    targets.retain(|v| v != p);
                    continue;
                }
                c.relay = None;
            }
            if c.target.is_some_and(|p| !targets.contains(&p))
                || (c.target.is_none() && !targets.is_empty())
            {
                c.path.clear();
                c.cooldown = 0.;
                c.target = None;
            }
            if c.path.is_empty() && c.cooldown <= 0. {
                c.cooldown = 0.45;
                c.target = None;
                if let Some(&p) = targets.iter().find(|&&v| self.nav.connected_pickup(c.p, v)) {
                    c.speed = 0.;
                    c.relay = Some((p, c.p.distance(p) / 14.));
                    targets.retain(|&v| v != p);
                    continue;
                }
                if targets.is_empty() {
                    if c.p.distance_squared(c.home) > 1. {
                        c.path = self.nav.route(c.p, &[c.home]);
                    }
                } else {
                    c.path = self.nav.route(c.p, &targets);
                    if let Some(&end) = c.path.last() {
                        c.target = targets
                            .iter()
                            .copied()
                            .find(|&p| self.nav.connected_pickup(end, p));
                    }
                }
                c.path.reverse();
            }
            if let Some(goal) = c.target {
                targets.retain(|&v| v != goal);
            }
            if let Some(&wp) = c.path.last() {
                let d = wp - c.p;
                let angle = d.x.atan2(d.y) - c.yaw;
                let turn = angle.sin().atan2(angle.cos());
                c.yaw += turn.clamp(-dt * 4.5, dt * 4.5);
                if turn.abs() > 0.22 {
                    c.speed = 0.;
                    continue;
                }
                c.yaw = d.x.atan2(d.y);
                c.speed = (c.speed + dt * 10.).min(8. + c.level as f32 * 1.5 + boost as f32);
                let next = c.p + d.clamp_length_max(c.speed * dt);
                if !self.nav.clear(c.p, next) {
                    c.speed = 0.;
                    c.path.clear();
                    continue;
                }
                c.p = next;
                if next.distance_squared(wp) < 0.001 {
                    c.path.pop();
                    c.cooldown = 0.;
                }
            } else {
                c.speed = 0.;
            }
        }
    }
}

impl Defense {
    pub(in crate::invasion::extraction) fn cart_collects(&self, p: Vec2) -> bool {
        self.fleet.cars.iter().any(|c| {
            c.p.distance_squared(p) < (3.6 + c.level as f32).powi(2)
                || c.relay.is_some_and(|(at, t)| t <= 0. && at == p)
        })
    }
}

impl Raid {
    fn fleet(&self) -> Option<&Fleet> {
        Some(&self.sortie.as_ref()?.defense.as_ref()?.fleet)
    }
    pub(in crate::invasion::extraction) fn step_shuttle(&mut self, dt: f32) {
        let Some(s) = self.sortie.as_mut() else {
            return;
        };
        if let Some(d) = &mut s.defense {
            d.fleet.tick(dt, &s.loot, d.bonuses[5], &d.field, &d.towers);
        }
    }
    pub(crate) fn driving_cart(&self) -> bool {
        self.fleet().and_then(Fleet::seat).is_some()
    }
    pub(in crate::invasion::extraction) fn cart_hint(&self) -> Option<String> {
        let fleet = self.fleet()?;
        if fleet.seat().is_some() || controls::touch_screen() || self.ads_toggled || self.ads > 0.1
        {
            return None;
        }
        fleet
            .nearby(self.player, self.player_h)
            .map(|_| "E  驾驶叮叮车".into())
    }
}

impl Game {
    pub(crate) fn shuttle_input(&mut self, dt: f32, input: &controls::Controls) -> bool {
        let toggle = controls::command_pressed(KeyCode::E);
        let (gas, steer, brake) = if self.raid.driving_cart() || toggle {
            self.drive_keys(input)
        } else {
            return false;
        };
        self.shuttle_drive(dt, toggle, gas, steer, brake)
    }

    pub(super) fn shuttle_drive(
        &mut self,
        dt: f32,
        toggle: bool,
        gas: f32,
        steer: f32,
        brake: bool,
    ) -> bool {
        let can_board = self.motion.grounded
            && self.motion.mantle_phase().is_none()
            && !self.raid.ads_toggled
            && self.raid.ads < 0.1;

        let Some(d) = self.raid.sortie.as_mut().and_then(|s| s.defense.as_mut()) else {
            return false;
        };
        if d.break_time > 0. {
            return false;
        }
        let fleet = &mut d.fleet;
        if toggle {
            if let Some(i) = fleet.driver.take() {
                let c = &mut fleet.cars[i];
                let right = forward(c.yaw).perp();
                self.p = c.p + right * 1.52;
                self.h = floor(self.p);
                c.speed = 0.;
                c.cooldown = 0.65;
                self.velocity = Vec2::ZERO;
                self.head_pitch = 0.;
                return true;
            }
            if can_board {
                fleet.driver = fleet.nearby(self.p, self.h);
            }
        }
        let Some(i) = fleet.driver else {
            return false;
        };
        let c = &mut fleet.cars[i];
        if toggle {
            self.face = PI - c.yaw;
            self.velocity = dir(self.face) * c.speed;
            self.head_pitch = 0.;
            self.suspension = Default::default();
            self.chase.reset();
            self.race.reset_handling();
            c.path.clear();
            c.relay = None;
            c.target = None;
            self.raid.cancel_weapon_actions();
        } else {
            // Keep the lateral grip and slip from the race simulation. The
            // previous combat tick may have taken momentum out of the cart.
            self.velocity = self.velocity.clamp_length_max(c.speed.abs());
        }
        let steps = (dt * 120.).ceil().clamp(1., 12.) as u32;
        let step = dt / steps as f32;
        let old = self.p;
        for _ in 0..steps {
            self.drive_race(step, gas, steer, brake);
            let fleet = &mut self
                .raid
                .sortie
                .as_mut()
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
                .fleet;
            let c = &mut fleet.cars[i];
            let next = c.p + self.velocity * step;
            if fleet.nav.clear(c.p, next) {
                c.p = next;
            } else {
                self.race.chassis.impact = (self.velocity.length() / 16.).min(1.);
                self.velocity = Vec2::ZERO;
            }
            c.yaw = PI - self.face;
            c.speed = self
                .velocity
                .length()
                .copysign(self.velocity.dot(dir(self.face)));
            self.p = c.p;
        }
        self.h = floor(self.p);
        self.yaw = self.face;
        self.vy = 0.;
        self.suspension.step(
            if toggle { self.p } else { old },
            self.p,
            self.face,
            dt,
            true,
            false,
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deployed() -> Game {
        let mut g = Game::default();
        g.deploy_defense(0);
        let s = g.raid.sortie.as_mut().unwrap();
        let d = s.defense.as_mut().unwrap();
        d.field = field::Field::layout(0);
        d.towers.push(Tower::new(9, pt(0., -174.), 0.));
        d.launch();
        g.p = d.fleet.cars[0].p;
        g.h = floor(g.p);
        g.motion.grounded = true;
        g
    }

    #[test]
    fn distant_pile_and_indoor_delivery_pay_once() {
        let mut g = deployed();
        let r = &mut g.raid;
        r.player = pt(-70., -220.);
        let s = r.sortie.as_mut().unwrap();
        for p in [pt(20., -118.), approach::GOAL] {
            s.drop_pack(p, false);
            s.drop_pack(p, true);
        }
        r.collect_sortie();
        assert_eq!(r.sortie.as_ref().unwrap().packs, 0);
        for _ in 0..1400 {
            r.step_shuttle(0.05);
            r.collect_sortie();
        }
        let s = r.sortie.as_ref().unwrap();
        // Two ordinary and two rare packs, no wave reward in this fixture.
        assert_eq!((s.packs, s.value), (4, 2 * 500 + 2 * 1500));
        assert!(s.loot.is_empty());
    }

    #[test]
    fn board_drive_and_leave_without_entering_a_race() {
        let mut g = deployed();
        let start = g.p;
        assert!(g.shuttle_drive(0.05, true, 1., 0., false));
        for _ in 0..30 {
            g.shuttle_drive(1. / 60., false, 1., 0., false);
        }
        assert!(g.raid.driving_cart() && g.p.distance(start) > 0.1);
        assert!(g.shuttle_drive(0.05, true, 0., 0., false));
        assert!(!g.raid.driving_cart() && !g.race.active);
        assert_eq!(g.velocity, Vec2::ZERO);
        assert!(g.shuttle_drive(0.05, true, 0., 0., false));
        g.raid
            .sortie
            .as_mut()
            .unwrap()
            .defense
            .as_mut()
            .unwrap()
            .towers
            .clear();
        g.raid.step_shuttle(0.05);
        assert!(!g.raid.driving_cart());
    }

    #[test]
    fn fast_front_contact_has_one_landing_and_boss_stops_bus() {
        for boss in [false, true] {
            let mut g = deployed();
            let d = g.raid.sortie.as_mut().unwrap().defense.as_mut().unwrap();
            let mut actors = Vec::new();
            let mut next = 1;
            d.spawn(0., &mut actors, &mut next);
            let c = &mut d.fleet.cars[0];
            actors[0].pos = c.p + pt(0., 2.);
            actors[0].y = 0.;
            actors[0].elite = boss;
            d.runners[0].troop = if boss { Troop::Boss } else { Troop::Regular };
            c.speed = 14.;
            let mut hits = Vec::new();
            d.cart_impacts(0.02, &mut actors, &mut hits);
            assert_eq!(d.runners[0].airborne_cart(), !boss);
            assert!(hits.is_empty());
            if boss {
                assert_eq!(d.fleet.cars[0].speed, 0.);
            }
            d.fleet.cars[0].speed = 0.;
            for _ in 0..120 {
                d.cart_impacts(0.02, &mut actors, &mut hits);
            }
            assert_eq!(hits.len(), usize::from(!boss));
            assert!(!d.runners[0].airborne_cart());
        }
    }
}
