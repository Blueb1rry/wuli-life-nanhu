//! Interpretive fittings for the two entrance bays. Keep the centre clear
//! for the library route, including both lanes of the defence encounter.
use super::*;

const JADE: u32 = 0x30776e;
const INK: u32 = 0x233841;
const PAPER: u32 = 0xfff1d1;

fn plaque(s: &mut Scene, p: Vec3, w: f32, h: f32, n: u32) {
    let a = Vec3::X * (w * 0.5);
    let b = Vec3::Y * (h * 0.5);
    s.quad(
        [p - a - b, p + a - b, p + a + b, p - a + b],
        c(n),
        geometry::surface(n),
    );
}

// Render the same open volume on the floor and on the catalogue screens.
fn volume(s: &mut Scene, p: Vec3, up: Vec3, r: f32, n: u32) {
    for side in [-1., 1.] {
        let point = |x: f32, y: f32| p + (Vec3::X * (x * side) + up * y) * r;
        for (a, ha, b, hb) in [(0.04, 0., 0.48, 0.16), (0.48, 0.16, 0.89, 0.19)] {
            s.face(
                [
                    point(a, ha - 0.49),
                    point(b, hb - 0.49),
                    point(b, hb + 0.36),
                    point(a, ha + 0.36),
                ],
                c(n),
            );
        }
        s.face(
            [
                point(0., -0.69),
                point(1., -0.44),
                point(1., -0.36),
                point(0., -0.61),
            ],
            c(n),
        );
    }
}

fn inlay(s: &mut Scene) {
    // Two thin stone borders frame the long sightline rather than covering
    // the whole tiled floor. At the cross-aisles they turn into the wings.
    for k in [-1., 1.] {
        s.floor(k * 3.52, 0., 0.22, 48.26, 0.045, 0x48615d);
        s.floor(k * 3.52, 0., 0.036, 48.26, 0.049, BRASS);
        for end in [-1., 1.] {
            s.floor(k * 15.39, end * 24., 23.38, 0.14, 0.045, 0x48615d);
            s.floor(k * 15.39, end * 24., 23.38, 0.033, 0.049, BRASS);
            s.floor(k * 3.52, end * 24., 0.42, 0.42, 0.052, BRASS);
            s.floor(k * 3.52, end * 24., 0.27, 0.27, 0.056, INK);
        }
    }
    s.oval(0., 0.043, 0., 2.7, 2.7, 0x546861);
    s.oval(0., 0.048, 0., 2.57, 2.57, BRASS);
    s.oval(0., 0.053, 0., 2.51, 2.51, 0x48615d);
    volume(s, Vec3::Y * 0.061, Vec3::Z, 1.62, 0xe9dec1);
}

fn sign(s: &mut Scene, k: f32, end: f32, accent: u32) {
    let x = k * 5.12;
    let z = end * 22.82;
    for u in [-1.4, 1.4] {
        s.rod(
            vec3(x + u, 3.86, z),
            vec3(x + u, 4.8, z),
            0.021,
            0.021,
            FRAME,
            4,
        );
    }
    s.cube(x, 3.62, z, 4.18, 0.62, 0.14, INK);
    s.floor(x, z, 4., 0.078, 3.306, LIGHT);
    // Reuse an existing atlas tile on both faces. A matching coloured
    // arrow remains legible even when the text is under a dozen pixels.
    for face in [-1., 1.] {
        s.yaw = if face < 0. { PI } else { 0. };
        s.board(
            "自习室",
            vec3((x - k * 0.34) * face, 3.62, z * face + 0.083),
            3.39,
            0.53,
            BLUE,
        );
        s.yaw = 0.;
        let p = vec3(x + k * 1.73, 3.62, z + face * 0.083);
        plaque(s, p, 0.58, 0.53, accent);
        let tip = p + vec3(k * 0.16, 0., face * 0.008);
        plaque(s, tip - Vec3::X * k * 0.19, 0.31, 0.056, PAPER);
        for v in [-0.14, 0.14] {
            let toe = tip + vec3(-k * 0.14, v, 0.);
            let d = Vec3::X * (k * 0.081);
            s.face([tip, toe, toe - d, tip - d], c(PAPER));
        }
    }
}

// Narrow, flush enamel band along the stone fascia. The window above
// remains unobstructed for people looking down from the gallery.
fn fascia(s: &mut Scene, end: f32) {
    let y = LEVEL + 0.14;
    let z = end * (END - 0.232);
    s.yaw = if end > 0. { PI } else { 0. };
    s.board("南湖图书馆", vec3(0., y, -z.abs()), 4.78, 0.86, BLUE);
    s.yaw = 0.;
    for k in [-1., 1.] {
        let accent = reading::zone(k);
        let at = |x: f32, dy, d| vec3(x * k, y + dy, z - end * d);
        plaque(s, at(2.91, 0., 0.), 0.93, 0.86, accent);
        volume(s, at(2.91, 0., 0.012), Vec3::Y, 0.35, PAPER);
        for row in [-1., 1.] {
            plaque(s, at(7.44, row * 0.323, 0.), 7.98, 0.043, BRASS);
        }
        for i in 0..8 {
            let h = 0.19 + 0.086 * ((i * 5) % 4) as f32;
            let ink = [accent, BRASS, BLUE, 0x79928a][i % 4];
            plaque(
                s,
                at(3.65 + i as f32 * 0.199, h * 0.5 - 0.235, 0.),
                0.145,
                h,
                ink,
            );
        }
    }
}

