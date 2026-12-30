//! An overhead view of the actual scene. Near clipping removes roofs above
//! the playable deck. Projection and picking use the same floor sample.
use super::works::*;
use super::*;
use crate::overlay::Layout;
const FOV: f32 = 0.88;
const MAX_TOWERS: usize = 28;
const LIMITS: [u8; 9] = [3, 3, 3, 3, 6, 3, 255, 255, 2];

pub(in crate::invasion::extraction) struct Plan {
    pub(super) lift: f32,
    pub(super) returning: bool,
    pub(super) center: Vec2,
    pub(super) altitude: f32,
    pub(super) yaw: f32,
    pub(super) turn: f32,
    pub(super) choices: Option<[usize; 3]>,
    pub(super) kind: usize,
    pub(super) selected: Option<usize>,
    pub(super) ghost: Option<(Vec2, bool)>,
    pub(super) notice: &'static str,
    pub(super) timer: f32,
    pub(super) confirm: bool,
    last: Vec2,
    dragging: bool,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            lift: 0.,
            returning: false,
            center: pt(0., -115.),
            altitude: 153.,
            yaw: 0.,
            turn: PI,
            choices: None,
            kind: 0,
            selected: None,
            ghost: None,
            notice: "",
            timer: 0.,
            confirm: false,
            last: Vec2::ZERO,
            dragging: false,
        }
    }
}
impl Plan {
    pub(super) fn message(&mut self, msg: &'static str) {
        self.notice = msg;
        self.timer = 1.8;
    }
    pub(super) fn new_break(&mut self, wave: u32, kills: u32, bonuses: [u8; 9], hp: f32) {
        self.lift = 0.;
        self.returning = false;
        self.confirm = false;
        self.selected = None;
        self.ghost = None;
        self.timer = 0.;
        self.dragging = false;
        let mut pool: Vec<_> = (0..9)
            .filter(|&i| bonuses[i] < LIMITS[i] && (i != 7 || hp < 100.))
            .collect();
        // At high waves all stackable bonuses may already be capped.
        if pool.len() < 3 {
            pool.extend([9, 10]);
        }
        let mut seed =
            wave.wrapping_mul(2654435761) ^ kills.rotate_left(13) ^ macroquad::rand::rand();
        let mut cards = [6; 3];
        for card in &mut cards {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *card = pool.swap_remove(seed as usize % pool.len());
        }
        self.choices = Some(cards);
    }
    fn right(&self) -> Vec2 {
        pt(self.yaw.cos(), self.yaw.sin())
    }
    pub(super) fn project(&self, p: Vec2, l: Layout) -> Vec2 {
        let d = p - self.center;
        let right = self.right();
        pt(l.w, l.h) * 0.5
            + pt(d.dot(right), d.dot(right.perp())) * l.h
                / (2. * (FOV * 0.5).tan() * (self.altitude - floor(p)))
    }
    fn pick(&self, mouse: Vec2, l: Layout) -> Vec2 {
        let ndc = (mouse - pt(l.w, l.h) * 0.5) / l.h;
        let dir = (self.right() * ndc.x + self.right().perp() * ndc.y) * (2. * (FOV * 0.5).tan());
        let mut p = self.center + dir * self.altitude;
        for _ in 0..3 {
            p = self.center + dir * (self.altitude - floor(p));
        }
        // The surveyed library axis lies on a quarter metre, between half-metre cells.
        (p * 4.).round() * 0.25
    }
    pub(super) fn layout() -> Layout {
        let (w, h) = (screen_width(), screen_height());
        let k = (w / 1160.).min(h / 664.).max(0.01);
        Layout {
            w: w / k,
            h: h / k,
            k,
        }
    }
}

