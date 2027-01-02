//! Fade just the intersection of the body and real contact shapes. Open
//! stretches use the unmodified shuttle mesh. No scene colliders are changed.
use super::*;
use crate::traversal::Solid;

fn distance(blocks: &[Solid], q: Vec3) -> f32 {
    blocks
        .iter()
        .map(|b| b.gap(q.xz()).max(b.base - q.y).max(q.y - b.top))
        .fold(f32::INFINITY, f32::min)
}

// A long roof face can cross a fence without any of its four vertices
// touching it. Refine the longer axis only while the contact is nearby.
fn face(s: &mut Scene, blocks: &[Solid], v: [Vec3; 4], color: [u8; 4], n: Vec4, depth: u8) {
    let center = (v[0] + v[1] + v[2] + v[3]) * 0.25;
    let radius = v.iter().map(|p| p.distance(center)).fold(0., f32::max);
    let gap = distance(blocks, center);
    if gap > radius + 0.26 {
        s.emit_quad(
            v,
            Color::from_rgba(color[0], color[1], color[2], color[3]),
            n.w,
            [n.truncate(); 4],
        );
        return;
    }
    if gap < -radius - 0.28 {
        return;
    }
    let a = v[1].distance(v[0]).max(v[2].distance(v[3]));
    let b = v[3].distance(v[0]).max(v[2].distance(v[1]));
    if depth < 9 && a.max(b) > 0.19 {
        let [p, q, r, t] = if a >= b { v } else { [v[1], v[2], v[3], v[0]] };
        let (pq, tr) = ((p + q) * 0.5, (t + r) * 0.5);
        face(s, blocks, [p, pq, tr, t], color, n, depth + 1);
        face(s, blocks, [pq, q, r, tr], color, n, depth + 1);
        return;
    }
    // The alpha byte is otherwise unused on the shuttle's opaque materials.
    let colors = v.map(|p| {
        [
            color[0],
            color[1],
            color[2],
            ((distance(blocks, p) + 0.5) * 255.).round() as u8,
        ]
    });
    s.emit_colored_quad(v, colors, n.w + 100., [n.truncate(); 4]);
}

impl Raid {
    pub(crate) fn draw_shuttles(&self, s: &mut Scene, world: &Scene) {
        let Some(d) = self.sortie.as_ref().and_then(|r| r.defense.as_ref()) else {
            return;
        };
        if d.break_time > 0. || d.fleet.cars.is_empty() {
            return;
        }
        let mut blocks = Vec::new();
        let mut body = Scene::default();
        for (i, c) in d.fleet.cars.iter().enumerate() {
            let h = floor(c.p);
            if d.fleet.driver == Some(i) || !s.needs_walker(xyz(c.p, h)) {
                continue;
            }
            blocks.clear();
            self.defense_contacts(c.p, &mut blocks);
            blocks.extend(world.contact_candidates(c.p));
            blocks.retain(|b| b.top > h + 0.18 && b.base < h + 2.3 && b.gap(c.p) < 2.73);
            if blocks.is_empty() {
                art::ding_cart(s, c.p, h, c.yaw, c.level, false);
                continue;
            }
            body.reset_render(self.time);
            art::ding_cart(&mut body, c.p, h, c.yaw, c.level, false);
            let prev = (s.origin, s.yaw);
            (s.origin, s.yaw) = (Vec3::ZERO, 0.);
            for mesh in &body.parts {
                for q in mesh.vertices.as_chunks::<4>().0 {
                    face(
                        s,
                        &blocks,
                        std::array::from_fn(|i| q[i].position),
                        q[0].color,
                        q[0].normal,
                        0,
                    );
                }
            }
            (s.origin, s.yaw) = prev;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::invasion::extraction::defense) fn place_shuttle_photo(
        &mut self,
        p: Vec2,
        yaw: f32,
    ) {
        let c = &mut self
            .sortie
            .as_mut()
            .unwrap()
            .defense
            .as_mut()
            .unwrap()
            .fleet
            .cars[0];
        c.p = p;
        c.yaw = yaw;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mid_panel_cut_preserves_clear_ends_and_tracks_wall_height() {
        let mut s = Scene::default();
        let slab = Solid::new(Vec2::ZERO, 0., pt(5., 0.6), 0., 1.2);
        let v = [
            vec3(0., 0., -2.),
            vec3(0., 0., 2.),
            vec3(0., 2., 2.),
            vec3(0., 2., -2.),
        ];
        face(&mut s, &[slab], v, [255; 4], vec4(1., 0., 0., 31.), 0);
        let vertices = || s.parts.iter().flat_map(|p| &p.vertices);
        assert!(vertices().any(|v| v.normal.w > 100. && v.color[3] < 120));
        assert!(vertices().any(|v| v.normal.w > 100. && (125..=153).contains(&v.color[3])));
        assert!(
            vertices()
                .filter(|v| v.position.y > 1.85 || v.position.z.abs() > 1.8)
                .all(|v| v.normal.w == 31. && v.color[3] == 255)
        );
    }
}
