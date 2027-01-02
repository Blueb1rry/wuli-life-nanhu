//! Ground navigation on the plaza. A route is shared by a file of runners;
//! once committed, an actor keeps that polyline even when knocked backwards.
use super::*;
use crate::traversal::Solid;
use approach::{FILES, FORK, JOIN, ROUTES};
use std::{cell::RefCell, cmp::Reverse, collections::BinaryHeap, sync::Arc};

const WIDTH: usize = 71;
const ROWS: usize = 103;
const DEPTH: f32 = 101.5 / (ROWS - 1) as f32;
const NORTH: f32 = -181.;
const WALL: u8 = u8::MAX;
const CLIMB: u8 = 64;
const BREAK_THROUGH: u8 = 175;
// Centre-to-corner (0.71 m), elite radius (0.62 m) and sampling margin.
const CLEARANCE: f32 = 1.5;

#[derive(Default)]
pub(super) struct Flow {
    cache: RefCell<Cache>,
    pursuit: Option<(u32, Vec<Block>)>,
    appended: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Trail {
    road: Option<Arc<[Vec2]>>,
    pub(super) cursor: usize,
    contact: f32,
}

#[derive(Default)]
struct Cache {
    revision: u32,
    sites: Vec<(Vec2, f32, f32, usize, u8)>,
    cells: Vec<u8>,
    roads: Vec<Option<Arc<[Vec2]>>>,
}

fn index(p: Vec2) -> usize {
    let x = (p.x + 35.).round().clamp(0., (WIDTH - 1) as f32);
    let row = ((p.y - NORTH) / DEPTH).round().clamp(0., (ROWS - 1) as f32);
    row as usize * WIDTH + x as usize
}

fn point(id: usize) -> Vec2 {
    pt(
        (id % WIDTH) as f32 - 35.,
        NORTH + (id / WIDTH) as f32 * DEPTH,
    )
}

fn ground_obstacle(s: Solid) -> bool {
    s.top > 0.28 && s.base < 2.4
}

impl Cache {
    // The grid only spans the flat square. Never quantise the steps,
    // the doors, or the paths around the columns of the Boxue arch.
    fn stamp(&mut self, s: Solid, burden: u8) {
        let radius =
            s.axis.abs() * s.radius.x + s.axis.perp().abs() * s.radius.y + Vec2::splat(CLEARANCE);
        let lo = index(s.p - radius);
        let hi = index(s.p + radius);
        for row in lo / WIDTH..=hi / WIDTH {
            for x in lo % WIDTH..=hi % WIDTH {
                let i = row * WIDTH + x;
                if self.cells[i] < burden && s.gap(point(i)) < CLEARANCE {
                    self.cells[i] = burden;
                }
            }
        }
    }

    fn sync(&mut self, field: &field::Field, towers: &[Tower]) {
        let live = towers.iter().map(|b| (b.p, b.yaw, b.lift, b.kind, b.level));
        if !self.cells.is_empty()
            && self.revision == field.revision
            && live.clone().eq(self.sites.iter().copied())
        {
            return;
        }
        self.revision = field.revision;
        self.sites.clear();
        self.sites.extend(live);
        self.cells.resize(WIDTH * ROWS, 0);
        self.cells.fill(0);
        self.roads.clear();
        self.roads.resize(2 * ROUTES * FILES, None);
        for s in field.footprints() {
            self.stamp(s, WALL);
        }
        for b in towers {
            if b.lift > 0. || !(-188. ..=-73.).contains(&b.p.y) {
                continue;
            }
            for s in b.solids().filter(|s| ground_obstacle(*s)) {
                self.stamp(s, if s.top <= 1.4 { CLIMB } else { BREAK_THROUGH });
            }
        }
    }

    fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let samples = (a.distance(b) * 8.).ceil().max(1.);
        (0..=samples as usize).all(|i| self.cells[index(a.lerp(b, i as f32 / samples))] == 0)
    }

