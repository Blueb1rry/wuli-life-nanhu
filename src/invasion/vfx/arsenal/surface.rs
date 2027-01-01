//! Negative U is reserved for untextured equipment. The four showcase
//! guns use its integer part for a finish, leaving the atlas untouched.
use super::*;

impl Body<'_> {
    pub(super) fn finish_tag(&self, tint: u32) -> f32 {
        if !self.featured {
            return -2.;
        }
        match tint {
            0xa85424 => -7.,                                      // sealed walnut
            GRIP | 0x172421 | 0x0c141c | 0x0c151e => -6.,         // rubber
            BRASS | 0x52616a | EDGE | 0x536574 => -5.,            // exposed edges
            DARK | 0x354955 | 0x0e151b | STEEL | 0x303944 => -4., // blued steel
            _ => -3.,                                             // painted or molded
        }
    }

    pub(super) fn finish_rect(&self, tint: u32, p: Vec3, size: Vec3) -> [f32; 4] {
        let tag = self.finish_tag(tint);
        if tag == -7. {
            [
                tag + 0.001 * (p.y - size.y * 0.5),
                0.001 * (p.z - size.z * 0.5),
                tag + 0.001 * (p.y + size.y * 0.5),
                0.001 * (p.z + size.z * 0.5),
            ]
        } else {
            [tag, 0., tag, 0.]
        }
    }

    // Share vertices around each ring. The slope term also gives the flat
    // ends and conical parts their correct normal instead of a radial one.
    pub(super) fn rounded_tube(&mut self, a: Vec3, b: Vec3, r: f32, s: f32, tint: u32) {
        let span = b - a;
        let Some(axis) = span.try_normalize() else {
            return;
        };
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let len = span.length();
        let (rot, unit, origin) = (self.r, self.unit, self.origin);
        let uv = vec2(self.finish_tag(tint), 0.);
        let col = c(tint);
        let steps = if r.max(s) >= 32. {
            20
        } else if r.max(s) < 9. {
            8
        } else {
            12
        };
        self.b.push_smooth_grid(steps, 1, |i, j| {
            let (si, co) = (TAU * i as f32 / steps as f32).sin_cos();
            let radial = co * u + si * v;
            let at = if j == 0 {
                a + radial * r
            } else {
                b + radial * s
            };
            let n = (radial * len + axis * (r - s)).normalize();
            (origin + rot * (at * unit), uv, col, (rot * n).extend(0.))
        });
    }
}
