//! Who of the map's own people stand round a battle in an arena, and where (D-1768). No invented fillers: the people shown on the
//! map near RED, each at the bearing they had from him on the map, on a ring well outside the battlers. Pure rule; the caller
//! leaves out the foe and anyone in a running scene.

use bevy::math::{Quat, Vec3};

/// How near RED (cells) a person has to stand on the map, and how many are taken, the nearest first.
// The reach is the owner's to choose. In the ten battles of the arena page, on the made maps (a first reading), 8 cells leave five
// with nobody, one with one and four with two or more; 12 cells: two, three, five; 16 cells: one, one, eight.
const REACH: f32 = 8.;
const MOST: usize = 8;
/// The ring's radii round the arena's middle (metres): the nearest on the map stands on the inner one.
const INNER: f32 = 6.5;
const OUTER: f32 = 8.;
/// Kept free either side of the home eye's bearing, so that nobody stands in the camera's way.
const EYE_CLEAR: f32 = 35. * std::f32::consts::PI / 180.;
/// Between two of them, and from every battler (metres).
const APART: f32 = 1.2;
const FROM_BATTLERS: f32 = 2.;

/// One person of the ring: which of `people`, the place and the way it faces (models face +Z).
#[derive(Clone, Copy, Debug)]
pub(super) struct Onlooker {
    pub who: usize,
    pub at: Vec3,
    pub facing: Quat,
}

/// Who of `people` takes part: within reach of RED's cell, the nearest first, at most `MOST`; with each, how far (cells).
fn in_reach(people: &[(i32, i32)], red: (i32, i32)) -> Vec<(usize, f32)> {
    let far = |p: (i32, i32)| ((p.0 - red.0) as f32).hypot((p.1 - red.1) as f32);
    let mut near: Vec<(usize, f32)> = people.iter().enumerate().map(|(i, &p)| (i, far(p))).filter(|&(_, d)| d > 0. && d <= REACH).collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(MOST);
    near
}

/// Where one belongs on the ring: the bearing from the arena's middle (0 towards +Z, the camera's side) and the radius. `step` is
/// the cell offset from RED on the map, `toward` the way that becomes the arena's forward (-Z): RED's right becomes +X.
fn place_of(step: (i32, i32), toward: (i32, i32)) -> (f32, f32) {
    let (ox, oz) = (step.0 as f32, step.1 as f32);
    let (fx, fz) = (toward.0 as f32, toward.1 as f32);
    let (x, z) = (ox * -fz + oz * fx, -(ox * fx + oz * fz));
    let radius = INNER + (OUTER - INNER) * ((ox.hypot(oz) - 1.) / (REACH - 1.)).clamp(0., 1.);
    (x.atan2(z), radius)
}

