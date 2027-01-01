//! AK support hand, curved magazine and charging handle share the live
//! magazine clock. Stowing the rifle clears all three transforms together.
use super::*;

pub(super) fn handle(stroke: f32) -> Vec3 {
    vec3(64., 76., -103. + 123. * stroke)
}

impl Body<'_> {
    // The two pieces share a longitudinal grain but have different profiles.
    // A swelling palm rest and rolled ends catch the light as the gun banks.
    fn wood_panel(&mut self, a: f32, b: f32, y: f32, width: f32, height: f32) {
        let sections = [
            (a, 0., -1.),
            (a, 0.82, -0.9),
            (a + 5., 0.87, -0.15),
            (a + 26., 0.91, -0.04),
            (a + (b - a) * 0.56, 1., 0.),
            (b - 32., 0.96, 0.05),
            (b - 6., 0.88, 0.17),
            (b, 0.83, 0.92),
            (b, 0., 1.),
        ];
        let (origin, r, unit, wood) = (self.origin, self.r, self.unit, self.accent);
        let material = self.finish_tag(wood);
        self.b.push_smooth_grid(16, sections.len() - 1, |i, j| {
            let (z, size, bevel) = sections[j];
            let (s, c) = (TAU * i as f32 / 16.).sin_cos();
            let round = |x: f32| x * (1.34 - 0.34 * x * x);
            let local = vec3(width * round(c) * size, y + height * round(s) * size, z);
            let n = vec3(
                c * height * (1.34 - 1.02 * s * s) * size,
                s * width * (1.34 - 1.02 * c * c) * size,
                bevel * 36.,
            );
            let tint = shade(wood, (0.87 + 0.13 * s) * (0.60 + 0.40 * size));
            (
                origin + r * (local * unit),
                vec2(material + 0.001 * local.y, 0.001 * local.z),
                tint,
                (r * n.normalize()).extend(0.),
            )
        });
    }

    pub(super) fn wood_guard(&mut self, front: f32, guard: f32) {
        self.wood_panel(guard + 12., front - 9., 14., 38., 29.);
        self.barrel(74., front + 3., guard + 24., 14., 12., STEEL);
        self.wood_panel(guard + 84., front - 49., 70., 32., 19.);
        // Leave the tube visible through the seam between the wooden halves.
        for z in [guard + 80., front - 44.] {
            self.band(74., z, 18., 11., DARK);
        }
        self.tilt(vec3(0., 66., guard + 36.), vec3(32., 53., 27.), 0.53, DARK);
        self.band(55., guard + 26., 25., 31., STEEL);
        self.shell(vec3(0., 14., guard + 10.), vec3(68., 55., 12.), 13., STEEL);
        self.shell(vec3(0., 29., front - 7.), vec3(73., 91., 17.), 12., DARK);
        self.shell(vec3(0., 76., front - 20.), vec3(52., 30., 62.), 7., STEEL);
        self.part(vec3(0., 91., front - 13.), vec3(34., 6., 43.), DARK);
        for i in 0..3 {
            self.part(
                vec3(0., 95., front - 23. + i as f32 * 9.),
                vec3(16., 2., 3.),
                EDGE,
            );
        }
        // Open ears protect the front post without masking the sight line.
        let post = -LENGTH[23] + 102.;
        self.band(55., post, 23., 25., DARK);
        self.shell(vec3(0., 76., post), vec3(39., 17., 21.), 4., STEEL);
        for side in [-1., 1.] {
            let p = vec3(18. * side, 99., post);
            self.tube(vec3(14. * side, 80., post), p, 5., 4., DARK);
            self.tube(p, p + vec3(-6. * side, 11., 0.), 4., 3., STEEL);
        }
    }

    pub(super) fn ak_bolt(&mut self, stroke: f32) {
        let handle = handle(stroke);
        self.part(vec3(43., 60., 16.), vec3(4., 22., 164.), DARK);
        self.part(vec3(46., 60., 16.), vec3(3., 14., 159.), 0x0c141c);
        self.shell(vec3(48., 60., handle.z), vec3(9., 18., 33.), 3., STEEL);
        self.tube(handle - Vec3::X * 29., handle, 9., 7., EDGE);
        self.tube(
            handle - Vec3::X * 8.,
            handle + Vec3::X * 17.,
            10.,
            12.,
            STEEL,
        );
        for d in [0., 5., 10.] {
            let p = handle + Vec3::X * d;
            self.tube(p, p + Vec3::X * 2., 12., 12., DARK);
        }
        let end = handle + Vec3::X * 17.;
        self.tube(end, end + Vec3::X * 2., 12., 0., EDGE);
    }
}

#[test]
fn ak_guard_has_two_grained_panels_below_the_sight_line() {
    let mut batch = VfxBatch::new_collector(None);
    let mut body = Body {
        b: &mut batch,
        origin: Vec3::ZERO,
        r: Quat::IDENTITY,
        unit: 0.001,
        accent: 0xa85424,
        featured: true,
    };
    body.wood_guard(-168., -LENGTH[23] * 0.71);
    let meshes = batch.finish_collected();
    assert_eq!(meshes.len(), 1);
    let mut panels = [false; 2];
    for v in &meshes[0].vertices {
        assert!(v.normal.is_finite() && v.position.is_finite() && v.uv.is_finite());
        assert!(v.position.y < 0.117);
        if (-7.1..-6.8).contains(&v.uv.x) {
            let p = v.position;
            assert!((v.uv.y - p.z).abs() < 0.00001);
            panels[usize::from(p.y > 0.047)] = true;
        }
    }
    assert_eq!(panels, [true; 2]);
}
