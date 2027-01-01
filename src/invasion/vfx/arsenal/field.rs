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
    geometry: fn() -> &'static [u8],
    atlas: fn() -> &'static [u8],
    chunks: OnceLock<Vec<Chunk>>,
}

// Keep the asset calls literal for the public Web manifest. Resolve them
// only when the corresponding pack is available.
static MODELS: [Model; 4] = [
    Model {
        geometry: || raid_asset!("field/23.mesh.z"),
        atlas: || raid_asset!("field/23.webp"),
        chunks: OnceLock::new(),
    },
    Model {
        geometry: || raid_asset!("field/24.mesh.z"),
        atlas: || raid_asset!("field/24.webp"),
        chunks: OnceLock::new(),
    },
    Model {
        geometry: || raid_asset!("field/12.mesh.z"),
        atlas: || raid_asset!("field/12.webp"),
        chunks: OnceLock::new(),
    },
    Model {
        geometry: || raid_asset!("field/31.mesh.z"),
        atlas: || raid_asset!("field/31.webp"),
        chunks: OnceLock::new(),
    },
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
                let tex =
                    Texture2D::from_file_with_format((MODELS[i].atlas)(), Some(ImageFormat::WebP));
                tex.set_filter(FilterMode::Linear);
                tex
            })
            .clone()
    })
}

// The exporter stores each byte lane contiguously within one draw batch.
// Transpose back while decoding, without another full-size staging buffer.
fn records<const N: usize>(data: &[u8], count: usize) -> impl Iterator<Item = [u8; N]> + '_ {
    (0..count).map(move |i| std::array::from_fn(|j| data[j * count + i]))
}

fn decode(compressed: &[u8]) -> Vec<Chunk> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(compressed, 2 * 1024 * 1024)
        .expect("verified field mesh");
    let mut bytes = raw.as_slice();
    let mut chunks = Vec::new();
    while !bytes.is_empty() {
        let part = bytes[0];
        let count = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
        let size = u16::from_le_bytes([bytes[3], bytes[4]]) as usize;
        assert!(count <= MAX_BATCH_VERTS && size <= MAX_BATCH_INDICES);
        let (data, rest) = bytes[5..].split_at(17 * count);
        let points = records::<17>(data, count)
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
        let indices = records::<2>(data, size).map(u16::from_le_bytes).collect();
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
    let chunks = model.chunks.get_or_init(|| decode((model.geometry)()));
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

    // Baseline hashes are the decoded RGBA planes and original interleaved
    // mesh streams from the approved four-gun build, before repacking.
    #[test]
    fn lossless_field_assets_match_original_pixels_and_meshes() {
        use crate::update::sha256_bytes;
        for (id, rgba, mesh) in [
            (
                23,
                "deb01f76211bc79bd3eba1428a2d961215e1a2e7f7620311c5942046b5d9f4d0",
                "3a6c295dd391b586c5a8796adfac9ae3a5ab0ec74652cc99d56009bbbc43c533",
            ),
            (
                24,
                "bdd0e5a5f72cee863bd83836025680ad91dd01a80749f0f03224513d96d85bb3",
                "6581b33017d4278539533e5dcac5d8512790dfed317fd970bce09152958002d2",
            ),
            (
                12,
                "fc6165999cd695e7479c62ccfa12f623d096867560ffef95ed097dd511e5c6ed",
                "d6d84d0a864ba98ecba1b49454bbd0f5122a7825a81033c01b87cc60ac02a2d2",
            ),
            (
                31,
                "7b027625c6fae81283ea2d8458b6089e04c28c19858eb727854e2730221e3c8b",
                "16eb0e0ccadedd847fc84e720fef49d5301bed852e33fd71558678f65a740736",
            ),
        ] {
            let model = &MODELS[index(id).unwrap()];
            let pixels = image::load_from_memory_with_format((model.atlas)(), ImageFormat::WebP)
                .unwrap()
                .into_rgba8();
            assert_eq!(sha256_bytes(&pixels), rgba, "texture {id}");
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
                (model.geometry)(),
                2 * 1024 * 1024,
            )
            .unwrap();
            let mut bytes = raw.as_slice();
            let mut original = Vec::new();
            while !bytes.is_empty() {
                let count = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
                let size = u16::from_le_bytes([bytes[3], bytes[4]]) as usize;
                original.extend_from_slice(&bytes[..5]);
                let (points, rest) = bytes[5..].split_at(17 * count);
                let (indices, tail) = rest.split_at(2 * size);
                original.extend(records::<17>(points, count).flatten());
                original.extend(records::<2>(indices, size).flatten());
                bytes = tail;
            }
            assert_eq!(sha256_bytes(&original), mesh, "geometry {id}");
        }
    }
}
