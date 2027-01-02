//! One logical hit grid for the overhead controls and their labels.
use self::Action::*;
use super::{
    plan::{Action, CATALOG, Plan},
    works::*,
    *,
};
use crate::overlay::{CORAL, Hud, Layout, MINT, MUTED, Mark, NIGHT, PAPER, SKY, SUN, tint};
const PLUM: u32 = 0xc5aeff;
const ICE: u32 = 0x75f0ed;
const SECTION: [u32; 4] = [SKY, PLUM, SUN, MINT];
const LEFT: f32 = 30.;
const WIDTH: f32 = 274.;
const PAIR: f32 = (WIDTH - 8.) * 0.5;

// Work in projected HUD units so zoom, deck height and screen size all
// affect legibility. Only scan adjacent cells, even with hundreds of towers.
#[derive(Default)]
struct MarkerGrid(std::collections::HashMap<(i32, i32), Vec<Vec2>>);

impl MarkerGrid {
    fn cell(a: Vec2) -> (i32, i32) {
        ((a.x / 36.).floor() as i32, (a.y / 36.).floor() as i32)
    }

    fn insert(&mut self, a: Vec2) {
        self.0.entry(Self::cell(a)).or_default().push(a);
    }

    fn spacing(&self, a: Vec2) -> f32 {
        let (x, y) = Self::cell(a);
        let mut spacing = 36_f32;
        let mut skipped_self = false;
        for j in y - 1..=y + 1 {
            for i in x - 1..=x + 1 {
                let Some(nearby) = self.0.get(&(i, j)) else {
                    continue;
                };
                for &b in nearby {
                    if a == b && !skipped_self {
                        skipped_self = true;
                        continue;
                    }
                    spacing = spacing.min((a - b).abs().max_element());
                    if spacing < 15. {
                        return spacing;
                    }
                }
            }
        }
        spacing
    }
}

fn row_top(row: usize) -> f32 {
    122. + 80. * row as f32
}

fn panel_bottom(selected: bool) -> f32 {
    if selected { 590. } else { 542. }
}
const PAL: [u32; 11] = [
    SUN, SKY, MINT, PLUM, 0xff9c9f, SUN, CORAL, MINT, SKY, PLUM, SKY,
];
const ICON: [Mark; 11] = [
    Mark::Twin,
    Mark::Book,
    Mark::Wave,
    Mark::Talk,
    Mark::Star,
    Mark::Bike,
    Mark::Hand,
    Mark::Plus,
    Mark::Campus,
    Mark::Car,
    Mark::Shield,
];

// Match the HUD's 24-unit line icons. At map scale use the simpler marks.
fn blueprint_icon(ui: &Hud<'_>, kind: usize, x: f32, y: f32, col: u32) {
    let k = ui.layout.k;
    let path = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            let [(a, b), (u, v)] = [pair[0], pair[1]];
            draw_line(
                (x + a) * k,
                (y + b) * k,
                (x + u) * k,
                (y + v) * k,
                (1.8 * k).max(1.),
                c(col),
            );
        }
    };
    match kind {
        0 => {
            path(&[(1., 17.), (5., 12.), (19., 12.), (23., 17.), (1., 17.)]);
            for dx in [7., 12., 17.] {
                path(&[(dx - 1., 17.), (dx + 1., 12.)]);
            }
            path(&[(7., 8.), (12., 4.), (17., 8.)]);
        }
        3 => {
            path(&[
                (3., 9.),
                (8., 9.),
                (14., 4.),
                (14., 20.),
                (8., 15.),
                (3., 15.),
                (3., 9.),
            ]);
            path(&[(17., 9.), (18., 12.), (17., 15.)]);
            path(&[(20., 6.), (22., 12.), (20., 18.)]);
        }
        4 => {
            for i in 0..5 {
                let at =
                    pt(x + 12., y + 12.) + Vec2::from_angle(TAU * i as f32 / 5. - PI * 0.5) * 6.4;
                draw_circle_lines(at.x * k, at.y * k, 4. * k, 2.6 * k, c(col));
            }
            draw_circle((x + 12.) * k, (y + 12.) * k, 1.7 * k, c(col));
        }
        9 => {
            path(&[
                (1., 5.),
                (20., 5.),
                (23., 12.),
                (23., 17.),
                (2., 17.),
                (2., 5.),
            ]);
            path(&[(2., 12.), (23., 12.)]);
            for dx in [6., 11., 16.] {
                path(&[(dx, 5.), (dx, 12.)]);
            }
            for dx in [6., 18.] {
                draw_circle((x + dx) * k, (y + 18.) * k, 2.6 * k, c(col));
            }
        }
        _ => ui.icon(ICON[kind], x, y, 24., col),
    }
}

