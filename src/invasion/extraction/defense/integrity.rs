//! Shared damage, salvage and repair rules for deployable defenses.
use super::*;
use works::COST;

impl Tower {
    pub(super) fn capacity(level: u8) -> f32 {
        100. + 40. * (f32::from(level) - 1.)
    }

    pub(super) fn integrity(&self) -> f32 {
        1. - self.wear / Self::capacity(self.level)
    }

    fn value(&self) -> u32 {
        COST[self.kind] * u32::from(self.level)
    }

    // Selling as-is and repairing then selling must return exactly the same sum.
    pub(super) fn repair_cost(&self) -> u32 {
        (self.value() as f32 * 0.6 * self.wear / Self::capacity(self.level)).ceil() as u32
    }

    pub(super) fn refund(&self) -> u32 {
        self.value() - self.repair_cost()
    }

    pub(super) fn draw_integrity(&self, scene: &mut Scene, pos: Vec2, player: Vec2) {
        if self.wear == 0. {
            return;
        }
        let top = self.solids().map(|s| s.top).fold(floor(pos), f32::max);
        let center = xyz(pos, top + 0.34);
        let right = xyz((player - pos).normalize_or(Vec2::Y).perp(), 0.);
        let mut bar = |a: Vec3, b: Vec3, color| {
            let up = Vec3::Y * 0.09;
            scene.quad([a, b, b + up, a + up], c(color), 32.);
        };
        let health = self.integrity();
        // The dark track and the fill share an edge, never a coplanar face.
        let left = center + right * 0.72;
        let end = center - right * 0.72;
        let join = left.lerp(end, health);
        bar(left, join, if health < 0.4 { 0xff604a } else { 0xffbf23 });
        bar(join, end, 0x213249);
    }
}

impl Defense {
    pub(in crate::invasion::extraction) fn damage_works(
        &mut self,
        center: Vec2,
        radius: f32,
        amount: f32,
    ) -> usize {
        let origin = xyz(
            center,
            self.field.support(center).unwrap_or_else(|| floor(center)),
        );
        self.damage_if(amount, |b| {
            xyz(b.p, floor(b.p) + b.lift).distance_squared(origin) <= radius * radius
        })
    }

    pub(in crate::invasion::extraction) fn reset_beam(&mut self) {
        for b in &mut self.towers {
            b.beam_hit = false;
        }
    }

    pub(in crate::invasion::extraction) fn damage_beam(
        &mut self,
        from: Vec3,
        to: Vec3,
        amount: f32,
    ) -> usize {
        // The caller clips to campus geometry. A beam can pierce several
        // machines, but an open gate and the air above a roof stay clear.
        // Store the per-sweep mark on the tower itself so destroying a layer
        // cannot shift a different one into an already-hit index.
        self.damage_if(amount, |b| {
            if b.beam_hit || b.ray_hit(from, to).is_none() {
                return false;
            }
            b.beam_hit = true;
            true
        })
    }

    pub(super) fn damage_if(&mut self, amount: f32, hit: impl Fn(&mut Tower) -> bool) -> usize {
        if !amount.is_finite() || amount <= 0. {
            return 0;
        }
        let damage = if self.relaxed { amount * 0.65 } else { amount };
        let before = self.towers.len();
        let mut hits = 0;
        self.towers.retain_mut(|b| {
            if !hit(b) {
                return true;
            }
            hits += 1;
            b.wear += damage;
            if b.wear < Tower::capacity(b.level) {
                return true;
            }
            self.sunk = self.sunk.saturating_add(u64::from(b.value()));
            false
        });
        if self.towers.len() != before {
            // Plan selections index the old vector. Never transfer one to the
            // next layer of a stack or keep a link to a demolished building.
            self.plan.clear_selection();
            if self.bonuses[3] > 0 {
                for i in 0..self.towers.len() {
                    if self.towers[i].linked {
                        self.towers[i].linked = self.linked(i);
                    }
                }
            }
        }
        hits
    }

    pub(in crate::invasion::extraction) fn repair_kit(&mut self, pos: Vec2) -> bool {
        if let Some(b) = self
            .towers
            .iter_mut()
            .filter(|b| b.wear > 0. && b.p.distance_squared(pos) <= 18. * 18.)
            .min_by(|a, b| a.integrity().total_cmp(&b.integrity()))
        {
            b.wear = 0.;
            true
        } else {
            false
        }
    }

    pub(super) fn repair_quote(&self) -> u64 {
        if let Some(i) = self.plan.selected {
            return u64::from(self.towers[i].repair_cost());
        }
        self.towers.iter().map(|b| u64::from(b.repair_cost())).sum()
    }

