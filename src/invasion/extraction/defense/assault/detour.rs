//! Temporary diversions on the open square. A fighter leaves its own route
//! only along a clear segment and rejoins the same point on the way back.
use super::*;

#[derive(Default)]
pub(in crate::invasion::extraction::defense) struct Detour {
    trip: Option<Trip>,
    speaker: Option<(Vec2, f32)>,
    rest: f32,
    alert: f32,
}
struct Trip {
    start: Vec2,
    return_via: Vec<Vec2>,
    end: Vec2,
    left: f32,
    lure: bool,
}

impl Detour {
    pub(in crate::invasion::extraction::defense) fn off_route(&self) -> bool {
        self.trip.is_some()
    }

    pub(in crate::invasion::extraction::defense) fn landing(&mut self, from: Vec2) {
        self.speaker = None;
        let trip = self.trip.get_or_insert(Trip {
            start: from,
            return_via: Vec::new(),
            end: from,
            left: 0.,
            lure: false,
        });
        // Retrace the impact segment before the diversion. A direct line
        // from the landing to the lane could clip the corner of a wall.
        let next = trip.return_via.last().copied().unwrap_or(trip.start);
        if from.distance_squared(next) > 0.000001 {
            trip.return_via.push(from);
        }
        trip.left = 0.;
    }

    pub(in crate::invasion::extraction::defense) fn alert(&mut self) {
        self.alert = 3.;
    }

    pub(in crate::invasion::extraction::defense) fn reset(&mut self, p: &mut Vec2) {
        if let Some(trip) = self.trip.take() {
            *p = trip.start;
        }
        self.speaker = None;
        self.rest = 4.;
    }

    pub(super) fn tick(&mut self, dt: f32) {
        self.alert = (self.alert - dt).max(0.);
        self.rest = (self.rest - dt).max(0.);
        if let Some(t) = &mut self.trip {
            t.left = (t.left - dt).max(0.);
        }
    }

    pub(super) fn ready(&self) -> bool {
        self.trip.is_none() && self.rest <= 0.
    }

    pub(super) fn lured(&self) -> bool {
        self.trip.as_ref().is_some_and(|t| t.lure && t.left > 0.)
    }

    pub(super) fn hunting(&self) -> bool {
        self.trip.as_ref().is_some_and(|t| !t.lure)
    }

    pub(super) fn travel(&mut self, f: &mut MiniFrog, distance: f32, dt: f32) -> bool {
        let Some(t) = &mut self.trip else {
            return false;
        };
        if distance < 0. {
            t.left = 0.;
        }
        let target = if t.left > 0. {
            t.end
        } else {
            t.return_via.last().copied().unwrap_or(t.start)
        };
        let delta = target - f.pos;
        let step = delta.clamp_length_max(distance.abs());
        f.pos += step;
        turn(f, step, dt);
        f.hop_phase += dt * 8.;
        f.y = f.hop_phase.sin().abs() * step.length().min(0.34);
        if t.left == 0. && delta.length_squared() <= distance * distance {
            f.pos = target;
            if t.return_via.pop().is_none() {
                self.reset(&mut f.pos);
            }
        }
        true
    }
}

impl Runner {
    pub(in crate::invasion::extraction::defense) fn attract(
        &mut self,
        from: Vec2,
        to: Vec2,
        level: u8,
    ) -> bool {
        if !self.detour.ready()
            || self.crew.busy()
            || self.hold_factor() <= 0.
            || self.troop == Troop::Boss
        {
            return false;
        }
        let duration = (1.35 + 0.38 * level as f32) * self.hold_factor();
        // Simultaneous pulses choose the nearest audible source.
        if self
            .detour
            .speaker
            .is_none_or(|(p, _)| p.distance_squared(from) > to.distance_squared(from))
        {
            self.detour.speaker = Some((to, duration));
        }
        true
    }

