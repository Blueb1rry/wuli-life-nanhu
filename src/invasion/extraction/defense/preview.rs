//! Deterministic views for verifying the playable scene. Use --survey DIR
//! --extraction --defense. Advance normal lane motion and tower shots; no
//! input polling or persistent inventory is involved.
use super::*;

impl Game {
    // --extraction --roof-reel. Cut out the quiet part of the 30 s
    // recovery and move to a wider lens for the three-second landing.
    pub(in crate::invasion::extraction) fn roof_photo(
        &mut self,
        frame: usize,
        scene: &Scene,
    ) -> Camera3D {
        let finale = frame >= 192;
        let mut cam = self.defense_photo(if finale { 22 } else { 24 }, scene, None);
        let r = &mut self.raid;
        let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
        let elapsed = frame as f32 / 30.;
        r.time = elapsed;
        if finale {
            r.player = pt(11., -175.);
            let t = elapsed - 6.4;
            d.roof.leap = (3. - t).max(0.);
            d.roof.landed = if t > 3. { 4.15 - t } else { 0. };
            cam.position = vec3(11., 5., -184.);
            cam.target = vec3(0., 18., -261.);
            cam.fovy = 0.79;
        } else {
            d.roof.out = match frame {
                0..15 | 180.. => 0.,
                15..60 => 30.5 - elapsed,
                _ => (6. - elapsed).max(0.),
            };
            cam.position = vec3(0., 1.72, -205.);
            cam.target = vec3(0., 31.5, -282.);
            cam.fovy = 0.22;
        }
        cam
    }

