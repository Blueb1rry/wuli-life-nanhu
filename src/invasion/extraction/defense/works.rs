//! Use the same currency for the shop and field equipment. A tower owns both its position and cooldown.
use super::*;

pub(in crate::invasion::extraction) const NAMES: [&str; 11] = [
    "武理减速带",
    "自动还书机",
    "南湖风洞",
    "广场舞音响",
    "石楠花坛",
    "单车路障",
    "创新菜摊",
    "校医院",
    "迷路校门",
    "叮叮车",
    "广场门禁",
];
pub(super) const COST: [u32; 11] = [500, 1000, 1000, 750, 750, 500, 750, 750, 1000, 1250, 500];
pub(super) const GRANT: u32 = 1000;

// The turnstile's outer posts sit three metres either side of its centre.
pub(super) fn half_width(kind: usize) -> f32 {
    match kind {
        0 => 5.,
        5 => row::HALF,
        2 | 8 => 3.,
        10 => 3.12,
        _ => 1.35,
    }
}

pub(super) const HELP: [&str; 11] = [
    "经过时减速，高级带可颠退",
    "自动拦截前排，升级可破甲",
    "朝箭头方向吹风，击退来敌",
    "吸引来敌，按 6 震退",
    "花粉伤害，易伤并降低攻击",
    "拦下前排，次数每波恢复",
    "试吃后停步并打断蓄力",
    "靠近时恢复生命并抢修馆藏",
    "送回前排，重装和首领免疫",
    "有包拾包，无包追敌，E 驾驶",
    "定期大范围减速",
];
pub(super) const PERKS: [(&str, &str); 11] = [
    ("建议再加一条", "减速持续时间 +35%"),
    ("论文连发", "还书机额外弹射一次"),
    ("科研成果转化", "风洞与音响冷却缩短"),
    ("工交车", "附近三种工事联动提速"),
    ("厚德博学", "本局武器伤害 +20%"),
    ("加速出发", "叮叮车提速"),
    ("奖金到账", "立即获得 1000 现金"),
    ("紧急修缮", "恢复 30% 图书馆控制权"),
    ("追求卓越", "所有工事等级上限 +1"),
    ("应急供电", "下波工事充能速度 +50%"),
    ("火力支援", "下波武器伤害额外 +75%"),
];

pub(in crate::invasion::extraction) struct Tower {
    pub(in crate::invasion::extraction) kind: usize,
    pub(in crate::invasion::extraction) p: Vec2,
    pub(in crate::invasion::extraction) level: u8,
    // Relative to the surveyed ground, zero for the original ground layout.
    pub(in crate::invasion::extraction) lift: f32,
    // Absolute damage persists between waves, including when upgrading.
    pub(super) wear: f32,
    pub(super) beam_hit: bool,
    pub(super) yaw: f32,
    pub(super) flash: f32,
    pub(super) shot: Option<(u32, Vec2)>,
    pub(super) reload: f32,
    pub(super) linked: bool,
    uses: u8,
}
impl Tower {
    pub(super) fn new(kind: usize, p: Vec2, yaw: f32) -> Self {
        Self {
            kind,
            p,
            level: 1,
            lift: 0.,
            wear: 0.,
            beam_hit: false,
            yaw,
            flash: 0.,
            shot: None,
            reload: 0.,
            linked: false,
            uses: 0,
        }
    }
    pub(super) fn reset(&mut self) {
        self.beam_hit = false;
        self.flash = 0.;
        self.shot = None;
        self.reload = 0.;
        self.uses = 0;
    }
    pub(super) fn radius(&self) -> f32 {
        [5.5, 19., 19., 11., 9., 4., 10., 13., 6., 9., 13.][self.kind]
            + (self.level - 1) as f32
                * match self.kind {
                    0 => 0.,
                    4 => 2.,
                    _ => 1.5,
                }
    }
    fn base_point(&self) -> Vec3 {
        xyz(self.p, floor(self.p) + self.lift)
    }
    fn reaches(&self, f: &MiniFrog, field: &field::Field) -> bool {
        if !self.affects(f.pos) {
            return false;
        }
        let base = self.base_point();
        let feet = f.origin();
        if matches!(self.kind, 0 | 5 | 8..=10) {
            // A ground obstacle only contacts runners at its own elevation.
            return (base.y - feet.y).abs() < 0.84;
        }
        if base.distance_squared(feet) > self.radius().powi(2) {
            return false;
        }
        match self.kind {
            1 => book_clear(field, base + Vec3::Y * 1.673, feet + Vec3::Y * 0.68),
            2 => field.ray_hit(base + Vec3::Y * 1.4, f.center()).is_none(),
            _ => true,
        }
    }
    pub(super) fn affects(&self, p: Vec2) -> bool {
        let v = p - self.p;
        let dir = pt(self.yaw.sin(), self.yaw.cos());
        match self.kind {
            0 => v.dot(dir).abs() < 1.65 && v.dot(dir.perp()).abs() < 5.4,
            2 => v.dot(dir) > 0. && v.dot(dir) > v.length() * 0.68 && v.length() < self.radius(),
            _ => v.length_squared() < self.radius().powi(2),
        }
    }
}

