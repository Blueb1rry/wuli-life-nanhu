//! A station is persistent. The vehicles, routes and contacts live for one wave.
use super::*;
mod impact;
mod nav;
mod phase;
pub(super) use impact::Motion;

#[derive(Default)]
pub(super) struct Fleet {
    nav: nav::Nav,
    // Reuse the per-wave working sets across frames and all returning cars.
    search: nav::Search,
    targets: Vec<Vec2>,
    active: std::collections::HashSet<u32>,
    prey: Vec<(u32, Vec2)>,
    cars: Vec<Cart>,
    sites: usize,
    driver: Option<usize>,
    board_prompt: bool,
    boarded: Option<(Vec2, f32)>,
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
    chase: Option<u32>,
    coast: f32,
    cooldown: f32,
}

fn forward(yaw: f32) -> Vec2 {
    pt(yaw.sin(), yaw.cos())
}

impl Fleet {
    pub(super) fn park(&mut self) {
        self.driver = None;
        self.board_prompt = false;
        self.boarded = None;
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
            // A parking suggestion, never a movement boundary.
            let bay = self.nav.nearest(b.p);
            let p = if bay.distance_squared(b.p) <= 64. {
                bay
            } else {
                b.p
            };
            self.cars.push(Cart {
                site: b.p,
                home: p,
                p,
                yaw: b.yaw,
                speed: 0.,
                level: b.level,
                path: Vec::new(),
                target: None,
                chase: None,
                coast: 0.,
                cooldown: 0.,
            });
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
            // placed on foot when its stop is lost.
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
        let targets = &mut self.targets;
        targets.clear();
        targets.extend(
            loot.iter()
                .filter(|l| l.kind != Kind::Supply)
                .map(|l| l.pos),
        );
        let prey = &mut self.prey;
        for (i, c) in self.cars.iter_mut().enumerate() {
            if self.driver == Some(i) {
                continue;
            }
            c.cooldown -= dt;
            if c.target.is_some_and(|p| !targets.contains(&p)) {
                c.target = None;
                c.cooldown = 0.;
            }
            if c.target.is_none() && !targets.is_empty() {
                c.path.clear();
                c.target = targets
                    .iter()
                    .copied()
                    .min_by(|a, b| a.distance_squared(c.p).total_cmp(&b.distance_squared(c.p)));
            }
            // Carry the post-impact momentum through the target instead
            // of stopping and spinning on the spot. Loot still interrupts.
            if c.coast > 0. && c.target.is_none() {
                let edge = pt(609., 779.);
                c.p = (c.p + forward(c.yaw) * c.speed * dt.min(c.coast)).clamp(-edge, edge);
                c.speed = (c.speed - 4. * dt).max(0.);
                c.coast -= dt;
                continue;
            }
            c.coast = 0.;
            let mut aim = None;
            if c.target.is_some() {
                c.chase = None;
            } else if !prey.is_empty() {
                // Stay committed to a moving target instead of oscillating
                // between equally close runners. Other buses look elsewhere.
                let (k, &(id, p)) = prey
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (id, p))| {
                        let d = *p - c.p;
                        let cost =
                            d.length() + 4. * (1. - d.normalize_or_zero().dot(forward(c.yaw)));
                        (Some(*id) != c.chase, (cost * 100.) as i32)
                    })
                    .unwrap();
                prey.swap_remove(k);
                c.chase = Some(id);
                c.path.clear();
                // Aim past the runner to keep speed through contact.
                let dir = (p - c.p).try_normalize().unwrap_or_else(|| forward(c.yaw));
                aim = Some(p + dir * 3.);
            } else {
                c.chase = None;
            }
            if let Some(goal) = c.target {
                // A pile needs only one bus. Ignore walls, lanes and stair access.
                targets.retain(|&v| v != goal);
            } else if aim.is_none()
                && c.path.is_empty()
                && c.cooldown <= 0.
                && c.p.distance_squared(c.home) > 1.
            {
                // Empty shuttles prefer the road home if it connects, but never
                // stop at the grid edge, or get stranded by a closed defense line.
                c.cooldown = 0.45;
                self.nav
                    .route_into(c.p, &[c.home], &mut self.search, &mut c.path);
                if !c.path.last().is_some_and(|&p| {
                    self.nav.connected_pickup(p, c.home) && p.distance_squared(c.home) < 1.
                }) {
                    c.path.clear();
                    c.path.push(c.home);
                }
                c.path.reverse();
            }
            if let Some(wp) = c.target.or(aim).or_else(|| c.path.last().copied()) {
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
        self.fleet
            .cars
            .iter()
            .any(|c| c.p.distance_squared(p) < (3.6 + c.level as f32).powi(2))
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
            if d.fleet.cars.is_empty() {
                return;
            }
            let active = &mut d.fleet.active;
            let prey = &mut d.fleet.prey;
            active.clear();
            prey.clear();
            if d.loot_time <= 0. && !d.runners.is_empty() {
                active.extend(
                    d.runners
                        .iter()
                        .filter(|r| {
                            r.mass() < 3.
                                && r.hold_factor() > 0.
                                && r.perch == 0.
                                && !r.crew.busy()
                                && !r.airborne_cart()
                                && r.impulse.immune <= 0.
                        })
                        .map(|r| r.id),
                );
                prey.extend(
                    self.mini_frogs
                        .iter()
                        .filter(|f| f.hp > 0. && !f.elite && f.y < 1.25 && active.contains(&f.id))
                        .map(|f| (f.id, f.pos)),
                );
            }
            d.fleet.tick(dt, &s.loot, d.bonuses[5], &d.field, &d.towers);
        }
    }
    pub(crate) fn shuttle_boarding(&self) -> Option<(Vec2, f32)> {
        self.fleet()?.boarded
    }
    pub(crate) fn driving_cart(&self) -> bool {
        self.fleet().and_then(Fleet::seat).is_some()
    }
    pub(in crate::invasion::extraction) fn cart_hint(&self) -> Option<String> {
        (self.fleet()?.board_prompt && !controls::touch_screen()).then(|| "E  驾驶叮叮车".into())
    }
}