    pub(super) fn repair_works(&mut self) {
        let quote = self.repair_quote();
        if quote == 0 {
            return;
        }
        if quote > u64::from(self.cash) {
            self.plan.message("维修余额不足");
            return;
        }
        self.cash -= quote as u32;
        self.sunk = self.sunk.saturating_add(quote);
        if let Some(i) = self.plan.selected {
            self.towers[i].wear = 0.;
        } else {
            for b in &mut self.towers {
                b.wear = 0.;
            }
        }
        self.plan.message("工事维修完成");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plan::Action;

    #[test]
    fn demolition_clears_only_broken_layers_and_removes_their_links() {
        let mut d = Defense::new();
        let p = pt(0., -140.);
        d.cash = 2750;
        d.place(1, p, 0.);
        d.place(5, p, 0.);
        d.place(4, p + Vec2::X * 8., 0.);
        d.plan.selected = Some(1);
        d.command(Action::Upgrade);
        d.bonuses[3] = 1;
        d.launch();
        assert!(d.towers.iter().all(|t| t.linked));
        d.plan.selected = Some(2);
        assert_eq!(d.damage_works(p, 5., 55.), 2);
        assert_eq!(d.damage_works(p, 5., 55.), 2);
        assert_eq!(d.towers.len(), 2);
        assert_eq!(d.towers[0].kind, 5);
        assert_eq!(d.towers[0].wear, 110.);
        assert_eq!(d.towers[1].wear, 0.);
        assert!(d.towers.iter().all(|t| !t.linked));
        assert_eq!(d.plan.selected, None);
        assert_eq!(d.sunk, 1000);
        assert_eq!(d.net(0), -2750);
        d.towers[0].reset();
        assert_eq!(d.towers[0].wear, 110.);
    }

    #[test]
    fn beam_passes_through_gate_and_only_damages_intersected_solids_once() {
        let mut d = Defense::new();
        let p = pt(0., -140.);
        let y = floor(p) + 1.;
        d.towers.push(Tower::new(8, p, 0.));
        d.towers.push(Tower::new(1, p + Vec2::Y * 4., PI * 0.5));
        let from = xyz(p - Vec2::Y * 10., y);
        let to = xyz(p + Vec2::Y * 10., y);
        assert_eq!(d.damage_beam(from, xyz(p, y), 40.), 0);
        assert_eq!(d.damage_beam(from, to, 40.), 1);
        assert_eq!(d.damage_beam(from, to, 40.), 0);
        assert_eq!(d.towers[0].wear, 0.);
        assert_eq!(d.towers[1].wear, 40.);
        d.reset_beam();
        assert_eq!(d.damage_beam(from, to, 40.), 1);
        assert_eq!(d.towers[1].wear, 80.);
        d.reset_beam();
        let raised = Vec3::Y * 6.;
        assert_eq!(d.damage_beam(from + raised, to + raised, 40.), 0);
        d.relaxed = true;
        let side = Vec3::X * 2.42;
        assert_eq!(d.damage_beam(from + side, to + side, 40.), 1);
        assert_eq!(d.towers[0].wear, 26.);
    }

    #[test]
    fn repairs_use_exact_quotes_are_atomic_and_do_not_create_money() {
        let mut d = Defense::new();
        let p = pt(0., -140.);
        d.cash = 2500;
        d.place(1, p, 0.);
        d.place(1, p, 0.);
        d.damage_works(p, 1., 50.);
        assert_eq!(d.repair_quote(), 600);
        d.command(Action::Repair);
        assert_eq!((d.cash, d.repair_quote()), (500, 600));
        d.plan.selected = Some(0);
        assert_eq!(d.repair_quote(), 300);
        d.command(Action::Repair);
        d.command(Action::Repair);
        assert_eq!((d.cash, d.repair_quote()), (200, 0));
        d.command(Action::Sell);
        assert_eq!(d.cash, 1200);
        d.plan.selected = Some(0);
        d.command(Action::Sell);
        assert_eq!(d.cash, 1900);
        assert_eq!(d.net(0), -600);
    }

    #[test]
    fn upgrading_a_damaged_tower_gives_extra_health_but_no_free_repair() {
        let mut d = Defense::new();
        d.cash = 2000;
        let p = pt(0., -140.);
        d.place(1, p, 0.);
        d.damage_works(p, 1., 60.);
        d.plan.selected = Some(0);
        let before = d.repair_quote();
        d.command(Action::Upgrade);
        assert_eq!(d.towers[0].wear, 60.);
        assert!(d.repair_quote() >= before);
        d.damage_works(p, 1., 50.);
        assert_eq!(d.towers[0].wear, 110.);
        d.command(Action::Sell);
        assert_eq!(d.net(0), i64::from(d.cash) - 2000);
    }

    #[test]
    fn kit_repairs_lowest_nearby_fraction_without_crediting_cash() {
        let mut d = Defense::new();
        let p = pt(0., -140.);
        d.towers.push(Tower::new(1, p, 0.));
        d.towers.push(Tower::new(1, p, 0.));
        d.towers.push(Tower::new(1, p + Vec2::X * 30., 0.));
        d.towers[0].level = 3;
        d.towers[0].wear = 80.;
        d.towers[1].wear = 60.;
        d.towers[2].wear = 95.;
        assert!(d.repair_kit(p));
        assert!(!d.repair_kit(p + Vec2::X * 60.));
        assert_eq!(d.cash, 0);
        assert_eq!(d.towers[0].wear, 80.);
        assert_eq!(d.towers[1].wear, 0.);
        assert_eq!(d.towers[2].wear, 95.);
    }

    #[test]
    fn repair_button_remains_clear_of_other_controls_before_and_after_counterattack_unlock() {
        let mut d = Defense::new();
        let layout = crate::overlay::Layout {
            w: 1160.,
            h: 664.,
            k: 1.,
        };
        d.towers.push(Tower::new(1, Vec2::ZERO, 0.));
        d.towers[0].wear = 50.;
        for cleared in [1, 20] {
            d.cleared = cleared;
            for touch in [false, true] {
                let buttons = d.buttons(layout, touch);
                let repair = buttons
                    .iter()
                    .find(|(_, a)| *a == Action::Repair)
                    .unwrap()
                    .0;
                assert!(
                    buttons
                        .iter()
                        .all(|(r, a)| *a == Action::Repair || !repair.overlaps(r))
                );
                let margin =
                    Rect::new(repair.x - 6., repair.y - 6., repair.w + 12., repair.h + 12.);
                assert!(
                    buttons
                        .iter()
                        .all(|(r, a)| *a == Action::Repair || !margin.overlaps(r))
                );
            }
        }
    }
}
