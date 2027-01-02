//! Sortie-local, axis-aligned obstacles. Save editable state, never a second
//! copy of the collision geometry. Older checkpoints have just the seven bins.
use super::*;
use crate::traversal::Solid;

mod draw;
#[cfg(test)]
mod tests;

// Keep descending steps below the grounded follow threshold (0.21 m).
const RISE: f32 = 0.20;
const RUN: f32 = 0.40;
const STAIRS: f32 = 1.3;
const DECK: Vec2 = Vec2::new(3.4, 2.9);
const TIMBER: f32 = 88.;
const PANELS: [(Vec2, f32); 4] = [
    (Vec2::new(3.1, 1.60), 1.15),
    (Vec2::new(2.8, 1.70), 1.55),
    (Vec2::new(3.2, 1.45), 2.15),
    (Vec2::new(2.6, 1.50), 0.90),
];

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::invasion::extraction) struct Field {
    variant: u8,
    panels: [Option<[f32; 2]>; PANELS.len()],
    // Old runs keep their original four panels; never materialise new
    // obstacles on top of buildings already saved along the flanks.
    #[serde(default)]
    wings: Option<[Option<[f32; 2]>; PANELS.len()]>,
    wood: [f32; 3],
    pub(in crate::invasion::extraction) revision: u32,
}

fn block(p: Vec2, radius: Vec2, top: f32) -> Solid {
    Solid {
        p,
        radius,
        axis: Vec2::X,
        base: 0.,
        top,
    }
}

// The stairs ascend towards the library. Every riser is lower than a
// walkable step, with a solid skirt down to grade (no false passage).
#[derive(Clone, Copy)]
struct Stand {
    p: Vec2,
    count: usize,
}

impl Stand {
    fn deck(self) -> Solid {
        block(self.p, DECK, self.count as f32 * RISE)
    }

    fn flight(self) -> Solid {
        let depth = self.count as f32 * RUN;
        block(
            self.p - Vec2::Y * (DECK.y + depth * 0.5),
            pt(STAIRS, depth * 0.5),
            self.deck().top,
        )
    }

    fn steps(self) -> impl Iterator<Item = Solid> {
        (0..self.count).map(move |i| {
            let from_deck = (self.count - i) as f32 - 0.5;
            block(
                self.p - Vec2::Y * (DECK.y + from_deck * RUN),
                pt(STAIRS, RUN * 0.5),
                (i + 1) as f32 * RISE,
            )
        })
    }
}

impl Field {
    pub(in crate::invasion::extraction) fn layout(id: u8) -> Self {
        let variant = id % 3 + 1;
        let panels = match variant {
            1 => [[14., -124.5], [-4., -155.], [-14., -108.5], [29., -95.]],
            2 => [[-12., -126.5], [13., -99.3], [-13., -155.], [8., -153.]],
            _ => [[-11.8, -129.], [-7., -152.5], [13., -94.5], [-29., -119.]],
        };
        let wings = match variant {
            1 => [[-29.5, -142.], [30., -138.], [-30., -103.], [29., -107.]],
            2 => [[-30., -139.], [29., -143.], [-29., -110.], [30., -98.]],
            _ => [[-29., -144.], [29.5, -139.], [-30., -99.], [30., -105.]],
        };
        Self {
            wings: Some(wings.map(Some)),
            variant,
            panels: panels.map(Some),
            wood: [TIMBER; 3],
            revision: variant.into(),
        }
    }

    fn stands(&self) -> impl Iterator<Item = Stand> {
        let sites: &[(f32, f32, usize)] = match self.variant {
            1 => &[(-15.2, -125.85, 20), (15.5, -96.5, 28), (8.8, -157., 21)],
            2 => &[(15.2, -125.85, 20), (-5.4, -88., 21)],
            3 => &[(-15.3, -107.3, 20), (14.8, -125.55, 20), (9.5, -154., 23)],
            _ => &[],
        };
        sites
            .iter()
            .map(|&(x, z, count)| Stand { p: pt(x, z), count })
    }

