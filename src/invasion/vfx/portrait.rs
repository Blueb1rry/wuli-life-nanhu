//! A fixed carry pose for the depot. Keep the stock, support fingers and
//! sleeves together in the same local frame as the campus student.
use super::*;
use crate::models::{DepotArm, depot_student};

fn carry(id: usize) -> Option<WeaponPose> {
    let (trigger, support) = field_grips(id)?;
    let scale = 0.82;
    let down = match id {
        31 => 0.48,
        12 => 0.19,
        _ => 0.31,
    };
    let rot = Quat::from_rotation_y(1.03) * Quat::from_rotation_x(-down);
    let grip_r = vec3(0.095, 1.167, -0.304);
    let origin = grip_r - rot * (trigger * scale);
    Some(WeaponPose {
        origin,
        rot,
        scale,
        grip_r,
        grip_l: origin + rot * (support * scale),
        muzzle: origin + rot * (arsenal::field::tip(id) * scale),
        optic: None,
        pump_slide: 0.,
    })
}

pub(crate) fn depot_actor(
    student: crate::appearance::Look,
    gun: Option<usize>,
    blade: u8,
    glove: u8,
    skin: u8,
) -> Vec<Mesh> {
    let mut kit = VfxBatch::new_collector(None);
    let mut meshes = Vec::new();
    let (pose, blade, support) =
        if let Some((id, pose)) = gun.and_then(|id| carry(id).map(|p| (id, p))) {
            arsenal::field::draw(&mut kit, &pose, id, None, &sniper::BoltPose::default());
            meshes = kit.finish_collected();
            arsenal::field::studio(id, &mut meshes);
            kit = VfxBatch::new_collector(None);
            let contact = arsenal::support(&pose, id, None);
            (pose, None, Some(contact))
        } else {
            let raid = Raid::fitting(blade, glove, skin, None);
            let camera = Some((vec3(-0.05, 1.328, 0.06), Vec3::NEG_Z, Vec3::X, Vec3::Y));
            blades::render(&mut kit, &raid, true, camera);
            (blades::pose(&raid, true, camera), raid.blade_pose(), None)
        };
    let arms = [-1., 1.].map(|side| {
        let right = side > 0.;
        let shoulder = vec3(side * 0.183, 1.36, -0.028);
        let palm = if right {
            pose.grip_r
        } else {
            support.map_or(pose.grip_l, |c| c.palm)
        };
        let pole = vec3(side * 0.39, -1., 0.16);
        let elbow = solve_two_bone_ik(shoulder, palm, 0.32, 0.32, pole);
        let wrist = palm + (elbow - palm).normalize_or_zero() * 0.067;
        let frame = hands::Frame {
            x: Vec3::X,
            y: Vec3::Y,
            z: Vec3::Z,
        };
        let mut hand = hands::Hand::new(&pose, palm, wrist, right, frame, blade.as_ref());
        if !right && let Some(contact) = support {
            contact.pose(&mut hand, &pose);
        }
        let free = !right && blade.as_ref().is_some_and(|b| b.kind != 10);
        let elbow = hand.support_arm(shoulder, pole, free);
        hand.paint(&mut kit, elbow, glove);
        DepotArm {
            elbow,
            wrist: hand.wrist,
            palm,
        }
    });
    meshes.extend(kit.finish_collected());
    let mut body = Scene::render_only();
    depot_student(&mut body, student, arms);
    meshes.extend(body.parts);
    meshes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_field_grips_are_within_reach_of_the_student() {
        for id in crate::armory::FIELD_GUNS {
            let pose = carry(id).unwrap();
            assert!(pose.muzzle.x < pose.grip_l.x && pose.grip_l.x < pose.grip_r.x);
            for (side, hand) in [(-1., pose.grip_l), (1., pose.grip_r)] {
                let shoulder = vec3(side * 0.183, 1.36, -0.028);
                assert!(shoulder.distance(hand) < 0.70, "{id} {hand:?}");
            }
        }
    }

    #[test]
    fn unarmed_loadout_previews_the_same_blade_without_a_field_atlas() {
        let meshes = depot_actor(Default::default(), None, 0, 0, 0);
        assert!(!meshes.is_empty());
        assert!(
            meshes
                .iter()
                .all(|m| m.texture.is_none() && m.vertices.iter().all(|v| v.position.is_finite()))
        );
    }
}
