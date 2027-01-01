//! A sitter's hips go over the drawn seat of the zone that draws him (BUG-5e1a7c80): a girl sat on the air beside her chair.
use super::{seat_at, seat_top};

/// A flat square of side `wide` at height `y` about (x, z).
fn plate(x: f32, z: f32, wide: f32, y: f32) -> [[[f32; 3]; 3]; 2] {
    let (a, b, c, d) = (x - wide / 2., x + wide / 2., z - wide / 2., z + wide / 2.);
    [[[a, y, c], [b, y, c], [b, y, d]], [[a, y, c], [b, y, d], [a, y, d]]]
}

#[test]
fn a_chair_half_a_cell_off_the_sitter_s_cell_is_his_seat_and_a_table_is_none() {
    // SAFFRON's house: the chair lies north and a little west of her cell, the table's top over her cell
    let room = [plate(2.85, 2.45, 0.5, 0.4), plate(3.4, 3.0, 0.9, 0.6)].concat();
    assert_eq!(seat_top(&room, 3., 3., 0.), None, "a table's top is no seat");
    let seat = seat_at(&room, 3., 3., 0.).expect("the chair within reach");
    let (east, south) = seat.middle.expect("its middle");
    assert!((seat.top - 0.4).abs() < 1e-5 && (east + 0.15).abs() < 0.01 && (south + 0.55).abs() < 0.01, "{} {east} {south}", seat.top);
    assert!(seat_at(&room, 3., 5., 0.).is_none(), "none within reach: he stands");
}

/// Over a made world (FIRERED_MADE_WORLD): every sitter of every zone has a drawn seat within reach.
#[test]
fn every_sitter_of_the_made_world_has_a_drawn_seat() {
    let Some(folder) = std::env::var_os("FIRERED_MADE_WORLD").map(std::path::PathBuf::from) else { return };
    let read = |path: std::path::PathBuf| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).expect("a made file")).expect("json");
    let mut bare = Vec::new();
    for entry in std::fs::read_dir(folder.join("layers")).expect("layers") {
        let layer = read(entry.expect("a layer").path());
        let zone = layer["zone"].as_str().expect("zone").to_string();
        for who in layer["sits"].as_array().into_iter().flatten().filter_map(|w| w.as_str()) {
            let Some(cell) = layer["cells"][who].as_array() else { continue };
            let [x, z] = [0, 1].map(|i| cell[i].as_i64().expect("a cell") as usize);
            let floor = read(folder.join("zones").join(format!("{zone}.json")))["heights"][z][x].as_f64().unwrap_or(0.) as f32 / 100.;
            let faces = firered_native_prototype::world_zone::solid_triangles(&folder, &[(zone.clone(), Default::default())]);
            if seat_at(&faces, x as f32, z as f32, floor).is_none() {
                bare.push(format!("{} {who} in {zone} at {x},{z}", layer["firered"]));
            }
        }
    }
    assert!(bare.is_empty(), "{bare:#?}");
}
