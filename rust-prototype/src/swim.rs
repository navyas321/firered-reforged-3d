//! People on water (owner 2026-12-05, common-issue row C36): a SWIMMER in the Cerulean Gym's pool stood upright on top of the water. A person whose
//! cell is water is drawn in it: sunk so the water line is just under his chest. A swimmer or tuber treads there (owner 12-25, "People swimming look
//! like they are just dead"; reports/swimmers-design-1225.md): upright, rising, falling and swaying in his idle clip (the Let's Go swimmer packs
//! have no swim clip). One rule, on the map's own water cells (the cells SURF and fishing read), for every map.
use crate::{Cell, Map};

/// How much of his height is under the water: Let's Go's own swimmers stand with the water just under the chest.
pub const SINK: f32 = 0.58;
/// How far he rises and falls each way, in metres (6 cm in all), and how fast (radians a second: once in 2.7 s).
pub const BOB: f32 = 0.03;
pub const BOB_RATE: f32 = std::f32::consts::TAU / 2.7;
/// A swimmer's sway to each side (2 degrees), at half the rate of the rise and fall.
pub const SWAY: f32 = 0.035;
/// How far he leans forward (12 degrees) while he glides to another cell: he never walks in the water.
pub const LEAN: f32 = 0.21;

/// Where a model's feet go: on a water cell, sunk to the water line under the `surface`; else the `dry` ground. The people's models and
/// the marks over their heads both stand on it, so a "!" is over the head where the head now is.
pub fn feet(map: &Map, cell: Cell, height: f32, surface: f32, dry: f32) -> f32 {
    sink(map, cell, height).map_or(dry, |depth| surface - depth)
}
/// With Let's Go's own treading clip (`Float`, lent by Setup) the body is set by the waist: the water line is this share of the
/// height over the clip's mean waist height, the same line as `SINK` standing (design step 5).
pub const OVER_WAIST: f32 = 0.11;
/// The seconds the change between the standing stance and the treading clip takes.
pub const BLEND_SECS: f32 = 0.25;

/// How far under the surface the origin of a person playing `Float` stands: his waist in the clip and `OVER_WAIST` of his height.
pub fn float_depth(height: f32, waist_m: f32) -> f32 {
    waist_m + height.max(0.5) * OVER_WAIST
}

/// The treading person's origin height between the standing stance `stood` (share 0) and the clip's own place (share 1).
pub fn float_y(stood: f32, height: f32, waist_m: f32, share: f32) -> f32 {
    stood - (float_depth(height, waist_m) - height.max(0.5) * SINK) * share
}

/// `share` moved `dt` seconds toward the clip (`on`) or back to standing.
pub fn blend(share: f32, on: bool, dt: f32) -> f32 {
    let step = dt / BLEND_SECS;
    (share + if on { step } else { -step }).clamp(0., 1.)
}

/// A tuber sits a little higher in his swim ring: half his height under the water (swimmers-design-1225.md step 6).
pub const TUBE_SINK: f32 = 0.50;
/// His ring's outer radius and its thickness, shares of the height he is drawn at.
pub const TUBE_RADIUS: f32 = 0.34;
pub const TUBE_THICKNESS: f32 = 0.09;

/// The colour of the swim ring of a person whose object picture is `graphics` (FireRed's two tuber pictures: the boy's purple, the
/// girl's red); None for anyone who is no tuber.
pub fn tube_of(graphics: &str) -> Option<[f32; 3]> {
    let kind = graphics.split_once("TUBER_")?.1;
    Some(if kind.starts_with('F') { [0.85, 0.16, 0.16] } else { [0.52, 0.28, 0.72] })
}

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

