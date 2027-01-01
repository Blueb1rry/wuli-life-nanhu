//! Ray and projectile contacts share animated targets. No extra enemy IDs,
//! drops or score for shooting the watcher or intercepting its payload.
use super::*;

#[derive(Default)]
pub(in crate::invasion) struct RoofTargets {
    mother: Option<naiwa::Targets>,
    ball: Option<Vec4>,
}

impl RoofTargets {
    pub(in crate::invasion) fn first_hit(&self, a: Vec3, b: Vec3) -> Option<(Vec3, bool)> {
        let hit = self.mother.as_ref().and_then(|m| m.first_hit(a, b));
        if let Some(ball) = self.ball
            && let Some(p) = naiwa::first_sphere_hit(&[ball], a, b)
            && hit.is_none_or(|q| a.distance_squared(p) < a.distance_squared(q))
        {
            return Some((p, true));
        }
        hit.map(|p| (p, false))
    }
}

impl Raid {
    pub(in crate::invasion) fn roof_targets(&self) -> RoofTargets {
        let Some(r) = self.roof_state().filter(|r| r.active) else {
            return RoofTargets::default();
        };
        RoofTargets {
            mother: if r.out > 0. {
                None
            } else {
                self.lookout().map(|rig| naiwa::Targets::posed(&rig, None))
            },
            ball: r.ball.map(|(p, t)| Roof::ball_pos(p, t).extend(1.65)),
        }
    }
    pub(in crate::invasion) fn shoot_roof(&mut self, at: Vec3, kind: FirearmKind, ball: bool) {
        let damage = self
            .gun_id(kind)
            .map_or_else(|| kind.boss_damage(), |id| crate::armory::GUNS[id].damage);
        let chest = self.lookout().map(|r| r.upper_point(vec3(0., 15.5, 5.2)));
        let Some(d) = self.sortie.as_mut().and_then(|s| s.defense.as_mut()) else {
            return;
        };
        let r = &mut d.roof;
        if !r.active {
            return;
        }
        let weak = r.cast.is_some_and(|c| c.elapsed < c.duration)
            && chest.is_some_and(|p| p.distance(at) < 1.65);
        if ball {
            if r.ball.take().is_none() {
                return;
            }
            r.cue = 5;
        } else {
            if r.out > 0. {
                return;
            }
            r.stagger += damage * if weak { 4. } else { 1. } / if d.relaxed { 340. } else { 510. };
            if r.stagger >= 1. {
                r.interrupt();
            } else if weak && r.cast.is_some_and(|c| c.skill == Skill::Roar) {
                r.cast = None;
                r.next = 5.;
                r.cue = 5;
            }
        }
        self.hitmarker_timer = 0.18;
        self.hitmarker_crit = weak || ball;
        self.hit_sfx = 2;
        self.push_burst(
            at,
            0.38,
            if ball { 5. } else { 1.8 },
            0xffdd72,
            BurstKind::Starburst,
        );
    }

    // Aim beyond the lock point and stop on terrain, barricades and the
    // library interior. Deployed works take damage along the clipped ray.
    fn trace_gaze(&self, target: Vec3) -> Vec3 {
        let far = target + (target - EYES).normalize_or_zero() * 15.;
        let walls = barricades()
            .into_iter()
            .map(|w| (xyz(w.p - w.radius, w.base), xyz(w.p + w.radius, w.top)));
        let end = hall::first_box_hit(EYES, far, walls).unwrap_or(far);
        let end = self
            .sortie
            .as_ref()
            .and_then(|s| s.hall.as_ref())
            .and_then(|h| h.beam_hit(EYES, end))
            .unwrap_or(end);
        let steps = (EYES.distance(end) / 0.6).ceil() as usize;
        for i in 1..=steps {
            let p = EYES.lerp(end, i as f32 / steps as f32);
            if p.y <= floor(p.xz()) + 0.06 || self.hit_building_at(p).is_some() {
                return p;
            }
        }
        end
    }

    fn scan(&mut self, beam: &mut Beam, dt: f32) -> f32 {
        beam.age += dt;
        let mut pain = 0.;
        let last = ((beam.age / SWEEP).min(1.) * SCAN as f32) as usize;
        // Fixed angular samples avoid frame-rate dependent gaps and damage.
        while beam.next <= last {
            let u = beam.next as f32 / SCAN as f32;
            beam.next += 1;
            let side = (beam.target - EYES).xz().normalize_or(Vec2::Y).perp();
            beam.end = self.trace_gaze(beam.target + xyz(side, 0.) * (18. * u - 9.));
            let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
            d.damage_beam(EYES, beam.end, if d.roof.boost { 55. } else { 40. });
            if !beam.player_hit
                && segment_hits_cylinder_inv(
                    EYES,
                    beam.end,
                    self.player,
                    self.player_h,
                    self.player_eye_h + 0.2,
                    0.66,
                )
                .is_some()
            {
                beam.player_hit = true;
                pain = if d.relaxed { 13. } else { 26. };
            }
            for f in &self.mini_frogs {
                if !beam.victims.contains(&f.id)
                    && d.troop(f.id) != Troop::Boss
                    && naiwa::first_sphere_hit(
                        &[f.center().extend(f.height() * 0.7)],
                        EYES,
                        beam.end,
                    )
                    .is_some()
                {
                    beam.victims.push(f.id);
                    // Resolve outside the iterator so swap-removal is safe.
                }
            }
        }
        pain
    }
    pub(super) fn advance_beam(&mut self, dt: f32) -> f32 {
        let d = self.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        let Some(mut beam) = d.roof.beam.take() else {
            return 0.;
        };
        let old = beam.victims.len();
        let damage = self.scan(&mut beam, dt);
        for &id in &beam.victims[old..] {
            if let Some(i) = self.mini_frogs.iter().position(|f| f.id == id) {
                let saved = (self.hit_flash, self.hitmarker_crit, self.hit_sfx);
                self.apply_mini_frog_damage(i, 160.);
                (self.hit_flash, self.hitmarker_crit, self.hit_sfx) = saved;
            }
        }
        if beam.age < SWEEP {
            self.sortie
                .as_mut()
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
                .roof
                .beam = Some(beam);
        }
        damage
    }
}
