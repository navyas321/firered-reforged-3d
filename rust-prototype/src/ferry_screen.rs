//! The SEAGALLOP's crossing, drawn (0.19.0): FireRed's `DoSeagallopFerryScene` (seagallop.c) in 3D. The picture is the one of the
//! GBA scene: the sea scrolling past for 140 frames (6 pixels a frame, the other way to the boat's course), the ferry crossing it at
//! 3 pixels a frame from the edge it comes from, a wake made every fifth frame that lives 55, a band of the screen shown between two
//! black bars (WIN0V 0x1888: rows 24 to 136 of 160), the opening fading up from black and the end fading to black. The direction is
//! sTravelDirectionMatrix's (seagallop::eastbound). seagallop.rs holds every number; nothing here decides anything: it shows what the
//! field's `ferry_frames` says.
//!
//! The scene stands on a far stage (as the battle's does, so the field never shows through) and the field's camera is put over it
//! while the crossing lasts. The sea is the water the field draws its ponds with (presentation::Art::water); the ferry is Let's Go's own
//! ship of Vermilion's harbour when the player's models hold it (the best boat Setup ships, ss_anne_screen::LETS_GO_SHIP), half its
//! size (the picture is 64 pixels, four tiles), else a small ship built of solid shapes in FireRed's colours (the ferry's white hull,
//! red band and blue deck house).
use super::{field_screen::Field, models, presentation::Art, SceneCamera};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use firered_native_prototype::seagallop as sea;

/// Where the stage lies: far from every map and from the battle's stage (4000, 4000).
const STAGE: Vec3 = Vec3::new(-4000., 0., 4000.);
/// A tile is 16 GBA pixels; the screen is 240 by 160 of them (15 by 10 tiles), the band shown 240 by 112.
const TILE: f32 = 16.;
/// The ship model's length (8 tiles) and the ferry's (4): the scale it is drawn at.
const SHIP_SCALE: f32 = 0.5;
/// The camera: above and a little behind the middle of the band, looking down at the sea.
const EYE: Vec3 = Vec3::new(0., 9., 7.5);
const LOOK: Vec3 = Vec3::new(0., 0.3, 0.);
const FOV_DEGREES: f32 = 40.;
/// The black bars above and below the band: 24 of the 160 rows each.
const BAR_PERCENT: f32 = 24. / 160. * 100.;
/// How many wakes are alive at once (a new one each 5 frames for 55).
const WAKES: usize = 11;

#[derive(Component)]
pub(super) struct FerryPart;

#[derive(Resource, Default)]
pub(super) struct FerryDraw {
    parts: Option<Parts>,
}
struct Parts {
    ship: Entity,
    water: Entity,
    bed: Entity,
    wakes: Vec<([Entity; 2], Handle<StandardMaterial>)>,
    bars: [Entity; 2],
    fade: Entity,
}

