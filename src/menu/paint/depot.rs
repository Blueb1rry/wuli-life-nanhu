//! The equipment room shares a single layout for pointer input and drawing.
use super::*;
mod fitting;
mod studio;
mod trim;
use fitting::{Fitting, Look, count};
use studio::Studio;
use trim::*;
const RULE: u32 = 0x2a4458;
const FIT: Rect = Rect::new(710., 318., 300., 45.);
#[derive(Clone, Copy, Default)]
struct InputState {
    local: Vec2,
    click: bool,
    down: bool,
    wheel: f32,
    compare: bool,
    dt: f32,
}
use crate::armory::{FIELD_GUNS, GUNS, ITEMS, KNIVES, PRICE, STEP, blade_price, slot};

const MINT: u32 = 0x72e7dc;
const DIM: u32 = 0xa7c1cf;
const INK: u32 = 0x0b2231;
const TILE: u32 = 0x20394d;
const TABS: [&str; 4] = ["我的仓库", "枪械", "近战", "外观搭配"];
const FIREARMS: usize = 1;

const BLADES: usize = 2;
const OUTFITS: usize = 3;
const BACK: Rect = Rect::new(880., 22., 154., 46.);
const EQUIP: Rect = Rect::new(521., 470., 210., 58.);
const BUY: Rect = Rect::new(744., 470., 265., 58.);
const OPEN: Rect = Rect::new(748., 474., 262., 53.);
const PREV: Rect = Rect::new(24., 525., 122., 46.);
const NEXT: Rect = Rect::new(350., 525., 122., 46.);
const WIDTH: f32 = 1058.;
const HEIGHT: f32 = 656.;
const SIZE: usize = 5;
fn frame() -> Layout {
    let (w, h) = (screen_width(), screen_height());
    let scale = (w / (WIDTH + 38.)).min(h / (HEIGHT + 30.));
    Layout {
        scale,
        w,
        h,
        origin: pt((w - WIDTH * scale) * 0.5, (h - HEIGHT * scale) * 0.5),
    }
}
fn tab(i: usize) -> Rect {
    let width = (WIDTH - 48.) / TABS.len() as f32;
    Rect::new(24. + i as f32 * width, 81., width, 52.)
}
fn line_item(section: usize, i: usize) -> Rect {
    let pitch = if section == FIREARMS { 105. } else { 73. };
    Rect::new(24., 157. + i as f32 * pitch, 448., pitch - 8.)
}
fn toggle(i: usize) -> Rect {
    Rect::new(382., 193. + i as f32 * 64., 116., 45.)
}
fn switch(i: usize) -> Rect {
    Rect::new(512., 193. + i as f32 * 64., 148., 45.)
}
fn less(i: usize) -> Rect {
    Rect::new(376., 359. + i as f32 * 68., 44., 45.)
}
fn more(i: usize) -> Rect {
    Rect::new(465., 359. + i as f32 * 68., 44., 45.)
}
fn buy_item(i: usize) -> Rect {
    Rect::new(521., 359. + i as f32 * 68., 139., 45.)
}
const KNIFE: Rect = Rect::new(710., 267., 300., 44.);
fn center(l: &Layout, f: &Font, name: &str, x: f32, y: f32, px: f32, col: u32) {
    l.text(
        f,
        name,
        x - text_width(f, name, 36) * px / 72.,
        y,
        px,
        c(col),
    );
}
fn button(l: &Layout, f: &Font, r: Rect, label: &str, fill: u32) {
    // Separate keyboard shortcuts from labels on the touch layout.
    let label = if controls::touch_screen() {
        label
            .rsplit_once("  ")
            .and_then(|(text, shortcut)| {
                matches!(
                    shortcut,
                    "V" | "F" | "X" | "R" | "B" | "E" | "O" | "Esc" | "Enter"
                )
                .then_some(text.trim_end())
            })
            .unwrap_or(label)
    } else {
        label
    };
    let hot = r.contains(l.local(mouse_position().into()));
    let center_pt = r.center();
    l.rect(r, c(fill));
    if hot {
        l.rect(r, Color::new(1., 1., 1., 0.105));
        l.rect(Rect::new(r.x, r.y + r.h - 2., r.w, 2.), c(0xfff1bd));
    }
    center(
        l,
        f,
        label,
        center_pt.x,
        center_pt.y + 6.,
        17.,
        if fill == SUN || fill == MINT {
            INK
        } else {
            0xe3f1f7
        },
    );
}
#[derive(Default)]
pub(in crate::menu) struct Depot {
    defense: bool,
    viewer: Viewer,
    room: Fitting,
    section: usize,
    index: usize,
    msg: String,
}
impl Depot {
    #[cfg(target_arch = "wasm32")]
    pub(in crate::menu) fn showing_guns(&self) -> bool {
        matches!(self.section, 0 | FIREARMS)
    }
    pub(in crate::menu) fn new(defense: bool) -> Self {
        Self {
            defense,
            ..Default::default()
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::menu) fn preview(which: usize) -> Self {
        let (section, index) = match which {
            0 => (0, 0),
            1 => (FIREARMS, 0),
            2 => (BLADES, 1),
            _ => (OUTFITS, 0),
        };
        let mut d = Self {
            section,
            index,
            ..Self::new(true)
        };
        if section == OUTFITS {
            let (group, glove, skin, blade) = [
                (0, 9, 1, 7),
                (1, 7, 8, 1),
                (2, 3, 4, 14),
                (1, 5, 6, 1),
                (0, 2, 3, 0),
                (0, 6, 7, 10),
                (1, 9, 10, 7),
                (2, 5, 6, 7),
                (0, 0, 0, 0),
            ][which - 3];
            d.room.group = group;
            let preview = Look { glove, skin, blade };
            d.room.draft = Some(preview);
            d.room.detail = matches!(which, 8 | 9);
            if which == 6 {
                d.room.bill = Some(preview);
            }
        }
        d
    }
    fn len(&self) -> usize {
        match self.section {
            0 => 5,
            BLADES => KNIVES.len(),
            FIREARMS => FIELD_GUNS.len(),
            _ => 0,
        }
    }
    fn id(&self) -> usize {
        if self.section == FIREARMS {
            FIELD_GUNS[self.index]
        } else {
            self.index
        }
    }
    fn goto(&mut self, tab: usize) {
        self.viewer.reset();
        self.room.stop();
        self.section = tab;
        self.index = 0;
        self.msg.clear();
    }
    fn item(&mut self, i: usize) {
        self.viewer.reset();
        self.index = i % self.len();
        self.msg.clear();
    }
    fn page(&mut self, forward: bool) {
        let count = self.len().div_ceil(SIZE);
        let page = self.index / SIZE;
        self.item(((page + if forward { 1 } else { count - 1 }) % count) * SIZE);
    }
    pub(in crate::menu) fn update(&mut self, g: &mut Game) -> bool {
        self.handle(
            g,
            InputState {
                local: frame().local(mouse_position().into()),
                click: is_mouse_button_pressed(MouseButton::Left),
                down: is_mouse_button_down(MouseButton::Left),
                wheel: mouse_wheel().1,
                compare: is_key_down(KeyCode::C),
                dt: get_frame_time().min(0.1),
            },
            crate::controls::command_pressed,
        )
    }
    #[cfg(test)]
    fn act(
        &mut self,
        g: &mut Game,
        local: Vec2,
        click: bool,
        down: bool,
        wheel: f32,
        pressed: impl Fn(KeyCode) -> bool,
    ) -> bool {
        self.handle(
            g,
            InputState {
                local,
                click,
                down,
                wheel,
                ..Default::default()
            },
            pressed,
        )
    }
    fn handle(
        &mut self,
        g: &mut Game,
        input: InputState,
        pressed: impl Fn(KeyCode) -> bool,
    ) -> bool {
        use KeyCode::*;
        let InputState {
            local,
            click,
            down,
            wheel,
            ..
        } = input;
        let hit = |r: Rect| click && r.contains(local);
        // A delayed checkpoint write still owns the previous balance. Do not
        // spend it in the shop or fitting room while that write is retried.
        if g.guard.wallet_pending() {
            self.room.bill = None;
            self.msg = "守馆余额尚未保存，请稍后再试".into();
            return pressed(Escape) || pressed(Backspace) || pressed(B) || hit(BACK);
        }
        if self.room.bill.is_some() {
            self.room.act(g, input, &pressed, &mut self.msg);
            return false;
        }
        if pressed(Escape) || pressed(Backspace) || pressed(B) || hit(BACK) {
            return true;
        }
        if matches!(self.section, FIREARMS | BLADES) {
            if hit(Rect::new(515., 217., 494., 156.)) {
                self.viewer.anchor = Some(local.x);
            }
            if !down {
                self.viewer.anchor = None;
            }
            if let Some(old) = self.viewer.anchor {
                self.viewer.anchor = Some(local.x);
                self.viewer.angle =
                    (self.viewer.angle + (local.x - old) * 0.017) % std::f32::consts::TAU;
            } else {
                self.viewer.anchor = None;
            }
        }
        if pressed(Left) || pressed(A) {
            self.goto((self.section + TABS.len() - 1) % TABS.len());
        } else if pressed(Right) || pressed(D) || pressed(Tab) {
            self.goto((self.section + 1) % TABS.len());
        }
        for n in 0..TABS.len() {
            if hit(tab(n)) {
                self.goto(n);
                return false;
            }
        }
        if self.section == OUTFITS {
            self.room.act(g, input, &pressed, &mut self.msg);
            return false;
        }
        if pressed(Up) || pressed(W) {
            self.item(self.index + self.len() - 1);
        }
        if pressed(Down) || pressed(S) {
            self.item(self.index + 1);
        }
        let a = &mut g.store;
        let bank = &mut g.extraction_bank;
        if self.section == 0 {
            for i in 0..2 {
                if hit(toggle(i)) || (self.index == i && pressed(Enter)) {
                    a.enabled[i] = !a.enabled[i];
                    self.index = i;
                    self.msg = if a.enabled[i] && self.defense {
                        "守馆可借用装备"
                    } else if a.enabled[i] {
                        "库存充足时自动携带"
                    } else {
                        "已卸下，装备留在仓库"
                    }
                    .into();
                } else if hit(switch(i)) || (self.index == i && pressed(E)) {
                    let id = a.library().selected[i];
                    self.goto(FIREARMS);
                    self.index = FIELD_GUNS.iter().position(|&v| v == id).unwrap_or(0);
                    return false;
                }
            }
            for i in 0..3 {
                let focused = self.index == 2 + i;
                if hit(less(i)) || hit(more(i)) || focused && (pressed(Minus) || pressed(Equal)) {
                    self.index = 2 + i;
                    a.adjust(i, hit(more(i)) || pressed(Equal));
                    self.msg = if self.defense {
                        "已调整携带数量。守馆提供基础补给，不扣库存。"
                    } else {
                        "携带数量已调整，出发时按实际库存扣除"
                    }
                    .into();
                }
                if hit(buy_item(i)) || focused && pressed(Enter) {
                    self.index = 2 + i;
                    self.msg = a.buy_supply(i, bank);
                }
            }
            if hit(OPEN) || pressed(O) {
                self.msg = a.unpack()
            }
            if hit(FIT) || pressed(F) {
                self.goto(OUTFITS);
                self.room.draft = None;
                self.room.group = 0;
                return false;
            }
            if hit(KNIFE) {
                self.goto(BLADES);
                self.index = a.blade as usize;
            }
        } else {
            if self.len() > SIZE {
                if hit(PREV) || wheel > 0. || pressed(PageUp) {
                    self.page(false);
                } else if hit(NEXT) || wheel < 0. || pressed(PageDown) {
                    self.page(true);
                }
            }
            let start = self.index / SIZE * SIZE;
            for i in 0..SIZE {
                if start + i < self.len() && hit(line_item(self.section, i)) {
                    self.item(start + i);
                }
            }
            let id = self.id();
            if self.section == BLADES {
                if hit(BUY) || pressed(Enter) {
                    self.msg = a.knife(id, bank);
                    self.room.draft = None;
                }
                if hit(EQUIP) || pressed(E) {
                    let mut look = Look::equipped(a);
                    look.blade = id as u8;
                    self.room.draft = Some(look);
                    self.room.group = 1;
                    self.goto(OUTFITS);
                }
            } else if hit(BUY) || pressed(Enter) {
                self.msg = a.buy_gun(id, bank)
            } else if hit(EQUIP) || pressed(E) {
                self.msg = if self.defense {
                    a.borrow_gun(id)
                } else {
                    a.equip(id)
                }
            }
        }
        false
    }
    pub(super) fn draw(&self, f: &Font, g: &Game) {
        let l = &frame();
        header(l, f, g, self.section, self.defense);
        if self.section == OUTFITS {
            self.room.draw(l, f, g, &self.msg);
            return;
        }
        if self.section == 0 {
            self.loadout(l, f, g);
        } else {
            self.catalog(l, f, g);
        }
        l.line(pt(25., 589.), pt(1033., 589.), 1., c(0x284957));
        let hint = if !self.msg.is_empty() {
            self.msg.as_str()
        } else if self.defense && matches!(self.section, 0 | FIREARMS) {
            "守馆免费借用，不扣库存。购买的枪械和弹药可带入南湖突围。"
        } else if self.section == 0 {
            "成功撤离带回装备和剩余物资。失败损失带入物品，近战武器永久保留。"
        } else if controls::touch_screen() {
            "点选物品查看详情，拖动预览可旋转。"
        } else if self.section == BLADES {
            "解锁后永久保留，可随时换装。按 3 切刀，F 检视，按住连续检视。"
        } else {
            "购买后自动装备。已有库存按 E 装备，弹药可在「我的仓库」补充。"
        };
        let px = (736. * 36. / text_width(f, hint, 36)).min(17.);
        l.text(
            f,
            hint,
            26.,
            628.,
            px,
            c(if self.msg.is_empty() { PALE } else { MINT }),
        );
        l.text(
            f,
            if controls::touch_screen() {
                "点分类和物品进行选择"
            } else {
                "A / D 分类     W / S 选择"
            },
            799.,
            628.,
            16.,
            c(DIM),
        );
    }
    fn loadout(&self, l: &Layout, f: &Font, g: &Game) {
        let a = &g.store.library();
        let bag = if self.defense {
            a.defense_bag()
        } else {
            a.bag()
        };
        let pointer = l.local(mouse_position().into());
        let row = |index, y, h| {
            if self.index == index {
                l.rect(Rect::new(24., y, 652., h), c(0x163746));
                l.rect(Rect::new(24., y, 3., h), c(MINT));
            }
        };
        let action = |r: Rect, label: &str, tone| {
            let hover = r.contains(pointer);
            if hover {
                l.rect(r, c(TILE));
            }
            outline(l, r, 1., if hover { MINT } else { RULE });
            center(l, f, label, r.center().x, r.center().y + 6., 17., tone);
        };
        l.rect(Rect::new(24., 183., 652., 129.), c(0x102535));
        l.text(f, "出击武器", 36., 171., 18., WHITE);
        center(l, f, "库存", 305., 171., 15., DIM);
        center(l, f, "本局携带", 440., 171., 15., DIM);
        center(l, f, "换装", 586., 171., 15., DIM);
        for (i, id) in a.selected.into_iter().enumerate() {
            let cy = toggle(i).center().y;
            row(i, cy - 32., 64.);
            plinth(l, Rect::new(29., cy - 28., 134., 56.), self.index == i);
            self.viewer
                .list
                .slotted(l, Rect::new(34., cy - 29., 124., 58.), id, a.skin);
            l.text(f, GUNS[id].name, 167., cy - 1., 21., WHITE);
            l.text(
                f,
                if i == 0 {
                    "1   主武器"
                } else {
                    "2   狙击枪"
                },
                167.,
                cy + 20.,
                14.,
                c(DIM),
            );
            center(
                l,
                f,
                &format!("{} 把", a.guns[id]),
                305.,
                cy + 6.,
                17.,
                PALE,
            );
            let equipped = bag.guns[i] == Some(id);
            let label = if !a.enabled[i] {
                "已卸下"
            } else if self.defense && equipped {
                "守馆借用"
            } else if a.guns[id] == 0 {
                "无库存"
            } else if !equipped {
                "缺弹药"
            } else {
                "携带中"
            };
            let state = if equipped && a.enabled[i] { MINT } else { DIM };
            if toggle(i).contains(pointer) {
                l.rect(toggle(i), c(TILE));
            }
            outline(l, Rect::new(392., cy - 7., 14., 14.), 1.5, state);
            if equipped && a.enabled[i] {
                l.rect(Rect::new(395., cy - 4., 8., 8.), c(state));
            }
            l.text(f, label, 416., cy + 6., 16., c(state));
            action(switch(i), "换枪 / 购买", PALE);
        }

        l.text(f, "随身补给", 36., 338., 17., WHITE);
        center(l, f, "库存", 305., 338., 15., DIM);
        center(l, f, "携带计划", 442., 338., 15., DIM);
        center(l, f, "补充库存", 590., 338., 15., DIM);
        l.rect(Rect::new(24., 349., 652., 213.), c(0x102535));
        for k in 0..3 {
            // Align labels, selection and purchase buttons to the same centres.
            let cy = less(k).center().y;
            row(k + 2, cy - 32., 64.);
            if k == 2 {
                l.rect(Rect::new(58., cy - 11., 7., 22.), c(MINT));
                l.rect(Rect::new(50.5, cy - 3.5, 22., 7.), c(MINT));
            } else {
                let count = if k == 0 { 3 } else { 2 };
                let h = if k == 0 { 15. } else { 21. };
                for j in 0..count {
                    let x = 62. + (j as f32 - (count - 1) as f32 / 2.) * 9.;
                    l.line(pt(x, cy + h * 0.5), pt(x, cy - h * 0.35), 5., c(DIM));
                    l.line(pt(x, cy - h * 0.35), pt(x, cy - h * 0.57), 3., c(DIM));
                    l.rect(Rect::new(x - 3., cy + h * 0.5 + 1., 6., 2.), c(DIM));
                }
            }
            l.text(f, ITEMS[k], 94., cy - 1., 18., WHITE);
            let note = format!("每份 ×{}    实带 {}", STEP[k], bag.supplies[k]);
            l.text(
                f,
                &note,
                94.,
                cy + 20.,
                14.,
                c(if bag.supplies[k] < a.plan[k] {
                    SUN
                } else {
                    DIM
                }),
            );
            center(l, f, &a.stock[k].to_string(), 305., cy + 6., 18., PALE);
            for (r, label) in [(less(k), "-"), (more(k), "+")] {
                if r.contains(pointer) {
                    l.rect(r, c(TILE));
                }
                center(l, f, label, r.center().x, cy + 6., 22., MINT);
            }
            center(l, f, &a.plan[k].to_string(), 442., cy + 6., 18., 0xffffff);
            let price = format!("购买   {}", PRICE[k]);
            let tone = if self.defense { DIM } else { SUN };
            action(buy_item(k), &price, tone);
        }

        // Frame each equipped object independently of the first-person view.
        let look = Look::equipped(a);
        let glove = crate::wardrobe::GLOVES[a.glove as usize];
        let skin = crate::wardrobe::SKINS[a.skin as usize];
        l.rect(Rect::new(690., 147., 344., 227.), c(0x102535));
        l.rect(Rect::new(690., 147., 344., 112.), c(0x172f42));
        l.line(pt(812., 161.), pt(812., 246.), 1., c(RULE));
        center(
            l,
            f,
            &format!("{}手套", glove.name),
            751.,
            177.,
            17.,
            0xffffff,
        );
        l.text(f, KNIVES[a.blade as usize], 831., 177., 18., WHITE);
        right(l, f, skin.name, 1010., 177., 15., MINT);
        self.room
            .stage
            .detail(l, Rect::new(691., 186., 120., 68.), look, true, -0.28);
        self.viewer
            .studio
            .sidearm(l, Rect::new(822., 185., 202., 69.), look);
        action(KNIFE, "选择近战武器", PALE);
        button(l, f, FIT, "外观搭配    F", MINT);

        l.rect(Rect::new(690., 386., 344., 176.), c(0x102535));
        l.text(f, "撤离带回", 710., 415., 18., WHITE);
        for (i, label) in ["物资包", "稀有包"].into_iter().enumerate() {
            let x = 710. + i as f32 * 157.;
            l.text(f, label, x, 452., 16., c(DIM));
            let n = a.packs[i].to_string();
            let px = (90. * 36. / text_width(f, &n, 36)).min(24.);
            right(
                l,
                f,
                &n,
                x + 143.,
                453.,
                px,
                if i == 0 { PALE } else { SUN },
            );
        }
        let available = a.packs != [0; 2];
        let tone = if available { MINT } else { DIM };
        outline(l, Rect::new(711., 493., 21., 17.), 1.5, tone);
        l.line(pt(710., 498.), pt(733., 498.), 1.5, c(tone));
        l.rect(Rect::new(719., 496., 5., 6.), c(tone));
        if available {
            button(l, f, OPEN, "全部打开    O", MINT);
        } else {
            let label = if controls::touch_screen() {
                "全部打开"
            } else {
                "全部打开    O"
            };
            action(OPEN, label, DIM);
        }
    }
    fn catalog(&self, l: &Layout, f: &Font, g: &Game) {
        let a = &g.store.library();
        let bag = if self.defense {
            a.defense_bag()
        } else {
            a.bag()
        };
        let knife = self.section == BLADES;
        let start = self.index / SIZE * SIZE;
        let name = |i: usize| if knife { KNIVES[i] } else { GUNS[i].name };
        for i in 0..(self.len() - start).min(SIZE) {
            let item = start + i;
            let id = if knife { item } else { FIELD_GUNS[item] };
            let r = line_item(self.section, i);
            let active = item == self.index;
            let y = r.center().y;
            let on = if knife {
                id == a.blade as usize
            } else {
                bag.guns[slot(id)] == Some(id)
            };
            let fill = if active {
                0x1a4250
            } else if r.contains(l.local(mouse_position().into())) {
                0x1a4257
            } else {
                0x132839
            };
            l.rect(r, c(fill));
            if active {
                l.rect(Rect::new(r.x, r.y, 4., r.h), c(MINT));
            }
            if !knife {
                plinth(l, Rect::new(r.x + 4., r.y, 168., r.h), active);
            }
            self.viewer.list.inventory(l, self.section, item, a.skin);
            if knife {
                l.text(f, name(id), r.x + 139., y + 6., 18., WHITE);
            } else {
                let category = match id {
                    12 => "冲锋枪",
                    31 => "狙击枪",
                    _ => "步枪",
                };
                let x = r.x + 182.;
                l.text(f, name(id), x, y - 3., 24., WHITE);
                l.text(f, category, x, y + 23., 15., c(DIM));
                right(l, f, ITEMS[slot(id)], r.x + r.w - 18., y + 23., 15., DIM);
            }
            let label = if on {
                "已选".into()
            } else if knife && a.owns(id) {
                "已拥有".into()
            } else if !knife && self.defense {
                "免费借用".into()
            } else if !knife && a.guns[id] > 0 {
                format!("库存 {}", a.guns[id])
            } else if knife {
                format!("{}", blade_price(id))
            } else {
                format!("{}", GUNS[id].price)
            };
            right(
                l,
                f,
                &label,
                r.x + r.w - 18.,
                y + if knife { 6. } else { -6. },
                16.,
                if on {
                    MINT
                } else if !knife && self.defense {
                    PALE
                } else {
                    SUN
                },
            );
        }
        if self.len() > SIZE {
            button(l, f, PREV, "上一页", TILE);
            button(l, f, NEXT, "下一页", TILE);
            center(
                l,
                f,
                &format!(
                    "{}   /   {}",
                    1 + self.index / SIZE,
                    self.len().div_ceil(SIZE)
                ),
                248.,
                553.,
                17.,
                DIM,
            );
        }
        let id = self.id();
        l.rect(Rect::new(493., 157., 541., 411.), c(0x132839));
        l.text(f, name(id), 519., 204., 30., WHITE);
        let label = if knife {
            "03   永久近战"
        } else if slot(id) == 1 {
            "02   狙击弹"
        } else {
            "01   通用弹"
        };
        let compare = if knife {
            None
        } else {
            bag.guns[slot(id)].filter(|&k| k != id)
        };
        if let Some(other) = compare {
            right(
                l,
                f,
                &format!("对比   {}", GUNS[other].name),
                1009.,
                200.,
                17.,
                DIM,
            );
        } else {
            right(l, f, label, 1009., 200., 17., MINT);
        }
        let accent = if knife {
            crate::wardrobe::SKINS[a.skin as usize].colors[0]
        } else {
            0xa3bbcf
        };
        if knife {
            backdrop(l, Rect::new(494., 215., 539., 168.), accent);
        } else {
            plinth(l, Rect::new(494., 215., 539., 168.), true);
        }
        self.viewer.studio.object(
            l,
            knife,
            id,
            if knife { a.skin } else { 0 },
            self.viewer.angle,
        );
        l.text(f, "拖动旋转", 926., 356., 13., c(DIM));
        if knife {
            let desc = match id {
                0 => "短刃   /   两段连击",
                1 => "双柄开合   /   按住 F 连续翻转",
                2 => "龙纹重刃   /   重击",
                7 | 14 => "指环   /   按住 F 连续旋转",
                10 => "双持   /   交替出手",
                _ => "近战收藏   /   永久保留",
            };
            l.text(f, desc, 520., 402., 19., WHITE);
            l.text(
                f,
                &format!("移速  {:.0}%", crate::armory::BLADE_PACE * 100.),
                900.,
                402.,
                16.,
                c(MINT),
            );
            let hint = if id == 0 {
                "左键连击   按住连续攻击     F 检视"
            } else {
                "左键轻击   右键重击     F 检视"
            };
            l.text(f, hint, 520., 437., 16., c(DIM));
            button(l, f, EQUIP, "搭配外观    E", TILE);
            let buy = if a.owns(id) {
                "装备".into()
            } else {
                format!("永久解锁   {}", blade_price(id))
            };
            button(l, f, BUY, &buy, if a.owns(id) { MINT } else { SUN });
        } else {
            let gun = GUNS[id];
            // Compare the same four live properties across the entire shelf.
            let stats = |id: usize| {
                let g = GUNS[id];
                [
                    g.mag as f32,
                    g.damage,
                    60. / g.interval,
                    crate::armory::gun_pace(id),
                ]
            };
            let values = stats(id);
            for (i, (title, value)) in [
                ("弹匣", gun.mag.to_string()),
                ("伤害", gun.damage.to_string()),
                ("每分钟", format!("{:.0} 发", values[2])),
                ("移速", format!("{:.0}%", values[3] * 100.)),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 522. + i as f32 * 125.;
                let peak = FIELD_GUNS.iter().map(|&k| stats(k)[i]).fold(0., f32::max);
                // Keep the same scale when switching slots. Compress the AWP outlier.
                let bar = |v: f32| 108. * if i == 1 { (v / peak).sqrt() } else { v / peak };
                l.text(f, title, x, 406., 15., c(DIM));
                l.text(f, &value, x, 435., 21., WHITE);
                l.rect(Rect::new(x, 448., 108., 4.), c(0x335367));
                let width = bar(values[i]);
                l.rect(Rect::new(x, 448., width, 4.), c(MINT));
                if let Some(other) = compare {
                    let old = bar(stats(other)[i]);
                    if (width - old).abs() > 0.5 {
                        let tone = if width > old { 0x92f8ba } else { 0xf5ae70 };
                        l.rect(
                            Rect::new(x + width.min(old), 448., (old - width).abs(), 4.),
                            c(tone),
                        );
                        l.rect(Rect::new(x + old - 1., 445., 2., 10.), WHITE);
                    }
                }
            }
            button(
                l,
                f,
                EQUIP,
                if self.defense {
                    "守馆借用    E"
                } else {
                    "装备库存    E"
                },
                if self.defense || a.guns[id] > 0 {
                    MINT
                } else {
                    TILE
                },
            );
            let buy = if self.defense {
                format!("买入仓库   {}", gun.price)
            } else {
                format!("购买并装备   {}", gun.price)
            };
            let can_buy = g.extraction_bank >= gun.price;
            if self.defense || a.guns[id] > 0 {
                let hot = BUY.contains(l.local(mouse_position().into()));
                if hot {
                    l.rect(BUY, c(TILE));
                }
                outline(l, BUY, 1., if hot { SUN } else { 0x547181 });
                center(
                    l,
                    f,
                    &buy,
                    BUY.center().x,
                    BUY.center().y + 6.,
                    18.,
                    if can_buy { SUN } else { DIM },
                );
            } else {
                button(l, f, BUY, &buy, if can_buy { SUN } else { TILE });
            }
            l.text(
                f,
                &format!("库存 {} 把", a.guns[id]),
                522.,
                553.,
                15.,
                c(DIM),
            );
            let funds = if can_buy {
                format!("购买后余额  {}", g.extraction_bank - gun.price)
            } else {
                format!("余额还差  {}", gun.price - g.extraction_bank)
            };
            right(
                l,
                f,
                &funds,
                1009.,
                553.,
                15.,
                if can_buy { DIM } else { SUN },
            );
        }
    }
}

#[derive(Default)]
struct Viewer {
    angle: f32,
    anchor: Option<f32>,
    studio: Studio,
    list: Studio,
}
impl Viewer {
    fn reset(&mut self) {
        self.angle = 0.;
        self.anchor = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_guard_purchases_block_spending_but_allow_leaving() {
        let mut d = Depot::default();
        let mut g = Game {
            extraction_bank: 3000,
            ..Game::default()
        };
        d.goto(FIREARMS);
        g.guard = crate::guard::Guard::pending_purchase(1000);
        let before = (g.store, g.extraction_bank);
        assert!(!d.act(&mut g, BUY.center(), true, true, 0., |_| false));
        assert_eq!((g.store, g.extraction_bank), before);
        assert!(d.act(&mut g, BACK.center(), true, true, 0., |_| false));
    }

    #[test]
    fn click_through_purchase_compare_drag_equip_and_deploy() {
        let mut d = Depot::default();
        let mut g = Game {
            extraction_bank: 3000,
            ..Game::default()
        };
        let click =
            |d: &mut Depot, g: &mut Game, r: Rect| d.act(g, r.center(), true, true, 0., |_| false);
        click(&mut d, &mut g, tab(FIREARMS));
        assert_eq!(d.id(), 23);
        click(&mut d, &mut g, Rect::new(600., 260., 1., 1.));
        d.act(&mut g, pt(715., 260.), false, true, 0., |_| false);
        assert!(d.viewer.angle > 1.);
        click(&mut d, &mut g, BUY);
        assert_eq!(g.extraction_bank, 600);
        assert_eq!(g.store.guns[23], 1);
        // The fourth row now takes the space previously used by page controls.
        click(&mut d, &mut g, NEXT);
        assert_eq!(d.id(), 31);
        click(&mut d, &mut g, PREV);
        assert_eq!(d.id(), 31);
        d.act(&mut g, Vec2::ZERO, false, false, 0., |k| k == KeyCode::S);
        assert_eq!(d.id(), 23);
        click(&mut d, &mut g, line_item(FIREARMS, 1));
        assert_eq!(d.id(), 24);
        click(&mut d, &mut g, BUY);
        assert_eq!(g.extraction_bank, 600);
        click(&mut d, &mut g, tab(BLADES));
        click(&mut d, &mut g, NEXT);
        assert_eq!(d.id(), SIZE);
        click(&mut d, &mut g, PREV);
        click(&mut d, &mut g, line_item(BLADES, 1));
        click(&mut d, &mut g, BUY);
        assert_eq!(g.store.blade, 1);
        click(&mut d, &mut g, tab(0));
        click(&mut d, &mut g, buy_item(2));
        click(&mut d, &mut g, more(2));
        assert_eq!(g.extraction_bank, 440);
        assert_eq!(g.store.bag().supplies[2], 3);
        click(&mut d, &mut g, toggle(1));
        assert_eq!(g.store.bag().guns, [Some(23), None]);
        assert!(click(&mut d, &mut g, BACK));
        g.deploy(0);
        assert_eq!(g.store.stock, [120, 40, 2]);
        assert_eq!(g.store.guns[23], 0);
        assert_eq!(g.raid.gun_id(invasion::FirearmKind::Smg), Some(23));
    }
    #[test]
    fn each_available_gun_has_one_row_and_every_knife_is_reachable() {
        assert_eq!(
            FIELD_GUNS.map(|id| GUNS[id].name),
            ["AK-47", "M4A4", "MP7", "AWP"]
        );
        let mut d = Depot::default();
        d.goto(FIREARMS);
        assert_eq!(d.len(), FIELD_GUNS.len());
        let mut seen = [false; GUNS.len()];
        for row in 0..d.len() {
            d.item(row);
            assert!(!seen[d.id()]);
            seen[d.id()] = true;
        }
        for (id, present) in seen.into_iter().enumerate() {
            assert_eq!(present, FIELD_GUNS.contains(&id));
        }
        for (i, id) in FIELD_GUNS.into_iter().enumerate() {
            d.item(i);
            assert_eq!(d.id(), id);
        }
        d.goto(BLADES);
        for _ in 0..4 {
            d.page(true)
        }
        d.item(22);
        assert_eq!(d.id(), 22);
        d.page(true);
        assert_eq!(d.id(), 0);
        assert!(!EQUIP.overlaps(&BUY));
        for i in 0..3 {
            assert!(!less(i).overlaps(&more(i)));
            assert!(!more(i).overlaps(&buy_item(i)));
        }
    }

    #[test]
    fn both_shops_only_cycle_the_field_shelf_even_after_opening_an_archived_slot() {
        for defense in [false, true] {
            let mut g = Game::default();
            g.store.selected = [22, 32];
            g.store.guns[22] = 3;
            g.store.guns[32] = 5;
            let before = g.store;
            let mut d = Depot::new(defense);
            for (slot, expected) in crate::armory::DEFAULT_GUNS.into_iter().enumerate() {
                d.goto(0);
                d.act(&mut g, switch(slot).center(), true, true, 0., |_| false);
                assert_eq!(d.id(), expected);
                for key in [KeyCode::PageDown, KeyCode::PageUp] {
                    d.act(&mut g, Vec2::ZERO, false, false, 1., |k| k == key);
                    assert_eq!(d.id(), expected);
                }
                for (row, id) in FIELD_GUNS.into_iter().enumerate() {
                    let cursor = line_item(FIREARMS, row).center();
                    d.act(&mut g, cursor, true, true, 0., |_| false);
                    assert_eq!(d.id(), id);
                }
                assert_eq!(g.store, before);
            }
        }
    }

    #[test]
    fn opening_the_second_rifle_does_not_also_activate_the_sniper_slot() {
        let mut g = Game::default();
        g.store.borrow_gun(24);
        let mut d = Depot::new(true);
        d.act(&mut g, Vec2::ZERO, false, false, 0., |k| k == KeyCode::E);
        assert_eq!(d.section, FIREARMS);
        assert_eq!(d.id(), 24);
    }

    #[test]
    fn guard_can_try_every_gun_without_paying_or_granting_items_to_extraction() {
        let mut g = Game::default();
        g.store.guns.fill(0);
        g.store.stock = [0; 3];
        g.store.plan = [0; 3];
        g.store.enabled = [false; 2];
        let mut d = Depot::new(true);
        for (i, id) in FIELD_GUNS.into_iter().enumerate() {
            let k = slot(id);
            d.goto(0);
            d.act(&mut g, switch(k).center(), true, true, 0., |_| false);
            assert_eq!(d.id(), g.store.selected[k]);
            d.act(
                &mut g,
                line_item(FIREARMS, i).center(),
                true,
                true,
                0.,
                |_| false,
            );
            d.act(&mut g, EQUIP.center(), true, true, 0., |_| false);
            assert_eq!(g.store.selected[k], id);
            let before = g.store;
            let preview = g.store.defense_bag();
            assert_eq!(preview.guns[k], Some(id));
            assert_eq!(preview.supplies[k], [120, 20][k]);
            g.deploy_defense(0);
            let weapon = [
                invasion::FirearmKind::Smg,
                invasion::FirearmKind::SniperRifle,
            ][k];
            assert_eq!(g.raid.gun_id(weapon), Some(id));
            g.leave_extraction();
            assert_eq!(g.store.issue(), crate::armory::Bag::default());
            assert_eq!(g.store, before);
            assert_eq!(g.store.guns, [0; GUNS.len()]);
            assert_eq!(g.extraction_bank, 0);
        }
    }
}