/// The kinds (model keys) that tread on a water cell: the swimmers and the tubers.
pub fn treads(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("swimmer") || k.contains("tuber")
}
/// How a person (model key `key`) is drawn this frame; `on_water` is whether his cell is water (the draw site asks this and nothing else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Not on water: his own drawing, untouched.
    Land,
    /// On water but not a swimmer or tuber (a Lapras rider, a person who wades): sunk to the water line, upright and unswayed.
    Sunk,
    /// A swimmer or tuber on water: upright, treading, with the soft ring round him.
    Tread,
}
pub fn pose(key: &str, on_water: bool) -> Pose {
    if !on_water { Pose::Land } else if treads(key) { Pose::Tread } else { Pose::Sunk }
}
/// Where a treading person is drawn `t` seconds in: the height of his origin (his feet) and his roll. He stays upright, on his own cell.
pub struct Stance {
    pub y: f32,
    pub roll: f32,
}
pub fn stance(surface: f32, height: f32, t: f32, seed: f32) -> Stance {
    Stance { y: surface - height.max(0.5) * SINK + bob(t, seed), roll: (t * BOB_RATE * 0.5 + seed).sin() * SWAY }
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
    fn the_mark_over_a_swimmer_stands_over_where_his_head_is() {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let m = world.map("cerulean_gym");
        let cells = || (0..m.width() as i32).flat_map(|x| (0..m.height() as i32).map(move |z| Cell(x, z)));
        let (wet, dry) = (cells().find(|&c| m.water(c)).unwrap(), cells().find(|&c| !m.water(c)).unwrap());
        // his mark's own offset is `gap` over a head 1.65 m above the feet
        let gap = 0.2;
        assert!((feet(m, wet, 1.65, -0.5, -1.9) + 1.65 + gap - (-0.5 + 0.693 + gap)).abs() < 1e-3);
        assert_eq!(feet(m, dry, 1.65, -0.5, 0.0), 0.0);
    }

    #[test]
    fn the_swell_is_small_and_never_lifts_him_out() {
        for i in 0..200 {
            assert!(bob(i as f32 * 0.1, 1.3).abs() <= BOB + 1e-6);
        }
        assert!(BOB < 0.05 && SINK > 0.4 && SINK < 0.8);
    }
    /// Owner 12-25, "People swimming look like they are just dead" (swimmers-design-1225.md step 1): upright, the water line at 0.58 of the
    /// height, the head and shoulders out; the same height as the same swimmer drawn from across a map's edge (`sink`).
    #[test]
    fn a_swimmer_on_water_stands_upright_in_it_to_the_chest() {
        let s = stance(-0.5, 1.65, 0., 0.);
        assert!((s.y - -1.457).abs() < 1e-3, "root {}", s.y);
        assert!((s.y + 1.65 - (-0.5 + 0.693)).abs() < 1e-3, "head top {}", s.y + 1.65);
        assert!((s.y - (-0.5 - 1.65 * SINK)).abs() < 1e-6, "as across a map's edge");
        assert!(treads("tr0036_00_swimmerm") && treads("tr0037_02_swimmerf") && treads("TUBER_M_WATER"));
        for kind in ["tr0033_00_woman", "seagallop", "ss_anne", "lapras", "red", "tr0003_01_rival"] {
            assert!(!treads(kind), "{kind} keeps its own drawing");
        }
    }

    /// Step 5's numbers: a man of 1.65 m whose clip has its waist 1.10 m up stands 1.2815 m under the surface in it and 0.957 m
    /// standing; the water line is 0.18 m over the waist either way; the change takes a quarter of a second.
    #[test]
    fn the_treading_clip_sets_the_body_by_its_waist() {
        let stood = stance(0., 1.65, 0., 0.).y;
        assert!((stood - -0.957).abs() < 1e-3, "standing {stood}");
        assert!((float_y(stood, 1.65, 1.10, 1.) - -1.2815).abs() < 1e-4, "floating {}", float_y(stood, 1.65, 1.10, 1.));
        assert!((float_y(stood, 1.65, 1.10, 0.) - stood).abs() < 1e-6);
        assert!((float_depth(1.65, 1.10) - 1.10 - 0.1815).abs() < 1e-4);
        let mut share = 0.;
        for _ in 0..15 {
            share = blend(share, true, 1. / 60.);
        }
        assert!((share - 1.).abs() < 1e-4, "{share}");
        assert!((blend(share, false, 0.125) - 0.5).abs() < 1e-4);
        assert_eq!((blend(1., true, 1.), blend(0., false, 1.)), (1., 0.));
    }

    /// 6 cm in all over 2.7 s, and a sway within 2 degrees over 5.4 s.
    #[test]
    fn a_swimmer_rises_and_falls_six_centimetres_and_sways_two_degrees() {
        let still = -0.5 - 1.65 * SINK;
        let at = |t: f32| stance(-0.5, 1.65, t, 0.);
        let (low, high) = (0..540).map(|i| at(i as f32 * 0.01).y - still).fold((0f32, 0f32), |(l, h), d| (l.min(d), h.max(d)));
        assert!((high - low - 0.06).abs() < 1e-3, "span {}", high - low);
        for i in 0..100 {
            let t = i as f32 * 0.05;
            assert!((at(t).y - at(t + 2.7).y).abs() < 1e-4, "period at {t}");
            assert!((at(t).roll - at(t + 5.4).roll).abs() < 1e-4 && at(t).roll.abs() <= 0.035 + 1e-6, "roll at {t}: {}", at(t).roll);
        }
        assert!((0..540).any(|i| at(i as f32 * 0.01).roll.abs() > 0.03), "he does sway");
    }

    /// The pose chosen at the draw site for (kind, on_water): a swimmer or tuber treads only on water; any other kind never does.
    #[test]
    fn the_pose_follows_the_kind_and_the_cell() {
        for kind in ["tr0036_00_swimmerm", "tr0037_02_swimmerf", "TUBER_M_WATER"] {
            assert_eq!(pose(kind, true), Pose::Tread, "{kind} on water");
            assert_eq!(pose(kind, false), Pose::Land, "{kind} on land");
        }
        for kind in ["tr0033_00_woman", "red", "lapras", "seagallop"] {
            assert_ne!(pose(kind, true), Pose::Tread, "{kind} on water");
            assert_eq!(pose(kind, false), Pose::Land, "{kind} on land");
        }
    }

    /// Step 6: the two tuber pictures wear their rings' colours, a swimmer wears none, and a tuber's water line is half his height.
    #[test]
    fn a_tuber_wears_a_ring_of_his_picture_s_colour_and_a_swimmer_none() {
        let boy = tube_of("OBJ_EVENT_GFX_TUBER_M_WATER").expect("a boy's ring");
        let girl = tube_of("OBJ_EVENT_GFX_TUBER_F").expect("a girl's ring");
        assert!(boy[2] > boy[0] && girl[0] > girl[2] + 0.5 && boy != girl, "{boy:?} {girl:?}");
        assert_eq!(tube_of("OBJ_EVENT_GFX_SWIMMER_M_WATER"), None);
        assert_eq!(TUBE_SINK, 0.50);
        assert!(TUBE_SINK < SINK);
    }
}