    fn road(&self, lane: usize, slot: usize) -> Arc<[Vec2]> {
        let base = approach::path(lane, slot);
        let guide = &base[FORK..=JOIN];
        if guide.windows(2).all(|leg| self.clear(leg[0], leg[1])) {
            return Arc::from(base);
        }
        // Cost is in tenths of a metre. Keep the intended crossing as a
        // preference, so flanking troops don't all converge on one grid line.
        let preferred: [f32; ROWS] = std::array::from_fn(|row| {
            let z = point(row * WIDTH).y;
            let i = guide.partition_point(|p| p.y < z).clamp(1, guide.len() - 1);
            let (a, b) = (guide[i - 1], guide[i]);
            a.lerp(b, (z - a.y) / (b.y - a.y)).x
        });
        let start = index(base[FORK]);
        let goal = index(base[JOIN]);
        let heuristic = |i: usize| {
            let dx = (goal % WIDTH).abs_diff(i % WIDTH);
            let dz = (goal / WIDTH).abs_diff(i / WIDTH);
            (dx.max(dz) * 10 + dx.min(dz) * 4) as u32
        };
        let mut costs = vec![u32::MAX; WIDTH * ROWS];
        let mut prev = vec![0u16; WIDTH * ROWS];
        let mut open = BinaryHeap::new();
        costs[start] = 0;
        open.push(Reverse((heuristic(start), 0, start)));
        while let Some(Reverse((_, cost, i))) = open.pop() {
            if cost != costs[i] {
                continue;
            }
            if i == goal {
                break;
            }
            let (x, z) = (i % WIDTH, i / WIDTH);
            let start_row = z.saturating_sub(1);
            let rows = &preferred[start_row..=(z + 1).min(ROWS - 1)];
            for (offset, &target_x) in rows.iter().enumerate() {
                let nz = start_row + offset;
                for nx in x.saturating_sub(1)..=(x + 1).min(WIDTH - 1) {
                    let next = nz * WIDTH + nx;
                    if self.cells[next] == WALL || next == i {
                        continue;
                    }
                    let diagonal = nz != z && nx != x;
                    if diagonal
                        && (self.cells[nz * WIDTH + x] != 0 || self.cells[z * WIDTH + nx] != 0)
                    {
                        continue;
                    }
                    let drift = ((point(next).x - target_x).abs() * 0.65) as u32;
                    let total =
                        cost + if diagonal { 14 } else { 10 } + u32::from(self.cells[next]) + drift;
                    if total < costs[next] {
                        costs[next] = total;
                        prev[next] = i as u16;
                        open.push(Reverse((total + heuristic(next), total, next)));
                    }
                }
            }
        }
        // Every supported layout reserves a continuous X=±23 passage.
        // An unreachable endpoint can only arise from an invalid layout.
        if costs[goal] == u32::MAX {
            return Arc::from(base);
        }
        let mut path = vec![base[JOIN]];
        let mut i = goal;
        while i != start {
            i = usize::from(prev[i]);
            path.push(if i == start { base[FORK] } else { point(i) });
        }
        path.reverse();
        // Shorten grid stair-steps only along a clear segment. Keeping a
        // limited horizon preserves the original lane's overall shape.
        let mut full = base[..=FORK].to_vec();
        let mut i = 0;
        while i + 1 < path.len() {
            let last = (i + 12).min(path.len() - 1);
            i = (i + 2..=last)
                .rev()
                .find(|j| self.clear(path[i], path[*j]))
                .unwrap_or(i + 1);
            full.push(path[i]);
        }
        full.extend_from_slice(&base[JOIN + 1..]);
        full.into()
    }
}

impl Flow {
    fn road(
        &self,
        field: &field::Field,
        towers: &[Tower],
        lane: usize,
        slot: usize,
    ) -> Arc<[Vec2]> {
        let mut c = self.cache.borrow_mut();
        c.sync(field, towers);
        let key = (lane * ROUTES + approach::route(slot).unwrap_or(0)) * FILES + slot % FILES;
        if let Some(path) = &c.roads[key] {
            return path.clone();
        }
        let road = c.road(lane, slot);
        c.roads[key] = Some(road.clone());
        road
    }
}

