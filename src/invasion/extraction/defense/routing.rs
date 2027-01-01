//! Select one of the surveyed crossings as a runner leaves the flag court.
//! No grid search, wall edits or changes to the side chosen by deployment.
use super::*;
use approach::{FORK, JOIN, ROUTES};

type Losses = [[u8; ROUTES]; 2];

#[derive(Default)]
pub(super) struct Reports {
    current: Losses,
    previous: Losses,
    dispatched: [usize; 2],
}

impl Reports {
    pub(super) fn next_wave(&mut self) {
        self.previous = std::mem::take(&mut self.current);
        self.dispatched = [0; 2];
    }

    fn retire(&mut self, runner: &Runner) {
        // A sniper at the arch or a kill on the shared stairs says
        // nothing about which route across the plaza is dangerous.
        if (FORK..JOIN).contains(&runner.step)
            && let Some(route) = approach::route(runner.slot)
        {
            let losses = &mut self.current[runner.lane][route];
            *losses = losses.saturating_add(1);
        }
    }
}

// Only count the exposed part of the route. A book launcher can cover
// several crossings but the time spent in range varies substantially.
fn exposure(tower: &Tower, path: &[Vec2]) -> f32 {
    let mut metres = 0.;
    for leg in path.windows(2) {
        let a = leg[0];
        let v = leg[1] - a;
        let len = v.length();
        let closest = a + v * ((tower.p - a).dot(v) / v.length_squared()).clamp(0., 1.);
        if closest.distance_squared(tower.p) > tower.radius().powi(2) {
            continue;
        }
        // The narrowest obstacle is a 3.3 m strip. Test its actual rotation
        // and the wind cone, rather than treating either as a full disk.
        let samples = (len / 2.5).ceil() as usize;
        let covered = (0..samples)
            .filter(|&i| tower.affects(a + v * ((i as f32 + 0.5) / samples as f32)))
            .count();
        metres += len * covered as f32 / samples as f32;
    }
    if metres == 0. {
        return 0.;
    }
    let power = match tower.kind {
        1 | 4 => 1.35,
        2 | 5 | 8 | 9 => 1.15,
        _ => 0.8,
    };
    power * (0.8 + 0.25 * tower.level as f32) * (1. + metres / 16.)
}

impl Defense {
    pub(super) fn retire_runners(&mut self, actors: &[MiniFrog]) {
        self.runners.retain(|r| {
            let live = actors.iter().any(|f| f.id == r.id);
            if !live {
                self.routes.retire(r);
            }
            live
        });
    }

    fn crossing(&self, runner: &Runner, at: Vec2) -> usize {
        let lane = runner.lane;
        // Keep a visible vanguard on the marked line. Relaxed groups
        // send fewer flankers so the player's first defenses still matter.
        let interval = if self.relaxed { 2 } else { 4 };
        if self.routes.dispatched[lane].is_multiple_of(interval) {
            return 0;
        }
        let mut cost = [0., 1.25, 1.];
        for (route, score) in cost.iter_mut().enumerate() {
            let loss = self.routes.current[lane][route] as f32
                + 0.5 * self.routes.previous[lane][route] as f32;
            *score += loss.min(5.);
        }
        for other in &self.runners {
            if other.lane == lane
                && other.step < JOIN
                && let Some(route) = approach::route(other.slot)
            {
                let stalled = other.delay > 0. || other.slow > 0. || other.recoil > 0.;
                cost[route] += if stalled { 1.25 } else { 0.4 };
            }
        }
        let paths: [_; ROUTES] = std::array::from_fn(|route| {
            approach::path(lane, approach::routed_slot(runner.slot, route))
        });
        for tower in &self.towers {
            // The flag court affords a view of the front line, not the
            // stairs or the lobby. A healing booth poses no direct threat.
            if tower.kind == 7 || tower.p.y < at.y || tower.p.distance_squared(at) > 68. * 68. {
                continue;
            }
            for (route, path) in paths.iter().enumerate() {
                cost[route] += exposure(tower, &path[FORK..=JOIN]);
            }
        }
        (0..ROUTES)
            .min_by(|&a, &b| cost[a].total_cmp(&cost[b]))
            .unwrap()
    }

