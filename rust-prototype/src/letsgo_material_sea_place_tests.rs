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
                crate::presentation::FarSea { level, cells: vec![(0, 0)], zones: vec![] },
                Mesh3d(mesh),
                Transform::default(),
            ))
            .id()
    };
    let (cape, isle) = (far(&mut app, "cape", 1.5), far(&mut app, "isle", 0.));
    note_zone_level(&mut app.world_mut().resource_mut::<MadeWater>(), "cape", 1.5);
    for y in [-0.12, 0.0, 0.5] {
        note_zone_level(&mut app.world_mut().resource_mut::<MadeWater>(), "isle", y);
    }
    app.update();
    let height = |e: Entity, laid: f32| laid + app.world().get::<Transform>(e).unwrap().translation.y;
    assert!((height(cape, 1.5) - 1.498).abs() < 1e-5, "{}", height(cape, 1.5));
    assert!((height(isle, 0.) + 0.122).abs() < 1e-5, "{}", height(isle, 0.));
}

/// Where a zone's own sheet covers a cell the far sea laid there too: two see-through sheets, a darker patch.
#[test]
fn the_far_sheet_leaves_out_what_the_zone_s_own_sheet_covers() {
    assert_eq!(cells_under(&[[0., 0., 0.], [2., 0., 0.], [0., 0., 2.]], &[0, 1, 2]), [(0, 0)].into_iter().collect());
    // a cell's two triangles: its middle is on their shared edge, and one of them has it
    assert_eq!(cells_under(&[[0., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 0., 0.]], &[0, 1, 2, 0, 2, 3]), [(0, 0)].into_iter().collect());
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    let cells = vec![(-1, 0), (-2, 0)];
    let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(0., &cells));
    app.world_mut().spawn((
        crate::presentation::OuterWater { map: "z".into(), bed: false },
        crate::presentation::FarSea { level: 0., cells, zones: vec![("z".into(), firered_native_prototype::Cell(0, 0))] },
        Mesh3d(mesh.clone()),
        Transform::default(),
    ));
    app.world_mut().resource_mut::<MadeWater>().reach.insert("z".into(), [(-1, 0)].into_iter().collect());
    app.update();
    assert_eq!(app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap().count_vertices(), 4);
}