    pub(in crate::invasion::extraction) fn defense_photo(
        &mut self,
        idx: usize,
        scene: &Scene,
        time: Option<f32>,
    ) -> Camera3D {
        self.deploy_defense(if idx == 11 { 0 } else { 2 });
        // Keep captures reproducible across processes, including roof clips.
        self.raid
            .sortie
            .as_mut()
            .unwrap()
            .defense
            .as_mut()
            .unwrap()
            .field = field::Field::layout(0);
        self.step_insertion(0., scene, true);
        self.map = idx == 7;
        let center = library::CENTER;
        let (p, yaw, pitch) = match idx {
            34 => (pt(-6., -142.), -2.65, -0.20),
            35 => (pt(-13.6, -125.9), 0.20, 0.19),
            36 | 38..=40 => (pt(0., -174.), PI, 0.04),
            37 => (pt(-6., -142.), -2.65, -0.20),
            0 => (self.p, self.yaw, -0.033),
            1 => (center + pt(0.5, -32.), PI, 0.034),
            2 => (center + pt(2.3, -24.), PI + 0.24, 0.023),
            3 => (pt(0., -253.), 0., -0.023),
            4 | 7 => (pt(24., -123.), -0.10, 0.072),
            5 => (center + pt(42., -48.), 0.12, 0.245),
            6 => (center + pt(-2., -21.), 0.17, 0.025),
            8 => (pt(19., -126.), 0.58, 0.1),
            11 => (
                pt(
                    -3. + 3. * time.unwrap_or(0.),
                    -153. + 2. * time.unwrap_or(0.),
                ),
                PI,
                0.066,
            ),
            12 => (pt(23., -137.), 0., 0.145),
            19 => (pt(0., -128.), 0., 0.18),
            20 => (pt(-21., -117.), -0.05, 0.07),
            22 | 23 => (pt(0., -213.), 0., -0.09),
            24 => (pt(0., -198.), 0., -0.22),
            28..=33 => (pt(25., -133.), 0., if idx == 29 { -0.31 } else { -0.084 }),
            25 | 26 => (pt(21., -121.), 0., 0.045),
            21 => (
                center + pt(-library::NORTH_STAIR_X, library::NORTH_LANDING_Z),
                0.,
                0.34,
            ),
            _ => (center + pt(-2., -21.), 0.21, 0.025),
        };
        self.p = p;
        self.h = self
            .raid
            .sortie
            .as_ref()
            .unwrap()
            .defense
            .as_ref()
            .unwrap()
            .field
            .support(p)
            .unwrap_or_else(|| floor(p));
        self.yaw = yaw;
        self.face = yaw;
        self.head_pitch = pitch - 0.06;
        self.pitch = pitch;
        let r = &mut self.raid;
        r.player = p;
        r.player_h = self.h;
        r.player_eye_h = self.h + 1.64;
        let s = r.sortie.as_mut().unwrap();
        s.notice_time = 0.;
        let d = s.defense.as_mut().unwrap();
        if idx == 1 {
            r.mini_frogs.retain(|f| hall::inside(f.pos));
            d.visited = true;
        }
        if idx == 41 || idx == 42 || (44..48).contains(&idx) {
            r.mini_frogs.clear();
            d.towers.push(Tower::new(9, pt(0., -174.), 0.));
            d.launch();
            d.visited = true;
            if idx >= 44 {
                let z = [-148.2, -146.1, -144.3, -147.0][idx - 44];
                let pos = pt(0., z);
                r.place_shuttle_photo(pos, 0.);
                self.motion.grounded = true;
                if idx == 47 {
                    self.p = pos;
                    self.h = floor(pos);
                    assert!(self.shuttle_drive(0.01, true, 1., 0., false));
                    self.raid.player_in_vehicle = true;
                    return self.sortie_camera(scene);
                }
                self.p = pt(-6., -149.);
                self.h = floor(self.p);
                self.yaw = 2.05;
                let mut cam = self.sortie_camera(scene);
                cam.position = vec3(-6., 2.48, -149.4);
                cam.target = vec3(0., 1.09, -145.95);
                cam.fovy = 0.77;
                return cam;
            }
            let seat = d.fleet.start_position().unwrap();
            self.p = seat + pt(-1., 0.);
            self.h = floor(self.p);
            self.motion.grounded = true;
            if idx == 41 {
                self.p = seat + pt(-5., 5.);
                self.yaw = PI * 0.25;
                self.head_pitch = 0.14;
            } else {
                assert!(self.shuttle_drive(0.05, true, 1., 0., false));
                for _ in 0..48 {
                    self.shuttle_drive(1. / 60., false, 1., 0.10, false);
                }
                self.raid.player_in_vehicle = true;
            }
            return self.sortie_camera(scene);
        }
        if idx == 34 || idx == 35 {
            for _ in 0..145 {
                r.advance_defense(1. / 60., None, 80);
                r.time += 1. / 60.;
            }
        } else if (28..=33).contains(&idx) {
            r.mini_frogs.clear();
            d.visited = true;
            d.wave = [4, 4, 16, 16, 17, 18][idx - 28];
            d.launch();
            d.towers.push(Tower::new(1, p - pt(0., 4.), 0.));
            d.towers.push(Tower::new(5, p - pt(2., 4.), 0.));
            let seconds = [4.25, 7.07, 5.65, 6.85, 7.3, 6.25][idx - 28];
            for _ in 0..(seconds * 60.) as usize {
                r.advance_defense(1. / 60., None, 80);
                r.time += 1. / 60.;
            }
        } else if (22..=26).contains(&idx) {
            r.mini_frogs.clear();
            d.visited = true;
            d.wave = match idx {
                24 => 10,
                25 => 9,
                26 => 14,
                _ => 20,
            };
            d.cleared = d.wave;
            d.counter = idx < 24;
            d.launch();
            d.spawn(12., &mut r.mini_frogs, &mut r.next_entity_id);
            if idx >= 25 {
                let mut n = 0;
                for f in &mut r.mini_frogs {
                    if d.troop(f.id) == Troop::Boss {
                        f.pos = p - pt(1., 9.);
                    } else {
                        f.pos = p + pt((n % 6) as f32 * 2.6 - 6., -14. - 3. * (n / 6) as f32);
                        n += 1;
                    }
                    f.yaw = 0.;
                }
                d.towers.push(Tower::new(1, p + pt(4., -9.), 0.));
                d.towers.push(Tower::new(0, p + pt(-4., -12.), 0.));
            }
            d.command_step(if idx == 26 { 5. } else { 0.1 }, &mut r.mini_frogs);
            if idx == 23 {
                let i = r
                    .mini_frogs
                    .iter()
                    .position(|f| f.pos == command::COURT)
                    .unwrap();
                r.damage_mini_frog(i, r.mini_frogs[i].hp * 0.44);
                let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
                d.command_step(0.01, &mut r.mini_frogs);
            }
        } else if matches!(idx, 20 | 21) {
            r.mini_frogs.clear();
            d.visited = true;
            d.relaxed = true;
            s.value = 2000;
            d.cash = s.bank + s.value;
            d.launch();
            let frames = if idx == 20 { 12 * 60 } else { 21 * 60 };
            for _ in 0..frames {
                r.advance_defense(1. / 60., None, 80);
                r.time += 1. / 60.;
            }
        } else if idx == 19 {
            r.mini_frogs.clear();
            d.visited = true;
            d.wave = 3;
            r.mini_frogs_defeated = 37;
            s.value = 5500;
            d.cash = s.bank + s.value;
            s.drop_pack(p + pt(-2., -6.), true);
            s.drop_pack(p + pt(3., -11.), false);
            s.drop_pack(p + pt(-7., -16.), false);
            s.notice_time = 0.;
            r.defense_progress(0., false);
            r.defense_progress(4.5, false);
        } else if idx == 17 || idx == 18 {
            self.p = pt(0., -129.);
            self.h = floor(self.p);
            self.yaw = 0.;
            self.face = 0.;
            self.head_pitch = 0.035;
            r.mini_frogs.clear();
            d.wave = 4;
            d.begin();
            d.spawn(16., &mut r.mini_frogs, &mut r.next_entity_id);
            let captain = d
                .runners
                .iter_mut()
                .find(|rr| rr.troop == Troop::Boss)
                .unwrap();
            let id = captain.id;
            r.mini_frogs.retain(|f| f.id == id);
            let f = &mut r.mini_frogs[0];
            f.pos = self.p - pt(0.55, 4.2);
            f.yaw = -0.15;
            f.hop_phase = 0.95;
            if idx == 18 {
                captain.windup = 0.26;
                captain.aim = self.p;
            }
        } else if idx >= 13 {
            r.mini_frogs.clear();
            d.visited = true;
            d.wave = 9;
            d.reward(123);
            d.plan.choices = Some([3, 8, 6]);
            d.pick(0);
            d.plan.lift = 1.;
            s.value = 6500;
            d.cash = s.bank + s.value;
            d.plan.timer = 0.;
            for (kind, x, z) in [
                (0, -22., -130.),
                (2, -23., -118.),
                (1, 24., -127.),
                (4, 20., -116.),
                (3, -32., -132.),
                (9, 20., -140.),
            ] {
                d.place(kind, pt(x, z), PI);
            }
            d.plan.timer = 0.;
            if idx == 36 || idx == 37 {
                d.cash += 14000;
                d.plan.center = pt(0., -126.);
                d.plan.altitude = 123.;
                d.place(1, pt(-14., -126.), PI);
                d.place(1, pt(14., -124.5), PI);
                d.place(5, pt(-6., -127.), PI);
                d.place(5, pt(4., -126.), PI);
                d.plan.timer = 0.;
                if idx == 37 {
                    d.launch();
                }
            }
            if (38..=40).contains(&idx) {
                d.cash += 25000;
                d.plan.center = pt(0., -126.);
                d.plan.altitude = 137.;
                d.command(plan::Action::Kind(5));
                let grid = r.mini_walls.as_ref();
                if idx == 40 {
                    d.command(plan::Action::BikeMode(row::Mode::Segment));
                    d.preview_row(pt(-35., -142.), grid, p, true);
                    d.preview_row(pt(35., -103.), grid, p, true);
                } else {
                    d.preview_row(pt(0., -141.), grid, p, true);
                    if idx == 39 {
                        d.build_row(grid, p);
                    }
                }
            }
            if idx == 43 {
                d.cash = 373500;
                d.plan.center = pt(0., -126.);
                d.plan.altitude = 137.;
                d.towers.clear();
                for i in 0..114 {
                    d.towers.push(Tower::new(
                        [1, 1, 2, 3, 4, 0][i / 19],
                        pt((i % 10) as f32 * 3. - 14., (i / 10) as f32 * 4. - 145.),
                        PI,
                    ));
                }
                d.plan.selected = Some(50);
            }
            if idx == 27 {
                d.wave = 20;
                d.cleared = 20;
            }
            if idx == 13 {
                d.plan.selected = Some(1);
                d.plan.kind = 2;
            }
            if idx == 14 {
                d.command(plan::Action::Focus(2));
                d.plan.ghost = Some((center + pt(0., -28.), true));
            }
            if idx == 16 {
                d.command(plan::Action::Focus(1));
            }
            if idx == 15 {
                d.launch();
                self.p = pt(-24., -110.);
                self.h = floor(self.p);
                self.yaw = 0.;
                self.face = 0.;
                self.head_pitch = 0.01;
                for _ in 0..960 {
                    r.advance_defense(1. / 60., None, 80);
                    r.time += 1. / 60.;
                }
            }
        } else if idx == 12 {
            // Show one mixed patrol at inspection distance, using live
            // poses, equipment and the same heal cycle as a normal wave.
            d.wave = 2;
            d.begin();
            r.mini_frogs.clear();
            d.spawn(6., &mut r.mini_frogs, &mut r.next_entity_id);
            r.mini_frogs
                .retain(|f| d.runners.iter().skip(1).step_by(2).any(|rr| rr.id == f.id));
            for (i, f) in r.mini_frogs.iter_mut().enumerate() {
                f.pos = pt(19.6 + i as f32 * 2.2, -149.);
                f.hp -= 12.;
                let runner = d.runners.iter_mut().find(|rr| rr.id == f.id).unwrap();
                runner.step = 8;
                runner.heal_cd = 1.12;
            }
            for _ in 0..(time.unwrap_or(1.26) * 60.).round() as usize {
                // A slow, side-by-side pass for viewing all four outfits.
                for rr in &mut r.sortie.as_mut().unwrap().defense.as_mut().unwrap().runners {
                    rr.slow = 1.;
                }
                r.advance_defense(1. / 60., None, 80);
                r.time += 1. / 60.;
            }
        } else if idx >= 2 && idx != 11 {
            r.mini_frogs.clear();
            d.visited = true;
            r.mini_frogs_defeated = 6;
            if idx == 2 {
                r.defense_progress(0., false);
                let d = r.sortie.as_mut().unwrap().defense.as_mut().unwrap();
                d.plan.lift = 1.;
                d.plan.choices = Some([3, 8, 6]);
                if let Some(time) = time
                    && time > 1.
                {
                    d.pick(2);
                    d.quick(0);
                }
            } else {
                d.wave = 3;
                d.cleared = 3;
                d.flawless = 1;
                d.kills_at_clear = r.mini_frogs_defeated;
                d.begin();
                s.value = 3000;
                d.cash = s.bank + s.value;
                for n in 0..3 {
                    d.quick(n);
                }
                let seconds = match idx {
                    3 => 1.85,
                    4 | 7 => 15.05,
                    5 => 26.4,
                    6 => 35.,
                    8 => 15.6,
                    _ => 58.,
                };
                for _ in 0..(time.unwrap_or(seconds) * 60.).round() as i32 {
                    if r.finished() {
                        break;
                    }
                    r.advance_defense(1. / 60., None, 80);
                    r.defense_progress(1. / 60., false);
                    r.time += 1. / 60.;
                }
                if idx == 9 && !r.finished() {
                    r.finish_defense(false);
                }
                if idx == 10 {
                    r.outcome = Result::Fighting;
                    let s = r.sortie.as_mut().unwrap();
                    s.bank = self.extraction_bank;
                    let d = s.defense.as_mut().unwrap();
                    d.hp = 38.;
                    d.wave = 10;
                    d.cleared = 10;
                    d.flawless = 7;
                    d.pending = 0;
                    s.value = 5000;
                    d.cash = (i64::from(s.bank) + d.net(s.value)).max(0) as u32;
                    r.mini_frogs.clear();
                    r.finish_defense(true);
                }
            }
        }
        self.sortie_camera(scene)
    }
}

