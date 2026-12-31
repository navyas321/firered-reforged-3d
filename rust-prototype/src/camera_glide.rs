//! The view moves over, it does not jump (BUG-5e1a7c5a): when what the camera is told from changes where no cut is meant, the
//! picture goes from the one drawn last to the new one in `GLIDE_SECS`, the new one moving meanwhile. A cut that is meant (a warp
//! behind a fade, a script's turn, Let's Go's own cameras) is asked for as one.

use bevy::math::Vec3;

/// The half second the battle's own eases take (its arc's new table, the view past the user).
pub const GLIDE_SECS: f32 = 0.5;

/// Where a camera stands, what it looks at, and its vertical field of view.
pub type Shot = (Vec3, Vec3, f32);

pub struct Glide<K> {
    key: Option<K>,
    last: Option<Shot>,
    from: Option<Shot>,
    t: f32,
}

// (by hand: a derived one would ask a Default of the key, which has none)
impl<K> Default for Glide<K> {
    fn default() -> Self {
        Glide { key: None, last: None, from: None, t: 0. }
    }
}

impl<K: PartialEq> Glide<K> {
    /// The picture to draw: `wanted`, told from `key`.
    pub fn step(&mut self, key: K, wanted: Shot, dt: f32, cut: bool) -> Shot {
        if cut {
            self.from = None;
        } else if self.key.as_ref().is_some_and(|k| *k != key) {
            (self.from, self.t) = (self.last, 0.);
        }
        self.key = Some(key);
        let drawn = match self.from {
            None => wanted,
            Some(from) => {
                self.t += dt;
                let x = (self.t / GLIDE_SECS).clamp(0., 1.);
                let k = x * x * (3. - 2. * x);
                if x >= 1. {
                    self.from = None;
                }
                (from.0.lerp(wanted.0, k), from.1.lerp(wanted.1, k), from.2 + (wanted.2 - from.2) * k)
            }
        };
        self.last = Some(drawn);
        drawn
    }

    /// The world's coordinates were re-based (a walk across a join): what was drawn moves with them.
    pub fn shifted(&mut self, by: Vec3) {
        for shot in [&mut self.last, &mut self.from].into_iter().flatten() {
            shot.0 += by;
            shot.1 += by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;
    fn shot(x: f32) -> Shot {
        (Vec3::new(x, 3., 5.), Vec3::new(x, 0., 0.), 0.7)
    }

    #[test]
    fn a_new_subject_is_moved_over_to_in_small_steps() {
        let mut g: Glide<u8> = Glide::default();
        g.step(0, shot(0.), DT, false);
        let mut last = shot(0.);
        let mut most: f32 = 0.;
        for _ in 0..40 {
            let now = g.step(1, shot(6.), DT, false);
            most = most.max(now.0.distance(last.0)).max(now.1.distance(last.1));
            last = now;
        }
        assert!(most < 6. / 15., "one picture moved {most} of 6");
        assert_eq!(last, shot(6.), "it arrives");
    }

    #[test]
    fn a_cut_that_is_meant_is_a_cut() {
        let mut g: Glide<u8> = Glide::default();
        g.step(0, shot(0.), DT, false);
        assert_eq!(g.step(1, shot(6.), DT, true), shot(6.));
        assert_eq!(g.step(1, shot(6.5), DT, false), shot(6.5), "and nothing is left over from it");
    }

    #[test]
    fn with_no_change_of_subject_the_picture_is_the_one_asked_for() {
        let mut g: Glide<u8> = Glide::default();
        for i in 0..5 {
            assert_eq!(g.step(3, shot(i as f32), DT, false), shot(i as f32));
        }
    }

    #[test]
    fn a_walk_across_a_join_takes_the_way_with_it() {
        let mut g: Glide<u8> = Glide::default();
        g.step(0, shot(0.), DT, false);
        g.step(1, shot(6.), DT, false);
        g.shifted(Vec3::new(10., 0., 0.));
        let after = g.step(1, shot(16.), DT, false);
        assert!(after.0.x >= 10. && after.0.x < 12., "{after:?}");
    }
}
