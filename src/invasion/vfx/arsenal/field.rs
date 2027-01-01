//! Licensed field models. See web/CREDITS.txt. The offline exporter splits
//! by rigid part and by the smaller of the WebGL and native batch limits.
use super::*;
use std::sync::OnceLock;

struct Point {
    pos: Vec3,
    normal: Vec3,
    tangent: Vec3,
    sign: u8,
    uv: Vec2,
}
struct Chunk {
    part: u8,
    points: Vec<Point>,
    indices: Vec<u16>,
}
struct Model {
    geometry: &'static [u8],
    atlas: &'static [u8],
    chunks: OnceLock<Vec<Chunk>>,
}

macro_rules! field_model {
    ($id:literal) => {
        Model {
            geometry: include_bytes!(concat!("../../../../assets/field/", $id, ".mesh")),
            atlas: include_bytes!(concat!("../../../../assets/field/", $id, ".png")),
            chunks: OnceLock::new(),
        }
    };
}

static MODELS: [Model; 4] = [
    field_model!("23"),
    field_model!("24"),
    field_model!("12"),
    field_model!("31"),
];
fn index(id: usize) -> Option<usize> {
    Some(match id {
        23 => 0,
        24 => 1,
        12 => 2,
        31 => 3,
        _ => return None,
    })
}
thread_local! {
    static MAPS: [std::cell::OnceCell<Texture2D>;4] = const { [const {std::cell::OnceCell::new()};4] };
}
fn atlas(i: usize) -> Texture2D {
    MAPS.with(|maps| {
        maps[i]
            .get_or_init(|| {
                let tex = Texture2D::from_file_with_format(MODELS[i].atlas, Some(ImageFormat::Png));
                tex.set_filter(FilterMode::Linear);
                tex
            })
            .clone()
    })
}

fn decode(mut bytes: &[u8]) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    while !bytes.is_empty() {
        let part = bytes[0];
        let count = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
        let size = u16::from_le_bytes([bytes[3], bytes[4]]) as usize;
        assert!(count <= MAX_BATCH_VERTS && size <= MAX_BATCH_INDICES);
        let (data, rest) = bytes[5..].split_at(17 * count);
        let points = data
            .as_chunks::<17>()
            .0
            .iter()
            .map(|v| {
                let short = |i: usize| i16::from_le_bytes([v[i], v[i + 1]]) as f32;
                let axis = |i: usize| {
                    vec3(
                        v[i] as i8 as f32,
                        v[i + 1] as i8 as f32,
                        v[i + 2] as i8 as f32,
                    ) / 127.
                };
                let coord = |i: usize| u16::from_le_bytes([v[i], v[i + 1]]) as f32 / 65535.;
                Point {
                    pos: vec3(short(0), short(2), short(4)) / 16000.,
                    normal: axis(6),
                    tangent: axis(9),
                    sign: if v[12] == 1 { 255 } else { 0 },
                    uv: vec2(coord(13), coord(15)),
                }
            })
            .collect();
        let (data, remainder) = rest.split_at(size * 2);
        let indices = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
            .collect();
        chunks.push(Chunk {
            part,
            points,
            indices,
        });
        bytes = remainder;
    }
    chunks
}

pub(in crate::invasion::vfx) fn tip(id: usize) -> Vec3 {
    if id == 12 {
        vec3(0., 0.055, -0.641)
    } else {
        muzzle(id)
    }
}

pub(in crate::invasion::vfx) fn draw(
    batch: &mut VfxBatch,
    pose: &WeaponPose,
    id: usize,
    load: Option<ReloadMotion>,
    bolt: &sniper::BoltPose,
) {
    let Some(i) = index(id) else {
        return paint(batch, pose, id, load);
    };
    let model = &MODELS[i];
    let chunks = model.chunks.get_or_init(|| decode(model.geometry));
    let live = batch.texture.is_some();
    batch.flush();
    let previous = if live {
        batch.texture.replace(atlas(i))
    } else {
        None
    };
    let rest = magazine(id, None);
    let mag = magazine(id, load);
    let turn = Quat::from_rotation_x(mag.angle - rest.angle);
    let pivot = vec3(0., 0.056, 0.089);
    let lift = Quat::from_rotation_z(bolt.lift * 0.95);
    let moves = [
        (Quat::IDENTITY, Vec3::ZERO),
        (turn, (mag.center - turn * rest.center) * 0.001),
        (Quat::IDENTITY, Vec3::Z * (0.123 * load.map_or(0., rack))),
        (lift, pivot - lift * pivot + Vec3::Z * (0.133 * bolt.slide)),
        (
            Quat::IDENTITY,
            -Vec3::Y * (0.007 * load.map_or(0., release)),
        ),
    ];
    for chunk in chunks {
        let (spin, delta) = moves[chunk.part as usize];
        let rotate = pose.rot * spin;
        let base = pose.origin + pose.rot * (delta * pose.scale);
        batch.reserve(chunk.points.len(), chunk.indices.len());
        let first = batch.vertices.len() as u16;
        batch.vertices.extend(chunk.points.iter().map(|p| {
            let t = rotate * p.tangent * 127. + Vec3::splat(127.5);
            Vertex {
                position: base + rotate * (p.pos * pose.scale),
                uv: vec2(3. + p.uv.x, p.uv.y),
                color: [t.x as u8, t.y as u8, t.z as u8, p.sign],
                normal: (rotate * p.normal).extend(0.),
            }
        }));
        batch
            .indices
            .extend(chunk.indices.iter().map(|&x| x + first));
    }
    batch.flush();
    batch.texture = previous;
}

// The menu uses its own projection and vertex lighting, with the same UV set.
pub(in crate::invasion::vfx) fn studio(id: usize, meshes: &mut [Mesh]) {
    let Some(i) = index(id) else { return };
    let map = atlas(i);
    for mesh in meshes {
        mesh.texture = Some(map.clone());
        for v in &mut mesh.vertices {
            v.uv.x -= 3.;
            v.color = [255; 4];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_mesh_partitions_keep_indices_maps_and_muzzle() {
        for id in [23, 24, 12, 31] {
            let pose = WeaponPose {
                origin: Vec3::ZERO,
                rot: Quat::IDENTITY,
                scale: 1.,
                grip_l: Vec3::ZERO,
                grip_r: Vec3::ZERO,
                optic: None,
                pump_slide: 0.,
                muzzle: tip(id),
            };
            for empty in [false, true] {
                let mut m = ReloadMotion::new(id, empty);
                for fraction in [0., 0.43, 1.] {
                    m.elapsed = m.duration * fraction;
                    let mut batch = VfxBatch::new_collector(None);
                    draw(&mut batch, &pose, id, Some(m), &sniper::BoltPose::default());
                    let meshes = batch.finish_collected();
                    assert!(meshes.len() > 1);
                    let mut near = f32::MAX;
                    for mesh in meshes {
                        assert!(
                            mesh.vertices.len() <= MAX_BATCH_VERTS
                                && mesh.indices.len() <= MAX_BATCH_INDICES
                        );
                        assert!(
                            mesh.indices
                                .iter()
                                .all(|&ix| (ix as usize) < mesh.vertices.len())
                        );
                        for v in mesh.vertices {
                            assert!(v.position.is_finite() && v.normal.is_finite());
                            assert!((3.0..=4.).contains(&v.uv.x) && (0.0..=0.5).contains(&v.uv.y));
                            near = near.min(v.position.distance(pose.muzzle));
                        }
                    }
                    assert!(near < 0.03, "gun {id} muzzle {near}");
                }
            }
        }
    }
}