// Use the same arc as fixtures::flying_book. Test only on launch and
// impact, so a runner that disappears behind cover is protected.
fn book_clear(field: &field::Field, start: Vec3, end: Vec3) -> bool {
    let mut last = start;
    for i in 1..=5 {
        let point = fixtures::book_at(start, end, i as f32 / 5.);
        if field.ray_hit(last, point).is_some() {
            return false;
        }
        last = point;
    }
    true
}

impl Defense {
    // Lifetime net is for the results screen only. Never reapply it to the
    // wallet: earlier waves may already have funded purchases in the shop.
    pub(in crate::invasion::extraction) fn net(&self, earnings: u32) -> i64 {
        let invested = self
            .towers
            .iter()
            .map(|b| i64::from(COST[b.kind]) * i64::from(b.level))
            .sum::<i64>();
        (i64::from(earnings) + i64::from(self.grants) * i64::from(GRANT) - invested)
            .saturating_sub(self.sunk.min(i64::MAX as u64) as i64)
    }
    pub(super) fn max_level(&self) -> u8 {
        3 + self.bonuses[8]
    }
    pub(super) fn record_clear(&mut self, kills: usize) {
        if self.wave <= self.cleared {
            return;
        }
        if self.wave > 1 && !self.breached {
            self.flawless += 1;
        }
        self.cleared = self.wave;
        self.kills_at_clear = kills;
    }
    pub(super) fn reward(&mut self, kills: u32) {
        self.record_clear(kills as usize);
        self.break_time = BREAK;
        self.surge = None;
        self.plan.new_break(self.wave, kills, self.bonuses, self.hp);
    }
    pub(super) fn pick(&mut self, index: usize) {
        if let Some(choices) = self.plan.choices.take() {
            let i = choices[index];
            match i {
                6 => {
                    self.grants = self.grants.saturating_add(1);
                    self.cash = self.cash.saturating_add(GRANT);
                }
                7 => self.hp = (self.hp + 30.).min(100.),
                9 | 10 => self.surge = Some(i),
                _ => self.bonuses[i] += 1,
            }
            self.plan.message(PERKS[i].0);
        }
    }
    pub(super) fn linked(&self, index: usize) -> bool {
        let b = &self.towers[index];
        let mut kinds = 0u16;
        for other in &self.towers {
            if b.base_point().distance_squared(other.base_point()) < 18. * 18. {
                kinds |= 1 << other.kind;
                if kinds.count_ones() >= 3 {
                    return true;
                }
            }
        }
        false
    }
    #[cfg(test)]
    pub(super) fn operate(
        &mut self,
        dt: f32,
        actors: &mut [MiniFrog],
        player: Vec2,
        life: &mut f32,
    ) -> Vec<(u32, f32)> {
        self.operate_at(dt, actors, xyz(player, floor(player)), life)
    }
    pub(super) fn operate_at(
        &mut self,
        dt: f32,
        actors: &mut [MiniFrog],
        player: Vec3,
        life: &mut f32,
    ) -> Vec<(u32, f32)> {
        // Airdrops cross the defenses in the air. Keep them out of ground
        // targeting, including ricochets and one-use transport effects.
        let mut airborne = Vec::new();
        for r in &mut self.runners {
            r.guard.tick(dt, self.relaxed);
            if r.crew.airborne() || r.airborne_cart() {
                airborne.push(r.id);
            }
        }
        let grounded = |f: &MiniFrog| !airborne.contains(&f.id);
        let mut hits = Vec::new();
        let mut hit = |r: &mut Runner, f: &MiniFrog, power, level| {
            let damage = r.tower_damage(power, level, f.max_hp, self.wave, self.relaxed);
            if damage > 0. {
                hits.push((f.id, damage));
            }
        };
        // Select the strongest active field per target before resolving any
        // books, including shots from towers built earlier than the beds.
        let mut pollen = [(0_u8, 0_f32); ACTOR_CAP];
        let charge = if self.surge == Some(9) { 1.5 } else { 1. };
        for b in self.towers.iter_mut().filter(|b| b.kind == 4) {
            b.flash = (b.flash - dt).max(0.);
            if self.command.jammed(b.p) {
                continue;
            }
            let rate = if b.linked {
                1. + self.bonuses[3] as f32 * 0.25
            } else {
                1.
            };
            let mut active = false;
            for (f, best) in actors.iter().zip(&mut pollen) {
                if grounded(f) && b.reaches(f, &self.field) {
                    active = true;
                    if b.level > best.0 || (b.level == best.0 && rate > best.1) {
                        *best = (b.level, rate);
                    }
                }
            }
            b.reload = (b.reload - dt * charge * rate).max(0.);
            if active && b.reload <= 0. {
                b.flash = TRAVEL;
                b.reload = 1.;
            }
        }
        for (f, (level, rate)) in actors.iter().zip(pollen) {
            if let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id)
                && let Some(power) = r.pollinate(level, dt * charge * rate.max(1.))
            {
                hit(r, f, power, level);
            }
        }

