use super::tests::five_frames_of_pallet_shaped;
use super::*;
use crate::presentation::{FarSea, OuterWater, SEA_FLOOR_UNDER};
use firered_native_prototype::Cell;

/// Two zones' sheets each had a picture place of its own (BUG-5e1a7bcd).
#[test]
fn zones_that_join_share_one_sea_frame() {
    let zones = [
        ("water".to_string(), [50, 7], vec![("six".to_string(), Cell(-24, 40))]),
        ("six".to_string(), [0, 0], vec![("water".to_string(), Cell(24, -40))]),
        ("zebra".to_string(), [133, 82], vec![]),
    ];
    let frames = sea_frames(&zones);
    assert_eq!((frames["six"], frames["water"], frames["zebra"]), ([0, 0], [24, -40], [133, 82]));
    let place = |zone: &str, at: [f32; 2]| {
        let frame = frames[zone];
        crate::letsgo_material::sea_place(at, [frame[0] as f32 + 0.5, frame[1] as f32 + 0.5])
    };
    // one point of the sea, as six and as water see it
    assert_eq!(place("six", [30., -10.]), place("water", [6., 30.]));
}

/// The cells past the sides of a `width` by `height` zone, as `sea_out` carries them.
fn strip(width: i32, height: i32, west: bool, east: bool, north: bool, south: bool) -> Vec<(i32, i32)> {
    let reaches = |v: i32, len: i32, low: bool, high: bool| if v < 0 { low } else if v >= len { high } else { true };
    (-48..height + 48)
        .flat_map(|z| (-48..width + 48).map(move |x| (x, z)))
        .filter(|&(x, z)| !(0..width).contains(&x) || !(0..height).contains(&z))
        .filter(|&(x, z)| reaches(x, width, west, east) && reaches(z, height, north, south))
        .collect()
}

/// Each zone's own strip was a sheet of its own, and where two lay over each other the sea was darker (BUG-5e1a7bcd).
#[test]
fn the_far_sea_of_two_zones_is_one_sheet_with_each_cell_once() {
    let zones = [
        SeaZone { at: Cell(0, 0), width: 24, height: 30, out: Some((0., strip(24, 30, true, false, true, true))), own: vec![], bare: Default::default() },
        SeaZone { at: Cell(24, -40), width: 24, height: 100, out: Some((0., strip(24, 100, true, true, true, true))), own: vec![], bare: Default::default() },
    ];
    let cells: Vec<(i32, i32)> = far_sea(&zones).into_iter().flat_map(|(_, cells)| cells).collect();
    let once: std::collections::HashSet<_> = cells.iter().copied().collect();
    assert_eq!(cells.len(), once.len(), "a cell laid twice");
    assert!(once.contains(&(5, 32)) && !once.contains(&(5, 5)) && !once.contains(&(30, 0)), "past the zones, not in them");

    let mut height = 0;
    let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
        height = pallet.height() as i32;
        pallet.joined = vec![("route21_north".into(), Cell(0, height))];
        std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "sea": ["south", "west"]}"#).unwrap();
        std::fs::write(world.join("models").join("route21_north.glb"), b"fixture").unwrap();
        std::fs::write(world.join("models").join("route21_north.json"), r#"{"pieces": [], "sea": ["south", "west"]}"#).unwrap();
    });
    let w = app.world_mut();
    let laid: Vec<(Handle<Mesh>, bool)> = w.query_filtered::<(&Mesh3d, &OuterWater), With<FarSea>>().iter(w).map(|(m, o)| (m.0.clone(), o.bed)).collect();
    assert_eq!(laid.len(), 2, "one sheet and one bed");
    let meshes = w.resource::<Assets<Mesh>>();
    let sheet = &laid.iter().find(|(_, bed)| !bed).unwrap().0;
    let corners = meshes.get(sheet).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
    let middles: std::collections::HashSet<(i32, i32)> = corners.chunks_exact(4).map(|q| (((q[0][0] + q[2][0]) / 2.).round() as i32, ((q[0][2] + q[2][2]) / 2.).round() as i32)).collect();
    assert_eq!(middles.len(), corners.len() / 4, "a cell laid twice");
}

