use super::*;

/// Six Island: the sea's net did not meet itself along the straight line where two zones' sheets join (BUG-5e1a7bcd).
#[test]
fn the_sea_s_picture_is_placed_by_the_world_on_both_sides_of_an_edge() {
    let shader = include_str!("../shaders/letsgo_field.wgsl").replace('\r', "");
    let body = |name: &str| shader.split(&format!("fn {name}(")).nth(1).unwrap_or_default().split("\n}\n").next().unwrap_or_default().to_string();
    let water = body("own_water_colour");
    assert!(water.contains("let uv = sea_place(in);") && !water.contains("let uv = in.uv;"), "the sheet reads its own coordinates");
    let place = body("sea_place");
    assert!(place.contains("in.world_position") && place.contains("fade_data.sea"), "{place}");
    for origin in [[0, 0], [133, 82]] {
        // a made file's point (5, 30) as the game draws it
        let drawn = firered_native_prototype::world_zone::placed([5., 0., 30.]);
        let at = sea_place([drawn[0], drawn[2]], [origin[0] as f32 + 0.5, origin[1] as f32 + 0.5]);
        let made = crate::presentation::sea_uv(origin[0] as f32 + 5., origin[1] as f32 + 30.);
        assert!((at[0] - made[0]).abs() < 1e-5 && (at[1] - made[1]).abs() < 1e-5, "{at:?} {made:?}");
    }
    let own = serde_json::json!({"water_own": 1});
    assert!(sea_placed(KIND_WATER, &own, true));
    assert!(!sea_placed(KIND_WATER, &serde_json::json!({"water_own": 1, "rate": 2.0}), true), "a water with a pace of its own");
    assert!(!sea_placed(KIND_WATER, &own, false), "a room's water");
    assert!(!sea_placed(KIND_WATER, &serde_json::json!({}), true), "the older maps' water");
}

/// One flat face of a zone's sheet at `y`, noted.
fn flat_at(app: &mut App, zone: &str, y: f32) {
    let face = [Vec3::new(0., y, 0.), Vec3::new(1., y, 0.), Vec3::new(0., y, 1.)];
    note_zone_level(&mut app.world_mut().resource_mut::<MadeWater>(), zone, &face, &[0, 1, 2]);
}

/// The far sea lay at the height one surfs on less a figure of the game's; a zone's own sheet says where it lies.
#[test]
fn the_far_sea_lies_with_the_zone_s_own_sheet() {
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    let far = |app: &mut App, map: &str, level: f32| {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(level, &[(0, 0)]));
        app.world_mut()
            .spawn((
                crate::presentation::OuterWater { map: map.into(), bed: false },
                crate::presentation::FarSea { level, cells: vec![(0, 0)], zones: vec![], carried: [].into() },
                Mesh3d(mesh),
                Transform::default(),
            ))
            .id()
    };
    let (cape, isle) = (far(&mut app, "cape", 1.5), far(&mut app, "isle", 0.));
    flat_at(&mut app, "cape", 1.5);
    for y in [-0.12, 0.0, 0.5] {
        flat_at(&mut app, "isle", y);
    }
    app.update();
    let height = |e: Entity, laid: f32| laid + app.world().get::<Transform>(e).unwrap().translation.y;
    assert!((height(cape, 1.5) - 1.5).abs() < 1e-5, "{}", height(cape, 1.5));
    assert!((height(isle, 0.) + 0.12).abs() < 1e-5, "{}", height(isle, 0.));
}

/// Where a zone's own sheet covers a cell the far sea laid there too: two see-through sheets, a darker patch.
#[test]
fn the_far_sheet_leaves_out_what_the_zone_s_own_sheet_covers() {
    assert_eq!(cells_under(&[[0., 0., 0.], [2., 0., 0.], [0., 0., 2.]], &[0, 1, 2]), [(0, 0)].into_iter().collect());
    // BUG-5e1a7c5e, a stepped or slanted edge: a cell the sheet covers only in part keeps the far sea under it, so no point is under neither
    assert_eq!(cells_under(&[[0., 0., 0.], [0., 0., 1.], [1.5, 0., 1.], [1.5, 0., 0.]], &[0, 1, 2, 0, 2, 3]), [(0, 0)].into_iter().collect());
    assert!(cells_under(&[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]], &[0, 1, 2]).is_empty(), "half a cell");
    // a cell's two triangles cover it whole
    assert_eq!(cells_under(&[[0., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 0., 0.]], &[0, 1, 2, 0, 2, 3]), [(0, 0)].into_iter().collect());
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    let cells = vec![(-1, 0), (-2, 0)];
    let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(0., &cells));
    app.world_mut().spawn((
        crate::presentation::OuterWater { map: "z".into(), bed: false },
        crate::presentation::FarSea { level: 0., cells, zones: vec![("z".into(), firered_native_prototype::Cell(0, 0))], carried: [].into() },
        Mesh3d(mesh.clone()),
        Transform::default(),
    ));
    app.world_mut().resource_mut::<MadeWater>().reach.insert("z".into(), [(-1, 0)].into_iter().collect());
    app.update();
    assert_eq!(app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap().count_vertices(), 4);
}

/// Six Island's south edge: a thin pale line ran along the whole sea, the zone's sheet and the sea past it two sheets at two heights
/// (BUG-5e1a7bcd). At a south edge and at an east one they share their edge at one height, and the covered cell is laid once.
#[test]
fn the_far_sea_meets_the_zone_s_sheet_at_one_height_along_their_edge() {
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    // a made-up place with the sea on two sides: its own sheet covers (0, 0), the sea past it lies south and east of that
    let cells = vec![(0, 0), (0, 1), (1, 0)];
    let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(1.5, &cells));
    let far = app
        .world_mut()
        .spawn((
            crate::presentation::OuterWater { map: "isle".into(), bed: false },
            crate::presentation::FarSea { level: 1.5, cells, zones: vec![("isle".into(), firered_native_prototype::Cell(0, 0))], carried: [].into() },
            Mesh3d(mesh.clone()),
            Transform::default(),
        ))
        .id();
    let zone_level = 1.5;
    flat_at(&mut app, "isle", zone_level);
    app.world_mut().resource_mut::<MadeWater>().reach.insert("isle".into(), [(0, 0)].into_iter().collect());
    app.update();
    let moved = app.world().get::<Transform>(far).unwrap().translation.y;
    let laid = app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap();
    assert_eq!(laid.count_vertices(), 8, "the covered cell is not laid twice");
    let points = laid.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
    assert!(points.iter().all(|p| p[1] + moved == zone_level), "one height: {points:?} moved {moved}");
    let zone = crate::presentation::far_sheet(1.5, &[(0, 0)]);
    let zone = zone.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
    for (edge, four) in [("south", &points[..4]), ("east", &points[4..])] {
        let shared = four.iter().filter(|p| zone.iter().any(|z| (z[0], z[2]) == (p[0], p[2]))).count();
        assert_eq!(shared, 2, "the two sheets share the {edge} edge's two corners: no gap");
    }
}