impl Raid {
    pub(crate) fn planning(&self) -> bool {
        self.sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .is_some_and(|d| d.break_time > 0.)
            && !self.finished()
    }
    pub(crate) fn build_camera(&self, mut cam: Camera3D) -> Camera3D {
        if !self.planning() {
            return cam;
        }
        let p = &self.sortie.as_ref().unwrap().defense.as_ref().unwrap().plan;
        let t = p.lift * p.lift * (3. - 2. * p.lift);
        let fwd = (cam.target - cam.position).normalize_or_zero();
        let side = fwd.cross(cam.up).normalize_or_zero();
        let basis = Quat::from_mat3(&Mat3::from_cols(side, side.cross(fwd), -fwd));
        let right = xyz(p.right(), 0.);
        let top = Quat::from_mat3(&Mat3::from_cols(right, Vec3::Y.cross(right), Vec3::Y));
        let rot = basis.slerp(top, t);
        cam.position = cam.position.lerp(xyz(p.center, p.altitude), t);
        cam.up = rot * Vec3::Y;
        cam.target = cam.position - rot * Vec3::Z * ((1. - t) + t * p.altitude);
        cam.fovy += (FOV - cam.fovy) * t;
        cam.z_near = cam.z_near.max((cam.position.y - 9.6) * t);
        cam.z_far = 2200.;
        cam
    }
    pub(crate) fn plan_input(&mut self, dt: f32) {
        let s = self.sortie.as_mut().unwrap();
        let d = s.defense.as_mut().unwrap();
        if d.plan.returning {
            d.plan.lift = (d.plan.lift - dt * 1.7).max(0.);
            if d.plan.lift == 0. {
                d.launch();
                s.notify("博学主楼来袭 · 守住图书馆");
            }
            return;
        }
        if d.plan.lift < 1. {
            d.plan.lift = (d.plan.lift + dt * 1.42).min(1.);
            return;
        }
        let l = Plan::layout();
        let mouse = Vec2::from(mouse_position()) / l.k;
        let click = is_mouse_button_pressed(MouseButton::Left);
        d.plan.timer = (d.plan.timer - dt).max(0.);
        d.plan.ghost = None;
        let grid_for = |at| {
            s.hall
                .as_ref()
                .filter(|_| hall::inside(at))
                .map(|h| &h.grid)
                .or(self.mini_walls.as_ref())
        };
        let action = d
            .buttons(l, crate::controls::touch_screen())
            .into_iter()
            .find(|(r, _)| r.contains(mouse))
            .map(|(_, a)| a);
        if let Some(a) = action
            && click
        {
            if a == Action::Rotate {
                d.rotate(grid_for, self.player);
            } else if let Action::Quick(slot) = a {
                d.quick_at(slot, self.player);
            } else if d.command(a) {
                self.finish_defense(true);
            }
            return;
        }
        if d.plan.choices.is_some() {
            for (i, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3]
                .iter()
                .enumerate()
            {
                if is_key_pressed(*key) {
                    d.pick(i);
                }
            }
            return;
        }
        if is_key_pressed(KeyCode::Enter) {
            d.command(Action::Start);
            return;
        }
        for (i, key) in [KeyCode::Key4, KeyCode::Key5, KeyCode::Key6]
            .iter()
            .enumerate()
        {
            if is_key_pressed(*key) {
                d.quick_at(i, self.player);
                return;
            }
        }
        let p = &mut d.plan;
        let axis = |a, b| i32::from(is_key_down(a)) as f32 - i32::from(is_key_down(b)) as f32;
        let delta = pt(axis(KeyCode::D, KeyCode::A), axis(KeyCode::S, KeyCode::W));
        p.center += (p.right() * delta.x + p.right().perp() * delta.y) * dt * p.altitude * 0.64;
        p.center = p.center.clamp(pt(-85., -232.), pt(85., -12.));
        let wheel = mouse_wheel().1.clamp(-1., 1.);
        p.altitude = (p.altitude * (1. - wheel * 0.12)).clamp(36., 315.);
        if is_mouse_button_down(MouseButton::Right) {
            if p.dragging {
                p.yaw += (mouse.x - p.last.x) * 0.006;
            }
            p.dragging = true;
        } else {
            p.dragging = false;
        }
        p.last = mouse;
        if is_key_pressed(KeyCode::R) {
            d.rotate(grid_for, self.player);
            return;
        }
        if is_key_pressed(KeyCode::Delete) {
            d.command(Action::Sell);
            return;
        }
        if action.is_some() || d.hud_area(l, mouse) {
            return;
        }
        let at = d.plan.pick(mouse, l);
        let existing = d
            .towers
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let r = d.plan.project(b.p, l).distance(mouse);
                (r < 18.).then_some((i, r))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = existing {
            if click {
                d.plan.selected = Some(i);
                d.plan.kind = d.towers[i].kind;
                d.plan.confirm = false;
            }
            return;
        }
        if d.plan.selected.is_some() {
            if click {
                d.plan.selected = None;
            }
            return;
        }
        let grid = grid_for(at);
        let valid = d.validate(d.plan.kind, at, d.plan.turn, grid, self.player);
        d.plan.ghost = Some((at, valid.is_ok()));
        if click {
            if let Err(msg) = valid {
                d.plan.message(msg);
            } else {
                d.place(d.plan.kind, at, d.plan.turn);
                d.plan.ghost = None;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Card(usize),
    Kind(usize),
    Quick(usize),
    Start,
    Cash,
    Rotate,
    Sell,
    Upgrade,
    Focus(usize),
    Zoom(bool),
    Deselect,
}
// (facility, number of sites) for the keyboard and touch presets.
pub(super) const PRESETS: [(usize, usize); 3] = [(10, 2), (1, 2), (3, 1)];

impl Defense {
    fn rotate<'a>(
        &mut self,
        grid_for: impl Fn(Vec2) -> Option<&'a mini_walls::Grid>,
        player: Vec2,
    ) {
        if let Some(i) = self.plan.selected {
            let b = &self.towers[i];
            let yaw = (b.yaw + PI * 0.5) % TAU;
            match self.validate(b.kind, b.p, yaw, grid_for(b.p), player) {
                Ok(()) => self.towers[i].yaw = yaw,
                Err(msg) => self.plan.message(msg),
            }
        } else {
            self.plan.turn = (self.plan.turn + PI * 0.5) % TAU;
        }
    }
    fn validate(
        &self,
        kind: usize,
        p: Vec2,
        yaw: f32,
        grid: Option<&mini_walls::Grid>,
        player: Vec2,
    ) -> std::result::Result<(), &'static str> {
        if self.plan.selected.is_none() && self.points < COST[kind] {
            return Err("建设经费不足");
        }
        if self.plan.selected.is_none() && self.towers.len() >= MAX_TOWERS {
            return Err("场地已满，可升级或回收");
        }
        let q = p - library::CENTER;
        let width = half_width(kind);
        let along = pt(yaw.cos(), -yaw.sin());
        for offset in -4..=4 {
            let sample = p + along * width * offset as f32 / 4.;
            let local = sample - library::CENTER;
            // Leave the two stair flights clear from the first tread to
            // the upper landing. The library is offset from the plaza.
            let courtyard =
                sample.x.abs() <= 49. && sample.y >= -216. && local.y < -library::STAIR_END;
            let platform = local.x.abs() < 49.
                && (-library::APRON + 1. ..=-library::HALF_DEPTH).contains(&local.y);
            let lobby = local.x.abs() < 9. && (-33. ..=-9.).contains(&local.y);
            if !(courtyard || platform || lobby) || hall::inside(sample) != hall::inside(p) {
                return Err("请在广场、平台或馆内中庭布防");
            }
            if !platform && !grid.is_some_and(|g| clear(g.near(sample), sample, 0.78)) {
                return Err("建筑或道路设施阻挡");
            }
            if sample.distance(approach::GOAL) < 2.7 || sample.distance(player) < 1.35 {
                return Err("请避开守卫和目标");
            }
        }
        if q.y > -library::DOOR - 2. && q.y < -library::DOOR + 2. {
            return Err("请留出入口");
        }
        if self.towers.iter().enumerate().any(|(i, b)| {
            if self.plan.selected == Some(i) {
                return false;
            }
            let half = half_width(b.kind);
            let side = pt(b.yaw.cos(), -b.yaw.sin());
            (-5..=5).any(|i| {
                let v = p + along * (width * i as f32 / 5.) - b.p;
                v.dot(side).abs() < half + 1. && v.dot(side.perp()).abs() < 2.
            })
        }) {
            return Err("设施间距太小");
        }
        Ok(())
    }
    pub(super) fn place(&mut self, kind: usize, p: Vec2, yaw: f32) {
        self.points -= COST[kind];
        self.towers.push(Tower::new(kind, p, yaw));
        self.plan.message("部署成功");
    }
    fn quick_at(&mut self, slot: usize, player: Vec2) {
        self.plan.confirm = false;
        if (0..PRESETS[slot].1).any(|lane| site(slot, lane).distance(player) < 2.7) {
            self.plan.message("请避开守卫和目标");
        } else {
            self.quick(slot);
        }
    }
    pub(super) fn quick(&mut self, slot: usize) {
        let (kind, count) = PRESETS[slot];
        let sites = [site(slot, 0), site(slot, 1)];
        let positions = &sites[..count];
        let cost = COST[kind] * positions.len() as u32;
        let needed = positions
            .iter()
            .filter(|p| !self.towers.iter().any(|b| b.p.distance(**p) < 3.))
            .count();
        if self.points < cost || self.towers.len() + needed > MAX_TOWERS {
            self.plan.message("快捷建设经费或空间不足");
            return;
        }
        if positions.iter().any(|p| {
            self.towers.iter().any(|b| {
                let v = *p - b.p;
                let side = pt(b.yaw.cos(), -b.yaw.sin());
                // The original staggered gate and book launcher fit together
                // at their surveyed anchors. Keep that pair in either order.
                if matches!((kind, b.kind), (10, 1) | (1, 10))
                    && (0..2).any(|lane| *p == site(slot, lane) && b.p == site(1 - slot, lane))
                {
                    return false;
                }
                let half = half_width(b.kind);
                let overlaps = if kind == 10 {
                    v.x.abs() < half_width(kind) + half * side.x.abs() + side.y.abs()
                        && v.y.abs() < 1.35 + half * side.y.abs() + side.x.abs()
                } else {
                    v.dot(side).abs() < half + 2.35 && v.dot(side.perp()).abs() < 2.35
                };
                (overlaps || v.length() < 3.)
                    && (b.kind != kind || v.length() >= 3. || b.level >= self.max_level())
            })
        }) {
            self.plan.message("预设位置已占用或满级");
            return;
        }
        for &p in positions {
            if let Some(b) = self.towers.iter_mut().find(|b| b.p.distance(p) < 3.) {
                b.level += 1;
                self.points -= COST[kind];
            } else {
                self.place(kind, p, PI);
            }
        }
        self.plan.message("快捷部署完成");
    }
    pub(super) fn command(&mut self, action: Action) -> bool {
        use self::Action::*;
        if action != Cash {
            self.plan.confirm = false;
        }
        if self.plan.choices.is_some() && !matches!(action, Card(_) | Cash) {
            return false;
        }
        let i = self.plan.selected;
        match action {
            Cash => {
                if self.plan.confirm {
                    return true;
                }
                self.plan.confirm = true;
            }
            Card(n) => self.pick(n),
            Kind(k) => {
                self.plan.kind = k;
                self.plan.selected = None;
            }
            Start => {
                self.plan.returning = true;
                self.plan.ghost = None;
            }
            Deselect => self.plan.selected = None,
            Rotate | Quick(_) => unreachable!("placement needs scene collision data"),
            Sell => {
                if let Some(i) = i {
                    let b = self.towers.remove(i);
                    self.points = self.points.saturating_add(COST[b.kind] * b.level as u32);
                    self.plan.selected = None;
                    self.plan.message("已全额回收");
                }
            }
            Upgrade => {
                if let Some(i) = i {
                    let k = self.towers[i].kind;
                    if self.towers[i].level >= self.max_level() {
                        self.plan.message("设施已满级");
                    } else if self.points < COST[k] {
                        self.plan.message("建设经费不足");
                    } else {
                        self.points -= COST[k];
                        self.towers[i].level += 1;
                        self.plan.message("升级完成");
                    }
                }
            }
            Focus(n) => {
                let (c, h) = [
                    (pt(0., -134.), 145.),
                    (library::CENTER + pt(0., -52.), 101.),
                    (approach::hub(), 48.),
                ][n];
                self.plan.center = c;
                self.plan.altitude = h;
                self.plan.yaw = 0.;
            }
            Zoom(closer) => {
                self.plan.altitude =
                    (self.plan.altitude * if closer { 0.8 } else { 1.25 }).clamp(36., 315.)
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_presets_only_appear_after_draft_and_respect_guard_positions() {
        let mut d = Defense::new();
        let layout = Layout {
            w: 1160.,
            h: 664.,
            k: 1.,
        };
        let is_quick = |action| matches!(action, Action::Quick(_));
        d.reward(0);
        assert!(!d.buttons(layout, true).iter().any(|(_, a)| is_quick(*a)));
        d.pick(0);
        assert!(!d.buttons(layout, false).iter().any(|(_, a)| is_quick(*a)));
        let buttons = d.buttons(layout, true);
        let mut found = 0;
        for (rect, action) in &buttons {
            let Action::Quick(slot) = *action else {
                continue;
            };
            assert!(
                buttons
                    .iter()
                    .all(|(r, a)| a == action || !rect.overlaps(r))
            );
            d.points = 10;
            d.quick_at(slot, site(slot, PRESETS[slot].1 - 1));
            assert_eq!(d.points, 10);
            assert!(d.towers.is_empty());
            found += 1;
        }
        assert_eq!(found, 3);
    }

    #[test]
    fn turnstile_posts_clear_the_platform_and_preserve_the_paired_presets() {
        let mut d = Defense::new();
        d.points = 20;
        let player = approach::hub();
        let landing = library::CENTER + pt(library::NORTH_STAIR_X, library::NORTH_LANDING_Z);
        d.validate(10, landing, PI, None, player).unwrap();
        assert!(
            d.validate(10, landing, PI, None, landing + pt(3., 0.))
                .is_err()
        );
        assert!(
            d.validate(10, landing + pt(3., 0.), PI, None, player)
                .is_err()
        );
        d.place(10, landing, PI);
        assert!(
            d.validate(1, landing + pt(-4., 0.), PI, None, player)
                .is_err()
        );
        for slots in [[0, 1], [1, 0]] {
            let mut d = Defense::new();
            d.points = 12;
            for slot in slots {
                d.quick(slot);
            }
            assert_eq!(d.points, 0);
            assert_eq!(d.towers.len(), 4);
        }
    }

    #[test]
    fn even_a_maxed_build_offers_three_distinct_rewards() {
        let mut d = Defense::new();
        d.bonuses = LIMITS;
        d.bonuses[6] = 0;
        d.bonuses[7] = 0;
        d.wave = 10000;
        for perk in [6, 9, 10] {
            d.reward(500);
            assert!(d.surge.is_none());
            let mut keys = d.plan.choices.unwrap();
            keys.sort();
            assert_eq!(keys, [6, 9, 10]);
            d.pick(
                d.plan
                    .choices
                    .unwrap()
                    .iter()
                    .position(|&k| k == perk)
                    .unwrap(),
            );
            assert_eq!(d.surge, (perk >= 9).then_some(perk));
            assert!(d.plan.choices.is_none());
        }
    }
    #[test]
    fn build_on_campus_select_rotate_upgrade_and_refund() {
        let mut g = Game::default();
        g.deploy_defense(0);
        g.step_insertion(0., &campus::world(), true);
        let r = &g.raid;
        let grid = r.mini_walls.as_ref();
        let mut d = Defense::new();
        let l = Layout::new(1280., 720.);
        let player = approach::hub();
        let pos = pt(-22., -130.);
        for yaw in [0., 1.4, PI] {
            d.plan.yaw = yaw;
            for at in [pos, library::CENTER + pt(0., -28.)] {
                assert_eq!(d.plan.pick(d.plan.project(at, l), l), at);
            }
        }
        assert!(d.validate(0, pos, PI, grid, player).is_err());
        d.points = 6;
        assert!(d.validate(0, pos, PI, grid, pos).is_err());
        assert!(d.validate(0, pt(-65., -130.), PI, grid, player).is_err());
        d.validate(0, pos, PI, grid, player).unwrap();
        d.place(0, pos, PI);
        assert!(d.validate(0, pos, PI, grid, player).is_err());
        d.plan.selected = Some(0);
        for _ in 0..3 {
            d.command(Action::Upgrade);
        }
        assert_eq!((d.points, d.towers[0].level), (0, 3));
        d.rotate(|_| grid, pos + pt(0., 4.));
        assert_eq!(d.towers[0].yaw, PI);
        d.rotate(|_| grid, player);
        assert_ne!(d.towers[0].yaw, PI);
        d.command(Action::Sell);
        assert_eq!(d.points, 6);
        assert!(d.towers.is_empty());
        let hall_grid = r.sortie.as_ref().unwrap().hall.as_ref().map(|h| &h.grid);
        d.validate(1, library::CENTER + pt(0., -28.), PI, hall_grid, player)
            .unwrap();
    }
}