    pub(super) fn divert(
        &mut self,
        f: &MiniFrog,
        player: Option<Vec2>,
        grid: Option<&mini_walls::Grid>,
        field: &field::Field,
        towers: &[Tower],
    ) -> bool {
        let speaker = self.detour.speaker.take();
        if self.crew.busy() || self.recoil > 0. || self.delay > 0. || self.resolve < 0. {
            return false;
        }
        let (goal, left, lure) = if let Some((to, duration)) = speaker {
            (to, duration, true)
        } else {
            let Some(p) = player else {
                return false;
            };
            if !(-180. ..-80.).contains(&f.pos.y)
                || self.windup > 0.
                || self.recover > 0.
                || self.ranged
                || !matches!(self.crew, crew::Crew::None | crew::Crew::Landed)
            {
                return false;
            }
            let provoked = self.detour.alert > 0.;
            let range = match self.troop {
                Troop::Scout => {
                    if provoked {
                        11.
                    } else {
                        8.
                    }
                }
                Troop::Regular => {
                    if provoked {
                        7.
                    } else {
                        4.5
                    }
                }
                Troop::Medic if provoked => 3.5,
                _ => return false,
            };
            let dist = p.distance_squared(f.pos);
            if dist > range * range || dist <= 1.85 * 1.85 {
                return false;
            }
            (p, 1.9, false)
        };

        // Keep navigation inside the two stairwells and the narrow library
        // doors intact. On those levels a broadcast still distracts in place.
        let plaza = |p: Vec2| p.x.abs() < 35.5 && (-180. ..-80.).contains(&p.y);
        let end = goal + (f.pos - goal).normalize_or_zero() * if lure { 2.25 } else { 1.3 };
        let clear = plaza(f.pos)
            && plaza(end)
            && (!lure || goal.distance_squared(f.pos) > 2.25 * 2.25)
            && grid.is_none_or(|g| g.line(f.pos, end, mini_walls::radius(f.elite)))
            && open(field, towers, f.pos, end, mini_walls::radius(f.elite));
        if !clear {
            if lure {
                self.tower_control(0., 0.85);
                self.detour.rest = 4.;
            } else {
                self.detour.rest = 0.25;
            }
            return false;
        }
        self.detour.trip = Some(Trip {
            start: f.pos,
            return_via: Vec::new(),
            end,
            left,
            lure,
        });
        !lure
    }
}

// Overlap the swept segment with each expanded, oriented box. No sampling
// through thin fences or taking a straight shortcut across a bike rack.
fn open(field: &field::Field, towers: &[Tower], from: Vec2, to: Vec2, radius: f32) -> bool {
    let clear = |mut s: crate::traversal::Solid| {
        if s.top <= 0.28 || s.base > 2.4 {
            return true;
        }
        s.radius += Vec2::splat(radius);
        s.top = s.top.max(1.);
        s.base = 0.;
        !s.between(from, to, 0.)
    };
    field.footprints().all(clear)
        && towers
            .iter()
            .filter(|b| b.p.distance_squared(from) < (b.contact_radius() + 19.).powi(2))
            .flat_map(Tower::solids)
            .all(clear)
}

#[test]
fn impacts_during_a_diversion_retrace_the_clear_segments_in_reverse() {
    let mut d = Defense::new();
    d.begin();
    let mut actors = Vec::new();
    let mut next = 1;
    d.spawn(0., &mut actors, &mut next);
    let f = &mut actors[0];
    let detour = &mut d.runners[0].detour;
    let lane = pt(10., -145.);
    let corner = lane + Vec2::X * 3.;
    let second = corner + Vec2::Y * 3.;
    detour.landing(lane);
    detour.landing(corner);
    detour.landing(second);
    detour.landing(second);
    f.pos = second + Vec2::X * 2.;
    for target in [second, corner, lane] {
        assert!(detour.travel(f, 3., 0.03));
        assert_eq!(f.pos, target);
    }
    assert!(!detour.off_route());
}