fn catalogue(s: &mut Scene, k: f32, accent: u32) {
    // Recess the catalogue stations against the north walnut screens.
    // Only the cabinet, ledge and terminal have substantial collision.
    let x = k * 5.35;
    shade_floor(s, x, -18.32, 1.65, 1.31, 0.049);
    s.cube(x, 0.5, -18.24, 1.04, 0.93, 0.70, 0xe6e2d6);
    s.cube(x, 0.97, -18.33, 1.13, 0.083, 0.87, INK);
    s.cube(x, 1.46, -18.05, 1.04, 0.91, 0.26, 0xf0e8d9);
    let at = |y, z| vec3(x, y, z);
    plaque(s, at(0.134, -18.598), 1.04, 0.18, FRAME);
    plaque(s, at(0.68, -18.599), 0.72, 0.18, INK);
    plaque(s, at(0.64, -18.606), 0.62, 0.016, 0x8bd9c0);
    plaque(s, at(1.48, -18.19), 0.9, 0.68, INK);
    plaque(s, at(1.48, -18.196), 0.815, 0.591, accent);
    volume(s, at(1.54, -18.201), Vec3::Y, 0.21, PAPER);
    for i in [-1., 0., 1.] {
        plaque(
            s,
            at(1.286, -18.205) + Vec3::X * (0.218 * i),
            0.187,
            0.052,
            PAPER,
        );
    }
    s.floor(x, -18.48, 0.62, 0.39, 1.016, 0x69858b);
    s.floor(x, -18.48, 0.48, 0.26, 1.02, INK);
    s.floor(x, -18.48, 0.4, 0.02, 1.024, LIGHT);
}

fn counter(s: &mut Scene) {
    // The interactable field guide stays at x=0.13 on the original desk.
    shade_floor(s, 0., 26., 6.76, 2.13, 0.045);
    for end in [-1., 1.] {
        let z = 26. + end * 0.67;
        for (y, h, color) in [(0.094, 0.12, INK), (0.91, 0.036, LIGHT)] {
            plaque(s, vec3(0., y, z), 5.79, h, color);
        }
        for k in [-1., 1.] {
            for j in 0..10 {
                let x = k * (1.54 + j as f32 * 0.141);
                plaque(s, vec3(x, 0.52, z), 0.058, 0.73, 0x6c4832);
            }
        }
    }
    s.yaw = PI;
    s.board("图书借还", vec3(0., 0.58, -25.307), 2.85, 0.56, BLUE);
    s.yaw = 0.;
    for k in [-1., 1.] {
        let x = k * 1.65;
        s.floor(x, 25.65, 0.54, 0.21, 1.033, INK);
        for i in 0..4 {
            s.floor(x, 25.59 + i as f32 * 0.041, 0.48, 0.023, 1.038, 0x64757b);
        }
        let x = 2.48 * k;
        for (i, color) in [JADE, BLUE, 0xb04d32].into_iter().enumerate() {
            let y = 1.064 + i as f32 * 0.073;
            let x = x - i as f32 * 0.033 * k;
            s.cube(x, y, 26.08, 0.43, 0.073, 0.29, color);
            plaque(s, vec3(x, y, 26.23), 0.41, 0.046, PAPER);
        }
    }
}

pub(super) fn build(s: &mut Scene) {
    inlay(s);
    counter(s);
    for k in [-1., 1.] {
        fascia(s, k);
        let accent = reading::zone(k);
        catalogue(s, k, accent);
        for end in [-1., 1.] {
            sign(s, k, end, accent);
        }
    }
}

#[test]
fn entrance_fittings_leave_the_axial_aisle_and_counter_access_clear() {
    let mut s = Scene::stage();
    let origin = xyz(CENTER, DECK);
    s.origin = origin;
    build(&mut s);
    assert_eq!(s.origin, origin);
    assert_eq!(s.yaw, 0.);
    let blocked = |x, z| {
        let p = CENTER + pt(x, z);
        s.contact_candidates(p)
            .any(|o| o.overlaps(p, 0.4, DECK, DECK + 2.1))
    };
    for k in [-1., 1.] {
        assert!(blocked(k * 5.35, -18.24));
        for i in -136..=128 {
            assert!(!blocked(k * 3.85, i as f32 * 0.25));
        }
    }
    for z in [-30.6, -23., -15., 0., 24., 27.65, 30.6] {
        assert!(!blocked(0., z));
    }
}