/// Under a zone's own sheet the sand stopped at its edge and another began 0.3 down: a line through open water.
#[test]
fn one_bed_lies_under_the_zone_s_own_sea_and_past_its_edge() {
    assert!(SEA_FLOOR_UNDER < 0.28);
    let zones = [SeaZone {
        at: Cell(0, 0),
        width: 4,
        height: 4,
        out: Some((0., strip(4, 4, false, false, false, true))),
        own: (0..4).map(|x| (x, 3)).collect(),
        bare: Default::default(),
    }];
    let count = |sheets: Vec<(f32, Vec<(i32, i32)>)>, cell| sheets.into_iter().flat_map(|(_, c)| c).filter(|c| *c == cell).count();
    assert_eq!((count(sea_bed(&zones), (1, 3)), count(sea_bed(&zones), (1, 4))), (1, 1));
    assert_eq!((count(far_sea(&zones), (1, 3)), count(far_sea(&zones), (1, 4))), (0, 1));

    let mut height = 0;
    let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
        height = pallet.height() as i32;
        std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "sea": ["south"]}"#).unwrap();
    });
    let w = app.world_mut();
    let bed = w.query_filtered::<(&Mesh3d, &OuterWater), With<FarSea>>().iter(w).find(|(_, o)| o.bed).map(|(m, _)| m.0.clone()).expect("the far sea's bed");
    let corners = w.resource::<Assets<Mesh>>().get(&bed).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
    let edge = height as f32 - 0.5;
    assert!(corners.iter().any(|p| p[2] < edge) && corners.iter().any(|p| p[2] > edge), "under the zone's own sea and past it");
    assert!(corners.iter().all(|p| (p[1] + SEA_FLOOR_UNDER).abs() < 1e-5));
}

/// BUG-5e1a7b36: One Island's strip ended 8 cells past Treasure Beach, a straight end in open sea: the sea is carried past the
/// drawn zones, not past the one.
#[test]
fn the_far_sea_reaches_past_every_drawn_zone() {
    let all = [Side::West, Side::East, Side::North, Side::South];
    // a zone of 24 by 20 with one of 40 by 40 under it, 10 cells further west
    let cells: std::collections::HashSet<(i32, i32)> = past((24, 20), [-10, 0, 30, 60], &all).into_iter().collect();
    for far in [(0, 60 + 47), (-10 - 48, 0), (29 + 48, 59), (0, -48)] {
        assert!(cells.contains(&far), "{far:?}");
    }
    assert!(!cells.contains(&(0, 60 + 48)) && !cells.contains(&(-10 - 49, 0)) && !cells.contains(&(5, 5)));
    // a side that is not sea is carried past none of them
    let north: std::collections::HashSet<(i32, i32)> = past((24, 20), [-10, 0, 30, 60], &[Side::North]).into_iter().collect();
    assert!(north.contains(&(5, -48)) && !north.contains(&(5, 61)) && !north.contains(&(31, 5)));
}

/// BUG-5e1a7c5e, Routes 13 and 18: the water ends behind a shut row, or short of the grid's edge with blank cells past it.
#[test]
fn a_sea_side_carries_the_sea_from_the_water_furthest_out_and_over_its_blank_cells() {
    let rows = ["....", ".WWW", " WWW", " XXX", "    "];
    let m = firered_native_prototype::Map::empty("made_up", rows.map(String::from).to_vec(), Cell(0, 0));
    let (_, cells) = sea_out(&m, &[Side::South], [0, 0, 4, 5]).expect("water behind a shut row is the side's sea");
    assert!(cells.contains(&(2, 5)) && cells.contains(&(2, 4)) && cells.contains(&(0, 2)) && !cells.contains(&(2, 3)));
    let zones = [SeaZone { at: Cell(0, 0), width: 4, height: 5, out: Some((0., cells)), own: vec![], bare: bare(&m, &[Side::South]).into_iter().collect() }];
    let far: Vec<(i32, i32)> = far_sea(&zones).into_iter().flat_map(|(_, c)| c).collect();
    assert!(far.contains(&(2, 4)) && far.contains(&(0, 3)) && !far.contains(&(1, 1)) && !far.contains(&(0, 0)), "{far:?}");
}

/// A made-up own sheet of one height over `w` by `h` cells from `(x0, z0)`, noted as `water_under` notes it.
fn own_water(own: &mut Corners, low: &mut std::collections::HashMap<(i32, i32), f32>, (x0, z0, w, h): (i32, i32, i32, i32), y: f32) {
    for z in z0..=z0 + h {
        for x in x0..=x0 + w {
            own.entry((x, z)).and_modify(|v| *v = v.min(y)).or_insert(y);
            if x < x0 + w && z < z0 + h {
                low.insert((x, z), y);
            }
        }
    }
}