impl Game {
    pub(crate) fn leave_shuttle(&mut self, scene: &Scene, boarding: Option<(Vec2, f32)>) {
        // Check both static world geometry and the current player-built line.
        // Forced exits (station destruction or planning) follow the same rules.
        let center = self.p;
        for (p, h) in [
            (center, floor(center)),
            boarding.unwrap_or((center, floor(center))),
        ] {
            self.p = p;
            self.h = h;
            self.nearby_solids(scene);
            for ring in 0..=22 {
                let count = (ring * 6).max(1);
                for i in 0..count {
                    let a = i as f32 * 2. * PI / count as f32;
                    let q = p + Vec2::from_angle(a) * (0.55 * ring as f32);
                    let y = if ring == 0 { h } else { floor(q) };
                    if q.x.abs() < 609.
                        && q.y.abs() < 779.
                        && self
                            .motion
                            .solids
                            .iter()
                            .all(|s| !s.overlaps(q, 0.34, y, y + 1.8))
                    {
                        self.p = q;
                        self.h = y;
                        self.vy = 0.;
                        self.motion.grounded = true;
                        return;
                    }
                }
            }
        }
    }

    // Both the interaction prompt and the actual E press must see a player
    // on foot. A shared bike is still owned during its dismount animation.
    fn boardable_shuttle(&self) -> Option<usize> {
        let fleet = self.raid.fleet()?;
        if fleet.driver.is_some()
            || self.current_vehicle().is_some()
            || self.scooter
            || self.vehicle_action_active()
            || self.vehicle_pending.is_some()
            || self.borrowed.is_some()
            || self.bird
            || self.race.active
            || self.event_active()
            || self.motion.crash.knocked()
            || !self.motion.grounded
            || !self.motion.can_ride()
            || self.motion.dive.submerged()
            || self.raid.dropping()
            || self.raid.finished()
            || self.raid.planning()
            || self.raid.ads_toggled
            || self.raid.ads >= 0.1
        {
            return None;
        }
        fleet.nearby(self.p, self.h)
    }

    pub(crate) fn refresh_shuttle_controls(&mut self) {
        let nearby = self.boardable_shuttle().is_some();
        if let Some(d) = self.raid.sortie.as_mut().and_then(|s| s.defense.as_mut()) {
            d.fleet.board_prompt = nearby;
        }
        // Do not overwrite the packed raid magazine or borrow the race phase.
        #[cfg(target_arch = "wasm32")]
        controls::nanhu_touch(
            if self.raid.driving_cart() && !self.raid.finished() && !self.raid.planning() {
                -30
            } else if nearby {
                -29
            } else {
                -31
            },
        );
    }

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
        let seat = if toggle {
            self.boardable_shuttle()
        } else {
            None
        };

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
            fleet.driver = seat;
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
            fleet.boarded = Some((self.p, self.h));
            c.target = None;
            c.chase = None;
            c.coast = 0.;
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
            // Only the shared world limits apply. Never use a navigation
            // clearance margin to constrain driver input or trigger impact.
            let edge = pt(609., 779.);
            c.p = (c.p + self.velocity * step).clamp(-edge, edge);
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
        s.landing = None;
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
    fn boarding_and_prompts_require_unmounted_feet() {
        let mut g = deployed();
        let rejected = |g: &mut Game| {
            g.refresh_shuttle_controls();
            assert!(g.raid.cart_hint().is_none());
            assert!(!g.shuttle_drive(0.05, true, 1., 0., false));
            assert!(!g.raid.driving_cart());
        };
        g.bike = true;
        rejected(&mut g);
        g.scooter = true;
        rejected(&mut g);
        g.scooter = false;
        g.bike = false;
        g.driving = true;
        rejected(&mut g);
        g.driving = false;
        g.bird = true;
        rejected(&mut g);
        g.bird = false;
        g.motion.grounded = false;
        rejected(&mut g);
        g.motion.grounded = true;
        g.begin_vehicle_action(VehicleKind::Bike, true);
        rejected(&mut g);
        g.step_vehicle_action(1.);
        assert!(g.bike);
        g.begin_vehicle_action(VehicleKind::Bike, false);
        rejected(&mut g);
        g.step_vehicle_action(1.);
        assert!(!g.bike);
        g.refresh_shuttle_controls();
        assert!(g.raid.cart_hint().is_some());
        assert!(g.shuttle_drive(0.05, true, 0., 0., false));
        g.refresh_shuttle_controls();
        assert!(g.raid.cart_hint().is_none());
        assert!(g.shuttle_drive(0.05, true, 0., 0., false));
        g.refresh_shuttle_controls();
        assert!(g.raid.cart_hint().is_some());
    }

