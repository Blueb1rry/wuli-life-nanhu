//! Temporary steel lookout boxes, moveable freight covers and timber screens.
//! Paint only exterior faces; the field owns all movement and projectile solids.
use super::*;

const DARK: u32 = 0x172b3c;
const BLUE: u32 = 0x28536b;
const AQUA: u32 = 0x249497;
const LIGHT: u32 = 0x9ce1d2;
const GOLD: u32 = 0xffc345;
const STEEL: u32 = 0x597786;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

fn plate(s: &mut Scene, p: Vec3, u: Vec3, v: Vec3, color: u32) {
    s.quad([p - u - v, p + u - v, p + u + v, p - u + v], c(color), 31.);
}

fn walls(s: &mut Scene, b: Solid, paint: u32, detail: impl Fn(&mut Scene, Vec3, Vec3, Vec3, f32)) {
    let mid = xyz(b.p, b.top * 0.5);
    for side in [-1., 1.] {
        for (out, right, half, depth) in [
            (Z * side, X * side, b.radius.x, b.radius.y),
            (X * side, -Z * side, b.radius.y, b.radius.x),
        ] {
            let p = mid + out * depth;
            plate(s, p, right * half, Y * (b.top * 0.5), paint);
            detail(s, p + out * 0.018, right, out, half);
        }
    }
}

// Facing the insertion zone: the occupying frog's yellow pennant changes
// into the library's mint open book when the garrison falls. Mount the pair
// on either side of each stair so the stairs never obscure both symbols.
fn pennant(s: &mut Scene, origin: Vec3, scale: f32, occupied: bool) {
    let x = -X * scale;
    let y = Y * scale;
    let p = origin - Z * 0.052;
    let cloth = if occupied { GOLD } else { LIGHT };
    let paper = 0xfff3d1;
    plate(s, p, x * 0.84, y * 0.89, DARK);
    let face = p - Z * 0.014;
    plate(s, face, x * 0.76, y * 0.8, cloth);
    let icon = face - Z * 0.014;
    for sign in [-1., 1.] {
        let tab = face + x * (0.38 * sign) - y * 0.91;
        plate(s, tab, x * 0.38 - y * (0.10 * sign), y * 0.17, cloth);
        if occupied {
            let eye = icon + x * (0.34 * sign) + y * 0.26;
            plate(s, eye, x * 0.18, y * 0.19, DARK);
            plate(
                s,
                eye - Z * 0.013 - x * 0.045 + y * 0.06,
                x * 0.059,
                y * 0.062,
                paper,
            );
            plate(
                s,
                icon + x * (0.18 * sign) - y * 0.23,
                x * 0.18 + y * (0.09 * sign),
                y * 0.057,
                DARK,
            );
            plate(
                s,
                icon + x * (0.52 * sign) - y * 0.09,
                x * 0.10,
                y * 0.062,
                0xe4673b,
            );
        } else {
            let page = icon + x * (0.32 * sign);
            let slope = x * 0.28 + y * (sign * 0.09);
            plate(s, page, slope, y * 0.42, DARK);
            plate(s, page - Z * 0.01 + y * 0.06, slope * 0.74, y * 0.27, paper);
        }
    }
}

fn cargo(s: &mut Scene, b: Solid, tall: bool, occupied: bool) {
    let lid = xyz(b.p, b.top);
    let half = b.top * 0.5;
    let accent = if occupied { GOLD } else { LIGHT };
    let shell = if tall { BLUE } else { AQUA };
    plate(s, lid, Z * b.radius.y, X * b.radius.x, STEEL);
    walls(s, b, DARK, |s, p, right, out, w| {
        let runs = if tall { 3 } else { 2 };
        let unit = (w - 0.2) / runs as f32;
        for i in 0..runs {
            let q = p + right * (unit * (2 * i + 1) as f32 - w + 0.2);
            plate(s, q, right * (unit - 0.045), Y * (half - 0.18), shell);
            let front = q + out * 0.015;
            if tall {
                // Painted cross braces with the steel shoe visible at each end.
                for sign in [-1., 1.] {
                    plate(
                        s,
                        front,
                        right * (unit - 0.06) + Y * (sign * (half - 0.28)),
                        Y * 0.086,
                        STEEL,
                    );
                }
            } else {
                plate(s, front, right * 0.23, Y * 0.084, DARK);
                plate(
                    s,
                    front + Y * 0.042 + out * 0.01,
                    right * 0.17,
                    Y * 0.024,
                    accent,
                );
            }
        }
        for sign in [-1., 1.] {
            let end = p + right * ((w - 0.105) * sign);
            plate(s, end, right * 0.08, Y * (half - 0.01), STEEL);
            plate(
                s,
                end + out * 0.012 + Y * (half - 0.33),
                right * 0.08,
                Y * 0.13,
                accent,
            );
            // Two corner marks seen from the overhead construction camera.
            let edge = end - out * 0.136 + Y * (half + 0.014);
            plate(
                s,
                edge - right * sign * 0.28,
                out * 0.055,
                right * 0.37,
                accent,
            );
        }
        plate(
            s,
            p + Y * (half - 0.088),
            right * (w - 0.22),
            Y * 0.047,
            accent,
        );
    });
    let front = lid - Z * b.radius.y;
    if tall {
        for side in [-1., 1.] {
            pennant(s, front + X * (side * 2.34) - Y * 1.48, 1.03, occupied);
        }
    } else {
        pennant(s, front - Y * (half * 0.95), half * 0.84, occupied);
    }
    for sign in [-1., 1.] {
        let a = X * sign * b.radius.x;
        plate(
            s,
            lid + a * 0.5 + Y * 0.012,
            Z * (b.radius.y - 0.33),
            X * 0.028,
            DARK,
        );
    }
}

