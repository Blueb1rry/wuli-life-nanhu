//! Reuse one bounded mesh for the radar. Macroquad's immediate circles and
//! outlines otherwise allocate fresh vertex and index buffers for every dot.
use super::*;
use macroquad::models::{Mesh, Vertex, draw_mesh};
use std::{cell::RefCell, sync::LazyLock};

const BATCH: usize = 16;
const DISC: usize = 20;
const RING: usize = 30;
const VERTICES: usize = 2 * (DISC + 1) + 2 * RING;
const INDICES: usize = 6 * (DISC + RING);

fn unit<const N: usize>() -> [Vec2; N] {
    std::array::from_fn(|i| Vec2::from_angle(std::f32::consts::TAU * i as f32 / N as f32))
}

fn buffer() -> Mesh {
    Mesh {
        vertices: Vec::with_capacity(BATCH * VERTICES),
        indices: Vec::with_capacity(BATCH * INDICES),
        texture: None,
    }
}

fn disc(m: &mut Mesh, p: Vec2, radius: f32, color: Color) {
    static EDGE: LazyLock<[Vec2; DISC]> = LazyLock::new(unit);
    let base = m.vertices.len() as u16;
    m.vertices.push(Vertex::new(p.x, p.y, 0., 0., 0., color));
    for (i, dir) in EDGE.iter().enumerate() {
        let q = p + *dir * radius;
        m.vertices.push(Vertex::new(q.x, q.y, 0., 0., 0., color));
        m.indices.extend([
            base,
            base + 1 + i as u16,
            base + 1 + ((i + 1) % DISC) as u16,
        ]);
    }
}

fn ring(m: &mut Mesh, p: Vec2, radius: f32, width: f32) {
    static EDGE: LazyLock<[Vec2; RING]> = LazyLock::new(unit);
    let base = m.vertices.len() as u16;
    for (i, dir) in EDGE.iter().enumerate() {
        for r in [radius, radius + width] {
            let q = p + *dir * r;
            m.vertices.push(Vertex::new(q.x, q.y, 0., 0., 0., c(PAPER)));
        }
        let a = base + 2 * i as u16;
        let b = base + 2 * ((i + 1) % RING) as u16;
        m.indices.extend([a, a + 1, b, b, b + 1, a + 1]);
    }
}

fn flush(m: &mut Mesh) {
    draw_mesh(m);
    m.vertices.clear();
    m.indices.clear();
}

pub(super) fn markers(r: &Raid, d: &Defense, pos: impl Fn(Vec2) -> Vec2, player: Vec2, k: f32) {
    thread_local! {static DOTS:RefCell<Mesh>=RefCell::new(buffer());}
    DOTS.with_borrow_mut(|m| {
        for (i, f) in r.mini_frogs.iter().filter(|f| f.hp > 0.).enumerate() {
            if i > 0 && i % BATCH == 0 {
                flush(m);
            }
            let p = pos(f.pos) * k;
            let troop = d.troop(f.id);
            let (radius, tone) = match troop {
                Troop::Boss => (5., SUN),
                Troop::Sniper => (3.5, VIOLET),
                _ => (3., 0xff5867),
            };
            disc(m, p, (radius + 1.) * k, c(INK));
            disc(m, p, radius * k, c(tone));
            if hall::inside(f.pos) || troop == Troop::Boss {
                ring(m, p, (radius + 2.) * k, k);
            }
        }
        if m.vertices.len() + DISC + 1 > BATCH * VERTICES {
            flush(m);
        }
        disc(m, player, 7. * k, tint(INK, 0.8));
        flush(m);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_batch_with_all_outlines_never_grows_or_references_missing_vertices() {
        let mut m = buffer();
        let initial = (m.vertices.capacity(), m.indices.capacity());
        for _ in 0..BATCH {
            disc(&mut m, Vec2::ZERO, 4., c(INK));
            disc(&mut m, Vec2::ZERO, 3., c(SUN));
            ring(&mut m, Vec2::ZERO, 5., 1.);
        }
        assert_eq!(initial, (m.vertices.capacity(), m.indices.capacity()));
        assert_eq!(m.indices.len(), BATCH * INDICES);
        assert!(m.indices.iter().all(|&i| usize::from(i) < m.vertices.len()));
    }
}
