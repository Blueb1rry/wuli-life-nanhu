//! The carbines share a support-hand anchor and a low sight line. Keep the
//! grip centered under the palm as the two fore-ends diverge around it.
use super::*;

const RECESS: u32 = 0x0e151b;
const ANODIZED: u32 = 0x303944;
const POLYMER: u32 = 0x292f30;
const RUBBER: u32 = 0x0c141c;
const SATIN: u32 = 0x52616a;

impl Body<'_> {
    // Each station specifies depth, underside, crown and half-width. The
    // longitudinal folds stay sharp while the shoulder follows the profile.
    fn carbine_case<const N: usize>(
        &mut self,
        stations: [(f32, f32, f32, f32); N],
        bevel: f32,
        tint: u32,
    ) {
        let rings = stations.map(|(z, low, high, w)| {
            let b = bevel.min((high - low) * 0.4).min(w * 0.8);
            [
                vec3(-w + b, low, z),
                vec3(w - b, low, z),
                vec3(w, low + b, z),
                vec3(w, high - b, z),
                vec3(w - b, high, z),
                vec3(-w + b, high, z),
                vec3(-w, high - b, z),
                vec3(-w, low + b, z),
            ]
        });
        let (origin, rot, unit) = (self.origin, self.r, self.unit);
        let uv = vec2(self.finish_tag(tint), 0.);
        let at = |p: Vec3| origin + rot * (p * unit);
        for (i, value) in [0.72, 0.85, 0.96, 1.09, 1., 1.09, 0.96, 0.85]
            .into_iter()
            .enumerate()
        {
            let color = shade(tint, value);
            self.b.push_smooth_grid(1, N - 1, |k, j| {
                let vertex = (i + k) % 8;
                let across = rings[j][(i + 1) % 8] - rings[j][i];
                let along = rings[(j + 1).min(N - 1)][vertex] - rings[j.saturating_sub(1)][vertex];
                let n = rot * across.cross(along).normalize();
                (at(rings[j][vertex]), uv, color, n.extend(0.))
            });
        }
        for (end, sign) in [(0, -1.), (N - 1, 1.)] {
            for indices in [[7, 0, 5, 6], [0, 1, 4, 5], [1, 2, 3, 4]] {
                let mut pts = indices.map(|i| at(rings[end][i]));
                if end == 0 {
                    pts.reverse();
                }
                self.b.quad_uv(
                    pts,
                    [uv; 4],
                    shade(tint, 0.85),
                    (rot * Vec3::Z * sign).extend(0.),
                );
            }
        }
    }

    pub(super) fn carbine_body(&mut self, id: usize, press: f32) {
        if id == 24 {
            // Upper forging, recessed split line, and a lower that drops
            // around the magazine before stepping back up over the trigger.
            self.carbine_case(
                [
                    (-168., 26., 76., 29.),
                    (-153., 21., 79., 34.),
                    (-116., 21., 79., 34.),
                    (105., 21., 79., 34.),
                    (144., 24., 77., 31.),
                    (187., 26., 72., 30.),
                ],
                12.,
                ANODIZED,
            );
            self.carbine_case(
                [
                    (-154., 4., 25., 27.),
                    (-122., -11., 25., 32.),
                    (-114., -44., 25., 33.),
                    (-18., -36., 25., 33.),
                    (-6., 1., 25., 27.),
                    (94., 1., 25., 27.),
                    (116., -10., 25., 29.),
                    (175., 5., 30., 27.),
                ],
                5.,
                DARK,
            );
            self.part(vec3(0., 80., -9.), vec3(37., 11., 315.), DARK);
            for z in [-152., -132., -112., 64., 84., 104., 124., 144.] {
                self.part(vec3(0., 87., z), vec3(46., 6., 12.), ANODIZED);
            }
            // The open cover and deflector are visible on the right only.
            self.part(vec3(34., 50., -42.), vec3(3., 24., 107.), RECESS);
            self.part(vec3(36., 50., -65.), vec3(2., 16., 54.), STEEL);
            self.part(vec3(36., 31., -42.), vec3(6., 9., 110.), DARK);
            self.tilt(vec3(36., 48., 21.), vec3(14., 26., 16.), -0.35, ANODIZED);
            self.tilt(vec3(-35., 33., -7.), vec3(9., 36., 14.), 0.26, DARK);
            self.part(
                vec3(-40. + press * 5., 45., -4.),
                vec3(6., 15., 22.),
                ANODIZED,
            );
            self.carbine_pin(vec3(33.5, 9., -103.), 5.);
            self.carbine_pin(vec3(30., 10., 119.), 5.);

            // The slim extension is visible between the threaded collar and
            // sliding cheek rest. The lower brace leaves a triangular window.
            self.barrel(49., 174., 294., 19., 19., ANODIZED);
            self.barrel(49., 186., 190., 21., 25., DARK);
            self.barrel(49., 190., 204., 25., 25., DARK);
            self.barrel(49., 204., 206., 25., 19., STEEL);
            self.carbine_case(
                [
                    (246., 26., 68., 24.),
                    (257., 14., 74., 31.),
                    (309., 14., 74., 32.),
                    (359., 8., 74., 32.),
                    (377., 3., 64., 26.),
                ],
                13.,
                POLYMER,
            );
            self.tilt(vec3(0., -24., 316.), vec3(33., 20., 156.), 0.67, POLYMER);
            self.tilt(vec3(0., 7., 289.), vec3(42., 12., 52.), 0.19, RUBBER);
            self.carbine_pad(389., 31.);
        } else if id == 12 {
            self.tilt(
                vec3(-42., 19. - 7. * press, 55.),
                vec3(8., 13., 43.),
                0.12 * press,
                STEEL,
            );
            // A continuous moulded upper wraps down at the front and around
            // the grip. Its stepped back clears the collapsing stock rails.
            self.carbine_case(
                [
                    (-168., -3., 79., 37.),
                    (-148., -13., 81., 40.),
                    (-79., -20., 81., 40.),
                    (-46., -17., 81., 39.),
                    (-15., -3., 81., 36.),
                    (62., -3., 81., 36.),
                    (102., -11., 81., 39.),
                    (147., -14., 81., 39.),
                    (172., -5., 77., 36.),
                    (187., 11., 67., 33.),
                ],
                14.,
                POLYMER,
            );
            self.shell(vec3(0., 81., -4.), vec3(45., 10., 338.), 4., DARK);
            for z in [-146., -121., -96., 65., 90., 115., 140.] {
                self.part(vec3(0., 87., z), vec3(40., 6., 15.), ANODIZED);
            }
            self.enamel(vec3(40.5, 36., -105.), 80., 29., 7., RUBBER);
            self.enamel(vec3(41., 36., -105.), 73., 22., 7., POLYMER);
            self.carbine_pin(vec3(40.5, 8., -123.), 6.);
            self.carbine_pin(vec3(39.5, 10., 131.), 6.);
            self.part(vec3(38., 54., 74.), vec3(5., 21., 103.), RECESS);
            self.part(vec3(41., 54., 101.), vec3(2., 14., 46.), ANODIZED);
            self.tilt(vec3(-40., 11., 87.), vec3(10., 12., 43.), -0.32, DARK);
            for side in [-1., 1.] {
                let x = 36. * side;
                self.part(vec3(x, 33., 88.), vec3(9., 19., 182.), RUBBER);
                self.part(vec3(x, 33., 229.), vec3(11., 12., 221.), ANODIZED);
                self.part(vec3(x, 33., 331.), vec3(14., 25., 28.), POLYMER);
            }
            self.shell(vec3(0., 34., 333.), vec3(81., 35., 26.), 8., POLYMER);
            self.carbine_pad(356., 23.);
        }
        // Clamp the sight to the top rail without entering its clear aperture.
        self.part(vec3(0., 87., -20.), vec3(45., 8., 119.), RECESS);
        self.part(vec3(-21., 84., -17.), vec3(11., 11., 53.), ANODIZED);
    }

    fn carbine_pad(&mut self, rear: f32, width: f32) {
        // Sweep from the heel to the toe with a shallow, concave back.
        let mut pad = Body {
            origin: self.point(vec3(0., 0., rear)),
            r: self.r * Quat::from_rotation_x(PI * 0.5),
            unit: self.unit,
            accent: self.accent,
            featured: self.featured,
            b: self.b,
        };
        pad.carbine_case(
            [
                (-69., -21., -5., width - 7.),
                (-53., -25., 0., width),
                (2., -25., -4., width),
                (69., -24., 0., width - 2.),
                (82., -19., -4., width - 9.),
            ],
            6.,
            RUBBER,
        );
    }

    // Flat hex heads in the side plates. Two trapezoids per side keep the
    // normal pointing out of the plate, including in the inventory preview.
    fn carbine_pin(&mut self, p: Vec3, radius: f32) {
        for side in [-1., 1.] {
            for half in [-1., 1.] {
                let pts = [(0., -1.), (0.866, -0.5), (0.866, 0.5), (0., 1.)].map(|(y, z)| {
                    self.point(vec3(
                        p.x * side,
                        p.y + y * radius * half,
                        p.z + z * radius * half * side,
                    ))
                });
                self.b.quad_uv(
                    pts,
                    [vec2(self.finish_tag(SATIN), 0.); 4],
                    c(SATIN),
                    (self.r * Vec3::X * side).extend(0.),
                );
            }
        }
        self.enamel(p + Vec3::X * 0.5, radius, radius * 0.58, 0., RECESS);
    }

    pub(super) fn carbine_guard(&mut self, id: usize, front: f32, guard: f32) {
        let length = front - guard;
        let mid = (front + guard) * 0.5;
        if id == 24 {
            // Two longitudinal rails joined by swept ribs. The windows are
            // open through the shroud, with the existing barrel visible above.
            self.shell(vec3(0., 62., mid), vec3(70., 38., length), 8., ANODIZED);
            self.shell(vec3(0., 5., mid), vec3(68., 23., length), 7., GRIP);
            for z in [front - 12., guard + 13.] {
                self.shell(vec3(0., 36., z), vec3(76., 88., 27.), 10., DARK);
                self.carbine_pin(vec3(38.5, 31., z), 7.);
            }
            for i in 1..6 {
                let z = guard + 25. + (length - 50.) * i as f32 / 6.;
                self.tilt(vec3(0., 30., z), vec3(65., 42., 13.), -0.28, STEEL);
            }
            for i in 0..10 {
                let z = front - 26. - (i as f32 + 0.5) * (length - 52.) / 10.;
                self.part(vec3(0., 84., z), vec3(43., 8., 16.), DARK);
            }
            // The angled foregrip pivots about the hand, not the rail.
            self.shell(vec3(0., -10., -215.), vec3(62., 24., 83.), 8., STEEL);
            let mut handle = Body {
                origin: self.point(vec3(0., -69., -221.)),
                r: self.r * Quat::from_rotation_x(0.23),
                unit: self.unit,
                accent: self.accent,
                featured: self.featured,
                b: self.b,
            };
            handle.shell(Vec3::ZERO, vec3(47., 111., 58.), 9., DARK);
            for i in -2..=2 {
                handle.part(vec3(0., i as f32 * 16., -27.), vec3(40., 7., 9.), STEEL);
            }
            handle.shell(vec3(0., -54., 0.), vec3(54., 15., 65.), 6., ANODIZED);
        } else if id == 12 {
            // Short moulded nose with a sunken side track and a raised lip.
            self.shell(
                vec3(0., 38., mid),
                vec3(77., 85., length + 2.),
                15.,
                POLYMER,
            );
            self.shell(vec3(0., 39., guard + 10.), vec3(82., 92., 23.), 16., RUBBER);
            self.shell(vec3(0., 81., mid), vec3(49., 13., length - 17.), 5., DARK);
            self.enamel(vec3(39., 42., mid + 6.), length - 42., 28., 0., RECESS);
            for i in 0..5 {
                let z = front - 24. - 19. * i as f32;
                self.tilt(vec3(0., 42., z), vec3(86., 20., 11.), 0.19, STEEL);
            }
            for i in 0..3 {
                self.part(
                    vec3(0., 87., front - 29. - 25. * i as f32),
                    vec3(38., 5., 13.),
                    ANODIZED,
                );
            }
            self.carbine_pin(vec3(41.5, 43., guard + 10.), 6.);
            // A separate front stop leaves daylight ahead of the folding grip.
            self.tilt(
                vec3(0., -16., guard + 18.),
                vec3(54., 63., 24.),
                -0.24,
                RUBBER,
            );
            self.shell(vec3(0., -12., -222.), vec3(68., 36., 75.), 9., DARK);
            self.carbine_pin(vec3(34.5, -13., -222.), 10.);
            self.shell(vec3(0., -77., -222.), vec3(49., 105., 61.), 11., POLYMER);
            for i in 0..5 {
                let y = -42. - i as f32 * 16.;
                self.enamel(vec3(25., y, -222.), 44., 7., 0., RUBBER);
                self.part(vec3(0., y, -252.), vec3(34., 8., 7.), RUBBER);
            }
            self.shell(vec3(0., -126., -222.), vec3(56., 16., 67.), 7., RUBBER);
        }
    }

    pub(super) fn carbine_trim(&mut self, id: usize) {
        if id == 24 {
            // Winged latch and a flared lip above the moving magazine.
            self.shell(vec3(0., 73., 175.), vec3(104., 19., 18.), 6., DARK);
            for side in [-1., 1.] {
                self.part(vec3(side * 44., 74., 185.), vec3(12., 10., 4.), STEEL);
            }
            self.tilt(vec3(0., -39., -66.), vec3(71., 12., 103.), -0.08, ANODIZED);
        } else if id == 12 {
            self.shell(vec3(0., 34., 182.), vec3(85., 38., 24.), 10., RUBBER);
            self.carbine_pin(vec3(43., 34., 182.), 6.);
            // A pair of rear release tabs visible from above the receiver.
            for side in [-1., 1.] {
                self.tilt(
                    vec3(side * 32., 76., 178.),
                    vec3(22., 17., 38.),
                    -0.16,
                    POLYMER,
                );
            }
        }
    }
}