fn stairs(s: &mut Scene, stand: Stand) {
    let w = X * STAIRS;
    for (i, b) in stand.steps().enumerate() {
        let p = xyz(b.p, b.top);
        if !s.needs_walker(p - Y) && !s.needs_walker(p - Y * (b.top + 1.)) {
            continue;
        }
        let tread = Z * b.radius.y;
        plate(s, p, tread, w, STEEL);
        plate(s, p - tread - Y * (RISE * 0.5), -w, Y * (RISE * 0.5), DARK);
        let mark = if i % 4 == 0 { GOLD } else { LIGHT };
        plate(
            s,
            p - tread + Y * 0.012 + Z * 0.046,
            Z * 0.039,
            X * (STAIRS - 0.062),
            mark,
        );
        let half = Y * (b.top * 0.5);
        for side in [-1., 1.] {
            let edge = p + w * side;
            plate(s, edge - half, -tread * side, half, BLUE);
            plate(
                s,
                edge + X * side * 0.012 - Y * 0.11,
                -tread * side,
                Y * 0.078,
                mark,
            );
        }
    }
}

fn boundary(s: &mut Scene, b: Solid) {
    let mid = xyz(b.p, b.top * 0.5);
    let side = X * b.radius.x;
    let height = Y * (b.top * 0.5);
    for sign in [-1., 1.] {
        plate(s, mid + Z * sign * b.radius.y, side * sign, height, DARK);
    }
    // Break up the long boundary so off-screen sections cost no actor geometry.
    let unit = b.radius.y / 15.;
    for i in 0..15 {
        let p = mid + Z * (unit * (2 * i + 1) as f32 - b.radius.y);
        if !s.needs_walker(p - Y) {
            continue;
        }
        plate(s, p + height, Z * unit, side, STEEL);
        for sign in [-1., 1.] {
            let face = p + side * sign;
            let right = -Z * sign;
            plate(s, face, right * unit, height, DARK);
            let panel = face + X * sign * 0.02;
            plate(
                s,
                panel,
                right * (unit - 0.074),
                Y * (height.y - 0.23),
                if i % 2 == 0 { BLUE } else { STEEL },
            );
            plate(
                s,
                panel + Y * (height.y - 0.13),
                right * (unit - 0.074),
                Y * 0.052,
                GOLD,
            );
            plate(
                s,
                panel + X * sign * 0.015 - Y * 0.42,
                right * (unit - 0.074),
                Y * 0.14,
                AQUA,
            );
        }
    }
}

fn fence(s: &mut Scene, b: Solid, worn: bool) {
    plate(s, xyz(b.p, b.top), Z * b.radius.y, X * b.radius.x, 0xd79755);
    walls(s, b, 0x593426, |s, p, right, out, w| {
        if w < 1. {
            return;
        }
        let pitch = w / 5.;
        for i in 0..10 {
            let x = (i as f32 - 4.5) * pitch;
            let ink = if i % 2 == 0 { 0xc77d42 } else { 0xe8a666 };
            plate(s, p + right * x, right * (pitch * 0.47), Y * 0.833, ink);
        }
        for sign in [-1., 1.] {
            let batten = p + Y * (0.52 * sign) + out * 0.018;
            plate(s, batten, right * w, Y * 0.095, 0x945023);
            for x in [-1.95, 0., 1.95] {
                plate(
                    s,
                    batten + right * x + out * 0.01,
                    right * 0.036,
                    Y * 0.036,
                    DARK,
                );
            }
        }
        let front = p + out * 0.046;
        plate(s, front, right * 1.89 + Y * 0.71, Y * 0.095, 0xad642a);
        if worn {
            for sign in [-1., 1.] {
                plate(
                    s,
                    front + out * 0.014 + right * sign * 0.22,
                    right * 0.21 + Y * sign * 0.73,
                    right * (-sign * 0.053),
                    0x422822,
                );
            }
        }
    });
}

impl Field {
    #[cfg(test)]
    pub(in crate::invasion::extraction) fn draw(&self, s: &mut Scene) {
        self.draw_for(s, false);
    }

    pub(in crate::invasion::extraction) fn draw_for(&self, s: &mut Scene, occupied: bool) {
        for b in barricades() {
            barricade_art::draw(s, b.p, b.radius, b.top);
        }
        for b in self.edges() {
            boundary(s, b);
        }
        for (i, b) in self.fences() {
            if s.needs_walker(xyz(b.p, 0.)) {
                fence(s, b, self.wood[i] < TIMBER);
            }
        }
        for (_, b) in self.deployed() {
            if [-1., 1.]
                .into_iter()
                .any(|k| s.needs_walker(xyz(b.p + Vec2::X * k, 0.)))
            {
                cargo(s, b, false, occupied);
            }
        }
        for t in self.stands() {
            if [-1., 1.]
                .into_iter()
                .any(|k| s.needs_walker(xyz(t.p + Vec2::X * k, t.deck().top * 0.5 - 1.)))
            {
                cargo(s, t.deck(), true, occupied);
            }
            stairs(s, t);
        }
    }
}