    fn fences(&self) -> impl Iterator<Item = (usize, Solid)> + '_ {
        [pt(-5., -132.5), pt(8.8, -108.5), pt(29.8, -116.5)]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| self.wood[*i] > 0.)
            .map(|(i, p)| (i, block(p, pt(2.25, 0.17), 1.68)))
    }

    fn edges(&self) -> impl Iterator<Item = Solid> {
        // Just inside the benches beneath the paired lamp heads on each side.
        [-36.25, 36.25]
            .into_iter()
            .take(if self.variant == 0 { 0 } else { 2 })
            .map(|x| block(pt(x, -126.), pt(0.19, 45.), 3.4))
    }

    fn deployed(&self) -> impl Iterator<Item = (usize, Solid)> + '_ {
        self.panels().filter_map(|(i, p)| {
            Some((i, block(p?, self.panel_half(i), PANELS[i % PANELS.len()].1)))
        })
    }

    fn fixed(&self) -> impl Iterator<Item = Solid> + '_ {
        barricades()
            .into_iter()
            .chain(self.edges())
            .chain(self.fences().map(|(_, s)| s))
    }

    pub(in crate::invasion::extraction) fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        self.fixed().chain(self.deployed().map(|(_, s)| s)).chain(
            self.stands()
                .flat_map(|t| std::iter::once(t.deck()).chain(t.steps())),
        )
    }

    pub(in crate::invasion::extraction) fn ray_hit(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        if a.y.min(b.y) > 28. * RISE || a.y.max(b.y) < 0. {
            return None;
        }
        hall::first_box_hit(
            a,
            b,
            self.solids()
                .map(|s| (xyz(s.p - s.radius, s.base), xyz(s.p + s.radius, s.top))),
        )
    }

    // Treat a flight as one footprint when planning ground routes. The low
    // first riser still belongs to its stair, not a notch in the route.
    pub(in crate::invasion::extraction) fn footprints(&self) -> impl Iterator<Item = Solid> + '_ {
        self.fixed()
            .chain(self.deployed().map(|(_, s)| s))
            .chain(self.stands().flat_map(|t| [t.deck(), t.flight()]))
    }

    pub(in crate::invasion::extraction) fn snipers(&self) -> Vec<Vec3> {
        self.stands()
            .map(|t| {
                // Watch the center from the inward corner. The towers near
                // the drop face south, so their own deck cannot mask the shot.
                let side = t.p.x.signum();
                let end = if t.p.y < -150. { -1. } else { 1. };
                xyz(
                    t.p - (DECK - Vec2::splat(0.5)) * pt(side, end),
                    t.deck().top,
                )
            })
            .collect()
    }

    pub(in crate::invasion::extraction) fn support(&self, p: Vec2) -> Option<f32> {
        if self.variant == 0 {
            return None;
        }
        self.stands()
            .map(Stand::deck)
            .chain(self.deployed().map(|(_, s)| s))
            .chain(barricades())
            .find(|s| s.gap(p) <= 0.)
            .map(|s| s.top)
    }

    pub(in crate::invasion::extraction) fn panels(
        &self,
    ) -> impl Iterator<Item = (usize, Option<Vec2>)> + '_ {
        self.panels
            .iter()
            .take(if self.variant == 0 { 0 } else { PANELS.len() })
            .chain(self.wings.iter().flatten())
            .enumerate()
            .map(|(i, p)| (i, p.map(Vec2::from_array)))
    }

    pub(in crate::invasion::extraction) fn panel_half(&self, id: usize) -> Vec2 {
        PANELS[id % PANELS.len()].0
    }

    fn fits(&self, id: usize, p: Vec2) -> bool {
        let r = self.panel_half(id);
        let x = p.x.abs();
        // Keep both ends, one uninterrupted through lane on each flank,
        // the three landing points and the two sets of quick builds clear.
        if !p.is_finite()
            || x + r.x > 34.
            || p.y - r.y < -169.
            || p.y + r.y > -83.
            || ((x - 33.).abs() < r.x + 1.35 && (p.y + 152.).abs() < r.y + 1.35)
            || (x - 23.).abs() < r.x + 1.8
            || ((x - 24.).abs() < r.x + 7. && (p.y + 130.).abs() < r.y + 2.)
        {
            return false;
        }
        let clear = |s: Solid| ((s.p - p).abs() - r - s.radius).max_element() >= 1.35;
        self.fixed().all(clear)
            && self.stands().all(|s| clear(s.deck()) && clear(s.flight()))
            && self.deployed().all(|(index, s)| index == id || clear(s))
    }

    pub(in crate::invasion::extraction) fn valid(&self) -> bool {
        if self.variant == 0 {
            return self.revision == 0
                && self.wings.is_none()
                && self.panels == [None; PANELS.len()]
                && self.wood == [0.; 3];
        }
        self.variant <= 3
            && self.revision != 0
            && self.wood.iter().all(|hp| (0.0..=TIMBER).contains(hp))
            && self
                .panels()
                .all(|(i, p)| p.is_none_or(|p| self.fits(i, p)))
    }

    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1).max(1);
    }

    pub(in crate::invasion::extraction) fn move_panel(
        &mut self,
        id: usize,
        p: Option<Vec2>,
    ) -> bool {
        if self.variant == 0 || id >= self.panels().count() || p.is_some_and(|p| !self.fits(id, p))
        {
            return false;
        }
        let value = p.map(|p| p.to_array());
        let slot = if id < PANELS.len() {
            &mut self.panels[id]
        } else {
            &mut self.wings.as_mut().unwrap()[id - PANELS.len()]
        };
        if *slot != value {
            *slot = value;
            self.changed();
        }
        true
    }

    pub(in crate::invasion::extraction) fn strike(&mut self, at: Vec3, damage: f32) -> bool {
        if !damage.is_finite() || damage <= 0. {
            return false;
        }
        let hit = self
            .fences()
            .find(|(_, s)| (-0.02..=s.top + 0.02).contains(&at.y) && s.gap(at.xz()) <= 0.02);
        let Some((i, _)) = hit else {
            return false;
        };
        self.wood[i] = (self.wood[i] - damage).max(0.);
        if self.wood[i] == 0. {
            self.changed();
        }
        true
    }
}
