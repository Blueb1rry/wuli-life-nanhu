use super::*;

fn ring(s: &mut Scene, p: Vec3, r: f32, time: f32, color: u32) {
    assault::band(s, p, r, 1., time, color);
    assault::band(s, p + Vec3::Y * 0.05, r - 0.12, 0.63, -time * 2., color);
}

fn bolt(s: &mut Scene, a: Vec3, b: Vec3, r: f32, color: u32) {
    let dir = (b - a).normalize_or_zero();
    let axis = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    for v in [axis, axis.cross(dir)] {
        let w = v * r;
        s.quad([a + w, a - w, b - w, b + w], c(color), 32.);
        s.quad([a - w, a + w, b + w, b - w], c(color), 32.);
    }
}

impl Raid {
    pub(in crate::invasion::extraction) fn roof_glow(&self, s: &mut Scene) {
        let Some(r) = self.roof_state().filter(|r| r.active && r.out == 0.) else {
            return;
        };
        let Some(c) = r.cast.filter(|c| c.elapsed < c.duration) else {
            return;
        };
        let Some(rig) = self.lookout() else { return };
        let p = rig.upper_point(vec3(0., 15.5, 5.2));
        let u = c.elapsed / c.duration;
        let radius = 0.52 + 0.1 * (c.elapsed * 18.).sin();
        s.ball(p, Vec3::splat(radius), 0xff4225);
        s.ball(p + Vec3::Z * 0.26, Vec3::splat(radius * 0.74), 0xfffbad);
        for side in [-1., 1.] {
            let eye = rig.upper_point(vec3(side * 1.59, 24.16, 2.3));
            if c.skill == Skill::Laser {
                s.ball(eye, Vec3::splat(0.21 + 0.29 * u), 0xffed51);
            }
            for axis in [Vec3::Y, Vec3::X] {
                let a = p + axis * (1.35 - 0.45 * u) * side;
                bolt(s, a, a + axis * side * 0.55, 0.075, 0xffeb76);
            }
        }
    }
}
impl Roof {
    pub(in crate::invasion::extraction::defense) fn draw(&self, s: &mut Scene, t: f32) {
        if let Some(c) = self.cast.filter(|c| c.elapsed < c.duration) {
            let u = c.elapsed / c.duration;
            let p = xyz(c.target, floor(c.target) + self.target_lift + 0.12);
            match c.skill {
                Skill::Ball => {
                    let center = PALMS - Vec3::Y * (2. * (1. - u));
                    s.ball(center, Vec3::splat(0.15 + 1.45 * u), 0xffbc24);
                    ring(s, p, BLAST, t, 0xffba33);
                }
                Skill::Laser => {
                    let center = p + Vec3::Y;
                    let side = (center - EYES).xz().normalize_or(Vec2::Y).perp();
                    for sign in [-1., 1.] {
                        let edge = center + xyz(side, 0.) * (9. * sign);
                        bolt(s, EYES, center.lerp(edge, 1. - u), 0.015, 0xff6e29);
                        bolt(s, p, edge - Vec3::Y, 0.08, 0xffb921);
                    }
                    ring(s, p, 1. + 3. * (1. - u), t, 0xff552f);
                }
                Skill::Roar => ring(s, PALMS, 5. - 4. * u, t, 0xff6034),
                _ => {}
            }
        }
        if let Some((p, age)) = self.ball {
            let pos = self.ball_pos(p, age);
            let center = xyz(p, floor(p) + self.target_lift + 0.14);
            ring(s, center, BLAST, t, 0xffb531);
            assault::band(
                s,
                center,
                BLAST * (1. - age / FLIGHT) + 0.1,
                1.,
                t,
                0xff6224,
            );
            s.ball(pos, Vec3::splat(1.65), 0xffb320);
            s.ball(
                pos + Vec3::Y * 0.43 + Vec3::Z * 0.55,
                Vec3::splat(1.1),
                0xffed89,
            );
            for i in 0..5 {
                let (y, x) = (i as f32 * TAU / 5. + age * 5.).sin_cos();
                let offset = vec3(x, y, 0.) * 1.2;
                let tail = self.ball_pos(p, (age - 0.18).max(0.));
                bolt(s, pos + offset, tail + offset * 0.4, 0.11, 0xffc33e);
            }
        }
        if let Some(b) = &self.beam {
            let side = (b.end - EYES).normalize_or_zero().cross(Vec3::Y);
            for sign in [-1., 1.] {
                bolt(
                    s,
                    EYES + side * sign * 0.58,
                    b.end + side * sign * 0.26,
                    0.072,
                    0xff6723,
                );
            }
            bolt(s, EYES, b.end, 0.115, 0xfff168);
            s.ball(b.end, Vec3::splat(0.65), 0xff9b25);
        }
        if let Some((p, left)) = self.puddle {
            let center = xyz(p, floor(p) + self.puddle_lift + 0.09);
            ring(s, center, BLAST, t, 0xffc833);
            for i in 0..17 {
                let (x, z) = (i as f32 * 2.4).sin_cos();
                let q = p + pt(x, z) * (i as f32).sqrt() * 1.6;
                let size = left.min(1.) * (1.5 + 0.25 * (t * 5. + x).sin());
                s.ball(
                    xyz(q, floor(q) + self.puddle_lift + 0.035),
                    vec3(size, 0.055, size),
                    0xffd25c,
                );
            }
        }
        if self.landed > 0. {
            let u = 1. - self.landed / 1.15;
            let p = xyz(command::COURT, floor(command::COURT) + 0.2);
            ring(s, p, 1. + u * 16., t, 0xffb447);
            for i in 0..18 {
                let (x, z) = (TAU * i as f32 / 18.).sin_cos();
                let pos = p + vec3(x, 0., z) * (2. + u * 10.) + Vec3::Y * (u * (1. - u) * 6.);
                s.ball(pos, Vec3::splat((1. - u) * (1. + 0.48 * x)), 0xdfba8f);
            }
        }
    }
}
