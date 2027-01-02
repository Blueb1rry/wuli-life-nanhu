//! The two stationary gun rows expand towards the shared ammunition strip.
//! Keeping the hit rectangles fixed prevents an accordion chasing the mouse.
use super::*;

const ICE: u32 = 0xbce9fc;
fn glass(l: &Layout, r: Rect, color: u32, alpha: f32) {
    l.rect(
        r,
        Color {
            a: alpha,
            ..c(color)
        },
    );
}
fn pill(l: &Layout, r: Rect, tone: u32, alpha: f32) {
    let p = l.point(r.x, r.y);
    let radius = 7. * l.scale;
    let color = Color {
        a: alpha,
        ..c(tone)
    };
    let (w, h) = (r.w * l.scale, r.h * l.scale);
    draw_rectangle(p.x + radius, p.y, w - radius * 2., h, color);
    for x in [p.x, p.x + w - radius] {
        draw_rectangle(x, p.y + radius, radius, h - radius * 2., color);
        for (y, s) in [(p.y + radius, -1.), (p.y + h - radius, 1.)] {
            let o = vec2(if x == p.x { x + radius } else { x }, y);
            let sign = if x == p.x { -1. } else { 1. };
            let arc = |n: f32| {
                let a = n * std::f32::consts::FRAC_PI_2 / 6.;
                o + vec2(sign * a.cos(), s * a.sin()) * radius
            };
            for j in 0..6 {
                draw_triangle(o, arc(j as f32), arc(j as f32 + 1.), color);
            }
        }
    }
}
impl Depot {
    pub(super) fn active_slot(&self) -> usize {
        usize::from(matches!(self.index, 1 | 3))
    }
    pub(super) fn hover(&mut self, p: Vec2) {
        if self.section == FIREARMS {
            for i in 0..FIELD_GUNS.len() {
                if i != self.index && line_item(FIREARMS, i).contains(p) {
                    self.item(i);
                }
            }
        } else if self.section == 0 {
            for i in 0..2 {
                if weapon(i).contains(p) {
                    self.index = i;
                    self.blade_preview = false;
                }
            }
            if KNIFE.contains(p) || FIT.contains(p) {
                self.blade_preview = true;
            }
        }
    }
    fn horizon(&self, l: &Layout) {
        // Two independently loaded halves keep the original 2688px panorama
        // on WebGL devices with a 2048px texture limit. Each side has a
        // one-texel gutter from its neighbour for seamless linear filtering.
        const TILES: [&[u8]; 2] = [
            include_bytes!("../../../../assets/plaza-0.webp"),
            include_bytes!("../../../../assets/plaza-1.webp"),
        ];
        let (tile, h) = (1344., 480.);
        let scale = (l.h / h).max(l.w / (2. * tile));
        let start = self.pan * (2. * tile);
        let mut index = usize::from(start >= tile);
        let mut src = start - index as f32 * tile;
        let mut x = 0.;
        // A wide frame can span the tail, the opposite tile and the head.
        for _ in 0..3 {
            let span = (tile - src).min((l.w - x) / scale);
            if span <= 0. {
                break;
            }
            let sky = self.scene[index].get_or_init(|| {
                let image = crate::packed::texture(TILES[index]);
                image.set_filter(FilterMode::Linear);
                image
            });
            draw_texture_ex(
                sky,
                x,
                (l.h - h * scale) / 2.,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(src + 1., 0., span, h)),
                    dest_size: Some(pt(span * scale, h * scale)),
                    ..Default::default()
                },
            );
            x += span * scale;
            src = 0.;
            index ^= 1;
        }
        draw_rectangle(0., 0., l.w, l.h, Color::new(0.025, 0.085, 0.15, 0.32));
    }
    pub(super) fn showroom(&self, l: &Layout, f: &Font, g: &Game) {
        self.horizon(l);
        pill(l, Rect::new(10., 8., 1038., 125.), 0x0b1e30, 0.9);
        let mode = if self.defense {
            "守卫图书馆"
        } else {
            "南湖突围"
        };
        l.text(f, "仓库商店", 34., 55., 30., WHITE);
        l.text(f, &format!("/    {mode}"), 182., 52., 18., c(ICE));
        if g.stash_warning {
            l.text(f, "本次会话有效", 394., 52., 16., c(SUN));
        }
        right(
            l,
            f,
            &format!("余额    {}", g.extraction_bank),
            850.,
            53.,
            21.,
            SUN,
        );
        button(l, f, BACK, "返回准备   B", TILE);
        for (i, label) in TABS.iter().enumerate() {
            let r = tab(i);
            let on = self.section == i;
            let hot = r.contains(l.local(mouse_position().into()));
            if on || hot {
                pill(
                    l,
                    Rect::new(r.x + 4., r.y, r.w - 8., 43.),
                    if on { ICE } else { TILE },
                    1.,
                );
            }
            center(
                l,
                f,
                label,
                r.center().x,
                r.y + 28.,
                19.,
                if on { INK } else { PALE },
            );
        }
        let a = &g.store.library();
        let gun = if self.section == FIREARMS {
            Some(self.id())
        } else if self.blade_preview {
            None
        } else {
            Some(a.selected[self.active_slot()])
        };
        self.portrait.draw(
            l,
            Rect::new(4., 128., 486., 497.),
            g,
            gun,
            Look::equipped(a),
        );
        let name = gun.map_or(KNIVES[a.blade as usize], |id| GUNS[id].name);
        pill(l, Rect::new(24., 515., 192., 61.), 0x0b2030, 0.86);
        l.text(f, "装备预览", 38., 536., 14., c(ICE));
        l.text(f, name, 38., 563., 22., WHITE);
        pill(l, Rect::new(10., 589., 1038., 64.), 0x081829, 0.95);
        if self.section == FIREARMS {
            pill(l, Rect::new(493., 212., 541., 364.), 0x0b1e30, 0.94);
        }
    }
    pub(super) fn shelf(&self, l: &Layout, f: &Font, g: &Game) {
        let a = g.store.library();
        for (i, id) in FIELD_GUNS.into_iter().enumerate() {
            let r = line_item(FIREARMS, i);
            let on = i == self.index;
            pill(l, r, if on { ICE } else { 0x112a40 }, 0.96);
            center(
                l,
                f,
                GUNS[id].name,
                r.center().x,
                r.y + 26.,
                20.,
                if on { INK } else { PALE },
            );
            let note = if a.selected[slot(id)] == id && a.enabled[slot(id)] {
                "已选".to_owned()
            } else if self.defense {
                "免费借用".to_owned()
            } else {
                format!("库存 {}", a.guns[id])
            };
            center(
                l,
                f,
                &note,
                r.center().x,
                r.y + 48.,
                14.,
                if on { TILE } else { DIM },
            );
        }
    }
    pub(super) fn loadout(&self, l: &Layout, f: &Font, g: &Game) {
        let a = &g.store.library();
        let bag = if self.defense {
            a.defense_bag()
        } else {
            a.bag()
        };
        let active = self.active_slot();
        let pointer = l.local(mouse_position().into());
        let action = |r: Rect, label: &str, color| {
            let hot = r.contains(pointer);
            pill(
                l,
                r,
                if hot { ICE } else { 0x314e65 },
                if hot { 1. } else { 0.84 },
            );
            center(
                l,
                f,
                label,
                r.center().x,
                r.center().y + 6.,
                17.,
                if hot { INK } else { color },
            );
        };
        for (i, id) in a.selected.into_iter().enumerate() {
            let r = weapon(i);
            let on = active == i;
            let top = if on && i == 1 { r.y - 77. } else { r.y };
            let h = if on { 146. } else { r.h };
            pill(
                l,
                Rect::new(r.x, top, r.w, h),
                if on { 0x122f47 } else { 0x091c2d },
                0.94,
            );
            if on {
                glass(l, Rect::new(r.x, top + 9., 4., h - 18.), ICE, 1.);
                glass(
                    l,
                    Rect::new(r.x + 14., if i == 0 { 219. } else { 298. }, 511., 1.),
                    0x7396b5,
                    0.5,
                );
            }
            self.viewer
                .list
                .slotted(l, Rect::new(503., r.y + 1., 143., 67.), id, a.skin);
            l.text(f, GUNS[id].name, 658., r.y + 30., 23., WHITE);
            l.text(
                f,
                &format!(
                    "{}    库存 {}",
                    if i == 0 { "主武器" } else { "狙击枪" },
                    a.guns[id]
                ),
                658.,
                r.y + 54.,
                15.,
                c(DIM),
            );
            let equipped = bag.guns[i] == Some(id);
            let state = if !a.enabled[i] {
                "已卸下"
            } else if self.defense && equipped {
                "已借用"
            } else if equipped {
                "已装备"
            } else {
                "未携带"
            };
            action(toggle(i), state, if equipped { ICE } else { DIM });
            action(switch(i), "换枪", PALE);
        }
        pill(l, Rect::new(493., 376., 541., 65.), 0x0b1e30, 0.93);
        for i in [active, 2] {
            let y = less(i).center().y;
            l.text(f, ITEMS[i], 510., y - 3., 18., WHITE);
            l.text(
                f,
                &format!("实带 {}", bag.supplies[i]),
                583.,
                y - 3.,
                16.,
                c(if bag.supplies[i] < a.plan[i] {
                    SUN
                } else {
                    ICE
                }),
            );
            l.text(
                f,
                &format!("库存 {}    每份 ×{}", a.stock[i], STEP[i]),
                510.,
                y + 18.,
                14.,
                c(DIM),
            );
            action(less(i), "-", ICE);
            center(l, f, &a.plan[i].to_string(), 771., y + 7., 20., PALE);
            action(more(i), "+", ICE);
            action(buy_item(i), &format!("购买    {}", PRICE[i]), SUN);
        }
        for (r, title, desc) in [
            (
                KNIFE,
                KNIVES[a.blade as usize],
                crate::wardrobe::SKINS[a.skin as usize].name,
            ),
            (FIT, "手套", crate::wardrobe::GLOVES[a.glove as usize].name),
        ] {
            pill(
                l,
                r,
                if r.contains(pointer) { TILE } else { 0x0b1e30 },
                0.94,
            );
            l.text(f, title, r.x + 128., r.y + 29., 18., WHITE);
            l.text(f, desc, r.x + 128., r.y + 52., 15., c(ICE));
        }
        let look = Look::equipped(a);
        self.room
            .stage
            .detail(l, Rect::new(771., 452., 118., 64.), look, true, -0.28);
        self.viewer
            .studio
            .sidearm(l, Rect::new(499., 456., 117., 55.), look);
        pill(l, Rect::new(493., 525., 541., 56.), 0x0b1e30, 0.94);
        for (i, label) in ["物资包", "稀有包"].into_iter().enumerate() {
            let x = 510. + i as f32 * 174.;
            l.text(f, label, x, 559., 17., c(DIM));
            right(
                l,
                f,
                &a.packs[i].to_string(),
                x + 150.,
                559.,
                18.,
                if i == 0 { PALE } else { SUN },
            );
        }
        action(
            OPEN,
            if controls::touch_screen() {
                "全部打开"
            } else {
                "全部打开   O"
            },
            if a.packs == [0; 2] { DIM } else { ICE },
        );
    }
}
