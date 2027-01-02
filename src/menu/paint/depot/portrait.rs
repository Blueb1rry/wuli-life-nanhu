//! A transparent, depth-tested cutout, cached separately from the item shelf.
use super::*;
use crate::appearance::Look as Outfit;
use macroquad::models::draw_mesh;
use macroquad::texture::{RenderTargetParams, render_target_ex};
use std::cell::{Cell, OnceCell};

#[derive(Clone, Copy, PartialEq)]
struct Photo {
    outfit: Outfit,
    gear: Look,
    gun: Option<usize>,
    aspect: f32,
}

#[derive(Default)]
pub(super) struct Portrait {
    target: OnceCell<RenderTarget>,
    previous: Cell<Option<Photo>>,
}

impl Portrait {
    pub(super) fn draw(&self, l: &Layout, r: Rect, g: &Game, gun: Option<usize>, look: Look) {
        if r.h <= 0. || r.w <= 0. {
            return;
        }
        let target = self.target.get_or_init(|| {
            let t = render_target_ex(
                960,
                1000,
                RenderTargetParams {
                    sample_count: 1,
                    depth: true,
                },
            );
            t.texture.set_filter(FilterMode::Linear);
            t
        });
        let key = Photo {
            outfit: g.look,
            gear: look,
            gun,
            aspect: r.w / r.h,
        };
        if self.previous.get() != Some(key) {
            paint(target, key);
            self.previous.set(Some(key));
        }
        let p = l.point(r.x, r.y);
        draw_texture_ex(
            &target.texture,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(pt(r.w, r.h) * l.scale),
                flip_y: true,
                ..Default::default()
            },
        );
    }
}

fn paint(target: &RenderTarget, key: Photo) {
    let Look { glove, skin, blade } = key.gear;
    let mut meshes = crate::invasion::vfx::depot_actor(key.outfit, key.gun, blade, glove, skin);
    // The student's front is local -Z. Turn the entire rig, including the
    // weapon and its normals, towards screen right. Fit extended barrels and
    // long hair without moving the horizon when switching between short guns.
    let rot = Quat::from_rotation_y(0.31);
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    for m in &mut meshes {
        for v in &mut m.vertices {
            v.position = rot * v.position;
            lo = lo.min(v.position);
            hi = hi.max(v.position);
            let n = rot * v.normal.truncate();
            let light = n.dot(vec3(0.46, 0.61, -0.644));
            let rim = (1. - n.z.abs()).clamp(0., 1.).powi(3) * (0.77 + 0.35 * n.y);
            let gain = 0.78 + 0.49 * light.max(0.) + 0.15 * light.min(0.);
            for (i, c) in v.color[..3].iter_mut().enumerate() {
                *c = (*c as f32 * gain + rim * [16., 24., 32.][i]) as u8;
            }
            if m.texture.is_none() {
                v.uv = Vec2::ZERO;
            }
        }
    }
    let span = ((hi.x - lo.x + 0.09) / key.aspect).max(1.44);
    let focus = vec3((hi.x + lo.x) * 0.5, hi.y + 0.043 - span * 0.5, 0.);
    let camera = Camera3D {
        position: focus - Vec3::Z * 3.5,
        target: focus,
        up: Vec3::Y,
        projection: Projection::Orthographics,
        fovy: span,
        aspect: Some(key.aspect),
        z_near: 0.2,
        z_far: 8.,
        render_target: Some(target.clone()),
        ..Default::default()
    };
    push_camera_state();
    set_camera(&camera);
    clear_background(BLANK);
    for m in &meshes {
        draw_mesh(m);
    }
    pop_camera_state();
}
