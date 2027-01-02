//! An overhead view of the actual scene. Near clipping removes roofs above
//! the playable deck. Projection and picking use the same floor sample.
use super::works::*;
use super::*;
use crate::overlay::Layout;
const FOV: f32 = 0.88;
pub(super) const LIMITS: [u8; 9] = [3, 3, 3, 3, 6, 3, 255, 255, 2];

// Keep old numeric IDs for checkpoint recovery. Only these pairs are sold.
pub(super) const CATALOG: [(&str, [usize; 2]); 4] = [
    ("防御", [1, 4]),
    ("控场", [2, 3]),
    ("阵线", [0, 5]),
    ("后勤", [7, 9]),
];

fn for_sale(kind: usize) -> bool {
    CATALOG.iter().any(|(_, pair)| pair.contains(&kind))
}

struct Grab {
    down: Vec2,
    next: usize,
    dragged: bool,
}

struct Pan {
    down: Vec2,
    center: Vec2,
    dragged: bool,
}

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
    // Picking a blueprint takes precedence over the map icons for one build.
    pub(super) armed: bool,
    pub(super) row: row::Row,
    pub(super) moving: bool,
    pub(super) editing_cover: bool,
    pub(super) spare: Option<usize>,
    grab: Option<Grab>,
    pan: Option<Pan>,
    pub(super) ghost: Option<(Vec2, bool)>,
    pub(super) notice: &'static str,
    pub(super) timer: f32,
    pub(super) confirm: bool,
    pub(super) confirm_counter: bool,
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
            armed: false,
            row: Default::default(),
            moving: false,
            editing_cover: false,
            spare: None,
            grab: None,
            pan: None,
            ghost: None,
            notice: "",
            timer: 0.,
            confirm: false,
            confirm_counter: false,
            last: Vec2::ZERO,
            dragging: false,
        }
    }
}
impl Plan {
    pub(super) fn clear_selection(&mut self) {
        // Selecting a legacy tower for repair or sale must not unlock its blueprint.
        if !for_sale(self.kind) {
            self.kind = 0;
        }
        self.row = Default::default();
        self.editing_cover = false;
        self.spare = None;
        self.selected = None;
        self.armed = false;
        self.moving = false;
        self.grab = None;
        self.ghost = None;
    }
    pub(super) fn message(&mut self, msg: &'static str) {
        self.notice = msg;
        self.timer = 1.8;
    }
    pub(super) fn new_break(&mut self, wave: u32, kills: u32, bonuses: [u8; 9], hp: f32) {
        self.lift = 0.;
        self.returning = false;
        self.confirm = false;
        self.confirm_counter = false;
        self.clear_selection();
        self.pan = None;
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
    fn pan_to(&mut self, mouse: Vec2, l: Layout) -> bool {
        let (down, start, dragged) = {
            let Some(pan) = &mut self.pan else {
                return false;
            };
            pan.dragged |= mouse.distance_squared(pan.down) > 36.;
            (pan.down, pan.center, pan.dragged)
        };
        if dragged {
            let scale = 2. * (FOV * 0.5).tan() * (self.altitude - floor(start)) / l.h;
            let delta = (down - mouse) * scale;
            self.center = (start + self.right() * delta.x + self.right().perp() * delta.y)
                .clamp(pt(-85., -232.), pt(85., -12.));
        }
        dragged
    }
    pub(super) fn project(&self, p: Vec2, l: Layout) -> Vec2 {
        self.project_at(p, floor(p), l)
    }
    pub(super) fn project_at(&self, p: Vec2, h: f32, l: Layout) -> Vec2 {
        let d = p - self.center;
        let right = self.right();
        pt(l.w, l.h) * 0.5
            + pt(d.dot(right), d.dot(right.perp())) * l.h
                / (2. * (FOV * 0.5).tan() * (self.altitude - h))
    }
    fn ray(&self, mouse: Vec2, l: Layout) -> Vec2 {
        let ndc = (mouse - pt(l.w, l.h) * 0.5) / l.h;
        (self.right() * ndc.x + self.right().perp() * ndc.y) * (2. * (FOV * 0.5).tan())
    }
    fn pick(&self, mouse: Vec2, l: Layout) -> Vec2 {
        let dir = self.ray(mouse, l);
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
        // The tallest stand can carry a full arch above the 9.6 m indoor
        // cutaway plane. Keep the lower cutaway when panning into the lobby.
        let cut = if p.center.y < -75. { 11. } else { 9.6 };
        cam.z_near = cam.z_near.max((cam.position.y - cut) * t);
        cam.z_far = 2200.;
        cam
    }
    pub(crate) fn cancel_plan_drag(&mut self) {
        if let Some(d) = self.sortie.as_mut().and_then(|s| s.defense.as_mut()) {
            d.plan.grab = None;
            d.plan.pan = None;
            d.plan.ghost = None;
            d.plan.moving = false;
            d.plan.dragging = false;
        }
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
        // A grab owns the release even over a button, where it must cancel.
        if d.plan.grab.is_some() {
            if is_mouse_button_down(MouseButton::Left)
                || is_mouse_button_released(MouseButton::Left)
            {
                let blocked = action.is_some() || d.hud_area(l, mouse);
                d.drag_tower(
                    l,
                    mouse,
                    is_mouse_button_released(MouseButton::Left),
                    blocked,
                    grid_for,
                    self.player,
                );
            } else {
                d.plan.grab = None;
            }
            return;
        }
        if let Some(a) = action
            && click
        {
            if a == Action::BuildRow {
                d.build_row(self.mini_walls.as_ref(), self.player);
            } else if a == Action::Rotate {
                d.rotate(grid_for, self.player);
            } else if let Action::Quick(slot) = a {
                d.quick_at(slot, self.player);
            } else if d.command(a) {
                self.finish_defense(true);
            }
            return;
        }
        let touch = crate::controls::touch_screen();
        let inside = mouse.x >= 0. && mouse.y >= 0. && mouse.x < l.w && mouse.y < l.h;
        let blocked = !inside || action.is_some() || d.hud_area(l, mouse);
        let held = is_mouse_button_down(MouseButton::Left);
        let p = &mut d.plan;
        let wheel = mouse_wheel().1.clamp(-1., 1.);
        p.altitude = (p.altitude * (1. - wheel * 0.12)).clamp(36., 315.);
        let mut place = click;
        if p.pan.is_some() {
            let dragged = inside && p.pan_to(mouse, l);
            if held {
                return;
            }
            p.pan = None;
            // Neither a drag nor a cancelled pointer may buy a tower.
            if dragged || blocked || !is_mouse_button_released(MouseButton::Left) {
                return;
            }
            place = true;
        }
        let axis = |a, b| i32::from(is_key_down(a)) as f32 - i32::from(is_key_down(b)) as f32;
        let mut delta = pt(axis(KeyCode::D, KeyCode::A), axis(KeyCode::S, KeyCode::W));
        if !touch && !blocked && !held && !place && p.choices.is_none() && !p.dragging {
            let edge = |x: f32, width: f32| {
                ((x - width + 15.) / 15.).clamp(0., 1.) - ((15. - x) / 15.).clamp(0., 1.)
            };
            delta += pt(edge(mouse.x, l.w), edge(mouse.y, l.h)) * 0.8;
        }
        p.center += (p.right() * delta.x + p.right().perp() * delta.y) * dt * p.altitude * 0.64;
        p.center = p.center.clamp(pt(-85., -232.), pt(85., -12.));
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
        if crate::controls::command_pressed(KeyCode::Enter) {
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
        if blocked {
            return;
        }
        let at = d.pick_site(mouse, l);
        if !d.plan.editing_cover
            && !d.plan.moving
            && !d.plan.armed
            && d.pick_marker(l, mouse, place, held)
        {
            return;
        }
        if click && held {
            d.plan.pan = Some(Pan {
                down: mouse,
                center: d.plan.center,
                dragged: false,
            });
            return;
        }
        if d.plan.drawing_row() {
            d.preview_row(
                d.plan.pick(mouse, l),
                self.mini_walls.as_ref(),
                self.player,
                place,
            );
            return;
        }
        if d.plan.editing_cover {
            let at = d
                .field
                .panels()
                .filter_map(|(_, p)| p)
                .find(|&q| {
                    let center = d.plan.project_at(q, floor(q) + d.lift_at(q), l);
                    (center - mouse).abs().max_element() <= 14.
                })
                .unwrap_or(at);
            d.edit_cover(at, grid_for(at), self.player, place);
            return;
        }
        if d.plan.moving {
            d.preview_move(at, grid_for(at), self.player, place);
            return;
        }
        if d.plan.selected.is_some() {
            if place {
                d.command(Action::Deselect);
            }
            return;
        }
        let grid = grid_for(at);
        let valid = d.validate(d.plan.kind, at, d.plan.turn, grid, self.player);
        d.plan.ghost = Some((at, valid.is_ok()));
        if place {
            if let Err(msg) = valid {
                d.plan.message(msg);
            } else {
                d.place(d.plan.kind, at, d.plan.turn);
                d.plan.armed = false;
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
    Counter,
    Cash,
    Rotate,
    Move,
    Sell,
    Repair,
    Upgrade,
    Focus(usize),
    Zoom(bool),
    Deselect,
    Cover,
    BikeMode(row::Mode),
    BuildRow,
}
// (facility, number of sites) for the keyboard and touch presets.
pub(super) const PRESETS: [(usize, usize); 3] = [(0, 2), (1, 2), (3, 1)];

impl Defense {
    pub(super) fn preview_lift(&self, i: usize, p: Vec2) -> f32 {
        if self.towers[i].p == p {
            self.towers[i].lift
        } else {
            self.lift_at(p)
        }
    }
    pub(super) fn lift_at(&self, p: Vec2) -> f32 {
        self.field.support(p).map_or(0., |h| (h - floor(p)).max(0.))
    }
    // Intersect projected deck tops in front of the ground. A ground-only
    // unprojection misses the upper deck when zoomed in near a map edge.
    fn pick_site(&self, mouse: Vec2, l: Layout) -> Vec2 {
        let dir = self.plan.ray(mouse, l);
        let mut high = 0.;
        let mut pos = self.plan.pick(mouse, l);
        for s in self.field.solids() {
            if s.top <= high {
                continue;
            }
            let q = self.plan.center + dir * (self.plan.altitude - s.top);
            if s.gap(q) <= 0.
                && self
                    .field
                    .support(q)
                    .is_some_and(|h| (h - s.top).abs() < 0.01)
            {
                high = s.top;
                pos = (q * 4.).round() * 0.25;
            }
        }
        pos
    }

    fn panel_at(&self, at: Vec2) -> Option<(usize, Vec2)> {
        self.field.panels().find_map(|(id, pos)| {
            let p = pos?;
            (p - at)
                .abs()
                .cmple(self.field.panel_half(id))
                .all()
                .then_some((id, p))
        })
    }

    fn edit_cover(
        &mut self,
        at: Vec2,
        grid: Option<&mini_walls::Grid>,
        player: Vec2,
        commit: bool,
    ) {
        if let Some((id, p)) = self.panel_at(at) {
            if !commit {
                return;
            }
            let half = self.field.panel_half(id);
            if (player - p).abs().cmple(half + Vec2::splat(0.35)).all() {
                self.plan.message("请先离开掩体");
                return;
            }
            if self
                .towers
                .iter()
                .any(|b| (b.p - p).abs().cmple(half).all())
            {
                self.plan.message("请先移走上方工事");
                return;
            }
            if self.field.move_panel(id, None) {
                self.plan.spare = Some(id);
                self.plan.message("已收回掩体，点空地放下");
            }
            return;
        }
        let Some(id) = self.plan.spare else {
            if commit {
                self.plan.message("点地图上的掩体收回");
            }
            return;
        };
        // Preview on a copy. A rejected position cannot mutate the live
        // layout, create new stock or invalidate the current route cache.
        let mut field = self.field.clone();
        let half = field.panel_half(id);
        let valid = field.move_panel(id, Some(at))
            && !(player - at).abs().cmple(half + Vec2::splat(0.4)).all()
            && grid.is_some_and(|g| {
                // Include all touched cells even for panels wider than the
                // permanent collision grid's padding.
                [half, -half, pt(half.x, -half.y), pt(-half.x, half.y)]
                    .iter()
                    .all(|&offset| {
                        g.near(at + offset)
                            .iter()
                            .all(|b| !(b.p - at).abs().cmplt(b.r + half).all())
                    })
            })
            && !self.towers.iter().any(|b| {
                b.hits_fixture(crate::traversal::Solid::new(
                    at,
                    0.,
                    half * 2.,
                    floor(at),
                    field.support(at).unwrap_or(5.),
                ))
            });
        if !commit {
            self.plan.ghost = Some((at, valid));
        } else if valid {
            self.field = field;
            self.plan.spare = self
                .field
                .panels()
                .find(|(_, p)| p.is_none())
                .map(|(i, _)| i);
            self.plan.message("掩体已放下");
        } else {
            self.plan.message("请在广场空地放下，避开通道和工事");
        }
    }

    fn select(&mut self, i: usize) {
        self.plan.selected = Some(i);
        self.plan.kind = self.towers[i].kind;
        self.plan.confirm = false;
        self.plan.timer = 0.;
    }

    // Defer cycling until release, so grabbing a selected tower in a stack
    // moves exactly that tower, even if its icon is covered by newer ones.
    fn pick_marker(&mut self, l: Layout, mouse: Vec2, click: bool, held: bool) -> bool {
        let distance = |i: usize| {
            let b = &self.towers[i];
            self.plan
                .project_at(b.p, floor(b.p) + b.lift, l)
                .distance_squared(mouse)
        };
        let hit = |&i: &usize| distance(i) < 18. * 18.;
        let len = self.towers.len();
        if !click {
            return (0..len).any(|i| hit(&i));
        }
        let (i, next) = if let Some(i) = self.plan.selected.filter(hit) {
            let next = (0..i)
                .rev()
                .chain((i + 1..len).rev())
                .find(hit)
                .unwrap_or(i);
            (i, next)
        } else if let Some(i) = (0..len)
            .rev()
            .filter(hit)
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
        {
            (i, i)
        } else {
            return false;
        };
        if held {
            self.select(i);
            self.plan.grab = Some(Grab {
                down: mouse,
                next,
                dragged: false,
            });
        } else {
            // Press and release can arrive in a single frame on touchscreens.
            self.select(next);
        }
        true
    }

    fn drag_tower<'a>(
        &mut self,
        l: Layout,
        mouse: Vec2,
        released: bool,
        blocked: bool,
        grid_for: impl Fn(Vec2) -> Option<&'a mini_walls::Grid>,
        player: Vec2,
    ) {
        let Some(mut grab) = self.plan.grab.take() else {
            return;
        };
        let Some(i) = self.plan.selected else {
            return;
        };
        let delta = mouse - grab.down;
        grab.dragged |= delta.length_squared() > 6. * 6.;
        if !grab.dragged {
            if released {
                self.select(grab.next);
            }
        } else if blocked || !Rect::new(0., 0., l.w, l.h).contains(mouse) {
            if released {
                self.plan.message("移动取消，已保留原位");
            }
        } else {
            let b = &self.towers[i];
            let at = self.pick_site(self.plan.project_at(b.p, floor(b.p) + b.lift, l) + delta, l);
            self.preview_move(at, grid_for(at), player, released);
        }
        if !released {
            self.plan.grab = Some(grab);
        }
    }

    fn preview_move(
        &mut self,
        at: Vec2,
        grid: Option<&mini_walls::Grid>,
        player: Vec2,
        commit: bool,
    ) {
        let Some(i) = self.plan.selected else {
            return;
        };
        let b = &self.towers[i];
        let valid = self.validate(b.kind, at, b.yaw, grid, player);
        if commit {
            self.plan.moving = false;
            self.plan.ghost = None;
            if let Err(msg) = valid {
                self.plan.message(msg);
            } else {
                self.towers[i].p = at;
                self.towers[i].lift = self.lift_at(at);
                self.plan.message("已移动 · 等级保留");
            }
        } else {
            self.plan.ghost = Some((at, valid.is_ok()));
        }
    }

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
    fn covers_guard(&self, kind: usize, p: Vec2, yaw: f32, player: Vec2) -> bool {
        let feet = floor(player) + self.lift_at(player);
        let mut tower = Tower::new(kind, p, yaw);
        tower.lift = self.lift_at(p);
        tower
            .solids()
            .any(|s| s.overlaps(player, 0.32, feet, feet + 1.8))
    }
    fn validate(
        &self,
        kind: usize,
        p: Vec2,
        yaw: f32,
        grid: Option<&mini_walls::Grid>,
        player: Vec2,
    ) -> std::result::Result<(), &'static str> {
        if self.plan.selected.is_none() && self.cash < COST[kind] {
            return Err("余额不足");
        }
        if self.covers_guard(kind, p, yaw, player) {
            return Err("请避开守卫和目标");
        }
        let q = p - library::CENTER;
        let mut candidate = Tower::new(kind, p, yaw);
        candidate.lift = self.lift_at(p);
        if kind == 9 && (p.x.abs() > 33. || !(-178. ..=-83.).contains(&p.y) || candidate.lift > 0.)
        {
            return Err("车站请放在博学广场地面");
        }
        if candidate.lift > 0. && !candidate.supported(&self.field) {
            return Err("平台空间不足，请移动或旋转");
        }
        // One snap cell of overlap lets barriers meet the edge of a
        // platform. Stairs, timber and perimeter fences keep their full size.
        if self.field.solids().any(|mut s| {
            if !candidate.hits_fixture(s) {
                return false;
            }
            if candidate.lift == 0. && self.field.support(s.p).is_some() {
                s.radius -= Vec2::splat(0.25);
                return candidate.hits_fixture(s);
            }
            true
        }) {
            return Err("请避开楼梯和掩体");
        }
        let width = half_width(kind);
        let along = pt(yaw.cos(), -yaw.sin());
        for offset in -4..=4 {
            let sample = p + along * width * offset as f32 / 4.;
            let local = sample - library::CENTER;
            // Leave the two stair flights clear from the first tread to
            // the upper landing. The library is offset from the plaza.
            let courtyard = sample.x.abs() <= 49.
                && sample.y >= crate::boxue::COURT
                && local.y < -library::STAIR_END;
            let platform = local.x.abs() < 49.
                && (-library::APRON + 1. ..=-library::HALF_DEPTH).contains(&local.y);
            let lobby = local.x.abs() < 9. && (-33. ..=-9.).contains(&local.y);
            if !(courtyard || platform || lobby) || hall::inside(sample) != hall::inside(p) {
                return Err("请在广场、平台或馆内中庭布防");
            }
            if !platform
                && candidate.lift == 0.
                && !grid.is_some_and(|g| g.campus_clear(sample, 0.78))
            {
                return Err("建筑或道路设施阻挡");
            }
            if sample.distance(approach::GOAL) < 2.7 || sample.distance(player) < 1.35 {
                return Err("请避开守卫和目标");
            }
        }
        if q.y > -library::DOOR - 2. && q.y < -library::DOOR + 2. {
            return Err("请留出入口");
        }
        // Player-built structures can share the same footprint.
        Ok(())
    }
    pub(super) fn place(&mut self, kind: usize, p: Vec2, yaw: f32) {
        self.cash -= COST[kind];
        let mut b = Tower::new(kind, p, yaw);
        b.lift = self.lift_at(p);
        if b.lift > 0. && !b.supported(&self.field) {
            b.lift = 0.;
        }
        self.towers.push(b);
        self.plan.message("部署成功");
    }
    fn quick_at(&mut self, slot: usize, player: Vec2) {
        self.plan.clear_selection();
        self.plan.confirm = false;
        self.plan.armed = false;
        self.plan.moving = false;
        if (0..PRESETS[slot].1).any(|lane| {
            let p = site(slot, lane);
            p.distance(player) < 2.7 || self.covers_guard(PRESETS[slot].0, p, PI, player)
        }) {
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
        if self.cash < cost {
            self.plan.message("快捷余额不足");
            return;
        }
        // Only a matching tower on the preset's snapped tile can be upgraded.
        // Validate both lanes first so a failed pair never spends half the price.
        let mut upgrades = [None; 2];
        for (lane, &p) in positions.iter().enumerate() {
            let mut matching = self
                .towers
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, b)| b.kind == kind && b.p.distance_squared(p) <= 0.18 * 0.18)
                .peekable();
            if matching.peek().is_some() {
                let Some((i, _)) = matching.find(|(_, b)| b.level < self.max_level()) else {
                    self.plan.message("预设工事已满级，可手动叠放");
                    return;
                };
                upgrades[lane] = Some(i);
            }
        }
        for (lane, &p) in positions.iter().enumerate() {
            if let Some(i) = upgrades[lane] {
                self.towers[i].level += 1;
                self.cash -= COST[kind];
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
        if action != Counter {
            self.plan.confirm_counter = false;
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
            BikeMode(mode) => {
                self.plan.row = row::Row {
                    mode,
                    ..Default::default()
                };
                self.plan.timer = 0.;
                self.plan.ghost = None;
            }
            BuildRow => unreachable!("placement needs scene collision data"),
            Kind(k) => {
                if !for_sale(k) {
                    return false;
                }
                self.plan.clear_selection();
                self.plan.armed = true;
                self.plan.timer = 0.;
                self.plan.moving = false;
                self.plan.kind = k;
                self.plan.selected = None;
            }
            Cover => {
                let opening = !self.plan.editing_cover;
                self.plan.clear_selection();
                self.plan.timer = 0.;
                self.plan.editing_cover = opening;
                self.plan.spare = self
                    .field
                    .panels()
                    .find(|(_, p)| p.is_none())
                    .map(|(i, _)| i);
            }
            Start => {
                self.plan.clear_selection();
                self.plan.returning = true;
                self.plan.ghost = None;
            }
            Counter => {
                if self.cleared < 20 {
                    return false;
                }
                if !self.plan.confirm_counter {
                    self.plan.confirm_counter = true;
                    self.plan.message("反攻为本局决战，保留已守波次和积分");
                    return false;
                }
                self.counter = true;
                self.plan.clear_selection();
                self.plan.returning = true;
                self.plan.ghost = None;
            }
            Move => {
                if i.is_some() {
                    self.plan.moving = !self.plan.moving;
                    self.plan.timer = 0.;
                }
            }
            Deselect => self.plan.clear_selection(),
            Rotate | Quick(_) => unreachable!("placement needs scene collision data"),
            Repair => self.repair_works(),
            Sell => {
                if let Some(i) = i {
                    let b = self.towers.remove(i);
                    self.cash = self.cash.saturating_add(b.refund());
                    self.sunk = self.sunk.saturating_add(u64::from(b.repair_cost()));
                    self.plan.clear_selection();
                    self.plan.message(if b.wear > 0. {
                        "回收已扣维修费"
                    } else {
                        "已全额回收"
                    });
                }
            }
            Upgrade => {
                if let Some(i) = i {
                    let k = self.towers[i].kind;
                    if self.towers[i].level >= self.max_level() {
                        self.plan.message("设施已满级");
                    } else if self.cash < COST[k] {
                        self.plan.message("余额不足");
                    } else {
                        self.cash -= COST[k];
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
    fn map_pan_has_tap_slop_and_tracks_rotation_without_drift() {
        let l = Layout {
            w: 1160.,
            h: 664.,
            k: 1.,
        };
        for yaw in [0., PI * 0.5] {
            let mut p = Plan {
                yaw,
                ..Default::default()
            };
            let down = pt(580., 332.);
            let start = p.center;
            p.pan = Some(Pan {
                down,
                center: start,
                dragged: false,
            });
            assert!(!p.pan_to(down + pt(2., 3.), l));
            assert_eq!(p.center, start);
            let end = down + pt(65., 32.);
            assert!(p.pan_to(end, l));
            assert!(p.project(start, l).distance(end) < 0.1);
            assert!(p.pan_to(down, l));
            assert_eq!(p.center, start);
        }
    }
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
            d.cash = 2500;
            d.quick_at(slot, site(slot, PRESETS[slot].1 - 1));
            assert_eq!(d.cash, 2500);
            assert!(d.towers.is_empty());
            found += 1;
        }
        assert_eq!(found, 3);
    }

    #[test]
    fn catalog_keeps_all_eight_actions_visible_without_overlapping_touch_targets() {
        let mut d = Defense::new();
        d.cleared = 20;
        d.towers.push(Tower::new(8, pt(0., -120.), PI));
        d.towers[0].wear = 30.;
        for touch in [true, false] {
            for selected in [Some(0), None] {
                if let Some(i) = selected {
                    d.select(i);
                } else {
                    d.command(Action::Kind(5));
                }
                let l = Layout {
                    w: 1160.,
                    h: 664.,
                    k: 1.,
                };
                let buttons = d.buttons(l, touch);
                let mut kinds = Vec::new();
                for (i, (rect, action)) in buttons.iter().enumerate() {
                    assert!(
                        rect.x >= 0.
                            && rect.y >= 0.
                            && rect.x + rect.w <= l.w
                            && rect.y + rect.h <= l.h
                    );
                    assert!(buttons[..i].iter().all(|(r, _)| !rect.overlaps(r)));
                    if let Action::Kind(k) = *action {
                        assert!(d.hud_area(l, pt(rect.x + rect.w / 2., rect.y + rect.h / 2.)));
                        kinds.push(k);
                    }
                }
                assert_eq!(kinds, [1, 4, 2, 3, 0, 5, 7, 9]);
            }
        }
        for k in [6, 8, 10] {
            d.command(Action::Kind(k));
            assert_ne!(d.plan.kind, k);
        }
        assert!(PRESETS.iter().all(|&(k, _)| for_sale(k)));
    }

    #[test]
    fn shuttle_stations_must_stay_on_the_plaza_floor_when_placed_or_moved() {
        let mut d = Defense::new();
        d.field = field::Field::layout(0);
        let grid = mini_walls::Grid::from_walls(&[]);
        let player = approach::hub();
        d.cash = 2 * COST[9];
        let ground = pt(2., -124.);
        d.validate(9, ground, PI, Some(&grid), player).unwrap();
        d.place(9, ground, PI);
        d.validate(9, pt(-22., -130.), PI, Some(&grid), player)
            .unwrap();
        d.select(0);
        for at in [
            pt(-15.25, -125.75),
            pt(0., -220.),
            pt(40., -130.),
            library::CENTER + pt(0., -28.),
        ] {
            d.preview_move(at, Some(&grid), player, true);
            assert_eq!(d.towers[0].p, ground);
            assert_eq!(d.plan.notice, "车站请放在博学广场地面");
        }
    }

    #[test]
    fn turnstile_posts_clear_the_platform_and_preserve_the_paired_presets() {
        let mut d = Defense::new();
        d.cash = 5000;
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
        // An adjacent launcher can intersect the gate post.
        d.validate(1, landing + pt(-4., 0.), PI, None, player)
            .unwrap();
        for slots in [[0, 1], [1, 0]] {
            let mut d = Defense::new();
            d.cash = 3000;
            for slot in slots {
                d.quick(slot);
            }
            assert_eq!(d.cash, 0);
            assert_eq!(d.towers.len(), 4);
        }
    }

    #[test]
    fn stacked_towers_cycle_and_drag_only_the_selected_layer() {
        let mut d = Defense::new();
        let l = Layout {
            w: 1160.,
            h: 664.,
            k: 1.,
        };
        let player = approach::hub();
        let at = library::CENTER + pt(library::NORTH_STAIR_X - 4., library::NORTH_LANDING_Z);
        let to = library::CENTER + pt(-(library::NORTH_STAIR_X - 4.), library::NORTH_LANDING_Z);
        d.plan.center = (at + to) * 0.5;
        d.cash = 2 * COST[0] + COST[1];
        d.validate(0, at, 0., None, player).unwrap();
        d.place(0, at, 0.);
        d.select(0);
        d.command(Action::Upgrade);
        d.command(Action::Deselect);
        d.validate(1, at, PI, None, player).unwrap();
        d.place(1, at, PI);
        let a = d.plan.project(at, l);
        let b = d.plan.project(to, l);
        assert!(d.pick_marker(l, a, true, true));
        d.drag_tower(l, a, true, false, |_| None, player);
        assert_eq!(d.plan.selected, Some(1));
        assert!(d.pick_marker(l, a, true, false));
        assert_eq!(d.plan.selected, Some(0));
        assert!(d.pick_marker(l, a, true, true));
        d.drag_tower(l, b, false, false, |_| None, player);
        assert_eq!(d.plan.ghost, Some((to, true)));
        assert_eq!(d.towers[0].p, at);
        d.drag_tower(l, b, true, false, |_| None, player);
        let moved = &d.towers[0];
        assert_eq!((moved.p, moved.level, moved.yaw, d.cash), (to, 2, 0., 0));
        assert_eq!(d.towers[1].p, at);
        // Release over a button, or try to move onto the guard.
        assert!(d.pick_marker(l, b, true, true));
        d.drag_tower(l, a, true, true, |_| None, player);
        assert_eq!(d.towers[0].p, to);
        d.command(Action::Move);
        d.preview_move(at, None, at, true);
        assert_eq!(d.towers[0].p, to);
        d.command(Action::Move);
        d.preview_move(at, None, player, true);
        assert_eq!(d.towers[0].p, at);
        d.command(Action::Sell);
        assert_eq!(
            (d.towers.len(), d.towers[0].kind, d.cash),
            (1, 1, 2 * COST[0])
        );
    }

    #[test]
    fn quick_build_only_upgrades_matching_towers_at_the_preset() {
        let mut d = Defense::new();
        d.cash = 10000;
        let p = site(0, 0);
        // Same facility nearby and a different one at the exact point
        // must not intercept the upgrade of the original preset.
        d.place(0, p + Vec2::X, PI);
        d.quick(0);
        d.place(10, p, PI);
        d.quick(0);
        assert_eq!(
            d.towers.iter().map(|b| b.level).collect::<Vec<_>>(),
            [1, 2, 2, 1]
        );
        d.towers[2].level = d.max_level();
        let cash = d.cash;
        d.quick(0);
        assert_eq!((d.cash, d.towers[1].level), (cash, 2));
    }

    #[test]
    fn cash_is_shared_by_presets_and_manual_builds_past_the_old_limit() {
        let mut d = Defense::new();
        let landing = library::CENTER + pt(library::NORTH_STAIR_X, library::NORTH_LANDING_Z);
        let player = approach::hub();
        for i in 0..28 {
            d.towers.push(Tower::new(
                1,
                pt(-38. + (i % 14) as f32 * 5., -177. + (i / 14) as f32 * 5.),
                PI,
            ));
        }
        d.cash = 1499;
        d.validate(10, landing, PI, None, player).unwrap();
        d.place(10, landing, PI);
        assert_eq!(d.cash, 999);
        d.quick_at(0, player);
        assert_eq!((d.cash, d.towers.len()), (999, 29));
        d.cash += 1;
        d.quick_at(0, player);
        assert_eq!((d.cash, d.towers.len()), (0, 31));
        d.plan.selected = Some(28);
        d.command(Action::Sell);
        assert_eq!((d.cash, d.towers.len()), (500, 30));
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
    fn works_can_meet_cover_edges_but_not_sink_into_the_middle() {
        let grid = mini_walls::Grid::bake(&campus::world(), true);
        let mut d = Defense::new();
        d.field = field::Field::layout(0);
        d.cash = 1000;
        for (p, half) in [(pt(0., -145.), 4.3f32), (pt(14., -124.5), 3.1)] {
            let place =
                |dx: f32| d.validate(5, p + pt(half + dx, 0.), 0., Some(&grid), approach::hub());
            assert!(place(1.60).is_ok());
            assert!(place(1.25).is_err());
        }
    }

    #[test]
    fn campus_grid_allows_deck_anchors_and_open_plaza_gaps_in_each_layout() {
        let grid = mini_walls::Grid::bake(&campus::world(), true);
        let player = approach::hub();
        let mut d = Defense::new();
        d.cash = 10000;
        for id in 0..3 {
            d.field = field::Field::layout(id);
            let mut surfaces = 0;
            for s in d
                .field
                .footprints()
                .filter(|s| d.field.support(s.p).is_some())
            {
                d.validate(1, s.p, 0., Some(&grid), player).unwrap();
                surfaces += 1;
            }
            assert!(surfaces >= 13);
            for p in [pt(-22., -130.), pt(2., -124.), pt(0., -220.)] {
                d.validate(1, p, PI, Some(&grid), player).unwrap();
                assert_eq!(d.lift_at(p), 0.);
            }
        }
    }

    #[test]
    fn raised_markers_drag_across_decks_then_back_to_ground_at_no_cost() {
        let mut d = Defense::new();
        d.field = field::Field::layout(0);
        let grid = mini_walls::Grid::from_walls(&[]);
        let stand = pt(-15.25, -125.75);
        let cover = d.field.panels().next().unwrap().1.unwrap();
        let ground = pt(2., -124.);
        let player = approach::hub();
        let l = Layout {
            w: 1160.,
            h: 664.,
            k: 1.,
        };
        d.plan.center = pt(0., -125.);
        d.plan.altitude = 44.;
        d.cash = 3000;
        for yaw in [0., 0.4, 1.2, PI] {
            d.plan.yaw = yaw;
            for at in [stand, cover, ground] {
                let projected = d.plan.project_at(at, floor(at) + d.lift_at(at), l);
                assert_eq!(d.pick_site(projected, l), at);
            }
        }
        d.validate(1, stand, 0., Some(&grid), player).unwrap();
        assert!(d.validate(0, stand, 0., Some(&grid), player).is_err());
        d.place(1, stand, 0.);
        d.place(1, stand, 0.);
        d.select(1);
        d.command(Action::Upgrade);
        d.towers[1].wear = 6.;
        d.rotate(|_| Some(&grid), player);
        assert_eq!(d.towers[1].yaw, PI / 2.);
        let from = d.plan.project_at(stand, d.field.support(stand).unwrap(), l);
        let to = d.plan.project_at(cover, d.field.support(cover).unwrap(), l);
        assert!(d.pick_marker(l, from, true, true));
        d.drag_tower(l, to, false, false, |_| Some(&grid), player);
        assert_eq!(d.plan.ghost, Some((cover, true)));
        assert_eq!(d.towers[1].p, stand);
        assert_eq!(d.preview_lift(1, cover), d.lift_at(cover));
        d.drag_tower(l, to, true, false, |_| Some(&grid), player);
        assert_eq!(d.towers[1].p, cover);
        assert_eq!(d.towers[1].lift, d.lift_at(cover));
        assert_eq!(d.towers[0].p, stand);
        assert!(d.towers[0].lift > d.towers[1].lift);
        d.command(Action::Move);
        d.preview_move(ground, Some(&grid), player, true);
        let b = &d.towers[1];
        assert_eq!(
            (b.p, b.lift, b.level, b.wear, d.cash),
            (ground, 0., 2, 6., 0)
        );
        d.select(0);
        d.command(Action::Sell);
        assert_eq!((d.towers.len(), d.cash), (1, 1000));
    }

    #[test]
    fn cover_relocation_preserves_support_and_rejects_people_fixtures_and_machines() {
        let mut d = Defense::new();
        d.field = field::Field::layout(0);
        d.cash = 2000;
        let grid = mini_walls::Grid::from_walls(&[]);
        let home = d.field.panels().next().unwrap().1.unwrap();
        let target = pt(2., -124.);
        let player = approach::hub();
        d.place(1, home, 0.);
        d.command(Action::Cover);
        d.edit_cover(home, Some(&grid), player, true);
        assert_eq!(d.plan.spare, None);
        assert!(d.towers[0].supported(&d.field));
        d.select(0);
        d.command(Action::Sell);
        d.command(Action::Cover);
        d.edit_cover(home, Some(&grid), home, true);
        assert_eq!(d.plan.spare, None);
        d.edit_cover(home, Some(&grid), player, true);
        assert_eq!(d.plan.spare, Some(0));
        let version = d.field.revision;
        let blocked = mini_walls::Grid::from_walls(&[Block {
            p: target + Vec2::X * 2.,
            r: Vec2::splat(0.2),
        }]);
        d.edit_cover(target, Some(&blocked), player, true);
        d.edit_cover(target, Some(&grid), target, true);
        d.place(1, target, 0.);
        d.edit_cover(target, Some(&grid), player, true);
        assert_eq!(d.field.revision, version);
        d.select(0);
        d.command(Action::Sell);
        d.command(Action::Cover);
        d.edit_cover(target, Some(&grid), player, false);
        assert_eq!(d.plan.ghost, Some((target, true)));
        assert_eq!(d.field.revision, version);
        d.edit_cover(target, Some(&grid), player, true);
        assert_eq!(d.plan.spare, None);
        assert_eq!(d.field.panels().next(), Some((0, Some(target))));
        assert!(d.field.valid());
        assert_eq!(d.cash, 2000);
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
        d.cash = 1500;
        assert!(d.validate(0, pos, PI, grid, pos).is_err());
        assert!(d.validate(0, pt(-65., -130.), PI, grid, player).is_err());
        d.validate(0, pos, PI, grid, player).unwrap();
        d.place(0, pos, PI);
        d.validate(0, pos, PI, grid, player).unwrap();
        d.plan.selected = Some(0);
        for _ in 0..3 {
            d.command(Action::Upgrade);
        }
        assert_eq!((d.cash, d.towers[0].level), (0, 3));
        d.rotate(|_| grid, pos + pt(0., 4.));
        assert_eq!(d.towers[0].yaw, PI);
        d.rotate(|_| grid, player);
        assert_ne!(d.towers[0].yaw, PI);
        d.command(Action::Sell);
        assert_eq!(d.cash, 1500);
        assert!(d.towers.is_empty());
        let hall_grid = r.sortie.as_ref().unwrap().hall.as_ref().map(|h| &h.grid);
        d.validate(1, library::CENTER + pt(0., -28.), PI, hall_grid, player)
            .unwrap();
    }
}
