//! The SEAGALLOP's crossing, drawn (0.19.0): FireRed's `DoSeagallopFerryScene` (seagallop.c) in 3D. The picture is the one of the
//! GBA scene: the sea scrolling past for 140 frames (6 pixels a frame, the other way to the boat's course), the ferry crossing it at
//! 3 pixels a frame from the edge it comes from, a wake made every fifth frame that lives 55, a band of the screen shown between two
//! black bars (WIN0V 0x1888: rows 24 to 136 of 160), the opening fading up from black and the end fading to black. The direction is
//! sTravelDirectionMatrix's (seagallop::eastbound). seagallop.rs holds every number; nothing here decides anything: it shows what the
//! field's `ferry_frames` says.
//!
//! The scene stands on a far stage (as the battle's does, so the field never shows through) and the field's camera is put over it
//! while the crossing lasts. The sea is the harbours' own made water, and the water off the ferry is Let's Go's of the S.S. ANNE
//! (seagallop::wake); the ferry is Let's Go's own
//! ship of Vermilion's harbour when the player's models hold it (the best boat Setup ships, ss_anne_screen::LETS_GO_SHIP), half its
//! size (the picture is 64 pixels, four tiles), else a small ship built of solid shapes in FireRed's colours (the ferry's white hull,
//! red band and blue deck house).
use super::{field_screen::Field, models, presentation::Art, SceneCamera, Simulation};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use firered_native_prototype::seagallop as sea;
use std::collections::HashMap;

/// Where the stage lies: far from every map and from the battle's stage (4000, 4000).
const STAGE: Vec3 = Vec3::new(-4000., 0., 4000.);
/// The camera: above and a little behind the middle of the band, looking down at the sea.
const EYE: Vec3 = Vec3::new(0., 9., 7.5);
const LOOK: Vec3 = Vec3::new(0., 0.3, 0.);
const FOV_DEGREES: f32 = 40.;
/// The black bars above and below the band: 24 of the 160 rows each.
const BAR_PERCENT: f32 = 24. / 160. * 100.;

#[derive(Component)]
pub(super) struct FerryPart;

#[derive(Resource, Default)]
pub(super) struct FerryDraw {
    parts: Option<Parts>,
    /// Let's Go's water off the ferry, drawn with the zones' effects (zone_effects.rs); empty off the crossing.
    pub(super) wake: Vec<firered_native_prototype::world_effects::Placed>,
    /// Seconds since the crossing began: that water plays from there.
    pub(super) age: f32,
    /// The donor's made water held as hidden scenes while the crossing is drawn (presentation::hold_donor_water).
    held: HashMap<String, Entity>,
}
struct Parts {
    ship: Entity,
    water: Entity,
    bed: Entity,
    bars: [Entity; 2],
    fade: Entity,
}