        for b in self.towers.iter_mut().filter(|b| !matches!(b.kind, 4 | 9)) {
            let link = if b.linked {
                1. + self.bonuses[3] as f32 * 0.25
            } else {
                1.
            };
            let jammed = self.command.jammed(b.p);
            let lv = b.level as f32;
            let boost = match b.kind {
                2 | 3 => self.bonuses[2],
                _ => 0,
            } as f32;
            if !jammed {
                b.reload = (b.reload - dt * charge * link * (1. + boost * 0.24)).max(0.);
            }
            b.flash = (b.flash - dt).max(0.);
            let base = b.base_point();
            if let Some((id, pos)) = &mut b.shot {
                let target = actors.iter().find(|f| f.id == *id && grounded(f));
                if let Some(target) = target {
                    *pos = target.pos;
                }
                if b.flash <= 0. {
                    let impact = target.map_or_else(|| xyz(*pos, floor(*pos)), |f| f.origin())
                        + Vec3::Y * 0.68;
                    if !book_clear(&self.field, base + Vec3::Y * 1.673, impact) {
                        b.shot = None;
                        continue;
                    }
                    let power = 18. + 8. * lv;
                    if let Some(f) = target
                        && let Some(r) = self.runners.iter_mut().find(|r| r.id == *id)
                    {
                        r.book_impulse(b.level);
                        let direct = power * r.incoming();
                        hit(r, f, direct, b.level);
                    }
                    for f in actors
                        .iter()
                        .filter(|f| {
                            f.id != *id
                                && f.center().distance_squared(impact) < 81.
                                && grounded(f)
                                && self.field.ray_hit(impact, f.center()).is_none()
                        })
                        .take(self.bonuses[1] as usize)
                    {
                        if let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) {
                            r.book_impulse(b.level);
                            let ricochet = power * 0.65 * r.incoming();
                            hit(r, f, ricochet, b.level);
                        }
                    }
                    b.shot = None;
                }
            }
            // A fully upgraded or linked book launcher can recharge before
            // impact. It must not overwrite the projectile already in flight.
            if jammed || b.reload > 0. || b.shot.is_some() {
                continue;
            }
            if b.kind == 7 {
                if player.distance(base) < b.radius() && (*life < 100. || self.hp < 100.) {
                    *life = (*life + 5. + lv * 3.).min(100.);
                    self.hp = (self.hp + lv).min(100.);
                    b.reload = 5.;
                    b.flash = TRAVEL;
                }
                continue;
            }
            if b.kind == 1 {
                if let Some(f) = actors.iter().filter(|f| grounded(f)).fold(
                    None,
                    |best: Option<&MiniFrog>, f| {
                        if best.is_none_or(|prev| {
                            f.pos.distance_squared(approach::GOAL)
                                < prev.pos.distance_squared(approach::GOAL)
                        }) && b.reaches(f, &self.field)
                        {
                            Some(f)
                        } else {
                            best
                        }
                    },
                ) {
                    b.shot = Some((f.id, f.pos));
                    b.flash = TRAVEL;
                    b.reload = 1.46 - 0.23 * lv;
                }
                continue;
            }
            for f in actors.iter_mut() {
                if !grounded(f) || !b.reaches(f, &self.field) {
                    continue;
                }
                let Some(r) = self.runners.iter_mut().find(|r| r.id == f.id) else {
                    continue;
                };
                let cooldown = match b.kind {
                    0 | 10 => {
                        r.slow = r
                            .slow
                            .max((2.2 + 0.4 * lv) * (1. + 0.35 * self.bonuses[0] as f32));
                        if b.kind == 0 && lv >= 3. {
                            r.tower_control(0.13, 0.);
                        }
                        if b.kind == 10 { 3. } else { 1.45 }
                    }
                    2 => {
                        r.tower_control(0.43 + lv * 0.13, 0.);
                        5.
                    }
                    3 => {
                        if !r.attract(f.pos, b.p, b.level) {
                            continue;
                        }
                        6.5
                    }
                    5 => {
                        if b.uses >= 3 + b.level * 2 {
                            break;
                        }
                        // An immune target neither spends a charge nor gets
                        // a fresh assist every frame while the bike is ready.
                        // Do not pin someone running beside the bike rack.
                        // Only crossing the physical line spends a charge.
                        if r.hold_factor() == 0.
                            || b.lift > 0.
                            || !b
                                .solids()
                                .any(|s| s.gap(f.pos) < mini_walls::radius(f.elite) + 0.10)
                        {
                            continue;
                        }
                        r.tower_control(0., 1.4 + lv * 0.4);
                        b.uses += 1;
                        0.7
                    }
                    6 => {
                        if r.tower_control(0., 1. + lv * 0.38) {
                            r.windup = 0.;
                        }
                        4.5
                    }
                    8 => {
                        if !r.transportable() || b.uses > b.level || f.elite {
                            continue;
                        }
                        b.uses += 1;
                        r.capture = 0.;
                        r.windup = 0.;
                        r.recoil = 0.;
                        r.detour.reset(&mut f.pos);
                        r.follow(&mut f.pos, -(17. + lv * 5.));
                        12. - lv
                    }
                    _ => continue,
                };
                b.flash = TRAVEL;
                b.reload = cooldown;
                if matches!(b.kind, 5 | 8) {
                    break;
                }
            }
        }
        hits
    }
}

impl Raid {
    pub(in crate::invasion) fn weapon_bonus(&self) -> f32 {
        self.sortie
            .as_ref()
            .and_then(|s| s.defense.as_ref())
            .map_or(1., |d| {
                1. + d.bonuses[4] as f32 * 0.2 + if d.surge == Some(10) { 0.75 } else { 0. }
            })
    }
}
