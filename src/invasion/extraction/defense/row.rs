//! Price and build a continuous bike barricade from the open parts of a line.
//! Only individual racks persist, so upgrades, damage, moving and resale still work.
use super::*;

pub(super) const BIKE: usize = 5;
pub(super) const HALF: f32 = 1.76; // crossbar reaches both ends of the rack
const EDGE: f32 = 36.06;
const JOIN: f32 = 0.10;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Full,
    Segment,
    Single,
}

#[derive(Default)]
pub(super) struct Row {
    pub mode: Mode,
    pub start: Option<Vec2>,
    pub end: Option<Vec2>,
    pub quote: Option<Quote>,
}

pub(super) struct Quote {
    pub a: Vec2,
    pub b: Vec2,
    pub yaw: f32,
    pub sites: Vec<Vec2>,
    pub error: Option<&'static str>,
}

impl Quote {
    pub(super) fn price(&self) -> u32 {
        self.sites.len() as u32 * works::COST[BIKE]
    }
}

impl plan::Plan {
    pub(super) fn bike_menu(&self) -> bool {
        self.armed && self.kind == BIKE && !self.editing_cover && self.selected.is_none()
    }
    pub(super) fn drawing_row(&self) -> bool {
        self.bike_menu() && self.row.mode != Mode::Single
    }
}

fn inside(p: Vec2) -> bool {
    p.x.abs() <= EDGE + 0.001 && (-169. ..=-83.).contains(&p.y)
}

// Clip a finite line against the two local slab axes, including rotated racks.
fn interval(
    a: Vec2,
    along: Vec2,
    length: f32,
    center: Vec2,
    axis: Vec2,
    half: Vec2,
) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (0_f32, length);
    for (dir, r) in [(axis, half.x), (axis.perp(), half.y)] {
        let p = (center - a).dot(dir);
        let v = along.dot(dir);
        if v.abs() < 1e-5 {
            if p.abs() > r + 0.001 {
                return None;
            }
        } else {
            let (u, w) = ((p - r) / v, (p + r) / v);
            lo = lo.max(u.min(w));
            hi = hi.min(u.max(w));
            if hi <= lo {
                return None;
            }
        }
    }
    Some((lo, hi))
}

impl Defense {
    fn row_quote(&self, a: Vec2, b: Vec2, grid: Option<&mini_walls::Grid>, player: Vec2) -> Quote {
        let length = a.distance(b);
        let along = (b - a).normalize_or_zero();
        let yaw = (-along.y).atan2(along.x);
        let mut q = Quote {
            a,
            b,
            yaw,
            sites: vec![],
            error: None,
        };
        if !inside(a) || !inside(b) || length < 1. {
            q.error = Some("请在广场内选择位置");
            return q;
        }
        if !grid.is_some_and(|g| g.sight(a, b)) {
            q.error = Some("道路设施阻挡，请调整位置");
            return q;
        }
        let mut spans: Vec<_> = self
            .field
            .footprints()
            .filter_map(|s| interval(a, along, length, s.p, s.axis, s.radius))
            .collect();
        // Count only a real ground-level barrier. A launcher on a deck,
        // painted floor, or open gate must not create a hole in the row.
        for t in self
            .towers
            .iter()
            .filter(|t| t.kind == BIKE && t.lift == 0.)
        {
            if let Some(span) = interval(
                a,
                along,
                length,
                t.p,
                Vec2::from_angle(-t.yaw),
                pt(HALF, 0.09),
            ) {
                spans.push(span);
            }
        }
        spans.sort_unstable_by(|l, r| l.0.total_cmp(&r.0));
        let mut cursor = 0_f32;
        for (lo, hi) in spans.into_iter().chain([(length, length)]) {
            let gap = lo - cursor;
            if gap > 0.04 {
                let n = (gap / (2. * HALF - JOIN)).ceil() as usize;
                // Equal spacing leaves overlap at both ends, without a tiny
                // last segment or stacking every rack at the starting point.
                for j in 0..n {
                    let p = a + along * (cursor + (j as f32 + 0.5) * gap / n as f32);
                    let rack = Tower::new(BIKE, p, yaw);
                    let feet = floor(player) + self.lift_at(player);
                    if rack
                        .solids()
                        .any(|s| s.overlaps(player, 0.35, feet, feet + 1.8))
                    {
                        q.error = Some("请避开守卫");
                    }
                    q.sites.push(p);
                }
            }
            cursor = cursor.max(hi);
        }
        if q.sites.is_empty() {
            q.error = Some("此处已封好");
        } else if q.price() > self.cash {
            q.error = Some("余额不足");
        }
        q
    }

    pub(super) fn preview_row(
        &mut self,
        mut at: Vec2,
        grid: Option<&mini_walls::Grid>,
        player: Vec2,
        choose: bool,
    ) {
        let r = &mut self.plan.row;
        if (at.x.abs() - EDGE).abs() < 1.9 {
            at.x = at.x.signum() * EDGE;
        }
        let (a, b) = if r.mode == Mode::Full {
            // A damaged row should be easy to repair at map scale without
            // accidentally paying for a parallel row a pixel away.
            if let Some(b) = self
                .towers
                .iter()
                .filter(|b| {
                    b.kind == BIKE
                        && b.lift == 0.
                        && b.yaw.sin().abs() < 0.001
                        && (at.y - b.p.y).abs() <= 0.7
                })
                .min_by(|a, b| (at.y - a.p.y).abs().total_cmp(&(at.y - b.p.y).abs()))
            {
                at.y = b.p.y;
            }
            (pt(-EDGE, at.y), pt(EDGE, at.y))
        } else if let Some(a) = r.start {
            (a, at)
        } else {
            if choose {
                if inside(at) {
                    r.start = Some(at);
                } else {
                    self.plan.message("请在广场内选择起点");
                }
            }
            return;
        };
        if choose {
            r.end = Some(at);
        }
        if choose || r.end.is_none() {
            self.plan.row.quote = Some(self.row_quote(a, b, grid, player));
        }
    }