impl Defense {
    pub(super) fn hud_area(&self, l: Layout, m: Vec2) -> bool {
        (m.x < LEFT + WIDTH + 18. && m.y < panel_bottom(self.plan.selected.is_some()))
            || (m.x > l.w - 265.
                && m.y
                    < if self.repair_quote() > 0 {
                        if self.cleared >= 20 { 304. } else { 254. }
                    } else if self.cleared >= 20 {
                        258.
                    } else {
                        225.
                    })
            || m.y > l.h - 84.
    }
    pub(super) fn buttons(&self, l: Layout, touch: bool) -> Vec<(Rect, Action)> {
        let mut v = vec![(Rect::new(l.w - 166., l.h - 62., 146., 42.), Cash)];
        if self.plan.choices.is_some() {
            for i in 0..3 {
                v.push((
                    Rect::new(
                        l.w * 0.5 - 415. + i as f32 * 282.,
                        l.h * 0.5 - 75.,
                        266.,
                        172.,
                    ),
                    Card(i),
                ));
            }
            return v;
        }
        if self.cleared >= 20 {
            v.push((Rect::new(l.w - 238., 205., 205., 42.), Counter));
        }
        if self.repair_quote() > 0 {
            let y = if self.cleared >= 20 { 255. } else { 205. };
            v.push((Rect::new(l.w - 238., y, 205., 42.), Repair));
        }
        if self.plan.bike_menu() {
            use row::Mode::*;
            for (i, mode) in [Full, Segment, Single].into_iter().enumerate() {
                v.push((
                    Rect::new(l.w * 0.5 - 168. + i as f32 * 114., 65., 108., 38.),
                    BikeMode(mode),
                ));
            }
            if self.plan.drawing_row() {
                v.push((
                    Rect::new(l.w * 0.5 + 100., l.h - 130., 119., 44.),
                    if self.plan.row.end.is_some() {
                        BuildRow
                    } else {
                        Deselect
                    },
                ));
            }
        } else if self.field.panels().next().is_some() {
            v.push((Rect::new(l.w * 0.5 - 85., 65., 170., 38.), Cover));
        }
        for (row, (_, pair)) in CATALOG.iter().enumerate() {
            for (col, &kind) in pair.iter().enumerate() {
                v.push((
                    Rect::new(LEFT + col as f32 * (PAIR + 8.), row_top(row), PAIR, 51.),
                    Kind(kind),
                ));
            }
        }
        for i in 0..3 {
            v.push((
                Rect::new(l.w * 0.5 - 168. + i as f32 * 114., 20., 108., 38.),
                Focus(i),
            ));
        }
        // Even at the minimum height the zoom pair starts 10 px below the
        // combined counterattack and repair rows. Keep it fixed as towers heal.
        let zoom_y = (l.h * 0.5).max(352.);
        v.extend([
            (Rect::new(l.w - 238., 139., 205., 50.), Start),
            (Rect::new(l.w - 66., zoom_y - 45., 44., 42.), Zoom(true)),
            (Rect::new(l.w - 66., zoom_y + 4., 44., 42.), Zoom(false)),
            (
                Rect::new(
                    LEFT,
                    488.,
                    if self.plan.selected.is_some() {
                        PAIR
                    } else {
                        WIDTH
                    },
                    42.,
                ),
                Rotate,
            ),
        ]);
        if self.plan.selected.is_some() {
            v.extend([
                (Rect::new(LEFT + PAIR + 8., 488., PAIR, 42.), Upgrade),
                (Rect::new(LEFT, 538., 78., 40.), Move),
                (Rect::new(116., 538., 112., 40.), Sell),
                (Rect::new(236., 538., 68., 40.), Deselect),
            ]);
        }
        if touch {
            let width = (l.w - 224.) / 3.;
            for i in 0..3 {
                let left = 18. + i as f32 * (width + 12.);
                v.push((Rect::new(left, l.h - 62., width, 42.), Quick(i)));
            }
        }
        v
    }
    pub(in crate::invasion::extraction) fn plan_hud(
        &self,
        base: &Hud<'_>,
        player: Vec2,
        value: u32,
    ) {
        let l = Plan::layout();
        let ui = Hud {
            font: base.font,
            layout: l,
        };
        let p = &self.plan;
        let (x, y) = (l.w * 0.5, l.h * 0.5);
        if p.lift < 1. || p.returning {
            ui.tile(
                0.,
                0.,
                l.w,
                l.h,
                0.,
                tint(NIGHT, (p.lift * PI).sin().max(0.) * 0.76),
            );
            ui.center(
                if p.returning {
                    "返回防线"
                } else {
                    "本波守住  /  正在展开部署视野"
                },
                x,
                y,
                26.,
                PAPER,
                580.,
            );
            return;
        }
        let mouse = Vec2::from(mouse_position()) / l.k;
        let wave = self.wave.saturating_add(1);
        let draft = p.choices.is_some();
        let touch = crate::controls::touch_screen();
        ui.tile(
            0.,
            0.,
            l.w,
            l.h,
            0.,
            tint(NIGHT, if draft { 0.70 } else { 0.18 }),
        );
        if draft {
            ui.center(
                &format!(
                    "{}    守住 {} 波    {} 分    过波 +{}",
                    if self.relaxed {
                        "轻松守馆"
                    } else {
                        "标准守馆"
                    },
                    self.cleared,
                    self.score(self.kills_at_clear).points(),
                    self.wave_reward(),
                ),
                x,
                y - 205.,
                19.,
                MINT,
                620.,
            );
            ui.center(
                &format!(
                    "本局收益 +{}    净额 {:+}    仓库余额 {}",
                    value,
                    self.net(value),
                    self.cash,
                ),
                x,
                y - 174.,
                17.,
                SUN,
                680.,
            );
            ui.center("选择本局强化", x, y - 123., 37., PAPER, 560.);
            ui.center(
                "从第二波起，整波控制权未减少计为完美防守",
                x,
                y + 136.,
                18.,
                PAPER,
                600.,
            );
            ui.center(
                "本波奖励已入仓。建造和搜打撤共用余额，回收扣维修费",
                x,
                y + 166.,
                16.,
                MUTED,
                600.,
            );
        } else {
            self.overlay(&ui, player);
            let selected = p.selected.map(|i| &self.towers[i]);
            let kind = p.kind;
            ui.surface(
                16.,
                16.,
                WIDTH + 28.,
                panel_bottom(selected.is_some()) - 16.,
            );
            ui.icon(Mark::Campus, LEFT, 29., 25., ICE);
            ui.text("防线部署", 64., 51., 23., PAPER);
            ui.line(
                &format!("余额  {}", self.cash),
                pt(176., 49.),
                18.,
                SUN,
                128.,
                false,
            );
            ui.line(
                &format!("控制权 {:.0}%", self.hp),
                pt(LEFT, 77.),
                15.,
                PAPER,
                132.,
                false,
            );
            ui.line(
                &format!("工事 {} 座", self.towers.len()),
                pt(192., 77.),
                15.,
                MUTED,
                112.,
                false,
            );
            ui.meter(
                LEFT,
                86.,
                WIDTH,
                4.,
                self.hp * 0.01,
                if self.hp <= 30. { CORAL } else { ICE },
            );
            for (row, &(title, _)) in CATALOG.iter().enumerate() {
                let y = row_top(row);
                ui.line(title, pt(LEFT, y - 7.), 15., SECTION[row], 38., false);
                ui.tile(
                    LEFT + 40.,
                    y - 12.,
                    WIDTH - 40.,
                    1.,
                    0.,
                    tint(SECTION[row], 0.30),
                );
            }
            ui.tile(LEFT, 425., WIDTH, 1., 0., tint(PAPER, 0.18));
            ui.line(
                if p.editing_cover {
                    "移动掩体"
                } else {
                    NAMES[kind]
                },
                pt(LEFT, 451.),
                19.,
                ICE,
                133.,
                false,
            );
            if let Some(i) = p.selected {
                ui.line(
                    &format!(
                        "Lv.{} {} {}",
                        self.towers[i].level,
                        if self.towers[i].lift > 0. {
                            "高台"
                        } else {
                            ""
                        },
                        if self.bonuses[3] > 0 && self.linked(i) {
                            "联动"
                        } else {
                            ""
                        }
                    ),
                    pt(173., 451.),
                    16.,
                    MINT,
                    131.,
                    false,
                );
            }
            if let Some(b) = selected.filter(|b| b.wear > 0.) {
                ui.line(
                    &format!(
                        "耐久 {:.0}%    维修 {} 元",
                        b.integrity() * 100.,
                        b.repair_cost()
                    ),
                    pt(LEFT, 474.),
                    15.,
                    SUN,
                    WIDTH,
                    false,
                );
            } else {
                ui.line(
                    if p.editing_cover {
                        "收回未放工事的掩体，点空地放下"
                    } else if p.drawing_row() {
                        "自动接上掩体，只收空地费用"
                    } else {
                        HELP[kind]
                    },
                    pt(LEFT, 474.),
                    15.,
                    PAPER,
                    WIDTH,
                    false,
                );
            }
            if selected.is_none() {
                ui.center(
                    if p.editing_cover {
                        "掩体模式"
                    } else if p.drawing_row() {
                        "自动布防"
                    } else if kind == 9 {
                        "仅广场地面"
                    } else if p.armed {
                        "可重叠部署"
                    } else {
                        "点地图部署"
                    },
                    249.,
                    451.,
                    14.,
                    if p.armed { MINT } else { MUTED },
                    106.,
                );
            }
            let a = l.w - 252.;
            ui.surface(a, 16., 234., 188.);
            ui.line(
                &if self.relaxed {
                    let side = ["西路", "东路"][Self::first_lane(wave)];
                    format!("第 {wave} 波  /  {side}先来")
                } else {
                    format!("下一波   /   {wave}")
                },
                pt(a + 18., 45.),
                18.,
                MUTED,
                196.,
                false,
            );
            ui.line(
                Self::theme(wave),
                pt(a + 18., 76.),
                26.,
                if wave.is_multiple_of(5) { CORAL } else { PAPER },
                195.,
                false,
            );
            ui.line(
                &format!(
                    "预计 {} 只    {} 分",
                    Self::count_for(wave),
                    self.score(self.kills_at_clear).points(),
                ),
                pt(a + 18., 100.),
                16.,
                MINT,
                199.,
                false,
            );
            ui.line(
                &format!("收益 +{}    净额 {:+}", value, self.net(value)),
                pt(a + 18., 123.),
                16.,
                SUN,
                199.,
                false,
            );
            if !touch {
                ui.surface(18., l.h - 62., l.w - 200., 42.);
                ui.center("拖空地或 WASD 移动   滚轮缩放   右键转向   拖工事换位   连点切换重叠工事   4 / 5 / 6 快建",(l.w-164.)*0.5,l.h-35.,16.,PAPER,l.w-238.);
            }
            let hint = if p.timer > 0. {
                Some(p.notice)
            } else if p.editing_cover {
                Some(if p.spare.is_some() {
                    "点空地放下 · 点其他掩体收回"
                } else {
                    "点黄色掩体收回 · 再点空地放下"
                })
            } else if p
                .ghost
                .is_some_and(|(at, valid)| valid && self.lift_at(at) > 0.)
            {
                Some("高台部署 · 旋转或移动可调整位置")
            } else if p.moving {
                Some("点地图换位 · 移动免费")
            } else if p.kind == 9 && p.selected.is_none() {
                Some("车站请放在博学广场地面")
            } else if p.armed {
                Some("点地图部署 · 可叠放在已有工事上")
            } else if touch && p.selected.is_some() && p.ghost.is_none() {
                Some("拖动换位 · 再点同处切换工事")
            } else {
                None
            };
            if p.drawing_row() {
                let r = &p.row;
                let guide = if r.mode == row::Mode::Full {
                    "点选防线位置"
                } else if r.start.is_none() {
                    "点选起点"
                } else {
                    "点选终点"
                };
                let label = match &r.quote {
                    Some(q) if !q.sites.is_empty() => format!(
                        "{}   {} 座  /  {} 元",
                        q.error
                            .unwrap_or(if r.end.is_some() { "已选" } else { guide }),
                        q.sites.len(),
                        q.price()
                    ),
                    Some(q) => q.error.unwrap_or(guide).to_string(),
                    None if p.timer > 0. => p.notice.to_string(),
                    _ => guide.to_string(),
                };
                let col = if r.quote.as_ref().is_some_and(|q| q.error.is_some()) {
                    CORAL
                } else {
                    SUN
                };
                ui.tile(x - 219., l.h - 130., 312., 44., 10., tint(NIGHT, 0.96));
                ui.center(&label, x - 63., l.h - 102., 17., col, 295.);
            } else if let Some(text) = hint {
                ui.tile(x - 148., l.h - 126., 296., 42., 10., tint(NIGHT, 0.94));
                ui.center(text, x, l.h - 98., 18., SUN, 275.);
            }
        }
        for (rect, action) in self.buttons(l, touch) {
            let Rect { x, y, w, h } = rect;
            let hover = rect.contains(mouse);
            match action {
                Card(i) => {
                    let n = p.choices.unwrap()[i];
                    let color = [MINT, SUN, PLUM][i];
                    ui.surface(x, y, w, h);
                    ui.tile(
                        x + 1.,
                        y + 1.,
                        w - 2.,
                        h - 2.,
                        13.,
                        tint(color, if hover { 0.21 } else { 0.04 }),
                    );
                    ui.tile(x + 20., y + 1., w - 40., 4., 2., c(color));
                    ui.icon(
                        [Mark::Bolt, Mark::Star, Mark::Shield][i],
                        x + 20.,
                        y + 23.,
                        29.,
                        color,
                    );
                    ui.text(&format!("0{}", i + 1), x + w - 46., y + 43., 18., color);
                    ui.line(PERKS[n].0, pt(x + 19., y + 91.), 25., PAPER, w - 32., false);
                    ui.line(
                        PERKS[n].1,
                        pt(x + 19., y + 128.),
                        16.,
                        color,
                        w - 32.,
                        false,
                    );
                    ui.line(
                        if n == 6 || n == 7 {
                            "即时生效"
                        } else if n >= 9 {
                            "仅限下一波"
                        } else {
                            "本局持续"
                        },
                        pt(x + 19., y + 153.),
                        13.,
                        MUTED,
                        w - 32.,
                        false,
                    );
                }
                Quick(slot) => {
                    let (kind, count) = plan::PRESETS[slot];
                    let price = count as u32 * COST[kind];
                    let label = ["双路减速带", "双路还书机", "大厅音响"][slot];
                    ui.surface(x, y, w, h);
                    ui.icon(ICON[kind], x + 16., y + 11., 20., PAL[kind]);
                    ui.center(
                        &format!("快建  {label}    {price} 元"),
                        x + w * 0.5 + 10.,
                        y + 27.,
                        18.,
                        if self.cash >= price { PAPER } else { CORAL },
                        w - 72.,
                    );
                }
                Kind(k) => {
                    let active = p.kind == k && p.selected.is_none() && !p.editing_cover;
                    let col = if active { ICE } else { PAL[k] };
                    if active {
                        ui.tile(x, y, w, h, 8., c(ICE));
                        ui.tile(x + 1.5, y + 1.5, w - 3., h - 3., 7., c(0x124653));
                    } else {
                        ui.tile(x, y, w, h, 8., tint(SKY, if hover { 0.24 } else { 0.10 }));
                    }
                    blueprint_icon(&ui, k, x + 9., y + 13., col);
                    ui.line(
                        NAMES[k],
                        pt(x + 41., y + 22.),
                        16.,
                        if active { ICE } else { PAPER },
                        w - 47.,
                        false,
                    );
                    ui.line(
                        &format!("{} 元", COST[k]),
                        pt(x + 41., y + 41.),
                        14.,
                        if COST[k] <= self.cash { SUN } else { CORAL },
                        w - 48.,
                        false,
                    );
                }
                _ => {
                    let price;
                    let label = match action {
                        Cash => {
                            if p.confirm {
                                "确认结算离场"
                            } else {
                                "结算离场"
                            }
                        }
                        Start if touch => "下一波",
                        Start => "下一波   Enter",
                        Counter if p.confirm_counter => "确认决战 · 结束守馆",
                        Counter => "反攻博学主楼",
                        Rotate if touch => "旋转",
                        BikeMode(mode) => match mode {
                            row::Mode::Full => "整排",
                            row::Mode::Segment => "两点连线",
                            row::Mode::Single => "单座",
                        },
                        BuildRow if p.row.quote.as_ref().is_some_and(|q| q.error.is_some()) => {
                            "调整位置"
                        }
                        BuildRow => "确认部署",
                        Rotate => "旋转   R",
                        Cover => {
                            let count = self.field.panels().filter(|(_, p)| p.is_none()).count();
                            let title = if p.editing_cover {
                                "结束掩体调整"
                            } else {
                                "移动掩体"
                            };
                            price = format!("{title}  ·  库存 {count}");
                            &price
                        }
                        Upgrade => {
                            price = format!("升级   {} 元", COST[p.kind]);
                            &price
                        }
                        Sell => {
                            price = format!("回收 +{}", self.towers[p.selected.unwrap()].refund());
                            &price
                        }
                        Repair => {
                            let scope = if p.selected.is_some() {
                                "维修选中"
                            } else {
                                "全部维修"
                            };
                            price = format!("{scope}   {} 元", self.repair_quote());
                            &price
                        }
                        Move if p.moving => "移动中",
                        Move => "移动",
                        Deselect => "取消",
                        Focus(i) => ["博学广场", "北门平台", "馆内中庭"][i],
                        Zoom(q) => {
                            if q {
                                "+"
                            } else {
                                "-"
                            }
                        }
                        _ => unreachable!(),
                    };
                    let main = matches!(action, Start | Upgrade)
                        || (action == BuildRow
                            && p.row.quote.as_ref().is_some_and(|q| q.error.is_none()))
                        || action == BikeMode(p.row.mode)
                        || (action == Move && p.moving)
                        || (action == Cover && p.editing_cover);
                    let bg = if main {
                        ICE
                    } else if action == Repair {
                        SUN
                    } else if matches!(action, Move | Deselect | Sell | Rotate) {
                        0x243d54
                    } else if action == Cash && p.confirm || action == Counter && p.confirm_counter
                    {
                        CORAL
                    } else {
                        NIGHT
                    };
                    ui.tile(x, y, w, h, 9., tint(bg, 0.96));
                    if hover {
                        ui.tile(x, y, w, h, 9., tint(PAPER, 0.18));
                    }
                    ui.center(
                        label,
                        x + w * 0.5,
                        y + h * 0.5 + 6.,
                        if main { 19. } else { 16. },
                        if main || action == Repair {
                            NIGHT
                        } else if action == Sell {
                            SUN
                        } else {
                            PAPER
                        },
                        w - 10.,
                    );
                }
            }
        }
    }

