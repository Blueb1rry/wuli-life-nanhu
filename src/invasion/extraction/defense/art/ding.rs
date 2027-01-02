//! Open-sided campus shuttle, built in local metres. +Z faces forward.
use super::*;

const WHITE: u32 = 0xf2f5f8;
const SKY: u32 = 0x91b9e4;
const RUBBER: u32 = 0x202330;

fn wheel(s: &mut Scene, at: Vec3, side: f32) {
    let out = X * side;
    let hub = at + out * 0.105;
    let mut a = Y;
    for (sin, cos) in crate::geometry::circle(12).skip(1) {
        let b = Y * cos + Z * (sin * side);
        let (u, v) = (a * 0.295, b * 0.295);
        let inside = at - out * 0.105;
        s.quad([inside + u, inside + v, hub + v, hub + u], c(RUBBER), PAINT);
        s.quad(
            [hub + u, hub + v, hub + b * 0.18, hub + a * 0.18],
            c(0x2b2e38),
            PAINT,
        );
        let cap = hub + out * 0.038;
        s.quad([hub + a * 0.18, hub + b * 0.18, cap, cap], c(0xc5d0d3), 30.);
        a = b;
    }
}

// Each glass strip leans further back than the preceding strip. The painted
// pillars and rubber seals follow the same profile around the front canopy.
fn nose(s: &mut Scene, driven: bool) {
    part(s, vec3(0., 0.59, 2.02), vec3(1.55, 0.54, 0.46), WHITE);
    part(s, vec3(0., 0.345, 2.22), vec3(1.51, 0.09, 0.16), SKY);
    part(s, vec3(0., 0.864, 2.09), vec3(1.56, 0.055, 0.36), RUBBER);
    let mut a = vec3(0., 0.89, 2.24);
    for (y, z) in [(1.31, 2.235), (1.60, 2.176), (1.84, 2.055), (2.03, 1.86)] {
        let b = vec3(0., y, z);
        plate(s, (a + b) * 0.5, X * 0.744, (b - a) * 0.5, 0x487089, 5.);
        for side in [-1., 1.] {
            let x = X * (0.754 * side);
            s.rod(a + x, b + x, 0.043, 0.043, WHITE, 6);
        }
        a = b;
    }
    for side in [-1., 1.] {
        let p = vec3(side * 0.525, 0.69, 2.257);
        let edge = vec3(0.154, 0.046 * side, 0.);
        lamp(s, p, edge, Y * 0.063, STEEL);
        lamp(s, p + Z * 0.005, edge * 0.78, Y * 0.039, CREAM);
        let mirror = vec3(side * 0.876, 1.28, 1.955);
        s.rod(
            mirror,
            vec3(0.753 * side, 1.18, 2.21),
            0.019,
            0.019,
            DARK,
            4,
        );
        part(s, mirror, vec3(0.103, 0.17, 0.065), RUBBER);
        plate(s, mirror - Z * 0.034, -X * 0.042, Y * 0.074, 0x98b5cc, 5.);
    }
    let route = vec3(0., 1.932, 1.969);
    lamp(s, route, X * 0.52, vec3(0., 0.076, -0.068), 0x1a579b);
    bars(s, route + Z * 0.017, 3, if driven { SUN } else { MINT });
    s.rod(
        vec3(-0.37, 0.9, 2.265),
        vec3(0.18, 1.01, 2.265),
        0.012,
        0.012,
        DARK,
        4,
    );
}

