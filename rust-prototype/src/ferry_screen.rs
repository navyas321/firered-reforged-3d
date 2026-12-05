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
use bevy::light::{NotShadowCaster, NotShadowReceiver};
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
/// The rows of the wave crests across the sea, and the spacing along it (the water picture repeats every 64 pixels), in tiles.
const ROWS: [f32; 5] = [-3.6, -1.8, 0., 1.8, 3.6];
const SPACING: f32 = 4.;
const COLUMNS: usize = 8;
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
    crests: Vec<(Entity, usize, f32)>,
    wakes: Vec<(Entity, Handle<StandardMaterial>)>,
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
    scenery: Res<models::Scenery>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut placed: Query<(&mut Transform, &mut Visibility), (With<FerryPart>, Without<SceneCamera>)>,
    mut camera: Query<(&mut Transform, &mut Projection), (With<SceneCamera>, Without<FerryPart>)>,
    mut fades: Query<&mut BackgroundColor>,
) {
    if field.ferry_frames == 0 {
        if let Some(old) = draw.parts.take() {
            let Parts { ship, water, crests, wakes, bars, fade } = old;
            for e in [ship, water, fade].into_iter().chain(bars).chain(crests.into_iter().map(|c| c.0)).chain(wakes.into_iter().map(|w| w.0)) {
                c.entity(e).despawn();
            }
        }
        return;
    }
    if draw.parts.is_none() {
        let hidden = || (FerryPart, NotShadowCaster, NotShadowReceiver, Visibility::Hidden);
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        // The sea: one wide sheet of the field's water, and the lighter crests of its waves laid on it.
        let water = c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(art.water()), Transform::from_translation(STAGE + Vec3::new(0., -0.05, 0.)).with_scale(Vec3::new(120., 0.1, 60.)), FerryPart, NotShadowCaster)).id();
        let crest_mesh = meshes.add(Cuboid::new(1.4, 0.02, 0.14));
        let crest_material = soft(&mut materials, [1., 1., 1.], 0.32);
        let mut crests = Vec::new();
        for (row, _) in ROWS.iter().enumerate() {
            for column in 0..COLUMNS {
                crests.push((c.spawn((Mesh3d(crest_mesh.clone()), MeshMaterial3d(crest_material.clone()), Transform::default(), hidden())).id(), column, row as f32));
            }
        }
        // The ferry: a model or a built hull, drawn bow to the west; it is turned to its course when placed.
        let ship = c.spawn((Transform::default(), Visibility::Hidden, FerryPart, NotShadowCaster, NotShadowReceiver)).id();
        if scenery.leaving_ships.contains(super::ss_anne_screen::LETS_GO_SHIP) {
            let scene = models::load_glb(&server, bevy::gltf::GltfAssetLabel::Scene(0).from_asset(super::ss_anne_screen::LETS_GO_SHIP.to_owned()));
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
        let wake_mesh = meshes.add(Cuboid::new(1., 0.02, 1.));
        let wakes = (0..WAKES)
            .map(|_| {
                let material = soft(&mut materials, [1., 1., 1.], 0.5);
                (c.spawn((Mesh3d(wake_mesh.clone()), MeshMaterial3d(material.clone()), Transform::default(), hidden())).id(), material)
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
        draw.parts = Some(Parts { ship, water, crests, wakes, bars, fade });
    }
    let Some(parts) = &draw.parts else { return };
    // The frame of the scene: the first tick is frame 1.
    let frame = sea::TOTAL_FRAMES - field.ferry_frames + 1;
    let east = field.ferry_east;
    let course = if east { 1. } else { -1. };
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
    // The waves pass the other way to the boat: a crest keeps its place on the sea, which moves under the screen.
    let scrolled = sea::water_scroll(east, frame) as f32 / TILE;
    let span = SPACING * COLUMNS as f32;
    for (e, column, row) in &parts.crests {
        let stagger = if (*row as i32) % 2 == 0 { 0. } else { SPACING / 2. };
        let x = (*column as f32 * SPACING + stagger - scrolled).rem_euclid(span) - span / 2.;
        place(*e, STAGE + Vec3::new(x, 0.02, ROWS[*row as usize]), None, None, true);
    }
    let ferry = sea::ferry_x(east, frame);
    // The bow points the way the boat goes: the model's bow is to the west.
    let turn = Quat::from_rotation_y(if east { std::f32::consts::PI } else { 0. });
    match ferry {
        Some(x) => place(parts.ship, STAGE + Vec3::new(along(x), 0., 0.), None, Some(turn), true),
        None => place(parts.ship, STAGE, None, None, false),
    }
    // A wake lies where the ferry was when it was made, spreading and thinning as it ages, a little behind the stern.
    let alive = sea::wakes(east, frame);
    for (i, (e, material)) in parts.wakes.iter().enumerate() {
        match alive.get(i) {
            Some((x, age)) => {
                let life = *age as f32 / sea::WAKE_LIFE as f32;
                place(*e, STAGE + Vec3::new(along(*x) - course * 1.7, 0.03, 0.), Some(Vec3::new(0.9 + life * 1.4, 1., 0.5 + life * 0.9)), None, true);
                if let Some(m) = materials.get_mut(material) {
                    m.base_color = Color::srgba(1., 1., 1., 0.55 * (1. - life));
                }
            }
            None => place(*e, STAGE, None, None, false),
        }
    }
    if let Ok(mut black) = fades.get_mut(parts.fade) {
        black.0 = Color::srgba(0., 0., 0., sea::blackness(frame));
    }
}
