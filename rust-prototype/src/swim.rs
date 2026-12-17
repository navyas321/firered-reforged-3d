//! People on water (owner 2026-12-05, common-issue row C36): a SWIMMER in the Cerulean Gym's pool stood upright on top of the water. A person whose
//! cell is water is drawn swimming: sunk so the water line is at his chest, rocking a little on the swell, in his idle clip (the Let's Go swimmer
//! packs have no swim clip: Idle, Walk, Run, BattleIdle, Throw, LoseStart, Lose, BattlePose, Talk). One rule, on the map's own water cells
//! (the cells SURF and fishing read), for every map: a pool in a room, a route's sea, a cave's pools.
use crate::{Cell, Map};

/// How much of his height is under the water: the water line is at his chest.
pub const SINK: f32 = 0.55;
/// How far a swimmer rocks up and down on the swell, in metres, and how fast (radians a second).
pub const BOB: f32 = 0.025;
pub const BOB_RATE: f32 = 2.2;
/// A room's pool surface lies this far below its walkways (presentation.rs RC-27).
pub const POOL_DEPTH: f32 = 0.3;

/// How deep a person standing on `cell` sinks, metres, for a model `height` metres tall; None when the cell is not water.
pub fn sink(map: &Map, cell: Cell, height: f32) -> Option<f32> {
    map.water(cell).then(|| height.max(0.5) * SINK)
}

/// The swell's lift at `t` seconds, a person's own phase `seed` apart from the next one.
pub fn bob(t: f32, seed: f32) -> f32 {
    (t * BOB_RATE + seed).sin() * BOB
}

/// A swimmer lies forward at the surface (owner 12-17, "Why are the swimmers standing not swimming?"): the Let's Go swimmer packs have no swim clip, so
/// the body is pitched forward about the hip, head up and facing his way, the hip at the water line; the Walk clip drives the stroke at half speed
/// while he moves, the Idle clip (and the swell's bob) while he stays. Only these kinds: a boat, a rider and a Pokemon keep their own drawing.
pub const LIE_PITCH: f32 = 1.31;
/// Where the hip is on a person, as a share of his height.
pub const HIP: f32 = 0.5;
/// The kinds (model keys) that swim lying on a water cell: the swimmers and the tubers.
pub fn lies(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("swimmer") || k.contains("tuber")
}
/// How a person (model key `key`) is drawn this frame; `on_water` is whether his cell is water (the draw site asks this and nothing else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Not on water: his own drawing, untouched.
    Land,
    /// On water but not a swimmer or tuber (a Lapras rider, a person who wades): sunk to the water line, upright.
    Sunk,
    /// A swimmer or tuber on water: lying forward at the surface, with the soft ring round him.
    Lying,
}
pub fn pose(key: &str, on_water: bool) -> Pose {
    if !on_water { Pose::Land } else if lies(key) { Pose::Lying } else { Pose::Sunk }
}
/// Where a lying person's origin (his feet) goes so that his hip is at `surface`: (its height, how far behind the hip along his facing, metres).
pub fn lie_origin(surface: f32, height: f32) -> (f32, f32) {
    let hip = height.max(0.5) * HIP;
    (surface - hip * LIE_PITCH.cos(), hip * LIE_PITCH.sin())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actors::Data, World};

    /// C36: through every map and every person placed on it, each person on a water cell has a swim sink (the way the field draws him),
    /// and the Cerulean Gym's swimmers are among them.
    #[test]
    fn every_person_on_a_water_cell_swims_and_is_sunk() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let data = Data::source();
        let (mut on_water, mut gym) = (Vec::new(), 0);
        for m in &world.maps {
            let Some(placed) = data.maps.get(&m.id) else { continue };
            for o in &placed.objects {
                if o.graphics.contains("POKEMON") || o.movement == 0x4c {
                    continue;
                }
                if m.water(o.at) {
                    let depth = sink(m, o.at, 1.65);
                    assert!(depth.is_some_and(|d| d > 0.85), "{} {} at {:?} is on water and must be sunk", m.id, o.graphics, o.at);
                    on_water.push(format!("{} {}", m.id, o.graphics));
                    gym += usize::from(m.id == "cerulean_gym");
                }
            }
        }
        assert!(!on_water.is_empty(), "some people stand on water");
        eprintln!("[swim] {} people stand on water: {on_water:?}", on_water.len());
        assert!(gym > 0, "the Cerulean Gym's swimmers stand on its pool: {on_water:?}");
        // Dry cells are not swum.
        let m = &world.maps[0];
        assert!((0..m.width() as i32).flat_map(|x| (0..8).map(move |z| Cell(x, z))).any(|c| !m.water(c) && sink(m, c, 1.5).is_none()));
    }

    #[test]
    fn the_swell_is_small_and_never_lifts_him_out() {
        for i in 0..200 {
            assert!(bob(i as f32 * 0.1, 1.3).abs() <= BOB + 1e-6);
        }
        assert!(BOB < 0.05 && SINK > 0.4 && SINK < 0.8);
    }
    /// A swimmer's pose on water (owner 12-17): the swimmer and the tuber lie; a boat, a rider, Lapras and a land person do not; a lying person's hip
    /// is at the water line, his feet behind and under it.
    #[test]
    fn a_swimmer_on_water_lies_at_the_surface_and_a_land_person_is_untouched() {
        assert!(lies("tr0036_00_swimmerm") && lies("tr0037_02_swimmerf") && lies("TUBER_M_WATER"));
        for kind in ["tr0033_00_woman", "seagallop", "ss_anne", "lapras", "red", "tr0003_01_rival"] {
            assert!(!lies(kind), "{kind} keeps its own drawing");
        }
        let (y, back) = lie_origin(-0.5, 1.65);
        let hip = 1.65 * HIP;
        assert!((y - (-0.5 - hip * LIE_PITCH.cos())).abs() < 1e-6 && back > 0.7 * hip, "feet under the surface, behind the hip: {y} {back}");
        assert!(y > -0.5 - hip, "less sunk than standing at the hip");
    }

    /// The pose chosen at the draw site for (kind, on_water): a swimmer or tuber lies only on water; the same kind on land, and any other kind, never lie.
    #[test]
    fn the_pose_follows_the_kind_and_the_cell() {
        for kind in ["tr0036_00_swimmerm", "tr0037_02_swimmerf", "TUBER_M_WATER"] {
            assert_eq!(pose(kind, true), Pose::Lying, "{kind} on water");
            assert_eq!(pose(kind, false), Pose::Land, "{kind} on land");
        }
        for kind in ["tr0033_00_woman", "red", "lapras", "seagallop"] {
            assert_ne!(pose(kind, true), Pose::Lying, "{kind} on water");
            assert_eq!(pose(kind, false), Pose::Land, "{kind} on land");
        }
    }
}