impl Game {
    // The first clip uses the real rope approach. The second starts at
    // the lobby doors and sends ordinary aim, fire and reload inputs.
    pub(in crate::invasion::extraction) fn assault_photo(
        &mut self,
        idx: usize,
        scene: &Scene,
    ) -> Camera3D {
        if idx < 135 {
            self.deploy_defense(0);
            self.step_insertion(idx as f32 / 30., scene, false);
        } else {
            self.defense_photo(1, scene, None);
            let eye = xyz(self.p, self.raid.player_eye_h);
            let delta = self.raid.mini_frogs[0].center() - eye;
            self.yaw = delta.x.atan2(-delta.z);
            self.face = self.yaw;
            self.head_pitch = -delta.y.atan2(delta.xz().length()) - 0.06;
            for step in 0..(idx - 135) * 2 {
                self.raid.ads_toggled = (24..91).contains(&step);
                self.photo_step(
                    scene,
                    1. / 60.,
                    Input {
                        fire: (45..73).contains(&step),
                        reload: step == 112,
                        ..Default::default()
                    },
                );
            }
        }
        self.camera(&scene.walls)
    }
}

#[test]
fn scripted_lobby_burst_hits_the_garrison_without_touching_the_save() {
    let scene = campus::world();
    let mut game = Game::default();
    let stock = game.store;
    game.assault_photo(12, &scene);
    assert!(game.raid.dropping() && game.raid.defending());
    game.assault_photo(202, &scene);
    assert!(game.raid.defending() && !game.raid.dropping());
    assert!(!game.campus_npcs());
    assert!((0..street::POSTS.len()).all(|i| game.raid.responder(i).is_none()));
    let mut actors = Scene::stage();
    game.draw_people(&mut actors, game.p, |_| {
        panic!("ambient NPC during defense")
    });
    assert!(game.raid.mini_frogs_defeated > 0);
    assert!(game.raid.magazine.reloading());
    assert_eq!(game.store, stock);
}
