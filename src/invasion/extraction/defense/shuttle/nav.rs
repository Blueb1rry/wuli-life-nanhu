//! Advisory parking paths for empty shuttles and landing checks for
//! solid runners. Neither driving nor collecting uses this grid.
use super::*;
use crate::traversal::Solid;
use std::{cell::RefCell, collections::HashMap};

// One metre cells, including the east/west crossing below the car park.
const HALF: i32 = 41;
const NORTH: i32 = -180;
const SOUTH: i32 = -67;
const WIDTH: usize = (2 * HALF + 1) as usize;
const COUNT: usize = WIDTH * (SOUTH - NORTH + 1) as usize;
// 2.46 m turning radius for a 4.6 x 1.7 m body, plus half a cell diagonal
// and a little clearance around the bodywork.
const MARGIN: f32 = 3.30;
const NONE: u16 = u16::MAX;

#[derive(Default)]
pub(super) struct Nav {
    labels: Vec<u16>,
    regions: Vec<Vec<u16>>,
    // Stationary drops share a projected pickup point across all carts in
    // a region. Discard these on rebuild or after a long wave.
    stops: RefCell<HashMap<(u16, u32, u32), u16>>,
    revision: u32,
    sites: Vec<(Vec2, f32, usize)>,
}

fn point(i: usize) -> Vec2 {
    pt(
        (i % WIDTH) as f32 - HALF as f32,
        (i / WIDTH) as f32 + NORTH as f32,
    )
}

fn index(p: Vec2) -> usize {
    let x = (p.x.round() as i32).clamp(-HALF, HALF) + HALF;
    let z = (p.y.round() as i32).clamp(NORTH, SOUTH) - NORTH;
    z as usize * WIDTH + x as usize
}

fn neighbors(i: usize) -> impl Iterator<Item = usize> {
    [i.wrapping_sub(WIDTH), i + WIDTH, i.wrapping_sub(1), i + 1]
        .into_iter()
        .filter(move |&j| j < COUNT && (j % WIDTH).abs_diff(i % WIDTH) <= 1)
}

// Allocate BFS work storage only for a blocked route. All cars on one
// grid reuse it sequentially. No previous route survives a search.
#[derive(Default)]
pub(super) struct Search {
    goals: Vec<(usize, f32)>,
    prev: Vec<u16>,
    penalty: Vec<f32>,
    queue: Vec<u16>,
    path: Vec<Vec2>,
}

impl Nav {
    pub(super) fn rebuild(&mut self, field: &field::Field, towers: &[Tower]) {
        // Speed strips are driveable. Upper-deck towers sit on cover already
        // excluded by the field. Damage and cooldowns never change a footprint.
        let ground = towers.iter().filter(|t| t.lift == 0. && t.kind != 0);
        let sites = ground.clone().map(|t| (t.p, t.yaw, t.kind));
        if !self.labels.is_empty()
            && self.revision == field.revision
            && sites.clone().eq(self.sites.iter().copied())
        {
            return;
        }
        self.revision = field.revision;
        self.sites.clear();
        self.sites.extend(sites);
        self.labels.clear();
        self.labels.extend((0..COUNT).map(|i| {
            let p = point(i);
            if p.x.abs() <= 33. || p.y >= library::CENTER.y - library::ARRIVAL {
                0
            } else {
                NONE
            }
        }));
        for obstacle in field.footprints().chain(ground.flat_map(Tower::solids)) {
            if obstacle.base < 2.6 && obstacle.top > 0.12 {
                self.block(obstacle);
            }
        }
        self.stops.get_mut().clear();
        self.regions.clear();
        for start in 0..COUNT {
            if self.labels[start] != 0 {
                continue;
            }
            let label = self.regions.len() as u16 + 1;
            self.labels[start] = label;
            let mut region = vec![start as u16];
            let mut head = 0;
            while head < region.len() {
                for j in neighbors(region[head] as usize) {
                    if self.labels[j] == 0 {
                        self.labels[j] = label;
                        region.push(j as u16);
                    }
                }
                head += 1;
            }
            self.regions.push(region);
        }
    }

    fn block(&mut self, s: Solid) {
        let r = s.axis.abs() * s.radius.x + s.axis.perp().abs() * s.radius.y + Vec2::splat(MARGIN);
        let lo = index(s.p - r);
        let hi = index(s.p + r);
        for z in lo / WIDTH..=hi / WIDTH {
            for x in lo % WIDTH..=hi % WIDTH {
                let i = z * WIDTH + x;
                if self.labels[i] != NONE && s.gap(point(i)) < MARGIN {
                    self.labels[i] = NONE;
                }
            }
        }
    }