impl Defense {
    pub(in crate::invasion::extraction) fn flow_preview(
        &self,
        lane: usize,
        route: usize,
    ) -> Vec<Vec2> {
        self.flow
            .road(
                &self.field,
                &self.towers,
                lane,
                approach::routed_slot(0, route),
            )
            .to_vec()
    }

    pub(super) fn pick_trails(&mut self, actors: &[MiniFrog], dt: f32) {
        for r in &mut self.runners {
            if r.step > FORK || r.trail.road.is_some() {
                continue;
            }
            let Some(f) = actors.iter().find(|f| f.id == r.id) else {
                continue;
            };
            // Choose the branch first, then resolve its local obstacles. A
            // long frame may reach the fork from the preceding straight.
            if f.pos.y + (dt * 32.).max(6.) >= NORTH && f.pos.y < NORTH + 3. {
                r.trail.road = Some(self.flow.road(&self.field, &self.towers, r.lane, r.slot));
                r.trail.cursor = r.step;
            }
        }
    }
}

impl Runner {
    pub(super) fn follow(&mut self, pos: &mut Vec2, distance: f32) {
        let Some(path) = self.trail.road.as_ref() else {
            approach::advance(pos, self.lane, self.slot, &mut self.step, distance);
            return;
        };
        let exit = path.len() - (approach::PATH_LEN - JOIN);
        // Transport and airdrops can reset the surveyed segment externally.
        if self.step < FORK {
            self.trail.cursor = self.step;
        } else if self.step >= JOIN {
            self.trail.cursor = exit + self.step - JOIN;
        }
        approach::along(path, pos, &mut self.trail.cursor, distance);
        let i = self.trail.cursor;
        self.step = if i < FORK {
            i
        } else if i >= exit {
            JOIN + i - exit
        } else {
            FORK + [-130., -123., -113., -102.].partition_point(|z| *z <= pos.y)
        };
    }

    pub(super) fn walking_lift(&self, towers: &[Tower], p: Vec2) -> f32 {
        // Approaching a machine from the side must not trigger a vault.
        // Retain the original swept ramps outside the reroutable square.
        if self.trail.road.is_some() && (FORK..JOIN).contains(&self.step) {
            let mut lift = 0.0f32;
            for b in towers {
                if b.lift > 0. || b.p.distance_squared(p) > (b.contact_radius() + 1.1).powi(2) {
                    continue;
                }
                for s in b.solids() {
                    let gap = s.gap(p);
                    if gap < 1.1 && s.base < 2.4 && (s.top <= 1.4 || gap < 0.65) {
                        lift = lift.max(s.top * ease((1.1 - gap) / 0.44));
                    }
                }
            }
            return lift;
        }
        assault::vault_height(towers, p)
    }

    // A static obstruction cannot soft-lock a whole wave. Low obstacles are
    // clambered over; tall ones are attacked at the point of contact until a
    // gap opens. A weapon, bus or wind knockback can still interrupt this.
    pub(super) fn passage(
        &mut self,
        towers: &[Tower],
        pos: Vec2,
        distance: f32,
        dt: f32,
        hit: &mut Option<Vec2>,
    ) -> f32 {
        if distance <= 0. || self.trail.road.is_none() || !(FORK..JOIN).contains(&self.step) {
            self.trail.contact = 0.;
            return distance;
        }
        let mut next = pos;
        let saved = (self.step, self.trail.cursor);
        self.follow(&mut next, distance);
        (self.step, self.trail.cursor) = saved;
        let mut low = false;
        for b in towers {
            if b.lift > 0.
                || b.p.distance_squared(pos) > (b.contact_radius() + 1. + distance).powi(2)
            {
                continue;
            }
            for s in b.solids() {
                if !ground_obstacle(s)
                    || s.gap(pos).min(s.gap(next)).min(s.gap(pos.lerp(next, 0.5))) >= 0.68
                {
                    continue;
                }
                if s.top <= 1.4 {
                    low = true;
                    continue;
                }
                self.trail.contact += dt;
                if self.trail.contact >= 0.56 {
                    self.trail.contact = 0.;
                    *hit = Some(b.p);
                }
                return 0.;
            }
        }
        self.trail.contact = 0.;
        if low { distance * 0.24 } else { distance }
    }
}