fn solid(materials: &mut Assets<StandardMaterial>, c: [f32; 3]) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.7, ..default() })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut draw: ResMut<FerryDraw>,
    field: Res<Field>,
    art: Res<Art>,
    catalog: Res<models::Catalog>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut placed: Query<(&mut Transform, &mut Visibility), (With<FerryPart>, Without<SceneCamera>)>,
    mut camera: Query<(&mut Transform, &mut Projection), (With<SceneCamera>, Without<FerryPart>)>,
    mut fades: Query<&mut BackgroundColor>,
    (scenery, s, server, zones): (Res<models::Scenery>, Res<Simulation>, Res<AssetServer>, Option<Res<super::zone_scene::ZoneScenes>>),
) {
    draw.wake.clear();
    if field.ferry_frames == 0 {
        if let Some(old) = draw.parts.take() {
            let Parts { ship, water, bed, bars, fade } = old;
            for e in [ship, water, bed, fade].into_iter().chain(bars) {
                c.entity(e).despawn();
            }
            for (_, e) in draw.held.drain() {
                c.entity(e).despawn();
            }
        }
        return;
    }
    if draw.parts.is_none() {
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        // The sea: the harbours' own made water (the sheet and its bed, as past a map's edge), its look given once the donor's files
        // are read (outer_water_look); the plain water colour until then.
        let folder = zones.as_ref().and_then(|zones| zones.0.as_ref()).map(|(folder, _)| folder);
        let holds = folder.is_some_and(|f| firered_native_prototype::world_zone::holds_water(f, &s.game.map, s.world.map(&s.game.map).layout_showing()));
        let donor = super::presentation::crossing_sea(&s.game.map, holds, &scenery.scenes).to_owned();
        let (pos, local, idx) = super::presentation::pond_sheet_points(0., &sea::sea_cells());
        let (sheet, under) = super::presentation::made_water_meshes(pos, &local, idx, super::presentation::SEA_FLOOR_UNDER);
        let mut lay = |mesh: Mesh, material: Handle<StandardMaterial>, bed: bool| {
            c.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::from_translation(STAGE), FerryPart, NotShadowCaster, super::presentation::OuterWater { map: donor.clone(), bed }))
                .id()
        };
        let water = lay(sheet, art.water(), false);
        let bed = lay(under, art.sea_bed(), true);
        // The ferry: a model or a built hull, drawn bow to the west; it is turned to its course when placed.
        let ship = c.spawn((Transform::default(), Visibility::Hidden, FerryPart, NotShadowCaster, NotShadowReceiver)).id();
        if catalog.has(super::ss_anne_screen::LETS_GO_SHIP) {
            let scene = catalog.scene(super::ss_anne_screen::LETS_GO_SHIP);
            let model = c.spawn((SceneRoot(scene), Transform::from_scale(Vec3::splat(sea::SHIP_SCALE)))).id();
            c.entity(ship).add_child(model);
            // Torn foam at her waterline: the harbour's own strip, hidden until its look is recorded (letsgo_material).
            let (pos, uv, idx) = sea::hull_foam();
            let points = pos.len();
            let foam = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1., 1., 1., 0.6]; points])
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
                .with_inserted_indices(Indices::U32(idx));
            let foam = c.spawn((Mesh3d(meshes.add(foam)), MeshMaterial3d(art.water()), Transform::from_xyz(0., 0.02, 0.), Visibility::Hidden,
                NotShadowCaster, super::presentation::OuterFoam { map: donor.clone() })).id();
            c.entity(ship).add_child(foam);
        } else {
            let (white, red, blue) = (solid(&mut materials, [0.93, 0.93, 0.9]), solid(&mut materials, [0.78, 0.2, 0.14]), solid(&mut materials, [0.2, 0.32, 0.62]));
            // The hull, its red band, the deck house and the bow's point: (material, middle, size) in the ship's own place, x along it.
            let pieces: [(Handle<StandardMaterial>, Vec3, Vec3); 4] = [
                (white.clone(), Vec3::new(0., 0.22, 0.), Vec3::new(3.6, 0.44, 1.2)),
                (red, Vec3::new(0., 0.1, 0.), Vec3::new(3.62, 0.14, 1.22)),
                (blue, Vec3::new(0.4, 0.66, 0.), Vec3::new(1.7, 0.45, 0.9)),
                (white, Vec3::new(-1.9, 0.22, 0.), Vec3::new(0.5, 0.36, 0.7)),
            ];
            c.entity(ship).with_children(|p| {
                for (material, at, size) in pieces {
                    p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(material), Transform::from_translation(at).with_scale(size)));
                }
            });
        }
        // The black bars and the fade over the picture, above the scene and under the field's windows.
        let bar = |c: &mut Commands, top: bool| {
            let mut node = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(BAR_PERCENT), ..default() };
            if top {
                node.top = px(0);
            } else {
                node.bottom = px(0);
            }
            c.spawn((node, BackgroundColor(Color::BLACK), GlobalZIndex(-60), FerryPart)).id()
        };
        let bars = [bar(&mut c, true), bar(&mut c, false)];
        let fade = c
            .spawn((
                Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
                BackgroundColor(Color::BLACK),
                GlobalZIndex(-59),
                FerryPart,
            ))
            .id();
        draw.parts = Some(Parts { ship, water, bed, bars, fade });
    }
    let wanted = [s.game.map.clone()];
    super::presentation::hold_donor_water(&mut c, &mut draw.held, &wanted, &scenery.scenes, &|p| server.load(GltfAssetLabel::Scene(0).from_asset(p.to_owned())), &|_| true);
    let Some((water, bed, ship, fade)) = draw.parts.as_ref().map(|p| (p.water, p.bed, p.ship, p.fade)) else { return };
    // The frame of the scene: the first tick is frame 1.
    let frame = sea::TOTAL_FRAMES - field.ferry_frames + 1;
    let east = field.ferry_east;
    // The sea lies still: the eye and the boat go along it, and on the screen it passes the other way.
    let gone = Vec3::new(sea::eye_along(east, frame), 0., 0.);
    if let Ok((mut t, mut p)) = camera.single_mut() {
        *t = Transform::from_translation(STAGE + gone + EYE).looking_at(STAGE + gone + LOOK, Vec3::Y);
        *p = Projection::Perspective(PerspectiveProjection { fov: FOV_DEGREES.to_radians(), near: 0.1, far: 400., ..default() });
    }
    let mut place = |e: Entity, at: Vec3, scale: Option<Vec3>, turn: Option<Quat>, shown: bool| {
        if let Ok((mut t, mut v)) = placed.get_mut(e) {
            t.translation = at;
            if let Some(scale) = scale {
                t.scale = scale;
            }
            if let Some(turn) = turn {
                t.rotation = turn;
            }
            *v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        }
    };
    place(water, STAGE, None, None, true);
    place(bed, STAGE, None, None, true);
    let ferry = sea::boat_along(east, frame).map(|x| STAGE + Vec3::new(x, 0., 0.));
    // The bow points the way the boat goes: the model's bow is to the west.
    let turn = Quat::from_rotation_y(if east { std::f32::consts::PI } else { 0. });
    match ferry {
        Some(at) => place(ship, at, None, Some(turn), true),
        None => place(ship, STAGE, None, None, false),
    }
    // The water off her, where she is (Let's Go's own, as the S.S. ANNE leaves).
    if let Some(at) = ferry {
        draw.wake = sea::wake(at.to_array(), if east { std::f32::consts::PI } else { 0. }, STAGE.y).to_vec();
        draw.age = frame as f32 / 60.;
    }
    if let Ok(mut black) = fades.get_mut(fade) {
        black.0 = Color::srgba(0., 0., 0., sea::blackness(frame));
    }
}
