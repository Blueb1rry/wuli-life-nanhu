//! Distinct silhouettes for the close-up set. Profiles are in the same
//! coordinate frame as the support hand and the detachable magazine.
use super::*;

impl Body<'_> {
    // The narrow neck, comb, heel and toe share rings. Use object coordinates
    // for the fibres, including when the butt rolls through the light.
    fn walnut(&mut self) {
        let rings = [
            (164., 2., 63., 23.),
            (186., 3., 62., 28.),
            (224., 4., 58., 24.),
            (247., -1., 58., 23.),
            (272., -19., 66., 27.),
            (309., -41., 68., 30.),
            (378., -69., 60., 33.),
            (387., -70., 59., 33.),
        ];
        let (origin, rot, unit, tint) = (self.origin, self.r, self.unit, self.accent);
        self.b.push_smooth_grid(16, rings.len() - 1, |i, j| {
            let (z, lo, hi, w) = rings[j];
            let (s, cx) = (TAU * i as f32 / 16.).sin_cos();
            let h = (hi - lo) * 0.5;
            let round = |q: f32| q * (1.36 - 0.36 * q * q);
            let p = vec3(round(cx) * w, lo + h * (1. + round(s)), z);
            let axis = |ring: (f32, f32, f32, f32)| {
                let (z, b, t, w) = ring;
                vec3(round(cx) * w, b + (t - b) * 0.5 * (1. + round(s)), z)
            };
            let tangent =
                axis(rings[(j + 1).min(rings.len() - 1)]) - axis(rings[j.saturating_sub(1)]);
            let n = vec3(
                -s * w * (1.36 - 1.08 * cx * cx),
                cx * h * (1.36 - 1.08 * s * s),
                0.,
            )
            .cross(tangent)
            .normalize();
            let lit = (0.91 + 0.09 * s)
                * if j == 0 || j == rings.len() - 1 {
                    0.7
                } else {
                    1.
                };
            (
                origin + rot * (unit * p),
                vec2(-7. + p.y * 0.001, p.z * 0.001),
                shade(tint, lit),
                (rot * n).extend(0.),
            )
        });
        self.shell(vec3(0., -5., 389.), vec3(69., 133., 10.), 15., DARK);
        self.shell(vec3(0., -5., 394.), vec3(64., 126., 4.), 14., GRIP);
        for y in [34., -45.] {
            self.barrel(y, 396., 397., 4., 0., STEEL);
        }
        self.band(27., 187., 40., 10., DARK);
        self.enamel(vec3(33., -23., 368.), 22., 7., 2., DARK);
    }

    pub(super) fn stamped_body(&mut self, load: Option<ReloadMotion>) {
        self.walnut();
        self.shell(vec3(0., 24., 8.), vec3(78., 77., 354.), 6., 0x303944);
        self.shell(vec3(0., 55., 10.), vec3(81., 19., 354.), 4., DARK);
        // Pressed, round-topped cover with transverse stiffening ridges.
        self.barrel(56., 181., -162., 31., 30., STEEL);
        self.barrel(56., 181., 188., 31., 24., STEEL);
        self.barrel(56., 188., 189., 24., 0., DARK);
        self.shell(vec3(0., 70., 188.), vec3(21., 13., 14.), 4., STEEL);
        for z in [-91., -42., 87.] {
            self.band(56., z, 32., 6., 0x404b59);
        }
        self.ak_bolt(load.map_or(0., rack));
        self.enamel(vec3(39.7, 23., -71.), 73., 21., 0., DARK);
        self.enamel(vec3(40., 23., -71.), 60., 13., 0., 0x394856);
        self.enamel(vec3(39.8, -8., 4.), 310., 4., 0., STEEL);
        for (z, y) in [
            (-145., 36.),
            (-122., 12.),
            (29., 15.),
            (82., 21.),
            (110., 34.),
            (164., 12.),
        ] {
            for side in [-1., 1.] {
                let head = vec3(side * 39., y, z);
                self.tube(head, head + Vec3::X * side * 3., 5., 3.5, 0x536574);
                self.tube(
                    head + Vec3::X * side * 3.,
                    head + Vec3::X * side * 3.7,
                    3.5,
                    0.,
                    STEEL,
                );
            }
        }
        self.tilt(vec3(44., 30., 40.), vec3(5., 10., 147.), -0.105, STEEL);
        self.part(vec3(49., 22., -32.), vec3(14., 8., 15.), EDGE);
    }

    pub(super) fn curved_mag(&mut self, m: &Magazine, ak: bool) {
        let (rot, unit, origin) = (self.r, self.unit, self.origin);
        let start = m.angle - if ak { 0.23 } else { 0.085 };
        let bend = if ak { 0.86 } else { 0.21 };
        let radius = m.size.y / bend;
        let top = m.center + Quat::from_rotation_x(m.angle) * Vec3::Y * (m.size.y * 0.5);
        let center = |a: f32| top + radius * vec3(0., start.sin() - a.sin(), a.cos() - start.cos());
        let plate = if ak { 0x222d36 } else { 0x46535c };
        let h = m.size.z * 0.5;
        let w = m.size.x * 0.5;
        // Profile ribs share their walls with the steel sheet. No coplanar
        // overlays, even at grazing angles during inspection.
        let path = [
            (0., -1.),
            (0.85, -1.),
            (1., -0.9),
            (1., -0.73),
            (0.89, -0.65),
            (0.89, -0.48),
            (1., -0.4),
            (1., -0.1),
            (0.89, -0.03),
            (0.89, 0.1),
            (1., 0.18),
            (1., 0.4),
            (0.89, 0.48),
            (0.89, 0.65),
            (1., 0.73),
            (1., 0.91),
            (0.87, 1.),
            (0., 1.),
        ];
        for side in [-1., 1.] {
            let rows = if ak { 9 } else { 4 };
            self.b.push_smooth_grid(path.len() - 1, rows, |i, j| {
                let a = start + bend * (j as f32 / rows as f32);
                let section = Quat::from_rotation_x(a);
                let (x, z) = path[i];
                let p = center(a) + section * vec3(side * x * w, 0., z * h);
                let (x1, z1) = path[i.saturating_sub(1)];
                let (x2, z2) = path[(i + 1).min(path.len() - 1)];
                let n = section * vec3(side * (z2 - z1) * h, 0., (x1 - x2) * w).normalize();
                let tint = shade(plate, if x < 0.95 { 0.65 } else { 1. });
                (
                    origin + rot * (unit * p),
                    vec2(-4., 0.),
                    tint,
                    (rot * n).extend(0.),
                )
            });
        }
        self.tilt(
            center(start + bend),
            vec3(2. * w + 5., 11., 2. * h + 6.),
            start + bend,
            DARK,
        );
        self.tilt(
            center(start + bend * 0.92),
            vec3(2. * w + 2., 4., 2. * h + 1.),
            start + bend * 0.92,
            STEEL,
        );
        self.tilt(top, vec3(2. * w + 1., 16., 2. * h + 1.), start, DARK);
    }
}