    fn overlay(&self, ui: &Hud<'_>, player: Vec2) {
        let p = &self.plan;
        let l = ui.layout;
        let screen = |pos| p.project(pos, l) * l.k;
        let line = |a: Vec2, b: Vec2, w: f32, color, alpha| {
            draw_line(a.x, a.y, b.x, b.y, w * l.k, tint(color, alpha))
        };
        // Platforms and movable covers are marked at the height where
        // tapping will place a tower. The ground projection drifts at zoom.
        let outline = |at: Vec2, half: Vec2, top: f32, col, active: bool| {
            let x = Vec2::X * half.x;
            let z = Vec2::Y * half.y;
            let corners =
                [-x - z, x - z, x + z, -x + z].map(|off| p.project_at(at + off, top, l) * l.k);
            for i in 0..4 {
                line(
                    corners[i],
                    corners[(i + 1) % 4],
                    if active { 3. } else { 1.4 },
                    col,
                    if active { 0.98 } else { 0.66 },
                );
            }
            if active {
                draw_triangle(corners[0], corners[1], corners[2], tint(col, 0.23));
                draw_triangle(corners[0], corners[2], corners[3], tint(col, 0.23));
            }
        };
        for s in self
            .field
            .footprints()
            .filter(|s| self.field.support(s.p).is_some())
        {
            let panel = self.field.panels().find(|(_, pos)| *pos == Some(s.p));
            if !p.editing_cover {
                outline(s.p, s.radius, s.top, MINT, false);
            } else if let Some((id, _)) = panel {
                outline(s.p, s.radius, s.top, SUN, true);
                let q = p.project_at(s.p, s.top, l);
                ui.tile(q.x - 14., q.y - 14., 28., 28., 8., c(SUN));
                ui.center(&(id + 1).to_string(), q.x, q.y + 6., 16., NIGHT, 24.);
            }
        }
        if p.editing_cover
            && let (Some(id), Some((at, valid))) = (p.spare, p.ghost)
        {
            outline(
                at,
                self.field.panel_half(id),
                floor(at),
                if valid { MINT } else { CORAL },
                true,
            );
        }
        for lane in 0..2 {
            if self.wave.saturating_add(1) >= if self.relaxed { 6 } else { 4 } {
                for branch in 1..approach::ROUTES {
                    let path = self.flow_preview(lane, branch);
                    for leg in path
                        .windows(2)
                        .filter(|v| v[0].y >= -181. && v[1].y <= -79.5)
                    {
                        let (a, b) = (screen(leg[0]), screen(leg[1]));
                        let count = ((b - a).length() / (12. * l.k)).ceil().max(1.);
                        for n in 0..count as usize {
                            line(
                                a.lerp(b, n as f32 / count),
                                a.lerp(b, (n as f32 + 0.56) / count),
                                1.8,
                                SUN,
                                0.88,
                            );
                        }
                    }
                }
            }
            let mut until_arrow = 8.;
            for leg in self.flow_preview(lane, 0).windows(2) {
                let start = screen(leg[0]);
                let end = screen(leg[1]);
                line(start, end, 5., NIGHT, 0.5);
                line(start, end, 2.6, CORAL, 0.94);
                let length = leg[0].distance(leg[1]);
                while until_arrow < length {
                    let end = start.lerp(end, until_arrow / length);
                    let dir = (end - start).normalize_or_zero() * l.k;
                    let a = end - dir * 10.;
                    draw_triangle(
                        end + dir * 2.,
                        a - dir.perp() * 5.,
                        a + dir.perp() * 5.,
                        c(0xffdec0),
                    );
                    until_arrow += 12.;
                }
                until_arrow -= length;
            }
        }
        for (pos, label, col) in [(approach::GOAL, "守卫目标", MINT), (player, "你", SKY)] {
            let a = p.project(pos, l);
            ui.tile(a.x - 34., a.y - 14., 68., 27., 8., tint(NIGHT, 0.91));
            ui.center(label, a.x, a.y + 5., 14., col, 60.);
        }
        let preview = |b: &Tower, valid: bool| {
            let color = if valid { MINT } else { CORAL };
            let top = floor(b.p) + b.lift;
            let anchor = |at| p.project_at(at, top, l) * l.k;
            let center = anchor(b.p);
            let dir = pt(b.yaw.sin(), b.yaw.cos());
            let r = b.radius();
            let mut prev = center;
            // The shuttle departs from the nearest passable ground.
            // Preview the sign and its facing, without a static area circle.
            let samples = if b.kind == 9 { 0 } else { 49 };
            for j in 0..samples {
                let t = j as f32 / 48.;
                let a = if b.kind == 2 {
                    (t - 0.5) * 1.64
                } else {
                    t * TAU
                };
                let radial = dir * a.cos() + dir.perp() * a.sin();
                let range = if b.kind == 0 {
                    (1.65 / a.cos().abs()).min(5.4 / a.sin().abs())
                } else {
                    r
                };
                let end = screen(b.p + radial * range);
                if j != 0 {
                    draw_triangle(center, prev, end, tint(color, 0.14));
                }
                if j != 0 || b.kind == 2 {
                    line(prev, end, 2., color, 0.92);
                }
                prev = end;
            }
            if b.kind == 2 {
                line(prev, center, 2., color, 0.92);
            }
            let arrow = anchor(b.p + dir * 3.);
            let v = (arrow - center).normalize_or_zero() * l.k;
            line(center, arrow, 3., color, 1.);
            draw_triangle(
                arrow + v * 6.,
                arrow - v * 3. + v.perp() * 5.,
                arrow - v * 3. - v.perp() * 5.,
                c(color),
            );
            let half = half_width(b.kind);
            line(
                anchor(b.p + dir.perp() * half),
                anchor(b.p - dir.perp() * half),
                7.,
                color,
                1.,
            );
        };
        let center = |b: &Tower| p.project_at(b.p, floor(b.p) + b.lift, l);
        let mut grid = MarkerGrid::default();
        let mut markers = Vec::new();
        for (i, b) in self.towers.iter().enumerate() {
            if p.selected == Some(i) || (p.editing_cover && b.lift != 0.) {
                continue;
            }
            if b.kind == row::BIKE && b.lift == 0. && p.altitude > 80. {
                let v = Vec2::from_angle(-b.yaw) * (row::HALF - 0.03);
                let (a, z) = (screen(b.p - v), screen(b.p + v));
                line(a, z, 9., NIGHT, 0.97);
                line(a, z, 5., if b.wear > 0. { CORAL } else { SUN }, 1.);
                continue;
            }
            let a = center(b);
            if a.x > -17. && a.x < l.w + 17. && a.y > -15. && a.y < l.h + 15. {
                grid.insert(a);
                markers.push((b, a));
            }
        }
        let marker = |b: &Tower, a: Vec2, color| {
            ui.tile(a.x - 17., a.y - 15., 34., 30., 8., c(NIGHT));
            ui.icon(ICON[b.kind], a.x - 13., a.y - 8., 16., color);
            ui.text(&b.level.to_string(), a.x + 4., a.y + 6., 14., color);
            if b.wear > 0. {
                ui.meter(
                    a.x - 13.,
                    a.y + 10.,
                    26.,
                    3.,
                    b.integrity(),
                    if b.integrity() < 0.4 { CORAL } else { SUN },
                );
            }
        };
        // Keep the original click targets. The active layer always renders
        // last with its full level, durability and overlap cycling hint.
        for (b, a) in markers {
            let gap = grid.spacing(a);
            let color = PAL[b.kind];
            let damage = if b.integrity() < 0.4 { CORAL } else { SUN };
            if gap < 15. {
                let q = a * l.k;
                draw_circle(q.x, q.y, 5. * l.k, c(NIGHT));
                draw_circle(q.x, q.y, 3. * l.k, c(color));
                if b.wear > 0. {
                    draw_circle_lines(q.x, q.y, 4.6 * l.k, 1.4 * l.k, c(damage));
                }
            } else if gap < 36. {
                let r = ((gap - 1.) * 0.5).min(11.);
                ui.tile(a.x - r, a.y - r, 2. * r, 2. * r, r * 0.45, c(NIGHT));
                let s = r * 0.72;
                ui.icon(ICON[b.kind], a.x - s, a.y - s, 2. * s, color);
                if b.wear > 0. {
                    ui.meter(a.x - s, a.y + r - 3., 2. * s, 2., b.integrity(), damage);
                }
            } else {
                marker(b, a, color);
            }
        }
        if p.drawing_row() {
            if let Some(a) = p.row.start {
                let pt = screen(a);
                draw_circle(pt.x, pt.y, 7. * l.k, c(SUN));
            }
            if let Some(q) = &p.row.quote {
                let col = if q.error.is_some() { CORAL } else { MINT };
                let v = Vec2::from_angle(-q.yaw) * (row::HALF - 0.06);
                line(screen(q.a), screen(q.b), 2., SUN, 0.7);
                for &site in &q.sites {
                    let (a, b) = (screen(site - v), screen(site + v));
                    line(a, b, 11., NIGHT, 0.9);
                    line(a, b, 7., col, 0.96);
                    let m = screen(site);
                    draw_circle(m.x, m.y, 1.7 * l.k, c(NIGHT));
                }
                for pt in [screen(q.a), screen(q.b)] {
                    draw_circle(pt.x, pt.y, 6. * l.k, c(NIGHT));
                    draw_circle(pt.x, pt.y, 4. * l.k, c(col));
                }
            }
            return;
        }
        if p.editing_cover {
            return;
        }
        if let Some(i) = p.selected {
            let b = &self.towers[i];
            if let Some((pos, ok)) = p.ghost {
                let mut ghost = Tower::new(b.kind, pos, b.yaw);
                ghost.level = b.level;
                ghost.lift = self.lift_at(pos);
                ghost.wear = b.wear;
                let col = if ok { MINT } else { CORAL };
                line(
                    p.project_at(b.p, floor(b.p) + b.lift, l) * l.k,
                    p.project_at(pos, floor(pos) + ghost.lift, l) * l.k,
                    2.,
                    col,
                    0.8,
                );
                preview(&ghost, ok);
                marker(&ghost, center(&ghost), col);
            } else {
                preview(b, true);
                let a = center(b);
                marker(b, a, MINT);
                let count = self
                    .towers
                    .iter()
                    .filter(|t| {
                        p.project_at(t.p, floor(t.p) + t.lift, l)
                            .distance_squared(a)
                            < 18. * 18.
                    })
                    .count();
                if count > 1 {
                    ui.tile(a.x - 46., a.y - 43., 92., 23., 6., tint(NIGHT, 0.95));
                    ui.center(
                        &format!("{} 座 · 点切换", count),
                        a.x,
                        a.y - 27.,
                        13.,
                        MINT,
                        86.,
                    );
                }
            }
        } else if let Some((pos, ok)) = p.ghost {
            let mut ghost = Tower::new(p.kind, pos, p.turn);
            ghost.lift = self.lift_at(pos);
            preview(&ghost, ok);
        }
    }
}

#[test]
fn marker_spacing_handles_cell_edges_and_stacked_towers() {
    let mut grid = MarkerGrid::default();
    let at = pt(35., 35.);
    grid.insert(at);
    assert_eq!(grid.spacing(at), 36.);
    grid.insert(pt(54., 55.));
    assert_eq!(grid.spacing(at), 20.);
    grid.insert(pt(37., 37.));
    assert!(grid.spacing(at) < 15.);
    grid.insert(at);
    assert_eq!(grid.spacing(at), 0.);
}