    pub(super) fn build_row(&mut self, grid: Option<&mini_walls::Grid>, player: Vec2) {
        if !self.plan.drawing_row() || self.plan.row.end.is_none() {
            return;
        }
        let Some(last) = &self.plan.row.quote else {
            return;
        };
        let q = self.row_quote(last.a, last.b, grid, player);
        if let Some(msg) = q.error {
            self.plan.row.end = None;
            self.plan.row.quote = Some(q);
            self.plan.message(msg);
            return;
        }
        // Commit the validated quote as a unit. Never leave a partial row.
        self.cash -= q.price();
        self.towers
            .extend(q.sites.into_iter().map(|p| Tower::new(BIKE, p, q.yaw)));
        self.plan.clear_selection();
        self.plan.message("单车防线已部署");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plan::Action;

    fn setup(layout: u8) -> Defense {
        let mut d = Defense::new();
        d.field = field::Field::layout(layout);
        d.cash = 50000;
        d.command(Action::Kind(BIKE));
        d
    }
    fn sealed(d: &Defense, a: Vec2, b: Vec2) {
        let fixtures: Vec<_> = d
            .field
            .footprints()
            .chain(d.towers.iter().flat_map(Tower::solids))
            .collect();
        for i in 0..=1500 {
            let p = a.lerp(b, i as f32 / 1500.);
            assert!(fixtures.iter().any(|s| s.gap(p) < 0.025), "hole {p:?}");
        }
    }
    #[test]
    fn full_rows_join_both_edges_and_cover_without_double_charging() {
        let grid = mini_walls::Grid::bake(&campus::world(), true);
        let player = approach::hub();
        for layout in 0..3 {
            let field = field::Field::layout(layout);
            assert!(field.valid());
            assert_eq!(field.panels().count(), 8);
            for side in [-1., 1.] {
                assert!(
                    field
                        .panels()
                        .filter(|(_, p)| p.is_some_and(|v| v.x * side > 26.))
                        .count()
                        >= 2
                );
            }
            for z in [-159., -145., -141., -130., -125., -116., -109., -90.] {
                let mut d = setup(layout);
                let at = pt(0., z);
                d.preview_row(at, Some(&grid), player, true);
                let q = d.plan.row.quote.as_ref().unwrap();
                assert_eq!(q.error, None, "layout {layout} z {z}");
                let price = q.price();
                assert_eq!(d.cash, 50000);
                assert!(d.towers.is_empty());
                d.build_row(Some(&grid), player);
                assert_eq!(d.cash, 50000 - price);
                assert_eq!(price, d.towers.len() as u32 * 500);
                sealed(&d, pt(-EDGE, z), pt(EDGE, z));
                let a = pt(-EDGE, z);
                let b = pt(EDGE, z);
                assert_eq!(d.row_quote(a, b, Some(&grid), player).price(), 0);
                d.towers.remove(0);
                assert_eq!(d.row_quote(a, b, Some(&grid), player).price(), 500);
                d.command(Action::Kind(BIKE));
                d.preview_row(at + Vec2::Y * 0.5, Some(&grid), player, true);
                assert_eq!(d.plan.row.quote.as_ref().unwrap().price(), 500);
                d.build_row(Some(&grid), player);
                sealed(&d, a, b);
            }
        }
    }
    #[test]
    fn segment_rolls_back_on_blocked_player_or_insufficient_cash() {
        let grid = mini_walls::Grid::from_walls(&[]);
        let mut d = setup(1);
        let player = approach::hub();
        d.command(Action::BikeMode(Mode::Segment));
        let (a, b) = (pt(-33., -145.), pt(34., -112.));
        d.preview_row(a, Some(&grid), player, true);
        assert!(d.plan.row.quote.is_none());
        d.preview_row(b, Some(&grid), player, true);
        let q = d.plan.row.quote.as_ref().unwrap();
        let stand = q.sites[1];
        let cost = q.price();
        d.cash = cost - 1;
        d.build_row(Some(&grid), player);
        assert_eq!(d.cash, cost - 1);
        assert!(d.towers.is_empty());
        d.cash = cost;
        d.preview_row(b, Some(&grid), player, true);
        d.build_row(Some(&grid), stand);
        assert_eq!(d.cash, cost);
        assert!(d.towers.is_empty());
        d.preview_row(b, Some(&grid), player, true);
        d.build_row(Some(&grid), player);
        assert_eq!(d.cash, 0);
        sealed(&d, a, b);
        assert!(d.plan.row.quote.is_none());
    }
    #[test]
    fn full_wall_forces_real_climb_instead_of_a_free_lane() {
        let grid = mini_walls::Grid::from_walls(&[]);
        for layout in 0..3 {
            let mut d = setup(layout);
            let far = Vec2::splat(500.);
            let z = -141.;
            d.preview_row(pt(0., z), Some(&grid), far, true);
            d.build_row(Some(&grid), far);
            d.begin();
            let mut group = vec![];
            d.spawn(0., &mut group, &mut 1);
            let mut climbed = false;
            for _ in 0..750 {
                let old = group[0].pos;
                d.march(0.05, &mut group, far, 0., 1.64);
                let f = &group[0];
                if (f.pos.y - z).abs() < 1. {
                    climbed |= f.pos.distance(old) < 0.19 && f.y > 0.65;
                }
                if f.pos.y > z + 3. {
                    break;
                }
            }
            assert!(climbed && group[0].pos.y > z + 3., "layout {layout}");
        }
    }
}
