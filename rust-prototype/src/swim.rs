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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actors::Data, World};

    /// C36: through every map and every person placed on it, each person on a water cell has a swim sink (the way the field draws him),
    /// and the Cerulean Gym's swimmers are among them.
    #[test]
    fn every_person_on_a_water_cell_swims_and_is_sunk() {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let data = Data::source();
        let (mut on_water, mut gym) = (Vec::new(), 0);
        for m in &world.maps {
            let Some(placed) = data.maps.get(&m.id) else { continue };
            for o in &placed.objects {
                if o.graphics.contains("POKEMON") || o.movement == 0x4c {
                    continue;
                }
                if m.water(o.at) {
                    let depth = sink(m, o.at, 1.5);
                    assert!(depth.is_some_and(|d| d > 0.5), "{} {} at {:?} is on water and must be sunk", m.id, o.graphics, o.at);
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
}