    fn passable(&self, p: Vec2) -> bool {
        p.x.abs() <= HALF as f32
            && (NORTH as f32..=SOUTH as f32).contains(&p.y)
            && self.labels.get(index(p)).is_some_and(|&id| id != NONE)
    }

    pub(super) fn clear(&self, from: Vec2, to: Vec2) -> bool {
        if !self.passable(from) || !self.passable(to) {
            return false;
        }
        // Visit every crossed cell, including both sides at corners. A
        // smooth path must remain driveable when replayed in short frames.
        let mut i = index(from);
        let end = index(to);
        let delta = to - from;
        let x_step = if delta.x > 0. { 1 } else { -1 };
        let z_step = if delta.y > 0. {
            WIDTH as isize
        } else {
            -(WIDTH as isize)
        };
        while i != end {
            let boundary = point(i) - from + delta.signum() * 0.5;
            let tx = if i % WIDTH == end % WIDTH {
                f32::INFINITY
            } else {
                boundary.x / delta.x
            };
            let tz = if i / WIDTH == end / WIDTH {
                f32::INFINITY
            } else {
                boundary.y / delta.y
            };
            if (tx - tz).abs() < 1e-5
                && (self.labels[i.wrapping_add_signed(x_step)] == NONE
                    || self.labels[i.wrapping_add_signed(z_step)] == NONE)
            {
                return false;
            }
            i = i.wrapping_add_signed(if tx <= tz { x_step } else { z_step });
            if self.labels[i] == NONE {
                return false;
            }
        }
        true
    }

    pub(super) fn nearest(&self, p: Vec2) -> Vec2 {
        let i = index(p);
        if self.labels.get(i).is_some_and(|&id| id != NONE) {
            return point(i);
        }
        self.labels
            .iter()
            .enumerate()
            .filter(|(_, id)| **id != NONE)
            .map(|(j, _)| point(j))
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(p)
    }

    fn stop(&self, label: u16, p: Vec2) -> usize {
        let i = index(p);
        if self.labels[i] == label {
            return i;
        }
        let key = (label, p.x.to_bits(), p.y.to_bits());
        let mut cache = self.stops.borrow_mut();
        if let Some(&end) = cache.get(&key) {
            return end as usize;
        }
        if cache.len() >= 4096 {
            cache.clear();
        }
        let region = &self.regions[label as usize - 1];
        let mut end = region[0];
        let mut best = f32::INFINITY;
        for &j in region {
            let d = point(j as usize).distance_squared(p);
            if d < best {
                best = d;
                end = j;
            }
        }
        cache.insert(key, end);
        end as usize
    }

    pub(super) fn connected_pickup(&self, from: Vec2, p: Vec2) -> bool {
        self.passable(from)
            && from.distance_squared(point(self.stop(self.labels[index(from)], p))) <= 0.9 * 0.9
    }