impl Raid {
    pub(in crate::invasion::extraction) fn guard_minions(&mut self, dt: f32, cap: usize) {
        let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        if let Some(grid) = &mut self.mini_walls {
            if d.flow
                .pursuit
                .as_ref()
                .is_none_or(|(v, _)| *v != d.field.revision)
            {
                let mut overlay = Scene::default();
                // The seven original barriers were baked with the campus.
                for s in d.field.footprints().skip(barricades().len()) {
                    s.guard_wall(&mut overlay);
                }
                d.flow.pursuit = Some((d.field.revision, overlay.walls));
            }
            grid.push_cover(&d.flow.pursuit.as_ref().unwrap().1, &mut d.flow.appended);
        }
        self.step_minions(dt, 1., cap);
        if let Some(grid) = &mut self.mini_walls {
            let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
            grid.pop_cover(&mut d.flow.appended);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scout(layout: u8) -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        d.field = field::Field::layout(layout);
        d.begin();
        let mut group = Vec::new();
        d.spawn(0., &mut group, &mut 1);
        d.pending = 0;
        (d, group)
    }

    #[test]
    fn every_layout_and_file_stays_clear_and_retraces_its_detours() {
        let scene = campus::world();
        let grid = mini_walls::Grid::bake(&scene, false);
        for id in 0..3 {
            let (mut d, _) = scout(id);
            d.towers.push(Tower::new(5, approach::front(0), 0.58));
            d.towers.push(Tower::new(5, approach::front(1), 0.58));
            for lane in 0..2 {
                for route in 0..ROUTES {
                    for file in 0..FILES {
                        let slot = approach::routed_slot(file, route);
                        let mut runner = Runner {
                            lane,
                            slot,
                            step: FORK,
                            ..Default::default()
                        };
                        let road = d.flow.road(&d.field, &d.towers, lane, slot);
                        let base = approach::path(lane, slot);
                        assert_eq!(road[..FORK], base[..FORK]);
                        assert!(road.ends_with(&base[JOIN..]));
                        runner.trail.road = Some(road);
                        runner.trail.cursor = FORK;
                        let mut pos = base[FORK];
                        for _ in 0..1700 {
                            assert!(
                                clear(grid.near(pos), pos, mini_walls::radius(true)),
                                "campus {id} {lane} {route} {file} {pos:?}"
                            );
                            for wall in d.field.footprints() {
                                assert!(
                                    wall.gap(pos) > 0.62,
                                    "{id} {lane} {route} {file} {pos:?} {wall:?}"
                                );
                            }
                            assert!(
                                d.towers
                                    .iter()
                                    .flat_map(Tower::solids)
                                    .all(|s| s.gap(pos) > 0.62),
                                "bike {id} {lane} {route} {file} {pos:?}"
                            );
                            runner.follow(&mut pos, 0.125);
                            if runner.step >= JOIN {
                                break;
                            }
                        }
                        assert!(runner.step >= JOIN);
                        let here = pos;
                        runner.follow(&mut pos, -80.);
                        runner.follow(&mut pos, 80.);
                        assert!(here.distance(pos) < 0.001);
                        runner.follow(&mut pos, 250.);
                        assert_eq!(pos, approach::GOAL);
                    }
                }
            }
        }
    }

    #[test]
    fn side_pass_does_not_spend_a_rack_charge_or_halt_a_scout() {
        for layout in 0..3 {
            let (mut d, mut actors) = scout(layout);
            let center = approach::path(0, 0)[8];
            let direct = d.flow_preview(0, 0);
            d.towers.push(Tower::new(5, center, 0.3));
            let detour = d.flow_preview(0, 0);
            assert_ne!(direct, detour);
            let far = Vec2::splat(500.);
            for _ in 0..420 {
                d.operate(0.1, &mut actors, far, &mut 100.);
                d.march(0.1, &mut actors, far, 0., 1.64);
                assert_eq!(d.runners[0].delay, 0.);
                assert_eq!(d.towers[0].reload, 0.);
                if d.breached {
                    break;
                }
            }
            assert!(d.breached);
            d.towers[0].lift = 3.;
            assert_eq!(direct, d.flow_preview(0, 0));
            assert_eq!(assault::vault_height(&d.towers, center), 0.);
        }
    }

    #[test]
    fn sealed_bike_rows_cost_time_and_solid_stacks_break_instead_of_stalling() {
        for kind in [5, 7] {
            let (mut d, mut group) = scout(1);
            for x in -15..=15 {
                d.towers
                    .push(Tower::new(kind, pt(x as f32 * 2.35, -135.), 0.));
            }
            let count = d.towers.len();
            let far = Vec2::splat(500.);
            let mut slowed = false;
            for _ in 0..750 {
                let from = group[0].pos;
                d.march(0.05, &mut group, far, 0., 1.64);
                let f = &group[0];
                if (f.pos.y + 135.).abs() < 1.2 {
                    slowed |= f.pos.distance(from) < 0.19 && f.y > 0.65;
                }
                if d.breached {
                    break;
                }
            }
            // The last step and the uninterrupted 2.4 s capture are separate.
            assert!(
                group[0].pos.distance(approach::GOAL) <= 3.5,
                "kind {kind}, stuck at {:?}",
                group[0].pos
            );
            for _ in 0..25 {
                d.march(0.1, &mut group, far, 0., 1.64);
            }
            assert!(d.breached);
            if kind == 5 {
                assert!(slowed);
                assert_eq!(d.towers.len(), count);
            } else {
                assert!(d.towers.len() < count);
            }
        }
    }

    #[test]
    fn both_flanks_clear_all_layouts_at_full_live_count_and_after_a_gate_push() {
        for id in 0..3 {
            let mut d = Defense::new();
            d.field = field::Field::layout(id);
            d.wave = 19;
            d.begin();
            for lane in 0..2 {
                let p = approach::front(lane);
                d.towers.push(Tower::new(5, p, 0.2));
                d.towers.push(Tower::new(8, p + Vec2::Y * 5., 0.));
            }
            let mut actors = vec![];
            let mut next = 1;
            let far = Vec2::splat(500.);
            let mut arrived = [false; 2];
            for _ in 0..950 {
                d.spawn(0.1, &mut actors, &mut next);
                d.operate(0.1, &mut actors, far, &mut 100.);
                d.march(0.1, &mut actors, far, 0., 1.64);
                for f in &actors {
                    if (NORTH..=-79.5).contains(&f.pos.y) {
                        assert!(
                            d.field
                                .footprints()
                                .all(|s| s.gap(f.pos) >= mini_walls::radius(f.elite)),
                            "layout {id}, at {:?}",
                            f.pos
                        );
                    }
                    if f.pos.distance(approach::GOAL) < 3.5 {
                        arrived[d.lane(f.id).unwrap()] = true;
                    }
                }
                if arrived == [true, true] {
                    break;
                }
            }
            assert_eq!(arrived, [true, true]);
            assert_eq!(actors.len(), SORTIE_CAP);
        }
    }

    #[test]
    fn pursuit_blocks_a_field_wall_and_releases_its_temporary_overlay() {
        let mut game = Game::default();
        game.start_extraction();
        let raid = &mut game.raid;
        let (mut d, mut group) = scout(0);
        d.wave = 1;
        let wall = d
            .field
            .footprints()
            .find(|s| s.p == pt(14., -124.5))
            .unwrap();
        let start = wall.p - Vec2::Y * 4.;
        group[0].pos = start;
        raid.mini_frogs = group;
        raid.mini_walls = Some(mini_walls::Grid::from_walls(&[]));
        raid.player = wall.p + Vec2::Y * 4.;
        raid.sortie.as_mut().unwrap().defense = Some(d);
        for _ in 0..70 {
            raid.guard_minions(0.05, 80);
            assert!(wall.gap(raid.mini_frogs[0].pos) >= mini_walls::radius(false) - 0.01);
            assert!(raid.mini_walls.as_ref().unwrap().near(start).is_empty());
        }
        assert!(raid.mini_frogs[0].pos.distance(start) > 1.);
    }
}