/// The ring of a battle. `people` and `red` are cells of the map (x east, y south), `toward` the cell step RED faces at the battle's
/// start or the way to the foe (only its direction counts); `middle`, `eye` and `battlers` (everyone already on the stage) are the
/// arena's.
pub(super) fn ring(people: &[(i32, i32)], red: (i32, i32), toward: (i32, i32), middle: Vec3, eye: Vec3, battlers: &[Vec3]) -> Vec<Onlooker> {
    let home = (eye.x - middle.x).atan2(eye.z - middle.z);
    let mut placed: Vec<Onlooker> = Vec::new();
    for (who, _) in in_reach(people, red) {
        let (bearing, radius) = place_of((people[who].0 - red.0, people[who].1 - red.1), toward);
        // Its own bearing, else the nearest one to it that is free.
        let free = (0..=180).flat_map(|d| [d, -d]).find_map(|d| {
            let a = bearing + (d as f32).to_radians();
            let at = middle + Vec3::new(a.sin(), 0., a.cos()) * radius;
            let from_home = (a - home).sin().atan2((a - home).cos()).abs();
            let clear = from_home > EYE_CLEAR && placed.iter().all(|o| o.at.distance(at) >= APART) && battlers.iter().all(|b| (at.x - b.x).hypot(at.z - b.z) >= FROM_BATTLERS);
            clear.then_some(at)
        });
        let Some(at) = free else { continue };
        placed.push(Onlooker { who, at, facing: Quat::from_rotation_y((middle.x - at.x).atan2(middle.z - at.z)) });
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDDLE: Vec3 = Vec3::new(0., 0., -0.3);
    const EYE: Vec3 = Vec3::new(0.9, 1.5, 5.6);
    const BATTLERS: [Vec3; 4] = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), Vec3::new(-0.3, 0., 3.9), Vec3::new(0.3, 0., -4.5)];

    fn ring_of(people: &[(i32, i32)], toward: (i32, i32)) -> Vec<Onlooker> {
        ring(people, (10, 10), toward, MIDDLE, EYE, &BATTLERS)
    }

    fn degrees_from_eye(at: Vec3) -> f32 {
        let a = (at - MIDDLE).x.atan2((at - MIDDLE).z) - (EYE - MIDDLE).x.atan2((EYE - MIDDLE).z);
        a.sin().atan2(a.cos()).abs().to_degrees()
    }

    #[test]
    fn a_crowd_stands_round_the_arena_clear_of_the_camera_the_battlers_and_each_other() {
        // Twelve people, some out of reach and several behind RED (the camera's side).
        let people = [(10, 11), (10, 12), (11, 12), (9, 12), (13, 10), (7, 10), (10, 6), (14, 6), (6, 14), (10, 13), (10, 19), (19, 10)];
        let got = ring_of(&people, (0, -1));
        assert_eq!(got.len(), 8, "the nearest eight");
        assert!(got.iter().all(|o| o.who < 10), "nobody farther than eight cells");
        for (n, o) in got.iter().enumerate() {
            let out = (o.at.x - MIDDLE.x).hypot(o.at.z - MIDDLE.z);
            assert!((6.49..=8.01).contains(&out), "{out} m out");
            assert!(degrees_from_eye(o.at) >= 35., "in the home eye's way");
            assert!(BATTLERS.iter().all(|b| o.at.distance(*b) >= 2.));
            assert!(got.iter().skip(n + 1).all(|p| o.at.distance(p.at) >= 1.2));
            assert!((o.facing * Vec3::Z).dot((MIDDLE - o.at).normalize()) > 0.99, "it faces the middle");
        }
    }

    // The map's own arrangement turned into the arena: what was on RED's left stays on the left, whichever way he faced.
    #[test]
    fn each_keeps_the_bearing_it_had_from_red() {
        for (toward, left) in [((0, -1), (6, 10)), ((1, 0), (10, 6)), ((0, 1), (14, 10)), ((-1, 0), (10, 14))] {
            let got = ring_of(&[left], toward);
            assert!(got[0].at.x < -6., "left of a RED facing {toward:?} is {:?}", got[0].at);
            assert!((got[0].at.z - MIDDLE.z).abs() < 0.01);
        }
        let ahead = ring_of(&[(10, 7)], (0, -1));
        assert!(ahead[0].at.z < -6. && ahead[0].at.x.abs() < 0.01);
    }

    #[test]
    fn only_those_within_reach_take_part_the_nearest_first() {
        let people = [(10, 18), (10, 10), (10, 19), (11, 10)];
        assert_eq!(in_reach(&people, (10, 10)), [(3, 1.), (0, 8.)], "RED's own cell and the ninth are not in");
        assert_eq!(in_reach(&[(11, 10); 12], (10, 10)).len(), MOST);
    }

    #[test]
    fn a_place_on_the_ring_is_the_way_from_red_turned_and_farther_is_farther_out() {
        let (ahead, near) = place_of((0, -1), (0, -1));
        assert!((ahead.abs() - std::f32::consts::PI).abs() < 0.001 && near == INNER, "straight ahead of him is straight ahead in the arena");
        let (right, far) = place_of((8, 0), (0, -1));
        assert!((right - std::f32::consts::FRAC_PI_2).abs() < 0.001 && far == OUTER);
        assert_eq!(place_of((0, 8), (1, 0)).0, right, "whichever way he faced");
    }

    #[test]
    fn nobody_near_means_nobody() {
        assert!(ring_of(&[(30, 30)], (0, -1)).is_empty());
        assert!(ring_of(&[], (0, -1)).is_empty());
    }
}
