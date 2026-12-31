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

#[test]
fn the_own_water_is_noted_at_every_corner_and_cell_it_reaches() {
    let points = [
        // a flat sheet at -0.5 over (0..2, 0..2), and from its south edge a slope down to -1.0 two cells on
        [0., -0.5, 0.], [2., -0.5, 0.], [2., -0.5, 2.], [0., -0.5, 2.], [2., -1., 4.], [0., -1., 4.],
        // half a cell
        [4., -0.8, 0.], [5., -0.8, 0.], [4., -0.8, 1.],
    ];
    let triangles = [0, 3, 2, 0, 2, 1, 3, 5, 4, 3, 4, 2, 6, 8, 7];
    let (corners, lows) = water_under(&points, &triangles);
    let at = |x, z| corners[&(x, z)];
    assert_eq!((at(1, 1), at(1, 2)), (-0.5, -0.5));
    assert!((at(1, 3) + 0.75).abs() < 1e-5 && (at(1, 4) + 1.).abs() < 1e-5, "along the slope: {} {}", at(1, 3), at(1, 4));
    assert!((lows[&(0, 2)] + 0.75).abs() < 1e-5 && (lows[&(0, 3)] + 1.).abs() < 1e-5, "a cell's lowest");
    assert_eq!(lows[&(4, 0)], -0.8, "a cell covered in part");
    assert!(corners.contains_key(&(5, 0)) && !corners.contains_key(&(5, 1)));
}

/// The carried sheet and its bed over a sea at -0.5 with a pool at -1.0 south of it, laid as `rebuild` lays them at -0.5.
fn a_stepped_sea(app: &mut App) -> (Handle<Mesh>, Handle<Mesh>, Entity, Entity) {
    let water = |x: i32, z: i32| (0..8).contains(&x) && (0..4).contains(&z) || (0..4).contains(&x) && (4..8).contains(&z);
    let carried: Vec<(i32, i32)> = (-6..14).flat_map(|z| (-6..14).map(move |x| (x, z))).filter(|&(x, z)| !water(x, z)).collect();
    let under: Vec<(i32, i32)> = (-6..14).flat_map(|z| (-6..14).map(move |x| (x, z))).collect();
    let mut made = app.world_mut().resource_mut::<MadeWater>();
    let mut own = crate::zone_scene::Corners::new();
    let mut low = HashMap::new();
    for (x0, z0, w, h, y) in [(0, 0, 8, 4, -0.5), (0, 4, 4, 4, -1.0f32)] {
        for z in z0..=z0 + h {
            for x in x0..=x0 + w {
                own.entry((x, z)).and_modify(|v: &mut f32| *v = v.min(y)).or_insert(y);
                if x < x0 + w && z < z0 + h {
                    low.insert((x, z), y);
                }
            }
        }
    }
    made.corner.insert("z".into(), own);
    made.low.insert("z".into(), low);
    made.reach.insert("z".into(), (0..8).flat_map(|x| (0..4).map(move |z| (x, z))).chain((0..4).flat_map(|x| (4..8).map(move |z| (x, z)))).collect());
    let lay = |app: &mut App, bed: bool, cells: &[(i32, i32)]| {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(-0.5, cells));
        let sea = crate::presentation::FarSea { level: -0.5, cells: cells.to_vec(), zones: vec![("z".into(), firered_native_prototype::Cell(0, 0))], carried: carried.clone().into() };
        let entity = app.world_mut().spawn((crate::presentation::OuterWater { map: "z".into(), bed }, sea, Mesh3d(mesh.clone()), Transform::default())).id();
        (mesh, entity)
    };
    let (sheet, sheet_at) = lay(app, false, &carried);
    let (bed, bed_at) = lay(app, true, &under);
    (sheet, bed, sheet_at, bed_at)
}

/// A mesh's quads as the game draws them: each cell with its four corners.
fn quads(app: &App, mesh: &Handle<Mesh>, entity: Entity) -> Vec<((i32, i32), Vec<[f32; 3]>)> {
    let moved = app.world().get::<Transform>(entity).unwrap().translation.y;
    let points = app.world().resource::<Assets<Mesh>>().get(mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
    points.chunks_exact(4).map(|q| (((q[0][0] + 0.5).round() as i32, (q[0][2] + 0.5).round() as i32), q.iter().map(|p| [p[0], p[1] + moved, p[2]]).collect())).collect()
}

/// BUG-5e1a7c5e through the system: the bed stays under the pool, the sheet meets each water at its height.
#[test]
fn the_sea_past_the_edge_and_its_bed_follow_a_lower_pool() {
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    let (sheet, bed, sheet_at, bed_at) = a_stepped_sea(&mut app);
    flat_at(&mut app, "z", -0.5);
    app.update();
    for (cell, four) in quads(&app, &bed, bed_at) {
        if (0..4).contains(&cell.0) && (4..8).contains(&cell.1) {
            assert!(four.iter().all(|p| p[1] <= -1.2 + 1e-5), "the bed over the pool at {cell:?}: {four:?}");
        }
    }
    let corner = |x: f32, z: f32| quads(&app, &sheet, sheet_at).iter().flat_map(|(_, q)| q.clone()).find(|p| p[0] == x && p[2] == z).expect("a corner there")[1];
    // the pool's east edge (x = 4) and the sea's east edge (x = 8), in the drawn frame half a cell west of the corner
    assert!((corner(3.5, 5.5) + 1.).abs() < 1e-5, "the pool's edge: {}", corner(3.5, 5.5));
    assert!((corner(7.5, 1.5) + 0.5).abs() < 1e-5, "the sea's edge: {}", corner(7.5, 1.5));
}

/// ROUTE 18's hold: one height, and the sea and its bed lie flat as they did, moved and not made again.
#[test]
fn a_place_with_one_water_height_keeps_its_flat_sea_and_bed() {
    let mut app = App::new();
    app.init_resource::<MadeWater>().init_resource::<Assets<FieldMaterial>>().init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().add_systems(Update, outer_water_look);
    let carried: Vec<(i32, i32)> = vec![(4, 0), (4, 1)];
    let lay = |app: &mut App, bed: bool| {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(crate::presentation::far_sheet(-0.25, &carried));
        let sea = crate::presentation::FarSea { level: -0.25, cells: carried.clone(), zones: vec![("z".into(), firered_native_prototype::Cell(0, 0))], carried: carried.clone().into() };
        let entity = app.world_mut().spawn((crate::presentation::OuterWater { map: "z".into(), bed }, sea, Mesh3d(mesh.clone()), Transform::default())).id();
        (mesh, entity)
    };
    let (sheet, sheet_at) = lay(&mut app, false);
    let (bed, bed_at) = lay(&mut app, true);
    let corners: crate::zone_scene::Corners = [(4, 0), (4, 1), (4, 2)].into_iter().map(|c| (c, -0.5)).collect();
    let mut made = app.world_mut().resource_mut::<MadeWater>();
    made.corner.insert("z".into(), corners);
    made.low.insert("z".into(), (0..4).map(|x| ((x, 0), -0.5)).collect());
    flat_at(&mut app, "z", -0.5);
    app.update();
    for (mesh, entity) in [(&sheet, sheet_at), (&bed, bed_at)] {
        let moved = app.world().get::<Transform>(entity).unwrap().translation.y;
        assert!((moved + 0.25).abs() < 1e-5, "moved down to the water, not made again: {moved}");
        assert_eq!(app.world().resource::<Assets<Mesh>>().get(mesh).unwrap().count_vertices(), 8);
    }
}