    pub(super) fn choose_routes(&mut self, actors: &[MiniFrog]) {
        let unlock = if self.relaxed { 6 } else { 4 };
        if self.wave < unlock {
            return;
        }
        // Decide once on the common stem. Even a full reset by the campus
        // shuttle preserves the exact return path, with no sideways snap.
        for i in 0..self.runners.len() {
            let r = &self.runners[i];
            if r.step + 1 != FORK || approach::route(r.slot).is_some() {
                continue;
            }
            let Some(f) = actors.iter().find(|f| f.id == r.id) else {
                continue;
            };
            if f.pos.y < -187. {
                continue;
            }
            let route = self.crossing(r, f.pos);
            self.routes.dispatched[r.lane] += 1;
            self.runners[i].slot = approach::routed_slot(r.slot, route);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_fork() -> (Defense, Vec<MiniFrog>) {
        let mut d = Defense::new();
        d.wave = 6;
        d.begin();
        let mut actors = Vec::new();
        let mut next = 1;
        d.spawn(0., &mut actors, &mut next);
        let r = &mut d.runners[0];
        r.step = FORK - 1;
        actors[0].pos = approach::path(r.lane, r.slot)[FORK] - Vec2::Y * 4.;
        d.routes.dispatched[r.lane] = 1;
        (d, actors)
    }

    #[test]
    fn book_fire_changes_the_actual_crossing_and_pushes_retrace_it() {
        let (mut d, actors) = at_fork();
        let start = actors[0].pos;
        assert_eq!(d.crossing(&d.runners[0], start), 0);
        d.towers.push(Tower::new(1, pt(-24., -96.), 0.));
        assert_eq!(d.crossing(&d.runners[0], start), 0, "out of view");
        d.towers[0].p = approach::front(0);
        d.choose_routes(&actors);
        let r = &d.runners[0];
        let slot = r.slot;
        assert_eq!(approach::route(slot), Some(1));
        let mut p = start;
        let mut step = r.step;
        approach::advance(&mut p, r.lane, slot, &mut step, 68.);
        assert!(p.x.abs() < 4. && !d.towers[0].affects(p), "{p:?}");
        approach::advance(&mut p, r.lane, slot, &mut step, -68.);
        assert!(start.distance(p) < 0.001 && step == r.step);
        d.towers.clear();
        d.choose_routes(&actors);
        assert_eq!(d.runners[0].slot, slot, "no turn after committing");
    }

    #[test]
    fn stalled_traffic_and_recent_losses_only_affect_their_flank() {
        let (mut d, actors) = at_fork();
        let at = actors[0].pos;
        for id in 21..=23 {
            d.runners.push(Runner {
                id,
                lane: 0,
                slot: approach::routed_slot(0, 0),
                step: FORK + 1,
                delay: 1.,
                ..Default::default()
            });
        }
        assert_eq!(d.crossing(&d.runners[0], at), 2);
        d.retire_runners(&actors);
        assert_eq!(d.runners.len(), 1);
        assert_eq!(d.routes.current, [[3, 0, 0], [0; ROUTES]]);
        d.routes.next_wave();
        assert_eq!(d.crossing(&d.runners[0], at), 0, "vanguard");
        d.routes.dispatched = [1, 1];
        assert_eq!(d.crossing(&d.runners[0], at), 2);
        d.runners[0].lane = 1;
        assert_eq!(d.crossing(&d.runners[0], at), 0);
        d.runners[0].lane = 0;
        d.routes.next_wave();
        d.routes.dispatched = [1, 1];
        assert_eq!(d.crossing(&d.runners[0], at), 0, "stale report");
    }

    #[test]
    fn both_difficulties_rejoin_the_stairs_without_losing_any_runners() {
        for relaxed in [false, true] {
            let mut d = Defense::new();
            d.relaxed = relaxed;
            d.wave = 17;
            d.begin();
            let mut actors = Vec::new();
            let mut next = 1;
            let mut counts = [[0usize; ROUTES]; 2];
            for lane in 0..2 {
                d.towers.push(Tower::new(1, approach::front(lane), 0.));
            }
            // Test movement alone. Leave the towers visible but don't fire.
            for _ in 0..2400 {
                d.spawn(0.1, &mut actors, &mut next);
                d.march(0.1, &mut actors, pt(500., 500.), 0., 1.64);
                actors.retain(|f| {
                    if !hall::inside(f.pos) {
                        return true;
                    }
                    let r = d.runners.iter().find(|r| r.id == f.id).unwrap();
                    counts[r.lane][approach::route(r.slot).unwrap()] += 1;
                    false
                });
                if d.pending == 0 && actors.is_empty() {
                    break;
                }
            }
            for lane in counts {
                assert_eq!(lane.iter().sum::<usize>(), Defense::count_for(d.wave) / 2);
                assert!(lane[0] > 0 && lane[1] > 0, "{lane:?}");
                if relaxed {
                    assert!(lane[0] >= lane[1] + lane[2]);
                }
            }
            println!("relaxed={relaxed} plaza crossings {counts:?}");
        }
    }
}