fn cabin(s: &mut Scene, driven: bool) {
    let wheel = vec3(0.36, 1.10, 1.773);
    s.rod(wheel, wheel + vec3(0., -0.29, 0.15), 0.037, 0.037, DARK, 5);
    rim(s, wheel, 0.169, 0.032, RUBBER);
    if driven {
        let hip = vec3(0.36, 0.89, 1.365);
        part(s, hip + Y * 0.188, vec3(0.345, 0.49, 0.249), 0xb84632);
        s.ball(hip + Y * 0.548, vec3(0.127, 0.158, 0.139), 0xedb285);
        s.ball(
            hip + vec3(0., 0.608, -0.033),
            vec3(0.138, 0.132, 0.137),
            RUBBER,
        );
        for side in [-1., 1.] {
            let hand = wheel + X * (0.148 * side);
            let elbow = hip + vec3(0.202 * side, 0.11, 0.14);
            s.rod(
                hip + vec3(0.134 * side, 0.35, 0.),
                elbow,
                0.071,
                0.059,
                0xb84632,
                5,
            );
            s.rod(elbow, hand, 0.054, 0.041, 0xedb285, 5);
            let thigh = hip + X * (side * 0.092);
            let knee = thigh + Z * 0.31;
            s.rod(thigh, knee, 0.081, 0.065, STEEL, 5);
            s.rod(knee, knee - Y * 0.39, 0.064, 0.052, STEEL, 5);
        }
    }
    // Four front-facing benches and one rear-facing perch on the tail.
    for (z, dir) in [
        (1.33, 1.),
        (0.58, 1.),
        (-0.17, 1.),
        (-0.92, 1.),
        (-1.86, -1.),
    ] {
        let p = Z * z;
        part(s, p + Y * 0.56, vec3(1.411, 0.347, 0.43), WHITE);
        part(s, p + Y * 0.768, vec3(1.453, 0.112, 0.489), 0x58616d);
        part(
            s,
            p + vec3(0., 1.002, -0.215 * dir),
            vec3(1.437, 0.39, 0.10),
            0x464f5d,
        );
        for side in [-1., 1.] {
            let rest = p + vec3(side * 0.7, 1.016, -0.192 * dir);
            let tip = rest + Z * (dir * 0.331);
            s.rod(rest, tip, 0.026, 0.026, RUBBER, 4);
            s.rod(tip, tip - Y * 0.238, 0.026, 0.026, RUBBER, 4);
            lamp(
                s,
                p + vec3(side * 0.709, 0.688, 0.),
                Y * 0.031,
                Z * (side * 0.196),
                0xd5434a,
            );
        }
    }
}

pub(in crate::invasion::extraction::defense) fn ding_cart(
    s: &mut Scene,
    p: Vec2,
    height: f32,
    yaw: f32,
    level: u8,
    driven: bool,
) {
    let center = xyz(p, height);
    if !s.needs_walker(center) {
        return;
    }
    let prev = (s.origin, s.yaw);
    (s.origin, s.yaw) = (center, -yaw);

    part(s, Y * 0.268, vec3(1.241, 0.221, 4.126), DARK);
    part(s, Y * 0.378, vec3(1.59, 0.083, 4.41), SKY);
    part(s, Y * 2.046 - Z * 0.15, vec3(1.68, 0.107, 4.285), WHITE);
    part(s, Y * 2.113 - Z * 0.15, vec3(1.54, 0.054, 4.163), 0xdee7f1);
    for side in [-1., 1.] {
        for z in [-1.439, 1.425] {
            let axle = vec3(side * 0.72, 0.295, z);
            part(s, axle + Y * 0.371, vec3(0.204, 0.125, 0.78), WHITE);
            wheel(s, axle, side);
        }
        let x = X * (side * 0.754);
        for z in [-1.538, -0.226, 1.097] {
            part(s, x + vec3(0., 1.206, z), vec3(0.064, 1.61, 0.081), SKY);
        }
        part(
            s,
            x + vec3(0., 1.984, -0.151),
            vec3(0.133, 0.068, 4.25),
            SKY,
        );
        lamp(
            s,
            vec3(side * 0.571, 0.371, -2.21),
            -X * 0.105,
            Y * 0.036,
            0xff373a,
        );
    }
    bars(s, vec3(0., 0.377, -2.21), level, SUN);
    cabin(s, driven);
    nose(s, driven);

    (s.origin, s.yaw) = prev;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_shuttle_preserves_the_scene_and_has_no_fixed_solids() {
        let mut s = Scene::default();
        let center = vec3(21., 4.5, -89.);
        let prev = (vec3(2., 1., 3.), 0.24);
        for driven in [false, true] {
            s.reset_render(0.);
            s.solids = Some(vec![]);
            (s.origin, s.yaw) = prev;
            ding_cart(&mut s, center.xz(), center.y, PI * 0.5, 3, driven);
            assert_eq!((s.origin, s.yaw), prev);
            assert!(s.walls.is_empty() && s.solids.as_ref().unwrap().is_empty());
            let mut count = 0;
            let mut nose_x = 0_f32;
            for v in s.parts.iter().flat_map(|m| &m.vertices) {
                let d = v.position - center;
                assert!(
                    d.x.abs() < 2.34 && d.z.abs() < 0.95 && (-0.001..2.2).contains(&d.y),
                    "{d:?}"
                );
                nose_x = nose_x.max(d.x);
                count += 1;
            }
            assert!(
                nose_x > 2.29 && (800..3200).contains(&count),
                "{count}, {nose_x}"
            );
        }
    }
}