fn solid(materials: &mut Assets<StandardMaterial>, c: [f32; 3]) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.7, ..default() })
}
fn soft(materials: &mut Assets<StandardMaterial>, c: [f32; 3], alpha: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgba(c[0], c[1], c[2], alpha), alpha_mode: AlphaMode::Blend, unlit: true, ..default() })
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
) {
    if field.ferry_frames == 0 {
        if let Some(old) = draw.parts.take() {
            let Parts { ship, water, bed, wakes, bars, fade } = old;
            for e in [ship, water, bed, fade].into_iter().chain(bars).chain(wakes.into_iter().flat_map(|w| w.0)) {
                c.entity(e).despawn();
            }
        }
        return;
    }
    if draw.parts.is_none() {
        let hidden = || (FerryPart, NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        // The sea: one wide sheet of the field's water, its ripples as large as a pond's (seagallop::sea_sheet), over a dark bed.
        let (at, uv) = sea::sea_sheet();
        let mut sheet = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at.to_vec())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.to_vec())
            .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        // (the water's ripples are a normal map: they need the sheet's tangents)
        let _ = sheet.generate_tangents();
        let water = c.spawn((Mesh3d(meshes.add(sheet)), MeshMaterial3d(art.water()), Transform::from_translation(STAGE), FerryPart, NotShadowCaster)).id();
        let [wide, deep] = sea::SEA_SIZE;
        let under = solid(&mut materials, [0.04, 0.22, 0.42]);
        let bed = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(under), Transform::from_translation(STAGE + Vec3::new(0., -0.35, 0.)).with_scale(Vec3::new(wide, 0.1, deep)), FerryPart, NotShadowCaster)).id();
        // The ferry: a model or a built hull, drawn bow to the west; it is turned to its course when placed.
        let ship = c.spawn((Transform::default(), Visibility::Hidden, FerryPart, NotShadowCaster, NotShadowReceiver)).id();
        if catalog.has(super::ss_anne_screen::LETS_GO_SHIP) {
            let scene = catalog.scene(super::ss_anne_screen::LETS_GO_SHIP);
            let model = c.spawn((SceneRoot(scene), Transform::from_scale(Vec3::splat(SHIP_SCALE)))).id();
            c.entity(ship).add_child(model);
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
        // Round foam: a flat disc, one for each arm of a wake.
        let foam = meshes.add(Cylinder::new(1., 0.02));
        let wakes = (0..WAKES)
            .map(|_| {
                let material = soft(&mut materials, [1., 1., 1.], 0.5);
                let arms = [(); 2].map(|()| c.spawn((Mesh3d(foam.clone()), MeshMaterial3d(material.clone()), Transform::default(), hidden())).id());
                (arms, material)
            })
            .collect();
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
        draw.parts = Some(Parts { ship, water, bed, wakes, bars, fade });
    }
    let Some(parts) = &draw.parts else { return };
    // The frame of the scene: the first tick is frame 1.
    let frame = sea::TOTAL_FRAMES - field.ferry_frames + 1;
    let east = field.ferry_east;
    // A point of the 240-pixel screen, in the stage's tiles from its middle.
    let along = |pixel: i32| (pixel - sea::SCREEN_PX / 2) as f32 / TILE;
    if let Ok((mut t, mut p)) = camera.single_mut() {
        *t = Transform::from_translation(STAGE + EYE).looking_at(STAGE + LOOK, Vec3::Y);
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
    // The sea passes the other way to the boat: the sheet slides and jumps back a whole ripple picture, which does not show.
    place(parts.water, STAGE + Vec3::new(sea::sea_offset(east, frame), 0., 0.), None, None, true);
    let ferry = sea::ferry_x(east, frame);
    // The bow points the way the boat goes: the model's bow is to the west.
    let turn = Quat::from_rotation_y(if east { std::f32::consts::PI } else { 0. });
    match ferry {
        Some(x) => place(parts.ship, STAGE + Vec3::new(along(x), 0., 0.), None, Some(turn), true),
        None => place(parts.ship, STAGE, None, None, false),
    }
    // A wake's foam lies where the ferry was when it was made, its two arms spreading and thinning as it ages (seagallop::wake_puffs).
    let alive = sea::wakes(east, frame);
    for (i, (arms, material)) in parts.wakes.iter().enumerate() {
        match alive.get(i) {
            Some((x, age)) => {
                for (e, ([dx, dz], half, strength)) in arms.iter().zip(sea::wake_puffs(east, *age)) {
                    place(*e, STAGE + Vec3::new(along(*x) + dx, 0.03, dz), Some(Vec3::new(half * 2., 1., half)), None, true);
                    if let Some(m) = materials.get_mut(material) {
                        m.base_color = Color::srgba(1., 1., 1., strength);
                    }
                }
            }
            None => arms.iter().for_each(|e| place(*e, STAGE, None, None, false)),
        }
    }
    if let Ok(mut black) = fades.get_mut(parts.fade) {
        black.0 = Color::srgba(0., 0., 0., sea::blackness(frame));
    }
}
