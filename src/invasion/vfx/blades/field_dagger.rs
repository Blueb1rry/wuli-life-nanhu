//! The single knife. Sections run from the pommel to the tip in millimetres,
//! with the cutting edge on -X and a mirror plane through the tang.
use super::*;

impl Tool<'_> {
    pub(super) fn field_dagger(&mut self) {
        let rubber = self.tone(3, 0x111216);
        let grip = self.tone(0, 0x212227);
        let steel = self.tone(1, 0x323339);
        let rim = self.tone(2, 0x53565b);
        // Height, finger side, backstrap and half depth. The four scallops
        // line up with the curled fingers in the reversed grip.
        self.hilt(
            &[
                (-89., -17., 12., 0.),
                (-86., -23., 17., 12.),
                (-81., -24., 19., 16.),
                (-77., -23., 19., 16.),
            ],
            [rubber, steel, grip, steel, rubber],
        );
        // A recessed dark fastener with a narrow steel ring at the butt.
        for (radius, depth, color) in [(0.0055, 0.0162, rim), (0.0037, 0.0166, rubber)] {
            self.inlay(
                vec3(0., -0.077, -depth),
                vec3(0., -0.077, depth),
                radius,
                color,
            );
        }
        self.hilt(
            &[
                (-77., -23., 19., 16.),
                (-70., -20., 19., 15.),
                (-52., -18., 20., 15.),
                (-42., -21., 20., 15.),
                (-37., -18., 20., 15.),
                (-31., -16., 20., 15.),
                (-24., -17., 20., 15.),
                (-20., -21., 20., 15.),
                (-15., -18., 20., 15.),
                (-10., -16., 20., 15.),
                (-3., -17., 20., 15.),
                (1., -21., 20., 15.),
                (6., -18., 20., 15.),
                (11., -16., 20., 15.),
                (18., -17., 19., 15.),
                (22., -20., 19., 15.),
                (27., -17., 19., 15.),
                (34., -15., 18., 15.),
                (42., -16., 17., 15.),
                (52., -21., 17., 15.),
                (57., -24., 19., 16.),
            ],
            [rubber, steel, grip, grip, rubber],
        );
        // Swept channels across both grip scales.
        for side in [-1., 1.] {
            for y in [-42_f32, -20., 1., 22.] {
                let row = |x, offset: f32, width| {
                    let point = |dy: f32| vec3(x, y + offset + dy, side * 15.4) * 0.001;
                    [point(0.), point(width)]
                };
                let cut = [
                    row(-8., 0., 1.),
                    row(-4., 6., 2.8),
                    row(2., 10., 2.4),
                    row(10., 13., 0.3),
                ];
                for pair in cut.windows(2) {
                    let [a, b] = pair[0];
                    let [c, d] = pair[1];
                    self.face(
                        if side > 0. {
                            [a, c, d, b]
                        } else {
                            [b, d, c, a]
                        },
                        rubber,
                    );
                }
            }
        }
        self.hilt(
            &[
                (57., -24., 19., 16.),
                (63., -30., 22., 17.),
                (69., -38., 30., 17.),
                (74., -40., 33., 16.),
                (78., -37., 31., 13.),
                (81., -25., 24., 10.),
                (82., -24., 23., 0.),
            ],
            [rubber, steel, grip, steel, rubber],
        );
        self.inlay(
            vec3(0., 0.068, -0.0175),
            vec3(0., 0.068, 0.0175),
            0.005,
            rim,
        );
        self.inlay(
            vec3(0., 0.068, -0.018),
            vec3(0., 0.068, 0.018),
            0.003,
            rubber,
        );
        self.field_blade();
    }

    fn hilt(&mut self, sections: &[(f32, f32, f32, f32)], colors: [u32; 5]) {
        for side in [1., -1.] {
            let row = |(y, l, r, d): (f32, f32, f32, f32)| {
                let point = |x, z| vec3(x, y, side * d * z) * 0.001;
                [
                    point(l, 0.),
                    point(l + 3., 0.72),
                    point(l + 8., 1.),
                    point(r - 7., 1.),
                    point(r - 2., 0.68),
                    point(r, 0.),
                ]
            };
            for pair in sections.windows(2) {
                let a = row(pair[0]);
                let b = row(pair[1]);
                for (i, color) in colors.into_iter().enumerate() {
                    let mut p = [a[i], a[i + 1], b[i + 1], b[i]];
                    if side < 0. {
                        p.reverse();
                    }
                    self.face(p, color);
                }
            }
        }
    }

    fn field_blade(&mut self) {
        // Height, belly, primary grind, swedge and spine. Only the spine
        // dips into each flute so the grind stays straight under the teeth.
        const HEEL: &[(f32, f32, f32, f32, f32)] = &[
            (79., -21., -12., 20., 22.),
            (84., -20., -12., 20., 22.),
            (89., -18., -12., 20., 22.),
            (95., -20., -12., 20., 22.),
            (102., -28., -12., 20., 22.),
            (109., -29., -9., 20., 22.),
            (124., -29., -7., 20., 22.),
            (133., -29., -7., 18., 22.),
        ];
        const POINT: &[(f32, f32, f32, f32, f32)] = &[
            (220., -29., -7., 12., 22.),
            (230., -28.5, -7., 11., 21.),
            (246., -27., -7., 9., 17.),
            (259., -24., -6., 7., 13.),
            (271., -19., -5., 5., 9.),
            (281., -13., -3., 3., 5.),
            (289., -6.5, -1.5, 1.5, 2.),
            (295., 0., 0., 0., 0.),
        ];
        const FLUTE: [(f32, f32); 5] = [(0., 22.), (1., 19.), (3., 17.), (6., 17.), (8., 22.)];
        const TEETH: usize = 8 * FLUTE.len();
        let profile: [_; HEEL.len() + TEETH + POINT.len()] = std::array::from_fn(|i| {
            if i < HEEL.len() {
                return HEEL[i];
            }
            let j = i - HEEL.len();
            if j >= TEETH {
                return POINT[j - TEETH];
            }
            let (dy, spine) = FLUTE[j % FLUTE.len()];
            (
                140. + (j / FLUTE.len()) as f32 * 10. + dy,
                -29.,
                -7.,
                14.,
                spine,
            )
        });
        if let Some(finish) = self.finish {
            let outline = profile.map(|(y, l, _, _, r)| (y / 1000., l / 1000., r / 1000.));
            self.paint_facets(&outline, finish);
            return;
        }

        for side in [1., -1.] {
            let row = |(y, l, grind, swedge, r): (f32, f32, f32, f32, f32)| {
                let depth = ((r - l) / 36.).min(1.);
                let point = |x, z| vec3(x, y, side * depth * z) / 1000.;
                [
                    point(l, 0.),
                    point(l + 3.4 * depth, 0.7),
                    point(grind, 5.8),
                    point(swedge, 5.8),
                    point(r, 0.),
                ]
            };
            for pair in profile.windows(2) {
                let a = row(pair[0]);
                let b = row(pair[1]);
                let edge = if pair[0].0 < 102. { 0x28292d } else { 0xf6f9ff };
                for (i, color) in [edge, 0x141519, 0x303136, 0x53545a].into_iter().enumerate() {
                    let mut p = [a[i], a[i + 1], b[i + 1], b[i]];
                    if side < 0. {
                        p.swap(1, 3);
                    }
                    self.face(p, color);
                }
            }
        }
    }
}