    #[cfg(test)]
    fn route(&self, from: Vec2, targets: &[Vec2]) -> Vec<Vec2> {
        let mut route = Vec::new();
        self.route_into(from, targets, &mut Search::default(), &mut route);
        route
    }
    pub(super) fn route_into(
        &self,
        from: Vec2,
        targets: &[Vec2],
        search: &mut Search,
        route: &mut Vec<Vec2>,
    ) {
        route.clear();
        if targets.is_empty() || !self.passable(from) {
            return;
        }
        // Check the nearest estimated pickup first. A visible destination
        // needs no grid search. Penalise long relays across a wall or stairs.
        let start = index(from);
        let Search {
            goals,
            prev,
            penalty,
            queue,
            path,
        } = search;
        goals.clear();
        let mut best = f32::INFINITY;
        let mut end = start;
        for &p in targets {
            let i = self.stop(self.labels[start], p);
            let q = point(i);
            let distance = from.distance(q);
            if distance <= 0.9 {
                continue;
            }
            let relay = 2. * q.distance(p);
            goals.push((i, relay));
            if distance + relay < best {
                best = distance + relay;
                end = i;
            }
        }
        if goals.is_empty() {
            return;
        }
        if self.clear(from, point(end)) {
            route.push(point(end));
            return;
        }
        // A single breadth-first search for all destinations. Stop as soon
        // as every remaining path already costs more than a known pickup.
        prev.clear();
        prev.resize(COUNT, NONE);
        penalty.clear();
        penalty.resize(COUNT, f32::INFINITY);
        for &(i, relay) in goals.iter() {
            penalty[i] = penalty[i].min(relay);
        }
        queue.clear();
        queue.reserve(COUNT);
        queue.push(start as u16);
        prev[start] = start as u16;
        best = f32::INFINITY;
        let mut head = 0;
        let mut distance = 0.;
        while head < queue.len() && distance < best {
            distance += 1.;
            let layer = queue.len();
            while head < layer {
                let i = queue[head];
                for j in neighbors(i as usize) {
                    if self.labels[j] == NONE || prev[j] != NONE {
                        continue;
                    }
                    prev[j] = i;
                    queue.push(j as u16);
                    if distance + penalty[j] < best {
                        best = distance + penalty[j];
                        end = j;
                    }
                }
                head += 1;
            }
        }
        // Pull the path taut, only skipping corners visible to the full
        // vehicle. A manual driver can release control between cell centres.
        path.clear();
        while end != start {
            path.push(point(end));
            end = prev[end] as usize;
        }
        let mut at = from;
        if path.last().is_some_and(|&p| !self.clear(at, p)) {
            at = point(start);
            route.push(at);
        }
        while let Some(mut next) = path.pop() {
            while let Some(&farther) = path.last() {
                if !self.clear(at, farther) {
                    break;
                }
                path.pop();
                next = farther;
            }
            route.push(next);
            at = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reused_routes_match_cold_search_for_mixed_pickups_and_grid_changes() {
        let mut nav = Nav::default();
        let mut search = Search::default();
        let mut route = Vec::new();
        for level in 0..3 {
            let field = field::Field::layout(level);
            nav.rebuild(&field, &[]);
            let start = nav.nearest(pt(0., -176.));
            let stair = library::CENTER + pt(library::NORTH_STAIR_X, -library::STAIR_END);
            let mut goals = vec![stair, pt(40., -121.)];
            for _ in 0..3 {
                nav.route_into(start, &goals, &mut search, &mut route);
                assert_eq!(route, nav.route(start, &goals));
                goals.pop();
            }
        }
        assert!(search.queue.capacity() >= COUNT);
    }
    #[test]
    fn reaches_stair_approaches_and_keeps_the_whole_bus_clear() {
        for id in 0..3 {
            let field = field::Field::layout(id);
            let mut nav = Nav::default();
            nav.rebuild(&field, &[]);
            for side in [-1., 1.] {
                let mut p = pt(0., -176.);
                let stair =
                    library::CENTER + pt(side * library::NORTH_STAIR_X, -library::STAIR_END);
                let route = nav.route(p, &[stair]);
                assert!(!route.is_empty());
                for q in route {
                    assert!(nav.clear(p, q));
                    for i in 0..=100 {
                        let at = p.lerp(q, i as f32 / 100.);
                        assert!(field.footprints().all(|s| s.gap(at) >= 2.46));
                    }
                    p = q;
                }
                assert!(p.distance(stair) < 7.);
            }
        }
    }

    #[test]
    fn fleet_shares_remote_stops_until_the_grid_changes() {
        let mut nav = Nav::default();
        let field = field::Field::default();
        nav.rebuild(&field, &[]);
        let packs: Vec<_> = (0..80).map(|i| pt(60., -85. - i as f32)).collect();
        let targets: Vec<_> = packs.iter().map(|&p| nav.nearest(p)).collect();
        for _ in 0..4 {
            for (&stop, &pack) in targets.iter().zip(&packs) {
                assert!(nav.connected_pickup(stop, pack));
            }
        }
        assert_eq!(nav.stops.borrow().len(), packs.len());
        nav.rebuild(&field, &[]);
        assert_eq!(nav.stops.borrow().len(), packs.len());
        nav.rebuild(&field::Field::layout(0), &[]);
        assert!(nav.stops.borrow().is_empty());
    }

    #[test]
    fn replans_for_moved_towers_and_never_crosses_a_closed_line() {
        let mut nav = Nav::default();
        let field = field::Field::default();
        let a = pt(23., -140.);
        let b = pt(23., -104.);
        nav.rebuild(&field, &[]);
        assert!(nav.clear(a, b));
        let mut wall: Vec<_> = (-6..=6)
            .map(|n| Tower::new(5, pt(n as f32 * 5., -130.), 0.))
            .collect();
        nav.rebuild(&field, &wall);
        assert!(!nav.clear(a, b));
        let stop = *nav.route(a, &[b]).last().unwrap();
        assert!(stop.y < -130.);
        assert!(nav.connected_pickup(stop, b));
        assert!(!nav.connected_pickup(a, b));
        assert!(nav.route(stop, &[b]).is_empty());
        assert_eq!(nav.route(a, &[b, pt(23., -145.)]), vec![pt(23., -145.)]);
        for t in &mut wall {
            t.p.y -= 30.;
        }
        nav.rebuild(&field, &wall);
        assert!(!nav.connected_pickup(stop, b));
        assert!(nav.clear(a, b));
        assert!(!nav.clear(a, pt(44., -125.)));
        let wall = pt(0., -145.);
        let bay = nav.nearest(wall);
        assert_ne!(bay, wall);
        assert!(nav.clear(bay, bay));
        assert!(!nav.clear(wall, bay));
    }
}