    #[test]
    fn drive_through_cover_and_outside_parking_grid_then_leave_safely() {
        let mut g = deployed();
        let scene = campus::world();
        let start = pt(0., -149.);
        g.p = start;
        g.raid.place_shuttle_photo(start, 0.);
        assert!(g.shuttle_drive(0.01, true, 1., 0., false));
        for _ in 0..180 {
            g.shuttle_drive(1. / 60., false, 1., 0., false);
        }
        assert!(g.p.y > -140.);
        let outside = pt(76., -190.);
        g.raid.place_shuttle_photo(outside, 0.);
        g.p = outside;
        for _ in 0..60 {
            g.shuttle_drive(1. / 60., false, 1., 0., false);
        }
        assert!(g.p.y > outside.y + 1.);
        let wall = pt(0., -145.);
        g.raid.place_shuttle_photo(wall, 0.);
        assert!(g.shuttle_drive(0.01, true, 0., 0., false));
        g.leave_shuttle(&scene, g.raid.shuttle_boarding());
        assert!(
            g.motion
                .solids
                .iter()
                .all(|b| !b.overlaps(g.p, 0.29, g.h, g.h + 1.75))
        );
        assert!(g.p.distance(wall) < 5.);
    }

    #[test]
    fn parked_bus_returns_from_outside_the_grid_and_collects_beyond_it() {
        let mut g = deployed();
        let r = &mut g.raid;
        let home = r.fleet().unwrap().cars[0].p;
        r.place_shuttle_photo(pt(78., -190.), 0.);
        let pile = pt(84., -183.);
        r.sortie.as_mut().unwrap().drop_pack(pile, false);
        for _ in 0..600 {
            r.step_shuttle(0.05);
            r.collect_sortie();
        }
        assert_eq!(r.sortie.as_ref().unwrap().packs, 1);
        assert!(r.fleet().unwrap().cars[0].p.distance(home) < 1.1);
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
    fn autonomous_run_up_launches_a_ground_runner_without_driver_input() {
        let mut g = deployed();
        let r = &mut g.raid;
        r.mini_frogs.clear();
        let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        let mut next = 1;
        d.spawn(0., &mut r.mini_frogs, &mut next);
        let f = &mut r.mini_frogs[0];
        f.pos = d.fleet.cars[0].p + pt(12., 10.);
        f.elite = false;
        f.y = 0.;
        d.runners[0].troop = Troop::Regular;
        for _ in 0..150 {
            r.step_shuttle(0.04);
            let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
            d.cart_impacts(0.04, &mut r.mini_frogs, &mut Vec::new());
            if d.runners[0].airborne_cart() {
                let hit = d.fleet.cars[0].p;
                for _ in 0..8 {
                    r.step_shuttle(0.04);
                }
                assert!(r.fleet().unwrap().cars[0].p.distance(hit) > 1.);
                return;
            }
        }
        panic!("missed idle interception");
    }

    #[test]
    fn idle_bus_chases_a_runner_but_yields_to_packs_and_driver() {
        let mut g = deployed();
        let r = &mut g.raid;
        r.mini_frogs.clear();
        let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        let mut next = 1;
        d.spawn(0., &mut r.mini_frogs, &mut next);
        let start = d.fleet.cars[0].p;
        let f = &mut r.mini_frogs[0];
        f.pos = start + pt(0., 14.);
        f.elite = false;
        f.y = 0.;
        let id = f.id;
        d.runners[0].troop = Troop::Regular;
        for _ in 0..15 {
            r.step_shuttle(0.05);
        }
        assert_eq!(r.fleet().unwrap().cars[0].chase, Some(id));
        assert!(r.fleet().unwrap().cars[0].p.y > start.y + 1.);
        let pack = start - pt(20., 0.);
        r.sortie.as_mut().unwrap().drop_pack(pack, false);
        r.step_shuttle(0.05);
        let c = &r.fleet().unwrap().cars[0];
        assert_eq!((c.chase, c.target), (None, Some(pack)));
        g.p = c.p;
        assert!(g.shuttle_drive(0.01, true, 0., 0., false));
        let seat = g.p;
        g.raid.step_shuttle(0.05);
        assert_eq!(g.raid.fleet().unwrap().cars[0].p, seat);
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
