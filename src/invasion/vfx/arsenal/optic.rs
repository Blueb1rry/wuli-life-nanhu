//! The AWP scope uses turned profiles in the same untextured weapon batch.
//! Distances are in model units along the barrel, positive toward the eye.
use super::*;

const AXIS: Vec3 = vec3(0., 155., 0.);
const BLACK: u32 = 0x0e151b;
const SATIN: u32 = 0x52616a;
const SCALE: u32 = 0xe7e7d7;
const UV: Vec2 = vec2(-4., 0.);

impl Body<'_> {
    // Share vertices between consecutive rings. The last value tilts the normal
    // toward the eye on a turned shoulder, without rounding the flat lands.
    fn optic_rings<const N: usize>(&mut self, rings: &[(f32, f32, u32, f32)]) {
        let directions: [Vec3; N] = std::array::from_fn(|i| {
            let (s, c) = (TAU * i as f32 / N as f32).sin_cos();
            vec3(c, s, 0.)
        });
        let origin = self.point(AXIS);
        let (rot, unit) = (self.r, self.unit);
        self.b.push_smooth_grid(N, rings.len() - 1, |i, j| {
            let (z, radius, tint, tilt) = rings[j];
            let radial = directions[i % N];
            let p = origin + rot * ((radial * radius + Vec3::Z * z) * unit);
            let n = rot * (radial + Vec3::Z * tilt).normalize();
            (p, UV, shade(tint, 0.92 + 0.08 * radial.y), n.extend(0.))
        });
    }

    // Radial scallops relieve the rim above the engraved scale.
    fn scope_dial(&mut self, axis: Vec3, size: f32) {
        let center = AXIS - Vec3::Z * 53.;
        let tangent = axis.cross(Vec3::Z);
        let directions: [Vec3; 16] = std::array::from_fn(|i| {
            let (s, c) = (TAU * i as f32 / 16.).sin_cos();
            tangent * s + Vec3::Z * c
        });
        let profile = [
            (19., 0.86, BLACK),
            (45., 0.86, DARK),
            (47., 1., SATIN),
            (57., 1., GRIP),
            (60., 0.84, STEEL),
            (60., 0., BLACK),
        ];
        let (origin, rot, unit) = (self.point(center), self.r, self.unit);
        self.b.push_smooth_grid(16, profile.len() - 1, |i, j| {
            let (height, radius, tint) = profile[j];
            let radial = directions[i % 16];
            let tooth = (2..=3).contains(&j) && i % 2 == 1;
            let radius = size * radius - if tooth { 2.7 } else { 0. };
            let p = origin + rot * ((axis * height + radial * radius) * unit);
            let normal = if j >= 4 { axis } else { radial };
            (
                p,
                UV,
                c(if tooth { BLACK } else { tint }),
                (rot * normal).extend(0.),
            )
        });

        self.hex_socket(center + axis * 60.25, axis);
        for i in 0..16 {
            let a = directions[i];
            let b = directions[(i + 1) % 16];
            let normal = (a + b).normalize();
            let mid = center + (a + b) * (size * 0.43) + normal * 0.4;
            let line = (b - a).normalize() * if i % 4 == 0 { 1.4 } else { 0.8 };
            let tip = mid + axis * 44.;
            let base = mid + axis * if i % 4 == 0 { 35. } else { 39. };
            self.b.quad_uv(
                [base - line, base + line, tip + line, tip - line].map(|p| self.point(p)),
                [UV; 4],
                c(if i == 0 { BRASS } else { SCALE }),
                (rot * normal).extend(0.),
            );
        }
    }

    fn hex_socket(&mut self, at: Vec3, axis: Vec3) {
        let tangent = axis.cross(Vec3::Z);
        let (origin, rot, unit) = (self.point(at), self.r, self.unit);
        self.b.push_smooth_grid(6, 2, |i, j| {
            let (s, co) = (TAU * i as f32 / 6.).sin_cos();
            let radial = tangent * s + Vec3::Z * co;
            let (radius, height, tint) = [(7., 0., SATIN), (4., 1.4, EDGE), (0., 1.2, BLACK)][j];
            let p = origin + rot * ((radial * radius + axis * height) * unit);
            let n = if j == 0 {
                (axis + 0.5 * radial).normalize()
            } else {
                axis
            };
            (p, vec2(-5., 0.), c(tint), (rot * n).extend(0.))
        });
    }

    pub(super) fn precision_scope(&mut self) {
        self.optic_rings::<12>(&[
            (-318., 0., 0x192c3b, -6.),
            (-318., 54., 0x2b4750, -4.),
            (-319., 58., BLACK, -1.),
            (-315., 60., STEEL, 0.),
            (-294., 60., DARK, 0.),
            (-291., 57., SATIN, 0.5),
            (-282., 55., GRIP, 0.3),
            (-213., 32., STEEL, 0.22),
            (68., 32., DARK, 0.),
        ]);
        // The last ring meets the 24-sided rear lens exactly at z = 139.
        self.optic_rings::<24>(&[
            (61., 30., DARK, 0.),
            (73., 34., SATIN, -0.3),
            (96., 49., GRIP, -0.6),
            (104., 53., self.accent, 0.),
            (108., 53., self.accent, 0.),
            (110., 53., BLACK, 0.),
            (114., 55., STEEL, 0.),
            (124., 55., GRIP, 0.),
            (128., 53., BLACK, 0.3),
            (132., 55., DARK, -0.3),
            (139., 54., STEEL, 0.),
        ]);
        // On the ocular side the witness mark is long enough to read at
        // hip fire. Lay it on the existing 24-sided land, clear of the glass.
        for i in 0..10 {
            let angle = (i as f32 + 4.5) * TAU / 24.;
            let (s, cos) = angle.sin_cos();
            let normal = vec3(cos, s, 0.);
            let line = vec3(-s, cos, 0.) * if i == 3 { 2. } else { 1.1 };
            let tip = AXIS + normal * 54.95 + Vec3::Z * 123.;
            let base = tip - Vec3::Z * if i % 3 == 0 { 8. } else { 4. };
            self.b.quad_uv(
                [base - line, base + line, tip + line, tip - line].map(|p| self.point(p)),
                [UV; 4],
                c(if i == 3 { BRASS } else { SCALE }),
                (self.r * normal).extend(0.),
            );
        }
        self.glass(155., 54.);
        for z in [-164., 40.] {
            self.part(vec3(0., 104., z), vec3(54., 42., 39.), GRIP);
            self.optic_rings::<12>(&[
                (z - 18., 31., BLACK, -1.),
                (z - 14., 40., SATIN, -0.3),
                (z + 14., 40., GRIP, 0.3),
                (z + 18., 31., BLACK, 1.),
            ]);
            self.hex_socket(vec3(-27.3, 103., z), Vec3::NEG_X);
        }
        self.scope_dial(Vec3::Y, 27.);
        self.scope_dial(Vec3::NEG_X, 23.);
    }

    // Sections run from muzzle to shoulder. Each carries a different lower
    // edge, comb height and half-width. Follow both the side bevel and the
    // change in section for a continuous highlight on the moulded surface.
    fn stock_skin(&mut self, sections: &[(f32, f32, f32, f32)], tint: u32) {
        let cut = |i: usize, j: usize| {
            let (z, lo, hi, w) = sections[j];
            let bevel = (0.29 * (hi - lo)).min(w * 0.32);
            let side = if (1..=4).contains(&i) { 1. } else { -1. };
            let top = (3..=6).contains(&i);
            let flat = matches!(i, 2 | 3 | 6 | 7);
            let x = if flat { w } else { w - bevel };
            let dy = if flat { bevel } else { 0. };
            vec3(x * side, if top { hi - dy } else { lo + dy }, z)
        };
        let (origin, rot, unit) = (self.origin, self.r, self.unit);
        let last = sections.len() - 1;
        let uv = vec2(self.finish_tag(tint), 0.);
        self.b.push_smooth_grid(8, last, |i, j| {
            let i = i % 8;
            let p = cut(i, j);
            let along = cut(i, (j + 1).min(last)) - cut(i, j.saturating_sub(1));
            let prev = cut((i + 7) % 8, j);
            let next = cut((i + 1) % 8, j);
            let around = (next - p).normalize() + (p - prev).normalize();
            let n = rot * around.cross(along).normalize();
            let tone = match i {
                0 | 1 => 0.69,
                2 | 7 => 0.84,
                _ => 1.,
            };
            (
                origin + rot * (p * unit),
                uv,
                shade(tint, tone),
                n.extend(0.),
            )
        });
        for (j, sign) in [(0, -1.), (last, 1.)] {
            for ids in [[7, 0, 5, 6], [0, 1, 4, 5], [1, 2, 3, 4]] {
                let mut points = ids.map(|i| self.point(cut(i, j)));
                if j == 0 {
                    points.reverse();
                }
                self.b.quad_uv(
                    points,
                    [uv; 4],
                    shade(tint, 0.85),
                    (rot * Vec3::Z * sign).extend(0.),
                );
            }
        }
    }

    pub(super) fn precision_body(&mut self) {
        // The fore-end flares around the magazine well, narrows above the
        // trigger and rises into the bridge behind the grip.
        self.stock_skin(
            &[
                (-277., -7., 49., 36.),
                (-203., -9., 43., 37.),
                (-124., -18., 43., 40.),
                (31., -18., 43., 40.),
                (60., 1., 41., 35.),
                (159., 3., 41., 34.),
                (194., -8., 36., 34.),
                (233., -8., 31., 33.),
                (267., 8., 31., 29.),
                (291., 13., 38., 29.),
                (333., 6., 47., 32.),
                (355., -10., 46., 34.),
                (425., -26., 46., 35.),
            ],
            self.accent,
        );
        // A separate lower strut and swept heel leave an actual through-hole
        // between the palm and the butt. The grip still owns the hand anchor.
        self.stock_skin(
            &[
                (218., -131., -113., 24.),
                (248., -139., -109., 32.),
                (270., -133., -103., 29.),
                (298., -123., -91., 26.),
                (319., -115., -75., 27.),
                (331., -107., -45., 29.),
                (337., -103., -12., 30.),
                (346., -105., 17., 32.),
                (369., -110., 27., 34.),
                (426., -122., 33., 36.),
            ],
            self.accent,
        );
        // Rounded cheekpiece and the compressible rubber shoulder pad.
        self.stock_skin(
            &[
                (264., 28., 34., 22.),
                (282., 31., 48., 31.),
                (309., 37., 61., 34.),
                (393., 42., 62., 34.),
                (411., 44., 57., 32.),
                (415., 44., 50., 28.),
            ],
            GRIP,
        );
        self.stock_skin(
            &[
                (417., -116., 47., 34.),
                (425., -124., 52., 38.),
                (438., -122., 48., 37.),
                (443., -117., 42., 33.),
            ],
            0x0c151e,
        );

        // Blued action, tapered rear shroud and a narrow dovetail. The port
        // bedding ends at x=42 against the existing moving bolt hardware.
        self.barrel(60., -274., -276., 30., 27., SATIN);
        self.barrel(60., -274., -239., 30., 30., STEEL);
        self.barrel(60., -239., 93., 30., 29., DARK);
        self.barrel(60., 93., 141., 29., 26., STEEL);
        self.barrel(60., 141., 160., 26., 21., GRIP);
        self.barrel(60., 160., 161., 21., 0., BLACK);
        self.barrel(60., 161., 163., 10., 0., SATIN);
        self.part(vec3(0., 87., -72.), vec3(42., 10., 304.), DARK);
        self.part(vec3(29., 48., 70.), vec3(26., 28., 153.), DARK);
    }

    pub(super) fn precision_trim(&mut self) {
        // Flush fasteners on the magazine well and cheekpiece only.
        for side in [-1., 1.] {
            for (x, y, z) in [(40.3, 14., -91.), (34.3, 52., 365.)] {
                self.hex_socket(vec3(x * side, y, z), Vec3::X * side);
            }
        }
    }
}