/// The sea and the bed of a made-up place, as `outer_water_look` works them out: `waters` its own sheets (box and height), the
/// carried cells every other cell of `around` [x0, z0, x1, z1].
struct MadeSea {
    carried: Vec<(i32, i32)>,
    own: Corners,
    low: std::collections::HashMap<(i32, i32), f32>,
    sea: Corners,
    bed: Corners,
}

fn made_sea(waters: &[((i32, i32, i32, i32), f32)], around: [i32; 4], laid: f32) -> MadeSea {
    let (mut own, mut low) = (Corners::new(), std::collections::HashMap::new());
    for &(at, y) in waters {
        own_water(&mut own, &mut low, at, y);
    }
    let carried: Vec<(i32, i32)> = (around[1]..around[3]).flat_map(|z| (around[0]..around[2]).map(move |x| (x, z))).filter(|c| !low.contains_key(c)).collect();
    let cells: Vec<(i32, i32)> = carried.iter().copied().chain(low.keys().copied()).collect();
    let pins = sea_pins(&carried, &own);
    let sea = sea_heights(&carried, &pins, laid);
    let mut under = sea_heights(&cells, &pins, laid);
    for (c, y) in &own {
        if let Some(h) = under.get_mut(c) {
            *h = *y;
        }
    }
    let bed = bed_heights(&cells, &under, &low);
    MadeSea { carried, own, low, sea, bed }
}

fn corners(x: i32, z: i32) -> [(i32, i32); 4] {
    [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
}

/// No bed corner of a cell with own water lies less than the floor's depth under that water.
fn bed_over_water(m: &MadeSea) -> usize {
    m.low.iter().filter(|((x, z), y)| corners(*x, *z).iter().any(|c| m.bed[c] > **y - SEA_FLOOR_UNDER + 1e-5)).count()
}

/// The corners of carried cells that own water reaches and that are not at its height.
fn off_the_water(m: &MadeSea) -> usize {
    let at: std::collections::HashSet<(i32, i32)> = m.carried.iter().flat_map(|&(x, z)| corners(x, z)).filter(|c| m.own.contains_key(c)).collect();
    at.iter().filter(|c| (m.sea[*c] - m.own[*c]).abs() > 1e-5).count()
}

/// ROUTE 13's corner (BUG-5e1a7c5e): a sea, and south of it a pool half a cell lower, with the carried sea round the pool.
const STEPPED: [((i32, i32, i32, i32), f32); 2] = [((0, 0, 8, 4), -0.5), ((0, 4, 4, 4), -1.0)];
const AROUND: [i32; 4] = [-6, -6, 14, 14];

#[test]
fn the_bed_lies_under_the_water_at_every_height_the_place_holds() {
    let m = made_sea(&STEPPED, AROUND, -0.5);
    assert_eq!(bed_over_water(&m), 0, "cells whose bed lies over their own water");
}

#[test]
fn the_carried_sea_lies_at_the_height_of_the_water_it_meets() {
    let m = made_sea(&STEPPED, AROUND, -0.5);
    assert_eq!(off_the_water(&m), 0, "corners off the own water");
}

#[test]
fn between_two_heights_the_carried_sea_slopes_and_never_steps() {
    let m = made_sea(&[((0, 0, 4, 4), -0.5), ((14, 0, 4, 4), -1.0)], [-4, -4, 22, 8], -0.5);
    assert_eq!(off_the_water(&m), 0);
    assert!(m.sea.values().all(|y| (-1.0 - 1e-5..=-0.5 + 1e-5).contains(y)), "outside the two heights");
    let steep = m.carried.iter().map(|&(x, z)| {
        let ys = corners(x, z).map(|c| m.sea[&c]);
        ys.into_iter().fold(f32::MIN, f32::max) - ys.into_iter().fold(f32::MAX, f32::min)
    }).fold(0., f32::max);
    assert!(steep <= 0.15, "a step of {steep} in one cell");
    assert_eq!(bed_over_water(&m), 0);
}

/// CAPE BRINK beside TWO ISLAND: two drawn places, their seas at two heights.
#[test]
fn two_drawn_places_keep_each_its_bed_under_its_own_sea() {
    let m = made_sea(&[((0, 0, 8, 4), 1.5), ((16, 0, 8, 6), -0.12)], [-6, -6, 30, 12], 1.5);
    assert_eq!(bed_over_water(&m), 0, "cells whose bed lies over their own water");
    assert_eq!(off_the_water(&m), 0, "corners off the own water");
}
