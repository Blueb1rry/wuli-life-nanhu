//! One simulation clock for the magazine, both hands, the receiver and sound.
//! Times are seconds from acceptance. Only the end of the motion commits ammo.
use super::Raid;
use crate::music::GunCue;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReloadMotion {
    pub id: usize,
    pub empty: bool,
    pub casing: bool,
    pub elapsed: f32,
    pub duration: f32,
    pub eject: f32,
    pub out: f32,
    pub enter: f32,
    pub seat: f32,
    pub chamber: Option<f32>,
    pub back: f32,
    pub close: f32,
    pub grip: f32,
}

impl ReloadMotion {
    pub(crate) fn new(id: usize, empty: bool) -> Self {
        // Release, removed, entry, latch, action, rear stop, close, grip, ready.
        let [eject, out, enter, seat, action, back, close, grip, duration] = match (id, empty) {
            (12, false) => [0.20, 0.45, 0.71, 1.01, 0.00, 0.00, 1.07, 1.38, 1.50],
            (12, true) => [0.20, 0.46, 0.72, 1.02, 1.30, 0.00, 1.39, 1.76, 1.90],
            (24, false) => [0.25, 0.58, 0.92, 1.30, 0.00, 0.00, 1.36, 1.76, 1.90],
            (24, true) => [0.25, 0.60, 0.94, 1.32, 1.65, 0.00, 1.74, 2.12, 2.30],
            (23, false) => [0.26, 0.57, 0.87, 1.26, 1.58, 1.77, 1.87, 2.08, 2.20],
            (23, true) => [0.29, 0.65, 1.06, 1.49, 1.91, 2.11, 2.22, 2.45, 2.60],
            (31, false) => [0.36, 0.81, 1.30, 1.78, 0.00, 0.00, 1.86, 2.39, 2.60],
            (31, true) => [0.67, 1.04, 1.43, 1.94, 2.19, 0.43, 2.48, 2.86, 3.10],
            _ => [0., 0.414, 0.486, 0.678, 0., 0., 0., 0.85, 0.9],
        };
        Self {
            id,
            empty,
            casing: id == 31 && empty,
            elapsed: 0.,
            duration,
            eject,
            out,
            enter,
            seat,
            chamber: (action > 0.).then_some(action),
            back,
            close,
            grip,
        }
    }

    pub(crate) fn progress(self) -> f32 {
        (self.elapsed / self.duration).clamp(0., 1.)
    }

    // The sound of the latch must peak when the hand seats the magazine.
    // Keep audio pre-roll separate from the artist's pose landmarks.
    pub(crate) fn events(self) -> impl Iterator<Item = (f32, GunCue)> {
        use GunCue::*;
        let awp = self.id == 31 && self.empty;
        let featured = matches!(self.id, 12 | 23 | 24 | 31);
        let mut entries = [None; 11];
        if featured {
            entries = [
                Some((0.015, Reach)),
                awp.then_some((0.28, BoltOpen)),
                Some((self.eject, Eject)),
                self.casing.then_some((0.81, Casing)),
                Some((self.out, Stow)),
                Some((self.enter, Retrieve)),
                Some((self.seat, Insert)),
                self.chamber.map(|time| (time, Touch)),
                (self.id == 23).then_some((self.back, Pull)),
                self.chamber
                    .map(|_| (self.close, if awp { BoltClose } else { Chamber })),
                Some((self.grip, Settle)),
            ];
        } else if self.id == 25 {
            entries[0] = Some((0.14, Eject));
            entries[1] = Some((0.63, Insert));
            entries[2] = self.empty.then_some((0.75, Chamber));
        } else {
            entries[0] = Some((0., Eject));
            entries[1] = Some((0.56, Insert));
        }
        entries.into_iter().flatten().map(move |(time, cue)| {
            let lead = if featured {
                cue.lead_ms(self.id) as f32 * 0.001
            } else {
                0.
            };
            ((time - lead).max(0.), cue)
        })
    }
}

impl Raid {
    pub(in crate::invasion) fn reload_motion(&self) -> Option<ReloadMotion> {
        self.magazine.motion()
    }

    pub(crate) fn take_reload_sounds(
        &mut self,
    ) -> impl Iterator<Item = (usize, GunCue, f32)> + use<> {
        self.magazine.take_sounds()
    }
}
