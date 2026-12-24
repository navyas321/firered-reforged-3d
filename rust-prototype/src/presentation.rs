//! Simple solid geometry with original FireRed surface artwork. Gameplay depends only on lib.rs and JSON.
use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use firered_native_prototype::Prop;
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct Geometry;
/// The scene's sun (RC-14: white, not the outdoor sun's colour, in a built room).
#[derive(Component)]
pub(super) struct SceneSun;
/// The map a piece of geometry belongs to (a hash of its id; 0 for pieces of no one map: door markers,
/// people). S1 (SW-1, SW-3): crossing a border keeps a map's pieces and moves them, rather than making them
/// again.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) struct MapPiece(pub u64);
/// A map id as MapPiece stores it.
pub(super) fn map_tag(id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish() | 1
}
/// Where a piece the game draws itself was made (file and line of the spawn): a picture's `name_at` point names it (pick.rs).
#[derive(Component, Clone, Copy)]
pub(super) struct SpawnedAt(pub &'static std::panic::Location<'static>);
/// Geometry, with the map whose pieces are being made (`TAG`).
#[track_caller]
pub(super) fn geo() -> (Geometry, MapPiece, SpawnedAt) {
    (Geometry, MapPiece(TAG.with(|t| t.get())), SpawnedAt(std::panic::Location::caller()))
}
/// The player's emote marks (a script's "!" over the player), beside its PlayerPart offset.
#[derive(Component)]
pub(super) struct PlayerEmote(u8, f32);

#[derive(Component)]
pub(super) struct NpcPart {
    pub(super) id: u16,
    offset: Vec3,
    pub(super) emote: bool,
    /// Which mark an emote part is (firered_native_prototype::actors::EMOTE_*): it shows while the person's mark is that kind. 0 for every other part.
    pub(super) kind: u8,
    /// A mark of the VS SEEKER's (kind 1 and 2) is turned to the camera and tilted by this much (the bars of the "X").
    tilt: f32,
    /// 0.25.0 MT-6: a Master Trainer's speech bubble over the head, seen within MARKER_RANGE tiles while the person is there.
    marker: bool,
    model: Option<Entity>,
    /// A Pokemon placed as an object: its model follows the POKEMON models setting, not the people's (BL-3184).
    pokemon: bool,
}
impl NpcPart {
    /// A part of the stand-in block of a person or thing (not an emote mark, not a Master Trainer's bubble): shown only when its model is
    /// off, missing or failed (`block_shown`).
    pub(super) fn stand_in(&self) -> bool {
        !self.emote && !self.marker
    }
}
impl Art {
    /// Whether this material is the one a ledge's lip is drawn with (a battle on the world hides the lips near its lens).
    pub(super) fn is_lip(&self, material: &Handle<StandardMaterial>) -> bool {
        self.kit_lip == *material
    }
    /// The materials the map's own palettes are drawn with (the kit's ground, cliffs, stone, the tile colours and textures, the water, the door
    /// mats: a mat is one of the map's metatiles): FireRed's background palettes, which the weather's gamma shift (normal table) shades
    /// (`weather_screen::step`). Not the marks, beams or exit light, which are the game's own and no palette of the map.
    pub(super) fn world_materials(&self) -> Vec<Handle<StandardMaterial>> {
        let mut all = vec![
            self.kit_grass.clone(),
            self.kit_path.clone(),
            self.kit_path_soft.clone(),
            self.kit_grass_soft.clone(),
            self.kit_lip.clone(),
            self.kit_cliff.clone(),
            self.kit_stone.clone(),
            self.mat_weave.clone(),
            self.mat_border.clone(),
        ];
        all.extend(self.colors.iter().cloned());
        all.extend(self.textures.values().cloned());
        all
    }
    /// A test's Art: only the kit's grass is one of the map's materials that is not a default handle.
    #[cfg(test)]
    pub(super) fn kit_only(grass: Handle<StandardMaterial>) -> Self {
        Self { kit_grass: grass, ..Self::default() }
    }
    /// The water the field's ponds and pools are drawn with (the Seagallop's crossing lays the sea with it).
    pub(super) fn water(&self) -> Handle<StandardMaterial> {
        self.colors[WATER].clone()
    }
}
#[derive(Resource, Default)]
pub(super) struct Art {
    cube: Handle<Mesh>,
    kit_grass: Handle<StandardMaterial>,
    kit_path: Handle<StandardMaterial>,
    /// Soil laid over the grass with its alpha from the mesh's colours: soft path edges (owner).
    kit_path_soft: Handle<StandardMaterial>,
    /// ground-edges: the lawn laid over a gentle face of the game's hole ground, its alpha from the mesh's colours (as `kit_path_soft` is for the soil).
    kit_grass_soft: Handle<StandardMaterial>,
    kit_tree: Handle<Scene>,
    /// More of Pallet's tree kinds, mixed by cell with kit_tree (LS-14), when the import has them.
    kit_trees_more: Vec<Handle<Scene>>,
    /// Route 1's signpost (BL-3047 W1, LS-6), when the player's import has it (Setup's kit recipe 2).
    kit_signpost: Option<Handle<Scene>>,
    /// Pallet Town's white fence, one section along x, and its length in tiles (BL-3047, LS-5).
    kit_fence: Option<(Handle<Scene>, f32)>,
    /// stills11-caves-no-exits: Let's Go's cave ladder and its cave mouth (with its size in tiles: width, height, depth), when the player's
    /// import has them: the ways of a map the kit alone draws (world_fill::kit_cave_ways).
    kit_ladder: Option<(Handle<Scene>, Vec3)>,
    kit_cave_mouth: Option<(Handle<Scene>, Vec3)>,
    kit_grass_piece: Handle<Scene>,
    /// Undergrowth for a blocked cell nothing else shows and FireRed's round bush (world_fill, WR-3, D-716): Let's Go's small tree,
    /// which Setup's kit import always writes (import_letsgo_kit.py `tree3`), loaded like every other kit piece.
    kit_bush: Handle<Scene>,
    /// A ledge's lip (WR-5): the light rounded rim along its upper edge.
    kit_lip: Handle<StandardMaterial>,
    kit_flower: Handle<Scene>,
    kit_cliff: Handle<StandardMaterial>,
    kit_stone: Handle<StandardMaterial>,
    colors: Vec<Handle<StandardMaterial>>,
    textures: HashMap<String, Handle<StandardMaterial>>,
    /// The doormats on the ways out (BL-3056): a warm red weave inside a lighter border.
    mat_weave: Handle<StandardMaterial>,
    mat_border: Handle<StandardMaterial>,
    /// The "!" over a head (BL-3219): a red unlit mark and its white unlit outline (a hull drawn from inside).
    mat_mark: Handle<StandardMaterial>,
    mat_mark_edge: Handle<StandardMaterial>,
    /// The Vermilion Gym's electric beams (T-5, R4): the lit bar, its white core and the half-lit flicker, all unlit.
    beam_full: Handle<StandardMaterial>,
    beam_core: Handle<StandardMaterial>,
    beam_half: Handle<StandardMaterial>,
    /// A flat picture lying on a table or the floor: the TOWN MAP's (BL-3184).
    thing_map: Handle<StandardMaterial>,
    /// D-562: the light in a room's way out, unlit, its colour set each frame to the hour outside (`daynight_scene::exit_light`).
    mat_exit: Handle<StandardMaterial>,
}

/// D-562: one piece of the light that fills a way out of a room (a floor slab and an upright pane); the hour sets its colour.
#[derive(Component)]
pub(super) struct ExitLight;
/// vp-room-exit-pane (G21): the upright pane of a way out, which stands at the opening's outer edge. `at` is its centre in the world and `out` the
/// step from the mat to the opening (the way out): the pane is daylight to be seen from inside the room, looking out.
#[derive(Component)]
pub(super) struct ExitPane {
    out: (f32, f32),
}
/// Whether the eye sees the pane of a way out: only from its inside. An eye beyond the pane (outside the room: the camera behind RED as he
/// stands in the doorway) has the pane between it and RED, a bright block over him, so the pane is not drawn then; the floor slab of the
/// same light stays (D-562's daylight on the floor).
pub(super) fn exit_pane_seen(eye: Vec3, at: Vec3, out: (f32, f32)) -> bool {
    (eye.x - at.x) * out.0 + (eye.z - at.z) * out.1 <= 0.
}
/// vp-room-exit-pane: each frame the pane of every way out is hidden while the camera stands beyond it (`exit_pane_seen`).
pub(super) fn exit_pane_view(camera: Query<&GlobalTransform, With<SceneCamera>>, mut panes: Query<(&ExitPane, &GlobalTransform, &mut Visibility)>) {
    let Some(eye) = camera.iter().next().map(|t| t.translation()) else { return };
    for (pane, at, mut v) in panes.iter_mut() {
        let want = if exit_pane_seen(eye, at.translation(), pane.out) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
}
/// The material of every exit light (D-562): unlit and ADDED over what lies behind it, never a solid.
fn exit_material() -> StandardMaterial {
    StandardMaterial { base_color: Color::srgb(1., 0.93, 0.72), unlit: true, alpha_mode: AlphaMode::Add, ..default() }
}
const GRASS: usize = 0;
const PATH: usize = 1;
const BARK: usize = 2;
const LEAF: usize = 3;
const LEAF_LIGHT: usize = 4;
const WALL: usize = 5;
const ROOF: usize = 6;
const DARK: usize = 7;
const GLASS: usize = 8;
const WHITE: usize = 9;
const WATER: usize = 10;
const WOOD: usize = 11;
const SKIN: usize = 12;
const RED: usize = 13;
const BLUE: usize = 14;
const PINK: usize = 15;
const FLOOR: usize = 16;
const GOLD: usize = 17;
const GRASS_LIGHT: usize = 18;
const ROOF_LIGHT: usize = 19;
const STONE: usize = 21;
thread_local! {
    /// World offset of the map whose geometry is being spawned (neighbours sit beside the current map).
    static ORIGIN: std::cell::Cell<Vec3> = const { std::cell::Cell::new(Vec3::ZERO) };
    /// The map whose pieces are being made (`map_tag`), 0 between maps.
    static TAG: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// A border's crossing frame is making the pieces (`spawn_scene`): their scenes are made over the next frames.
    static DEFER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The pieces being made are made ahead of a border (`SceneAhead`): hidden, and held back from `release_pieces`.
    static HIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Adds the time of an expression to a span (milliseconds), and gives the expression's value.
macro_rules! timed {
    ($acc:expr, $e:expr) => {{
        let started = std::time::Instant::now();
        let value = $e;
        $acc += started.elapsed().as_secs_f32() * 1000.;
        value
    }};
}
/// A kit piece waiting for its scene (area-change stutter): the scene spawner makes every entity of a scene in the frame its root
/// is added, so the pieces a border brings into view are spawned without it and `release_pieces` adds the roots a few frames at a
/// time, nearest the player first. Only a border's crossing defers (`DEFER`); a door, a setting or a new game adds them at once.
#[derive(Component)]
pub(super) struct Deferred(Handle<Scene>);
/// How many deferred pieces get their scene in one frame during a crossing (each one is a whole glTF scene).
pub(super) const PIECE_NODES_PER_FRAME: usize = 2000;
/// The most pieces the play test lets one crossing frame show before it calls the frame a stutter (`stutter_smoke`); not the release limit.
pub(super) const PIECES_PER_FRAME: usize = 24;

/// How many of the waiting pieces (nearest first, `nodes[i]` the node count of the i-th one's scene) get their scene in this frame: the
/// first always, then each next one while the nodes so far plus its own stay within `budget`. A scene is 25 to 1000 nodes and the scene
/// spawner costs 4 to 5 microseconds a node, so a count of scenes let one frame take 8000 nodes (38 ms on Route 1's crossing).
pub(super) fn pieces_within_budget(nodes: impl IntoIterator<Item = usize>, budget: usize) -> usize {
    let (mut taken, mut used) = (0usize, 0usize);
    for n in nodes {
        if taken > 0 && used.saturating_add(n) > budget {
            break;
        }
        taken += 1;
        used = used.saturating_add(n);
    }
    taken
}

/// The node count of a scene (a scene not loaded yet counts as one node, so its piece still goes).
fn scene_nodes(scenes: &Assets<Scene>, h: &Handle<Scene>) -> usize {
    scenes.get(h).map_or(1, |s| s.world.iter_entities().count().max(1))
}
/// Spawns a piece of the map being made: with its scene now, or (in a border's crossing) with the scene to be added later.
fn spawn_scene(c: &mut Commands, scene: &Handle<Scene>, rest: impl Bundle) {
    if DEFER.with(|d| d.get()) {
        if HIDE.with(|h| h.get()) {
            c.spawn((Deferred(scene.clone()), AheadPiece, Visibility::Hidden, rest));
        } else {
            c.spawn((Deferred(scene.clone()), rest));
        }
    } else {
        c.spawn((SceneRoot(scene.clone()), rest));
    }
}
/// Gives the deferred pieces their scenes: all at once unless the last rebuild was a border's (`BorderTrees::all_at_once`).
pub(super) fn release_pieces(mut c: Commands, s: Res<Simulation>, trees: Res<BorderTrees>, scenes: Res<Assets<Scene>>, waiting: Query<(Entity, &Deferred, &Transform), Without<AheadPiece>>) {
    let _slow = Slow::new("release_pieces");
    if waiting.is_empty() {
        return;
    }
    let budget = if trees.all_at_once { usize::MAX } else { PIECE_NODES_PER_FRAME };
    let list: Vec<(f32, Entity, Handle<Scene>)> = waiting.iter().map(|(e, d, t)| (t.translation.distance_squared(s.displayed), e, d.0.clone())).collect();
    give_scenes(&mut c, list, &scenes, budget);
}
/// Gives the nearest of the waiting `(distance, entity, scene)` their scene roots, up to `budget` nodes (the first always).
fn give_scenes(c: &mut Commands, mut list: Vec<(f32, Entity, Handle<Scene>)>, scenes: &Assets<Scene>, budget: usize) {
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = pieces_within_budget(list.iter().map(|(_, _, h)| scene_nodes(scenes, h)), budget);
    for (_, e, scene) in list.into_iter().take(count) {
        c.entity(e).remove::<Deferred>().try_insert(SceneRoot(scene));
    }
}
/// PAUSE-LEFT-1221 cut 2: whether a Let's Go scene file of `map` waits for its scene root (`Deferred`, given by `release_pieces` a frame budget at a time,
/// nearest first) instead of getting it in the frame the map comes into view. Only a border's crossing (`crossing`) defers, and never the player's own
/// map: a door, a Fly, a setting or a new game makes every scene at once, and the map he stands on is whole in the frame it is first seen.
pub(super) fn defers_scene(crossing: bool, map: &str, player_map: &str) -> bool {
    crossing && map != player_map
}
/// A Let's Go scene root that waits (`defers_scene`): what the kept-scenes loop of `rebuild` and the scenery checks read (the scene's map and index, its
/// place and a visibility) without the scene itself; `release_pieces` adds the `SceneRoot`.
fn deferred_scene_root(scene: Handle<Scene>, at: Transform, map: &str, index: usize) -> impl Bundle {
    (Deferred(scene), at, Visibility::default(), LetsGoScene(map.to_string(), index), LaterScene)
}
fn origin() -> Vec3 {
    ORIGIN.with(|o| o.get())
}
fn block(c: &mut Commands, a: &Art, p: Vec3, size: Vec3, color: usize) -> Entity {
    c.spawn((
        geo(),
        Mesh3d(a.cube.clone()),
        MeshMaterial3d(a.colors[color].clone()),
        Transform::from_translation(p + origin()).with_scale(size),
    ))
    .id()
}
/// A doormat's weave (BL-3056): a fine twill of warm reds (threads running on the diagonal, each pass a
/// little lighter or darker), 16 pixels, repeated four times per tile.
fn weave() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const N: usize = 16;
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let shade = match (x + y) % 4 {
                0 => 0.86,
                1 | 2 => 1.,
                _ => 0.93,
            } * if y % 8 < 4 { 1. } else { 0.96 };
            let [r, g, b] = [0.72 * shade, 0.22 * shade, 0.19 * shade];
            data.extend([(r * 255.) as u8, (g * 255.) as u8, (b * 255.) as u8, 255]);
        }
    }
    let mut image = Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// A flat rounded rectangle on the floor, `lo` to `hi` (x, z) at height `y`, its texture laid in world
/// space (four repeats per tile), facing up.
fn rounded_plate(lo: Vec2, hi: Vec2, radius: f32, y: f32) -> Mesh {
    const STEPS: usize = 6;
    let r = radius.min((hi.x - lo.x) / 2.).min((hi.y - lo.y) / 2.);
    let mut ring = Vec::new();
    // Corners in turn, each a quarter circle: (+x,+z), (-x,+z), (-x,-z), (+x,-z).
    for (k, (cx, cz)) in [(hi.x - r, hi.y - r), (lo.x + r, hi.y - r), (lo.x + r, lo.y + r), (hi.x - r, lo.y + r)].into_iter().enumerate() {
        for i in 0..=STEPS {
            let t = (k as f32 + i as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2;
            ring.push(Vec2::new(cx + r * t.cos(), cz + r * t.sin()));
        }
    }
    let centre = (lo + hi) / 2.;
    let points: Vec<Vec2> = std::iter::once(centre).chain(ring.iter().copied()).collect();
    let n = ring.len() as u32;
    // Wound so the face looks up (+y).
    let indices: Vec<u32> = (0..n).flat_map(|i| [0, 1 + (i + 1) % n, 1 + i]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points.iter().map(|p| [p.x, y, p.y]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, points.iter().map(|p| [p.x * 4., p.y * 4.]).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(indices))
}

/// The doormats of an indoor map (BL-3056, design BL-2859 V-2a): one across all the cells of each way out,
/// in Let's Go's look (rounded, a red weave inside a lighter border, flat on the floor); an exit's mat
/// reaches the wall. No arrows.
/// The Vermilion Gym's beams, as the map's own tiles show them now (gym_beams.rs): a post at each end of each row and, between them,
/// a glowing bar (kit shapes, no game file): the whole bar while the lock is closed, a short dim flicker of it after the first
/// switch, nothing after the second. The bar is drawn where FireRed blocks the cells, so what stops the player is what he sees.
fn spawn_gym_beams(c: &mut Commands, a: &Art, beams: &firered_native_prototype::gym_beams::Beams) {
    use firered_native_prototype::gym_beams::{Glow, POSTS};
    const HEIGHT: f32 = 0.55;
    let lit = |c: &mut Commands, x: f32, z: f32, length: f32, glow: Glow| {
        let (outer, thick) = match glow {
            Glow::Full => (&a.beam_full, 0.1),
            Glow::Half => (&a.beam_half, 0.07),
            Glow::Off => return,
        };
        // The full bar has a white core; the flicker has none.
        for (material, size) in [(outer, thick), (&a.beam_core, thick * 0.4)].into_iter().take(if glow == Glow::Full { 2 } else { 1 }) {
            c.spawn((
                geo(),
                Mesh3d(a.cube.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(Vec3::new(x, HEIGHT, z) + origin()).with_scale(Vec3::new(length, size, size)),
                NotShadowCaster,
            ));
        }
    };
    for post in &beams.posts {
        let (x, z) = (post.0 as f32, post.1 as f32);
        block(c, a, Vec3::new(x, 0.4, z), Vec3::new(0.24, 0.8, 0.24), DARK);
        block(c, a, Vec3::new(x, 0.86, z), Vec3::new(0.16, 0.12, 0.16), GOLD);
    }
    for (cell, glow) in &beams.bars {
        let (x, z) = (cell.0 as f32, cell.1 as f32);
        // Half the beam: the middle half of the cell, so the bar is a dashed line of lit pieces.
        let length = if *glow == Glow::Half { 0.5 } else { 1.0 };
        lit(c, x, z, length, *glow);
    }
    // The stubs between each post and the first bar cell (the post stands on the cell's middle; the bar starts at its edge).
    for row in beams.posts.iter().map(|p| p.1).collect::<std::collections::BTreeSet<_>>() {
        let glow_at = |x: i32| beams.bars.iter().find(|b| b.0 == firered_native_prototype::Cell(x, row)).map_or(Glow::Off, |b| b.1);
        lit(c, POSTS[0] as f32 + 0.25, row as f32, 0.5, glow_at(POSTS[0] + 1));
        lit(c, POSTS[1] as f32 - 0.25, row as f32, 0.5, glow_at(POSTS[1] - 1));
    }
}
fn spawn_markers(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map) {
    spawn_mats(c, a, meshes, &firered_native_prototype::mats(m));
}
fn spawn_mats(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, mats: &[firered_native_prototype::Mat]) {
    const INSET: f32 = 0.06;
    const BORDER: f32 = 0.1;
    for mat in mats {
        let xs = mat.cells.iter().map(|c| c.0 as f32);
        let zs = mat.cells.iter().map(|c| c.1 as f32);
        let mut lo = Vec2::new(xs.clone().fold(f32::MAX, f32::min), zs.clone().fold(f32::MAX, f32::min)) - Vec2::splat(0.5 - INSET);
        let mut hi = Vec2::new(xs.fold(f32::MIN, f32::max), zs.fold(f32::MIN, f32::max)) + Vec2::splat(0.5 - INSET);
        match mat.out.map(|d| (d.0, d.1)) {
            Some((1, _)) => hi.x += INSET,
            Some((-1, _)) => lo.x -= INSET,
            Some((_, 1)) => hi.y += INSET,
            Some((_, -1)) => lo.y -= INSET,
            _ => {}
        }
        for (material, lo, hi, radius, y) in [
            (&a.mat_border, lo, hi, 0.16, 0.025),
            (&a.mat_weave, lo + Vec2::splat(BORDER), hi - Vec2::splat(BORDER), 0.1, 0.035),
        ] {
            c.spawn((
                geo(),
                Mesh3d(meshes.add(rounded_plate(lo, hi, radius, y))),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(origin()),
                NotShadowCaster,
            ));
        }
    }
}
fn surface(
    c: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    points: [Vec3; 4],
) {
    let normal = (points[1] - points[0])
        .cross(points[2] - points[0])
        .normalize();
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        points.map(|p| p.to_array()).to_vec(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![normal.to_array(); 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0., 1.], [1., 1.], [1., 0.], [0., 0.]],
    )
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    c.spawn((
        geo(),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_translation(origin()),
    ));
}
pub(super) fn setup(
    mut c: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    simulation: Res<Simulation>,
) {
    let from = std::time::Instant::now();
    let mut palette = [
        (111, 190, 93),
        (230, 209, 146),
        (129, 92, 54),
        (51, 138, 83),
        (80, 170, 90),
        (250, 230, 169),
        (213, 74, 66),
        (56, 64, 74),
        (111, 206, 234),
        (255, 246, 215),
        (71, 164, 215),
        (171, 116, 65),
        (249, 195, 139),
        (233, 66, 68),
        (65, 101, 157),
        (243, 133, 179),
        (220, 182, 117),
        (254, 218, 96),
        (123, 199, 99),
        (222, 88, 74),
        (79, 119, 171),
        (123, 123, 131),
    ];
    let asset_base = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let art_path = firered_native_prototype::data_file(&asset_base, "art.json");
    let source: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(art_path).expect("Original palette missing"))
            .expect("Invalid art palette");
    let color = |key: &str, index: usize| {
        let v = &source[key][index];
        (
            v[0].as_u64().unwrap() as u8,
            v[1].as_u64().unwrap() as u8,
            v[2].as_u64().unwrap() as u8,
        )
    };
    for (target, index) in [
        (SKIN, 2),
        (RED, 12),
        (WHITE, 9),
        (BLUE, 5),
        (GOLD, 13),
        (DARK, 6),
    ] {
        palette[target] = color("red_palette", index);
    }
    palette[LEAF] = color("tree_palette", 2);
    palette[LEAF_LIGHT] = color("tree_palette", 1);
    palette[BARK] = color("tree_palette", 5);
    let mut textures = HashMap::new();
    // Only the ground pictures this install holds are asked for: the import makes one for some maps, and a request for the rest is a
    // "Path not found" line each (one run logged 216). A map without one draws the block ground, with no request.
    let held = ground_pictures_held(simulation.world.maps.iter().map(|m| m.id.as_str()), &|id| super::models::asset_root().join(format!("textures/{id}_ground.png")).is_file());
    for name in held
        .into_iter()
        .chain(
            ["roof", "wall", "lab_roof", "lab_wall", "window", "door"]
                .into_iter()
                .map(str::to_string),
        )
    {
        textures.insert(
            name.clone(),
            materials.add(StandardMaterial {
                base_color_texture: Some(server.load(format!("textures/{name}.png"))),
                perceptual_roughness: 1.,
                reflectance: 0.,
                ..default()
            }),
        );
    }
    let mut colors: Vec<Handle<StandardMaterial>> = palette
        .iter()
        .map(|&(r, g, b)| {
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                perceptual_roughness: 1.,
                reflectance: 0.,
                ..default()
            })
        })
        .collect();
    colors[WATER] = water_material(&mut materials, &server);
    // Kit ground textures repeat (the ground drawn from FireRed's layout lays them in world space).
    let repeat = |s: &mut bevy::image::ImageLoaderSettings| {
        s.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::Repeat,
            address_mode_v: bevy::image::ImageAddressMode::Repeat,
            ..bevy::image::ImageSamplerDescriptor::linear()
        })
    };
    let kit_material = |path: &str, materials: &mut Assets<StandardMaterial>| materials.add(StandardMaterial {
        base_color_texture: Some(server.load_with_settings(path.to_owned(), repeat)),
        perceptual_roughness: 1.,
        reflectance: 0.,
        ..default()
    });
    let kit_grass = kit_material("letsgo/kit/grass01_com.png", &mut materials);
    let kit_path = kit_material("letsgo/kit/soil01_com.png", &mut materials);
    let kit_cliff = kit_material("letsgo/kit/cliff01_com.png", &mut materials);
    let kit_stone = kit_material("letsgo/kit/rock01_com.png", &mut materials);
    let scene = |p: &str| server.load(GltfAssetLabel::Scene(0).from_asset(p.to_owned()));
    c.insert_resource(Art {
        cube: meshes.add(Cuboid::new(1., 1., 1.)),
        kit_grass,
        kit_path,
        kit_path_soft: materials.add(StandardMaterial {
            base_color_texture: Some(server.load_with_settings("letsgo/kit/soil01_com.png".to_owned(), repeat)),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.,
            reflectance: 0.,
            depth_bias: 1.,
            ..default()
        }),
        kit_grass_soft: materials.add(StandardMaterial {
            base_color_texture: Some(server.load_with_settings("letsgo/kit/grass01_com.png".to_owned(), repeat)),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.,
            reflectance: 0.,
            depth_bias: 1.,
            ..default()
        }),
        kit_tree: scene("letsgo/kit/tree.glb"),
        kit_trees_more: {
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
            let kit = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit");
            ["tree2", "tree3"].iter().filter(|n| kit.join(format!("{n}.glb")).exists()).map(|n| scene(&format!("letsgo/kit/{n}.glb"))).collect()
        },
        kit_signpost: {
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
            let file = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit/signpost.glb");
            file.exists().then(|| scene("letsgo/kit/signpost.glb"))
        },
        kit_fence: {
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
            let manifest = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit/kit.json");
            std::fs::read_to_string(manifest)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v["fence"]["size"][0].as_f64())
                .map(|len| (scene("letsgo/kit/fence.glb"), len as f32))
        },
        kit_ladder: {
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
            let root = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into());
            let size = std::fs::read_to_string(root.join("letsgo/kit/kit.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| Some(Vec3::new(v["ladder"]["size"][0].as_f64()? as f32, v["ladder"]["size"][1].as_f64()? as f32, v["ladder"]["size"][2].as_f64()? as f32)))
                .unwrap_or(Vec3::new(0.83, 1.47, 0.51));
            root.join("letsgo/kit/ladder.glb").exists().then(|| (scene("letsgo/kit/ladder.glb"), size))
        },
        kit_cave_mouth: {
            let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
            let manifest = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit/kit.json");
            std::fs::read_to_string(manifest)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| Some(Vec3::new(v["cave_mouth"]["size"][0].as_f64()? as f32, v["cave_mouth"]["size"][1].as_f64()? as f32, v["cave_mouth"]["size"][2].as_f64()? as f32)))
                .map(|size| (scene("letsgo/kit/cave_mouth.glb"), size))
        },
        kit_grass_piece: scene("letsgo/kit/grass.glb"),
        kit_bush: scene("letsgo/kit/tree3.glb"),
        // 0.17.1: a ledge's lip is Let's Go's own: the ground's grass turned over the rock's edge (the pale cream rim was the game's).
        kit_lip: materials.add(StandardMaterial {
            base_color_texture: Some(server.load_with_settings("letsgo/kit/grass01_com.png".to_owned(), repeat)),
            double_sided: true,
            cull_mode: None,
            perceptual_roughness: 1.,
            reflectance: 0.,
            ..default()
        }),
        kit_flower: scene("letsgo/kit/flower.glb"),
        kit_cliff,
        kit_stone,
        colors,
        textures,
        mat_weave: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(weave())),
            perceptual_roughness: 1.,
            reflectance: 0.,
            ..default()
        }),
        // The exit light is LIGHT, not a solid: added over what is behind it, so the opening glows and stays see-through (daynight_scene::exit_light tints it).
        mat_exit: materials.add(exit_material()),
        mat_mark: materials.add(StandardMaterial { base_color: Color::srgb(0.92, 0.16, 0.14), unlit: true, ..default() }),
        mat_mark_edge: materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, cull_mode: Some(bevy::render::render_resource::Face::Front), ..default() }),
        beam_full: materials.add(StandardMaterial { base_color: Color::srgb(1., 0.86, 0.2), unlit: true, ..default() }),
        beam_core: materials.add(StandardMaterial { base_color: Color::srgb(1., 0.98, 0.85), unlit: true, ..default() }),
        beam_half: materials.add(StandardMaterial { base_color: Color::srgb(0.85, 0.5, 0.12), unlit: true, ..default() }),
        mat_border: materials.add(StandardMaterial { base_color: Color::srgb(0.96, 0.84, 0.70), perceptual_roughness: 1., reflectance: 0., ..default() }),
        thing_map: materials.add(StandardMaterial { base_color: Color::srgb(0.77, 0.84, 0.63), perceptual_roughness: 1., reflectance: 0., ..default() }),
    });
    c.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 350.,
        ..default()
    });
    c.spawn((
        SceneSun,
        DirectionalLight {
            illuminance: 3400.,
            color: Color::srgb(1., 0.97, 0.9),
            shadows_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 9.,
            maximum_distance: 70.,
            ..default()
        }
        .build(),
        Transform::from_xyz(-10., 24., 10.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // The scene renders at 1080p or more and follows the window's size (display::apply).
    // UI renders at window resolution so instructions stay readable.
    let image = images.add(super::display::new_scene_image());
    c.insert_resource(super::display::SceneTarget(image.clone()));
    let depth = images.add(super::scene_depth::new_depth_picture(super::display::MIN_HEIGHT * 16 / 9, super::display::MIN_HEIGHT));
    c.insert_resource(super::scene_depth::SceneDepth(depth));
    c.spawn((
        SceneCamera,
        super::scene_depth::lender(),
        Camera {
            target: RenderTarget::Image(image.clone().into()),
            order: -1,
            ..default()
        },
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 19.,
            },
            ..OrthographicProjection::default_3d()
        }),
        Msaa::Off,
        Tonemapping::None,
        bevy::render::view::Hdr,
        Transform::default(),
    ));
    // Order 1: the feedback's composing camera (feedback.rs) stands between the scene's (-1) and this one.
    c.spawn((Camera2d, Camera { order: 1, ..default() }, IsDefaultUiCamera));
    c.spawn((
        ImageNode::new(image),
        GlobalZIndex(-100),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
    ));
    // Game speed above 1x: a small badge in the top-right corner (D-24).
    c.spawn((
        SpeedBadge,
        GlobalZIndex(101),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            top: px(14),
            right: px(16),
            padding: UiRect::axes(px(12), px(4)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.12, 0.19, 0.23, 0.9)),
        BorderRadius::all(px(6)),
    ))
    .with_children(|badge| {
        badge.spawn((
            SpeedBadgeText,
            Text::new(""),
            TextFont {
                font_size: 24.,
                ..default()
            },
            TextColor(Color::srgb_u8(255, 247, 215)),
        ));
    });
    c.spawn((
        super::TextPanel,
        GlobalZIndex(100),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(super::ui_tokens::TEXT_BOX_BOTTOM),
            // The same box as FireRed's other dialogue boxes (Y-16, Y-17): cut to its type (two lines high, the
            // widest line wide) and centred at the bottom (BL-3214).
            left: percent(50),
            margin: UiRect::left(px(-super::ui_tokens::TEXT_BOX_W / 2.)),
            width: px(super::ui_tokens::TEXT_BOX_W),
            min_height: px(super::ui_tokens::TEXT_BOX_H),
            padding: UiRect::all(px(super::ui_tokens::PANEL_PAD)),
            ..default()
        },
        BackgroundColor(super::ui_tokens::TEXT_BOX_FILL),
        BorderRadius::all(px(super::ui_tokens::TEXT_BOX_RADIUS)),
    ))
    .with_children(|panel| {
        // Who is speaking, as a chip on the box's top edge (D-102 follow-up); hidden when nobody is.
        panel
            .spawn((
                SpeakerChip,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-super::ui_tokens::SPEAKER_H / 2.),
                    left: px(super::ui_tokens::SPEAKER_LEFT),
                    height: px(super::ui_tokens::SPEAKER_H),
                    padding: UiRect::horizontal(px(super::ui_tokens::TAB_PAD)),
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(super::ui_tokens::FLAME),
                BorderRadius::all(px(super::ui_tokens::SPEAKER_H / 2.)),
            ))
            .with_child((SpeakerText, Text::new(""), TextFont { font_size: 17., ..default() }, TextColor(super::ui_tokens::ON_ACCENT)));
        // A braille sign's window (braille_window.rs): FireRed's braille font drawn from its picture, and the text cursor after it.
        // The cursor is the window's child: its place is measured from the text's own origin (braille::cursor_in_window).
        // BRAILLE READING's words sit under the dots, in small letters (the window's child too).
        panel.spawn((super::braille_window::BrailleWindow, ImageNode::default(), Node { display: Display::None, ..default() })).with_children(|w| {
            w.spawn((
                super::braille_window::BrailleCursor,
                ImageNode::default(),
                Node { position_type: PositionType::Absolute, width: px(16. * super::braille_window::SCALE), height: px(16. * super::braille_window::SCALE), display: Display::None, ..default() },
            ));
            w.spawn((
                super::braille_window::BrailleReading,
                Text::new(""),
                TextFont { font_size: 13., ..default() },
                TextColor(super::ui_tokens::INK_SOFT),
                Node { position_type: PositionType::Absolute, top: Val::Percent(100.), left: px(0.), display: Display::None, ..default() },
            ));
        });
        panel
            .spawn((
                Hud,
                Text::new(""),
                TextFont {
                    font_size: 19.,
                    ..default()
                },
                TextColor(HUD_TEXT),
            ))
            .with_children(|text| {
                // Six team slots and the PC line (team_screen), empty otherwise.
                for i in 0..7 {
                    text.spawn((HudLine(i), TextSpan::new(""), TextFont { font_size: 19., ..default() }, TextColor(HUD_TEXT)));
                }
            });
    });
    super::title_gate::span("presentation", from);
}
fn tree(c: &mut Commands, a: &Art, x: f32, z: f32) {
    block(
        c,
        a,
        Vec3::new(x, 0.65, z),
        Vec3::new(0.35, 1.3, 0.35),
        BARK,
    );
    for (height, width, color) in [(1.05, 1.6, LEAF), (1.65, 1.3, LEAF_LIGHT), (2.2, 0.8, LEAF)] {
        block(
            c,
            a,
            Vec3::new(x, height, z),
            Vec3::new(width, 0.75, width),
            color,
        );
    }
}
fn window(c: &mut Commands, a: &Art, x: f32, y: f32, z: f32, side: bool) {
    let frame = if side {
        Vec3::new(0.10, 0.9, 1.05)
    } else {
        Vec3::new(1.05, 0.9, 0.10)
    };
    let pane = if side {
        Vec3::new(0.12, 0.68, 0.82)
    } else {
        Vec3::new(0.82, 0.68, 0.12)
    };
    block(c, a, Vec3::new(x, y, z), frame, WHITE);
    block(c, a, Vec3::new(x, y, z), pane, GLASS);
    block(
        c,
        a,
        Vec3::new(x, y, z),
        if side {
            Vec3::new(0.14, 0.08, 0.82)
        } else {
            Vec3::new(0.82, 0.08, 0.14)
        },
        WHITE,
    );
    block(
        c,
        a,
        Vec3::new(x, y, z),
        if side {
            Vec3::new(0.14, 0.68, 0.08)
        } else {
            Vec3::new(0.08, 0.68, 0.14)
        },
        WHITE,
    );
}
fn building(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, p: &Prop, textured: bool) {
    let w = p.size.0 as f32;
    let d = p.size.1 as f32;
    let x = p.at.0 as f32 + (w - 1.) / 2.;
    let z = p.at.1 as f32 + (d - 1.) / 2.;
    let front = z + d / 2.;
    let door_x = p.door.map(|d| d.0 as f32).unwrap_or(x);
    let back = z - d / 2.;
    block(
        c,
        a,
        Vec3::new(x, 0.15, z),
        Vec3::new(w + 0.1, 0.3, d + 0.1),
        BARK,
    );
    block(c, a, Vec3::new(x, 1.25, z), Vec3::new(w, 2.2, d), WALL);
    // Adjacent closed roof bands avoid thin overlapping trim that flickers when orbiting.
    let band_depth = (d + 0.6) / 6.;
    let roof = meshes.add(Extrusion::new(
        Triangle2d::new(
            Vec2::new(-(w + 0.5) / 2., 0.),
            Vec2::new((w + 0.5) / 2., 0.),
            Vec2::new(0., 1.3),
        ),
        band_depth,
    ));
    for band in 0..6 {
        let color = if p.kind == "lab" {
            STONE
        } else {
            if band % 2 == 0 { ROOF } else { ROOF_LIGHT }
        };
        c.spawn((
            geo(),
            Mesh3d(roof.clone()),
            NotShadowReceiver,
            MeshMaterial3d(a.colors[color].clone()),
            Transform::from_xyz(
                x,
                2.35,
                z - (d + 0.6) / 2. + band_depth * (band as f32 + 0.5),
            )
            .with_translation(origin() + Vec3::new(x, 2.35, z - (d + 0.6) / 2. + band_depth * (band as f32 + 0.5))),
        ));
    }
    block(
        c,
        a,
        Vec3::new(x, 2.36, z),
        Vec3::new(w + 0.5, 0.14, d + 0.6),
        WHITE,
    );
    block(
        c,
        a,
        Vec3::new(door_x, 0.8, front + 0.04),
        Vec3::new(0.9, 1.6, 0.16),
        DARK,
    );
    block(
        c,
        a,
        Vec3::new(door_x, 0.76, front + 0.13),
        Vec3::new(0.65, 1.48, 0.08),
        WOOD,
    );
    block(
        c,
        a,
        Vec3::new(door_x + 0.21, 0.75, front + 0.19),
        Vec3::splat(0.1),
        GOLD,
    );
    for wx in [x - w * 0.30, x + w * 0.30] {
        window(c, a, wx, 1.45, front + 0.06, false);
        window(c, a, wx, 1.45, back - 0.06, false);
    }
    for sx in [x - w / 2. - 0.06, x + w / 2. + 0.06] {
        window(c, a, sx, 1.45, z, true);
    }
    block(
        c,
        a,
        Vec3::new(door_x, 0.08, front + 0.55),
        Vec3::new(1.3, 0.16, 0.95),
        PATH,
    );
    if textured {
        let wall = a.textures[if p.kind == "lab" { "lab_wall" } else { "wall" }].clone();
        let left = x - w / 2. - 0.006;
        let right = x + w / 2. + 0.006;
        let near = front + 0.006;
        let far = back - 0.006;
        surface(
            c,
            meshes,
            wall.clone(),
            [
                Vec3::new(left, 0.3, near),
                Vec3::new(right, 0.3, near),
                Vec3::new(right, 2.32, near),
                Vec3::new(left, 2.32, near),
            ],
        );
        surface(
            c,
            meshes,
            wall.clone(),
            [
                Vec3::new(right, 0.3, far),
                Vec3::new(left, 0.3, far),
                Vec3::new(left, 2.32, far),
                Vec3::new(right, 2.32, far),
            ],
        );
        surface(
            c,
            meshes,
            wall.clone(),
            [
                Vec3::new(left, 0.3, far),
                Vec3::new(left, 0.3, near),
                Vec3::new(left, 2.32, near),
                Vec3::new(left, 2.32, far),
            ],
        );
        surface(
            c,
            meshes,
            wall,
            [
                Vec3::new(right, 0.3, near),
                Vec3::new(right, 0.3, far),
                Vec3::new(right, 2.32, far),
                Vec3::new(right, 2.32, near),
            ],
        );
        let roof = a.textures[if p.kind == "lab" { "lab_roof" } else { "roof" }].clone();
        let edge = (w + 0.5) / 2.;
        let f = z + (d + 0.6) / 2. + 0.005;
        let b = z - (d + 0.6) / 2. - 0.005;
        surface(
            c,
            meshes,
            roof.clone(),
            [
                Vec3::new(x - edge, 2.365, f),
                Vec3::new(x, 3.665, f),
                Vec3::new(x, 3.665, b),
                Vec3::new(x - edge, 2.365, b),
            ],
        );
        surface(
            c,
            meshes,
            roof,
            [
                Vec3::new(x, 3.665, f),
                Vec3::new(x + edge, 2.365, f),
                Vec3::new(x + edge, 2.365, b),
                Vec3::new(x, 3.665, b),
            ],
        );
        let win = a.textures["window"].clone();
        for wx in [x - w * 0.3, x + w * 0.3] {
            surface(
                c,
                meshes,
                win.clone(),
                [
                    Vec3::new(wx - 0.41, 1.11, front + 0.14),
                    Vec3::new(wx + 0.41, 1.11, front + 0.14),
                    Vec3::new(wx + 0.41, 1.79, front + 0.14),
                    Vec3::new(wx - 0.41, 1.79, front + 0.14),
                ],
            );
            surface(
                c,
                meshes,
                win.clone(),
                [
                    Vec3::new(wx + 0.41, 1.11, back - 0.14),
                    Vec3::new(wx - 0.41, 1.11, back - 0.14),
                    Vec3::new(wx - 0.41, 1.79, back - 0.14),
                    Vec3::new(wx + 0.41, 1.79, back - 0.14),
                ],
            );
        }
        surface(
            c,
            meshes,
            a.textures["door"].clone(),
            [
                Vec3::new(door_x - 0.325, 0.02, front + 0.18),
                Vec3::new(door_x + 0.325, 0.02, front + 0.18),
                Vec3::new(door_x + 0.325, 1.5, front + 0.18),
                Vec3::new(door_x - 0.325, 1.5, front + 0.18),
            ],
        );
    }
    // Door cell is in front of the solid footprint, keeping geometry and collision aligned.
    if p.kind == "house" && p.at.0 == 4 {
        block(
            c,
            a,
            Vec3::new(x, 0.012, front + 0.52),
            Vec3::new(0.8, 0.025, 0.65),
            RED,
        );
    }
}
fn furniture(c: &mut Commands, a: &Art, p: &Prop) {
    let x = p.at.0 as f32 + (p.size.0 - 1) as f32 / 2.;
    let z = p.at.1 as f32 + (p.size.1 - 1) as f32 / 2.;
    let w = p.size.0 as f32;
    let d = p.size.1 as f32;
    match p.kind.as_str() {
        "table" => {
            block(
                c,
                a,
                Vec3::new(x, 0.95, z),
                Vec3::new(w - 0.15, 0.18, d - 0.15),
                WOOD,
            );
            for sx in [-1., 1.] {
                for sz in [-1., 1.] {
                    block(
                        c,
                        a,
                        Vec3::new(x + sx * (w / 2. - 0.3), 0.45, z + sz * (d / 2. - 0.3)),
                        Vec3::new(0.2, 0.9, 0.2),
                        BARK,
                    );
                }
            }
            block(
                c,
                a,
                Vec3::new(x, 1.08, z),
                Vec3::new(0.5, 0.12, 0.7),
                WHITE,
            );
        }
        "sofa" => {
            block(
                c,
                a,
                Vec3::new(x, 0.35, z),
                Vec3::new(w - 0.15, 0.7, d - 0.15),
                BLUE,
            );
            block(
                c,
                a,
                Vec3::new(x - w / 2. + 0.2, 0.85, z),
                Vec3::new(0.3, 1., d),
                BLUE,
            );
            for end in [-1., 1.] {
                block(
                    c,
                    a,
                    Vec3::new(x, 0.75, z + end * (d / 2. - 0.15)),
                    Vec3::new(w, 0.55, 0.3),
                    GLASS,
                );
            }
        }
        "bed" => {
            block(
                c,
                a,
                Vec3::new(x, 0.25, z),
                Vec3::new(w - 0.1, 0.5, d - 0.1),
                WOOD,
            );
            block(
                c,
                a,
                Vec3::new(x, 0.58, z),
                Vec3::new(w - 0.2, 0.22, d - 0.2),
                PINK,
            );
            block(
                c,
                a,
                Vec3::new(x, 0.75, z - d / 2. + 0.5),
                Vec3::new(w - 0.4, 0.18, 0.6),
                WHITE,
            );
            block(
                c,
                a,
                Vec3::new(x, 0.8, z - d / 2. + 0.12),
                Vec3::new(w, 1.3, 0.22),
                WOOD,
            );
        }
        "plant" => {
            block(c, a, Vec3::new(x, 0.25, z), Vec3::new(0.6, 0.5, 0.6), ROOF);
            block(c, a, Vec3::new(x, 0.7, z), Vec3::new(0.2, 0.8, 0.2), BARK);
            block(c, a, Vec3::new(x, 1.1, z), Vec3::new(0.9, 0.8, 0.9), LEAF);
        }
        _ => {}
    }
}
/// BL-3184 (people-models.json, one table): a thing or a Pokemon FireRed places, drawn as what it is and never as a person. What is
/// drawn is `people_models::plan`'s decision, carried out here: its model where the player has it, a flat slab (the TOWN MAP: a plain
/// slab the game draws, not a picture of a map), or a small neutral post. A Pokemon also gets the post, shown while the POKEMON
/// models setting is off. `rest` is how high it lies above the ground: the top of the furniture on its cell. `at` stands on the ground.
/// `doll`: the object is a doll (D-1122, Npc::is_doll): a Pokemon's model drawn at a doll's size, resting on its furniture as a ball does.
/// `shift`: from the object's own cell to the cell it is drawn on (a doll in the wall row is drawn on the piece below it, D-1122).
fn thing(c: &mut Commands, a: &Art, catalog: &models::Catalog, graphics: &str, id: u16, cell: Cell, at: Vec3, rest: f32, built: Option<&firered_native_prototype::rooms::Plan>, doll: bool, seat: Option<f32>, shift: Vec2, indoor: bool) {
    use firered_native_prototype::people_models::{Plan, plan, table};
    let t = table();
    let room_has = matches!((t.room_has(graphics), built), (Some(kind), Some(p)) if firered_native_prototype::rooms::has_beside(p, kind, cell));
    let drawn = plan(graphics, room_has, |key| catalog.has(key));
    let mut pokemon = false;
    let mut model = None;
    if let Plan::Model { key, pokemon: is_pokemon } = drawn {
        let size = if doll && is_pokemon { firered_native_prototype::people_models::doll_scale(t.foot_of_key(key), catalog.height(key)) } else if let (true, Some(width)) = (is_pokemon, seat) { firered_native_prototype::people_models::seat_scale(t.foot_of_key(key), width) } else { firered_native_prototype::people_models::resting_scale(graphics, indoor, rest) };
        let entity = models::spawn_sized(c, catalog, key, models::Role::Npc(id), at + Vec3::Y * (firered_native_prototype::rooms::thing_lift(rest) + rest), size);
        c.entity(entity).try_insert((Geometry, models::Thing { rest, pokemon: is_pokemon, size, shift }));
        if !is_pokemon {
            return;
        }
        (pokemon, model) = (true, Some(entity));
    }
    if matches!(drawn, Plan::Nothing) {
        return;
    }
    // A slab or a post (and a Pokemon's, for when its models are off): they stand on the ground, rest on their furniture, and follow
    // their object as a person's parts do (NpcPart sets the height from its offset, so the ground is in it).
    let (offset, size, flat) = match drawn {
        Plan::Flat(_) => (Vec3::new(shift.x, at.y + rest + 0.03, shift.y), Vec3::new(0.55, 0.03, 0.42), true),
        _ => (Vec3::new(shift.x, at.y + rest + 0.25, shift.y), Vec3::new(0.12, 0.5, 0.12), false),
    };
    let base = Vec3::new(at.x - shift.x, 0., at.z - shift.y);
    let part = if flat {
        c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(a.thing_map.clone()), Transform::from_translation(base + offset + origin()).with_scale(size))).id()
    } else {
        block(c, a, base + offset, size, STONE)
    };
    c.entity(part).try_insert(NpcPart { id, offset, emote: false, kind: 0, tilt: 0., marker: false, model, pokemon });
}
fn character(c: &mut Commands, a: &Art, pos: Vec3, player: bool, npc: u16, model: Option<Entity>) {
    let parts = [
        (
            Vec3::new(-0.17, 0.16, 0.),
            Vec3::new(0.23, 0.3, 0.3),
            if player { BLUE } else { DARK },
        ),
        (
            Vec3::new(0.17, 0.16, 0.),
            Vec3::new(0.23, 0.3, 0.3),
            if player { BLUE } else { DARK },
        ),
        (
            Vec3::new(0., 0.50, 0.),
            Vec3::new(0.52, 0.42, 0.32),
            if player { RED } else { PINK },
        ),
        (Vec3::new(-0.35, 0.49, 0.), Vec3::new(0.16, 0.35, 0.2), SKIN),
        (Vec3::new(0.35, 0.49, 0.), Vec3::new(0.16, 0.35, 0.2), SKIN),
        (Vec3::new(0., 0.9, 0.), Vec3::new(0.49, 0.4, 0.4), SKIN),
        (
            Vec3::new(0., 1.12, -0.02),
            Vec3::new(0.56, 0.14, 0.46),
            if player { RED } else { BARK },
        ),
        (
            Vec3::new(0., 1.08, 0.23),
            Vec3::new(0.56, 0.07, 0.18),
            if player { WHITE } else { BARK },
        ),
        (
            Vec3::new(-0.11, 0.91, 0.207),
            Vec3::new(0.065, 0.07, 0.025),
            DARK,
        ),
        (
            Vec3::new(0.11, 0.91, 0.207),
            Vec3::new(0.065, 0.07, 0.025),
            DARK,
        ),
        (
            Vec3::new(0., 0.57, -0.23),
            Vec3::new(0.34, 0.35, 0.16),
            GOLD,
        ),
    ];
    for (offset, size, color) in parts {
        let id = block(c, a, pos + offset, size, color);
        if player {
            c.entity(id).try_insert(PlayerPart(offset));
        } else {
            c.entity(id).try_insert(NpcPart {
                id: npc,
                offset,
                emote: false,
                kind: 0,
                tilt: 0.,
                marker: false,
                model,
                pokemon: false,
            });
        }
    }
    let shadow = block(
        c,
        a,
        pos + Vec3::new(0., 0.008, 0.),
        Vec3::new(0.65, 0.015, 0.48),
        BARK,
    );
    c.entity(shadow).try_insert(NotShadowCaster);
    if player {
        c.entity(shadow)
            .try_insert(PlayerPart(Vec3::new(0., 0.008, 0.)));
        // The same marks the people have, over the player (shown while Actors::player_emote runs and is of the part's kind): the "!" of a
        // script's movement, the slot machines' smiley.
        for (kind, marks) in [(firered_native_prototype::actors::EMOTE_EXCLAMATION, &EMOTE_BANG[..]), (firered_native_prototype::actors::EMOTE_SMILEY, &EMOTE_SMILE[..])] {
            emote_marks(c, a, pos, marks, |c, e, offset, tilt| {
                c.entity(e).try_insert((PlayerPart(offset), PlayerEmote(kind, tilt), Visibility::Hidden));
            });
        }
    } else {
        c.entity(shadow).try_insert(NpcPart {
            id: npc,
            offset: Vec3::new(0., 0.008, 0.),
            emote: false,
            kind: 0,
            tilt: 0.,
            marker: false,
            model, // the imported model casts a real shadow; hide the block plate with it
            pokemon: false,
        });
        // The three marks a person shows: "!" (a script, a trainer who saw the player, the VS SEEKER's "not fought yet"), and the
        // VS SEEKER's "!!" and "X" (vs_seeker.c 572-586). Each is its own parts, shown while the person's mark is its kind.
        for (kind, marks) in [(firered_native_prototype::actors::EMOTE_EXCLAMATION, &EMOTE_BANG[..]), (firered_native_prototype::actors::EMOTE_DOUBLE_EXCLAMATION, &EMOTE_BANGS[..]), (firered_native_prototype::actors::EMOTE_X, &EMOTE_CROSS[..]), (firered_native_prototype::actors::EMOTE_SMILEY, &EMOTE_SMILE[..])] {
            emote_marks(c, a, pos, marks, |c, e, offset, tilt| {
                c.entity(e).try_insert((
                    NpcPart {
                        id: npc,
                        offset,
                        emote: true,
                        kind,
                        tilt,
                        marker: false,
                        model: None,
                        pokemon: false,
                    },
                    Visibility::Hidden,
                ));
            });
        }
        // MT-6: the Master Trainers (local ids from 300) carry a speech bubble.
        if npc >= MASTER_LOCAL_ID {
            for (material, grow) in [(&a.mat_mark, 0.), (&a.mat_mark_edge, 0.07)] {
                let part = c
                    .spawn((
                        geo(),
                        Mesh3d(a.cube.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(pos + MARKER_AT + origin()).with_scale(MARKER_SIZE + Vec3::splat(grow)),
                        NotShadowCaster,
                        NotShadowReceiver,
                        NpcPart { id: npc, offset: MARKER_AT, emote: false, kind: 0, tilt: 0., marker: true, model: None, pokemon: false },
                        Visibility::Hidden,
                    ))
                    .id();
                let _ = part;
            }
        }
    }
}
/// The parts of the "!" over a head (BL-3219), one rule for the player and for people: each of the bar and the
/// dot is a red unlit block inside a white unlit outline (a block 0.035 larger on every side, its front faces
/// culled so only its inside shows around the red one). Neither takes a shadow. `tag` gives each part its markers.
fn emote_marks(c: &mut Commands, a: &Art, pos: Vec3, marks: &[(Vec3, Vec3, f32)], mut tag: impl FnMut(&mut Commands, Entity, Vec3, f32)) {
    const EDGE: f32 = 0.035;
    for &(offset, size, tilt) in marks {
        for (material, grow) in [(&a.mat_mark, 0.), (&a.mat_mark_edge, 2. * EDGE)] {
            let part = c
                .spawn((
                    geo(),
                    Mesh3d(a.cube.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(pos + offset + origin()).with_scale(size + Vec3::splat(grow)),
                    NotShadowCaster,
                    NotShadowReceiver,
                ))
                .id();
            tag(c, part, offset, tilt);
        }
    }
}
/// MT-6: the first local id of the Master Trainers (own-scenes.json: 300 and the kind), the bubble over their heads and how far it is seen.
const MASTER_LOCAL_ID: u16 = 300;
const MARKER_AT: Vec3 = Vec3::new(0., 1.95, 0.);
/// ICON HOOK (MT-6): the kind-icon picture goes on the bubble's front face when the icon import lands. The kind is the local id minus
/// MASTER_LOCAL_ID (`marker_kind`); until then the bubble is plain.
#[allow(dead_code)]
fn marker_kind(local_id: u16) -> Option<u16> {
    local_id.checked_sub(MASTER_LOCAL_ID).filter(|k| *k > 0)
}
const MARKER_SIZE: Vec3 = Vec3::new(0.34, 0.28, 0.08);
const MARKER_RANGE: f32 = 10.;
/// The "!" over a head: its bar and its dot (offset from the feet, size).
const EMOTE_BANG: [(Vec3, Vec3, f32); 2] = [(Vec3::new(0., 1.7, 0.), Vec3::new(0.1, 0.3, 0.1), 0.), (Vec3::new(0., 1.46, 0.), Vec3::splat(0.1), 0.)];
/// The "!!" over a head (MOVEMENT_ACTION_EMOTE_DOUBLE_EXCL_MARK): two of the "!" side by side, turned to the camera.
const EMOTE_BANGS: [(Vec3, Vec3, f32); 4] = [
    (Vec3::new(-0.16, 1.7, 0.), Vec3::new(0.1, 0.3, 0.1), 0.),
    (Vec3::new(-0.16, 1.46, 0.), Vec3::splat(0.1), 0.),
    (Vec3::new(0.16, 1.7, 0.), Vec3::new(0.1, 0.3, 0.1), 0.),
    (Vec3::new(0.16, 1.46, 0.), Vec3::splat(0.1), 0.),
];
/// The "X" over a head (MOVEMENT_ACTION_EMOTE_X): two bars crossing at 45 degrees, turned to the camera.
const EMOTE_CROSS: [(Vec3, Vec3, f32); 2] = [
    (Vec3::new(0., 1.62, 0.), Vec3::new(0.1, 0.46, 0.1), std::f32::consts::FRAC_PI_4),
    (Vec3::new(0., 1.62, 0.), Vec3::new(0.1, 0.46, 0.1), -std::f32::consts::FRAC_PI_4),
];
/// The smiley over a head (FLDEFF_SMILEY_FACE_ICON): two eyes and a smile of five blocks that turns up at its ends, turned to the camera.
const EMOTE_SMILE: [(Vec3, Vec3, f32); 7] = [
    (Vec3::new(-0.13, 1.74, 0.), Vec3::splat(0.1), 0.),
    (Vec3::new(0.13, 1.74, 0.), Vec3::splat(0.1), 0.),
    (Vec3::new(0., 1.46, 0.), Vec3::new(0.2, 0.08, 0.1), 0.),
    (Vec3::new(-0.2, 1.52, 0.), Vec3::new(0.14, 0.08, 0.1), -0.6),
    (Vec3::new(0.2, 1.52, 0.), Vec3::new(0.14, 0.08, 0.1), 0.6),
    (Vec3::new(-0.3, 1.6, 0.), Vec3::splat(0.08), 0.),
    (Vec3::new(0.3, 1.6, 0.), Vec3::splat(0.08), 0.),
];
/// Whether a point is inside the third-person camera's picture (its 60-degree view at the window's 16:9).
pub(super) fn in_picture(camera: &Transform, point: Vec3) -> bool {
    let local = camera.compute_affine().inverse().transform_point3(point);
    if local.z >= -0.1 {
        return false;
    }
    let (d, tan_v) = (-local.z, 30_f32.to_radians().tan());
    (local.y / d).abs() < tan_v && (local.x / d).abs() < tan_v * 16. / 9.
}
/// What the fill cells of `kind` are drawn with (spawn_fill): the kind's piece (its own, or that of the kind it is drawn with: a desk under a
/// PC) and its size, and its counter's straight bar and its size. A counter the game leaves out (RC-19) has only its bar
/// (`RoomLook::left_out_bars`, the gatehouse counters: the Route 12 gate's showed blocks). None: blocks of the wall's picture.
type FillArt = (Option<(Handle<Scene>, Vec3)>, Option<(Handle<Scene>, Vec3)>);
fn fill_art(look: &models::RoomLook, kind: &str) -> Option<FillArt> {
    let art = look.pieces.get(kind);
    let scene = art.and_then(|p| p.scene.clone()).or_else(|| look.pieces.values().find(|p| p.joins.as_deref() == Some(kind)).and_then(|p| p.scene.clone()));
    match (art, scene) {
        (Some(art), Some(scene)) => {
            let art = look.pieces.get(kind).filter(|p| p.scene.is_some()).unwrap_or_else(|| look.pieces.values().find(|p| p.joins.as_deref() == Some(kind) && p.scene.is_some()).unwrap_or(art));
            Some((Some((scene, art.size)), art.run.clone()))
        }
        _ => look.left_out_bars.get(kind).map(|bar| (None, Some(bar.clone()))),
    }
}
/// store-counters (1F): the side a run of fill cells turns its counter to. A straight bar is made lying along its own x with both ends open (a slab cut from the counter's middle:
/// room_cover.straight_run); stretched along a run it must lie LENGTHWISE, its x along the run, or its open ends are the run's long sides and the run shows its top and its two
/// end caps and no front (Celadon's Department Store 1F: a bar near a square, 0.8 by 0.8, so the fit cost was the same for a turn either way and the room's side decided). A bar
/// is therefore turned by the run's own axis (south or north for a run along x, east or west for one along z); a whole piece keeps the fit by cost. `toward`: how far a side
/// faces the room's middle (the one that does is chosen on a tie).
fn fill_run_side(w: f32, d: f32, fit: Vec3, bar: bool, toward: &dyn Fn(firered_native_prototype::rooms::Side) -> f32) -> firered_native_prototype::rooms::Side {
    use firered_native_prototype::rooms::Side;
    let cost = |s: Side| {
        let (ww, dd) = if matches!(s, Side::South | Side::North) { (w, d) } else { (d, w) };
        (ww / fit.x.max(0.01)).ln().abs() + (dd / fit.z.max(0.01)).ln().abs()
    };
    let mut sides = [Side::South, Side::East, Side::North, Side::West];
    sides.sort_by(|p, q| {
        let lengthwise = |s: Side| !bar || (matches!(s, Side::South | Side::North) == (w >= d));
        lengthwise(*q).cmp(&lengthwise(*p)).then((cost(*p) - 0.01 * toward(*p).signum()).total_cmp(&(cost(*q) - 0.01 * toward(*q).signum())))
    });
    sides[0]
}
/// Family R: what a fill lays on a run of `ww` by `dd` (in the piece's own turn) with a piece of `size`: each copy's place from the run's middle and its scale.
/// One bound, the import's (run_fit.py): every side of every copy is inside FILL_SCALE (0.5 to 1.5), so a run longer than the piece allows takes more copies
/// side by side. A kind's straight bar (cut from the piece's middle to be laid along a run: room_cover.straight_run) runs the length of its run, its depth
/// inside the bound. None: the piece is over twice the run and is not drawn (the cells take the made block). Height kept.
pub(crate) const FILL_SCALE: (f32, f32) = (0.5, 1.5);
pub(crate) fn fill_copies(ww: f32, dd: f32, size: Vec3, bar: bool) -> Option<Vec<(Vec2, Vec3)>> {
    let along = |run: f32, own: f32| {
        let own = own.max(0.01);
        let n = (run / (own * FILL_SCALE.1) - 1e-4).ceil().max(1.);
        let scale = run / n / own;
        (scale >= FILL_SCALE.0 - 1e-4).then_some((n as usize, run / n, scale))
    };
    let (nx, wx, sx) = if bar { (1, ww, ww / size.x.max(0.01)) } else { along(ww, size.x)? };
    let (nz, wz, sz) = along(dd, size.z)?;
    let at = |i: usize, part: f32, run: f32| (i as f32 + 0.5) * part - run / 2.;
    Some((0..nx).flat_map(|i| (0..nz).map(move |j| (Vec2::new(at(i, wx, ww), at(j, wz, dd)), Vec3::new(sx, 1., sz)))).collect())
}
/// silph-7f-arrival-hidden: a fill piece stands in the camera's way as its kind's own piece does, so it takes the same cut: the box it is drawn in
/// (`size` scaled, turned to `side`, at `at`), its height the model's.
fn fill_cut(at: Vec3, side: firered_native_prototype::rooms::Side, size: Vec3, scale: Vec3) -> Option<CutPiece> {
    cut_piece_of(at, side, size.x * scale.x, size.z * scale.z, size.y)
}
/// 0.17.2: the pieces that cover the blocking cells their kind's piece leaves open (RoomLook::fill): see spawn_room.
fn spawn_fill(c: &mut Commands, _a: &Art, walls: &mut Quads, m: &firered_native_prototype::Map, plan: &firered_native_prototype::rooms::Plan, look: &models::RoomLook) {
    use firered_native_prototype::rooms::{Class, Rect, Side};
    let mut kinds: Vec<&str> = look.fill.iter().map(|(_, _, k)| k.as_str()).collect();
    kinds.sort();
    kinds.dedup();
    let floor_mid = {
        let n = plan.floor.len().max(1) as f32;
        (plan.floor.iter().map(|q| q.0 as f32).sum::<f32>() / n, plan.floor.iter().map(|q| q.1 as f32).sum::<f32>() / n)
    };
    for kind in kinds {
        let cells: Vec<Cell> = look.fill.iter().filter(|(_, _, k)| k == kind).map(|(q, _, _)| *q).collect();
        let Some((whole, bar)) = fill_art(look, kind) else {
            for q in &cells {
                let r = Rect::of_cell(*q);
                walls.block(Rect { lo: [r.lo[0] + 0.02, r.lo[1] + 0.02], hi: [r.hi[0] - 0.02, r.hi[1] - 0.02] }, 0.9, look.wall.1);
            }
            continue;
        };
        let fit = bar.as_ref().or(whole.as_ref()).map_or(Vec3::ONE, |(_, sz)| *sz);
        // The side of the room's nearest piece of the kind (a single cell stands as it does).
        let nearest = |q: Cell| plan.pieces.iter().filter(|p| p.kind == kind).min_by_key(|p| p.cells.iter().map(|o| (o.0 - q.0).abs() + (o.1 - q.1).abs()).min().unwrap_or(99)).map(|p| p.stairs.map_or(p.front, |(_, e)| e)).unwrap_or(Side::South);
        let counter = plan.pieces.iter().any(|p| p.kind == kind && p.class == Class::Piece)
            && (bar.is_some() || whole.as_ref().is_some_and(|(_, size)| size.z.max(size.x) > 1.6 * size.z.min(size.x)));
        // Runs: cells that touch along a line, in one row or column.
        let mut left: Vec<Cell> = cells.clone();
        left.sort_by_key(|q| (q.1, q.0));
        let mut done: Vec<Cell> = Vec::new();
        for start in left.clone() {
            if done.contains(&start) {
                continue;
            }
            let mut run = vec![start];
            if counter {
                for step in [Cell(1, 0), Cell(0, 1)] {
                    let mut n = vec![start];
                    let mut q = start.offset(step);
                    while cells.contains(&q) && !done.contains(&q) {
                        n.push(q);
                        q = q.offset(step);
                    }
                    if n.len() > run.len() {
                        run = n;
                    }
                }
            }
            done.extend(run.iter().copied());
            let (x0, x1) = (run.iter().map(|q| q.0).min().unwrap_or(0), run.iter().map(|q| q.0).max().unwrap_or(0));
            let (z0, z1) = (run.iter().map(|q| q.1).min().unwrap_or(0), run.iter().map(|q| q.1).max().unwrap_or(0));
            let rect = Rect { lo: [x0 as f32 - 0.5 + 0.04, z0 as f32 - 0.5 + 0.04], hi: [x1 as f32 + 0.5 - 0.04, z1 as f32 + 0.5 - 0.04] };
            let [w, d] = rect.size();
            let [cx, cz] = rect.centre();
            let side = if run.len() > 1 {
                // A run turns its counter to run along it: the side whose turn fits the run's width and length best, its front to the room.
                let toward = |s: Side| { let st = s.step(); (floor_mid.0 - cx) * st.0 as f32 + (floor_mid.1 - cz) * st.1 as f32 };
                fill_run_side(w, d, fit, bar.is_some(), &toward)
            } else {
                nearest(start)
            };
            let rotation = Quat::from_rotation_y(side.yaw());
            let (ww, dd) = if matches!(side, Side::South | Side::North) { (w, d) } else { (d, w) };
            // The counter's run is one stretched bar; a whole piece is laid once, or side by side along a run it cannot span inside the bound.
            let Some((scene, size)) = bar.clone().or_else(|| whole.clone()) else { continue };
            let Some(copies) = fill_copies(ww, dd, size, bar.is_some()) else {
                walls.block(Rect { lo: [rect.lo[0] + 0.02, rect.lo[1] + 0.02], hi: [rect.hi[0] - 0.02, rect.hi[1] - 0.02] }, 0.9, look.wall.1);
                continue;
            };
            for (at, scale) in copies {
                let place = Vec3::new(cx, 0., cz) + rotation * Vec3::new(at.x, 0., at.y) + origin();
                let mut piece = c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(place).with_rotation(rotation).with_scale(scale)));
                if let Some(cut) = fill_cut(place, side, size, scale) {
                    piece.insert(cut);
                }
            }
        }
    }
    let _ = m;
}


/// FireRed block scenery for one map, offset by the current ORIGIN.
/// FireRed's own ground on a Let's Go-dressed route (BL-3047 option B, D-184): a lattice at the height map's
/// resolution, which follows FireRed's ledge rows; Let's Go's soil on FireRed's path cells, its grass on the
/// rest, and its cliff on every steep face (the terrace faces at the ledges, and their sides by a ramp).
fn spawn_own_ground(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, tint: &dyn Fn(f32, f32) -> [f32; 3]) {
    let _slow = Slow::new("own_ground");
    spawn_ground(c, a, meshes, m, g, None, false, 0., tint, &|_, _| None);
}
/// The kit's soil (orange) against Let's Go's cave floor (a dusty tan), as linear colour factors: the ground the game fills in a cave
/// is soil (ground_kind) wearing this, so it meets the model's own floor (measured on Diglett's Cave's floor against the soil picture).
const CAVE_FLOOR_TINT: [f32; 3] = [0.65, 0.65, 1.5];
/// WR-8: how the kit grass is tinted at a point of map `id` so the same ground looks the same across a seam. A map
/// drawn by its own model tints the ground drawn for its holes with its own ground's look along the nearest edge
/// that has one (`Heights::edge_tints`); a map whose ground FireRed's cells make takes the look of each such
/// neighbour at their shared edge and blends it out over the three rows nearest it (WR-7's three rows).
pub(super) fn ground_tint(world: &firered_native_prototype::World, scenery: &models::Scenery, id: &str) -> impl Fn(f32, f32) -> [f32; 3] + use<> {
    const ROWS: f32 = 3.;
    let m = world.map(id);
    let cave = m.map_type == "MAP_TYPE_UNDERGROUND";
    // D-505: the cave model's own floor colour when the import measured it, else the fixed tint.
    let cave_tint = scenery.heights.get(id).and_then(|g| g.floor_tint).unwrap_or(CAVE_FLOOR_TINT);
    let (w, h) = (m.width() as f32, m.height() as f32);
    // 0.17.1: a map on FireRed's own ground wears its area's measured ground colour away from any seam.
    let base = ground_base(scenery.heights.get(id).and_then(|g| g.ground_tint), cave);
    let own = scenery.heights.get(id).map(|g| &g.edge_tints);
    // (direction of this map's edge, its tint AT the edge, its tint away from it): the two maps of a border take the edge's tint from ONE source
    // (`border_tint`), so the two sides of the seam are the same colour, not two measurements that nearly agree.
    let mut edges: Vec<(String, [f32; 3], [f32; 3])> = Vec::new();
    for c in &m.connections {
        if world.map(&c.map).indoor {
            continue;
        }
        let opposite = match c.direction.as_str() { "up" => "down", "down" => "up", "left" => "right", _ => "left" };
        let mine = own.and_then(|e| e.get(c.direction.as_str()).copied());
        let theirs = scenery.heights.get(&c.map).and_then(|n| n.edge_tints.get(opposite).copied());
        // Neither map measured this edge: the ground away from any seam (`away_tint`) of the map whose id sorts first, as `border_tint` picks.
        let shared = match border_tint(id, mine, &c.map, theirs) {
            Some(t) => t,
            None => away_tint(world, scenery, if id < c.map.as_str() { id } else { c.map.as_str() }),
        };
        match (own.is_some_and(|e| !e.is_empty()), mine) {
            // A map drawn by its own model wears its own edge tint, and the border's tint at the seam itself.
            (true, Some(t)) => edges.push((c.direction.clone(), shared, t)),
            // A map drawn by its own model with no tint of its own on this edge: the border's tint there, and inward too.
            (true, None) => edges.push((c.direction.clone(), shared, shared)),
            // A map on FireRed's ground takes the border's tint at the shared edge and blends it out into its own.
            (false, _) => edges.push((c.direction.clone(), shared, if cave { cave_tint } else { base })),
        }
    }
    if let Some(own) = own {
        for (dir, t) in own {
            if !edges.iter().any(|e| &e.0 == dir) {
                edges.push((dir.clone(), *t, *t));
            }
        }
    }
    move |x: f32, z: f32| {
        let depth = |dir: &str| match dir { "up" => z + 0.5, "down" => h - 0.5 - z, "left" => x + 0.5, _ => w - 0.5 - x };
        let nearest = edges.iter().min_by(|a, b| depth(&a.0).total_cmp(&depth(&b.0)));
        match nearest {
            None => if cave { cave_tint } else { base },
            Some((dir, at_edge, away)) => edge_blend(*away, *at_edge, (1. - depth(dir) / ROWS).clamp(0., 1.)),
        }
    }
}
/// A map's ground tint away from every seam, as `ground_tint` gives it there: a cave's floor tint, else its area's measured ground colour.
pub(crate) fn away_tint(world: &firered_native_prototype::World, scenery: &models::Scenery, id: &str) -> [f32; 3] {
    let cave = world.map(id).map_type == "MAP_TYPE_UNDERGROUND";
    if cave {
        return scenery.heights.get(id).and_then(|g| g.floor_tint).unwrap_or(CAVE_FLOOR_TINT);
    }
    ground_base(scenery.heights.get(id).and_then(|g| g.ground_tint), false)
}
/// The tint of a border's two sides, from one source: the map whose id sorts first gives it (its own edge tint when it has one), else the other's.
/// `mine` is this map's own tint at the edge, `theirs` the neighbour's; either map asked gets the same answer.
pub(crate) fn border_tint(id: &str, mine: Option<[f32; 3]>, other: &str, theirs: Option<[f32; 3]>) -> Option<[f32; 3]> {
    if id < other { mine.or(theirs) } else { theirs.or(mine) }
}
/// From `away` (k 0) to `at_edge` (k 1). At the edge the shared tint itself, never `away + (at_edge - away) * 1`, which can differ in the last bit.
pub(crate) fn edge_blend(away: [f32; 3], at_edge: [f32; 3], k: f32) -> [f32; 3] {
    if k >= 1. { return at_edge }
    [away[0] + (at_edge[0] - away[0]) * k, away[1] + (at_edge[1] - away[1]) * k, away[2] + (at_edge[2] - away[2]) * k]
}
/// The tint of a map's grass away from every seam: its area's measured ground colour when the import made one, else none (white). A cave has its own.
pub(crate) fn ground_base(measured: Option<[f32; 3]>, cave: bool) -> [f32; 3] {
    if cave { [1., 1., 1.] } else { measured.unwrap_or([1., 1., 1.]) }
}
/// Which of spawn_ground's three pictures a quad wears: 2 the cliff picture for a face, else 1 the soil for a cave's floor, else 0 the grass.
/// D-1007: whether the cell of FireRed's tile `tile` is drawn as a face (the cliff picture) over all its quads, from the rises of its quads
/// (`rises`, tiles). A ledge cell (L: FireRed's jump behaviours) is a face when any of its quads rises at all; a blocked or water cell
/// (X, W) when any rises over `steep`; a cell one walks on is never a face, at any slope, except its edge quads (`edge_face`).
pub(crate) fn cell_is_face(tile: u8, mut rises: impl Iterator<Item = f32>, steep: f32) -> bool {
    match tile {
        b'L' => rises.any(|r| r > 0.),
        b'X' | b'W' => rises.any(|r| r > steep),
        _ => false,
    }
}
/// The most a quad may rise (tiles) and still be a level top.
const LEVEL_TOP: f32 = 0.05;
/// level-top-no-strip (BUG-3ef82d8b, Sevault's brown steps): whether a quad of the drawn ground that the rule above calls a face is drawn as one. A level quad
/// is no side: in a blocked cell that is a face only by its cell (D-1007: another of its quads is steep) it is the top of a terrace, and wearing the cliff's
/// strip it lay flat as brown planks, the picture's one row drawn out along it. It is ground (the lawn; a cave's: the path). A ledge's or an edge's face
/// (`own_face`), the dark inside behind a cave door (`behind_door`) and a water cell stay.
pub(crate) fn drawn_face(face: bool, tile: u8, rise: f32, own_face: bool, behind_door: bool) -> bool {
    face && (own_face || behind_door || tile != b'X' || rise > LEVEL_TOP)
}
/// ground-edges: where a hole-ground face on a blocked cell is gentle, the lawn is laid over it (a weight per lattice CORNER, so nothing flips from quad to quad): from this
/// slope (rise per tile) the cliff picture begins to show over the lawn, and from `LAWN_TO` (today's own steep: `FACE_SLOPE`) it is whole.
pub(crate) const LAWN_FROM: f32 = 0.5;
pub(crate) const LAWN_TO: f32 = FACE_SLOPE;
/// The lawn's weight at a corner of a face: gone as the ground steepens from `LAWN_FROM` to `LAWN_TO`, and gone where Let's Go had dirt (`soil`, the corner's soil weight).
pub(crate) fn lawn_cover(slope: f32, soil: f32) -> f32 {
    let t = ((slope - LAWN_FROM) / (LAWN_TO - LAWN_FROM)).clamp(0., 1.);
    (1. - t * t * (3. - 2. * t)) * (1. - soil.clamp(0., 1.))
}
/// The height grid's own slope (rise per tile) at the corner (`x`, `z`): the length of the gradient, central differences one `step` either side.
pub(crate) fn corner_slope(height: &dyn Fn(f32, f32) -> f32, x: f32, z: f32, step: f32) -> f32 {
    let dx = (height(x + step, z) - height(x - step, z)) / (2. * step);
    let dz = (height(x, z + step) - height(x, z - step)) / (2. * step);
    (dx * dx + dz * dz).sqrt()
}
/// Whether the face a quad is wears the lawn over it: only the game's own hole ground (`hole_ground`), outdoors, on a blocked cell (tile X) that is a face, and
/// neither a ledge's quad nor one of a ledge's or a cell edge's faces.
pub(crate) fn wears_face_lawn(tile: u8, face: bool, hole_ground: bool, cave: bool, ledge_quad: bool, edge_quad: bool) -> bool {
    tile == b'X' && face && hole_ground && !cave && !ledge_quad && !edge_quad
}
/// A ground quad on an EDGE of FireRed's cells (`world_fill::edge_quad`) rises more than this share of its own width to be a face (0.2 at 4 samples a tile, 0.1 at 8: today's `STEEP`).
pub(crate) const FACE_SLOPE: f32 = 0.8;
/// Whether a quad of side `step` that rises `rise` across its corners is a face because it stands on an edge of FireRed's cells (a ledge run's end, a walked cell's last quad against a
/// blocked one): the half-step the lattice makes of a step on a cell border is drawn as two quads, and one lies in the cell one walks on (Route 1's ledge ends, Viridian's west exit).
pub(crate) fn edge_face(on_edge: bool, rise: f32, step: f32) -> bool {
    on_edge && rise > FACE_SLOPE * step
}
/// ledge-ends-torn: the quads of a ledge cell's last column at a run's end (`world_fill::ledge_end_dir`) are the run's end wall, a face wherever they rise at all above this (tiles):
/// 0.8 of a quad's width cut the wall in steps along its sloping top, and left squares of grass in it.
pub(crate) const LEDGE_END_MIN_RISE: f32 = 0.004;
pub(crate) fn ledge_end_wall(end_side: bool, rise: f32) -> bool {
    end_side && rise > LEDGE_END_MIN_RISE
}
/// no-flat-strip (BUG-03882d61), rule P: the pictures of the game's own ground, by place in `look_material`: the lawn, the path, the cliff's strip
/// (cliff01_com: a moss band, earth with root lines, a foot, made for the side of one ledge step) and Let's Go's stone.
pub(crate) const LOOK_LAWN: usize = 0;
pub(crate) const LOOK_PATH: usize = 1;
pub(crate) const LOOK_STRIP: usize = 2;
pub(crate) const LOOK_STONE: usize = 3;
/// What the game draws itself that is not the open lawn or path: a flat sheet, or a side with the height it falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Surface {
    Sheet,
    Side { drop: f32 },
}
/// The one place that says which picture that is, so a mend at one drawer is a mend at all of them: a flat sheet wears the lawn (a cave's: the
/// path), never the strip; a side wears the strip once per step down to `STRIP_DROP`, and a deeper side the stone, never the strip repeated.
pub(crate) fn made_look(surface: Surface, cave: bool) -> usize {
    match surface {
        Surface::Sheet => if cave { LOOK_PATH } else { LOOK_LAWN },
        Surface::Side { drop } => if drop <= STRIP_DROP { LOOK_STRIP } else { LOOK_STONE },
    }
}
const STRIP_DROP: f32 = 1.0;
fn look_material(a: &Art, look: usize) -> Handle<StandardMaterial> {
    [&a.kit_grass, &a.kit_path, &a.kit_cliff, &a.kit_stone][look].clone()
}
/// A corner of the flat sheet: where the map has a sea it lies under it (the banks' number), so it cannot stand out of the water as a wall or a plain.
fn sheet_corner(low: f32, sea: Option<f32>) -> f32 {
    sea.map_or(low, |sea| low.min(sea - SEA_BED_UNDER))
}
pub(crate) fn ground_kind(face: bool, cave: bool) -> usize {
    if face { 2 } else if cave { 1 } else { 0 }
}
/// The ground of FireRed's cells as `spawn_own_ground` draws it, only on the samples `only` names (all when None),
/// `down` tiles lower (BL-3103: under a model's own ground edge, a hair lower so the two never fight).
#[allow(clippy::too_many_arguments)]
fn spawn_ground(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, only: Option<&[bool]>, rock: bool, down: f32, tint: &dyn Fn(f32, f32) -> [f32; 3], beyond: &dyn Fn(f32, f32) -> Option<f32>) {
    spawn_ground_rows(c, a, meshes, m, g, only, rock, down, tint, beyond, 0, None);
}
/// The cell the middle of the ground lattice's quad (i, j) lies in.
fn quad_cell(g: &models::Heights, i: usize, j: usize) -> Cell {
    Cell(((lattice(g, i) + lattice(g, i + 1)) / 2.).round() as i32, ((lattice(g, j) + lattice(g, j + 1)) / 2.).round() as i32)
}
/// The corners ((x0,z0), (x0,z1), (x1,z1), (x1,z0)) of the drawn ground's quad (i, j), as `spawn_ground_rows` draws it: `hole` for the game's ground over a
/// model's holes, `down` how far under the walked height the sheet lies.
pub(crate) fn ground_corners(m: &firered_native_prototype::Map, g: &models::Heights, beyond: &dyn Fn(f32, f32) -> Option<f32>, i: usize, j: usize, hole: bool, down: f32) -> [Vec3; 4] {
    let (w, h) = (m.width() as f32, m.height() as f32);
    let (nx, nz) = ((w * g.res()).round() as usize, (h * g.res()).round() as usize);
    // Each corner from its own index, so a quad's right edge is its neighbour's left edge to the last bit
    // (x0 + step drifted from the next quad's x0 and left hairline cracks at a grazing look, M2).
    let (mut x0, mut z0) = (lattice(g, i), lattice(g, j));
    let (mut x1, mut z1) = (lattice(g, i + 1), lattice(g, j + 1));
    if hole {
        // Ground drawn for a model's holes reaches a little past the map's edge, under the neighbour's
        // ground (a hair lower), so no crack of sky shows along the seam.
        const SKIRT: f32 = 0.25;
        if i == 0 { x0 -= SKIRT }
        if j == 0 { z0 -= SKIRT }
        if i + 1 == nx { x1 += SKIRT }
        if j + 1 == nz { z1 += SKIRT }
    }
    // Past the map's edge a corner takes the neighbour's ground there (WR-9): the ground drawn for a model's
    // holes comes down to meet it, leaving no slit under a raised edge.
    let height = |x: f32, z: f32| drawn_height(m, g, beyond, x, z);
    // BUG-247379e8: the quads of a covered ledge are set back behind Let's Go's cliff piece, which lies on the same step.
    let set_back = super::world_fill::ledge_quad_set_back(m, &g.ledge_covered, g.walked_ground, (x0 + x1) / 2., (z0 + z1) / 2., 1. / g.res());
    // battle-lawn-slab: a ledge row (on a `walked_ground` map too: ledge-ends-torn)'s face ends square at the run's last cell: its corners on the gap side take the height of the face's own
    // side (one quad inward), not of the ramp that eases down in the gap beside it.
    let end_dir = super::world_fill::ledge_end_dir_drawn(m, &g.cover, (x0 + x1) / 2., (z0 + z1) / 2., 1. / g.res());
    let (ex, ez) = (((x0 + x1) / 2.).round(), ((z0 + z1) / 2.).round());
    let corner_height = |x: f32, z: f32| match super::world_fill::on_end_edge(end_dir, ex, ez, x, z) {
        Some(d) => height(x - d.0 as f32 / g.res(), z - d.1 as f32 / g.res()),
        None => height(x, z),
    };
    // pits: where the model's own ground stands over the walked height round a hole's cut, the hole's rim is drawn at that height and eases down (the import's hole_rim);
    // the height grid, the walk and the collision are not changed.
    let rim = |ci: usize, cj: usize| if hole { hole_rim_corner(&g.hole_rim, &g.holes, nx, nz, ci as i32, cj as i32) } else { 0. };
    let at = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
    let mut corner_at = 0;
    let mut corners = [(x0, z0), (x0, z1), (x1, z1), (x1, z0)].map(|(x, z)| {
        let (ci, cj) = at[corner_at];
        corner_at += 1;
        Vec3::new(x, corner_height(x, z) - down - set_back + rim(ci, cj), z)
    });
    // S-16: only a face wears the cliff picture: a quad over a cell one walks on (a ledge cell is a face) is ground,
    // whatever its slope; the cliff picture is tiled by world height and width below (u along, v by height).
    let (mx, mz) = (((x0 + x1) / 2.).round() as i32, ((z0 + z1) / 2.).round() as i32);
    if hole && g.walked_ground && m.in_bounds(Cell(mx, mz)) && !matches!(m.tiles[mz as usize].as_bytes()[mx as usize], b'X' | b'W' | b'L') {
        let flat = super::world_fill::walked_hole_heights(corners.map(|p| p.y));
        for (p, y) in corners.iter_mut().zip(flat) {
            p.y = y;
        }
    }
    corners
}
/// The faces that close the steps between a quad and the quads drawn before it: `left` shares its x0 edge, `up` its z0 edge. A shared edge whose two corner
/// heights agree on both sides needs none.
pub(crate) fn step_walls(q: &[Vec3; 4], left: Option<&[Vec3; 4]>, up: Option<&[Vec3; 4]>) -> Vec<[Vec3; 4]> {
    const OPEN: f32 = 0.005;
    // (mine, theirs): the two corners of the shared edge, the same places in the plane
    let edges = [left.map(|l| ([q[0], q[1]], [l[3], l[2]])), up.map(|u| ([q[0], q[3]], [u[1], u[2]]))];
    edges.into_iter().flatten().filter(|(mine, theirs)| (0..2).any(|n| (mine[n].y - theirs[n].y).abs() > OPEN))
        .map(|(mine, theirs)| [theirs[0], theirs[1], Vec3::new(theirs[1].x, mine[1].y, theirs[1].z), Vec3::new(theirs[0].x, mine[0].y, theirs[0].z)])
        .collect()
}
/// Where the drawn ground lattice's line `i` lies, map-local (along x or z): `i` steps of a sample from the map's edge (`spawn_ground_rows`).
/// Each corner from its own index, so a quad's right edge is its neighbour's left edge to the last bit.
pub(crate) fn lattice(g: &models::Heights, i: usize) -> f32 {
    i as f32 * (1. / g.res()) - 0.5
}
/// The height of the drawn ground lattice at a map-local corner, above the map's origin (`spawn_ground_rows`): the height grid, and past the
/// map's edge the neighbour's ground (`beyond`) where it gives one (WR-9).
pub(crate) fn drawn_height(m: &firered_native_prototype::Map, g: &models::Heights, beyond: &dyn Fn(f32, f32) -> Option<f32>, x: f32, z: f32) -> f32 {
    let (wf, hf) = (m.width() as f32 - 0.5, m.height() as f32 - 0.5);
    let outside = x < -0.5 || z < -0.5 || x > wf || z > hf;
    (if outside { beyond(x, z) } else { None }).unwrap_or_else(|| g.at(x, z))
}
/// GROUND-STEPS: the picture band's alpha at a lattice corner (ci, cj): 1 where any of the four samples round it is a hole (the outline), 0 at the corners one sample out.
pub(crate) fn joint_alpha(holes: &[bool], nx: usize, nz: usize, ci: i32, cj: i32) -> f32 {
    for j in cj - 1..=cj {
        for i in ci - 1..=ci {
            if i >= 0 && j >= 0 && (i as usize) < nx && (j as usize) < nz && holes.get(j as usize * nx + i as usize).copied().unwrap_or(false) {
                return 1.;
            }
        }
    }
    0.
}
/// Whether a quad wears the band: a ring sample (no hole) the import listed, outdoors, not on a water tile, no ledge quad.
pub(crate) fn wears_joint(hole: bool, listed: bool, cave: bool, tile: u8, ledge_quad: bool) -> bool {
    !hole && listed && !cave && tile != b'W' && !ledge_quad
}
/// The quad's diagonal for the band's two triangles: false = corners 0-2, true = 1-3. The diagonal starts at the one corner that is whole when exactly one is (corner 1 or 3 then
/// takes the 1-3 diagonal), so the fade cuts the stair's corner on the diagonal.
pub(crate) fn joint_diagonal(alpha: [f32; 4]) -> bool {
    let whole: Vec<usize> = (0..4).filter(|&n| alpha[n] > 0.5).collect();
    whole.len() == 1 && whole[0] % 2 == 1
}
/// pits (GROUND-STEPS): how far over the walked height the drawn ground stands at a lattice corner (ci, cj): the mean, over every LISTED sample round it, of its `hole_rim`
/// height (hundredths of a tile; 255 = not listed). A hole sample with no value counts as 0 (drawn at the walked height); a ring sample (no hole) with none is left out, so a
/// corner on the outline is the model's own edge height. 0 where no sample counts or the import gave none.
pub(crate) fn hole_rim_corner(rim: &[u8], holes: &[bool], nx: usize, nz: usize, ci: i32, cj: i32) -> f32 {
    if rim.is_empty() {
        return 0.;
    }
    let (mut sum, mut n) = (0., 0.);
    for j in cj - 1..=cj {
        for i in ci - 1..=ci {
            if i < 0 || j < 0 || i as usize >= nx || j as usize >= nz {
                continue;
            }
            let at = j as usize * nx + i as usize;
            let hole = holes.get(at).copied().unwrap_or(false);
            match rim.get(at) {
                Some(&d) if d != 255 => {
                    sum += d as f32 / 100.;
                    n += 1.;
                }
                _ if hole => n += 1.,
                _ => {}
            }
        }
    }
    if n > 0. { sum / n } else { 0. }
}
/// hole-picture: the soil weight (0 to 1) at a lattice corner (ci, cj) of the samples round it that carry the model's own weight, None when none does.
fn hole_soil_corner(soil: &[u8], nx: usize, nz: usize, ci: i32, cj: i32) -> Option<f32> {
    let (mut sum, mut n) = (0., 0.);
    for j in cj - 1..=cj {
        for i in ci - 1..=ci {
            if i < 0 || j < 0 || i as usize >= nx || j as usize >= nz {
                continue;
            }
            if let Some(&d) = soil.get(j as usize * nx + i as usize) {
                if d <= 9 {
                    sum += d as f32 / 9.;
                    n += 1.;
                }
            }
        }
    }
    (n > 0.).then(|| sum / n)
}
/// hole-picture: the soil weights of the four corners of the ground quad at sample (i, j) in the order (i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j). A hole sample the
/// model's own ground covered (the import's `hole_soil`) wears that ground's weight through the soil layer's cut (`soil_edge`, the cloud at its middle), so the hole is
/// lawn where the model's ground was lawn and dirt where it was dirt, with the weight blended across the samples; any other sample keeps `path` (FireRed's cell).
fn hole_soil_weights(path: [f32; 4], soil: &[u8], nx: usize, nz: usize, i: usize, j: usize) -> [f32; 4] {
    if soil.get(j * nx + i).is_none_or(|d| *d > 9) {
        return path;
    }
    let at = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
    std::array::from_fn(|k| hole_soil_corner(soil, nx, nz, at[k].0 as i32, at[k].1 as i32).map_or(path[k], |w| super::letsgo_material::soil_edge(w, 0.5)))
}
/// The rows of a map's ground lattice (`spawn_ground`'s).
fn ground_row_count(m: &firered_native_prototype::Map, g: &models::Heights) -> usize {
    (m.height() as f32 * g.res()).round() as usize
}
/// `spawn_ground` for the rows from `first` on, one set of meshes for the rows it made: it stops after the row in which `until`
/// passes (a slice of the terrain pre-built ahead of a border, `build_ahead`) and gives the next row, the row count when the
/// last is made. Whole, in one go, it is the same ground as before (the quads of every row are the same).
#[allow(clippy::too_many_arguments)]
/// Whether a ground is a cave's: the caller says so, or FireRed's map type does.
fn rock_or_cave(rock: bool, m: &firered_native_prototype::Map) -> bool {
    rock || m.map_type == "MAP_TYPE_UNDERGROUND"
}
fn spawn_ground_rows(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, only: Option<&[bool]>, rock: bool, down: f32, tint: &dyn Fn(f32, f32) -> [f32; 3], beyond: &dyn Fn(f32, f32) -> Option<f32>, first_row: usize, until: Option<std::time::Instant>) -> usize {
    /// A quad rising more than this (tiles) across its corners is a face.
    const STEEP: f32 = 0.2;
    let step = 1. / g.res();
    let (w, h) = (m.width() as f32, m.height() as f32);
    // Past the map's edge the border fill takes over (spawn_border_fill, S2).
    const BEYOND: f32 = 0.;
    // Underground (FireRed's map type, or a caller that says so) the floor is never grass: see ground_kind.
    let cave = rock || m.map_type == "MAP_TYPE_UNDERGROUND";
    let (nx, nz) = (((w + 2. * BEYOND) * g.res()).round() as usize, (h * g.res()).round() as usize);
    // grass, soil, cliff: positions, normals, uvs, indices; then the soil laid over the grass, fading at
    // a path's edge (its own colours: alpha by the soil's weight at each corner)
    let mut parts: [(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, Vec<[f32; 4]>); 4] = Default::default();
    let mut soil: (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, Vec<[f32; 4]>) = Default::default();
    // ground-edges: the lawn over a gentle face of the hole ground (same layout as the soil's)
    let mut lawn: (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, Vec<[f32; 4]>) = Default::default();
    let mut next_row = nz;
    let ladder_cells = if only.is_none() && rock_or_cave(rock, m) { super::world_fill::kit_ladder_cells(m) } else { Vec::new() };
    let mut cell_face: std::collections::HashMap<(i32, i32), bool> = std::collections::HashMap::new();
    let door_inside = super::world_fill::door_inside_cells(m);
    for j in first_row..nz {
        for i in 0..nx {
            if only.is_some_and(|o| !o.get(j * nx + i).copied().unwrap_or(false)) {
                continue;
            }
            // sevii-cave-slabs: a ladder's cell is an open shaft (spawn_kit_cave_ways stands its dark walls and bottom).
            if only.is_none() && !ladder_cells.is_empty() {
                let cell = Cell(((lattice(g, i) + lattice(g, i + 1)) / 2.).round() as i32, ((lattice(g, j) + lattice(g, j + 1)) / 2.).round() as i32);
                if !super::world_fill::ground_drawn(&ladder_cells, cell) {
                    continue;
                }
            }
            let height = |x: f32, z: f32| drawn_height(m, g, beyond, x, z);
            let corners = ground_corners(m, g, beyond, i, j, only.is_some(), down);
            let (x0, z0, x1, z1) = (corners[0].x, corners[0].z, corners[2].x, corners[2].z);
            let at = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
            // route24-sky-hole: two quads that share an edge share both corner heights, or a face closes the step (a ledge's end squared, a walked square laid
            // flat, a ledge's quads set back: each moves one quad's corners and left the sheet open there).
            let drawn = |i: usize, j: usize| {
                only.is_none_or(|o| o.get(j * nx + i).copied().unwrap_or(false))
                    && (only.is_some() || ladder_cells.is_empty() || super::world_fill::ground_drawn(&ladder_cells, quad_cell(g, i, j)))
            };
            for wall in step_walls(&corners, (i > 0 && drawn(i - 1, j)).then(|| ground_corners(m, g, beyond, i - 1, j, only.is_some(), down)).as_ref(),
                (j > 0 && drawn(i, j - 1)).then(|| ground_corners(m, g, beyond, i, j - 1, only.is_some(), down)).as_ref())
            {
                let part = &mut parts[2];
                let first = part.0.len() as u32;
                let top = wall.iter().fold(f32::MIN, |a, p| a.max(p.y));
                let normal = (wall[1] - wall[0]).cross(wall[3] - wall[0]).try_normalize().or_else(|| (wall[1] - wall[0]).cross(wall[2] - wall[0]).try_normalize()).unwrap_or(Vec3::Y);
                for p in wall {
                    part.0.push(p.to_array());
                    part.1.push(normal.to_array());
                    part.2.push([p.x + p.z, cliff_v(top, p.y)]);
                    part.4.push([1., 1., 1., 1.]);
                }
                // both sides: which one is seen depends on which quad is the higher
                part.3.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|n| first + n));
            }
            let (mx, mz) = (((x0 + x1) / 2.).round() as i32, ((z0 + z1) / 2.).round() as i32);
            let walked = g.walked_ground && m.in_bounds(Cell(mx, mz)) && !matches!(m.tiles[mz as usize].as_bytes()[mx as usize], b'X' | b'W' | b'L');
            let ys = corners.map(|p| p.y);
            let rise = ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
            // A ledge's drop face is FireRed's own: the quads either side of its jump edge (the ledge cell's behaviour code gives the cell and the way it drops), whatever the drawn ground's rise
            // there (a measured rise left the face's ends, where the ground eases back to level, as grass on a slope). The quad on the foot side of the edge is in a plain cell and is the face too;
            // a quad that is neither in a ledge cell nor on its jump edge keeps the line's rule below.
            let ledge_quad = super::world_fill::ground_quad_ledge_face(m, &g.ledge_covered, g.walked_ground, (x0 + x1) / 2., (z0 + z1) / 2., 1. / g.res());
            // D-1007: FireRed's cell decides, one answer per cell. A cell one walks on is ground at any slope (`walked`); the quads either side of a ledge's jump edge are its
            // face (`ledge_quad`); a blocked or water cell is one face or none over all its quads (`cell_is_face`), so the picture never flips inside a cell. A file that does not say
            // `walked_ground` keeps the quad's own rise.
            let edge_quad = edge_face(super::world_fill::edge_quad_with(m, (x0 + x1) / 2., (z0 + z1) / 2., 1. / g.res(), g.walked_ground), rise, 1. / g.res())
                || ledge_end_wall(super::world_fill::ledge_end_dir_drawn(m, &g.cover, (x0 + x1) / 2., (z0 + z1) / 2., 1. / g.res()).is_some(), rise);
            let face = if edge_quad {
                true
            } else if let Some(ledge_face) = ledge_quad {
                ledge_face
            } else if g.walked_ground && !walked && m.in_bounds(Cell(mx, mz)) {
                let res = g.res().round() as i32;
                *cell_face.entry((mx, mz)).or_insert_with(|| {
                    let rises = (0..res).flat_map(|a| (0..res).map(move |b| (a, b))).map(|(a, b)| {
                        let (ci, cj) = ((mx * res + a) as usize, (mz * res + b) as usize);
                        let ys = [(ci, cj), (ci, cj + 1), (ci + 1, cj + 1), (ci + 1, cj)].map(|(ii, jj)| height(lattice(g, ii), lattice(g, jj)));
                        ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min)
                    });
                    cell_is_face(m.tiles[mz as usize].as_bytes()[mx as usize], rises, STEEP)
                })
            } else {
                rise > STEEP && !walked
            };
            // gate-arch-planks: the rock inside a cave door's arch is dark, as FireRed shows it, not the cliff picture's brown planks.
            let behind_door = face && door_inside.contains(&Cell(mx, mz));
            let tile_here = if m.in_bounds(Cell(mx, mz)) { m.tiles[mz as usize].as_bytes()[mx as usize] } else { b'.' };
            let face = drawn_face(face, tile_here, rise, edge_quad || ledge_quad == Some(true), behind_door);
            let k = ground_kind(face, cave);
            let door_inside = k == 2 && behind_door;
            // The ground's slope here (corners: (x0,z0), (x0,z1), (x1,z1), (x1,z0)): the normal faces up and downhill,
            // so a terrace face is lit from its open side.
            let dx = (ys[2] + ys[3] - ys[0] - ys[1]) / (2. * step);
            let dz = (ys[1] + ys[2] - ys[0] - ys[3]) / (2. * step);
            let normal = Vec3::new(-dx, 1., -dz).normalize();
            let part = &mut parts[if k == 2 { made_look(Surface::Side { drop: rise }, cave) } else { k }];
            let first = part.0.len() as u32;
            // A face's picture hangs from the top of its terrace (cliff_v), so the moss band sits at the face's top and its foot at the bottom.
            let uphill = Vec2::new(dx, dz).normalize_or_zero();
            let top = if k == 2 { Some(g.at((x0 + x1) / 2. + uphill.x * CLIFF_BACK, (z0 + z1) / 2. + uphill.y * CLIFF_BACK)) } else { None };
            for p in corners {
                part.0.push(p.to_array());
                part.1.push(normal.to_array());
                part.2.push(match top { Some(top) => [p.x + p.z, cliff_v(top, p.y)], None => [p.x, p.z] });
                let t = if door_inside { [0.03, 0.03, 0.03] } else if k == 2 { [1., 1., 1.] } else { tint(p.x, p.z) };
                part.4.push([t[0], t[1], t[2], 1.]);
            }
            part.3.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            // Soil over the grass where a path is near, fading out over its edge (owner: softer path edges).
            let weights = hole_soil_weights(corners.map(|p| path_weight(m, p.x, p.z)), &g.hole_soil, nx, nz, i, j);
            // ground-edges: the game's hole ground on a blocked cell that is a face only because of its cell (D-1007) wears the lawn over it where the ground itself is gentle,
            // with a weight per corner (the slope of the height grid there, and none where Let's Go had dirt), so the lawn runs up a hill's foot and the cliff picture shows on its risers.
            let tile = if m.in_bounds(Cell(mx, mz)) { m.tiles[mz as usize].as_bytes()[mx as usize] } else { b'.' };
            if wears_face_lawn(tile, face, only.is_some(), cave, ledge_quad.is_some(), edge_quad) {
                let cover: [f32; 4] = std::array::from_fn(|n| lawn_cover(corner_slope(&height, corners[n].x, corners[n].z, step), weights[n]));
                if cover.iter().any(|w| *w > 0.) {
                    let first = lawn.0.len() as u32;
                    for (p, w) in corners.iter().zip(cover) {
                        let t = tint(p.x, p.z);
                        lawn.0.push([p.x, p.y + 0.004, p.z]);
                        lawn.1.push(normal.to_array());
                        lawn.2.push([p.x, p.z]);
                        lawn.4.push([t[0], t[1], t[2], w]);
                    }
                    lawn.3.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
                }
            }
            // GROUND-STEPS: the ring quad (a kept sample a hole touches, which the game draws 0.012 under the model and nobody sees) is drawn once more 0.004 OVER the model in the hole's own
            // lawn and soil, whole at the corners a hole touches and gone one sample out: the hole's picture runs on over the model's edge as a soft border along the hole's shape.
            let ring_listed = g.hole_rim.get(j * nx + i).is_some_and(|&d| d != 255);
            let ring_hole = g.holes.get(j * nx + i).copied().unwrap_or(false);
            if only.is_some() && k == 0 && wears_joint(ring_hole, ring_listed, cave, tile, ledge_quad.is_some()) {
                let alpha: [f32; 4] = std::array::from_fn(|n| joint_alpha(&g.holes, nx, nz, at[n].0 as i32, at[n].1 as i32));
                if alpha.iter().any(|a| *a > 0.) {
                    let split = joint_diagonal(alpha);
                    let lay = |buf: &mut (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, Vec<[f32; 4]>), up: f32, tinted: bool, a_of: &dyn Fn(usize) -> f32| {
                        let first = buf.0.len() as u32;
                        for (n, p) in corners.iter().enumerate() {
                            let t = if tinted { tint(p.x, p.z) } else { [1., 1., 1.] };
                            buf.0.push([p.x, p.y + down + up, p.z]);
                            buf.1.push(normal.to_array());
                            buf.2.push([p.x, p.z]);
                            buf.4.push([t[0], t[1], t[2], a_of(n)]);
                        }
                        buf.3.extend(if split { [first + 1, first + 2, first + 3, first + 1, first + 3, first] } else { [first, first + 1, first + 2, first, first + 2, first + 3] });
                    };
                    lay(&mut lawn, 0.004, true, &|n| alpha[n]);
                    if weights.iter().any(|w| *w > 0.) {
                        lay(&mut soil, 0.008, false, &|n| alpha[n] * weights[n]);
                    }
                }
            }
            if k == 0 && weights.iter().any(|w| *w > 0.) {
                let first = soil.0.len() as u32;
                for (p, w) in corners.iter().zip(weights) {
                    soil.0.push([p.x, p.y + 0.004, p.z]);
                    soil.1.push(normal.to_array());
                    soil.2.push([p.x, p.z]);
                    soil.4.push([1., 1., 1., w]);
                }
                soil.3.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            }
        }
        if until.is_some_and(|u| std::time::Instant::now() >= u) {
            next_row = j + 1;
            break;
        }
    }
    if !soil.3.is_empty() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soil.0)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, soil.1)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soil.2)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, soil.4)
            .with_inserted_indices(Indices::U32(soil.3));
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_path_soft.clone()), Transform::from_translation(origin())));
    }
    if !lawn.3.is_empty() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, lawn.0)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, lawn.1)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lawn.2)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, lawn.4)
            .with_inserted_indices(Indices::U32(lawn.3));
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_grass_soft.clone()), Transform::from_translation(origin())));
    }
    for (k, (pos, nrm, uv, idx, colour)) in parts.into_iter().enumerate() {
        if idx.is_empty() {
            continue;
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colour)
            .with_inserted_indices(Indices::U32(idx));
        let material = look_material(a, k);
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::from_translation(origin())));
    }
    next_row
}
/// The quads of the water cells the model leaves bare (`wet`, not in the ground's `fill`), one a sample, just under the sea's level: positions, each corner's
/// place in the map (the made sheet's picture coordinates) and the triangles.
fn bare_water(wet: &[bool], fill: &[bool], cols: usize, step: f32, level: f32) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut pos, mut local, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    for (n, wet) in wet.iter().enumerate() {
        if !*wet || fill[n] {
            continue;
        }
        let (x, z) = (((n % cols.max(1)) as f32 + 0.5) * step - 0.5, ((n / cols.max(1)) as f32 + 0.5) * step - 0.5);
        let first = pos.len() as u32;
        for (dx, dz) in [(-0.5f32, -0.5f32), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)] {
            pos.push([x + dx * step, level - 0.03, z + dz * step]);
            local.push([x + dx * step, z + dz * step]);
        }
        idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    (pos, local, idx)
}
/// BL-3103: where the area's own model has no ground (past its edge, short of the map's), the ground is drawn
/// from the height map, one sample round each hole so it tucks under the model's edge.
fn spawn_hole_ground(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, tint: &dyn Fn(f32, f32) -> [f32; 3], beyond: &dyn Fn(f32, f32) -> Option<f32>) {
    if g.holes.is_empty() {
        return;
    }
    let cols = g.columns();
    let mut fill = super::world_fill::hole_fill(&g.holes, cols, g.holes.len() / cols.max(1));
    super::world_fill::flat_ring(&mut fill, &g.holes, cols, &|i, j| {
        let at = |a: usize, b: usize| drawn_height(m, g, beyond, lattice(g, a), lattice(g, b));
        let y = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
        y.iter().fold(f32::MIN, |a, b| a.max(*b)) - y.iter().fold(f32::MAX, |a, b| a.min(*b))
    });
    // A cave draws it only where one can stand, in rock, never as grass over or behind its walls.
    let cave = m.map_type == "MAP_TYPE_UNDERGROUND";
    if cave {
        let standable = |x: i32, z: i32| m.in_bounds(Cell(x, z)) && !matches!(m.tiles[z as usize].as_bytes()[x as usize], b'X' | b'W' | b'L');
        super::world_fill::keep_standable(&mut fill, cols, 1. / g.res(), &standable);
    } else {
        // 0.17.1: a cell with no Let's Go ground under it gets FireRed's own ground, never over water (the sea round a dock stays open sea).
        let dry = |x: i32, z: i32| !g.neighbour.contains(&(x, z)) && (!m.in_bounds(Cell(x, z)) || m.tiles[z as usize].as_bytes()[x as usize] != b'W');
        let all = fill.clone();
        super::world_fill::keep_standable(&mut fill, cols, 1. / g.res(), &dry);
        // A water cell the model's ground leaves bare is sea at the harbour's own level, never a hole one sees black through.
        if let Some(level) = g.water {
            let (pos, local, idx) = bare_water(&all, &fill, cols, 1. / g.res(), level);
            if !idx.is_empty() {
                if let Some(line) = plain_water_line(&m.id, idx.len() / 6, "bare water fill") {
                    info!("{line}");
                }
                // The map's own water look (`outer_water_look`), not the field's flat water colour: beside the made sea that was a pale torn sheet.
                spawn_made_water(c, a, meshes, pond_water_donor(&m.id), made_water_meshes(pos, &local, idx), Transform::from_translation(origin()), None);
            }
        }
    }
    spawn_ground(c, a, meshes, m, g, Some(&fill), cave, 0.012, tint, beyond);
}
/// WR-9 (build session's review, M2): no view goes through the world. An area model is a shell: where its
/// pieces meet the ground the game draws (a planter's open end over the ground drawn for its holes) a slit can open
/// into its inside, and through it the clear colour showed as sky. Under every map drawn from a Let's Go area lies an
/// earth floor below its lowest ground and its lowest water (`Heights::floor_level`), reaching as far past the map as the border fill
/// (S2) and a few tiles more, so a slit, or a crack where two grounds of different resolution meet, shows earth.
/// BUG-d0128367: past the map's edge it reaches only where no other drawn map is (`floor_rects`), as the border fill does: each
/// map lies over its own floor. A sheet flat at one map's level lay over its neighbour's sea, and through that see-through sea it
/// showed as a boardwalk: Route 21 South's, at its grid's lowest less 2.5, lay over Cinnabar Island's sea and Route 20's.
///
/// On a map whose ground the game draws from FireRed's cells (`own`), the floor follows that ground a third of a tile
/// under it, tile by tile (it has no pond), so it also closes the cracks where the border fill's tile-sized quads meet
/// this ground's finer steps at a ledge: there the line of sight went out under the fill at a shallow angle.
/// D-564 (water-look): water is Let's Go's own look, not a flat blue block. Its sea normal map (sea01_com_n, from the player's Let's Go
/// file at Setup, `letsgo/kit/`) gives the ripples, its water colour (col_water) the shallow tint; the surface is see-through at the shore
/// and deeper out (`shore_tint`) and the ripples slide (`animate_water`). Without the kit files the plain colour water stays, still
/// see-through and glossy.
const WATER_TILE: f32 = 0.4;
fn water_material(materials: &mut Assets<StandardMaterial>, server: &AssetServer) -> Handle<StandardMaterial> {
    let kit_has = |name: &str| {
        let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
        base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/kit").join(name).exists()
    };
    let repeat = |s: &mut bevy::image::ImageLoaderSettings| {
        s.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::Repeat,
            address_mode_v: bevy::image::ImageAddressMode::Repeat,
            ..bevy::image::ImageSamplerDescriptor::linear()
        })
    };
    materials.add(StandardMaterial {
        base_color: Color::srgba_u8(20, 96, 172, 235),
        normal_map_texture: kit_has("sea01_com_n.png").then(|| server.load_with_settings("letsgo/kit/sea01_com_n.png".to_owned(), repeat)),
        perceptual_roughness: 0.12,
        reflectance: 0.9,
        alpha_mode: AlphaMode::Blend,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(WATER_TILE)),
        ..default()
    })
}

/// The ripples slide along the surface (the water material's own uv, shared by every pond, sea and pool).
pub(super) fn animate_water(art: Option<Res<Art>>, mut materials: ResMut<Assets<StandardMaterial>>, time: Res<Time>) {
    let Some(art) = art else { return };
    if let Some(m) = materials.get_mut(&art.colors[WATER]) {
        let t = time.elapsed_secs();
        m.uv_transform = bevy::math::Affine2::from_scale_angle_translation(Vec2::splat(WATER_TILE), 0., Vec2::new(t * 0.03, t * 0.018));
    }
}

/// The upper part of a near-wall run (rooms::near_wall_runs), which also goes while it stands south of RED for a camera south of him.
#[derive(Component)]
pub(super) struct NearWall;

/// review-1700 M3: a near wall hides no floor. From a camera south of him every near-wall run is cut: one south of him hides the floor he stands on,
/// one north of him (an L-shaped room's) the floor north of it. A wall across the room keeps its low part.
pub(super) fn near_wall_cut(eye: Vec3, head: Vec3) -> bool {
    eye.z > head.z + 0.5
}

/// A water vertex's colour: bright and see-through where it touches land (the shore band), deeper and darker out in the water.
/// `wet` says whether a cell (as a vertex's three neighbours) is water of this body.
/// How far (in tiles) the point `(px, pz)` of the water cell `(x, z)` is from the nearest land cell around it (a cell is a unit square on its
/// centre); a point beside a lake's bank is 0, one in the middle of a small pond is still a tile or more from any bank.
fn shore_distance(wet: impl Fn(i32, i32) -> bool, x: i32, z: i32, px: f32, pz: f32) -> f32 {
    let mut best = f32::MAX;
    for ox in -1..=1 {
        for oz in -1..=1 {
            if wet(x + ox, z + oz) {
                continue;
            }
            let (cx, cz) = ((x + ox) as f32, (z + oz) as f32);
            let (ddx, ddz) = (((px - cx).abs() - 0.5).max(0.), ((pz - cz).abs() - 0.5).max(0.));
            best = best.min((ddx * ddx + ddz * ddz).sqrt());
        }
    }
    best
}
/// A water vertex's colour from its distance to the bank: the body of the water, saturated blue-green, and a thin bright line of shallows
/// where it meets the land (the first 0.3 of a tile, fading out).
fn shore_tint(distance: f32) -> [f32; 4] {
    let t = (1. - distance / SHORE_WIDTH).clamp(0., 1.);
    let t = t * t * (3. - 2. * t);
    [1.0 + 1.1 * t, 1.0 + 1.0 * t, 1.0 + 0.8 * t, 0.9 - 0.25 * t]
}
/// The shore line's width in tiles, and how finely each water cell is cut so the line can be that thin.
const SHORE_WIDTH: f32 = 0.3;
const WATER_CUT: usize = 4;
/// The log line for water laid in the field's plain water material (never swapped to the pool or sea look) by one of the outdoor paths: None when it laid
/// none. One line per map and path when the map is built, so a picture's game log names which path drew a flat water square.
fn plain_water_line(map: &str, cells: usize, path: &str) -> Option<String> {
    (cells > 0).then(|| format!("plain water quads: {map}: {cells} cells via {path}"))
}
/// S-17: FireRed's water cells on a fitted map, one surface per pond at the pond's own level (the import measures it: one
/// rim below the lowest ground beside the pond), drawn with the water colour the field's blocks use; the banks are the
/// ground's faces (spawn_ground).
fn spawn_ponds(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, g: &models::Heights, map: &str) {
    spawn_pond_sheets(c, a, meshes, &g.ponds, map, "spawn_ponds");
}
/// berry-pond-flat-2: one surface per body of water, the shore line and the ripples included: the ponds of a height file (`spawn_ponds`) and the water of a map no
/// ground was made for (`own_water_bodies`).
fn spawn_pond_sheets(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, ponds: &[(f32, Vec<(i32, i32)>)], map: &str, path: &str) {
    if let Some(line) = plain_water_line(map, ponds.iter().map(|(_, cells)| cells.len()).sum(), path) {
        info!("{line}");
    }
    for (level, cells) in ponds {
        let (pos, local, idx) = pond_sheet_points(*level, cells);
        if idx.is_empty() {
            continue;
        }
        // One look for every still water: the sheet and its bed are made as the sea past a map's edge is (`made_water_meshes`, the sea's picture scale) and wear the made
        // water of `pond_water_donor(map)` (`outer_water_look`).
        spawn_made_water(c, a, meshes, pond_water_donor(map), made_water_meshes(pos, &local, idx), Transform::from_translation(origin()), None);
    }
}
/// berry-pond-flat-2: a pond's cells as a sheet at its level: two triangles a cell, the points as drawn and in the owner map's frame (what `made_water_meshes` takes).
fn pond_sheet_points(level: f32, cells: &[(i32, i32)]) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut pos, mut local, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for &(x, z) in cells {
        let first = pos.len() as u32;
        for (dx, dz) in [(-0.5f32, -0.5f32), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)] {
            pos.push([x as f32 + dx, level, z as f32 + dz]);
            local.push([x as f32 + dx, z as f32 + dz]);
        }
        idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    (pos, local, idx)
}
/// water-edge-unmade-maps: how far under the kit's grass the sheet of a pond of a map with no made files lies, as the made ponds' sheets lie under their land (-0.12).
const POND_SINK: f32 = 0.12;
/// The top of the kit's ground blocks (a block 0.04 thick centred at -0.015).
const KIT_GROUND_TOP: f32 = 0.005;
/// water-edge-unmade-maps, the foam ring: the made ponds' foam is a strip 0.15 a tile wide along the shore, its picture 0.69 a tile along it, v 0.15 at the shore to 0.85 inside
/// (read from every donor's `_foam.glb`). One strip a cell edge not shared with the body, just inside the edge at the sheet's level (+0.002 over it): four corners and their
/// picture coordinates, the first two on the shore line.
const FOAM_WIDTH: f32 = 0.15;
const FOAM_U_PER_TILE: f32 = 0.69;
fn pond_foam_strips(cells: &[(i32, i32)], level: f32) -> Vec<([[f32; 3]; 4], [[f32; 2]; 4])> {
    let body: std::collections::HashSet<(i32, i32)> = cells.iter().copied().collect();
    let mut out = Vec::new();
    for &(x, z) in cells {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if body.contains(&(x + dx, z + dz)) {
                continue;
            }
            let (cx, cz) = (x as f32 + dx as f32 * 0.5, z as f32 + dz as f32 * 0.5);
            let (ax, az) = (-(dz as f32) * 0.5, dx as f32 * 0.5);
            let (inx, inz) = (-(dx as f32) * FOAM_WIDTH, -(dz as f32) * FOAM_WIDTH);
            let y = level + 0.002;
            let along = |px: f32, pz: f32| (px * (dz != 0) as i32 as f32 + pz * (dx != 0) as i32 as f32) * FOAM_U_PER_TILE;
            let (p0, p1) = ((cx - ax, cz - az), (cx + ax, cz + az));
            out.push((
                [[p0.0, y, p0.1], [p1.0, y, p1.1], [p1.0 + inx, y, p1.1 + inz], [p0.0 + inx, y, p0.1 + inz]],
                [[along(p0.0, p0.1), 0.15], [along(p1.0, p1.1), 0.15], [along(p1.0, p1.1), 0.85], [along(p0.0, p0.1), 0.85]],
            ));
        }
    }
    out
}
/// The foam strips of a body as one mesh (`pond_foam_strips`), facing up.
fn pond_foam_mesh(cells: &[(i32, i32)], level: f32) -> Mesh {
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (q, t) in pond_foam_strips(cells, level) {
        let first = pos.len() as u32;
        pos.extend(q);
        uv.extend(t);
        idx.extend([first, first + 2, first + 1, first, first + 3, first + 2]);      // facing up
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}
/// The bank walls of a body as one mesh, each wall facing the water (`pond_bank_quads`), for the earth colour the kit's path has.
fn pond_bank_mesh(cells: &[(i32, i32)], top: f32, floor: f32) -> Mesh {
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for q in pond_bank_quads(cells, top, floor) {
        let (ex, ez) = (q[1][0] - q[0][0], q[1][2] - q[0][2]);
        let n = [-ez, 0.0, ex];      // into the water: the wall's left-to-right run turned a quarter
        let first = pos.len() as u32;
        for (k, p) in q.iter().enumerate() {
            pos.push(*p);
            nrm.push(n);
            uv.push([if k == 1 || k == 2 { 1.0 } else { 0.0 }, if k < 2 { 0.0 } else { 1.0 }]);
        }
        idx.extend([first, first + 2, first + 1, first, first + 3, first + 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}
/// water-edge-unmade-maps, first slice: the bank of a pond of a map with no made files (Berry Forest). Its sheet is one rectangle a cell laid flush with the kit's grass, so its
/// edge was a hard straight line with no bank. Each cell edge of a body that is not shared with another cell of the body is a wall from the ground's top down to the floor:
/// four corners `[[x, y, z]; 4]` (top left, top right, bottom right, bottom left looking at the wall from the water), in the map's frame, one quad per edge.
fn pond_bank_quads(cells: &[(i32, i32)], top: f32, floor: f32) -> Vec<[[f32; 3]; 4]> {
    let body: std::collections::HashSet<(i32, i32)> = cells.iter().copied().collect();
    let mut out = Vec::new();
    for &(x, z) in cells {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if body.contains(&(x + dx, z + dz)) {
                continue;
            }
            let (cx, cz) = (x as f32 + dx as f32 * 0.5, z as f32 + dz as f32 * 0.5);
            let (ax, az) = (-(dz as f32) * 0.5, dx as f32 * 0.5);
            out.push([[cx - ax, top, cz - az], [cx + ax, top, cz + az], [cx + ax, floor, cz + az], [cx - ax, floor, cz - az]]);
        }
    }
    out
}
/// berry-pond-flat-2: the map whose made water (`<map>_water.glb` and `_bed.glb`: waves, tint, the sand under it) a pond of `map` wears. A map with a made water of its own
/// wears it; a pond of a map with none wears the nearest made still water of its kind: a cave's pond (Seafoam B4F, Cerulean Cave B1F, the Icefall rooms, Navel Rock's
/// base, which have no wave pictures of their own) the cave water of Seafoam B3F or Cerulean Cave 1F, an outdoor pond (Berry Forest, the Safari Zone) the river of Route 22.
fn pond_water_donor(map: &str) -> &str {
    match map {
        "cerulean_cave_b1f" => "cerulean_cave_1f",
        "seafoam_islands_b4f" | "icefall_cave_entrance" | "icefall_cave_back" | "navel_rock_base" | "kindle_road_ember_spa" => "seafoam_islands_b3f",
        "route19" => "route20",      // sea-past-the-edge: Route 19 has a sea past its edge and the install makes no water sheet for it (route19_bed.glb only)
        "ssanne_exterior" => "vermilion",      // one-sea: Vermilion's dock, under the game's sheet, has no made water of its own
        "berry_forest" | "safari_zone_center" | "safari_zone_east" | "safari_zone_north" | "safari_zone_west" => "route22",
        other => other,
    }
}
/// 2.0.0: the water a zone's ponds wear: the map's own (or its donor's) where the install has the sheet, else the sea of Route 20 (the places FireRed has and the old
/// import made no water for: the Sevii Islands' routes and towns).
fn zone_water_donor<'a>(map: &'a str, scenes: &HashMap<String, Vec<String>>) -> &'a str {
    let donor = pond_water_donor(map);
    let made = scenes.get(donor).into_iter().flatten().any(|f| super::letsgo_material::water_file(f).is_some_and(|(m, _)| m == donor));
    if made { donor } else { "route20" }
}
/// berry-pond-flat-2: the water of an outdoor map the importer made no ground for (Berry Forest: no height file, so no pond and no sea of its own): its water cells in
/// bodies (4-joined), each one sheet level with the kit's ground blocks' top. Drawn cell by cell as thin blocks they were a flat dark square with the grid of the
/// cells in it and no ripples. A map with ground (`terrain`) or an indoor one has none: its water is drawn by the ponds of its height file, or is a floor.
fn own_water_bodies(m: &firered_native_prototype::Map, terrain: bool) -> Vec<(f32, Vec<(i32, i32)>)> {
    if terrain || m.indoor {
        return Vec::new();
    }
    let wet = |x: i32, z: i32| m.in_bounds(Cell(x, z)) && m.tiles[z as usize].as_bytes().get(x as usize) == Some(&b'W');
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for z in 0..m.height() as i32 {
        for x in 0..m.width() as i32 {
            if !wet(x, z) || !seen.insert((x, z)) {
                continue;
            }
            let mut body = vec![(x, z)];
            let mut i = 0;
            while i < body.len() {
                let (bx, bz) = body[i];
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if wet(bx + dx, bz + dz) && seen.insert((bx + dx, bz + dz)) {
                        body.push((bx + dx, bz + dz));
                    }
                }
                i += 1;
            }
            out.push((-POND_SINK, body));
        }
    }
    out
}
/// FILL-SEA-LOOK-1221: the sea past a map's edge wears the map's OWN water (the field material of its made `<map>_water.glb` sheet: waves, tint), laid on from the
/// sheet's own picture rate so no line shows at the join. Every made sheet runs its picture at 1/6 a tile, v turned (26 of 26 files of the 1.3.0 install).
const SEA_UV: f32 = 1. / 6.;
/// The sheet's vertex colour (its water alpha; the same on every vertex of every sheet).
const SEA_ALPHA: f32 = 0.898;
/// A laid sea's bed lies this far under its plane (`SEA_BED_UNDER` of the importer): the sand the water is seen over, so the sea past the edge is as dark as beside it.
const SEA_BED_UNDER: f32 = 0.3;
/// The sheet's picture coordinates of a point of the map's own frame.
fn sea_uv(x: f32, z: f32) -> [f32; 2] {
    [x * SEA_UV, -z * SEA_UV]
}
/// Marks the water laid past a map's edge (the sea sheet, or the bed under it): `outer_water_look` gives it the map's own made water when that is drawn.
#[derive(Component)]
pub(super) struct OuterWater {
    pub map: String,
    pub bed: bool,
}
/// water-edge-unmade-maps: the foam ring laid round a pond of a map with no made files; `outer_water_look` gives it the donor's foam look (hidden until then).
#[derive(Component)]
pub(super) struct OuterFoam {
    pub map: String,
}
/// The sea sheet and its bed as meshes: `pos` as drawn, `local` the same points in the owner map's frame (the picture's coordinates).
fn made_water_meshes(pos: Vec<[f32; 3]>, local: &[[f32; 2]], idx: Vec<u32>) -> (Mesh, Mesh) {
    let n = pos.len();
    let sea = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, local.iter().map(|p| sea_uv(p[0], p[1])).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1., 1., 1., SEA_ALPHA]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_indices(Indices::U32(idx.clone()));
    let bed = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, local.to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.iter().map(|p| [p[0], p[1] - SEA_BED_UNDER, p[2]]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_indices(Indices::U32(idx));
    (sea, bed)
}
/// Lays the sea sheet and its bed of `map`: the sheet in the plain water colour until the map's own made water is drawn (`outer_water_look`, which
/// swaps it; a map with none keeps the colour), the bed hidden until then.
#[track_caller]
fn spawn_made_water(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, map: &str, (sea, bed): (Mesh, Mesh), at: Transform, parent: Option<Entity>) {
    // the caller's line, not this helper's: it says which water this is
    let from = SpawnedAt(std::panic::Location::caller());
    let mut one = |mesh: Mesh, material: Handle<StandardMaterial>, bed_: bool| {
        let mut e = c.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), at, NotShadowCaster, OuterWater { map: map.to_string(), bed: bed_ }));
        if parent.is_some() {
            e.insert((Geometry, MapPiece(0)));
        } else {
            e.insert(geo());
        }
        if bed_ {
            e.insert(Visibility::Hidden);
        }
        e.insert(from);
        let id = e.id();
        if let Some(p) = parent {
            c.entity(p).add_child(id);
        }
    };
    one(sea, a.colors[WATER].clone(), false);
    one(bed, a.colors[GRASS].clone(), true);
}
/// The far ground is made cell by cell this far round the maps drawn (`world_fill::border_cells_to`), then in long strips.
const FAR_BAND: i32 = 56;
/// sea-past-the-edge: how far past the maps in view the sea goes (tiles): where it ended short, it ended in a straight line with the sky beyond it.
const SEA_OUTER_TO: f32 = 600.0;
/// How far back up a face (tiles) the terrace's top is sampled, to hang the cliff picture from it.
const CLIFF_BACK: f32 = 0.75;
/// The cliff picture's v at height `y` on a face whose terrace top is `top`: one picture per ledge step (FireRed's drop, half a tile), the moss
/// band at the top and the foot at the bottom, whatever height the map stands at (the picture was tiled by world height, so its band fell
/// anywhere on a face). A taller face repeats the picture downward.
pub(crate) fn cliff_v(top: f32, y: f32) -> f32 {
    (top - y).max(0.) / CLIFF_STEP
}
/// FireRed's ledge: one step of half a tile.
const CLIFF_STEP: f32 = 0.5;
/// The least fall across a ledge, in tiles, for which a lip is drawn on the drawn ground.
const LIP_MIN_DROP: f32 = 0.2;
/// The floor of a map drawn by its own ground (`spawn_floor`), for the tile rows from `first_row` on, as one mesh: it stops after
/// the row in which `until` passes and gives the next row (past the last row when done). One height per tile corner (the lowest
/// ground within a tile of it) is shared by the four quads round it, so the floor has no steps to see through; a row works out the
/// corners of its two lines once, not four times.
fn floor_rows(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, sea: bool, first_row: i32, until: Option<std::time::Instant>) -> i32 {
    const UNDER: f32 = 0.35;
    let _slow = Slow::new("floor_rows");
    let (w, h) = (m.width() as i32, m.height() as i32);
    // One picture for the sheet (`made_look`), its corners under the map's sea where it has one.
    let mut meshes_of: [(Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>); 2] = Default::default();
    let cave = m.map_type == "MAP_TYPE_UNDERGROUND";
    let under_sea = if sea { g.water_top.values().copied().reduce(f32::min) } else { None };
    let at = |x: f32, z: f32| g.at(x.clamp(-0.5, w as f32 - 0.5), z.clamp(-0.5, h as f32 - 0.5));
    // A corner is the lowest of the 5 x 5 points half a tile apart round it, and a point is shared by about six corners: each
    // point of the half-tile lattice (u, v) = (2x - 3 + k, 2z - 3 + l) is read once, a row of them at a time, instead of once for
    // every corner that takes it (the same heights, the same lowest, a sixth of the reads).
    let u0 = -3;
    let across = (2 * w + 5) as usize;
    let lattice = std::cell::RefCell::new(std::collections::HashMap::<i32, Vec<f32>>::new());
    let line = |z: i32| {
        let mut rows = lattice.borrow_mut();
        for l in 0..=4 {
            rows.entry(2 * z - 3 + l).or_insert_with(|| (0..across).map(|i| at((u0 + i as i32) as f32 * 0.5, (2 * z - 3 + l) as f32 * 0.5)).collect());
        }
        (0..=w)
            .map(|x| {
                let mut low = f32::MAX;
                for l in 0..=4 {
                    let row = &rows[&(2 * z - 3 + l)];
                    for k in 0..=4 {
                        low = low.min(row[(2 * x - 3 + k - u0) as usize]);
                    }
                }
                low - UNDER
            })
            .collect::<Vec<f32>>()
    };
    let mut next = h;
    let mut upper = line(first_row);
    for z in first_row..h {
        let lower = line(z + 1);
        for x in 0..w {
            let i = x as usize;
            let (pos, uv, idx) = &mut meshes_of[made_look(Surface::Sheet, cave)];
            let first = pos.len() as u32;
            for (dx, dz) in [(0, 0), (0, 1), (1, 1), (1, 0)] {
                let y = sheet_corner(if dz == 0 { upper[i + dx as usize] } else { lower[i + dx as usize] }, under_sea);
                pos.push([(x + dx) as f32 - 0.5, y, (z + dz) as f32 - 0.5]);
                uv.push([(x + dx) as f32, (z + dz) as f32]);
            }
            idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
        upper = lower;
        if until.is_some_and(|u| std::time::Instant::now() >= u) {
            next = z + 1;
            break;
        }
    }
    for (picture, (pos, uv, idx)) in meshes_of.into_iter().enumerate() {
        if idx.is_empty() {
            continue;
        }
        let n = pos.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx));
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(look_material(a, picture)), Transform::from_translation(origin()), NotShadowCaster));
    }
    next
}
/// How far under the lowest ground of the height map (or its lowest water, `Heights::floor_level`) the flat WR-9 floor lies (a pond's bed is about two tiles down).
const FLAT_FLOOR_DEPTH: f32 = 2.5;
/// The height of the flat WR-9 floor. Under the border fill's water (a river's end past the map's edge, `fill_kind` Sea) the sheet ends below the water, never in it:
/// `floor_level` is the map's lowest ground or water, and the sheet lies `FLAT_FLOOR_DEPTH` under that, so every water surface is above it.
fn flat_floor_y(floor_level: f32) -> f32 {
    floor_level - FLAT_FLOOR_DEPTH
}
fn spawn_floor(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, g: &models::Heights, own: bool, beyond: &dyn Fn(f32, f32) -> Option<f32>, scenery_sea: &[String], wet: bool) {
    /// Under ground the game draws itself: how far under its lowest corner in each tile.
    const UNDER: f32 = 0.35;
    if own {
        let h = m.height() as i32;
        let mut row = 0;
        while row < h {
            row = floor_rows(c, a, meshes, m, g, wet || !scenery_sea.is_empty(), row, None);
        }
        return;
    }
    // BUG-1a1549b5: under the map's lowest water too (`floor_level`), not its ground's alone.
    let y = flat_floor_y(g.floor_level());
    let (mut points, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<u32>::new());
    for [x0, x1, z0, z1] in [floor_rect(m.width(), m.height())] {
        let first = points.len() as u32;
        points.extend([[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]]);
        idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, points.iter().map(|p| [p[0], p[2]]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(idx));
    c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(look_material(a, made_look(Surface::Sheet, m.map_type == "MAP_TYPE_UNDERGROUND"))), Transform::from_translation(origin()), NotShadowCaster));
}
/// BUG-7ea60fd9 (F2 of one far ground): a floor keeps to its map's own cells; past the edge the land and the sea are the far ground's. (x0, x1, z0, z1).
fn floor_rect(width: usize, height: usize) -> [f32; 4] {
    [-0.5, width as f32 - 0.5, -0.5, height as f32 - 0.5]
}
/// WR-2, WR-3: a blocked cell that nothing drawn shows gets what blocks it in FireRed (world_fill::fillers):
/// undergrowth joined to its row, the place's fence, or its signpost, standing on the ground.
fn spawn_fillers(c: &mut Commands, a: &Art, m: &firered_native_prototype::Map, g: Option<&models::Heights>, kit_pass: bool, bodies: &[Cell], model_signs: &[Cell]) {
    use super::world_fill::Filler;
    let trees: Vec<Vec2> = g.map(|g| g.trees.clone()).unwrap_or_default();
    // BL-3283: a building the kit draws behind a door covers its cells.
    let cover = |x: i32, z: i32| if bodies.contains(&Cell(x, z)) { 1. } else { g.map_or(0., |g| g.covered(x, z)) };
    let ground = |x: f32, z: f32| g.map_or(0., |g| g.at(x, z));
    // The buildings' drawn boxes: the area's own (the import measures them), or the kit's house and lab props.
    let boxes: Vec<[f32; 4]> = match g {
        Some(g) if !g.buildings.is_empty() => g.buildings.clone(),
        _ => m.props.iter().filter(|p| ["house", "lab"].contains(&p.kind.as_str()))
            .map(|p| [p.at.0 as f32 - 0.5, (p.at.0 + p.size.0) as f32 - 0.5, p.at.1 as f32 - 0.5, (p.at.1 + p.size.1) as f32 - 0.5]).collect(),
    };
    // SF-6, S-15: where the import fills the blocking cells its models leave bare with the area's own Let's Go things (the
    // map's fills scene) it marks those cells covered, so no kit piece stands there; a blocking cell that no fill fits
    // (the import dropped it) is never left bare: the game's own filler stands on it, like on any map dressed with the kit.
    // A kit tree stands over its block's blocked tree cells wherever the kit dresses the map (spawn_map_blocks).
    let filled = super::world_fill::fillers(m, &cover, kit_pass, &trees, kit_pass, 1 + a.kit_trees_more.len());
    // A cave mouth's box holds the rock the filler stands in: the filler keeps clear of the mouth's opening instead (world_fill::filler_boxes).
    let filler_boxes = super::world_fill::filler_boxes(m, &boxes);
    // BL-3264: and the game's signpost on every FireRed signpost nothing else draws (the cells are drawn where kit_pass).
    let posts = super::world_fill::bare_signposts(m, model_signs, kit_pass, &filled);
    for (cell, kind) in filled.into_iter().chain(posts.into_iter().map(|c| (c, Filler::Sign))) {
        let (x, z) = (cell.0 as f32, cell.1 as f32);
        let at = Vec3::new(x, ground(x, z), z);
        match kind {
            Filler::Stone => {
                c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(a.kit_stone.clone()),
                    Transform::from_translation(at + Vec3::Y * (super::world_fill::KIT_BLOCK_HIGH / 2.) + origin())
                        .with_scale(Vec3::new(0.98, super::world_fill::KIT_BLOCK_HIGH, 0.98))));
            }
            Filler::Bush => {
                let seed = (cell.0 * 29 + cell.1 * 13).unsigned_abs() as usize;
                // M1: clear of every building (world_fill::bush_spot).
                let cave = super::world_fill::is_cave(m);
                let (bx, bz, size) = super::world_fill::bush_spot(cell, &filler_boxes, cave, &|c| super::world_fill::open_side(m, c));
                let at = Vec3::new(bx, ground(bx, bz), bz);
                // A cave keeps its released look (world_fill::CAVE_BUSH_SCALE); elsewhere Let's Go's small tree at 0.48: about a tile
                // across, so neighbours meet and none leaves its cell.
                let scale = if cave { super::world_fill::CAVE_BUSH_SCALE } else { super::world_fill::BUSH_SCALE };
                piece(c, &a.kit_bush, at, seed, scale * size, 0.01);
            }
            // FireRed's round bush fills its own cell: the kit's bush on the cell, full size, never shoved (world_fill::Filler::RoundBush).
            Filler::RoundBush => {
                let seed = (cell.0 * 29 + cell.1 * 13).unsigned_abs() as usize;
                piece(c, &a.kit_bush, at, seed, super::world_fill::BUSH_SCALE, 0.01);
            }
            Filler::Fence { along_x } => {
                if let Some((fence, len)) = &a.kit_fence {
                    let turn = if along_x { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) };
                    spawn_scene(c, fence, (geo(), Transform::from_translation(at + origin()).with_rotation(turn).with_scale(Vec3::new(1. / len.max(0.1), 1., 1.))));
                }
            }
            Filler::Sign => {
                if let Some(sign) = &a.kit_signpost {
                    spawn_scene(c, sign, (geo(), Transform::from_translation(at + origin())));
                }
            }
        }
    }
}
/// stills11-caves-no-exits: on a map the kit alone draws, Let's Go's cave ladder on each of FireRed's ladder cells, and Let's Go's cave mouth
/// set in the rock cell of each cave door and of each arrow-warp way out of a cave (world_fill::kit_pieces), its opening on the face one crosses walking in,
/// facing the cell one comes from, at Let's Go's own size. An import from before the kit had them draws neither.
fn spawn_kit_cave_ways(c: &mut Commands, a: &Art, m: &firered_native_prototype::Map, ground: Option<&models::Heights>) {
    use super::world_fill::CaveWayKind;
    // BUG-c4a18854: a cave mouth is a cave's; a way out of a map that is no cave is its path (world_fill::kit_pieces).
    for w in super::world_fill::kit_pieces(m) {
        match w.kind {
            CaveWayKind::Ladder => {
                // sevii-cave-slabs: the cell is an open shaft (the ground is not drawn over it, `spawn_ground_rows`): dark sides and bottom, and the ladder
                // stands in it at Let's Go's own place against the hole's far edge (world_fill::ladder_stand), its foot below the floor.
                let (x, z) = (w.cell.0 as f32, w.cell.1 as f32);
                let y = ground.map_or(0., |g| g.at(x, z));
                let shaft = super::world_fill::is_cave(m);
                let depth = super::world_fill::SHAFT_DEPTH;
                if shaft {
                    block(c, a, Vec3::new(x, y - depth, z), Vec3::new(1., 0.05, 1.), DARK);
                }
                for (at, size) in [
                    (Vec3::new(x, y - depth / 2., z - 0.5), Vec3::new(1., depth, 0.02)),
                    (Vec3::new(x, y - depth / 2., z + 0.5), Vec3::new(1., depth, 0.02)),
                    (Vec3::new(x - 0.5, y - depth / 2., z), Vec3::new(0.02, depth, 1.)),
                    (Vec3::new(x + 0.5, y - depth / 2., z), Vec3::new(0.02, depth, 1.)),
                ].into_iter().filter(|_| shaft) {
                    block(c, a, at, size, DARK);
                }
                if let Some((ladder, size)) = &a.kit_ladder {
                    let (dx, dz) = super::world_fill::ladder_stand(size.x, size.z);
                    let t = Transform::from_translation(Vec3::new(x + dx, y - if shaft { super::world_fill::LADDER_FOOT } else { 0. }, z + dz) + origin()).with_rotation(Quat::from_rotation_y(super::world_fill::LADDER_TURN));
                    spawn_scene(c, ladder, (geo(), t));
                }
            }
            CaveWayKind::Mouth(into) => {
                if let Some((mouth, size)) = &a.kit_cave_mouth {
                    // The face crossed walking in, and the piece behind it: Let's Go's mouth opens towards +z (its door opens 'down').
                    let (fx, fz) = (w.cell.0 as f32 - into.0 as f32 / 2., w.cell.1 as f32 - into.1 as f32 / 2.);
                    let y = ground.map_or(0., |g| g.at(w.warp.0 as f32, w.warp.1 as f32));
                    let back = Vec3::new(into.0 as f32, 0., into.1 as f32) * (size.z / 2.);
                    let turn = Quat::from_rotation_y((-(into.0 as f32)).atan2(-(into.1 as f32)));
                    spawn_scene(c, mouth, (geo(), Transform::from_translation(Vec3::new(fx, y, fz) + back + origin()).with_rotation(turn)));
                }
            }
        }
    }
}
/// BL-3283: the cells of the buildings behind the doors the kit draws on this map (world_fill::building_body).
fn door_bodies(m: &firered_native_prototype::Map, world: &firered_native_prototype::World, drawn: &[Cell]) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    for d in super::world_fill::drawn_doors(m, &|id| world.map(id).indoor, drawn) {
        for c in super::world_fill::building_body(m, &d) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}
/// WR-10, WR-11 (W2): on a map dressed with kit pieces, every row of the kit's door table (world_fill::kit_doors) is
/// drawn on the face of its entry tile the player crosses walking in: a door frame (two posts and a lintel) round a
/// door (FireRed's MB_WARP_DOOR) or a dark opening (an open doorway), facing the tile the player comes from.
/// The rows of the kit's door table the kit draws on a map it dresses: every row no Let's Go building stands on (SF-4: an entry a Let's Go
/// building stands on has that building's own door), and the robbed house's hole wherever it is.
fn kit_map_doors(m: &firered_native_prototype::Map, world: &firered_native_prototype::World, drawn: &[Cell]) -> Vec<super::world_fill::KitDoor> {
    let mut doors = super::world_fill::drawn_doors(m, &|id| world.map(id).indoor, drawn);
    // #532 follow-up: the robbed house's hole is drawn even where a Let's Go house stands on its warp: that model's back wall is whole there
    // (the stills show a plain wall), so the kit's ragged hole and a dark opening are set over it.
    for d in super::world_fill::kit_doors(m, &|id| world.map(id).indoor) {
        if firered_native_prototype::rooms::is_broken_wall_warp(world, m, d.cell) && !doors.iter().any(|x| x.cell == d.cell) {
            doors.push(d);
        }
    }
    doors
}
/// The kit's doors `doors` (`kit_map_doors` on a map the kit dresses, `world_fill::doorless_rows` on one drawn from Let's Go scenery) and the
/// buildings behind them (`bodies`).
fn spawn_kit_doors(c: &mut Commands, a: &Art, m: &firered_native_prototype::Map, world: &firered_native_prototype::World, ground: Option<&models::Heights>, doors: Vec<super::world_fill::KitDoor>, bodies: &[Cell]) {
    use super::world_fill::BODY_HIGH;
    /// The opening's width and height, the frame's post and lintel (tiles).
    const WIDE: f32 = 0.8;
    const HIGH: f32 = 1.1;
    const POST: f32 = 0.1;
    const DEEP: f32 = 0.16;
    // BL-3283: the building the door is in, over the blocked cells behind its face (the area's trees, which the import
    // leaves off these cells, never stand through it).
    for &cell in bodies {
        let y = ground.map_or(0., |g| g.at(cell.0 as f32, cell.1 as f32));
        c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(a.kit_stone.clone()),
            Transform::from_translation(Vec3::new(cell.0 as f32, y + BODY_HIGH / 2., cell.1 as f32) + origin()).with_scale(Vec3::new(1., BODY_HIGH, 1.))));
    }
    // WR-16: an open entry tile is the building's porch: a wall of the building's height on each free side face
    // (world_fill::porch_walls), from the building's face to the doorway, inside the tile's edge.
    const THICK: f32 = 0.12;
    for (cell, side) in super::world_fill::porch_walls(m, &doors) {
        let high = super::world_fill::KIT_BLOCK_HIGH;
        let (x, z) = (cell.0 as f32 + side.0 as f32 * (0.5 - THICK / 2.), cell.1 as f32 + side.1 as f32 * (0.5 - THICK / 2.));
        let y = ground.map_or(0., |g| g.at(x, z));
        let scale = if side.0 != 0 { Vec3::new(THICK, high, 1.) } else { Vec3::new(1., high, THICK) };
        c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(a.kit_stone.clone()),
            Transform::from_translation(Vec3::new(x, y + high / 2., z) + origin()).with_scale(scale)));
    }
    for d in doors {
        let (fx, fz) = d.face;
        let y = ground.map_or(0., |g| g.at(fx, fz));
        // Out of the building towards the player, and along the face.
        let out = Vec3::new(-d.into.0 as f32, 0., -d.into.1 as f32);
        let along = Vec3::new(out.z.abs(), 0., out.x.abs());
        // A box `w` along the face, `h` high and `t` deep, its back on the face pushed out by `off`.
        let size = |w: f32, h: f32, t: f32| along * w + Vec3::Y * h + (Vec3::ONE - along - Vec3::Y) * t;
        let at = |side: f32, up: f32, off: f32| Vec3::new(fx, y, fz) + along * side + Vec3::Y * up + out * off;
        // As wide as the doorway: a gate two or three tiles wide is one opening (WR-17).
        let wide = WIDE + (d.span.len() as f32 - 1.);
        // A warp FireRed's story broke through a wall (the robbed house's back, Cerulean) is a hole, not a door: three cells of ragged stone, as the
        // room inside draws them, and the way through open between them and the ground (rooms::BROKEN_WALL_HEIGHTS).
        if firered_native_prototype::rooms::is_broken_wall_warp(world, m, d.cell) {
            // The gap: over a whole wall behind it (a Let's Go house's), the dark of the room shows between the rubble and the lintel-high stones at the sides.
            let low = firered_native_prototype::rooms::BROKEN_WALL_HEIGHTS[1];
            block(c, a, at(0., (low + HIGH) / 2., 0.03), size(1., HIGH - low, 0.04), DARK);
            for (k, h) in firered_native_prototype::rooms::BROKEN_WALL_HEIGHTS.into_iter().enumerate() {
                block(c, a, at(k as f32 - 1., h / 2., 0.15), size(1., h, 0.3), STONE);
            }
            continue;
        }
        let fill = if d.door { WOOD } else { DARK };
        block(c, a, at(0., HIGH / 2., 0.02), size(wide, HIGH, 0.04), DARK);
        if d.door {
            block(c, a, at(0., HIGH / 2. - 0.03, 0.05), size(wide - 0.16, HIGH - 0.1, 0.03), fill);
            block(c, a, at(0.2, HIGH * 0.48, 0.08), Vec3::splat(0.07), GOLD);
        }
        for side in [-1., 1.] {
            block(c, a, at(side * (wide + POST) / 2., (HIGH + POST) / 2., DEEP / 2.), size(POST, HIGH + POST, DEEP), BARK);
        }
        block(c, a, at(0., HIGH + POST / 2., DEEP / 2.), size(wide + 2. * POST, POST, DEEP), BARK);
    }
}
/// vp-ledge-end (D-1273, G11): how far (in tiles) a ledge lip takes to grow from nothing to its full round at each end of a drawn stretch.
const LIP_TAPER: f32 = 0.25;
/// The size of the lip's round at each sample along a stretch (1.0 whole, 0.0 a point on the edge): `shown[k]` is whether the lip is drawn at sample k,
/// samples `step` apart. A lip is a half tube with open ends; where it stops (the end of a ledge run, or where the ground no longer falls across the
/// ledge) it was cut off square and its open round showed as a twisted flap beside the cliff's straight end (Route 1 (11,20)). Each end of a drawn
/// stretch now ends in a point and grows to the whole round over `LIP_TAPER`.
fn lip_taper(shown: &[bool], step: f32) -> Vec<f32> {
    let n = shown.len();
    (0..n)
        .map(|k| {
            if !shown[k] {
                return 0.0;
            }
            // Samples from k to the end of its drawn stretch on each side: the array's end is itself an end (k = 0 is a point); an undrawn
            // neighbour at j makes the sample next to it the end (the segment between them is not drawn).
            let left = (0..k).rev().find(|&j| !shown[j]).map_or(k, |j| k - j - 1);
            let right = (k + 1..n).find(|&j| !shown[j]).map_or(n - 1 - k, |j| j - k - 1);
            ((left.min(right) as f32 * step) / LIP_TAPER).min(1.0)
        })
        .collect()
}
/// WR-5, WR-6, the cut's section 3 (BL-3121): a light rounded lip along every ledge's upper edge on its drop side,
/// whichever way it drops (read from the cell's behaviour code), from the run's first cell to its last, on the high
/// side just above the drop, so a ledge reads from above and from every side. `front`: how far toward the drop from
/// the run's centre line the drop is (half a tile where the ground itself steps down; the ridge's jump edge on a map
/// dressed with the kit alone); `inset`: how far short of a run's ends the lip stops (where a ridge slopes down);
/// `min_drop`: the lip is drawn only where the ground really falls at least this far across the ledge (a ledge
/// FireRed has and the drawn ground has no face under stays without a lip).
fn spawn_ledge_lips(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, top: &dyn Fn(f32, f32) -> f32, tint: &dyn Fn(f32, f32) -> [f32; 3], front: f32, inset: f32, min_drop: f32, covered: &std::collections::HashSet<(i32, i32)>) {
    const R: f32 = 0.09;
    const RING: usize = 7;
    const STEP: f32 = 0.125;
    let (mut pos, mut nrm, mut uv, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    // The lip wears the ground's own tint (the grass beside it), vertex by vertex.
    let mut colour = Vec::<[f32; 4]>::new();
    for run in super::world_fill::ledge_runs(m) {
        // In the run's own frame: u along it, v toward the drop. The lip sits on the high side, its outer face over
        // the drop; a mirrored frame (a north or an east drop) turns its triangles round.
        let (al, d) = (run.along(), run.drop);
        let (al, d) = (Vec3::new(al.0 as f32, 0., al.1 as f32), Vec3::new(d.0 as f32, 0., d.1 as f32));
        let line = run.row as f32 * if run.drop.1 != 0 { Vec3::Z } else { Vec3::X };
        let edge = front;
        let vc = edge - R * 0.7;
        let (u0, u1) = (run.from as f32 - 0.5 + inset, run.to as f32 + 0.5 - inset);
        if u1 <= u0 {
            continue;
        }
        let at = |u: f32, v: f32| line + al * u + d * v;
        let mirrored = run.along().0 * run.drop.1 - run.along().1 * run.drop.0 < 0;
        let n = ((u1 - u0) / STEP).round().max(1.) as usize;
        let first = pos.len() as u32;
        let mut shown = Vec::with_capacity(n + 1);
        for k in 0..=n {
            let u = u0 + (u1 - u0) * k as f32 / n as f32;
            let back = at(u, edge - 0.2);
            let low = at(u, edge + 0.3);
            // ONE bank per ledge row: where Let's Go's own bank is the drop (`covered`), the game's lip is left out; a point ends it at the cell's edge.
            let lip_cell = super::world_fill::run_cell_at(&run, u);
            shown.push(!covered.contains(&lip_cell) && (min_drop <= 0. || top(back.x, back.z) - top(low.x, low.z) >= min_drop));
        }
        // vp-ledge-end: the lip is a half tube with open ends; it ends in a point where its drawn stretch ends.
        let taper = lip_taper(&shown, (u1 - u0) / n as f32);
        for k in 0..=n {
            let u = u0 + (u1 - u0) * k as f32 / n as f32;
            let back = at(u, edge - 0.2);
            let y = top(back.x, back.z);
            let rad = R * taper[k];
            // Half a ring from over the drop round the top to over the high ground.
            for r in 0..RING {
                let t = std::f32::consts::PI * r as f32 / (RING - 1) as f32;
                let (sv, sy) = (t.cos(), t.sin());
                let q = at(u, vc + sv * rad);
                pos.push([q.x, y + sy * rad * 0.8, q.z]);
                nrm.push((Vec3::Y * sy + d * sv).normalize().to_array());
                uv.push([q.x, q.z]);
                let t = tint(q.x, q.z);
                colour.push([t[0], t[1], t[2], 1.]);
            }
        }
        for k in 0..n as u32 {
            if !(shown[k as usize] && shown[k as usize + 1]) {
                continue;
            }
            for r in 0..(RING - 1) as u32 {
                let a0 = first + k * RING as u32 + r;
                let b0 = a0 + RING as u32;
                if mirrored {
                    idx.extend([a0, a0 + 1, b0, a0 + 1, b0 + 1, b0]);
                } else {
                    idx.extend([a0, b0, a0 + 1, a0 + 1, b0, b0 + 1]);
                }
            }
        }
    }
    if idx.is_empty() {
        return;
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colour)
        .with_inserted_indices(Indices::U32(idx));
    c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_lip.clone()), Transform::from_translation(origin())));
}
/// S2 (SW-5): the world never ends in view. Outside every map in view, out to `FILL` tiles from the nearest,
/// FireRed's border pattern of that map is drawn: the ground at the height of the map's edge, and its tree
/// blocks as trees (Let's Go's kinds with the kit). The pattern repeats from the map's own corner, as in
/// FireRed.
#[allow(clippy::too_many_arguments)]
fn spawn_border_fill(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, world: &firered_native_prototype::World, maps: &[(String, Vec3)], around: &[(String, Vec3)], scenery: &models::Scenery, preferences: &Preferences, kit: &models::Kit, trees: &mut Vec<TreeSpec>) {
    let kit_on = kit.ready && preferences.letsgo_scenery;
    ORIGIN.with(|v| v.set(Vec3::ZERO));
    let cells = fill_cells(world, maps, around, scenery, preferences, a.kit_trees_more.len());
    let mut fill = FillMesh::default();
    let mut loose = |y: f32, tx: f32, tz: f32| {
        ORIGIN.with(|v| v.set(Vec3::Y * y));
        super::presentation::tree(c, a, tx, tz);
        ORIGIN.with(|v| v.set(Vec3::ZERO));
    };
    let kinds = if kit_on { Some((&a.kit_tree, &a.kit_trees_more[..])) } else { None };
    fill_rows(&mut fill, &cells, 0, None, world, around, scenery, preferences, kinds, trees, &mut loose);
    if let Some((owner, pair)) = view_sea(world, around, scenery, preferences) {
        spawn_made_water(c, a, meshes, &owner, pair, Transform::default(), None);
    }
    for (deep, look) in [(false, LOOK_STRIP), (true, LOOK_STONE)] {
        if let Some(mesh) = fill.face_mesh(deep) {
            let material = if kit_on { look_material(a, look) } else { a.colors[GRASS].clone() };
            c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::default()));
        }
    }
    for (label, mesh) in fill.lawn_meshes() {
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_grass.clone()), Transform::default(), FarLawn(label)));
    }
    if let Some(mesh) = fill.mesh() {
        let material = if kit_on { a.kit_grass.clone() } else { a.colors[GRASS].clone() };
        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::default()));
    }
}
/// one-sea (BUG-18d92d0a): the one sheet of sea of a view and its bed (`one_sea`), with the map whose made water it wears: over the cells each map's `sea`
/// key names and past the edges of those it calls open, in the view's frame. The import alone decides which water is the sea; the game reads the key.
/// None where no map of the view has one.
fn view_sea(world: &firered_native_prototype::World, around: &[(String, Vec3)], scenery: &models::Scenery, preferences: &Preferences) -> Option<(String, (Mesh, Mesh))> {
    let on = preferences.letsgo_scenery;
    let level = around.iter().find_map(|(id, _)| scenery.sea(on, id).map(|s| s.level + scenery.scene_level(id)))?;
    let wet: Vec<Box<dyn Fn(i32, i32) -> bool + '_>> = around
        .iter()
        .map(|(id, _)| {
            let key = scenery.sea(on, id);
            Box::new(move |x: i32, z: i32| key.is_some_and(|k| k.cells.contains(&(x, z)))) as Box<dyn Fn(i32, i32) -> bool + '_>
        })
        .collect();
    let maps: Vec<one_sea::SeaMap> = around
        .iter()
        .zip(&wet)
        .map(|((id, o), wet)| {
            let m = world.map(id);
            let open = scenery.sea(on, id).is_some_and(|s| s.open);
            one_sea::SeaMap { at: (o.x.round() as i32, o.z.round() as i32), w: m.width() as i32, h: m.height() as i32, open, wet: wet.as_ref() }
        })
        .collect();
    let (pos, idx) = one_sea::one_sea(&maps, SEA_OUTER_TO as i32, level);
    if idx.is_empty() {
        return None;
    }
    // the picture's coordinates are the world's place in the view's frame: it runs on across every map border
    let local: Vec<[f32; 2]> = pos.iter().map(|p| [p[0], p[2]]).collect();
    let donor = maps.iter().zip(around).find(|(m, _)| m.open).map(|(_, (id, _))| id)
        .or_else(|| around.iter().map(|(id, _)| id).find(|id| scenery.sea(on, id).is_some()))?;
    Some((pond_water_donor(donor).to_string(), made_water_meshes(pos, &local, idx)))
}
/// The cells of the border fill around `maps` (in view, with the ring `around`), in their frame (`world_fill::border_cells`).
fn fill_cells(world: &firered_native_prototype::World, maps: &[(String, Vec3)], around: &[(String, Vec3)], scenery: &models::Scenery, preferences: &Preferences, more_kinds: usize) -> Vec<super::world_fill::FillCell> {
    // Beside a map drawn by Let's Go's own area model (Pallet Town), the model has land of its own past the
    // edge: the fill lies a little lower, without trees, and shows only where the model has none.
    let modelled = |id: &str| fill_modelled(scenery, preferences, id);
    let drawn: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
    super::world_fill::border_cells_to(world, &drawn, around, &modelled, 1 + more_kinds, FAR_BAND)
}
fn fill_modelled(scenery: &models::Scenery, preferences: &Preferences, id: &str) -> bool {
    preferences.letsgo_scenery && scenery.scenes.contains_key(id) && !scenery.own_ground.contains(id)
}
/// The border fill's ground, as it is made: four corners and two triangles a cell.
#[derive(Default)]
struct FillMesh {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
    /// BUG-7ea60fd9, one far ground (`far_land`): what every cell of the fill is (the sea at its height, lawn, a tree on lawn), the lattice's height at each
    /// corner asked so far, and the shore faces between the far land and the far sea.
    far: std::collections::HashMap<(i32, i32), super::far_land::Kind>,
    heights: std::collections::HashMap<(i32, i32), f32>,
    faces: Vec<[[f32; 3]; 4]>,
    /// F3: the far lawn that wears its owner's own lawn picture, apart for each picture.
    lawns: Vec<LawnPart>,
}
/// F3 (BUG-7ea60fd9): the far land that wears one map's lawn: the picture's asset label and the quads.
#[derive(Default)]
struct LawnPart {
    label: String,
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
/// A mesh of far lawn that takes its owner's picture once it is asked for (`far_lawn_look`).
#[derive(Component)]
pub(super) struct FarLawn(String);
pub(super) fn far_lawn_look(mut c: Commands, server: Res<AssetServer>, laid: Query<(Entity, &FarLawn), Added<FarLawn>>) {
    for (entity, lawn) in &laid {
        c.entity(entity).try_insert(MeshMaterial3d(server.load::<StandardMaterial>(lawn.0.clone())));
    }
}
/// What one cell of the border fill is made of (BUG-5d7e1a40).
#[derive(Clone, Copy, Debug, PartialEq)]
enum FillKind {
    /// Nothing: the sea past this edge is drawn by the import (V-1, harbours and the Sevii maps).
    Skip,
    Grass,
    /// Sea, at this height: FireRed's border block here is water and the map has a sea level.
    Sea(f32),
}
/// The kind of a fill cell: `sea_edges` (the sides of the owner the import draws the sea past) skip it; a cell whose border block is water is sea at
/// `sea_level` (the owner's, None where it draws no water it knows of, or the Let's Go scenery is off: then grass as before); else grass.
fn fill_kind(cell: &super::world_fill::FillCell, sea_edges: &[String], (w, h): (i32, i32), sea_level: Option<f32>) -> FillKind {
    let (lx, lz) = cell.local;
    if sea_edges.iter().any(|d| match d.as_str() { "up" => lz < 0, "down" => lz >= h, "left" => lx < 0, "right" => lx >= w, _ => false }) {
        return FillKind::Skip;
    }
    match (cell.sea, sea_level) {
        (true, Some(level)) => FillKind::Sea(level),
        _ => FillKind::Grass,
    }
}
impl FillMesh {
    /// One quad of far land (corners in the fill's order), on its owner's lawn where it has one (`lawn`: label, repeats a tile), else the kit's grass.
    fn land(&mut self, corners: [[f32; 3]; 4], lawn: Option<&(String, f32)>) {
        let (pos, uv, idx, rate) = match lawn {
            Some((label, rate)) => {
                let at = self.lawns.iter().position(|p| &p.label == label).unwrap_or_else(|| {
                    self.lawns.push(LawnPart { label: label.clone(), ..Default::default() });
                    self.lawns.len() - 1
                });
                let part = &mut self.lawns[at];
                (&mut part.pos, &mut part.uv, &mut part.idx, *rate)
            }
            None => (&mut self.pos, &mut self.uv, &mut self.idx, 1.0),
        };
        let first = pos.len() as u32;
        for v in corners {
            pos.push(v);
            uv.push([v[0] * rate, v[2] * rate]);
        }
        idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    /// The far lawns that wear a picture of their own (and empties them): each picture's label and mesh.
    fn lawn_meshes(&mut self) -> Vec<(String, Mesh)> {
        std::mem::take(&mut self.lawns)
            .into_iter()
            .map(|p| {
                let n = p.pos.len();
                let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.pos)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
                    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, p.uv)
                    .with_inserted_indices(Indices::U32(p.idx));
                (p.label, mesh)
            })
            .collect()
    }
    /// The shore faces of the far ground, in the cliff picture: along the edge, hung from each end's top. Read by
    /// (x, z) as the ground is, the grass stood on them in stripes.
    fn face_mesh(&self, deep: bool) -> Option<Mesh> {
        let (mut pos, mut nrm, mut uv, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
        let falls = |f: &[[f32; 3]; 4]| f[0][1].max(f[1][1]) - f[2][1].min(f[3][1]);
        for face in self.faces.iter().copied().filter(|f| (made_look(Surface::Side { drop: falls(f) }, false) == LOOK_STONE) == deep) {
            let first = pos.len() as u32;
            let along = if face[0][0] == face[1][0] { 2 } else { 0 };
            for (p, top) in face.into_iter().zip([face[0][1], face[1][1], face[1][1], face[0][1]]) {
                pos.push(p);
                nrm.push([0., 1., 0.]);
                uv.push([p[along], cliff_v(top, p[1])]);
            }
            idx.extend([first, first + 1, first + 2, first, first + 2, first + 3, first, first + 2, first + 1, first, first + 3, first + 2]);
        }
        (!idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
                .with_inserted_indices(Indices::U32(idx))
        })
    }
    fn mesh(self) -> Option<Mesh> {
        if self.idx.is_empty() {
            return None;
        }
        let up = vec![[0., 1., 0.]; self.pos.len()];
        Some(
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_indices(Indices::U32(self.idx)),
        )
    }
}
/// Adds the border fill's cells from `from` on to `fill`: all of them, or (`until`) those made before that moment passes, a cell at
/// least; gives the index of the first cell not made. A tree block is a kit tree wanted (`trees`) when `kinds` gives the kit's trees,
/// else a stand-in tree made at once (`loose`: its ground height and place).
#[allow(clippy::too_many_arguments)]
fn fill_rows(
    fill: &mut FillMesh,
    cells: &[super::world_fill::FillCell],
    from: usize,
    until: Option<std::time::Instant>,
    world: &firered_native_prototype::World,
    around: &[(String, Vec3)],
    scenery: &models::Scenery,
    preferences: &Preferences,
    kinds: Option<(&Handle<Scene>, &[Handle<Scene>])>,
    trees: &mut Vec<TreeSpec>,
    loose: &mut dyn FnMut(f32, f32, f32),
) -> usize {
    let mut n = from;
    let level_of = |owner: usize| scenery.sea_level(preferences.letsgo_scenery, around[owner].0.as_str());
    let kind_of = |cell: &super::world_fill::FillCell, level: Option<f32>| {
        let id = around[cell.owner].0.as_str();
        let m = world.map(id);
        fill_kind(cell, scenery.sea_edges.get(id).map_or(&[][..], |v| v.as_slice()), (m.width() as i32, m.height() as i32), level)
    };
    // What every cell of the view is, found once: a corner's height looks round it for the sea.
    if from == 0 {
        let levels: Vec<Option<f32>> = (0..around.len()).map(level_of).collect();
        for cell in cells {
            let kind = match kind_of(cell, levels[cell.owner]) {
                FillKind::Sea(at) => super::far_land::Kind::Sea(at),
                FillKind::Skip => super::far_land::Kind::Sea(levels[cell.owner].unwrap_or(0.0)),
                FillKind::Grass if cell.tree.is_some() => super::far_land::Kind::Tree,
                FillKind::Grass => super::far_land::Kind::Lawn,
            };
            fill.far.insert(cell.at, kind);
        }
        // F4: where a map's model has land of its own past an edge, the far ground starts where that ends.
        for (id, o) in around {
            let m = world.map(id);
            let (ox, oz) = (o.x.round() as i32, o.z.round() as i32);
            let (reach, lift) = scenery.land_reach(preferences.letsgo_scenery, id);
            let (covered, ends) = super::far_land::model_land((ox, oz, ox + m.width() as i32 - 1, oz + m.height() as i32 - 1), reach, lift);
            for c in covered {
                fill.far.remove(&c);
            }
            fill.heights.extend(ends);
        }
    }
    // Each map's ground at the join, by the corner of its outline.
    type Edge<'a> = Box<dyn Fn(super::far_land::Cell) -> f32 + 'a>;
    let maps: Vec<((i32, i32, i32, i32), Edge)> = around
        .iter()
        .filter(|(id, _)| super::world_fill::has_border_fill(world.map(id)))
        .map(|(id, o)| {
            let m = world.map(id);
            let (ox, oz, w, h) = (o.x.round() as i32, o.z.round() as i32, m.width() as i32, m.height() as i32);
            let edge: Edge = Box::new(move |(x, z)| {
                scenery.ground(preferences.letsgo_scenery, id, ((x - ox) as f32 - 0.5).clamp(-0.5, w as f32 - 0.5), ((z - oz) as f32 - 0.5).clamp(-0.5, h as f32 - 0.5))
            });
            ((ox, oz, ox + w - 1, oz + h - 1), edge)
        })
        .collect();
    let owners: Vec<super::far_land::Owner> = maps.iter().map(|(rect, edge)| super::far_land::Owner { rect: *rect, edge: &**edge }).collect();
    while n < cells.len() {
        if n > from && until.is_some_and(|t| std::time::Instant::now() >= t) {
            break;
        }
        let cell = &cells[n];
        n += 1;
        let (x, z) = cell.at;
        if !fill.far.contains_key(&cell.at) {
            continue;      // the model's own land is drawn here
        }
        let id = around[cell.owner].0.as_str();
        let m = world.map(id);
        let (w, h) = (m.width() as i32, m.height() as i32);
        let (lx, lz) = cell.local;
        match kind_of(cell, level_of(cell.owner)) {
            FillKind::Skip => continue,      // V-1: the sea lies past this edge
            // FireRed's border here is the sea: no grass; the view's one sheet (`view_sea`) lies over the cell.
            FillKind::Sea(_) => continue,
            FillKind::Grass => {}
        }
        let far = |c: super::far_land::Cell| fill.far.get(&c).copied();
        let corners = [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)].map(|c| *fill.heights.entry(c).or_insert_with(|| super::far_land::corner(&owners, &far, c)));
        let y = corners.iter().sum::<f32>() / 4.0;
        let quad: [[f32; 3]; 4] = std::array::from_fn(|k| {
            let (cx, cz) = [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)][k];
            [x as f32 + cx, corners[k], z as f32 + cz]
        });
        // (far_land's order is north-west, north-east, south-east, south-west)
        let faces = super::far_land::faces((x, z), [corners[0], corners[3], corners[2], corners[1]], &far);
        fill.land(quad, scenery.far_lawn(preferences.letsgo_scenery, id));
        for face in faces {
            let [a, b] = face.ends.map(|e| (e.0 as f32 - 0.5, e.1 as f32 - 0.5));
            fill.faces.push([[a.0, face.top[0], a.1], [b.0, face.top[1], b.1], [b.0, face.foot, b.1], [a.0, face.foot, a.1]]);
        }
        if let Some((seed, kind)) = cell.tree {
            let (tx, tz) = (x as f32 + 0.5, z as f32 + 0.5);
            match kinds {
                Some((first_kind, more)) => {
                    let tree = if kind == 0 { first_kind } else { &more[kind - 1] };
                    trees.push(TreeSpec { key: (map_tag(id), lx, lz, tree.id()), scene: tree.clone(), at: Vec3::new(tx, y, tz), seed });
                }
                None => loose(y, tx, tz),
            }
        }
    }
    // Every cell made: past them the land goes on to the sea's far distance.
    if n == cells.len() && from < n {
        let xs = cells.iter().map(|c| c.at.0);
        let zs = cells.iter().map(|c| c.at.1);
        let bounds = (xs.clone().min().unwrap_or(0), zs.clone().min().unwrap_or(0), xs.max().unwrap_or(0), zs.max().unwrap_or(0));
        let far = |c: super::far_land::Cell| fill.far.get(&c).copied();
        let heights = &mut fill.heights;
        let pieces = super::far_land::outer(bounds, SEA_OUTER_TO, &far, &mut |c| *heights.entry(c).or_insert_with(|| super::far_land::corner(&owners, &far, c)));
        let owner_of: std::collections::HashMap<(i32, i32), usize> = cells.iter().map(|c| (c.at, c.owner)).collect();
        for (from, q) in pieces {
            let lawn = owner_of.get(&from).and_then(|&o| scenery.far_lawn(preferences.letsgo_scenery, around[o].0.as_str()));
            fill.land([q[0], q[3], q[2], q[1]], lawn);
        }
    }
    n
}
/// #746 review (fault 3): the border fill of the view across a border, made while the player walks toward it (`AHEAD_NEAR`), a slice
/// of at most `AHEAD_SLICE_MS` a frame, so the crossing frame only takes it (`rebuild`) instead of making the whole fill (7 to 29 ms on
/// every crossing in the #746 runs). It is made in the frame of the map across the border (`via`), the frame the crossing puts the
/// player in, and stands hidden at that map's place in the current frame until then. Only with the kit's trees (the stand-in trees
/// are made at once, as pieces of the map).
#[derive(Resource, Default)]
pub(super) struct BorderAhead {
    /// The map the player was on when these were begun.
    frame: String,
    jobs: Vec<FillJob>,
}
struct FillJob {
    via: String,
    /// The maps in view from `via` and the ring past them, in its frame (`in_view`).
    around: Vec<(String, Vec3)>,
    cells: Vec<super::world_fill::FillCell>,
    next: usize,
    fill: FillMesh,
    trees: Vec<TreeSpec>,
    /// Every cell is made and every part of the ground (`finish_step`).
    done: bool,
    /// How many of the ground's parts are built once the cells are all made (`finish_step`).
    parts: u8,
    /// The ground, once whole (none when no cell has ground): hidden, at `via`'s place in the current frame.
    ground: Option<Entity>,
}
/// What one frame does for a fill made ahead. Its cells are made in slices; its meshes were then all built in the frame the last cell was
/// (up to 30 ms in the tour's logs, "[AHEAD] ... (whole)", BUG-24511ded), on top of that frame's slice. Now the frame the cells end builds
/// nothing, and each frame after it one part. A crossing before the last part takes nothing and makes its fill itself, as for unmade cells.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Finish {
    Rows,
    Lawns,
    Ground,
    Sea,
}
fn finish_step(rows_left: bool, parts: u8) -> Finish {
    match (rows_left, parts) {
        (true, _) => Finish::Rows,
        (false, 0) => Finish::Lawns,
        (false, 1) => Finish::Ground,
        _ => Finish::Sea,
    }
}
/// The fill's ground made ahead, hidden until a crossing takes it.
#[derive(Component)]
pub(super) struct FillAhead;
/// The outdoor maps across a border the player is within `limit` tiles of (`plan_for`'s rule): the maps a crossing can take him to.
pub(super) fn borders_near(world: &firered_native_prototype::World, map: &str, at: (i32, i32), limit: i32) -> Vec<String> {
    let cur = world.map(map);
    let (px, pz) = at;
    let (w, h) = (cur.width() as i32, cur.height() as i32);
    let mut out: Vec<String> = Vec::new();
    for conn in &cur.connections {
        let gap = match conn.direction.as_str() {
            "up" => pz,
            "down" => h - 1 - pz,
            "left" => px,
            _ => w - 1 - px,
        };
        if gap <= limit && !world.map(&conn.map).indoor && !out.contains(&conn.map) {
            out.push(conn.map.clone());
        }
    }
    out
}
/// Makes the border fill of the view across each border the player is near (`BorderAhead`), and wants that view's new trees made
/// hidden (`BorderTrees::ahead`), a slice of at most `AHEAD_SLICE_MS` a frame.
pub(super) fn build_ahead_border(
    mut c: Commands,
    s: Res<Simulation>,
    a: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    (preferences, scenery, kit): (Res<Preferences>, Res<models::Scenery>, Res<models::Kit>),
    mut ahead: ResMut<BorderAhead>,
    mut trees: ResMut<BorderTrees>,
    fade: Option<Res<super::fade::Fade>>,
    pace: Res<Pace>,
) {
    let _slow = Slow::new("build_ahead_border");
    if !s.world.map(&s.game.map).heights.is_empty() || s.dirty || fade.as_ref().is_some_and(|f| f.fresh || s.went_through) {
        return;
    }
    let cur = s.game.map.clone();
    let world = &s.world;
    let kit_on = kit.ready && preferences.letsgo_scenery;
    if ahead.frame != cur {
        // (the map changed without a crossing taking it: a door; `rebuild` let its pieces go)
        ahead.jobs.clear();
        ahead.frame = cur.clone();
    }
    let at = (s.game.position.0, s.game.position.1);
    let vias = if world.map(&cur).indoor || !kit_on { Vec::new() } else { borders_near(world, &cur, at, ahead_limit(!ahead.jobs.is_empty(), pace.0)) };
    // What is no longer near is let go.
    if ahead.jobs.iter().any(|j| !vias.contains(&j.via)) {
        for e in ahead.jobs.iter().filter(|j| !vias.contains(&j.via)).filter_map(|j| j.ground) {
            c.entity(e).despawn();
        }
        ahead.jobs.retain(|j| vias.contains(&j.via));
        trees.set_ahead(ahead_trees(world, &cur, &ahead.jobs));
    }
    let started = std::time::Instant::now();
    let until = started + std::time::Duration::from_secs_f32(AHEAD_SLICE_MS / 1000.);
    let pending = ahead.jobs.iter().position(|j| !j.done);
    let (label, whole) = if let Some(n) = pending {
        let j = &mut ahead.jobs[n];
        match finish_step(j.next < j.cells.len(), j.parts) {
            Finish::Rows => {
                // (no stand-in trees: the kit's trees are on)
                let mut none = |_: f32, _: f32, _: f32| {};
                j.next = fill_rows(&mut j.fill, &j.cells, j.next, Some(until), world, &j.around, &scenery, &preferences, Some((&a.kit_tree, &a.kit_trees_more[..])), &mut j.trees, &mut none);
            }
            Finish::Lawns => {
                // One entity holds the view's fill (it is shown or let go as one): the grass is its own mesh, the sea (BUG-5d7e1a40) a child in the water material.
                let parent = c.spawn((Geometry, MapPiece(0), FillAhead, Transform::from_translation(place_of(world, &cur, &j.via)), Visibility::Hidden)).id();
                for (label, mesh) in j.fill.lawn_meshes() {
                    c.spawn((Geometry, Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_grass.clone()), Transform::default(), FarLawn(label), ChildOf(parent)));
                }
                j.ground = Some(parent);
                j.parts = 1;
            }
            Finish::Ground => {
                let parent = j.ground.expect("the ground's entity is made with its first part");
                for (mesh, look) in [(j.fill.face_mesh(false), LOOK_STRIP), (j.fill.face_mesh(true), LOOK_STONE)] {
                    if let Some(mesh) = mesh {
                        c.spawn((Geometry, Mesh3d(meshes.add(mesh)), MeshMaterial3d(look_material(&a, look)), Transform::default(), ChildOf(parent)));
                    }
                }
                if let Some(mesh) = std::mem::take(&mut j.fill).mesh() {
                    c.entity(parent).try_insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(a.kit_grass.clone())));
                }
                j.parts = 2;
            }
            Finish::Sea => {
                if let Some((owner, pair)) = view_sea(world, &j.around, &scenery, &preferences) {
                    spawn_made_water(&mut c, &a, &mut meshes, &owner, pair, Transform::default(), j.ground);
                }
                j.done = true;
            }
        }
        (j.via.clone(), j.done)
    } else if let Some(via) = vias.iter().find(|v| !ahead.jobs.iter().any(|j| j.via == **v)) {
        // A slice of its own: the cells of the view (`world_fill::border_cells`).
        let (maps, around) = in_view(world, via);
        let cells = fill_cells(world, &maps, &around, &scenery, &preferences, a.kit_trees_more.len());
        ahead.jobs.push(FillJob { via: via.clone(), around, cells, next: 0, fill: FillMesh::default(), trees: Vec::new(), done: false, parts: 0, ground: None });
        (via.clone(), false)
    } else {
        return;
    };
    if whole {
        trees.set_ahead(ahead_trees(world, &cur, &ahead.jobs));
    }
    let ms = started.elapsed().as_secs_f32() * 1000.;
    eprintln!("[AHEAD] {label}: border fill {ms:.2} ms{}", if whole { " (whole)" } else { "" });
    super::stutter_smoke::record_spans(super::stutter_smoke::RebuildSpans { map: format!("ahead-border:{label}{}", if whole { ":whole" } else { "" }), border_fill: ms, scenery: ms, total: ms, ..default() });
}
/// Where a map across a border of `cur` stands in `cur`'s frame (a connection of it: `borders_near`).
fn place_of(world: &firered_native_prototype::World, cur: &str, via: &str) -> Vec3 {
    neighbourhood(world, cur, 1).into_iter().find(|(k, _)| k == via).map(|(_, o)| o).unwrap_or_else(|| panic!("{via} is not a neighbour of {cur}"))
}
/// The trees of the views made ahead, in the current map's frame (each view's trees moved by its map's place in it), one to a key (two
/// views near a corner share cells; `tree_plan` keeps one index to a key).
fn ahead_trees(world: &firered_native_prototype::World, cur: &str, jobs: &[FillJob]) -> Vec<TreeSpec> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for j in jobs.iter().filter(|j| j.done) {
        let o = place_of(world, cur, &j.via);
        out.extend(j.trees.iter().filter(|t| seen.insert(t.key)).map(|t| TreeSpec { at: t.at + o, ..t.clone() }));
    }
    out
}
impl BorderAhead {
    /// At a rebuild: the fill made for the view of `to` (its ground, if it has any, and its trees, in `to`'s frame), and every job let
    /// go (`rebuild` despawns the ground of all but the one it takes, as every piece it does not keep).
    fn take(&mut self, to: &str) -> Option<(Option<Entity>, Vec<TreeSpec>)> {
        let got = self.jobs.drain(..).find(|j| j.done && j.via == to).map(|j| (j.ground, j.trees));
        self.jobs.clear();
        got
    }
}
/// How much a point of the ground is soil (0 to 1): full on FireRed's path cells and a little beyond, then
/// fading out over a third of a tile, so a path's edge is soft and its corners round.
pub(super) fn path_weight(m: &firered_native_prototype::Map, x: f32, z: f32) -> f32 {
    let t = ground_pictures();
    let (half, full, fade, path) = (t.half, t.full, t.fade, t.path_tile);
    let (cx, cz) = (x.round() as i32, z.round() as i32);
    let mut d = f32::MAX;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let c = Cell(cx + dx, cz + dz);
            if m.in_bounds(c) && m.tiles[c.1 as usize].as_bytes().get(c.0 as usize) == Some(&path) {
                let (ox, oz) = (((x - c.0 as f32).abs() - half).max(0.), ((z - c.1 as f32).abs() - half).max(0.));
                d = d.min((ox * ox + oz * oz).sqrt());
            }
        }
    }
    if d == f32::MAX { 0. } else { 1. - ((d - full) / fade).clamp(0., 1.).powi(2) * (3. - 2. * ((d - full) / fade).clamp(0., 1.)) }
}
/// route4-ground: the picture the game gives a FireRed cell, as ONE table the field importer reads too (tools/letsgo/ground_pictures.json, ground_pictures.py): where
/// a path's soil lies over the grass. The importer keeps the model's own lawn only where this weight is 0 (the cell is grass in the game too).
struct GroundPictures { path_tile: u8, half: f32, full: f32, fade: f32 }
fn ground_pictures() -> &'static GroundPictures {
    static T: std::sync::OnceLock<GroundPictures> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let v = ground_pictures_table();
        let f = |k: &str| v[k].as_f64().expect("ground_pictures.json number") as f32;
        GroundPictures { path_tile: v["path_tile"].as_str().expect("path_tile").as_bytes()[0], half: f("half"), full: f("full"), fade: f("fade") }
    })
}
fn ground_pictures_table() -> serde_json::Value {
    serde_json::from_str(include_str!("../tools/letsgo/ground_pictures.json")).expect("ground_pictures.json reads")
}
/// Whether a point of the ground is soil: within a little of FireRed's path cells, so a path has straight
/// edges and rounded corners rather than square steps.
#[allow(dead_code)]
fn on_path(m: &firered_native_prototype::Map, x: f32, z: f32) -> bool {
    const HALF: f32 = 0.35;
    const ROUND: f32 = 0.17;
    let (cx, cz) = (x.round() as i32, z.round() as i32);
    (-1..=1).any(|dz| {
        (-1..=1).any(|dx| {
            let c = Cell(cx + dx, cz + dz);
            let path = m.in_bounds(c) && m.tiles[c.1 as usize].as_bytes().get(c.0 as usize) == Some(&b'p');
            let (ox, oz) = (((x - c.0 as f32).abs() - HALF).max(0.), ((z - c.1 as f32).abs() - HALF).max(0.));
            path && (ox * ox + oz * oz).sqrt() < ROUND
        })
    })
}
fn spawn_map_blocks(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, preferences: &Preferences, kit: &models::Kit, ground: Option<&models::Heights>, own_ground: bool) {
    // On Let's Go terrain (overlay maps) the ground itself comes from the Let's Go scene;
    // only FireRed features are dressed, standing on the sampled terrain height.
    let terrain = ground.is_some();
    let lift = |x: f32, z: f32| ground.map_or(0., |g| g.at(x, z));
    let lg_tree_near = |x: f32, z: f32| ground.is_some_and(|g| g.trees.iter().any(|t| t.distance(Vec2::new(x, z)) < 1.6));
    // SF-6, SF-8: an import that names what fills each bare blocking cell leaves the kit no tree, stone or fence to
    // place; one that names the tall-grass cells without Let's Go grass gets the kit's grass on those alone.
    let lg_fills = ground.is_some_and(|g| g.fills.is_some());
    let kit_grass_at = |x: i32, z: i32| ground.and_then(|g| g.grass_missing.as_ref()).map_or(true, |cells| cells.contains(&(x, z)));
    // Let's Go kit pieces dress maps that have no matching Let's Go layout.
    let kit = kit.ready && preferences.letsgo_scenery && !m.indoor;
    let inside = m.indoor;
    // A cave's stand-in floor is rock, not lawn: FireRed's own map type decides (MAP_TYPE_UNDERGROUND), never the map's name.
    let cave = !inside && m.map_type == "MAP_TYPE_UNDERGROUND";
    // The Vermilion Gym's beams stand where FireRed blocks the way: the beam is the obstacle, so no wall block hides it.
    let beam_cells = firered_native_prototype::gym_beams::Beams::of(m).map(|b| b.marked()).unwrap_or_default();
    // A cave's stand-in floor is rock, not lawn: FireRed's own map type decides (MAP_TYPE_UNDERGROUND), never the map's name.
    let cave = !inside && m.map_type == "MAP_TYPE_UNDERGROUND";
    // BUG-c4a18854: the path a way out to the open is walked out along: FireRed's path, nothing stands on it.
    let path_out = if kit && !inside { super::world_fill::path_out(m) } else { Vec::new() };
    let width = m.tiles[0].len() as f32;
    let depth = m.tiles.len() as f32;
    if !terrain {
    block(
        c,
        &a,
        Vec3::new((width - 1.) / 2., -0.26, (depth - 1.) / 2.),
        Vec3::new(width, 0.5, depth),
        if inside { BARK } else if cave { STONE } else { GRASS },
    );
    }
    if let (true, Some(picture)) = (preferences.source_art && !kit, a.textures.get(&format!("{}_ground", m.id))) {
        surface(
            c,
            meshes,
            picture.clone(),
            [
                Vec3::new(-0.5, 0.018, depth - 0.5),
                Vec3::new(width - 0.5, 0.018, depth - 0.5),
                Vec3::new(width - 0.5, 0.018, -0.5),
                Vec3::new(-0.5, 0.018, -0.5),
            ],
        );
    }
    let own_water = own_water_bodies(m, terrain);
    spawn_pond_sheets(c, a, meshes, &own_water, &m.id, "own_water_bodies");
    for (level, cells) in &own_water {
        // water-edge-unmade-maps: the bank round the sunk sheet, from the kit's grass top down to the bed under it (the sand the made water's bed shows)
        c.spawn((geo(), Mesh3d(meshes.add(pond_bank_mesh(cells, KIT_GROUND_TOP, *level - SEA_BED_UNDER))), MeshMaterial3d(a.colors[PATH].clone()), Transform::from_translation(origin())));
        // the foam ring just inside the shore: the donor's foam look, hidden until it is drawn
        c.spawn((geo(), Mesh3d(meshes.add(pond_foam_mesh(cells, *level))), MeshMaterial3d(a.colors[WATER].clone()), Visibility::Hidden, NotShadowCaster,
                 OuterFoam { map: pond_water_donor(&m.id).to_string() }, Transform::from_translation(origin())));
    }
    for (z, row) in m.tiles.iter().enumerate() {
        for (x, tile) in row.bytes().enumerate() {
            let p = Vec3::new(x as f32, 0., z as f32);
            let color = if inside {
                FLOOR
            } else {
                match tile {
                    b'p' => PATH,
                    b'W' => WATER,
                    _ if cave => STONE,
                    _ => {
                        if (x * 13 + z * 7) % 5 == 0 {
                            GRASS_LIGHT
                        } else {
                            GRASS
                        }
                    }
                }
            };
            if terrain {
                // Let's Go terrain already covers the ground
            } else if !own_water.is_empty() && tile == b'W' {
                // the water is one sheet per body (own_water_bodies), not a block a cell
            } else if kit && !inside && tile != b'W' {
                let mat = if tile == b'p' || cave { a.kit_path.clone() } else { a.kit_grass.clone() };
                c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(mat),
                    Transform::from_translation(p + Vec3::new(0., -0.015, 0.) + origin()).with_scale(Vec3::new(1., 0.04, 1.))));
            } else {
                block(
                    c,
                    &a,
                    p + Vec3::new(0., -0.015, 0.),
                    Vec3::new(1., 0.04, 1.),
                    color,
                );
            }
            if inside {
                if tile == b'X' && !beam_cells.contains(&Cell(x as i32, z as i32)) {
                    // All four sides exist; front and side walls are low cutaways for playability.
                    let height = if z == 0 { 2.8 } else { firered_native_prototype::rooms::BLOCK_HIGH };
                    block(
                        c,
                        &a,
                        p + Vec3::new(0., height / 2., 0.),
                        Vec3::new(1., height, 1.),
                        WALL,
                    );
                    block(
                        c,
                        &a,
                        p + Vec3::new(0., height + 0.03, 0.),
                        Vec3::new(1., 0.08, 1.),
                        WOOD,
                    );
                } else {
                    block(
                        c,
                        &a,
                        p + Vec3::new(0., 0.011, 0.45),
                        Vec3::new(1., 0.015, 0.035),
                        WOOD,
                    );
                }
            } else {
                let cell = Cell(x as i32, z as i32);
                let mid = m.cell(cell) & 0x3ff;
                let covered = m.props.iter().any(|v| {
                    ["house", "lab", "sign"].contains(&v.kind.as_str())
                        && cell.0 >= v.at.0
                        && cell.0 < v.at.0 + v.size.0
                        && cell.1 >= v.at.1
                        && cell.1 < v.at.1 + v.size.1
                });
                // A tree by the tileset its number belongs to (W2: 0x2aa is no tree in Cerulean City's).
                let tree_tile = super::world_fill::is_tree(m, mid);
                if lg_fills && tile == b'X' {
                    // spawn_fillers stands the area's own thing here (SF-6).
                } else if tree_tile && !covered {
                    // Dressed with the kit (on Let's Go's ground or its own), a tree stands over the blocked cells of
                    // its block, not over FireRed's walkable tree tops (WR-4); otherwise in the middle of the block.
                    if let Some((tx, tz)) = super::world_fill::tree_spot(m, x as i32, z as i32, terrain || kit) {
                        if terrain && lg_tree_near(tx, tz) {
                            // a Let's Go tree already stands here
                        } else if kit {
                            // Kinds mixed by cell, so a row is not one tree repeated (LS-14).
                            let (seed, kind) = super::world_fill::kit_tree(x as i32, z as i32, 1 + a.kit_trees_more.len());
                            let tree = if kind == 0 { &a.kit_tree } else { &a.kit_trees_more[kind - 1] };
                            piece(c, tree, Vec3::new(tx, lift(tx, tz), tz), seed, 0.8, 0.012);
                        } else {
                            tree(c, &a, x as f32 + 0.5, z as f32 + 0.5);
                        }
                    }
                } else if tile == b'X' && !covered && kit && a.kit_fence.is_some() && super::scenery_fit::FENCES.contains(&mid) {
                    // A fence cell: Let's Go's fence is laid along the whole run below.
                } else if tile == b'X' && !covered && kit && a.kit_signpost.is_some() && super::world_fill::is_signpost(m, cell) {
                    // The game's signpost stands on the ground here (spawn_fillers, Filler::Sign): the post is what blocks the cell, so
                    // no kit stone is stood under it (stills-8: signs on a raised dirt block).
                } else if tile == b'X' && !covered && kit && path_out.contains(&cell) {
                    // BUG-c4a18854: a way out's path (world_fill::path_out): no raised block across it (Berry Forest's way south).
                } else if tile == b'X' && !covered && kit {
                    c.spawn((geo(), Mesh3d(a.cube.clone()), MeshMaterial3d(a.kit_stone.clone()),
                        Transform::from_translation(p + Vec3::Y * (super::world_fill::KIT_BLOCK_HIGH / 2. + lift(p.x, p.z)) + origin())
                            .with_scale(Vec3::new(0.98, super::world_fill::KIT_BLOCK_HIGH, 0.98))));
                } else if tile == b'X' && !covered {
                    block(
                        c,
                        &a,
                        p + Vec3::Y * 0.25,
                        Vec3::new(0.98, 0.5, 0.98),
                        if [0xe7, 0xec, 0xed, 0x284, 0x287].contains(&mid) {
                            WHITE
                        } else {
                            BARK
                        },
                    );
                }
                if tile == b'L' && own_ground {
                    // The ledge is the ground's own terrace face (spawn_own_ground).
                } else if tile == b'L' && terrain && m.map_type == "MAP_TYPE_UNDERGROUND" {
                    // A closed ledge in an imported cave is the model's own wall; the kit ridge would lay striped strips over it.
                } else if tile == b'L' && kit {
                    // D-360: no ground is raised; the ledge cell is a ridge rising to the ledge's height at its jump
                    // edge, with the drop face there and sloped ends where its run ends (world_fill::kit_ridge).
                    if let Some((pos, nrm, idx)) = super::world_fill::kit_ridge(m, x as i32, z as i32) {
                        let uv: Vec<[f32; 2]> = pos.iter().map(|q| [q[0] + q[2], q[1]]).collect();
                        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
                            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
                            .with_inserted_indices(Indices::U32(idx));
                        c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(look_material(&a, made_look(Surface::Side { drop: CLIFF_STEP }, false))),
                            Transform::from_translation(p + Vec3::Y * lift(p.x, p.z) + origin())));
                    }
                } else if tile == b'L' {
                    block(
                        c,
                        &a,
                        p + Vec3::Y * 0.12,
                        Vec3::new(1., 0.24, 0.8),
                        BARK,
                    );
                }
                if tile == b'g' && kit && !kit_grass_at(x as i32, z as i32) {
                    // Let's Go's own encounter grass is drawn here (SF-8).
                } else if tile == b'g' && kit {
                    piece(c, &a.kit_grass_piece, p + Vec3::Y * lift(p.x, p.z), x * 7 + z * 13, 1., 0.07);
                } else if tile == b'g' {
                    for dx in [-0.28, 0., 0.28] {
                        block(
                            c,
                            &a,
                            p + Vec3::new(dx, 0.12, 0.),
                            Vec3::new(0.12, 0.24, 0.65),
                            LEAF,
                        );
                    }
                }
                if tile == b'f' && kit {
                    piece(c, &a.kit_flower, p + Vec3::Y * lift(p.x, p.z), x * 11 + z * 5, 1., 0.04);
                } else if tile == b'f' {
                    for dx in [-0.22, 0.22] {
                        block(
                            c,
                            &a,
                            p + Vec3::new(dx, 0.11, 0.),
                            Vec3::new(0.18, 0.12, 0.18),
                            PINK,
                        );
                        block(
                            c,
                            &a,
                            p + Vec3::new(dx, 0.16, 0.),
                            Vec3::new(0.08, 0.03, 0.08),
                            GOLD,
                        );
                    }
                }
                // S1 point 2: the old block world's wave marks (a dash on every third water cell) are gone: they floated 0.52 over an overlay map's sea.
            }
        }
    }
    // FireRed's fence runs outdoors, as Let's Go's white fence (LS-5): whole sections, each stretched by
    // the same factor so they start and end with the run (scenery_fit::spans), standing on the ground.
    if let (true, false, Some((fence, len))) = (kit, lg_fills, &a.kit_fence) {
        for run in super::scenery_fit::runs(m) {
            let (factor, starts) = super::scenery_fit::spans(*len, &run);
            let (from, to) = run.edges();
            let each = (to - from) / starts.len() as f32;
            for s in starts {
                let mid = s + each / 2.;
                let (x, z) = if run.along_x { (mid, run.line as f32) } else { (run.line as f32, mid) };
                let turn = if run.along_x { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) };
                spawn_scene(c, fence, (geo(), Transform::from_translation(Vec3::new(x, lift(x, z), z) + origin()).with_rotation(turn).with_scale(Vec3::new(factor, 1., 1.))));
            }
        }
    }
    for p in &m.props {
        match p.kind.as_str() {
            "house" | "lab" => building(c, &a, meshes, p, preferences.source_art),
            "fence" => {
                for dx in 0..p.size.0 {
                    let x = (p.at.0 + dx) as f32;
                    let z = p.at.1 as f32;
                    block(
                        c,
                        &a,
                        Vec3::new(x, 0.5, z),
                        Vec3::new(0.17, 1., 0.18),
                        WHITE,
                    );
                    for y in [0.4, 0.75] {
                        block(
                            c,
                            &a,
                            Vec3::new(x, y, z),
                            Vec3::new(1., 0.12, 0.14),
                            WHITE,
                        );
                    }
                }
            }
            // Outdoors with the Let's Go kit, a sign is Let's Go's wooden signpost, its face to the south where
            // FireRed's player reads it (LS-6); otherwise the drawn board.
            "sign" if kit && a.kit_signpost.is_some() => {
                let at = cell_position(p.at);
                let at = Vec3::new(at.x, lift(at.x, at.z), at.z);
                if let Some(sign) = &a.kit_signpost {
                    spawn_scene(c, sign, (geo(), Transform::from_translation(at + origin())));
                }
            }
            "sign" => {
                let p = cell_position(p.at);
                block(
                    c,
                    &a,
                    p + Vec3::new(0., 0.4, 0.),
                    Vec3::new(0.15, 0.8, 0.15),
                    BARK,
                );
                block(
                    c,
                    &a,
                    p + Vec3::new(0., 0.95, 0.),
                    Vec3::new(0.9, 0.55, 0.15),
                    WOOD,
                );
                for y in [0.85, 1.02] {
                    block(
                        c,
                        &a,
                        p + Vec3::new(0., y, 0.085),
                        Vec3::new(0.55, 0.045, 0.02),
                        DARK,
                    );
                }
            }
            _ => furniture(c, &a, p),
        }
    }
}
/// The spinner floor's marks (spin_marks.rs): on each spin tile a gold arrow pointing the way it carries RED, on each stop tile a red
/// pad, each on a dark square so it reads on the floor's one picture. Flat on the floor, over what the room or the map draws there.
fn spawn_spin_marks(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map) {
    use firered_native_prototype::spin_marks::{self, Mark};
    const BACK: f32 = 0.03;
    const FACE: f32 = 0.045;
    let (mut back, mut arrows, mut pads) = (Quads::default(), Quads::default(), Quads::default());
    let lay = |q: &mut Quads, cell: Cell, y: f32, pts: [[f32; 2]; 4]| {
        let p = pts.map(|v| Vec3::new(cell.0 as f32 + v[0], y, cell.1 as f32 + v[1]));
        q.quad(p, Vec3::Y, [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
    };
    for (cell, mark) in spin_marks::marks(m) {
        lay(&mut back, cell, BACK, spin_marks::backing());
        match mark {
            Mark::Arrow(d) => {
                lay(&mut arrows, cell, FACE, spin_marks::shaft(d));
                let h = spin_marks::head(d);
                lay(&mut arrows, cell, FACE, [h[0], h[1], h[2], h[2]]);
            }
            Mark::Stop => lay(&mut pads, cell, FACE, spin_marks::pad()),
        }
    }
    back.spawn(c, meshes, a.colors[DARK].clone());
    arrows.spawn(c, meshes, a.colors[GOLD].clone());
    pads.spawn(c, meshes, a.colors[RED].clone());
}
/// The Game Corner's machines (slots::machines): our own stand-in, a box with a lit screen on the side the player uses it from, a
/// coin tray under it and a lamp on top, on every cell FireRed's bg events make a slot machine, until the 0.16.0 look.
fn spawn_slot_machines(c: &mut Commands, a: &Art, m: &firered_native_prototype::Map) {
    for (at, toward) in firered_native_prototype::slots::machines(&m.signs) {
        let (x, z) = (at.0 as f32, at.1 as f32);
        let (tx, tz) = (toward.0 as f32, toward.1 as f32);
        // The face's thin side is along the way the machine faces.
        let (thin_x, thin_z) = if toward.0 != 0 { (0.06, 0.6) } else { (0.6, 0.06) };
        block(c, a, Vec3::new(x, 0.55, z), Vec3::new(0.86, 1.1, 0.86), RED);
        block(c, a, Vec3::new(x, 0.08, z), Vec3::new(0.92, 0.16, 0.92), DARK);
        block(c, a, Vec3::new(x + tx * 0.44, 0.82, z + tz * 0.44), Vec3::new(thin_x, 0.36, thin_z), GLASS);
        block(c, a, Vec3::new(x + tx * 0.46, 0.4, z + tz * 0.46), Vec3::new(if toward.0 != 0 { 0.12 } else { 0.4 }, 0.1, if toward.0 != 0 { 0.4 } else { 0.12 }), GOLD);
        block(c, a, Vec3::new(x, 1.16, z), Vec3::new(0.5, 0.1, 0.5), GOLD);
    }
}
/// A room's pool surface: `letsgo_material::pool_water` gives it the water look.
#[derive(Component)]
pub(super) struct PoolWater;

/// How high a fountain pool's rim stands and where its water lies, in cells above the room's floor.
const BASIN_RIM_UP: f32 = 0.27;
const BASIN_WATER_UP: f32 = 0.18;
/// How high a jet of the pool spouts, in cells.
const JET_UP: f32 = 1.2;

/// silph-fountains: the water over a fountain pool's cells and the rim round the whole of it.
fn basin_quads(cells: &[Cell]) -> (Quads, Quads) {
    let mut surface = Quads::default();
    let mut rim = Quads::default();
    for &c in cells {
        surface.floor(firered_native_prototype::rooms::Rect::of_cell(c), BASIN_WATER_UP, 1.);
    }
    for r in firered_native_prototype::rooms::basin_rim(cells) {
        rim.block(r, BASIN_RIM_UP, 1.);
    }
    (surface, rim)
}
/// Quads gathered into one mesh, their texture laid in world space (`per` cells to a repeat).
#[derive(Default)]
struct Quads {
    /// Cells to a repeat up a wall block's side (0: the same as along it).
    rows: f32,
    /// N1: the wall's picture is a sheet, taken once over each side of the room: [x0, z0, length along x, length along z]; none: a tile.
    sheet: Option<[f32; 4]>,
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Quads {
    /// Four corners in turn and the side the face looks to; the winding is made to match it.
    fn quad(&mut self, p: [Vec3; 4], n: Vec3, uv: [[f32; 2]; 4]) {
        let first = self.pos.len() as u32;
        for i in 0..4 {
            self.pos.push(p[i].to_array());
            self.nrm.push(n.to_array());
            self.uv.push(uv[i]);
        }
        let ccw = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) > 0.;
        if ccw {
            self.idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        } else {
            self.idx.extend([first, first + 2, first + 1, first, first + 3, first + 2]);
        }
    }
    fn floor(&mut self, r: firered_native_prototype::rooms::Rect, y: f32, per: f32) {
        let p = [Vec3::new(r.lo[0], y, r.lo[1]), Vec3::new(r.hi[0], y, r.lo[1]), Vec3::new(r.hi[0], y, r.hi[1]), Vec3::new(r.lo[0], y, r.hi[1])];
        self.quad(p, Vec3::Y, p.map(|v| [v.x / per, v.z / per]));
    }
    /// A wall block: its four sides and its top, the picture running along each side.
    fn block(&mut self, r: firered_native_prototype::rooms::Rect, h: f32, per: f32) {
        for side in 0..4 {
            self.face(r, h, per, side);
        }
        self.lid(r, h, per);
    }
    /// Every face wears the strip `lo` to `hi` of its picture, whole: a step block shows its flight's first tread, not the flight's whole picture
    /// (the S.S. Anne's stairs keep a white rail in the same picture as their planks: a white slab before the stair).
    fn wear(&mut self, [lo, hi]: [[f32; 2]; 2]) {
        for face in self.uv.chunks_mut(4) {
            let (from, to) = face.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), u| ([a[0].min(u[0]), a[1].min(u[1])], [b[0].max(u[0]), b[1].max(u[1])]));
            for u in face {
                for k in 0..2 {
                    let along = if to[k] > from[k] { (u[k] - from[k]) / (to[k] - from[k]) } else { 0. };
                    u[k] = lo[k] + along * (hi[k] - lo[k]);
                }
            }
        }
    }
    /// The top of a wall block. hotel-wall-top (BUG-5d0f9475): the lid of a full-height wall wears one texel of its picture, one plain colour: laid over it, a
    /// panel's pale stripe was thin orange lines along the top.
    fn lid(&mut self, r: firered_native_prototype::rooms::Rect, h: f32, per: f32) {
        self.floor(r, h, per);
        if h >= firered_native_prototype::rooms::WALL_HIGH - 0.01 {
            let lid = self.uv.len() - 4;
            self.uv[lid..].fill([0., 0.]);
        }
    }
    /// The face of a wall block that a room's wall on side `side` (0 n, 1 e, 2 s, 3 w) shows to the room: a north wall's looks south.
    fn face(&mut self, r: firered_native_prototype::rooms::Rect, h: f32, per: f32, side: usize) {
        let (x0, z0, x1, z1) = (r.lo[0], r.lo[1], r.hi[0], r.hi[1]);
        let quad = |a: Vec2, b: Vec2| [Vec3::new(a.x, 0., a.y), Vec3::new(b.x, 0., b.y), Vec3::new(b.x, h, b.y), Vec3::new(a.x, h, a.y)];
        let up = if self.rows > 0. { self.rows } else { per };
        let (from_x, per_x, from_z, per_z) = self.sheet.map_or((0., per, 0., per), |[x, z, lx, lz]| (x, lx, z, lz));
        let uv = |along0: f32, along1: f32, from: f32, per: f32| [[(along0 - from) / per, 0.], [(along1 - from) / per, 0.], [(along1 - from) / per, -h / up], [(along0 - from) / per, -h / up]];
        match side {
            0 => self.quad(quad(Vec2::new(x0, z1), Vec2::new(x1, z1)), Vec3::Z, uv(x0, x1, from_x, per_x)),
            1 => self.quad(quad(Vec2::new(x0, z0), Vec2::new(x0, z1)), Vec3::NEG_X, uv(z0, z1, from_z, per_z)),
            2 => self.quad(quad(Vec2::new(x1, z0), Vec2::new(x0, z0)), Vec3::NEG_Z, uv(x1, x0, from_x, per_x)),
            _ => self.quad(quad(Vec2::new(x1, z1), Vec2::new(x1, z0)), Vec3::X, uv(z1, z0, from_z, per_z)),
        }
    }
    /// BUG-45abca52: a wall block whose room names another wall for a side: the faces that side's wall shows go to that side's quads, with its
    /// own picture's measure; everything else stays the room's.
    fn block_by_sides(&mut self, r: firered_native_prototype::rooms::Rect, h: f32, per: f32, outer: [bool; 4], sides: &mut [Option<(Quads, f32)>; 4]) {
        for side in 0..4 {
            match &mut sides[side] {
                Some((own, per)) if outer[side] => own.face(r, h, *per, side),
                _ => self.face(r, h, per, side),
            }
        }
        self.lid(r, h, per);
    }
    /// The part of a wall block from `y0` up to `y1`: its four sides and its top, the picture running on from the block under it.
    fn upper(&mut self, r: firered_native_prototype::rooms::Rect, y0: f32, y1: f32, per: f32) {
        let (x0, z0, x1, z1) = (r.lo[0], r.lo[1], r.hi[0], r.hi[1]);
        let side = |a: Vec2, b: Vec2| [Vec3::new(a.x, y0, a.y), Vec3::new(b.x, y0, b.y), Vec3::new(b.x, y1, b.y), Vec3::new(a.x, y1, a.y)];
        let up = if self.rows > 0. { self.rows } else { per };
        let uv = |along0: f32, along1: f32| [[along0 / per, -y0 / up], [along1 / per, -y0 / up], [along1 / per, -y1 / up], [along0 / per, -y1 / up]];
        self.quad(side(Vec2::new(x0, z1), Vec2::new(x1, z1)), Vec3::Z, uv(x0, x1));
        self.quad(side(Vec2::new(x1, z0), Vec2::new(x0, z0)), Vec3::NEG_Z, uv(x1, x0));
        self.quad(side(Vec2::new(x1, z1), Vec2::new(x1, z0)), Vec3::X, uv(z1, z0));
        self.quad(side(Vec2::new(x0, z0), Vec2::new(x0, z1)), Vec3::NEG_X, uv(z0, z1));
        self.lid(r, y1, per);
    }
    /// A wall block's trim: on each of its four sides, in the band (cells above the foot, never past the block's height), a strip
    /// `post` wide at each end and, where the band does not reach the block's height, the whole side between; each a hair
    /// proud of the wall so it is drawn over the paint. The picture runs along the side, once per `per` cells.
    fn trim(&mut self, r: firered_native_prototype::rooms::Rect, band: (f32, f32), h: f32, post: f32, per: f32) {
        const PROUD: f32 = 0.004;
        let (y0, y1) = (band.0.clamp(0., h), band.1.clamp(0., h));
        if y1 - y0 < 0.01 {
            return;
        }
        let full = y1 - y0 >= h * 0.9;
        let (x0, z0, x1, z1) = (r.lo[0], r.lo[1], r.hi[0], r.hi[1]);
        // Each side: its start and end on the wall, and its outward normal.
        let sides = [
            (Vec2::new(x0, z1), Vec2::new(x1, z1), Vec3::Z),
            (Vec2::new(x1, z0), Vec2::new(x0, z0), Vec3::NEG_Z),
            (Vec2::new(x1, z1), Vec2::new(x1, z0), Vec3::X),
            (Vec2::new(x0, z0), Vec2::new(x0, z1), Vec3::NEG_X),
        ];
        for (a, b, n) in sides {
            let len = a.distance(b);
            let w = post.min(len / 2.);
            let spans: Vec<(f32, f32)> = if full { vec![(0., w), (len - w, len)] } else { vec![(0., len)] };
            let dir = (b - a) / len.max(1e-4);
            for (s0, s1) in spans {
                let (p, q) = (a + dir * s0, a + dir * s1);
                let off = Vec3::new(n.x, 0., n.z) * PROUD;
                let corner = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y) + off;
                self.quad([corner(p, y0), corner(q, y0), corner(q, y1), corner(p, y1)], n, [[s0 / per, -y0 / per], [s1 / per, -y0 / per], [s1 / per, -y1 / per], [s0 / per, -y1 / per]]);
            }
        }
    }
    fn spawn(self, c: &mut Commands, meshes: &mut Assets<Mesh>, material: Handle<StandardMaterial>) -> Option<Entity> {
        if self.idx.is_empty() {
            return None;
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx));
        Some(c.spawn((geo(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::from_translation(origin()))).id())
    }
}
/// D-861 (#828): a run of a built room's full-height wall (rooms::cut_runs), or the pane of a way out in one, that the camera cuts away
/// while it stands between the eye and RED (`cut_walls`): `rect` is its footprint in the world's frame (x, z).
#[derive(Component)]
pub(super) struct CutWall {
    rect: firered_native_prototype::rooms::Rect,
}
/// How far either side of the line from the eye to RED's head a wall that stands between them is cut too (cells, where the line meets the
/// wall's plane): the floor next to him stays in sight (a doorway the line passes through, the wall left either side of it).
pub(super) const CUT_REACH: f32 = 1.5;
/// Which of `walls` (footprints in the world's frame) stand between the eye and RED on the floor plan: the wall rows between the camera and
/// him, which are cut away instead of the camera going overhead (the orbit and the pitch stay, D-861). A footprint is cut when the line from
/// the eye to his head crosses it, when it lies wholly between the two along one axis (the eye on its one side, he on the other) within
/// `CUT_REACH` of the line, or when the line from the eye to the floor a cell from him crosses it (each of the eight cells round him that
/// none of `walls` closes off from him: RED in a notch of the back wall, the camera turned to look along it from over the wall beside the
/// notch; RED a row in front of a notch, the camera turned along the back wall, the end of the wall beside the notch over the notch's floor
/// a cell from him, the Silph Co. floors). Each footprint is a
/// whole run of wall (rooms::cut_runs), so the row goes whole: cut a cell at a time, or only where the line met it, the wall left beside the
/// cut (or beside a doorway the line passed through) filled the picture with the camera past a side wall (BUG-2eaf883f, BUG-4d402d6b) or
/// past the back wall (BUG-ded6b030).
pub(super) fn cut_walls(walls: &[firered_native_prototype::rooms::Rect], eye: Vec3, head: Vec3) -> Vec<bool> {
    let (from, to) = ([eye.x, eye.z], [head.x, head.z]);
    let next: Vec<[f32; 2]> = [[1., 0.], [-1., 0.], [0., 1.], [0., -1.], [1., 1.], [1., -1.], [-1., 1.], [-1., -1.]]
        .into_iter()
        .map(|d| [to[0] + d[0], to[1] + d[1]])
        // (a line that only touches a wall's corner closes nothing off)
        .filter(|p| !walls.iter().any(|r| segment_crosses(&firered_native_prototype::rooms::Rect { lo: [r.lo[0] + 0.001, r.lo[1] + 0.001], hi: [r.hi[0] - 0.001, r.hi[1] - 0.001] }, to, *p)))
        .collect();
    let cut: Vec<bool> = walls
        .iter()
        .map(|r| {
            // Wholly between them along axis k, and near the line where it meets the footprint's middle on that axis.
            let between = || {
                (0..2).any(|k| {
                    let j = 1 - k;
                    let apart = (from[k] < r.lo[k] && to[k] > r.hi[k]) || (from[k] > r.hi[k] && to[k] < r.lo[k]);
                    apart && {
                        let t = ((r.lo[k] + r.hi[k]) / 2. - from[k]) / (to[k] - from[k]);
                        let p = from[j] + (to[j] - from[j]) * t;
                        r.lo[j] <= p + CUT_REACH && r.hi[j] >= p - CUT_REACH
                    }
                })
            };
            segment_crosses(r, from, to) || between() || next.iter().any(|p| segment_crosses(r, from, *p))
        })
        .collect();
    // The lower row of a back wall (standing_walls) goes with the rest of it: a row no deeper than a cell that stands right in front of a cut wall.
    walls
        .iter()
        .zip(&cut)
        .map(|(r, &mine)| mine || r.hi[1] - r.lo[1] <= 1.01 && walls.iter().zip(&cut).any(|(w, &c)| c && (w.hi[1] - r.lo[1]).abs() < 0.03 && w.hi[0].min(r.hi[0]) - w.lo[0].max(r.lo[0]) > 0.01))
        .collect()
}
/// Whether the segment from `from` to `to` on the floor plan meets the rectangle `r` (by slabs).
pub(super) fn segment_crosses(r: &firered_native_prototype::rooms::Rect, from: [f32; 2], to: [f32; 2]) -> bool {
    let (mut lo, mut hi) = (0f32, 1f32);
    for axis in 0..2 {
        let d = to[axis] - from[axis];
        if d == 0. {
            if from[axis] < r.lo[axis] || from[axis] > r.hi[axis] {
                return false;
            }
            continue;
        }
        let (a, b) = ((r.lo[axis] - from[axis]) / d, (r.hi[axis] - from[axis]) / d);
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    }
    lo <= hi
}
/// D-562: the panes of a room's ways out, one across the outer edge of each opening a mat stands beside (the way the mat faces): the
/// opening, the pane's centre and its size (`spawn_room` lays them, and a slab of the same light on the opening's floor).
pub(super) fn exit_panes(plan: &firered_native_prototype::rooms::Plan) -> Vec<(Cell, Vec3, Vec3)> {
    plan.openings
        .iter()
        .filter_map(|&o| {
            // `out` is the step from the mat to the opening.
            let out = plan.door_mats.iter().find_map(|cells| cells.iter().find(|c| (o.0 - c.0).abs() + (o.1 - c.1).abs() == 1).map(|c| (o.0 - c.0, o.1 - c.1)))?;
            let pane = if out.0 != 0 { Vec3::new(0.04, 1.3, 1.) } else { Vec3::new(1., 1.3, 0.04) };
            Some((o, Vec3::new(o.0 as f32 + out.0 as f32 * 0.5, 0.65, o.1 as f32 + out.1 as f32 * 0.5), pane))
        })
        .collect()
}
/// The floor plan of a box standing at `at` (its centre) with the size `size`.
pub(super) fn footprint(at: Vec3, size: Vec3) -> firered_native_prototype::rooms::Rect {
    firered_native_prototype::rooms::Rect { lo: [at.x - size.x / 2., at.z - size.z / 2.], hi: [at.x + size.x / 2., at.z + size.z / 2.] }
}
/// D-861: each frame the walls of a built room that stand between the camera and RED (`cut_walls`) are hidden, the others shown.
pub(super) fn cut_wall_view(p: Res<Preferences>, s: Res<Simulation>, camera: Query<&GlobalTransform, With<SceneCamera>>, mut walls: Query<(&CutWall, Option<&NearWall>, &mut Visibility)>) {
    let Some(eye) = camera.iter().next().map(|t| t.translation()) else { return };
    let head = s.displayed + Vec3::Y * 1.15;
    let rects: Vec<_> = walls.iter().map(|(w, _, _)| w.rect).collect();
    let cut = if p.third_person { cut_walls(&rects, eye, head) } else { vec![false; rects.len()] };
    for ((w, near, mut v), hide) in walls.iter_mut().zip(cut) {
        let want = if hide || (p.third_person && near.is_some() && near_wall_cut(eye, head)) { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
}
/// A piece of furniture in a built room that stands higher than RED's chest takes the camera's cut as a wall run does (celadon-rooms-2: Celadon
/// condo 3F's cupboard, 1.7 high, lay under the eye and its top filled the picture, with RED behind it): `rect` is its floor outline in the
/// world's frame, `top` how high it stands.
#[derive(Component, Clone, Copy)]
pub(super) struct CutPiece {
    rect: firered_native_prototype::rooms::Rect,
    top: f32,
    /// Whether it is hidden now: once hidden, it shows again only when the line is clear by `CUT_PIECE_KEEP`, so nothing blinks at the edge.
    hidden: bool,
}
/// How high RED's chest is above his feet: a piece that stands higher hides him (his head is 1.15 up; the fade's `above` starts under his waist).
pub(super) const CHEST: f32 = 0.85;
/// How far a piece's outline is grown for the line from the eye to RED's chest to hide it: RED's half width (a shelf he walks along stands 0.5 from his middle and hides nothing).
pub(super) const CUT_PIECE_MARGIN: f32 = 0.25;
/// A piece that is hidden shows again only when the line is clear of its outline grown by this much (the lens sees past the edge of what is close to it).
pub(super) const CUT_PIECE_KEEP: f32 = 0.4;
/// Where the segment from `from` to `to` on the floor plan is inside the rectangle `r`: the first and the last share of the way (by slabs).
pub(super) fn segment_span(r: &firered_native_prototype::rooms::Rect, from: [f32; 2], to: [f32; 2]) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (0f32, 1f32);
    for axis in 0..2 {
        let d = to[axis] - from[axis];
        if d == 0. {
            if from[axis] < r.lo[axis] || from[axis] > r.hi[axis] {
                return None;
            }
            continue;
        }
        let (a, b) = ((r.lo[axis] - from[axis]) / d, (r.hi[axis] - from[axis]) / d);
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    }
    (lo <= hi).then_some((lo, hi))
}
/// Which of `pieces` (a floor outline in the world's frame and the height of its top) stand between the eye and RED's chest: the line from the eye to
/// his chest (`head` is 1.15 up) passes through the outline grown by `CUT_PIECE_MARGIN`, and the piece's top is above the line where it leaves
/// the outline (the line comes down toward him, so there it is lowest). A piece lower than his chest is never above that line where it
/// matters; one the eye stands over, higher than the line, is cut. The cut's own rule for a room's furniture: the walls have `cut_walls`.
pub(super) fn cut_pieces(pieces: &[(firered_native_prototype::rooms::Rect, f32)], was: &[bool], eye: Vec3, head: Vec3) -> Vec<bool> {
    let chest = Vec3::new(head.x, head.y - (1.15 - CHEST), head.z);
    pieces
        .iter()
        .zip(was)
        .map(|((r, top), hidden)| {
            let m = if *hidden { CUT_PIECE_KEEP } else { CUT_PIECE_MARGIN };
            let grown = firered_native_prototype::rooms::Rect { lo: [r.lo[0] - m, r.lo[1] - m], hi: [r.hi[0] + m, r.hi[1] + m] };
            segment_span(&grown, [eye.x, eye.z], [chest.x, chest.z]).is_some_and(|(_, out)| *top > CHEST && *top > eye.y + (chest.y - eye.y) * out)
        })
        .collect()
}
/// Each frame the furniture of a built room that stands between the camera and RED's chest and higher than it is hidden, the rest shown.
pub(super) fn cut_piece_view(p: Res<Preferences>, s: Res<Simulation>, camera: Query<&GlobalTransform, With<SceneCamera>>, mut pieces: Query<(&mut CutPiece, &mut Visibility)>) {
    let Some(eye) = camera.iter().next().map(|t| t.translation()) else { return };
    let head = s.displayed + Vec3::Y * 1.15;
    let rects: Vec<_> = pieces.iter().map(|(w, _)| (w.rect, w.top)).collect();
    let was: Vec<bool> = pieces.iter().map(|(w, _)| w.hidden).collect();
    let cut = if p.third_person { cut_pieces(&rects, &was, eye, head) } else { vec![false; rects.len()] };
    for ((mut w, mut v), hide) in pieces.iter_mut().zip(cut) {
        w.hidden = hide;
        let want = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
}
/// celadon-rooms-2: which tall piece (by its outline) each of the places `at` stands inside, if any: a thing on a tall cupboard takes the cupboard's own outline and
/// top for the cut, so it is hidden and shown with it and never floats in the air where the cupboard was. Its own top is not asked: what stands on a piece is
/// over the piece's top, whatever it measures from the floor or from what it stands on.
pub(super) fn ride_with(carriers: &[firered_native_prototype::rooms::Rect], at: &[[f32; 2]]) -> Vec<Option<usize>> {
    at.iter().map(|a| carriers.iter().position(|r| a[0] > r.lo[0] && a[0] < r.hi[0] && a[1] > r.lo[1] && a[1] < r.hi[1])).collect()
}
/// RC-11b: one scale on all three axes, the one that fits the piece in its cells, never more than a quarter up or
/// down (a piece the importer could find no fitting one for stays too large and is listed).
pub(super) fn fit_scale(want_w: f32, want_d: f32, own_w: f32, own_d: f32) -> f32 {
    (want_w / own_w.max(0.01)).min(want_d / own_d.max(0.01)).clamp(0.75, 1.25)
}
/// RC-11j made whole: height is never scaled. Width and depth are each squeezed as far as each must be to stay within
/// the cells (never stretched); a squeeze past a half is counted by the import and printed here.
/// The scale on the piece's own width, height, depth.
pub(super) fn squeeze_scale(want_w: f32, want_d: f32, own_w: f32, own_d: f32) -> Vec3 {
    let [w, d] = firered_native_prototype::rooms::squeeze(want_w, want_d, own_w, own_d);
    Vec3::new(w, 1., d)
}
/// A room built to FireRed's plan and dressed in Let's Go's things (design 0.9.0 C-1; firered_native_prototype::rooms):
/// Let's Go's floor and wall laid on FireRed's floor and walls (RC-14: back and side walls full height, closed at the
/// corners, the near wall low), one mat across each doorway (RC-16), and each piece standing on its cells, facing its
/// side (RC-12), at one scale (RC-11). What stands over a cell FireRed leaves open is printed (RC-11a).
/// A cut piece with its own material animation plays it (`scene_anim::play`, the deck's player). Every drawing of a piece shares its glTF material
/// instances, so all of them read one clock (start 0) and cannot pull a shared screen two ways.
/// `CutPiece` for a piece of a built room standing at `centre` (the world's frame) facing `side`, `lw` wide and `ld` deep in its own frame, `top` high;
/// None for what stands no higher than RED's chest, which the cut never takes.
fn cut_piece_of(centre: Vec3, side: firered_native_prototype::rooms::Side, lw: f32, ld: f32, top: f32) -> Option<CutPiece> {
    use firered_native_prototype::rooms::Side;
    let (w, d) = if matches!(side, Side::South | Side::North) { (lw, ld) } else { (ld, lw) };
    (top > CHEST).then(|| CutPiece { rect: footprint(centre, Vec3::new(w, 0., d)), top, hidden: false })
}
/// How far a thing hung on a wall may stand out of it before it counts as furniture for the camera's cut: a notice, a window, a poster is a few hundredths deep;
/// an elevator door's car is two units, a shutter's box half a unit.
pub(super) const WALL_PIECE_PROUD: f32 = 0.3;
pub(super) fn off_the_wall(depth: f32, scale: Vec3) -> f32 {
    depth * scale.z / 2.
}
pub(super) fn stands_out_of_its_wall(depth: f32) -> bool {
    depth > WALL_PIECE_PROUD
}
fn animate_piece(piece: &mut EntityCommands, art: &models::RoomPiece) {
    if let Some(d) = &art.anim {
        piece.insert(super::scene_anim::SceneAnimRoot { data: d.clone(), bound: None, clock_start: Some(0.) }).observe(super::scene_anim::ready);
    }
}
fn spawn_room(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, look: &models::RoomLook, plan: &firered_native_prototype::rooms::Plan) {
    use firered_native_prototype::rooms::{Class, Rect, Run, Side, WALL_HIGH};
    // rooms-shut-doors: what a switch has opened is not drawn any longer.
    let plan = &firered_native_prototype::gym_gates::as_opened(m, plan);
    let mut floor = Quads::default();
    // Design own rooms (O6, O7): the room's own floor and sides in place of the tiles and strips they cover, and its own things FireRed has no cell
    // for. FireRed's floor signs are drawn after the floor, over everything (the import makes no shell floor for a room that has them).
    let (mx, mz) = (look.shell.middle()[0], look.shell.middle()[1]);
    if let Some(scene) = &look.shell_floor {
        c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(Vec3::new(mx, 0., mz) + origin())));
    }
    for (side, scene) in look.shell_sides.iter().enumerate() {
        let (Some(scene), Some(b)) = (scene, look.shell.bounds) else { continue };
        let mut e = c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(Vec3::new(mx, 0., mz) + origin())));
        // A side the camera comes to stand behind is cut as furniture is.
        let (at, w, d) = match side {
            0 => (Vec3::new(mx, 0., b[1] - 0.5), b[2] - b[0], 0.2),
            1 => (Vec3::new(b[0] - 0.5, 0., mz), 0.2, b[3] - b[1]),
            _ => (Vec3::new(b[2] - 0.5, 0., mz), 0.2, b[3] - b[1]),
        };
        if let Some(cut) = cut_piece_of(at + origin(), Side::South, w, d, WALL_HIGH) {
            e.insert(cut);
        }
    }
    // rooms-shut-doors: a doorway a script has shut across walked floor (Silph Co. before the CARD KEY): the room's own shutter, one to a cell across
    // the way; a steel panel where the room has none (the League's doors).
    for ([w, n, e, s], across_x) in firered_native_prototype::gym_gates::shut_doors(m) {
        let (cells, mid) = if across_x { (w..=e, (n + s) as f32 / 2.) } else { (n..=s, (w + e) as f32 / 2.) };
        for k in cells {
            let at = if across_x { Vec3::new(k as f32, 0., mid) } else { Vec3::new(mid, 0., k as f32) };
            if let (Some(scene), Some((_, along_x, width))) = (&look.shut_door, &look.shell.shut) {
                let turn = Quat::from_rotation_y(if across_x == *along_x { 0. } else { std::f32::consts::FRAC_PI_2 });
                let stretch = if *along_x { Vec3::new(1. / width, 1., 1.) } else { Vec3::new(1., 1., 1. / width) };
                c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(at + origin()).with_rotation(turn).with_scale(stretch)));
            } else {
                let size = if across_x { Vec3::new(0.96, 1.2, 0.3) } else { Vec3::new(0.3, 1.2, 0.96) };
                block(c, a, at + Vec3::Y * 0.6, size, STONE);
            }
        }
    }
    for (scene, (_, at, turn, scale)) in look.extras.iter().zip(&look.shell.extras) {
        let turned = Quat::from_rotation_y(*turn as f32 * std::f32::consts::FRAC_PI_2);
        c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(Vec3::new(at[0], 0., at[1]) + origin()).with_rotation(turned).with_scale(Vec3::splat(*scale))));
    }
    for cell in plan.floor.iter().filter(|c| !look.shell.covers_floor(**c)) {
        floor.floor(Rect::of_cell(*cell), 0., look.floor.1);
    }
    // A wall one cell thick drawn as one centred partition leaves the rest of its cell bare: floor under it (the Cinnabar Gym's long ledge).
    for cell in firered_native_prototype::rooms::partition_floor(m, plan).iter().filter(|c| !look.shell.covers_floor(**c)) {
        floor.floor(Rect::of_cell(*cell), 0., look.floor.1);
    }
    floor.spawn(c, meshes, look.floor.0.clone());
    // RC-27: a pool (Misty's gym) is water below the walkways: the water's surface under each of its cells, and the walkways'
    // edges (in the floor's own picture) going down to it.
    if !plan.water.is_empty() {
        const DEPTH: f32 = 0.3;
        // D-1389: a harbour names its quay's block for them; else the floor's and the walls' pictures.
        let quay = look.water.as_ref().and_then(|w| w.bed.clone());
        // The pool's floor and the sides down to it, seen through the water.
        const BED: f32 = 0.9;
        let mut surface = Quads::default();
        let mut edges = Quads::default();
        let mut bed = Quads::default();
        for cell in &plan.water {
            let r = Rect::of_cell(*cell);
            surface.floor(r, -DEPTH, 1.);
            bed.floor(r, -BED, 1.);
            for (d, n) in [(Cell(1, 0), Vec3::NEG_X), (Cell(-1, 0), Vec3::X), (Cell(0, 1), Vec3::NEG_Z), (Cell(0, -1), Vec3::Z)] {
                let o = cell.offset(d);
                if !plan.floor.contains(&o) {
                    continue;
                }
                let (x, z) = (r.lo[0] + (r.hi[0] - r.lo[0]) * (d.0 as f32 + 1.) / 2., r.lo[1] + (r.hi[1] - r.lo[1]) * (d.1 as f32 + 1.) / 2.);
                let along = if d.0 != 0 { Vec3::new(0., 0., 0.5) } else { Vec3::new(0.5, 0., 0.) };
                let (lo, hi) = (Vec3::new(x, -BED, z) - along, Vec3::new(x, -BED, z) + along);
                let up = Vec3::new(0., BED, 0.);
                edges.quad([lo, hi, hi + up, lo + up], n, [[0., 0.], [1., 0.], [1., 0.9], [0., 0.9]]);
            }
        }
        // harbor-rooms (2): where the water meets a wall (a side that is neither floor nor water) the wall goes down to the bed, in its own picture.
        let mut skirt = Quads { rows: look.wall_rows, ..Default::default() };
        for (cell, d) in firered_native_prototype::rooms::water_walls(plan) {
            let r = Rect::of_cell(cell);
            let (x, z) = (r.lo[0] + (r.hi[0] - r.lo[0]) * (d.0 as f32 + 1.) / 2., r.lo[1] + (r.hi[1] - r.lo[1]) * (d.1 as f32 + 1.) / 2.);
            let along = if d.0 != 0 { Vec3::new(0., 0., 0.5) } else { Vec3::new(0.5, 0., 0.) };
            let (lo, hi) = (Vec3::new(x, -BED, z) - along, Vec3::new(x, -BED, z) + along);
            let up = Vec3::new(0., BED, 0.);
            let n = Vec3::new(-d.0 as f32, 0., -d.1 as f32);
            let per = look.wall.1;
            let rise = if look.wall_rows > 0. { look.wall_rows } else { per };
            let (a0, a1) = if d.0 != 0 { (lo.z, hi.z) } else { (lo.x, hi.x) };
            skirt.quad([lo, hi, hi + up, lo + up], n, [[a0 / per, BED / rise], [a1 / per, BED / rise], [a1 / per, 0.], [a0 / per, 0.]]);
        }
        skirt.spawn(c, meshes, quay.clone().unwrap_or_else(|| look.wall.0.clone()));
        // stills10-cerulean-gym-no-pool: the room's own water (Let's Go's pool); a room made before the import gave it one (Setup not run again)
        // has no `water` in its rooms.json and keeps the field's water colour.
        if let Some(e) = surface.spawn(c, meshes, look.water.as_ref().map_or_else(|| a.colors[WATER].clone(), |w| w.body.clone())) {
            c.entity(e).try_insert(PoolWater);
        }
        bed.spawn(c, meshes, quay.clone().unwrap_or_else(|| look.floor.0.clone()));
        edges.spawn(c, meshes, quay.clone().unwrap_or_else(|| look.floor.0.clone()));
    }
    // silph-fountains (BUG-2969836b): FireRed's fountain cells are one pool: the room's own water over them and one light rim round it.
    let basin = firered_native_prototype::rooms::basin_cells(plan);
    if !basin.is_empty() {
        let (surface, rim) = basin_quads(&basin);
        if let Some(e) = surface.spawn(c, meshes, look.water.as_ref().map_or_else(|| a.colors[WATER].clone(), |w| w.body.clone())) {
            c.entity(e).try_insert(PoolWater);
        }
        rim.spawn(c, meshes, a.colors[WHITE].clone());
        // FireRed's spouting jets: a column of white water from each jet's foot, a wider head on it.
        let mut jets = Quads::default();
        for foot in firered_native_prototype::rooms::basin_jets(m, &basin) {
            let at = firered_native_prototype::rooms::Rect::of_cell(foot);
            let mid = [(at.lo[0] + at.hi[0]) / 2., (at.lo[1] + at.hi[1]) / 2.];
            for (half, top) in [(0.12, JET_UP), (0.22, BASIN_WATER_UP + 0.08)] {
                jets.block(firered_native_prototype::rooms::Rect { lo: [mid[0] - half, mid[1] - half], hi: [mid[0] + half, mid[1] + half] }, top, 1.);
            }
        }
        jets.spawn(c, meshes, a.colors[WHITE].clone());
    }
    // A floor cell whose behaviour the player must see: FireRed's own picture of that cell on the room's floor.
    // Where Let's Go's room has panels for the spin and stop tiles, each tile is one of them, laid on its own cell, its arrow
    // turned to the tile's direction, its picture once to the cell (FireRed's behaviour numbers: 0x54 right, 0x55 left,
    // 0x56 up, 0x57 down, 0x58 stop).
    if !look.panels.is_empty() {
        let w = m.width();
        let mut arrows = Quads::default();
        let mut stops = Quads::default();
        for (i, b) in m.behaviors.iter().enumerate() {
            let (cx, cz) = ((i % w) as f32, (i / w) as f32);
            let (lo, hi) = ([cx - 0.5, cz - 0.5], [cx + 0.5, cz + 0.5]);
            let p = [Vec3::new(lo[0], 0.014, lo[1]), Vec3::new(hi[0], 0.014, lo[1]), Vec3::new(hi[0], 0.014, hi[1]), Vec3::new(lo[0], 0.014, hi[1])];
            let uv = match b {
                0x54 => [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
                0x55 => [[1., 0.], [0., 0.], [0., 1.], [1., 1.]],
                0x56 => [[1., 0.], [1., 1.], [0., 1.], [0., 0.]],
                0x57 => [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
                0x58 => [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
                _ => continue,
            };
            if *b == 0x58 { stops.quad(p, Vec3::Y, uv) } else { arrows.quad(p, Vec3::Y, uv) }
        }
        if let Some(mat) = look.panels.get("spin arrow") {
            arrows.spawn(c, meshes, mat.clone());
        }
        if let Some(mat) = look.panels.get("stop pad") {
            stops.spawn(c, meshes, mat.clone());
        }
    }
    // Every other marked cell (a warp pad, a floor mark), in a room with spin panels too: a panel takes its own tile's place alone.
    if let (false, Some(picture)) = (plan.marked.is_empty(), a.textures.get(&format!("{}_ground", m.id))) {
        let (mw, mh) = (m.width() as f32, m.height() as f32);
        let panelled = |cell: Cell| match m.behaviors.get(cell.1 as usize * m.width() + cell.0 as usize) {
            Some(0x54..=0x57) => look.panels.contains_key("spin arrow"),
            Some(0x58) => look.panels.contains_key("stop pad"),
            _ => false,
        };
        let mut marks = Quads::default();
        for cell in plan.marked.iter().filter(|c| !panelled(**c)) {
            let r = Rect::of_cell(*cell);
            let p = [Vec3::new(r.lo[0], 0.012, r.lo[1]), Vec3::new(r.hi[0], 0.012, r.lo[1]), Vec3::new(r.hi[0], 0.012, r.hi[1]), Vec3::new(r.lo[0], 0.012, r.hi[1])];
            marks.quad(p, Vec3::Y, p.map(|v| [(v.x + 0.5) / mw, (v.z + 0.5) / mh]));
        }
        marks.spawn(c, meshes, picture.clone());
    }
    let sheet = look.wall_once.then(|| [-0.5, -0.5, m.width() as f32, m.height() as f32]);
    let mut walls = Quads { rows: look.wall_rows, sheet, ..Default::default() };
    let (drawn, raised) = firered_native_prototype::rooms::standing_walls(m, firered_native_prototype::rooms::drawn_walls(m, &plan));
    // O6: a side of the room's own shell stands in place of that side's strip.
    let drawn: Vec<_> = drawn.into_iter().filter(|b| !look.shell.covers_wall(b.rect)).collect();
    let in_world = |r: Rect| Rect { lo: [r.lo[0] + origin().x, r.lo[1] + origin().z], hi: [r.hi[0] + origin().x, r.hi[1] + origin().z] };
    // D-861: the full-height walls are cut away while they stand between the camera and RED (`CutWall`), a whole run at a time
    // (rooms::cut_runs): each run is one piece over its own boxes, drawn as they always were.
    // bedroom-desk-slab: the foot ledge at the foot of a run (and its cap) is part of that run: it is cut away with it, never left standing over RED's legs.
    let side_quads = || -> [Option<(Quads, f32)>; 4] { std::array::from_fn(|k| look.wall_sides[k].as_ref().map(|(_, per, rows)| (Quads { rows: *rows, ..Default::default() }, *per))) };
    let outer = |r: Rect| firered_native_prototype::rooms::outer_sides(r, &plan.floor);
    let cut = firered_native_prototype::rooms::cut_runs(&drawn);
    let foot = firered_native_prototype::rooms::run_ledges(&drawn, &cut);
    for ((run, boxes), ledges) in cut.into_iter().zip(&foot) {
        let mut own = Quads { rows: look.wall_rows, sheet, ..Default::default() };
        let mut sides = side_quads();
        for &i in &boxes {
            own.block_by_sides(drawn[i].rect, drawn[i].height, look.wall.1, outer(drawn[i].rect), &mut sides);
        }
        for &i in ledges {
            own.block(drawn[i].rect, drawn[i].height, look.wall.1);
        }
        for cap in firered_native_prototype::rooms::ledge_caps(&ledges.iter().map(|&i| drawn[i].clone()).collect::<Vec<_>>()) {
            own.block(cap.rect, cap.height, look.wall.1);
        }
        if let Some(e) = own.spawn(c, meshes, look.wall.0.clone()) {
            c.entity(e).try_insert(CutWall { rect: in_world(run) });
        }
        for (k, side) in sides.into_iter().enumerate() {
            if let Some(e) = side.and_then(|(q, _)| q.spawn(c, meshes, look.wall_sides[k].as_ref().unwrap().0.clone())) {
                c.entity(e).try_insert(CutWall { rect: in_world(run) });
            }
        }
    }
    // A roof room stands on its tower (rooms::roof_body): the building goes down under it, so the floor hangs on no sky.
    if let Some(r) = firered_native_prototype::rooms::roof_body(m, &plan) {
        let [x, z] = r.centre();
        let [w, d] = r.size();
        block(c, a, Vec3::new(x, -4.01, z), Vec3::new(w, 8., d), BLUE);
    }
    // The near wall stands on up from its low box, cut away while the camera is behind it (rooms::near_wall_runs).
    for run in firered_native_prototype::rooms::near_wall_runs(m, &plan, &drawn) {
        let mut upper = Quads { rows: look.wall_rows, ..Default::default() };
        upper.upper(run, firered_native_prototype::rooms::WALL_LOW, WALL_HIGH, look.wall.1);
        if let Some(e) = upper.spawn(c, meshes, look.wall.0.clone()) {
            c.entity(e).try_insert((CutWall { rect: in_world(run) }, NearWall));
        }
    }
    let with_wall: std::collections::HashSet<usize> = foot.iter().flatten().copied().collect();
    let mut loose_sides = side_quads();
    for (_, b) in drawn.iter().enumerate().filter(|(i, b)| b.height != WALL_HIGH && !with_wall.contains(i)) {
        walls.block_by_sides(b.rect, b.height, look.wall.1, outer(b.rect), &mut loose_sides);
    }
    for (k, side) in loose_sides.into_iter().enumerate() {
        if let Some((q, _)) = side {
            q.spawn(c, meshes, look.wall_sides[k].as_ref().unwrap().0.clone());
        }
    }
    // 0.17.2: a cell that blocks the player is never drawn as open floor. A blocking cell its piece leaves open (a counter shorter than
    // its group, the corner of a reception counter, a desk of legs) is covered by the room's own piece of that kind: a counter's run is
    // lengthened with the counter's own mesh and material (turning the corner as FireRed's tiles do), anything else stands as the room's
    // piece of its kind, one to a cell. Only a kind with no piece to stand gets a block of the room's wall, in its own picture.
    spawn_fill(c, a, &mut walls, m, plan, look);
    walls.spawn(c, meshes, look.wall.0.clone());
    // The wall's second picture (a cabin's wood frame), over the sides of the wall runs that reach the band: its end strips stand at
    // the ends of a run of wall, not at every cell's edge (rooms::wall_runs; the Vermilion Center's striped wall).
    for trim in &look.trim {
        // The runs that reach the cut-away wall height each carry their own cut (a run of trim goes with its wall); the others are one mesh (the line's batching).
        let mut frame = Quads::default();
        for b in firered_native_prototype::rooms::wall_runs(&drawn).iter().filter(|b| b.height >= trim.band.1.min(WALL_HIGH)) {
            if b.height == WALL_HIGH {
                let mut own = Quads::default();
                own.trim(b.rect, trim.band, b.height, trim.post, trim.cells);
                if let Some(e) = own.spawn(c, meshes, trim.material.clone()) {
                    c.entity(e).try_insert(CutWall { rect: in_world(b.rect) });
                }
            } else {
                frame.trim(b.rect, trim.band, b.height, trim.post, trim.cells);
            }
        }
        frame.spawn(c, meshes, trim.material.clone());
    }
    // RC-11g: the wall's foot is capped (room-low-blocks (a): in the wall's own picture, never the plain WOOD colour).
    let mut caps = Quads { rows: look.wall_rows, sheet, ..Default::default() };
    let loose: Vec<_> = drawn.iter().enumerate().filter(|(i, _)| !with_wall.contains(i)).map(|(_, b)| b.clone()).collect();
    for b in firered_native_prototype::rooms::ledge_caps(&loose) {
        caps.block(b.rect, b.height, look.wall.1);
    }
    caps.spawn(c, meshes, look.wall.0.clone());
    // RC-16: one mat per doorway, reaching its opening; nothing else beyond the room's last row.
    let doors: Vec<firered_native_prototype::Mat> = plan
        .door_mats
        .iter()
        .map(|cells| {
            let out = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| cells.iter().any(|c| plan.openings.contains(&c.offset(*d))));
            firered_native_prototype::Mat { cells: cells.clone(), out }
        })
        .collect();
    spawn_mats(c, a, meshes, &doors);
    // D-562: the way out is not black: its opening cells are filled with the daylight outside, a slab on the floor and an upright pane
    // across the outer edge (the way the mat faces), unlit, see-through (added light, never a solid) and tinted by the hour (`daynight_scene::exit_light`).
    for (o, at, pane) in exit_panes(plan) {
        let mut light = |at: Vec3, size: Vec3| c.spawn((geo(), ExitLight, Mesh3d(a.cube.clone()), MeshMaterial3d(a.mat_exit.clone()), Transform::from_translation(at + origin()).with_scale(size), NotShadowCaster)).id();
        light(Vec3::new(o.0 as f32, 0.02, o.1 as f32), Vec3::new(1., 0.04, 1.));
        let e = light(at, pane);
        c.entity(e).try_insert(ExitPane { out: ((at.x - o.0 as f32) * 2., (at.z - o.1 as f32) * 2.) });
        // The pane of a way out in a full-height wall goes with that wall when the camera stands behind it (BUG-ded6b030: left standing
        // in the cut, it was a glowing sheet over RED).
        if firered_native_prototype::rooms::in_full_height_wall(plan, o) {
            c.entity(e).try_insert(CutWall { rect: in_world(footprint(at, pane)) });
        }
    }
    let mut corner_rows = Vec::new();
    // celadon-rooms-2: the tall pieces that take the camera's cut, and the other pieces of the room (with the place they stand at): one that stands inside a
    // tall piece's outline stands on it (a plant or a television on a cupboard) and goes with it (`ride_with`).
    let mut carriers: Vec<CutPiece> = Vec::new();
    let mut riders: Vec<(Entity, [f32; 2])> = Vec::new();
    for (pi, p) in plan.pieces.iter().enumerate() {
        // The Vermilion Gym's beams are drawn once, by gym_beams (they switch off with the puzzle): the room's made "electric barrier" piece would show a second, never-switching beam on the same cells.
        if p.kind == "electric barrier" && m.id == firered_native_prototype::gym_beams::MAP {
            continue;
        }
        if p.kind == "fountain" {
            continue; // silph-fountains (BUG-2969836b): the whole pool is one basin, below (basin_quads)
        }
        let Some(art) = look.pieces.get(&p.kind) else { continue };
        let Some(scene) = art.scene.clone() else { continue }; // drawn with the piece it joins (RC-13)
        // RC-11k: one piece over the whole group's box, laid once (at the group's first rectangle).
        let whole = art.whole.and_then(|sq| p.group.map(|(g, first)| (g, first, sq)));
        if whole.is_some_and(|(_, first, _)| !first) {
            continue;
        }
        // RC-13: one piece over the cells of both kinds.
        let partner = art.joins.as_ref().and_then(|k| {
            plan.pieces.iter().find(|q| &q.kind == k && q.cells.iter().any(|a| p.cells.iter().any(|b| (a.0 - b.0).abs() + (a.1 - b.1).abs() == 1)))
        });
        let rect = whole.map(|(g, _, _)| g).unwrap_or_else(|| partner.map_or(p.rect, |q| Rect {
            lo: [p.rect.lo[0].min(q.rect.lo[0]), p.rect.lo[1].min(q.rect.lo[1])],
            hi: [p.rect.hi[0].max(q.rect.hi[0]), p.rect.hi[1].max(q.rect.hi[1])],
        }));
        let rect = firered_native_prototype::rooms::on_its_foot(&p.kind, &p.cells, rect);
        // bedroom-notice-floats (BUG-75f15f3f): a thing hung on a thin wall lies on that wall's face, not on its cell's edge.
        let rect = if p.class == Class::Wall { firered_native_prototype::rooms::on_wall_face(&drawn, p.front, firered_native_prototype::rooms::on_raised_face(&raised, p.front, rect)) } else { rect };
        let [w, d] = rect.size();
        // RC-11n: the side the plan gives; a piece is never turned to fit. RC-11k: the one piece over a later group that is the first turned
        // stands turned the same (rooms::whole_side, BUG-a9d0ae7c).
        let side = if whole.is_some() { firered_native_prototype::rooms::whole_side(plan, pi) } else { p.stairs.map_or(p.front, |(_, entry)| entry) };
        let (want_w, want_d) = if matches!(side, Side::South | Side::North) { (w, d) } else { (d, w) };
        // BUG-ed438ef8: the whole counter is not drawn over a group it does not fit, nor shrunk onto a single cell: the bar stands there.
        if let Some((sx, sz)) = art.whole {
            if !firered_native_prototype::rooms::whole_is_laid(&p.kind, p.group.map(|_| [want_w, want_d]), [art.size.x, art.size.z], [sx, sz], art.run.is_some()) {
                continue;
            }
        }
        // BUG-cf3f1557: a kind the import fitted to each of its runs (rooms.json `fitted`) lays the file made for this run; without `fitted`, or
        // with no file for this run, it lays the kind's own as before (rooms::fitted_index).
        let first = p.cells.iter().min_by_key(|c| (c.1, c.0)).map_or([0, 0], |c| [c.0, c.1]);
        let fit = firered_native_prototype::rooms::fitted_index(&art.fitted.iter().map(|f| (f.0, f.3)).collect::<Vec<_>>(), want_w, want_d, first).map(|i| &art.fitted[i]);
        let (scene, art_size, art_base_back) = fit.map_or((scene, art.size, art.base_back), |f| (f.1.clone(), f.2, 0.));
        let mut s = if p.class == Class::Wall { (want_w / art_size.x).clamp(0.75, 1.25) } else { fit_scale(want_w, want_d, art_size.x, art_size.z) };
        if p.stairs.is_some_and(|(up, _)| up) {
            // RC-16: stairs rise no higher than the room's wall.
            s = s.min(WALL_HIGH / art_size.y);
        }
        // RC-15: a floor covering is laid exactly on its cells, stretched on each axis by itself; RC-11k, RC-11j: a
        // piece keeps its height and may be squeezed along its depth or width alone.
        // RC-19 (i): a kind that repeats is laid as N whole pieces side by side (and in rows) over its cells.
        // BL-3291: and so is one that would leave a thing FireRed lays on its cells in the air (rooms::laid_whole).
        // A piece on its own cells is laid by rooms::lay_piece (repeat, squeeze, against the wall, clear of open cells): the one function the
        // room tests lay it with too.
        let laid = (whole.is_none() && partner.is_none() && p.class == Class::Piece && p.stairs.is_none())
            .then(|| firered_native_prototype::rooms::lay_piece(m, plan, p, side, [art_size.x, art_size.z], art_base_back, art.repeat));
        let repeat = laid.and_then(|(_, _, r)| r);
        let mut scale = if let Some((_, [sx, sz], _)) = laid {
            Vec3::new(sx, 1., sz)
        } else if p.class == Class::Cover || p.class == Class::Cushion && p.stand {
            Vec3::new(want_w / art_size.x, 1., want_d / art_size.z)
        } else if let Some((_, _, (sx, sz))) = whole {
            Vec3::new(sx, 1., sz)
        } else if p.class == Class::Wall {
            Vec3::new(s, 1., 1.)
        } else {
            // RC-11j made whole: height is never scaled; each floor axis is squeezed as far as it must be.
            squeeze_scale(want_w, want_d, art_size.x, art_size.z)
        };
        let [cx, cz] = rect.centre();
        let mut at = Vec3::new(cx, 0., cz);
        if let Some(([x, z], _, _)) = laid {
            (at.x, at.z) = (x, z);
        }
        let front = Vec3::new(side.step().0 as f32, 0., side.step().1 as f32);
        if p.class == Class::Wall {
            // On the wall's face, its back against it.
            at += front * off_the_wall(art_size.z, scale);
            // RC-18: it hangs clear above what stands in front of it.
            at.y += wall_piece_lift(plan, look, p, art.bottom, side);
            // BUG-c0f42b3f: over a low block and no full wall it comes down onto the block (a vent hung in the air).
            if !reaches_the_floor(&p.kind) && p.kind != "cabin door" {
                at.y -= firered_native_prototype::rooms::hung_drop(&drawn, p.front, rect, at.y + art.bottom, at.y + art.bottom + art_size.y);
            }
        } else if p.against_wall && p.stairs.is_none() && laid.is_none() {
            // Its back against the wall it stands at: by what touches the floor, not by the box round all of it (RC-17); a
            // repeated piece's rows together stand against it.
            let rows = repeat.map_or(1, |r| r.n.1);
            let [x, z] = firered_native_prototype::rooms::against_wall_at([at.x, at.z], side, want_d, rows, art_size.z * scale.z, art_base_back * scale.z);
            (at.x, at.z) = (x, z);
        }
        let rotation = Quat::from_rotation_y(side.yaw());
        let mirror = partner.is_some() && {
            let across = (Vec3::new(p.rect.centre()[0], 0., p.rect.centre()[1]) - Vec3::new(cx, 0., cz)).dot(rotation * Vec3::X);
            across.abs() > 0.01 && across.signum() != art.react.signum()
        };
        let scene = if mirror { art.mirror.clone().unwrap_or(scene) } else { scene };
        // RC-27, RC-28: a piece stands on FireRed's own cells for it: its drawn outline never covers a cell FireRed leaves open nor
        // a stairwell's cells (a way up or down is kept clear). Where the wall or base offset would, the piece stands on its cells'
        // centre; where it still would, it is squeezed to its own cells (a listed fault, counted below).
        if p.class == Class::Piece && !p.stand && whole.is_none() && repeat.is_none() && p.stairs.is_none() && laid.is_none() {
            let ([x, z], [sx, sz]) = firered_native_prototype::rooms::keep_clear(m, plan, [at.x, at.z], [cx, cz], side, [art_size.x, art_size.z], [scale.x, scale.z], [w, d]);
            (at.x, at.z, scale.x, scale.z) = (x, z, sx, sz);
        }
        // RC-11a: the drawn outline after placing, and the open cells it stands over.
        // (A piece over a whole group is checked by the import on its own footprint, RC-11k.)
        if p.class == Class::Piece && !p.stand && whole.is_none() {
            let outline = firered_native_prototype::rooms::drawn_outline([at.x, at.z], side, [art_size.x, art_size.z], [scale.x, scale.z]);
            let over = firered_native_prototype::rooms::open_cover(m, outline);
            if !over.is_empty() {
                eprintln!("[rooms] over open: {} {} at {:?}: {:?}", m.source, p.kind, p.cells[0], over.iter().map(|(c, f)| format!("({},{}) {:.2}", c.0, c.1, f)).collect::<Vec<_>>());
            }
        }
        if scale.x < 0.5 || scale.z < 0.5 {
            eprintln!("[rooms] squeezed past a half: {} {} at {:?} (width {:.2}, depth {:.2})", m.source, p.kind, p.cells[0], scale.x, scale.z);
        }
        // 0.19.0: a row of a counter cut into rectangles (an L round every Mart's clerk), in every room, released or not, is kept for
        // `corner_bars` below: its outline as laid, and the turn that lays its bar's own x (room_cover.straight_run, made along the piece's
        // long side: a deep piece's bar was turned a quarter to make it) along the piece's long side, turned with the piece.
        if let (Some(_), Some((run, run_size))) = (p.group, art.run.as_ref()) {
            if whole.is_none() && partner.is_none() && p.stairs.is_none() && p.class == Class::Piece {
                let row = firered_native_prototype::rooms::laid_row(pi, [at.x, at.z], side, [art_size.x, art_size.z], [scale.x, scale.z], repeat, want_w);
                let deep = art_size.z > art_size.x;
                let turn = if deep { Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
                // The world axis the piece's long side lies along: facing south or north a deep piece's depth lies along z, else along x.
                let piece_long = usize::from(matches!(side, Side::South | Side::North) == deep);
                corner_rows.push((row, rotation * turn, piece_long, run.clone(), *run_size));
            }
        }
        if p.stairs.is_some_and(|(up, _)| !up) {
            // A stairwell: the floor below it, its sides in the room's wall picture, as deep as the flight goes (stairwell-box).
            let (x0, z0, x1, z1) = (p.rect.lo[0], p.rect.lo[1], p.rect.hi[0], p.rect.hi[1]);
            shaft_quads([x0, z0], [x1, z1], art.bottom, look.wall.1, look.wall_rows).spawn(c, meshes, look.wall.0.clone());
        }
        if let Some(run) = repeat.filter(|r| r.exact) {
            // K5: N whole pieces at true size, centred on the run; what is left of the run is the fill's (the bare cells the import lists).
            let (pw, pd) = (art_size.x * scale.x, art_size.z * scale.z);
            let (nw, nd) = run.n;
            for ix in 0..nw {
                for iz in 0..nd {
                    let local = Vec3::new((ix as f32 + 0.5) * pw - nw as f32 * pw / 2., 0., (iz as f32 + 0.5) * pd - nd as f32 * pd / 2.);
                    let mut piece = c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(at + rotation * local + origin()).with_rotation(rotation).with_scale(scale)));
                    animate_piece(&mut piece, art);
                    if let Some(cut) = (p.class == Class::Piece).then(|| cut_piece_of(at + rotation * local + origin(), side, pw, pd, art.bottom + art_size.y)).flatten() {
                        carriers.push(cut);
                        piece.insert(cut);
                    } else if p.class == Class::Piece {
                        riders.push((piece.id(), [at.x + origin().x, at.z + origin().z]));
                    }
                }
            }
            continue;
        }
        if let Some(Run { n: (nw, nd), .. }) = repeat {
            let (cw, cd) = (want_w / nw as f32, art_size.z * scale.z);
            let used_d = nd as f32 * cd;
            for ix in 0..nw {
                for iz in 0..nd {
                    let local = Vec3::new((ix as f32 + 0.5) * cw - want_w / 2., 0., (iz as f32 + 0.5) * cd - used_d / 2.);
                    let mut piece = c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(at + rotation * local + origin()).with_rotation(rotation).with_scale(scale)));
                    animate_piece(&mut piece, art);
                    if let Some(cut) = (p.class == Class::Piece).then(|| cut_piece_of(at + rotation * local + origin(), side, cw, cd, art.bottom + art_size.y)).flatten() {
                        carriers.push(cut);
                        piece.insert(cut);
                    } else if p.class == Class::Piece {
                        riders.push((piece.id(), [at.x + origin().x, at.z + origin().z]));
                    }
                }
            }
            continue;
        }
        let mut piece = c.spawn((geo(), SceneRoot(scene), Transform::from_translation(at + origin()).with_rotation(rotation).with_scale(scale)));
        animate_piece(&mut piece, art);
        // elevator-door-cut: a thing hung on a wall that stands out of it (an elevator door's car, a shutter's box) is as much in the way as furniture.
        // hideout-white-panel: and a tall thing with no full wall behind it (the Hideout's elevator door on a block in the floor) stands free in the room.
        let proud = p.class == Class::Wall && (stands_out_of_its_wall(art_size.z * scale.z) || art_size.y > 1.5 && firered_native_prototype::rooms::stands_free(&drawn, p.front, rect));
        if let Some(cut) = ((p.class == Class::Piece || proud) && p.stairs.is_none()).then(|| cut_piece_of(at + origin(), side, art_size.x * scale.x, art_size.z * scale.z, if proud { at.y } else { 0. } + art.bottom + art_size.y)).flatten() {
            carriers.push(cut);
            piece.insert(cut);
        } else if p.class == Class::Piece && p.stairs.is_none() {
            riders.push((piece.id(), [at.x + origin().x, at.z + origin().z]));
        }
        let id = piece.id();
        // bedroom-notice-floats (BUG-75f15f3f): a thing hung flat on a full-height wall goes with that wall while the camera cuts it away (RED's notice stood in the air).
        if p.class == Class::Wall && !proud && p.kind != "cabin door" {
            if let Some(run) = firered_native_prototype::rooms::hung_cut_run(&drawn, p.front, rect) {
                c.entity(id).try_insert(CutWall { rect: in_world(run) });
            }
        }
        // ssanne-cabin-door: a cabin door stands in a full-height wall; the leaf goes with the run of wall it is set in while the camera cuts
        // that wall away (it stood alone between the camera and RED when he came in).
        if p.kind == "cabin door" {
            if let Some(run) = firered_native_prototype::rooms::door_cut_run(&drawn, p.cells[0]) {
                c.entity(id).try_insert(CutWall { rect: in_world(run) });
            }
        }
        // 0.12.0: where a Sea Cottage machine or its cable stands as drawn (the box of the placed piece), for the lights of Bill's
        // scene (teleporter_screen.rs); a machine's door cut from it is laid on the same spot and moves by itself.
        if p.class == Class::Piece && matches!(p.kind.as_str(), "teleporter" | "cable") {
            let (hx, hz) = if matches!(side, Side::South | Side::North) { (art_size.x, art_size.z) } else { (art_size.z, art_size.x) };
            let (ox, oz) = if matches!(side, Side::South | Side::North) { (scale.x, scale.z) } else { (scale.z, scale.x) };
            let lo = Vec3::new(at.x - hx * ox / 2., at.y + art.bottom * scale.y, at.z - hz * oz / 2.);
            let hi = Vec3::new(at.x + hx * ox / 2., at.y + (art.bottom + art_size.y) * scale.y, at.z + hz * oz / 2.);
            // A box of the piece's own frame in the room: turned to its side, scaled as the piece is.
            let turn = |v: Vec3| at + rotation * Vec3::new(v.x * scale.x, v.y * scale.y, v.z * scale.z);
            let lamp = art.lamp.map(|(l, h)| (turn(l).min(turn(h)), turn(l).max(turn(h))));
            c.entity(id).try_insert(super::teleporter_screen::PlacedPiece { map: m.id.clone(), kind: p.kind.clone(), lo, hi, front: side, lamp, lamp_mesh: art.lamp_mesh.clone().map(|m| (m, Transform::from_translation(at + origin()).with_rotation(rotation).with_scale(scale))) });
            if let Some(door) = &art.door {
                let (a, z) = (turn(door.lo), turn(door.hi));
                c.spawn((
                    geo(),
                    SceneRoot(door.scene.clone()),
                    Transform::from_translation(at + origin()).with_rotation(rotation).with_scale(scale),
                    super::teleporter_screen::PlacedDoor { map: m.id.clone(), base: at + origin(), scale, lo: a.min(z), hi: a.max(z) },
                ));
            }
        }
    }
    let centres: Vec<[f32; 2]> = riders.iter().map(|r| r.1).collect();
    for (rider, on) in riders.iter().zip(ride_with(&carriers.iter().map(|k| k.rect).collect::<Vec<_>>(), &centres)) {
        if let Some(i) = on {
            c.entity(rider.0).try_insert(carriers[i]);
        }
    }
    // 0.19.0: a counter round a corner is closed (rooms::corner_bars): the counter's straight bar from a row's end to the side of the row it
    // meets, as deep as the row. The bar's own x lies along the row (a row may run along the piece's short side, as the Pokemon Tower's
    // counter facing west runs along z: then the bar is turned a quarter more); its length is the gap's, its height the piece's own.
    let rows: Vec<_> = corner_rows.iter().map(|(r, ..)| r.clone()).collect();
    for (i, bar) in firered_native_prototype::rooms::corner_bars(plan, &rows) {
        let (row, turned, piece_long, run, size) = &corner_rows[i];
        let (along, across) = (bar.size()[row.long], bar.size()[1 - row.long]);
        let rotation = if *piece_long == row.long { *turned } else { *turned * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) };
        let [bx, bz] = bar.centre();
        let s = Vec3::new(along / size.x, 1., across / size.z);
        c.spawn((geo(), SceneRoot(run.clone()), Transform::from_translation(Vec3::new(bx, 0., bz) + origin()).with_rotation(rotation).with_scale(s)));
    }
}
/// RC-18: how far a thing hung on a wall is lifted so that its lowest point clears the tallest piece that stands in
/// front of it by a hand's breadth (the Center's wall map, half hidden by the shelf under it). Never past the wall's top.
/// A door or doorway hung on a wall stands on the floor: it is never lifted over what stands before it (the Day Care's back doorway hung over
/// the counter and read as a blackboard).
fn reaches_the_floor(kind: &str) -> bool {
    kind.ends_with("door") || kind.ends_with("doorway")
}
fn wall_piece_lift(plan: &firered_native_prototype::rooms::Plan, look: &models::RoomLook, p: &firered_native_prototype::rooms::Piece, bottom: f32, side: firered_native_prototype::rooms::Side) -> f32 {
    use firered_native_prototype::rooms::{Class, Side, WALL_HIGH};
    if reaches_the_floor(&p.kind) {
        return 0.;
    }
    let (along, across) = if matches!(side, Side::South | Side::North) { (0, 1) } else { (1, 0) };
    let tallest = plan
        .pieces
        .iter()
        .filter(|q| q.class == Class::Piece && !q.stand && q.stairs.is_none() && !std::ptr::eq(*q, p))
        .filter(|q| q.rect.hi[along] > p.rect.lo[along] + 0.05 && q.rect.lo[along] < p.rect.hi[along] - 0.05)
        .filter(|q| (q.rect.centre()[across] - p.rect.centre()[across]).abs() <= 1.6)
        .filter_map(|q| look.pieces.get(&q.kind).map(|a| a.size.y))
        .fold(0., f32::max);
    let lift = (tallest + 0.08 - bottom).max(0.);
    let top = look.pieces.get(&p.kind).map_or(0., |a| a.size.y + a.bottom);
    lift.min((WALL_HIGH - top).max(0.))
}
/// The kit's flower on each of a map's flower cells, at the ground's height there.
fn spawn_model_beds(c: &mut Commands, flower: &Handle<Scene>, map: &firered_native_prototype::Map, lift: &dyn Fn(f32, f32) -> f32) {
    for (z, row) in map.tiles.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, tile)| *tile == b'f') {
            let (fx, fz) = (x as f32, z as f32);
            piece(c, flower, Vec3::new(fx, lift(fx, fz), fz), x * 11 + z * 5, 1., 0.04);
        }
    }
}
/// The height of a stairs' first step, in cells (Let's Go's stairs rise about this much a step).
const STEP_RISE: f32 = 0.18;
/// The faces of a stairwell's shaft over the floor rectangle `lo`..`hi`, `deep` below the floor: its four sides and its bottom, each one face that
/// looks inward (from outside, a stairs at the room's near edge, nothing is drawn).
fn shaft_faces(lo: [f32; 2], hi: [f32; 2], deep: f32) -> [([Vec3; 4], Vec3); 5] {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let side = |a: [f32; 2], b: [f32; 2], n: Vec3| ([at(a[0], 0., a[1]), at(b[0], 0., b[1]), at(b[0], deep, b[1]), at(a[0], deep, a[1])], n);
    [
        side(lo, [hi[0], lo[1]], Vec3::Z),
        side([lo[0], hi[1]], hi, Vec3::NEG_Z),
        side(lo, [lo[0], hi[1]], Vec3::X),
        side([hi[0], lo[1]], hi, Vec3::NEG_X),
        ([at(lo[0], deep, lo[1]), at(hi[0], deep, lo[1]), at(hi[0], deep, hi[1]), at(lo[0], deep, hi[1])], Vec3::Y),
    ]
}
/// A stairwell under a flight that reaches down to `flight` (the piece's lowest point, under 0): deep enough for every step (at least 1.3), its faces
/// in the wall's picture, once to `per` cells along and `rows` down, as the walls have it.
fn shaft_quads(lo: [f32; 2], hi: [f32; 2], flight: f32, per: f32, rows: f32) -> Quads {
    let deep = flight.min(-1.3) - 0.05;
    let down = if rows > 0. { rows } else { per };
    let mut out = Quads { rows, ..Default::default() };
    for (corners, normal) in shaft_faces(lo, hi, deep) {
        let uv = corners.map(|v| if normal.y != 0. { [v.x / per, v.z / per] } else { [(if normal.x != 0. { v.z } else { v.x }) / per, -v.y / down] });
        out.quad(corners, normal, uv);
    }
    out
}
/// R8 (ROOM-LOW-BLOCKS-1221): the first steps of a room's stairs as one block to a run, in the material of the stairs piece the step belongs to
/// (`skins`, by kind). A step of a kind the room has no stairs piece of gets no block.
fn step_blocks<M: Clone>(up: &[(Cell, &str)], skins: &std::collections::HashMap<String, M>) -> Vec<(M, Vec<firered_native_prototype::rooms::Rect>)> {
    let mut by: std::collections::BTreeMap<&str, Vec<Cell>> = Default::default();
    for &(c, kind) in up.iter().filter(|(_, kind)| skins.contains_key(*kind)) {
        by.entry(kind).or_default().push(c);
    }
    by.into_iter().map(|(kind, cells)| (skins[kind].clone(), firered_native_prototype::rooms::step_runs(&cells))).collect()
}
fn piece(c: &mut Commands, scene: &Handle<Scene>, at: Vec3, seed: usize, size: f32, sway: f32) {
    let (_, sway, transform) = piece_parts(scene, at + origin(), seed, size, sway);
    spawn_scene(c, scene, (geo(), sway, transform));
}
/// What a kit piece is made of: its scene, its sway and its place, with the small deterministic yaw and scale jitter that
/// makes repeated pieces read as natural. The one rule for a piece, whoever keeps it (`piece`, the border fill's trees).
fn piece_parts(scene: &Handle<Scene>, at: Vec3, seed: usize, size: f32, sway: f32) -> (SceneRoot, Sway, Transform) {
    let yaw = (seed % 12) as f32 * 0.52;
    let scale = size * (0.92 + (seed % 5) as f32 * 0.04);
    let rotation = Quat::from_rotation_y(yaw);
    (SceneRoot(scene.clone()), Sway { base: rotation, phase: (seed % 97) as f32 * 0.37, amount: sway },
        Transform::from_translation(at).with_rotation(rotation).with_scale(Vec3::splat(scale)))
}
/// One tree of the border fill, kept across crossings (area-change stutter): a tree is the owner map's own cell, so the same
/// cell is the same tree whichever map the player stands on, and a border moves it instead of making it again.
pub(super) type TreeKey = (u64, i32, i32, AssetId<Scene>);
#[derive(Component)]
pub(super) struct BorderTree(TreeKey);
/// A tree the border fill wants, in the current map's frame.
#[derive(Clone)]
pub(super) struct TreeSpec {
    key: TreeKey,
    scene: Handle<Scene>,
    at: Vec3,
    seed: usize,
}
/// How close to a border (tiles) the player has to come before the terrain of the maps beyond it is built ahead, and how far he has
/// to be from it again before what was built is dropped.
/// Logs the time of a system that took over 3 ms (`[SLOW]`), when it ends.
struct Slow(&'static str, std::time::Instant);
impl Slow {
    fn new(name: &'static str) -> Self {
        Slow(name, std::time::Instant::now())
    }
}
impl Drop for Slow {
    fn drop(&mut self) {
        let ms = self.1.elapsed().as_secs_f32() * 1000.;
        super::title_gate::system_time(self.0, ms);
        super::crossing_log::note_system(self.0, ms);
        if ms > 3. {
            eprintln!("[SLOW] t={:.3} {} {ms:.1} ms", super::stutter_smoke::seconds(), self.0);
        }
    }
}
const AHEAD_NEAR: i32 = 8;
const AHEAD_DROP: i32 = 12;
/// How far from a border (tiles) the player has to be for the Let's Go scene FILES of the maps across it to be asked for (crossing-ahead):
/// twice `AHEAD_NEAR`, so they have landed by the time the pieces are made at `AHEAD_NEAR`; let go beyond `AHEAD_FAR_DROP` (no thrash at the line).
pub(super) const AHEAD_FAR: i32 = 2 * AHEAD_NEAR;
const AHEAD_FAR_DROP: i32 = AHEAD_FAR + 4;
/// How much nearer another border has to be (tiles) before the held border is given up for it: on a small map with two borders in reach the
/// pick would otherwise flip at the middle, letting one set go and reading the other each time the player walks over the line.
const AHEAD_SWITCH: i32 = AHEAD_FAR_DROP - AHEAD_FAR;
/// The most one frame spends making terrain ahead (milliseconds); a slice stops after the row in which it passes this, and a row
/// of a map's ground costs well under a millisecond.
const AHEAD_SLICE_MS: f32 = 2.0;
/// The terrain (own ground and floor) of the maps a border's crossing will bring into view, made a slice a frame while the player
/// walks toward it, so the crossing only keeps it (`rebuild`). Its pieces carry their map's `MapPiece` like all others, and sit in
/// the frame of the map the player is on; `rebuild` moves them with the rest.
#[derive(Resource, Default)]
pub(super) struct TerrainAhead {
    /// Maps whose terrain is whole.
    ready: Vec<u64>,
    /// The map being made, with the map whose view it comes into, and where it stands.
    job: Option<AheadJob>,
    /// Every map with pieces here (whole or not).
    held: Vec<u64>,
    /// The map the pieces are in the frame of.
    frame: String,
    /// Maps a crossing found in view with no terrain made, left to `build_ahead` (`terrain_waits_for_slices`); a rebuild sets them.
    late: Vec<String>,
}
struct AheadJob {
    id: String,
    via: String,
    floor: bool,
    row: i32,
    /// The floor's rows are all made; the strips past the map's edge are the next slice's.
    outer: bool,
}
impl TerrainAhead {
    fn holds(&self, tag: u64) -> bool {
        self.held.contains(&tag)
    }
    pub(super) fn clear(&mut self) {
        self.ready.clear();
        self.held.clear();
        self.job = None;
    }
}
/// A map's ground can be pre-built when `rebuild` would draw it by its own model (or, floor only, a Let's Go area).
fn terrain_wanted(scenery: &models::Scenery, preferences: &Preferences, id: &str) -> bool {
    preferences.letsgo_scenery && scenery.scenes.contains_key(id) && scenery.heights.contains_key(id)
}
/// The maps to make terrain for now, each with the map whose view it comes into: the maps in view of a neighbour across a border the
/// player is within `limit` tiles of, that are not in view of the map he is on.
fn ahead_plan(s: &Simulation, scenery: &models::Scenery, preferences: &Preferences, limit: i32) -> Vec<(String, String)> {
    plan_for(&s.world, &s.game.map, (s.game.position.0, s.game.position.1), limit, &|id| terrain_wanted(scenery, preferences, id))
}
/// `ahead_plan` for a player at a place on a map, with `wanted` saying which maps are made ahead at all.
fn plan_for(world: &firered_native_prototype::World, map: &str, at: (i32, i32), limit: i32, wanted: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    let here: Vec<String> = in_view(world, map).0.into_iter().map(|(id, _)| id).collect();
    let mut plan: Vec<(String, String)> = Vec::new();
    for via in borders_near(world, map, at, limit) {
        for (id, _) in in_view(world, &via).0 {
            if !here.contains(&id) && !world.map(&id).indoor && wanted(id.as_str()) && !plan.iter().any(|(k, _)| *k == id) {
                plan.push((id, via.clone()));
            }
        }
    }
    plan
}
/// The map the pieces being made belong to (`TAG`, `ORIGIN`) while `build_ahead` makes terrain for a map that is not drawn; dropped, it
/// puts both back to the state between maps (no map, no offset), whichever way `build_ahead` is left.
struct AheadStamp;
impl AheadStamp {
    fn set(origin: Vec3, tag: u64) -> Self {
        ORIGIN.with(|v| v.set(origin));
        TAG.with(|t| t.set(tag));
        DEFER.with(|d| d.set(false));
        HIDE.with(|h| h.set(false));
        AheadStamp
    }
    /// The pieces made while it stands are held back for the crossing: scenes deferred, everything hidden (`AheadPiece`).
    fn held_back(self) -> Self {
        DEFER.with(|d| d.set(true));
        HIDE.with(|h| h.set(true));
        self
    }
}
impl Drop for AheadStamp {
    fn drop(&mut self) {
        ORIGIN.with(|v| v.set(Vec3::ZERO));
        TAG.with(|t| t.set(0));
        DEFER.with(|d| d.set(false));
        HIDE.with(|h| h.set(false));
    }
}
/// Makes the terrain of the maps the player is walking toward (`TerrainAhead`), a slice of at most `AHEAD_SLICE_MS` a frame.
pub(super) fn build_ahead(
    mut c: Commands,
    s: Res<Simulation>,
    a: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    preferences: Res<Preferences>,
    scenery: Res<models::Scenery>,
    kit: Res<models::Kit>,
    mut ahead: ResMut<TerrainAhead>,
    pieces: Query<(Entity, &MapPiece), With<Geometry>>,
    fade: Option<Res<super::fade::Fade>>,
    pace: Res<Pace>,
) {
    let _slow = Slow::new("build_ahead");
    if !s.world.map(&s.game.map).heights.is_empty() || s.dirty || fade.as_ref().is_some_and(|f| f.fresh || s.went_through) {
        return;
    }
    let cur = s.game.map.clone();
    let mut plan = if s.world.map(&cur).indoor || !kit.ready { Vec::new() } else { ahead_plan(&s, &scenery, &preferences, ahead_limit(!ahead.held.is_empty(), pace.0)) };
    if !ahead.late.is_empty() {
        let in_now: Vec<String> = in_view(&s.world, &cur).0.into_iter().map(|(id, _)| id).collect();
        late_plan(&mut plan, &ahead.late, &ahead.ready, &in_now, &cur);
    }
    if ahead.frame != cur {
        // (the map changed without a rebuild having cleared it: a door; the pieces went with the rebuild)
        ahead.clear();
        ahead.frame = cur.clone();
    }
    // What is held and no longer planned (the player went back from the border) is let go.
    let keep: Vec<u64> = plan.iter().map(|(id, _)| map_tag(id)).collect();
    if ahead.held.iter().any(|t| !keep.contains(t)) {
        for (e, p) in &pieces {
            if ahead.holds(p.0) && !keep.contains(&p.0) {
                c.entity(e).despawn();
            }
        }
        ahead.held.retain(|t| keep.contains(t));
        ahead.ready.retain(|t| keep.contains(t));
        if ahead.job.as_ref().is_some_and(|j| !keep.contains(&map_tag(&j.id))) {
            ahead.job = None;
        }
    }
    if ahead.job.is_none() {
        if let Some((id, via)) = plan.iter().find(|(id, _)| !ahead.ready.contains(&map_tag(id))) {
            ahead.job = Some(AheadJob { id: id.clone(), via: via.clone(), floor: false, row: 0, outer: false });
        }
    }
    let Some(job) = ahead.job.as_mut() else { return };
    let started = std::time::Instant::now();
    let until = started + std::time::Duration::from_secs_f32(AHEAD_SLICE_MS / 1000.);
    let id = job.id.clone();
    let tag = map_tag(&id);
    let world = &s.world;
    let map = world.map(&id);
    let Some(g) = scenery.heights.get(id.as_str()) else {
        ahead.job = None;
        return;
    };
    let own = scenery.own_ground.contains(id.as_str());
    let overlay = scenery.overlay.contains(id.as_str());
    // Where the map sits in the frame of the map the player is on, and the maps in view once he is across (for the ground it borders).
    let here = neighbourhood(world, &cur, usize::MAX);
    let Some((_, o_cur)) = here.iter().find(|(k, _)| *k == id).cloned() else {
        ahead.job = None;
        return;
    };
    let maps = in_view(world, &job.via).0;
    let o = maps.iter().find(|(k, _)| *k == id).map_or(Vec3::ZERO, |(_, o)| *o);
    let base = scenery.level(&id);
    // (every way out of here puts them back: a person, a marker or the player made later by `rebuild` would be stamped with this map)
    let _stamp = AheadStamp::set(o_cur + Vec3::Y * base, tag);
    let tint = ground_tint(world, &scenery, &id);
    let beyond = |x: f32, z: f32| {
        cell_anywhere(world, &maps, x + o.x, z + o.z)
            .filter(|(n, _, _)| n.id != id)
            .map(|(n, _, no)| scenery.ground(preferences.letsgo_scenery, &n.id, x + o.x - no.x, z + o.z - no.z) - base)
    };
    let sea = scenery.sea_edges.get(id.as_str()).map_or(&[][..], |v| v.as_slice());
    let wet = super::world_fill::border_is_water(world, map);
    let mut done = false;
    if !ahead.held.contains(&tag) {
        ahead.held.push(tag);
    }
    let job = ahead.job.as_mut().unwrap();
    loop {
        if !job.floor {
            if own && overlay {
                job.row = spawn_ground_rows(&mut c, &a, &mut meshes, map, g, None, false, 0., &tint, &|_, _| None, job.row as usize, Some(until)) as i32;
                if job.row < ground_row_count(map, g) as i32 {
                    break;
                }
            }
            job.floor = true;
            job.row = 0;
        }
        if own {
            if !job.outer {
                job.row = floor_rows(&mut c, &a, &mut meshes, map, g, wet || !sea.is_empty(), job.row, Some(until));
                if job.row >= map.height() as i32 {
                    job.outer = true;
                }
                break;
            }
        } else {
            spawn_floor(&mut c, &a, &mut meshes, map, g, false, &beyond, sea, false);
        }
        done = true;
        break;
    }
    let ms = started.elapsed().as_secs_f32() * 1000.;
    eprintln!("[AHEAD] {id}: slice {ms:.2} ms{}", if done { " (whole)" } else { "" });
    super::stutter_smoke::record_spans(super::stutter_smoke::RebuildSpans { map: format!("ahead:{id}{}", if done { ":whole" } else { "" }), terrain: ms, total: ms, ..default() });
    if done {
        ahead.job = None;
        ahead.ready.push(tag);
    }
}
/// How many people's models one frame makes ahead of a border (each is a whole glTF scene: skin, clips, materials).
const PEOPLE_AHEAD_PER_FRAME: usize = 2;
/// Whether a crossing carries a person's model over: its map is still drawn (the people of the map the player was on and of the one
/// he is on now are the same models, in the other part: `carry_person`); at a crossing only.
fn person_kept(key: PersonKey, crossing: bool, wanted: &[u64]) -> bool {
    crossing && wanted.contains(&key.0)
}
/// A person's model carried over a crossing takes its new part (`id`: 0 for a neighbour's, the person's number on the map the player is
/// on) and its place there, and is shown (it is no longer held back).
fn carry_person(c: &mut Commands, roles: &mut Query<&mut models::Character>, entity: Entity, id: u16, place: Vec3) {
    if let Ok(mut character) = roles.get_mut(entity) {
        character.set_npc(id);
    }
    c.entity(entity).remove::<AheadPerson>().entry::<Transform>().and_modify(move |mut t| t.translation = place);
}
/// A person standing in a map: the map's tag (`map_tag`) and the person's number in it.
pub(super) type PersonKey = (u64, u16);
/// A piece (a kit piece, a block, a sign) made ahead of a border: hidden, its scene given by `build_ahead_scenery` a budget a frame
/// and not by `release_pieces`, until the crossing keeps it (`rebuild`).
#[derive(Component)]
pub(super) struct AheadPiece;
/// A person's model made ahead of a border: `models::update` keeps it hidden while this stands, `rebuild` takes it off at the crossing.
#[derive(Component)]
pub(super) struct AheadPerson;
/// A neighbouring map's person standing (a model with no number: `Role::Npc(0)`), by its key: a crossing keeps it when its map is
/// still a neighbour, and the people of the maps newly in view are given theirs from `SceneAhead`.
#[derive(Component)]
pub(super) struct PersonModel(pub PersonKey);
/// The kit pieces and the people of the maps a border's crossing will bring into view, made while the player walks toward it so the
/// crossing keeps them (`rebuild`) and makes none of their scenes itself. As `TerrainAhead`: made when the player is within
/// `AHEAD_NEAR` tiles of the border, let go beyond `AHEAD_DROP`. The pieces carry the map's `ahead_tag` (not its `map_tag`, so no
/// rebuild takes them for a drawn map's pieces) and are made under `AheadStamp`.
#[derive(Resource, Default)]
pub(super) struct SceneAhead {
    /// The maps whose pieces were made (all of a map's in the frame that made them), by `ahead_tag`.
    maps: Vec<u64>,
    /// The people's models made, by key.
    people: Vec<(PersonKey, Entity)>,
    /// The map the pieces are in the frame of.
    frame: String,
    /// The people's model files of every map a crossing from `asked_for` can bring into view (`files_ahead`), asked for when the player
    /// came onto that map and held while he is on it, so they have landed long before their models are made at `AHEAD_NEAR`.
    asked: Vec<Handle<Scene>>,
    /// The map `asked` was asked for (empty: none yet). Not cleared with the pieces: the files are let go only when the next map's are
    /// asked for, so a file both maps need is never dropped and asked for again.
    asked_for: String,
}
impl SceneAhead {
    fn holds(&self, tag: u64) -> bool {
        self.maps.contains(&tag)
    }
    pub(super) fn clear(&mut self) {
        self.maps.clear();
        self.people.clear();
    }
}
/// The tag of the pieces made ahead for a map (its `map_tag` with a bit turned over, so it is never a drawn map's).
fn ahead_tag(id: &str) -> u64 {
    map_tag(id) ^ 2
}
/// How many tiles from a border ground is planned for a player whose step takes `duration` frames (16 on foot, 6 on the bicycle, 4 down the
/// Cycling Road: lib.rs `Motion::duration`): the distance `base` is the one for a walk, and the faster he goes the farther ahead the maps are
/// made, so the same number of frames of slices (`AHEAD_SLICE_MS` each) is there before he arrives. At 4 frames a tile the 8 tiles of a walk
/// are 32 frames, where the ground of three maps needs about 100 (Route 17 into Route 18 made 62.9 ms of ground in the crossing frame).
pub(super) fn ahead_reach(base: i32, duration: u8) -> i32 {
    if duration >= 8 { base } else { base * 16 / i32::from(duration.max(4)) }
}

/// The frames a player's step takes, as the planners read it: while he walks freely, 60 ticks a second over his pace in tiles a second
/// (`free::Controller::pace`: 16 on foot, 8 running, 6 on the bicycle); in the grid's mode, the step under way (`Motion::duration`); none when
/// he is standing (the last measure is kept in `Pace`).
pub(super) fn ticks_a_tile(free_pace: Option<f32>, motion: Option<u8>) -> Option<u8> {
    match (free_pace, motion) {
        (Some(p), _) if p > 0.01 => Some((firered_native_prototype::gait::TICKS_HZ / p).round().clamp(1., 255.) as u8),
        (_, Some(d)) => Some(d),
        _ => None,
    }
}

/// How fast the player went last (frames a tile, 16 for a walk): kept while he stands, so ground made ahead is not let go and asked for again
/// each time he stops; reset by a warp or a new map (a door, a crossing: the next step measures it again).
#[derive(Resource)]
pub(super) struct Pace(pub u8);
impl Default for Pace {
    fn default() -> Self {
        Pace(16)
    }
}
pub(super) fn note_pace(s: Res<Simulation>, mut pace: ResMut<Pace>, mut map: Local<String>) {
    if *map != s.game.map {
        *map = s.game.map.clone();
        pace.0 = 16;
    }
    if let Some(d) = ticks_a_tile(s.free_active.then_some(s.free.pace), s.game.motion.as_ref().map(|m| m.duration)) {
        pace.0 = d;
    }
}
/// How far from a border (tiles) the player has to be for maps to be planned: `AHEAD_NEAR` until something is held, then `AHEAD_DROP`.
fn ahead_limit(held: bool, pace: u8) -> i32 {
    ahead_reach(if held { AHEAD_DROP } else { AHEAD_NEAR }, pace)
}
/// What `build_ahead_scenery` does about the maps' pieces: the tags held that are no longer planned (let go), and the first planned map
/// whose pieces are not made yet (one map a frame).
fn scene_moves(held: &[u64], plan: &[(String, String)]) -> (Vec<u64>, Option<usize>) {
    let planned: Vec<u64> = plan.iter().map(|(id, _)| ahead_tag(id)).collect();
    let gone = held.iter().copied().filter(|t| !planned.contains(t)).collect();
    let make = planned.iter().position(|t| !held.contains(t));
    (gone, make)
}
/// BUG-24511ded (map-pause-left): the ground of a map newly in view that `build_ahead` did not finish when the player crossed was made
/// whole on the crossing's own frame (80 to 130 ms of mesh building in the logs of the crossings). A map that is not the one the player
/// stands in is a map beyond it: it waits (`TerrainAhead::late`) and `build_ahead` makes it a slice a frame, as it did before the border.
fn terrain_waits_for_slices(crossing: bool, id: &str, current: &str, adopted: bool) -> bool {
    crossing && id != current && !adopted
}
/// The maps `build_ahead` goes on with after a crossing (`late`): those still in view of the map the player is on (`in_view_now`) whose
/// terrain is not whole yet (`ready`: map tags), each in the view of the map he is on. First after the maps the border plan names.
fn late_plan(plan: &mut Vec<(String, String)>, late: &[String], ready: &[u64], in_view_now: &[String], current: &str) {
    for id in late {
        if in_view_now.contains(id) && !ready.contains(&map_tag(id)) && !plan.iter().any(|(k, _)| k == id) {
            plan.push((id.clone(), current.to_string()));
        }
    }
}
/// At a crossing: whether the pieces made ahead with this tag are kept (their map is drawn from the new place).
fn adopts(tag: u64, wanted: &[u64]) -> bool {
    wanted.contains(&(tag ^ 2))
}
/// A person wanted ahead: its key, where it stands in the frame of the map the player is on (the height is added by the maker), its
/// graphics, and its map and cell (for the ground it stands on).
struct AheadPersonSpec {
    key: PersonKey,
    at: Vec3,
    graphics: String,
    map: String,
    cell: (i32, i32),
}
/// The people (with a model) of the planned maps, standing at their places in the frame of the map the player is on (`frame`, the
/// offsets of every map in it). `seen(map, person)`: whether the person is drawn from outside its map (`actors::seen_from_outside`);
/// `model(graphics)`: whether there is a model for it.
fn people_ahead(
    world: &firered_native_prototype::World,
    plan: &[(String, String)],
    frame: &[(String, Vec3)],
    seen: &dyn Fn(&str, &firered_native_prototype::Npc) -> bool,
    model: &dyn Fn(&str) -> bool,
) -> Vec<AheadPersonSpec> {
    let table = firered_native_prototype::people_models::table();
    let mut out = Vec::new();
    for (id, _) in plan {
        let Some((_, o)) = frame.iter().find(|(k, _)| k == id) else { continue };
        for n in world.map(id).npcs.iter().filter(|n| !n.invisible && seen(id.as_str(), *n) && table.is_person(&n.graphics) && model(n.graphics.as_str())) {
            out.push(AheadPersonSpec {
                key: (map_tag(id), n.local_id),
                at: Vec3::new(o.x.round() + n.at.0 as f32, 0., o.z.round() + n.at.1 as f32),
                graphics: n.graphics.clone(),
                map: id.clone(),
                cell: (n.at.0, n.at.1),
            });
        }
    }
    out
}
/// The model files `scene` gives for the people of every map a crossing from `map` can bring into view: the maps in view
/// (`in_view`) of each outdoor map connected to it, one file once. Every person standing in them is counted, whatever the script
/// flags say now (a flag a script sets on the way would otherwise leave a file to land on the crossing). Indoors there is no crossing.
fn files_ahead<H: PartialEq>(world: &firered_native_prototype::World, map: &str, scene: &dyn Fn(&str) -> Option<H>) -> Vec<H> {
    let here = world.map(map);
    if here.indoor {
        return Vec::new();
    }
    let mut maps: Vec<String> = Vec::new();
    for c in here.connections.iter().filter(|c| !world.map(&c.map).indoor) {
        for (id, _) in in_view(world, &c.map).0 {
            if !maps.contains(&id) {
                maps.push(id);
            }
        }
    }
    let table = firered_native_prototype::people_models::table();
    let mut out: Vec<H> = Vec::new();
    for id in &maps {
        for n in world.map(id).npcs.iter().filter(|n| table.is_person(&n.graphics)) {
            if let Some(h) = scene(n.graphics.as_str()) {
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
    }
    out
}
/// Makes the kit pieces and the people of the maps the player is walking toward (`SceneAhead`): the pieces of one map a frame, hidden,
/// their scenes given `PIECE_NODES_PER_FRAME` nodes a frame nearest the player first, the people's models `PEOPLE_AHEAD_PER_FRAME` a frame
/// nearest first (`tree_plan`, as the border trees).
pub(super) fn build_ahead_scenery(
    mut c: Commands,
    s: Res<Simulation>,
    a: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    (preferences, scenery, kit, rooms, catalog): (Res<Preferences>, Res<models::Scenery>, Res<models::Kit>, Res<models::RoomArt>, Res<models::Catalog>),
    mut ahead: ResMut<SceneAhead>,
    (field, session): (Res<field_screen::Field>, Res<super::persistence::Session>),
    (pieces, waiting): (Query<(Entity, &MapPiece), With<Geometry>>, Query<(Entity, &Deferred, &Transform), With<AheadPiece>>),
    fade: Option<Res<super::fade::Fade>>,
    scene_assets: Res<Assets<Scene>>,
    pace: Res<Pace>,
) {
    let _slow = Slow::new("build_ahead_scenery");
    if !s.world.map(&s.game.map).heights.is_empty() || s.dirty || fade.as_ref().is_some_and(|f| f.fresh || s.went_through) {
        return;
    }
    let cur = s.game.map.clone();
    let world = &s.world;
    let held = !ahead.maps.is_empty() || !ahead.people.is_empty();
    // #746 review (fault 3): every outdoor map a crossing brings into view, not only those with Let's Go ground (`terrain_wanted`), so the
    // kit pieces and people of a map dressed by the kit are made here too, not on the crossing frame.
    let at = (s.game.position.0, s.game.position.1);
    let plan = if world.map(&cur).indoor || !kit.ready { Vec::new() } else { plan_for(world, &cur, at, ahead_limit(held, pace.0), &|_| true) };
    if ahead.frame != cur {
        // (the map changed without a rebuild having cleared it: a door; the pieces went with the rebuild)
        ahead.clear();
        ahead.frame = cur.clone();
    }
    // FireRed loads the maps connected to the one the player comes onto with it (InitMap, fieldmap.c 90-113, whose
    // InitBackupMapLayoutConnections at 129 fills every connection; called from LoadMapFromCameraTransition, overworld.c 772): so, once,
    // as he comes onto a map, the people's model files of every map a crossing from it can bring into view are asked for, and held
    // while he is on it. Nothing is done on the other frames.
    if ahead.asked_for != cur && kit.ready {
        let started = std::time::Instant::now();
        ahead.asked = files_ahead(world, &cur, &|g| models::npc_key(g).filter(|k| catalog.has(k)).map(|k| catalog.scene(k)));
        ahead.asked_for = cur.clone();
        // #746 review (fault 4): this runs on the first frame after a crossing; its time is in the spans (`files-ahead:<map>`).
        let ms = started.elapsed().as_secs_f32() * 1000.;
        eprintln!("[AHEAD] {cur}: people's files asked ({}) {ms:.2} ms", ahead.asked.len());
        super::stutter_smoke::record_spans(super::stutter_smoke::RebuildSpans { map: format!("files-ahead:{cur}"), people: ms, total: ms, ..default() });
    }
    // Of the pieces made that wait for their scenes, the nearest ones within PIECE_NODES_PER_FRAME nodes get them now.
    if !waiting.is_empty() {
        let mut list: Vec<(f32, Entity, Handle<Scene>)> = waiting.iter().map(|(e, d, t)| (t.translation.distance_squared(s.displayed), e, d.0.clone())).collect();
        list.sort_by(|x, y| x.0.total_cmp(&y.0));
        let count = pieces_within_budget(list.iter().map(|(_, _, h)| scene_nodes(&scene_assets, h)), PIECE_NODES_PER_FRAME);
        for (_, e, scene) in list.into_iter().take(count) {
            c.entity(e).remove::<Deferred>().try_insert(SceneRoot(scene));
        }
    }
    // What is held and no longer planned (the player went back from the border) is let go; one planned map's pieces are made a frame.
    let (gone, make) = scene_moves(&ahead.maps, &plan);
    if !gone.is_empty() {
        for (e, p) in &pieces {
            if gone.contains(&p.0) {
                c.entity(e).despawn();
            }
        }
        ahead.maps.retain(|t| !gone.contains(t));
    }
    if let Some(n) = make {
        let (id, via) = &plan[n];
        let tag = ahead_tag(id);
        let frame = neighbourhood(world, &cur, usize::MAX);
        let maps = in_view(world, via).0;
        let place = frame.iter().find(|(k, _)| k == id).map(|(_, o)| *o);
        let o = maps.iter().find(|(k, _)| k == id).map(|(_, o)| *o);
        if let (Some(at), Some(o)) = (place, o) {
            let started = std::time::Instant::now();
            let mut sp = super::stutter_smoke::RebuildSpans { map: format!("ahead-scenery:{id}"), ..default() };
            {
                // (every way out of here puts the stamp back: a person or marker made later would carry this map)
                // (at the map's level as `rebuild` puts it: none with Let's Go's scenery off)
                let base = if preferences.letsgo_scenery { scenery.level(id) } else { 0. };
                let _stamp = AheadStamp::set(at + Vec3::Y * base, tag).held_back();
                spawn_scenery(&mut c, &a, &mut meshes, world, &maps, id, &o, &preferences, &scenery, &kit, &rooms, &mut sp);
            }
            let ms = started.elapsed().as_secs_f32() * 1000.;
            eprintln!("[AHEAD] {id}: scenery {ms:.2} ms");
            sp.total = ms;
            super::stutter_smoke::record_spans(sp);
        }
        ahead.maps.push(tag);
    }
    // The people.
    if plan.is_empty() && ahead.people.is_empty() {
        return;
    }
    let flag = |f: u16| session.state.events.flag_get(f);
    let scenes = preferences.actor_scenes && preferences.field_scripts;
    let seen = |map: &str, n: &firered_native_prototype::Npc| field.actor_data.seen_from_outside(map, n, scenes.then_some(&flag as &dyn Fn(u16) -> bool));
    let frame = neighbourhood(world, &cur, usize::MAX);
    let want = people_ahead(world, &plan, &frame, &seen, &|g| models::npc_key(g).is_some_and(|k| catalog.has(k)));
    let keys: Vec<PersonKey> = ahead.people.iter().map(|p| p.0).collect();
    let spots: Vec<(PersonKey, Vec3)> = want.iter().map(|w| (w.key, w.at)).collect();
    let moves = tree_plan(&keys, &spots, s.displayed, PEOPLE_AHEAD_PER_FRAME);
    if moves.drop.is_empty() && moves.make.is_empty() {
        return;
    }
    let mut next: Vec<(PersonKey, Entity)> = moves.keep.iter().map(|(n, _)| ahead.people[*n]).collect();
    for n in &moves.drop {
        c.entity(ahead.people[*n].1).despawn();
    }
    for i in &moves.make {
        let w = &want[*i];
        let Some(model) = models::npc_key(&w.graphics) else { continue };
        let lift = scenery.ground(preferences.letsgo_scenery, &w.map, w.cell.0 as f32, w.cell.1 as f32);
        let y = models::ahead_swim_y(world, &scenery, preferences.letsgo_scenery, &w.map, w.cell.0 as f32, w.cell.1 as f32, model, &catalog, 0.025 + lift);
        let entity = models::spawn(&mut c, &catalog, model, models::Role::Npc(0), Vec3::new(w.at.x, y, w.at.z));
        c.entity(entity).try_insert((Geometry, PersonModel(w.key), AheadPerson));
        next.push((w.key, entity));
    }
    ahead.people = next;
}
/// Hides what `build_ahead_scenery` made that is not a scene piece (blocks, meshes: the scene pieces are made hidden by `spawn_scene`).
pub(super) fn hide_ahead_pieces(mut c: Commands, ahead: Res<SceneAhead>, fresh: Query<(Entity, &MapPiece), (Added<MapPiece>, With<Geometry>, Without<AheadPiece>)>) {
    if ahead.maps.is_empty() {
        return;
    }
    for (e, p) in &fresh {
        if ahead.holds(p.0) {
            c.entity(e).try_insert((AheadPiece, Visibility::Hidden));
        }
    }
}
/// What a map is dressed with, apart from its own ground and its floor (the terrain `build_ahead` makes): its blocks, kit pieces, doors,
/// ponds, ledge lips and the rest, in the frame the stamp (`ORIGIN`, `TAG`) says. `maps` are the maps in view and `o` the map's place
/// among them. One function for `rebuild` and for `build_ahead_scenery`, which makes it before a border's crossing.
fn spawn_scenery(
    c: &mut Commands,
    a: &Art,
    meshes: &mut Assets<Mesh>,
    world: &firered_native_prototype::World,
    maps: &[(String, Vec3)],
    id: &String,
    o: &Vec3,
    preferences: &Preferences,
    scenery: &models::Scenery,
    kit: &models::Kit,
    rooms: &models::RoomArt,
    sp: &mut super::stutter_smoke::RebuildSpans,
) {
    let map = world.map(id);
    let lg = preferences.letsgo_scenery && !map.indoor && scenery.scenes.contains_key(id.as_str());
    let overlay = scenery.overlay.contains(id.as_str());
    let base = if preferences.letsgo_scenery { scenery.level(id) } else { 0. };
    let ground = if lg { scenery.heights.get(id.as_str()) } else { None };
    let own = lg && scenery.own_ground.contains(id.as_str());
    let tint = ground_tint(world, scenery, id);
    if !lg || overlay {
        // A room built to FireRed's plan in Let's Go's things (0.9.0 C-1); any other keeps today's look.
        let built = rooms.look(map).filter(|_| preferences.letsgo_scenery && map.indoor);
        // A built room with the gym's panels draws the spin and stop tiles with them (spawn_room); every other map gets our marks.
        let panelled = built.as_ref().is_some_and(|(look, _)| !look.panels.is_empty());
        // A room drawn as one whole Let's Go scene (the S.S. Anne's deck) stands in place of the builder and the blocks.
        let whole = rooms.scene(map).filter(|_| preferences.letsgo_scenery && map.indoor);
        if let Some((scene, at, turn)) = whole {
            let mut root = c.spawn((geo(), SceneRoot(scene.clone()), Transform::from_translation(*at + origin()).with_rotation(Quat::from_rotation_y(turn.to_radians()))));
            if let Some(d) = rooms.anims.get(&map.source) {

                root.insert(super::scene_anim::SceneAnimRoot { data: d.clone(), bound: None, clock_start: None }).observe(super::scene_anim::ready);
            }
            // Deck rule 3: FireRed's own pieces over their cells, and the deck's own files; a piece with an outline is cut away while it stands
            // between the camera and RED (BUG-eb16ea34: the cabin's boxes, as a built room's walls).
            for piece in rooms.deck_pieces.get(&map.source).into_iter().flatten() {
                let mut at = c.spawn((geo(), SceneRoot(piece.scene.clone()), piece.placed(origin())));
                if let Some([x0, z0, x1, z1]) = piece.cut {
                    let o = origin();
                    at.insert(CutWall { rect: firered_native_prototype::rooms::Rect { lo: [x0 + o.x, z0 + o.z], hi: [x1 + o.x, z1 + o.z] } });
                }
            }
        } else {
            timed!(sp.terrain, match built {
                Some((look, plan)) => {
                    let missing = rooms.missing(map);
                    if !missing.is_empty() {
                        info!("[look] {}: built without {}", map.source, missing.join(", "));
                    }
                    spawn_room(c, a, meshes, map, look, &plan)
                }
                None => {
                    if map.indoor {
                        info!("[look] {}: blocks (no room row, or its plan is not complete)", map.source);
                    }
                    spawn_map_blocks(c, a, meshes, map, preferences, kit, ground, own)
                }
            });
        }
        if !panelled {
            timed!(sp.terrain, spawn_spin_marks(c, a, meshes, map));
        }
    }
    timed!(sp.scenery, spawn_slot_machines(c, a, map));
    let kit_on = kit.ready && preferences.letsgo_scenery && !map.indoor;
    // W2, a map dressed with the kit alone: what blocked cells nothing shows (the same rule as below), and
    // a lip along the top of each south ledge's block (BL-3101, BL-3102).
    let scenery_doors = scenery.doors.get(id.as_str()).map_or(&[][..], |v| v.as_slice());
    // BL-3283 on a map drawn from Let's Go scenery: the doors of the entries its import found no Let's Go building for, each in a frame of
    // the building behind it where the area draws none (world_fill::doorless_rows, door_frame, D-1128): bare ground there before.
    let doorless = if kit_on && lg && !overlay {
        super::world_fill::doorless_rows(map, &|m| world.map(m).indoor, scenery.no_building.get(id.as_str()).map_or(&[][..], |v| v.as_slice()))
    } else {
        Vec::new()
    };
    let bodies = if kit_on && (!lg || overlay) {
        door_bodies(map, world, scenery_doors)
    } else {
        // plain-blocks: a cell of the body the import stood a low thing of the map's own on has no slab; the cells it drew nothing on keep theirs.
        let frame = super::world_fill::door_frame(map, &doorless, ground.map_or(&[][..], |g| g.buildings.as_slice()));
        super::world_fill::frame_without_drawn(frame, ground.and_then(|g| g.fills.as_deref()))
    };
    if kit_on && !lg {
        use super::world_fill::{KIT_LEDGE_FRONT, KIT_LEDGE_TOP, KIT_RIDGE_END};
        timed!(sp.scenery, spawn_fillers(c, a, map, None, true, &bodies, &[]));
        timed!(sp.terrain, spawn_ledge_lips(c, a, meshes, map, &|_, _| KIT_LEDGE_TOP, &|_, _| [1., 1., 1.], KIT_LEDGE_FRONT, KIT_RIDGE_END, 0., &Default::default()));
    }
    // The kit's door table, on every map dressed with kit pieces (BL-3104).
    if kit_on && (!lg || overlay) {
        timed!(sp.scenery, spawn_kit_doors(c, a, map, world, ground, kit_map_doors(map, world, scenery_doors), &bodies));
    } else if !doorless.is_empty() {
        timed!(sp.scenery, spawn_kit_doors(c, a, map, world, ground, doorless, &bodies));
    }
    // stills11-caves-no-exits: the ways of a map the kit alone draws (a cave with no Let's Go model): a ladder, a cave mouth.
    if kit_on && !lg {
        timed!(sp.scenery, spawn_kit_cave_ways(c, a, map, ground));
    }
    // A map drawn from a Let's Go area (its own model, or kit pieces on its ground): the ground its model
    // lacks, what blocked cells nothing shows, and the ledges' lips (BL-3101 to BL-3103).
    if lg && kit.ready {
        // The ground of the map beside this one at a point of this map's frame.
        let beyond = |x: f32, z: f32| {
            cell_anywhere(world, maps, x + o.x, z + o.z)
                .filter(|(n, _, _)| n.id != *id)
                .map(|(n, _, no)| scenery.ground(preferences.letsgo_scenery, &n.id, x + o.x - no.x, z + o.z - no.z) - base)
        };
        if let Some(g) = ground {
            timed!(sp.terrain, spawn_ponds(c, a, meshes, g, id));
        }
        if let (false, Some(g)) = (overlay, ground) {
            timed!(sp.terrain, spawn_hole_ground(c, a, meshes, map, g, &tint, &beyond));
        }
        // A map with neither a height map nor FireRed's own ground (a dock the import drew whole) has nothing the fill stands on.
        if ground.is_some() || overlay {
            timed!(sp.scenery, spawn_fillers(c, a, map, ground, overlay, &bodies, scenery.signs.get(id.as_str()).map_or(&[][..], |v| v.as_slice())));
        }
        if let (false, Some(cells)) = (overlay, ground.and_then(|g| g.grass_missing.as_ref())) {
            // SF-8: a map drawn by its own model gets the kit's grass on the tall-grass cells it has none on.
            timed!(sp.scenery, for &(x, z) in cells {
                let p = Vec3::new(x as f32, ground.map_or(0., |g| g.at(x as f32, z as f32)), z as f32);
                piece(c, &a.kit_grass_piece, p, (x * 7 + z * 13) as usize, 1., 0.07);
            });
        }
        // flower-beds: a map drawn by its own model has no blocks to draw its flower cells ('f'), and the model has no flower
        // on FireRed's beds: the kit's flower stands on each.
        if !overlay {
            timed!(sp.scenery, spawn_model_beds(c, &a.kit_flower, map, &|x, z| ground.map_or(0., |g| g.at(x, z))));
        }
        // (a map made before the new importer keeps its old rule: lips only on its own ground)
        if let Some(g) = ground.filter(|g| own || g.walked_ground) {
            timed!(sp.terrain, spawn_ledge_lips(c, a, meshes, map, &|x, z| g.at(x, z), &tint, 0.5, 0., LIP_MIN_DROP, &g.ledge_covered.union(&g.ledge_paved).copied().collect()));
        }
    }
    // The Vermilion Gym's beams, from the map's own tiles (T-5, R4).
    if let Some(beams) = firered_native_prototype::gym_beams::Beams::of(map) {
        timed!(sp.scenery, spawn_gym_beams(c, a, &beams));
    }
    // The Cinnabar Gym's quiz gates, from the map's cells now: a low red panel on each cell FireRed still blocks, floor once opened.
    for cell in firered_native_prototype::gym_gates::shut(map) {
        block(c, a, Vec3::new(cell.0 as f32, 0.3, cell.1 as f32), Vec3::new(0.96, 0.6, 0.96), RED);
    }

}
/// The trees the last `rebuild` wants. `border_trees` makes the missing ones and lets go of the rest.
#[derive(Resource, Default)]
pub(super) struct BorderTrees {
    want: Vec<TreeSpec>,
    dirty: bool,
    /// A rebuild that is not a border (a door, a setting, a new game) makes them all at once, under its fade or its load; a
    /// border makes `TREES_PER_FRAME` a frame, nearest the player first, so the frame of the crossing makes none of them.
    all_at_once: bool,
    /// #746: the new trees of the views across the borders the player is near (`BorderAhead`), in the current frame: made hidden, a
    /// budget a frame, so the crossing that brings one of those views shows them instead of making them.
    ahead: Vec<TreeSpec>,
}
impl BorderTrees {
    /// The trees ahead are made a budget a frame while the player walks (after a door the rebuild's own trees are all made in its frame).
    fn set_ahead(&mut self, ahead: Vec<TreeSpec>) {
        self.ahead = ahead;
        self.dirty = true;
        self.all_at_once = false;
    }
}
/// How many new border trees one frame makes (each is a whole glTF scene made by the scene spawner).
pub(super) const TREES_PER_FRAME: usize = 12;
/// What to do with the trees held and the trees wanted (key, place): the held ones still wanted stay, at the place wanted
/// (`keep`: held index, wanted index); the rest go (`drop`); of the wanted ones missing, the `budget` nearest `here` are
/// made now (`make`, wanted indexes); `done` is whether every wanted tree then stands.
pub(super) struct TreePlan {
    pub keep: Vec<(usize, usize)>,
    pub drop: Vec<usize>,
    pub make: Vec<usize>,
    pub done: bool,
}
pub(super) fn tree_plan<K: Copy + Eq + std::hash::Hash>(held: &[K], want: &[(K, Vec3)], here: Vec3, budget: usize) -> TreePlan {
    let index: HashMap<K, usize> = want.iter().enumerate().map(|(i, w)| (w.0, i)).collect();
    let mut present = vec![false; want.len()];
    let (mut keep, mut drop) = (Vec::new(), Vec::new());
    for (n, key) in held.iter().enumerate() {
        match index.get(key).filter(|i| !present[**i]) {
            Some(i) => {
                present[*i] = true;
                keep.push((n, *i));
            }
            None => drop.push(n),
        }
    }
    let mut make: Vec<usize> = (0..want.len()).filter(|i| !present[*i]).collect();
    make.sort_by(|a, b| want[*a].1.distance_squared(here).total_cmp(&want[*b].1.distance_squared(here)));
    let done = make.len() <= budget;
    make.truncate(budget);
    TreePlan { keep, drop, make, done }
}
/// Keeps the border fill's trees: those still wanted are moved to their place in the new frame, those no longer wanted go, and
/// the missing ones are made within the frame budget (`BorderTrees::all_at_once` lifts it).
pub(super) fn border_trees(mut c: Commands, mut trees: ResMut<BorderTrees>, s: Res<Simulation>, mut have: Query<(Entity, &BorderTree, &mut Transform, &mut Visibility)>) {
    let _slow = Slow::new("border_trees");
    if !trees.dirty {
        return;
    }
    let trees = &mut *trees;
    let mut held: Vec<(Entity, TreeKey, Mut<Transform>, Mut<Visibility>)> = have.iter_mut().map(|(e, t, at, v)| (e, t.0, at, v)).collect();
    let keys: Vec<TreeKey> = held.iter().map(|h| h.1).collect();
    // The trees shown (`want`), then those of the views ahead that are not among them (hidden: `shown` and on).
    let shown_keys: std::collections::HashSet<TreeKey> = trees.want.iter().map(|w| w.key).collect();
    let all: Vec<&TreeSpec> = trees.want.iter().chain(trees.ahead.iter().filter(|w| !shown_keys.contains(&w.key))).collect();
    let shown = trees.want.len();
    let want: Vec<(TreeKey, Vec3)> = all.iter().map(|w| (w.key, w.at)).collect();
    let plan = tree_plan(&keys, &want, s.displayed, if trees.all_at_once { usize::MAX } else { TREES_PER_FRAME });
    for n in &plan.drop {
        c.entity(held[*n].0).despawn();
    }
    for (n, i) in &plan.keep {
        held[*n].2.translation = all[*i].at;
        let v = if *i < shown { Visibility::Inherited } else { Visibility::Hidden };
        if *held[*n].3 != v {
            *held[*n].3 = v;
        }
    }
    for i in &plan.make {
        let w = all[*i];
        c.spawn((BorderTree(w.key), piece_parts(&w.scene, w.at, w.seed, 0.8, 0.012), if *i < shown { Visibility::Inherited } else { Visibility::Hidden }));
    }
    trees.dirty = !plan.done;
}
/// Gentle wind on kit foliage (pivot at the base of each piece).
#[derive(Component)]
pub(super) struct Sway {
    base: Quat,
    phase: f32,
    amount: f32,
}
/// The blast of the last big hit of a battle on the world (BS-7): where, when and how hard.
#[derive(Resource, Default)]
pub(super) struct Gust {
    at: Vec3,
    born: f32,
    strength: f32,
    seen: u32,
}

/// Takes a new hit's mark event into the gust (the event's serial counts up once for each; `at` is where its Pokemon stands).
fn take_mark(gust: &mut Gust, mark: Option<&super::battle_director::MarkEvent>, at: impl FnOnce(usize) -> Vec3, now: f32) {
    let Some(ev) = mark.filter(|m| m.serial != gust.seen) else { return };
    gust.seen = ev.serial;
    gust.at = at(ev.side);
    gust.born = now;
    gust.strength = ev.marks.iter().map(|(_, k)| *k).fold(0., f32::max);
}

/// A piece of foliage as the gust leaves it: its own rotation, tilted away from the hit (a tree sways instead) by `big_moments::gust`.
fn blown(s: &Sway, at: Vec3, pos: Vec3, gust: &Gust, now: f32) -> Quat {
    let from = Vec3::new(pos.x - gust.at.x, 0., pos.z - gust.at.z);
    let bend = firered_native_prototype::big_moments::gust(gust.strength, from.length(), now - gust.born, s.amount < 0.02);
    if bend == 0. {
        return Quat::IDENTITY;
    }
    let away = from.normalize_or_zero();
    Quat::from_axis_angle(Vec3::Y.cross(away).normalize_or_zero(), bend)
}

pub(super) fn sway(
    time: Res<Time>,
    p: Res<Preferences>,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    mut gust: ResMut<Gust>,
    mut q: Query<(Entity, &Sway, &mut Transform, Option<&Visibility>)>,
    children: Query<&Children>,
    drawn: Query<&ViewVisibility, With<Mesh3d>>,
) {
    if !p.effects {
        return;
    }
    let t = time.elapsed_secs();
    // BS-7: in a battle on the world, a big hit's blast bends the grass away and sways the trees near it; the offset is the view's only.
    if screen.active && battle_strip::world_battle() {
        let layout = battle_stage::Layout::of(&screen);
        take_mark(&mut gust, director.player.mark.as_ref(), |side| layout.battler(side.min(layout.count() - 1)), t);
    } else if gust.strength > 0. {
        gust.strength = 0.;
    }
    let blowing = gust.strength > 0. && t - gust.born < firered_native_prototype::big_moments::GUST_SECS;
    // cerulean-pieces: a written Transform sends a tree and every part of it to the graphics card again, so a hidden tree (the views built ahead)
    // is left alone, and nothing is written that does not change.
    for (e, s, mut transform, seen) in &mut q {
        if seen == Some(&Visibility::Hidden) || unseen(e, &children, &drawn) {
            continue;
        }
        let a = (t * 1.4 + s.phase).sin() * s.amount + (t * 2.3 + s.phase * 1.7).sin() * s.amount * 0.35;
        let bent = if blowing { blown(s, gust.at, transform.translation, &gust, t) } else { Quat::IDENTITY };
        let turned = bent * s.base * Quat::from_rotation_x(a) * Quat::from_rotation_z(a * 0.6);
        if transform.rotation != turned {
            transform.rotation = turned;
        }
    }
}
/// Whether the last frame drew no mesh of `root`, in the camera or in a shadow cascade (ViewVisibility is set by both): a tree behind the
/// camera that casts nothing into the picture. One whose meshes are not there yet is not unseen.
fn unseen(root: Entity, children: &Query<&Children>, drawn: &Query<&ViewVisibility, With<Mesh3d>>) -> bool {
    let mut meshes = children.iter_descendants(root).filter_map(|e| drawn.get(e).ok()).peekable();
    meshes.peek().is_some() && meshes.all(|v| !v.get())
}
/// RC-14, MC-7, SV-7: how a map is lit, by whether it is closed over (Map::closed_over: a room, or under the ground on a
/// tileset with no sky, whatever the cave is drawn from). Gives the distance haze's colour (none when closed over) and the
/// sun's colour (white when closed over, as Let's Go's dungeon light is).
fn map_light(closed: bool) -> (Option<Color>, Color) {
    if closed {
        (None, Color::WHITE)
    } else {
        (Some(Color::srgb_u8(170, 214, 235)), Color::srgb(1., 0.97, 0.9))
    }
}
/// Bloom, tonemapping, anti-aliasing and distance haze on the scene camera (Settings K).
pub(super) fn effects(
    mut c: Commands,
    p: Res<Preferences>,
    s: Res<Simulation>,
    camera: Single<Entity, With<SceneCamera>>,
    mut tonemap: Query<&mut Tonemapping, With<SceneCamera>>,
    mut state: Local<Option<(bool, bool)>>,
    look: Res<super::daynight_scene::DayLook>,
) {
    let m = s.world.map(&s.game.map);
    // Whether there is haze is the map's; its colour is the hour's (daynight_scene::haze keeps it).
    let haze = map_light(m.closed_over() && !firered_native_prototype::rooms::under_sky(m)).0.map(|_| look.haze());
    let want = (p.effects, haze.is_some());
    if *state == Some(want) {
        return;
    }
    *state = Some(want);
    let mut e = c.entity(*camera);
    if let Ok(mut t) = tonemap.single_mut() {
        // Let's Go reads bright and saturated: no filmic curve unless asked for (FRLG_TONEMAP=aces).
        *t = if p.effects && std::env::var("FRLG_TONEMAP").is_ok_and(|v| v == "aces") { Tonemapping::AcesFitted } else { Tonemapping::None };
    }
    if p.effects {
        e.insert((
            bevy::post_process::bloom::Bloom { intensity: 0.08, ..bevy::post_process::bloom::Bloom::NATURAL },
            bevy::anti_alias::fxaa::Fxaa::default(),
        ));
        if let Some(color) = haze {
            e.insert(DistanceFog { color, falloff: FogFalloff::Linear { start: 28., end: 120. }, ..default() });
        } else {
            e.remove::<DistanceFog>();
        }
    } else {
        e.remove::<(bevy::post_process::bloom::Bloom, bevy::anti_alias::fxaa::Fxaa, DistanceFog)>();
    }
}
#[derive(Component)]
pub(super) struct LetsGoScene(pub String, pub usize);
/// PAUSE-LEFT-1221 cut 3: marks a scene root of a map that is not the player's own, made at a border's crossing (`deferred_scene_root`). Such a scene
/// whose map the ground correction moved (`Heights::moved`) is settled one a frame (`settle_queued`), not in the frame it is instanced.
#[derive(Component)]
pub(super) struct LaterScene;
/// A scene instanced but not settled yet: it stays hidden (`Visibility::Hidden`) until `settle_queued` has lifted it, so it is never drawn at the
/// importer's height under a ground that was lifted.
#[derive(Component)]
pub(super) struct Unsettled;
/// The roots waiting for `settle_queued`, in the order they were instanced.
#[derive(Resource, Default)]
pub(super) struct SettleQueue(pub std::collections::VecDeque<Entity>);
/// Whether a scene waits for `settle_queued`: only a crossing's later scene of a map the correction moved (any other settles in its own frame, as
/// before, and is never hidden).
pub(super) fn is_settled_later(later: bool, map_moved: bool) -> bool {
    later && map_moved
}
/// The roots `settle_queued` settles this frame: the first `n` of the queue that are still waiting (`alive`); a root that is gone is dropped.
pub(super) fn settle_turn(queue: &mut std::collections::VecDeque<Entity>, n: usize, alive: impl Fn(Entity) -> bool) -> Vec<Entity> {
    let mut out = Vec::new();
    while out.len() < n {
        let Some(e) = queue.pop_front() else { break };
        if alive(e) {
            out.push(e);
        }
    }
    out
}
/// What `rebuild` makes of a kept scene's visibility: shown, except while it waits for its settle.
pub(super) fn kept_visibility(unsettled: bool) -> Visibility {
    if unsettled { Visibility::Hidden } else { Visibility::Inherited }
}
/// C32 (#742): the meshes of Let's Go scenes already moved in place by their map's correction (`settle_scene`): a mesh one entity of its
/// scene draws is moved once, by whichever instance of the scene is made first, and never again. And the box of what each shared mesh
/// draws, kept once a scene that read it has settled whole (settle-after-release): a scene made again moves its things by it, so it reads
/// only the meshes it moves; a settled lone mesh or a shared one with a kept box may have had its main-world bytes let go once it was on
/// the GPU (#732, `cpu_copies`).
#[derive(Resource, Default)]
pub(super) struct SettledMeshes(pub std::collections::HashSet<AssetId<Mesh>>, pub HashMap<AssetId<Mesh>, (Vec3, Vec3)>);
/// BUG route19-sea: a scene file read a second time (the material code asks for it again when a texture it waits for was let go) puts the
/// file's raw meshes back under the SAME asset ids (`AssetEvent<Scene>::Modified`). Those meshes are not moved any more, so the ids are taken
/// out of `SettledMeshes`; and the instances that are alive are lifted again at once (`relift_lone_meshes`), because Bevy's scene spawner drops
/// the `Modified` of a scene it added a few frames ago and then never makes the scene again (1.2.1: Route 19's sea sheet stayed raw under its
/// lifted bed). If Bevy does make the scene again, its `settle` finds the lone meshes settled and skips them: each is lifted once per read,
/// whichever runs first.
pub(super) fn unsettle_modified_scenes(
    mut events: MessageReader<AssetEvent<Scene>>,
    scenes: Res<Assets<Scene>>,
    mut settled: ResMut<SettledMeshes>,
    mut c: Commands,
    roots: Query<(Entity, &LetsGoScene, &SceneRoot)>,
    children: Query<&Children>,
    mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
    drawn: Query<&Mesh3d>,
    scenery: Res<models::Scenery>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } = event {
            if let Some(scene) = scenes.get(*id) {
                unsettle_scene_meshes(scene, &mut settled);
                for (root, letsgo, handle) in &roots {
                    if handle.0.id() != *id {
                        continue;
                    }
                    match relift_lone_meshes(root, letsgo, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled) {
                        Ok(n) if n > 0 => eprintln!("[settle] {} scene {}: read again, {n} lone mesh(es) lifted again at once", letsgo.0, letsgo.1),
                        Ok(_) => {}
                        Err(e) => eprintln!("[settle] ERROR {} scene {}: read again, {e}; the lone meshes are left as they were read", letsgo.0, letsgo.1),
                    }
                }
            }
        }
    }
}
/// The lone-mesh half of `settle` for an instance that is alive: every mesh one entity of it draws and that is not settled is moved in place
/// by the map's correction, once. The things drawn by shared meshes are NOT moved (a kept instance has them moved already). Returns how many
/// meshes it lifted; 0 for a map that was not moved.
pub(super) fn relift_lone_meshes(
    root: Entity,
    scene: &LetsGoScene,
    c: &mut Commands,
    children: &Query<&Children>,
    parts: &mut Query<(&mut Transform, Option<&ChildOf>)>,
    drawn: &Query<&Mesh3d>,
    scenery: &models::Scenery,
    meshes: &mut Assets<Mesh>,
    settled: &mut SettledMeshes,
) -> Result<usize, String> {
    let Some(h) = scenery.heights.get(scene.0.as_str()).filter(|h| !h.moved.is_empty()) else { return Ok(0) };
    let to_root = scenery.scene_transform(&scene.0, Vec3::ZERO).compute_affine();
    let found: Vec<(Entity, AssetId<Mesh>)> = children.iter_descendants(root).filter_map(|e| drawn.get(e).ok().map(|m| (e, m.0.id()))).collect();
    let mut uses: HashMap<AssetId<Mesh>, usize> = HashMap::new();
    for (_, id) in &found {
        *uses.entry(*id).or_default() += 1;
    }
    let mut alone: Vec<(Entity, AssetId<Mesh>, bevy::math::Affine3A)> = Vec::new();
    for (e, id) in found {
        if uses[&id] != 1 || settled.0.contains(&id) {
            continue;
        }
        let (rel, _) = place_in_scene(e, root, parts)?;
        let mesh = meshes.get(id).ok_or_else(|| format!("mesh {id:?}, drawn by the scene and not settled yet, is not in Assets<Mesh>"))?;
        if !matches!(mesh.attribute(Mesh::ATTRIBUTE_POSITION), Some(bevy::mesh::VertexAttributeValues::Float32x3(_))) {
            return Err(format!("mesh {id:?} has no Float32x3 positions to move"));
        }
        alone.push((e, id, to_root * rel));
    }
    let moved = |x: f32, z: f32| h.moved_at(x, z);
    let mut lifted = 0;
    for (e, id, to_map) in alone {
        settle_mesh(meshes.get_mut(id).ok_or_else(|| format!("mesh {id:?} is not in Assets<Mesh>"))?, to_map, &moved)?;
        settled.0.insert(id);
        c.entity(e).remove::<bevy::camera::primitives::Aabb>();
        lifted += 1;
    }
    Ok(lifted)
}
/// The meshes the scene asset's own entities draw are raw again: forget that they were moved.
pub(super) fn unsettle_scene_meshes(scene: &Scene, settled: &mut SettledMeshes) {
    let mut world_meshes = scene.world.try_query::<&Mesh3d>();
    if let Some(q) = world_meshes.as_mut() {
        for m in q.iter(&scene.world) {
            settled.0.remove(&m.0.id());
        }
    }
}
/// C32 (#742): a Let's Go scene of a map the harmonic correction moved (`models::Heights::moved`, `Scenery::fit_edges`) stood on the ground as
/// it was before; once the scene's entities are made, every vertex of its meshes is moved up by the correction under it, in the map's frame
/// (`settle_positions`). It is the same field the ground took, so what stood on the ground (the path's stones, rocks, tufts, a building's
/// door) stands on it again. A mesh one entity of the scene draws is moved in place, vertex by vertex. A mesh several entities draw (a
/// fill: one Let's Go thing drawn at many cells) is not copied: a copy per entity was measured at +102 MB for Route 22 and +1.4 GB each for
/// Celadon and Saffron (Bevy holds a primitive's whole vertex buffer, and a fill's buffer is its whole batch). Each such entity is one thing,
/// and it moves as one (all the parts of its glTF node together), by the correction under the middle of what they draw (`drawn_box`). The
/// meshes held are logged per scene ([settle]).
pub(super) fn settle_scene(
    event: On<bevy::scene::SceneInstanceReady>,
    mut c: Commands,
    roots: Query<(&LetsGoScene, Has<LaterScene>)>,
    children: Query<&Children>,
    mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
    drawn: Query<&Mesh3d>,
    scenery: Res<models::Scenery>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut settled: ResMut<SettledMeshes>,
    mut queue: Option<ResMut<SettleQueue>>,
) {
    let root = event.entity;
    let timed = std::time::Instant::now();
    super::crossing_log::note_scene_ready(children.iter_descendants(root).count());
    // This observer is attached only to the roots `spawn` makes with a LetsGoScene, so a root without one is a fault of the caller.
    let Ok((scene, later)) = roots.get(root) else {
        eprintln!("[settle] ERROR: SceneInstanceReady on {root:?}, which has no LetsGoScene; nothing settled");
        return;
    };
    // Cut 3: a later scene of a map that was moved is hidden and settled by `settle_queued`, one a frame.
    if let Some(queue) = queue.as_mut().filter(|_| is_settled_later(later, scenery.heights.get(scene.0.as_str()).is_some_and(|h| !h.moved.is_empty()))) {
        c.entity(root).try_insert((Unsettled, Visibility::Hidden));
        queue.0.push_back(root);
        return;
    }
    match settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled) {
        Ok(Some(r)) => eprintln!(
            "[settle] {} scene {}: {} mesh(es) drawn, {:.1} MB of the meshes moved in place before, {:.1} MB after; Assets<Mesh> {} before, {} after; {} moved in place, {} thing(s) drawn by shared meshes moved whole",
            scene.0, scene.1, r.meshes, r.bytes_before as f32 / 1048576., r.bytes_after as f32 / 1048576., r.assets_before, r.assets_after, r.in_place, r.whole
        ),
        Ok(None) => {}
        Err(e) => eprintln!("[settle] ERROR {} scene {}: {e}; the scene is left as it was imported", scene.0, scene.1),
    }
    super::crossing_log::note_system("settle", timed.elapsed().as_secs_f32() * 1000.);
}
/// PAUSE-LEFT-1221 cut 3: settles the scenes `settle_scene` queued, one a frame (every one in the frame of a door, a Fly, a setting or a new game:
/// `BorderTrees::all_at_once`), and shows each one once it is lifted.
pub(super) fn settle_queued(
    mut c: Commands,
    mut queue: ResMut<SettleQueue>,
    trees: Res<BorderTrees>,
    waiting: Query<(), With<Unsettled>>,
    roots: Query<&LetsGoScene>,
    children: Query<&Children>,
    mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
    drawn: Query<&Mesh3d>,
    scenery: Res<models::Scenery>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut settled: ResMut<SettledMeshes>,
) {
    if queue.0.is_empty() {
        return;
    }
    let timed = std::time::Instant::now();
    let n = if trees.all_at_once { usize::MAX } else { 1 };
    for root in settle_turn(&mut queue.0, n, |e| waiting.get(e).is_ok()) {
        if let Ok(scene) = roots.get(root) {
            match settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled) {
                Ok(Some(r)) => eprintln!(
                    "[settle] {} scene {}: {} mesh(es) drawn, {:.1} MB of the meshes moved in place before, {:.1} MB after; Assets<Mesh> {} before, {} after; {} moved in place, {} thing(s) drawn by shared meshes moved whole (a frame later)",
                    scene.0, scene.1, r.meshes, r.bytes_before as f32 / 1048576., r.bytes_after as f32 / 1048576., r.assets_before, r.assets_after, r.in_place, r.whole
                ),
                Ok(None) => {}
                Err(e) => eprintln!("[settle] ERROR {} scene {}: {e}; the scene is left as it was imported", scene.0, scene.1),
            }
        }
        c.entity(root).remove::<Unsettled>().try_insert(kept_visibility(false));
    }
    super::crossing_log::note_system("settle", timed.elapsed().as_secs_f32() * 1000.);
}
/// C32 (#742): what `settle` did to one scene, measured: the mesh assets its entities draw, the bytes of those it moved in place this time
/// before and after (settle-after-release: a mesh already settled is not read), the
/// count of `Assets<Mesh>` before and after (a copy would raise it), and how many meshes moved in place and things moved whole.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SettleReport {
    pub meshes: usize,
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub assets_before: usize,
    pub assets_after: usize,
    pub in_place: usize,
    pub whole: usize,
}
fn mesh_bytes(m: &Mesh) -> usize {
    m.attributes().map(|(_, v)| v.get_bytes().len()).sum::<usize>() + m.indices().map_or(0, |i| i.len() * 4)
}
/// The place of a drawn entity in its scene: its transform composed up to the scene's root (`rel`) and its own transform (`own`). Every
/// entity on the way must have a Transform and a parent until the root is reached; anything else is a fault of the scene, said by name.
fn place_in_scene(e: Entity, root: Entity, parts: &Query<(&mut Transform, Option<&ChildOf>)>) -> Result<(bevy::math::Affine3A, bevy::math::Affine3A), String> {
    let (mut rel, mut own) = (bevy::math::Affine3A::IDENTITY, bevy::math::Affine3A::IDENTITY);
    let mut at = e;
    while at != root {
        let (t, parent) = parts.get(at).map_err(|_| format!("{at:?}, on the way from the drawn {e:?} to the scene root {root:?}, has no Transform"))?;
        if at == e {
            own = t.compute_affine();
        }
        rel = t.compute_affine() * rel;
        at = parent.ok_or_else(|| format!("{at:?}, on the way from the drawn {e:?} to the scene root {root:?}, has no parent"))?.parent();
    }
    Ok((rel, own))
}
/// C32 (#742): settles one Let's Go scene of a map the harmonic correction moved (see `settle_scene`). Everything is read and checked
/// first; nothing is moved unless the whole scene can be. None when the map was not moved.
pub(super) fn settle(
    root: Entity,
    scene: &LetsGoScene,
    c: &mut Commands,
    children: &Query<&Children>,
    parts: &mut Query<(&mut Transform, Option<&ChildOf>)>,
    drawn: &Query<&Mesh3d>,
    scenery: &models::Scenery,
    meshes: &mut Assets<Mesh>,
    settled: &mut SettledMeshes,
) -> Result<Option<SettleReport>, String> {
    let Some(h) = scenery.heights.get(scene.0.as_str()).filter(|h| !h.moved.is_empty()) else { return Ok(None) };
    let assets_before = meshes.len();
    let to_root = scenery.scene_transform(&scene.0, Vec3::ZERO).compute_affine();
    let found: Vec<(Entity, AssetId<Mesh>)> = children.iter_descendants(root).filter_map(|e| drawn.get(e).ok().map(|m| (e, m.0.id()))).collect();
    let mut uses: HashMap<AssetId<Mesh>, usize> = HashMap::new();
    for (_, id) in &found {
        *uses.entry(*id).or_default() += 1;
    }
    // Only the meshes this instance moves in place are read (a lone mesh not settled yet): a settled one, or a shared one whose box is
    // kept, may be on the GPU only.
    let to_move: Vec<AssetId<Mesh>> = uses.iter().filter(|(id, n)| **n == 1 && !settled.0.contains(*id)).map(|(id, _)| *id).collect();
    let mut bytes_before = 0usize;
    for id in &to_move {
        bytes_before += mesh_bytes(meshes.get(*id).ok_or_else(|| format!("mesh {id:?}, drawn by the scene and not settled yet, is not in Assets<Mesh>"))?);
    }
    // Pass 1: where each drawn entity stands and what moves. A mesh one entity draws is moved in place; the things drawn by shared
    // meshes, by their glTF node (the parent of their parts): the box they draw in the map's frame, and each part with the frame of its
    // own transform.
    let mut alone: Vec<(Entity, AssetId<Mesh>, bevy::math::Affine3A)> = Vec::new();
    let mut things: HashMap<Entity, (Vec3, Vec3, Vec<(Entity, bevy::math::Affine3A)>)> = HashMap::new();
    let mut boxes: HashMap<AssetId<Mesh>, (Vec3, Vec3)> = HashMap::new();
    let mut empty: std::collections::HashSet<AssetId<Mesh>> = std::collections::HashSet::new();
    for (e, id) in found {
        let (rel, own) = place_in_scene(e, root, parts)?;
        let to_map = to_root * rel;
        if uses[&id] == 1 {
            alone.push((e, id, to_map));
            continue;
        }
        if empty.contains(&id) {
            continue;
        }
        let (lo, hi) = match boxes.get(&id).or_else(|| settled.1.get(&id)) {
            Some(b) => *b,
            None => {
                let b = drawn_box(meshes.get(id).ok_or_else(|| format!("mesh {id:?}, shared and with no box kept, is not in Assets<Mesh>"))?)
                    .map_err(|why| format!("mesh {id:?}, drawn by {e:?}: {why}"))?;
                // empty-parts: a part that draws nothing (a cut took all its triangles) is left out: the rest of its node settles as if it were not there, and a node of such parts only is no thing.
                let Some(b) = b else {
                    empty.insert(id);
                    continue;
                };
                boxes.insert(id, b);
                b
            }
        };
        let node = parts.get(e).map_err(|_| format!("{e:?} has no Transform"))?.1.ok_or_else(|| format!("{e:?} draws a shared mesh but has no glTF node above it"))?.parent();
        let thing = things.entry(node).or_insert((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY), Vec::new()));
        for k in 0..8 {
            let corner = Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z });
            let q = to_map.transform_point3(corner);
            thing.0 = thing.0.min(q);
            thing.1 = thing.1.max(q);
        }
        // The frame the part's own transform is in (its parent's).
        thing.2.push((e, to_map * own.inverse()));
    }
    for id in &to_move {
        let m = meshes.get(*id).ok_or_else(|| format!("mesh {id:?} is not in Assets<Mesh>"))?;
        if !matches!(m.attribute(Mesh::ATTRIBUTE_POSITION), Some(bevy::mesh::VertexAttributeValues::Float32x3(_))) {
            return Err(format!("mesh {id:?} has no Float32x3 positions to move"));
        }
    }
    // Pass 2: move.
    let moved = |x: f32, z: f32| h.moved_at(x, z);
    let (mut in_place, mut whole) = (0usize, 0usize);
    for (e, id, to_map) in alone {
        if !settled.0.contains(&id) {
            let mesh = meshes.get_mut(id).ok_or_else(|| format!("mesh {id:?} is not in Assets<Mesh>"))?;
            settle_mesh(mesh, to_map, &moved)?;
            settled.0.insert(id);
            in_place += 1;
        }
        c.entity(e).remove::<bevy::camera::primitives::Aabb>();
    }
    for (lo, hi, members) in things.into_values() {
        let middle = (lo + hi) / 2.;
        let d = h.moved_at(middle.x, middle.z);
        for (e, to_parent) in members {
            // Up by d in the map's frame, said in the frame of the part's own transform.
            let (mut t, _) = parts.get_mut(e).map_err(|_| format!("{e:?} has no Transform to move"))?;
            t.translation += Vec3::from(to_parent.matrix3.inverse() * bevy::math::Vec3A::Y) * d;
        }
        whole += 1;
    }
    // The shared meshes' boxes are kept for the next instance (only once the whole scene has settled: a broken scene keeps none).
    settled.1.extend(boxes);
    let mut bytes_after = 0usize;
    for id in &to_move {
        bytes_after += mesh_bytes(meshes.get(*id).ok_or_else(|| format!("mesh {id:?} left Assets<Mesh> while the scene was settled"))?);
    }
    Ok(Some(SettleReport { meshes: uses.len(), bytes_before, bytes_after, assets_before, assets_after: meshes.len(), in_place, whole }))
}
/// The box (in the mesh's own frame) of what a mesh draws: of the vertices its triangles use, which may be a few of a buffer shared by a
/// whole batch of things. An error for a mesh with no Float32x3 positions or an index past them; Ok(None) for a part that draws nothing (no triangles).
fn drawn_box(mesh: &Mesh) -> Result<Option<(Vec3, Vec3)>, String> {
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return Err("no Float32x3 positions".into());
    };
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    let mut take = |i: usize| -> Result<(), String> {
        let p = positions.get(i).ok_or_else(|| format!("index {i} past its {} positions", positions.len()))?;
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
        Ok(())
    };
    match mesh.indices() {
        Some(indices) => indices.iter().try_for_each(&mut take)?,
        None => (0..positions.len()).try_for_each(&mut take)?,
    }
    Ok(if lo.x <= hi.x { Some((lo, hi)) } else { None })
}
fn settle_mesh(mesh: &mut Mesh, to_map: bevy::math::Affine3A, moved: &dyn Fn(f32, f32) -> f32) -> Result<(), String> {
    match mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) => {
            settle_positions(positions, to_map, moved);
            Ok(())
        }
        _ => Err("no Float32x3 positions to move".into()),
    }
}
/// C32 (#742): moves each vertex (in its mesh's own frame; `to_map` takes that frame to the map's) up by `moved` at the map-local point it
/// stands over: the vertex moves by (0, moved, 0) in the map's frame, whatever its mesh's turn and scale.
pub(super) fn settle_positions(positions: &mut [[f32; 3]], to_map: bevy::math::Affine3A, moved: &dyn Fn(f32, f32) -> f32) {
    let up = Vec3::from(to_map.matrix3.inverse() * bevy::math::Vec3A::Y);
    for p in positions.iter_mut() {
        let at = to_map.transform_point3(Vec3::from(*p));
        let d = moved(at.x, at.z);
        if d != 0. {
            *p = (Vec3::from(*p) + up * d).into();
        }
    }
}
/// V-1: whether scene `i` of map `id` is one that is drawn only while a person of FireRed's is there, and that person is gone: its hide
/// flag is set (Vermilion's S.S. ANNE, whose `removeobject` sets it when the ship leaves). With MAP SCENES off the fixture shows everyone.
pub(super) fn scene_gone(scenery: &models::Scenery, field: &field_screen::Field, session: &super::persistence::Session, p: &Preferences, id: &str, i: usize) -> bool {
    let Some((map, graphics)) = scenery.gone_with.get(&(id.to_string(), i)) else { return false };
    // The harbour's own ship is taken away when the ship sails: ss_anne_screen draws the sailing one (never two ships).
    // (an install whose scenery holds the ship that sails, S9, keeps hers: she sails, and goes with her object's hide flag below)
    if id == map && field.departure.begun() && !scenery.sails(map) {
        return true;
    }
    if !(p.actor_scenes && p.field_scripts) {
        return false;
    }
    field.actor_data.maps.get(map.as_str()).is_some_and(|m| m.objects.iter().any(|o| &o.graphics == graphics && o.flag != 0 && session.state.events.flag_get(o.flag)))
}
/// (offset of the previous map in the current map's frame, previous map id)
#[derive(Resource, Default)]
pub(super) struct WorldShift(pub Vec3, pub String);
/// RED is hidden by the camera: never (0.10.4, BL-3243 follow-up): the boom is never under `MIN_BOOM`, far from the
/// distance at which his head filled the view (owner, 2026-11-29: "clipping into red when too close to camera"); this
/// stays false, for the models that read it.
#[derive(Resource, Default)]
pub(super) struct CameraClose(pub bool);
/// The least the camera's boom is, on every map, whatever stands behind him: 2.2. It is what keeps RED whole in the frame.
/// The lens is 60 degrees tall (half a height of boom * tan 30 = 0.577 * boom); the frame is centred on his head, 1.15 above
/// his feet, which the camera looks down on at 0.42 rad, so his feet are 1.15 * cos(0.42) = 1.05 below the centre; the
/// boom that puts them at five sixths of the frame's half height is 1.05 / 0.577 * 1.2 = 2.2. Under it his feet leave the
/// frame (at 1.48 at Pewter's Gym door RED filled it; at 0.54 on Route 3 his head did).
pub(super) const MIN_BOOM: f32 = 2.2;

/// How high a made room's walls are drawn, as far as the boom cares.
const ROOM_WALL: f32 = 2.8;
/// The eye never drops under this above RED's head (a slope behind him, a short boom).
pub(super) const EYE_ABOVE_HEAD: f32 = 0.25;
/// How far the camera may stand from `target` along `direction` (its boom): 4.6, shortened against solid scenery so
/// that it cannot sit inside buildings (past the map's edge the neighbour's trees and walls count too, S3, SW-9).
pub(super) fn clear_boom(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, letsgo: bool, target: Vec3, direction: Vec3) -> f32 {
    clear_boom_up_to(world, map, scenery, letsgo, target, direction, firered_native_prototype::riding::CAMERA_BOOM)
}
/// clear_boom for a boom that may be longer than the game's own 4.6 (a tall mount, riding::framing).
pub(super) fn clear_boom_up_to(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, letsgo: bool, target: Vec3, direction: Vec3, longest: f32) -> f32 {
    let m = world.map(map);
    let around = if m.indoor { vec![(map.to_string(), Vec3::ZERO)] } else { neighbourhood(world, map, 1) };
    let mut distance = longest;
    // D-861 (owner: "keep orbit everywhere"): in a room the game builds in Let's Go's things the wall rows between the eye and RED are cut
    // away (`CutWall`, `cut_walls`), so the back wall stops no boom: the camera keeps its pitch and orbit and the wall fades instead.
    let cut_back = letsgo && m.indoor && firered_native_prototype::rooms::built(m);
    // D-862: the Let's Go building the player himself stands under (its eaves over a door): the boom passes over its open cells (D-1145: its blocked
    // cells below the roof stop it, as any building's do).
    let own = if letsgo && !m.indoor { building_over(world, &around, scenery, target.x, target.z).map(|b| (b.0, b.1)) } else { None };
    let came_out = scenery.came_out.lock().map(|g| g.clone()).unwrap_or(None);
    // Where the run of points under a building's eaves the boom is passing began (None out of it).
    let mut eaves_from: Option<f32> = None;
    // A made room's walls stand round its floor: the floor's west, north and east edges (its front is open).
    let walls = (m.indoor && !m.heights.is_empty()).then(|| {
        let floor = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.terrain_walkable(*c));
        floor.fold((i32::MAX, i32::MAX, i32::MIN), |(w, n, e), c| (w.min(c.0), n.min(c.1), e.max(c.0)))
    });
    let last = (longest * 10.).ceil() as i32;
    for step in 3..last + 1 {
        let t = step as f32 * 0.1;
        let point = target + direction * t;
        let (m, cell, o) = cell_anywhere(world, &around, point.x, point.z).unwrap_or((m, Cell(point.x.round() as i32, point.z.round() as i32), Vec3::ZERO));
        let ground = scenery.ground(letsgo, &m.id, point.x - o.x, point.z - o.z);
        let up = point.y - ground;
        let (px, pz) = (point.x - o.x, point.z - o.z);
        // FireRed's house and lab boxes are the buildings only where nothing else is: the kit draws them on a map not drawn from Let's Go's
        // scenery or one it overlays (`spawn_scenery`'s `!lg || overlay`), and they stand in for an import that measured no building boxes
        // (`spawn_fillers`' rule). Where Let's Go draws the map with its measured buildings, those are what is there, solid up to their roofs
        // (`lg_building` below), and FireRed's box stands for nothing drawn: its edge, 0.2 past the lab's cells, reached into the open row in
        // front of Oak's lab, and RED out of his rival's door had the camera lifted over a wall no one sees (61 degrees down, 2.4 from him).
        let lg_boxes = letsgo && !m.indoor && scenery.scenes.contains_key(m.id.as_str()) && scenery.heights.get(m.id.as_str()).is_some_and(|g| !g.buildings.is_empty());
        let fr_boxes = !lg_boxes || scenery.overlay.contains(m.id.as_str());
        let building = fr_boxes && m.props.iter().any(|v| {
            ["house", "lab"].contains(&v.kind.as_str())
                && px >= v.at.0 as f32 - 0.7
                && px <= (v.at.0 + v.size.0) as f32 - 0.3
                && pz >= v.at.1 as f32 - 0.7
                && pz <= (v.at.1 + v.size.1) as f32 - 0.3
                && up < 3.9
        });
        // Outdoors only tall blocking tiles (trees, walls) stop the boom; ledges and water don't.
        let tall = m.indoor || (m.in_bounds(cell) && m.tiles[cell.1 as usize].as_bytes()[cell.0 as usize] == b'X');
        // As high as what stands there is drawn: FireRed's trees and every thing of Let's Go's 3.6; the game's own stand-in block or
        // fence only the kit's height (a camera over a low block has nothing in front of it; a signpost is a post). The game's pieces
        // stand on every blocked cell of a map not drawn from Let's Go's scenery, and, on a map drawn from it, on each blocked cell its
        // things leave bare (under world_fill::SHOWN of the cell covered, the import's walls file counted): the game's filler there
        // (`spawn_fillers`, world_fill::fillers), the kit's blocks on a map the scenery overlays. Celadon's fence row in front of the
        // Game Corner is such a filler (its cells are in celadon_walls.json; the kit's fence is 0.77 high): counted 3.6 high, it ended
        // the boom 0.3 behind RED out of the Game Corner's door, and the camera went over him at 80 degrees down.
        let tree = m.in_bounds(cell) && super::world_fill::is_tree(m, m.cell(cell) & 0x3ff);
        let lg_drawn = scenery.scenes.contains_key(m.id.as_str());
        let filled = (scenery.overlay.contains(m.id.as_str()) || scenery.heights.contains_key(m.id.as_str()))
            && scenery.heights.get(m.id.as_str()).map_or(0., |g| g.covered(cell.0, cell.1)) < super::world_fill::SHOWN;
        let low = letsgo && !m.indoor && m.in_bounds(cell) && (!lg_drawn || filled) && !tree;
        let high = if m.indoor { if cell.1 < 2 { 2.8 } else { 0.65 } } else if low { super::world_fill::KIT_BLOCK_HIGH + 0.3 } else { 3.6 };
        let solid = match walls {
            // (past the floor's edge and under the walls' top: the eye would stand outside the room)
            Some((west, north, east)) => up < ROOM_WALL && (px < west as f32 - 0.5 || px > east as f32 + 0.5 || pz < north as f32 - 0.5),
            None => m.in_bounds(cell) && tall && !m.terrain_walkable(cell) && up < high && !(cut_back && cell.1 < 2),
        };
        // S-12: on a map drawn from Let's Go scenery what stands between the camera and the player fades (the field shader)
        // and the camera keeps its distance.
        // The boom stays long only past a thing that takes the fade: a Let's Go thing (the map's file says a thing covers the
        // cell) or a tree of FireRed's, which is drawn as Let's Go's own tree on every outdoor map and takes the same fade;
        // not nearer the eye than the fade starts (the last tenth of the way). Anything else (a kit stand-in, the game's
        // filler) pulls the camera in as it always did, up to its own height (`low`).
        // BUG-2561de2a: a Sevii island's made cliff is cover but takes no fade: the boom stops at it (the importer's `made_rock`).
        let made_rock = scenery.heights.get(m.id.as_str()).is_some_and(|g| g.made_rock.contains(&(cell.0, cell.1)));
        let faded = letsgo && !m.indoor && t < 4.6 * 0.9 && !made_rock
            && (tree || scenery.heights.get(m.id.as_str()).is_some_and(|g| scenery.scenes.contains_key(m.id.as_str()) && g.covered(cell.0, cell.1) >= 0.5));
        // S11: the ship lying at her berth is solid at her real height (the camera on the gangway's last cells stands south of the player,
        // where the hull is): the boom ends before it and the view lifts over the player.
        let hull = letsgo && !scenery.hull_gone.load(std::sync::atomic::Ordering::Relaxed) && scenery.berths.get(&m.id).is_some_and(|b| {
            let f = b.footprint();
            px >= f[0] && px <= f[2] && pz >= f[1] && pz <= f[3] && point.y < b.top
        });
        // D-862 (#828, owner: "Yes solid"): a Let's Go building is solid for the boom, whatever fades, up to its roof (the import's
        // `Heights::tops`): the boom ends before it, and clear_view lifts the eye until it stands over the roof. Trees and low things keep fading.
        // BUG-99f3e107: over a cell the building does not stand on, the box is its eaves or porch, open air the boom passes under
        // (`under_eaves`). The eye never stops there (it would stand in the eaves): a boom that ends under them ends before them, as before.
        // D-1145 (BUG-5f1eae2c): the player's own building stops the boom over its blocked (X) cells below its roof like any other; its open
        // cells, the door cell included, are no wall for it.
        let over = if letsgo && !m.indoor { building_over(world, &around, scenery, point.x, point.z).filter(|(_, _, top)| point.y < *top) } else { None };
        // D-1146 (owner: "Keep it behind RED"): the building whose door the player last came out of is no wall for the boom (the X cells FireRed
        // blocks still are).
        let came = over.as_ref().is_some_and(|(id, i, _)| came_out.as_ref().is_some_and(|(cm, ci)| cm == id && ci == i));
        // The eye of an arrival out of a door stands in the building's shell, not in its walls or roof: where the boom would reach within
        // CAME_MARGIN of the roof or of the wall it is heading into (or through them), it ends there, never under MIN_BOOM (a lift over the
        // roof is what the exemption is there to avoid). Viridian Forest's south gate: the eye was 0.2 under its roof and 0.6 from its far wall.
        let came_box = if came { over.as_ref().and_then(|(id, i, top)| scenery.heights.get(id.as_str()).and_then(|h| h.buildings.get(*i)).map(|b| (*b, *top))) } else { None };
        let boxed = over.is_some() && !came;
        let own_open = over.as_ref().is_some_and(|(id, i, _)| Some((id.clone(), *i)) == own) && m.in_bounds(cell) && (m.tiles[cell.1 as usize].as_bytes()[cell.0 as usize] != b'X' || m.warps.iter().any(|w| w.at == cell));
        // BUG-da09eb6a: the roof he stands under is cleared on the line to him (`stands_under`), so the boom may end under it on an open cell.
        let eaves = boxed && !own_open && under_eaves(m, cell);
        let lg_building = boxed && !eaves && !own_open;
        if hull || lg_building || ((building || solid) && !faded) {
            distance = (eaves_from.unwrap_or(t) - 0.25).max(0.25);
            break;
        }
        if t - 0.25 >= MIN_BOOM && came_box.is_some_and(|(b, top)| came_squeezed(&b, top, px, pz, point.y, direction)) {
            distance = (t - 0.25).max(MIN_BOOM).min(longest);
            break;
        }
        eaves_from = if eaves { eaves_from.or(Some(t)) } else { None };
        if step == last {
            distance = eaves_from.map_or(longest, |e| (e - 0.25).max(0.25));
        }
    }
    distance
}

/// How far the eye of an arrival out of a door keeps from the building's roof and from the wall the boom is heading into.
pub(super) const CAME_MARGIN: f32 = 0.8;

/// Whether the boom's point (map-local `px`, `pz`, height `y`) is within CAME_MARGIN of the roof `top` or of the wall of the box `b` (x0, x1, z0, z1) that
/// `direction` heads into, on an axis the boom runs along at all.
pub(super) fn came_squeezed(b: &[f32; 4], top: f32, px: f32, pz: f32, y: f32, direction: Vec3) -> bool {
    let inside = px >= b[0] && px <= b[1] && pz >= b[2] && pz <= b[3] && y < top;
    inside
        && (y > top - CAME_MARGIN
            || (direction.x > 1e-3 && px > b[1] - CAME_MARGIN)
            || (direction.x < -1e-3 && px < b[0] + CAME_MARGIN)
            || (direction.z > 1e-3 && pz > b[3] - CAME_MARGIN)
            || (direction.z < -1e-3 && pz < b[2] + CAME_MARGIN))
}

/// Whether the player, his head at `at`, stands under the roof of a Let's Go building (a porch, a canopy, a gate house drawn wider than
/// FireRed's): the fade then clears that building on the line to him, and its open cells are no wall for the boom (BUG-da09eb6a).
pub(super) fn stands_under(scenery: &models::Scenery, map: &str, at: Vec3) -> bool {
    scenery.heights.get(map).is_some_and(|h| {
        h.buildings.iter().enumerate().any(|(i, b)| at.x >= b[0] && at.x <= b[1] && at.z >= b[2] && at.z <= b[3] && at.y < scenery.building_top(map, i, at.x, at.z))
    })
}

/// D-1146: the building the player has just come out of (`Scenery::came_out`) holds the camera's eye, under its roof: the fade then clears its
/// pieces near the eye (letsgo_material::fade).
pub(super) fn eye_inside_came_out(scenery: &models::Scenery, map: &str, eye: Vec3) -> bool {
    let Some((cm, ci)) = scenery.came_out.lock().ok().and_then(|g| g.clone()) else { return false };
    if cm != map {
        return false;
    }
    let Some(h) = scenery.heights.get(map) else { return false };
    let Some(b) = h.buildings.get(ci) else { return false };
    eye.x >= b[0] && eye.x <= b[1] && eye.z >= b[2] && eye.z <= b[3] && eye.y < scenery.building_top(map, ci, eye.x, eye.z)
}

/// D-1146: the building whose door a player arriving at `cell` of `map` (a warp's cell) has just come out of: the one whose box, grown by a cell,
/// holds the cell. None for an arrival that is not at a warp, an indoor map, or a map with no measured buildings.
pub(super) fn came_out_of(world: &firered_native_prototype::World, scenery: &models::Scenery, map: &str, cell: Cell) -> Option<(String, usize)> {
    let m = world.map(map);
    if m.indoor || !m.warps.iter().any(|w| w.at == cell) {
        return None;
    }
    let h = scenery.heights.get(map)?;
    let (x, z) = (cell.0 as f32, cell.1 as f32);
    h.buildings.iter().position(|b| x >= b[0] - 1. && x <= b[1] + 1. && z >= b[2] - 1. && z <= b[3] + 1.).map(|i| (map.to_string(), i))
}

/// D-1146: whether the boom at `direction` from `target` meets the building (its box below its roof) on its way: while it does the building
/// stays the one he has come out of; once it does not, that ends (the building is an ordinary one again).
pub(super) fn boom_meets(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, target: Vec3, direction: Vec3, longest: f32, building: &(String, usize)) -> bool {
    let around = neighbourhood(world, map, 1);
    (3..=(longest * 10.).ceil() as i32).any(|step| {
        let point = target + direction * (step as f32 * 0.1);
        building_over(world, &around, scenery, point.x, point.z).is_some_and(|(id, i, top)| id == building.0 && i == building.1 && point.y < top)
    })
}

/// Whether a Let's Go building's box over the cell `c` is open air under its eaves or a porch roof, not its body (D-862 keeps the boom out of
/// the body): any cell FireRed's building does not stand on (the boom's own rule: not a tall blocking cell; ledges and water are open), unless
/// it is a door set in the building's wall (a warp with a blocking cell beside it, across the way one walks into it: the Pokemon Center's door
/// between its walls). The boxes are the footprints overhangs included (M1), and the player walks under them: Route 7's east gate stands its
/// wall on the far side of the column one walks out of its door, under a canopy 1.4 above the ground, and its box reaches 0.735 over that
/// column; two steps north of the door, out from under it, the boom along the column was stopped 0.4 behind RED and the camera went over the
/// roof, 80 degrees down, where under the canopy it had been at his own pitch. A cave's mouth is rock, never eaves: in a cave every box holds.
pub(super) fn under_eaves(m: &firered_native_prototype::Map, c: Cell) -> bool {
    let open = |p: Cell| m.in_bounds(p) && m.tiles[p.1 as usize].as_bytes()[p.0 as usize] != b'X';
    if super::world_fill::is_cave(m) || !open(c) {
        return false;
    }
    !m.warps.iter().any(|w| w.at == c)
        || firered_native_prototype::doors::way_of(m, c).is_some_and(|d| open(Cell(c.0 + d.1, c.1 + d.0)) && open(Cell(c.0 - d.1, c.1 - d.0)))
}

/// The Let's Go building over the point (x, z) of the current map's frame (the point on whichever map of `near` it falls on): its map, its
/// number in that map's `Heights::buildings` and its roof as drawn there (`Scenery::building_top`). None on a map not drawn from Let's Go scenery.
pub(super) fn building_over(world: &firered_native_prototype::World, near: &[(String, Vec3)], scenery: &models::Scenery, x: f32, z: f32) -> Option<(String, usize, f32)> {
    let (m, _, o) = cell_anywhere(world, near, x, z)?;
    if !scenery.scenes.contains_key(m.id.as_str()) {
        return None;
    }
    let (px, pz) = (x - o.x, z - o.z);
    let i = scenery.heights.get(m.id.as_str())?.buildings.iter().position(|b| px >= b[0] && px <= b[1] && pz >= b[2] && pz <= b[3])?;
    Some((m.id.clone(), i, scenery.building_top(&m.id, i, px, pz)))
}

/// A person's head (1.15 above the feet) at map position `at`, on the DRAWN ground there: Let's Go's terrain stands above or below
/// FireRed's flat height (Route 3's ledges and slopes), and a point at a flat 1.15 would be under it.
pub(super) fn head_of(scenery: &models::Scenery, letsgo: bool, map: &str, at: [f32; 2]) -> Vec3 {
    Vec3::new(at[0], scenery.ground(letsgo, map, at[0], at[1]) + 1.15, at[1])
}
/// Where the camera looks while a trainer shows itself: between RED's head and the trainer's, so both stay in the picture.
pub(super) fn sighting_goal(red: Vec3, trainer: Vec3) -> Vec3 {
    red.lerp(trainer, 0.5)
}
/// How near a trainer is to RED for the two to be framed as a pair (its walk-up and its talk).
pub(super) const PAIR_RANGE: f32 = 3.5;
/// The turn (radians, added to the camera's `angle`) that takes RED and a trainer near him out of one line of sight: when the line between them lies within 50 degrees of the
/// camera's view the nearer hides the other, so the camera goes round them by the least turn (at most a quarter circle) that leaves it 65 degrees or more off the line; 0 when
/// they already show side by side. `red` and `trainer` are ground positions (x, z).
pub(super) fn pair_turn(angle: f32, red: [f32; 2], trainer: [f32; 2]) -> f32 {
    let axis = (trainer[0] - red[0], trainer[1] - red[1]);
    let len = axis.0.hypot(axis.1);
    if len < 1e-3 {
        return 0.;
    }
    // |cos| of the angle between the line RED-trainer and the camera's view (from the eye to the player: minus the boom's horizontal).
    let along = |a: f32| ((axis.0 * -a.sin() + axis.1 * -a.cos()) / len).abs();
    if along(angle) <= 50_f32.to_radians().cos() {
        return 0.;
    }
    for degrees in 1..=90 {
        for sign in [1., -1.] {
            let turn = sign * (degrees as f32).to_radians();
            if along(angle + turn) <= 65_f32.to_radians().cos() {
                return turn;
            }
        }
    }
    0.
}
/// The camera's own angle is one number, riding::CAMERA_PITCH: a new game's camera and the R key take it from there, so a measured
/// angle is a change of that one line.
#[cfg(test)]
#[test]
fn the_cameras_own_angle_is_written_once() {
    for (name, source) in [("main.rs", include_str!("main.rs")), ("app-base/src/lib.rs", include_str!("../app-base/src/lib.rs"))] {
        for line in source.lines().map(str::trim) {
            assert!(!line.starts_with("pitch: 0.") && !line.starts_with("p.pitch = 0."), "{name}: {line}");
        }
    }
}

/// Let's Go's camera as measured from its pictures (D-1551): a made town and a made room each their three numbers, the player's own turn
/// kept; the old maps keep ours.
#[cfg(test)]
#[test]
fn a_made_zone_s_camera_is_let_s_go_s() {
    use firered_native_prototype::riding::{CAMERA_BOOM, CAMERA_FOV, CAMERA_PITCH, camera_boom, camera_fov, camera_pitch, view_of};
    let degrees = std::f32::consts::PI / 180.;
    for (made, down, boom, lens) in [(Some(false), 32. * degrees, 10.5, 34.5 * degrees), (Some(true), 26. * degrees, 6., 34.5 * degrees), (None, CAMERA_PITCH, CAMERA_BOOM, CAMERA_FOV)] {
        let made_view = view_of("route1", made);
        assert_eq!((camera_boom(CAMERA_BOOM, made_view), camera_fov(made_view)), (boom, lens), "{made:?}");
        for turn in [0., 0.1] {
            assert!((camera_pitch(CAMERA_PITCH + turn, made_view) - (down + turn)).abs() < 1e-5, "{made:?}");
        }
        assert!((camera_boom(CAMERA_BOOM + 2., made_view) - (boom + 2.)).abs() < 1e-5, "a tall mount's longer boom is as much longer");
    }
}

/// A made room's walls stand round its floor and end the boom, so the eye stays in the room; its front is open, as Let's Go's rooms are,
/// and the boom passes it at full length.
#[cfg(test)]
#[test]
fn a_made_room_s_boom_ends_at_a_side_or_back_wall_and_passes_its_open_front() {
    let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let at = world.maps.iter().position(|m| m.id == "home").unwrap();
    let m = &mut world.maps[at];
    m.heights = vec![0.; m.width() * m.height()];
    let cells: Vec<Cell> = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.terrain_walkable(*c)).collect();
    let (west, east, north, south) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap(), cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
    let scenery = models::Scenery::default();
    let pitch = 26f32.to_radians();
    let boom = |cell: Cell, angle: f32| clear_boom_up_to(&world, "home", &scenery, true, Vec3::new(cell.0 as f32, 1.15, cell.1 as f32), boom_direction(angle, pitch), 6.);
    let quarter = std::f32::consts::FRAC_PI_2;
    let beside = |x: i32| *cells.iter().find(|c| c.0 == x).unwrap();
    for (cell, angle, wall) in [(beside(west), -quarter, "west"), (beside(east), quarter, "east")] {
        let got = boom(cell, angle);
        assert!(got < 1., "{wall} wall: {got}");
    }
    let back = *cells.iter().find(|c| c.1 == north).unwrap();
    assert!(boom(back, std::f32::consts::PI) < 1.5, "back wall");
    let front = *cells.iter().find(|c| c.1 == south).unwrap();
    assert_eq!(boom(front, 0.), 6., "the open front");
}

/// The way from the player to the camera at the angle `angle` and the pitch `pitch`.
pub(super) fn boom_direction(angle: f32, pitch: f32) -> Vec3 {
    Vec3::new(angle.sin() * pitch.cos(), pitch.sin(), angle.cos() * pitch.cos())
}

/// The steepest the camera is lifted over what stands behind the player (nearly straight above him).
const PITCH_MOST: f32 = 1.4;

/// The camera's pitch and boom behind the player, one rule on every map: his own pitch while the boom is free to MIN_BOOM;
/// where something that does not fade stands nearer, the camera is lifted over it, by the least that gives MIN_BOOM (a wall
/// right behind him: looking down on him from over the wall's edge), so he is whole in the frame and nothing is in front.
pub(super) fn clear_view(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, letsgo: bool, target: Vec3, angle: f32, pitch: f32, longest: f32) -> (f32, f32) {
    const STEPS: usize = 14;
    for k in 0..=STEPS {
        let lifted = pitch + (PITCH_MOST - pitch).max(0.) * k as f32 / STEPS as f32;
        let boom = clear_boom_up_to(world, map, scenery, letsgo, target, boom_direction(angle, lifted), longest);
        if boom >= MIN_BOOM {
            return (lifted, boom);
        }
    }
    (pitch.max(PITCH_MOST), MIN_BOOM)
}

/// C40 (owner: the edge camera takes over too hard): how far toward the camera the view is looked at ahead, in tiles.
const EDGE_EASE_TILES: f32 = 3.;

/// `clear_view`, eased in over the last tiles before it bites: the view that player would have one and two tiles nearer to what
/// stands behind him counts for 2/3 and 1/3 of the way, so the lift and the shorter boom begin early and meet the full guard at the
/// wall instead of snapping there. Never less than `clear_view` at his own place, so RED is kept whole exactly as before.
pub(super) fn eased_view(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, letsgo: bool, target: Vec3, angle: f32, pitch: f32, longest: f32) -> (f32, f32) {
    let (mut lifted, mut boom) = clear_view(world, map, scenery, letsgo, target, angle, pitch, longest);
    let toward = Vec3::new(angle.sin(), 0., angle.cos());
    for ring in [1., 2.] {
        let w = 1. - ring / EDGE_EASE_TILES;
        let (l, b) = clear_view(world, map, scenery, letsgo, target + toward * ring, angle, pitch, longest);
        lifted = lifted.max(pitch + (l - pitch) * w);
        boom = boom.min(longest + (b - longest) * w);
    }
    (lifted, boom.max(MIN_BOOM))
}

/// What one of Let's Go's cameras adds to the place's view `row` while it is in force: the angle down (`room_turn`: what a made
/// room's own angle had added, taken back), the boom, the lens, the point looked at up and south, and the turn about the player.
pub(super) fn box_adds(camera: &firered_native_prototype::riding::PlaceCamera, row: firered_native_prototype::riding::View, room_turn: f32) -> [f32; 6] {
    let view = camera.view();
    [view.pitch - row.pitch - room_turn, view.boom - row.boom, view.fov - firered_native_prototype::riding::camera_fov(Some(row)), camera.look[0] - firered_native_prototype::riding::CAMERA_TARGET, camera.look[1], camera.eye[0].atan2(camera.eye[2])]
}

/// D-1561: the camera's angle on a made zone: raised only while the eye or the near end of its line would be inside something solid
/// (`tops`: the highest solid point over each cell). Its distance is kept, and what only stands between it and RED moves nothing.
pub(super) fn out_of_solid(tops: &std::collections::HashMap<Cell, f32>, target: Vec3, angle: f32, pitch: f32, boom: f32) -> f32 {
    const STEPS: usize = 14;
    (0..=STEPS)
        .map(|k| pitch + (PITCH_MOST - pitch).max(0.) * k as f32 / STEPS as f32)
        .find(|&lifted| {
            let direction = boom_direction(angle, lifted);
            [0., 0.5, 1.].iter().all(|back| {
                let point = target + direction * (boom - back);
                tops.get(&Cell(point.x.round() as i32, point.z.round() as i32)).is_none_or(|&top| point.y > top)
            })
        })
        // (under something higher than the steepest angle clears: the steepest)
        .unwrap_or(pitch.max(PITCH_MOST))
}

/// How steep the one angle of a room may be.
const ROOM_PITCH_MOST: f32 = 55. * std::f32::consts::PI / 180.;

/// The one angle of a made room, the same wherever he stands in it: its place's own (`view`, Let's Go's camera there), raised only as
/// far as the line from the camera to RED's middle needs to be clear from every cell he can stand on (`cells`, with each floor's
/// height), at most ROOM_PITCH_MOST. A cell no angle up to
/// that sees raises nothing, and a measured camera is not raised at all. The distance stays the place's, so he keeps his size. `triangles`: what stands in the room, in the drawn
/// frame (a thin wall is as thin as it is). -> (pitch, the cells still hidden).
pub(super) fn room_pitch(triangles: &[[[f32; 3]; 3]], cells: &[(Cell, f32)], view: firered_native_prototype::riding::View) -> (f32, Vec<Cell>) {
    use firered_native_prototype::riding::CAMERA_TARGET;
    let boom = view.boom;
    // What stands over each square of the floor.
    let mut over: std::collections::HashMap<Cell, Vec<usize>> = Default::default();
    for (i, t) in triangles.iter().enumerate() {
        let span = |k: usize| (t.iter().map(|v| v[k]).fold(f32::MAX, f32::min).round() as i32, t.iter().map(|v| v[k]).fold(f32::MIN, f32::max).round() as i32);
        let ((x0, x1), (z0, z1)) = (span(0), span(2));
        for x in x0..=x1 {
            for z in z0..=z1 {
                over.entry(Cell(x, z)).or_default().push(i);
            }
        }
    }
    let seen = |(cell, floor): (Cell, f32), pitch: f32| {
        let feet = Vec3::new(cell.0 as f32, floor, cell.1 as f32);
        let body = feet + Vec3::Y * 0.6;
        let eye = feet + Vec3::Y * CAMERA_TARGET + boom_direction(0., pitch) * boom;
        let (near, far) = (body.x.min(eye.x).round() as i32, body.x.max(eye.x).round() as i32);
        let deep = eye.z.ceil() as i32;
        (near..=far).all(|x| (cell.1..=deep).all(|z| over.get(&Cell(x, z)).is_none_or(|list| list.iter().all(|&i| !crosses(body, eye, triangles[i].map(Vec3::from_array))))))
    };
    // (a measured camera stands as measured)
    let most = if view.measured { view.pitch } else { ROOM_PITCH_MOST.max(view.pitch) };
    let steps = ((most - view.pitch).to_degrees().ceil()) as usize;
    let at = |step: usize| (view.pitch + (step as f32).to_radians()).min(most);
    let mut step = 0;
    // (raising the angle for one cell may hide another, under something hanging: until none asks for more)
    loop {
        let before = step;
        for &cell in cells {
            if !seen(cell, at(step)) {
                step = (step + 1..=steps).find(|&s| seen(cell, at(s))).unwrap_or(step);
            }
        }
        if step == before || step == steps {
            break;
        }
    }
    (at(step), cells.iter().filter(|&&cell| !seen(cell, at(step))).map(|c| c.0).collect())
}

/// Whether the line from `body` to `eye` goes through the triangle `t` (not where it only starts on it: what he stands against).
fn crosses(body: Vec3, eye: Vec3, t: [Vec3; 3]) -> bool {
    let way = eye - body;
    let (a, b) = (t[1] - t[0], t[2] - t[0]);
    let p = way.cross(b);
    let det = a.dot(p);
    if det.abs() < 1e-9 {
        return false;
    }
    let from = body - t[0];
    let u = from.dot(p) / det;
    let q = from.cross(a);
    let v = way.dot(q) / det;
    let along = b.dot(q) / det;
    u >= 0. && v >= 0. && u + v <= 1. && along > 0.02 && along < 1.
}

/// The boom while the way behind RED is `clear()` long: in the open air (D-1561) and in a made room with its one angle (D-1569)
/// the camera keeps its `distance`.
pub(super) fn boom_kept(open_air: bool, room: bool, distance: f32, clear: impl FnOnce() -> f32) -> f32 {
    if open_air || room { distance } else { distance.min(clear().max(MIN_BOOM)) }
}

/// Where the camera's eye is: `boom` from `target` along `direction`, never under the ground there (`ground_at` x z) nor
/// under `EYE_ABOVE_HEAD` above his head.
pub(super) fn eye_of(target: Vec3, direction: Vec3, boom: f32, ground_at: impl Fn(f32, f32) -> f32) -> Vec3 {
    let mut eye = target + direction * boom;
    eye.y = eye.y.max(ground_at(eye.x, eye.z) + 0.6);
    eye.y = eye.y.max(target.y + EYE_ABOVE_HEAD);
    eye
}
/// Connected outdoor maps around `start` with their offsets in start's tile frame.
/// The map and cell under a point of the current map's frame (S3, SW-9): the current map's own, or, past its
/// edge, the connected neighbour's that the point falls in. `near` is `neighbourhood(.., 1)`.
pub(super) fn cell_anywhere<'a>(world: &'a firered_native_prototype::World, near: &[(String, Vec3)], x: f32, z: f32) -> Option<(&'a firered_native_prototype::Map, Cell, Vec3)> {
    near.iter().find_map(|(id, o)| {
        let m = world.map(id);
        let cell = Cell((x - o.x).round() as i32, (z - o.z).round() as i32);
        m.in_bounds(cell).then_some((m, cell, *o))
    })
}
pub(super) fn neighbourhood(world: &firered_native_prototype::World, start: &str, depth: usize) -> Vec<(String, Vec3)> {
    let mut out = vec![(start.to_string(), Vec3::ZERO)];
    let mut level = vec![0usize];
    let mut i = 0;
    while i < out.len() {
        let (id, o) = out[i].clone();
        let d = level[i];
        i += 1;
        let m = world.map(&id);
        if d >= depth || m.indoor {
            continue;
        }
        for c in &m.connections {
            if out.iter().any(|(k, _)| *k == c.map) {
                continue;
            }
            let t = world.map(&c.map);
            let off = match c.direction.as_str() {
                "up" => Vec3::new(c.offset as f32, 0., -(t.height() as f32)),
                "down" => Vec3::new(c.offset as f32, 0., m.height() as f32),
                "left" => Vec3::new(-(t.width() as f32), 0., c.offset as f32),
                _ => Vec3::new(m.width() as f32, 0., c.offset as f32),
            };
            out.push((c.map.clone(), o + off));
            level.push(d + 1);
        }
    }
    out
}
/// The maps drawn around `start`, and the maps whose border pattern the fill may show (S1, SW-2; D-347), each with its offset in
/// start's frame. Drawn: the map, the maps of its connections (FireRed's own set, fieldmap.c:103-171, `InitMapLayoutData` ->
/// `InitBackupMapLayoutConnections`), and the maps that come within the fill's reach (`FILL`) of one of those, which takes in the
/// second ring. The second ring is the least D-347 allows: what a cell shows never depends on the current map, and a cell within
/// `FILL` of a connection is seen from both sides of that border, so a map there is drawn from both sides and not as border fill
/// from one (world_fill's `every_border_shows_the_same_from_either_side`). Nothing further (held-map-set: the flight's wider view,
/// a third ring and the warps' maps held the Let's Go scenes of 16 to 24 maps, and the game ran out of memory,
/// tmp\mem-breakdown-vermilion.md). Inside, the room alone. `around`: the drawn maps and every connected map within twice the
/// fill's reach of one (the only maps that can be nearest to a fill cell); only their map data is read, never a scene.
pub(super) fn in_view(world: &firered_native_prototype::World, start: &str) -> (Vec<(String, Vec3)>, Vec<(String, Vec3)>) {
    use super::world_fill::FILL;
    let all = neighbourhood(world, start, usize::MAX);
    let rect = |(id, o): &(String, Vec3)| {
        let m = world.map(id);
        (o.x.round() as i32, o.z.round() as i32, m.width() as i32, m.height() as i32)
    };
    // Tiles between two maps' rectangles (0 when they touch or overlap).
    let gap = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| (a.0 - (b.0 + b.2)).max(b.0 - (a.0 + a.2)).max(a.1 - (b.1 + b.3)).max(b.1 - (a.1 + a.3)).max(0);
    let near: Vec<(i32, i32, i32, i32)> = neighbourhood(world, start, 1).iter().map(rect).collect();
    let drawn: Vec<(String, Vec3)> = all.iter().filter(|m| near.iter().any(|n| gap(*n, rect(m)) <= FILL)).cloned().collect();
    let shown: Vec<(i32, i32, i32, i32)> = drawn.iter().map(rect).collect();
    let around = all.into_iter().filter(|m| shown.iter().any(|d| gap(*d, rect(m)) <= 2 * FILL)).collect();
    (drawn, around)
}
/// The neighbour across the nearest border the player at `at` on `map` is within `limit_for(neighbour)` tiles of (outdoor neighbours only; the
/// smallest gap wins, the first listed on a tie): the one border whose files are held ahead. Each border is judged by its own line. The border
/// already held (`held_via`) stays the pick unless another is nearer by `AHEAD_SWITCH` tiles.
fn nearest_border(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>, limit_for: &dyn Fn(&str) -> i32) -> Option<String> {
    let cur = world.map(map);
    let (px, pz) = at;
    let (w, h) = (cur.width() as i32, cur.height() as i32);
    let mut best: Option<(i32, &str)> = None;
    let mut held: Option<i32> = None;
    for conn in &cur.connections {
        let gap = match conn.direction.as_str() {
            "up" => pz,
            "down" => h - 1 - pz,
            "left" => px,
            _ => w - 1 - px,
        };
        if gap <= limit_for(&conn.map) && !world.map(&conn.map).indoor && best.is_none_or(|(g, _)| gap < g) {
            best = Some((gap, conn.map.as_str()));
        }
        if held_via == Some(conn.map.as_str()) && gap <= limit_for(&conn.map) && !world.map(&conn.map).indoor {
            held = Some(held.map_or(gap, |g| g.min(gap)));
        }
    }
    match (best, held, held_via) {
        (Some((g, _)), Some(h), Some(via)) if h <= g + AHEAD_SWITCH => Some(via.to_string()),
        (best, _, _) => best.map(|(_, id)| id.to_string()),
    }
}
/// The maps in view of `via` and not of `map`, outdoor, that `has_scene` says have scene files, nearest ring first (the order of `in_view`).
fn scene_maps_via(world: &firered_native_prototype::World, map: &str, via: &str, has_scene: &dyn Fn(&str) -> bool) -> Vec<String> {
    let here: Vec<String> = in_view(world, map).0.into_iter().map(|(id, _)| id).collect();
    in_view(world, via).0.into_iter().map(|(id, _)| id).filter(|id| !here.contains(id) && !world.map(id).indoor && has_scene(id)).collect()
}
/// The neighbour across the nearest border a player at `at` on `map` is within `AHEAD_FAR` tiles of; `held_via`'s own border is let go
/// only beyond `AHEAD_FAR_DROP`.
pub(super) fn border_ahead(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>) -> Option<String> {
    nearest_border(world, map, at, held_via, &|via| if held_via == Some(via) { AHEAD_FAR_DROP } else { AHEAD_FAR })
}
/// The maps whose scene files are asked ahead for a player at `at` on `map`: those in view of the neighbour across the NEAREST border he is
/// within its line of (`limit_for`: 16 to ask, 20 to let go, per border), not in view of `map`, that have scene files. Nothing indoors.
/// Returns the neighbour and the maps.
fn scene_maps_ahead(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>, limit_for: &dyn Fn(&str) -> i32, has_scene: &dyn Fn(&str) -> bool) -> (Option<String>, Vec<String>) {
    if world.map(map).indoor {
        return (None, Vec::new());
    }
    match nearest_border(world, map, at, held_via, limit_for) {
        Some(via) => {
            let maps = scene_maps_via(world, map, &via, has_scene);
            (Some(via), maps)
        }
        None => (None, Vec::new()),
    }
}
/// What drawing the place `map` costs in held scenes: the loaded weight of the maps in view of it (`weight`: a map's `Scenery::loaded_bytes`).
fn drawn_weight(world: &firered_native_prototype::World, map: &str, weight: &dyn Fn(&str) -> u64) -> u64 {
    in_view(world, map).0.iter().map(|(id, _)| weight(id)).sum()
}
/// The most the game ever holds of scenery today: the heaviest drawn set of any outdoor map. Worked out once from the files' sizes; the cap
/// on what is held ahead (drawn + ahead never above it).
fn scene_cap(world: &firered_native_prototype::World, weight: &dyn Fn(&str) -> u64) -> u64 {
    world.maps.iter().filter(|m| !m.indoor).map(|m| drawn_weight(world, &m.id, weight)).max().unwrap_or(0)
}
/// Of the maps asked ahead (nearest ring first) the ones that fit: each taken while drawn + ahead stays at or under `cap`.
fn within_cap(maps: Vec<String>, drawn: u64, cap: u64, weight: &dyn Fn(&str) -> u64) -> Vec<String> {
    let mut used = drawn;
    maps.into_iter().filter(|id| {
        let w = weight(id);
        let fits = used + w <= cap;
        if fits {
            used += w;
        }
        fits
    }).collect()
}
/// Holds the Let's Go scenes of the maps drawn (`in_view`: the player's map, its connections, and the maps within the fill's reach
/// of those, D-347) and lets go of the rest the frame the map changes (BL-3287, held-map-set). Runs before `rebuild`, so every map
/// it draws is held. A crossing takes over the files already asked ahead (`SceneResidency::ask_ahead`, crossing-ahead) and asks for
/// the rest at once, read off the main thread; they lie at least a map away, past the connection the player walks into;
/// a way through (a door, a cave mouth) asks for the map it leads to when it is taken, behind its fade (`SceneResidency::pending`).
/// While the player is within `AHEAD_FAR` tiles of a border (let go beyond `AHEAD_FAR_DROP`) the files of the maps a crossing there would
/// bring into view are asked for (the nearest border's only, each border with its own lines, and only what fits under the cap of the worst
/// place today), so the crossing frame takes them over and asks for none of them; on a small map it asks the NEXT border's, once the drawn set is in. Inside a building none is drawn, but the outdoor maps
/// drawn when it was entered stay held (`SceneResidency::kept`, held-map-set-door-lift): going back out reads nothing, so the fade
/// lifts when the place is built.
pub(super) fn keep_scenes(
    mut c: Commands,
    mut donor_water: Local<HashMap<String, Entity>>,
    s: Res<Simulation>,
    scenery: Res<models::Scenery>,
    mut held: ResMut<models::SceneResidency>,
    preferences: Res<Preferences>,
    server: Res<AssetServer>,
    mut last: Local<Option<(String, bool)>>,
    mut last_at: Local<Option<(String, (i32, i32), bool)>>,
    mut cap: Local<Option<u64>>,
) {
    let _slow = Slow::new("keep_scenes");
    let key = (s.game.map.clone(), preferences.letsgo_scenery);
    let load = |p: &str| models::load_scenery_glb(&server, p);
    if last.as_ref() != Some(&key) {
        *last = Some(key);
        let now: Vec<String> = if preferences.letsgo_scenery { in_view(&s.world, &s.game.map).0.into_iter().map(|(id, _)| id).collect() } else { Vec::new() };
        // Inside: the outdoor set of the place the building was entered from (the drawn set when the last map was outdoor, else what was kept).
        let also: Vec<String> = if !preferences.letsgo_scenery || !s.world.map(&s.game.map).indoor {
            Vec::new()
        } else if !held.for_map.is_empty() && !s.world.map(&held.for_map).indoor {
            held.now.clone()
        } else {
            held.kept.clone()
        };
        held.keep(&now, &also, &scenery.scenes, &load);
        hold_donor_water(&mut c, &mut donor_water, now.iter().chain(&also), &scenery.scenes, &load, &|id| !s.world.map(id).heights.is_empty());
        held.for_map = s.game.map.clone();
        *last_at = None;
    }
    // Ahead: only when the player's place changed (the plan reads the world's map data, not a frame's work to repeat standing still), and only
    // when nothing of the drawn set is still on its way: the files asked ahead would compete with the ones the place waits for. Not asked now,
    // `last_at` stays unset, so it is asked on the first frame the drawn set is in.
    let at = (s.game.position.0, s.game.position.1);
    let state = (s.game.map.clone(), at, preferences.letsgo_scenery);
    if last_at.as_ref() == Some(&state) {
        return;
    }
    let pending = held.pending(&s.game.map, &|h| models::load_over(&server, h));
    super::crossing_log::note_pending(pending);
    let weight = |id: &str| scenery.loaded_bytes.get(id).copied().unwrap_or(0);
    let cap = *cap.get_or_insert_with(|| scene_cap(&s.world, &weight));
    let drawn: u64 = held.now.iter().map(|id| weight(id)).sum();
    let plan = if preferences.letsgo_scenery {
        files_ahead_plan(&s.world, &s.game.map, at, held.ahead_via.as_deref(), pending, drawn, cap, &weight, &|id| scenery.scenes.contains_key(id))
    } else {
        Some((None, Vec::new()))
    };
    if let Some((via, maps)) = plan {
        *last_at = Some(state);
        held.ask_ahead(via.as_deref(), &maps, &scenery.scenes, &load);
    } else if preferences.letsgo_scenery && pending > 0 {
        // The drawn set is still loading (a fly, a warp, a whiteout, a walk over a border that was not the held one): ask nothing new, but let go of
        // the files held ahead that this place's plan does not name, so they do not sit on top of the new drawn set. Indoors the plan is None: stays.
        if let Some((via, maps)) = files_ahead_plan(&s.world, &s.game.map, at, held.ahead_via.as_deref(), 0, drawn, cap, &weight, &|id| scenery.scenes.contains_key(id)) {
            held.keep_ahead_only(via.as_deref(), &maps);
        }
    }
}
/// berry-pond-flat-2: the made water files (sheet, bed and foam) of the donor maps the ponds of `maps` wear (`pond_water_donor`), as `(file)` in order, none twice. A donor
/// the install has no such file for (missing, or never imported) gives none: its ponds keep the plain colour.
fn donor_water_files<'a>(maps: impl IntoIterator<Item = &'a String>, scenes: &HashMap<String, Vec<String>>, zone: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in maps {
        let made_zone = zone(id);
        let donor = if made_zone { zone_water_donor(id, scenes) } else { pond_water_donor(id) };
        if donor == id.as_str() && !made_zone {
            continue;
        }
        for file in scenes.get(donor).into_iter().flatten() {
            if (super::letsgo_material::water_file(file).is_some_and(|(m, _)| m == donor) || super::letsgo_material::foam_file(file) == Some(donor)) && !out.contains(file) {
                out.push(file.clone());
            }
        }
    }
    out.sort();
    out
}
#[cfg(test)]
pub(super) fn donor_water_files_for_test(maps: &[String], scenes: &HashMap<String, Vec<String>>) -> Vec<String> {
    donor_water_files(maps, scenes, &|_| false)
}
/// berry-pond-flat-2: holds the donor's made water files while a pond that wears them is drawn. A donor's files are scenes of ITS map, which are asked for only
/// while that map is in view (Berry Forest, the Safari Zone and the cave floors never have Route 22's or Seafoam's), so the pond's look would never arrive. Each file
/// is held as a hidden scene: `swap` gives its sheet the field material and `record_made_water` notes it (`MadeWater`), which `outer_water_look` gives the
/// pond. Until it has loaded, and when it never does, the pond keeps the plain colour. A file no longer wanted is let go with its entity.
fn hold_donor_water<'a>(c: &mut Commands, held: &mut HashMap<String, Entity>, maps: impl IntoIterator<Item = &'a String>, scenes: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>, zone: &dyn Fn(&str) -> bool) {
    let wanted = donor_water_files(maps, scenes, zone);
    held.retain(|file, entity| {
        let keep = wanted.contains(file);
        if !keep {
            c.entity(*entity).despawn();
        }
        keep
    });
    for file in wanted {
        if !held.contains_key(&file) {
            let entity = c.spawn((SceneRoot(load(&file)), Transform::default(), Visibility::Hidden)).id();
            held.insert(file, entity);
        }
    }
}
/// What `keep_scenes` asks ahead for a player at `at` on `map`, `held_via` being the neighbour its held files are for (that border alone has the
/// let-go line): the neighbour of the nearest border and the maps that fit under `cap` with the `drawn` weight, nearest ring first. None (nothing
/// changes, nothing is asked) while `pending` drawn maps still have a scene on its way, and indoors: what is held stays as it is, so going back out
/// reads nothing.
#[allow(clippy::too_many_arguments)]
fn files_ahead_plan(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>, pending: usize, drawn: u64, cap: u64, weight: &dyn Fn(&str) -> u64, has_scene: &dyn Fn(&str) -> bool) -> Option<(Option<String>, Vec<String>)> {
    if pending > 0 || world.map(map).indoor {
        return None;
    }
    let limit_for = |via: &str| if held_via == Some(via) { AHEAD_FAR_DROP } else { AHEAD_FAR };
    let (via, maps) = scene_maps_ahead(world, map, at, held_via, &limit_for, has_scene);
    Some((via, within_cap(maps, drawn, cap, weight)))
}
pub(super) fn rebuild(
    mut c: Commands,
    mut s: ResMut<Simulation>,
    a: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut old: Query<(Entity, Option<&MapPiece>, Option<&PersonModel>, &mut Transform), (With<Geometry>, Without<LetsGoScene>, Without<super::zone_scene::Stood>)>,
    mut last_settings: Local<(Option<(bool, bool)>, Option<(String, Cell)>)>,
    preferences: Res<Preferences>,
    catalog: Res<models::Catalog>,
    scenery: Res<models::Scenery>,
    mut scenes: Query<(Entity, &LetsGoScene, &mut Transform, &mut Visibility, Has<Unsettled>)>,
    mut shift: ResMut<WorldShift>,
    kit: Res<models::Kit>,
    rooms: Res<models::RoomArt>,
    (mut clear, mut sun, mut roles, look): (ResMut<ClearColor>, Query<&mut DirectionalLight, With<SceneSun>>, Query<&mut models::Character>, Res<super::daynight_scene::DayLook>),
    (field, session, residency, zones, server, stood): (Res<field_screen::Field>, Res<super::persistence::Session>, Res<models::SceneResidency>, Option<Res<super::zone_scene::ZoneScenes>>, Res<AssetServer>, Query<(Entity, &super::zone_scene::Stood)>),
    (mut trees, fade, mut ahead, mut scene_ahead, mut border_ahead): (ResMut<BorderTrees>, Option<Res<super::fade::Fade>>, ResMut<TerrainAhead>, ResMut<SceneAhead>, ResMut<BorderAhead>),
) {
    let _slow = Slow::new("rebuild");
    // A door between the two grids of a place that stand apart draws the other one (world_layer.rs `about`).
    let part = s.world.laid.as_deref().and_then(|laid| laid.part_on(&s.game.map, s.game.position));
    if part != last_settings.1 {
        last_settings.1 = part;
        s.dirty = true;
    }
    if !s.dirty {
        return;
    }
    // V-12: a way through (a door, a stair) is built under its darkness, which has to be on the screen first: the frame that
    // starts it is a cheap one, the frame that makes the new place is the next, and the player sees black instead of a frozen
    // picture while it is made.
    if fade.as_ref().is_some_and(|f| f.fresh || s.went_through) {
        return;
    }
    // The map's scene files are asked for by `keep_scenes` (after the input that sets the map); a rebuild before they are asked for would draw the
    // map without its trees and houses and clear `dirty`, so nothing would draw them later. It stays dirty until they are (not for a map with none).
    if preferences.letsgo_scenery && !s.world.map(&s.game.map).indoor && s.world.map(&s.game.map).heights.is_empty() && residency.awaits_pieces(&s.game.map, &scenery.scenes) {
        return;
    }
    s.dirty = false;
    let m = s.world.map(&s.game.map);
    let inside = m.indoor;
    // A made zone (world_zone.rs) is drawn from its own files (zone_scene::spawn): nothing below builds anything from its cells.
    // Its people and the player stand in it as on any map.
    let zone = !m.heights.is_empty();
    // Outdoor maps stream in with their connected neighbours so walking between them has no
    // loading zone; only the current map carries NPCs and gameplay. Let's Go scenery replaces
    // the cosmetic blocks; tiles, props and NPCs stay authoritative.
    let (maps, around) = if inside { (vec![(m.id.clone(), Vec3::ZERO)], vec![]) } else { in_view(&s.world, &m.id) };
    // S1 (SW-1, SW-3): walking over a border outdoors, with nothing else changed, keeps every map that is
    // still in view and moves it by the step the origin takes; only maps newly in view are made. Any other
    // rebuild (a door, a setting, a new game) makes everything again, as before.
    let settings = (preferences.letsgo_scenery, preferences.source_art);
    let crossing = !inside && shift.1 != m.id && maps.iter().any(|(id, _)| *id == shift.1) && last_settings.0 == Some(settings);
    last_settings.0 = Some(settings);
    if let Some((_, back)) = maps.iter().find(|(id, _)| *id == shift.1) {
        shift.0 = *back;   // where the previous map now sits; camera and models carry over
    } else {
        shift.0 = Vec3::ZERO;
    }
    shift.1 = m.id.clone();
    let wanted: Vec<u64> = maps.iter().map(|(id, _)| map_tag(id)).collect();
    // The maps whose ground and scenery are built here.
    let built: &[(String, Vec3)] = if zone { &[] } else { &maps };
    let mut drawn: Vec<u64> = Vec::new();
    // The terrain `build_ahead` made for maps now coming into view stays (and is not made again below); what it made for a map that
    // did not come into view, or did not finish, goes, with the rest that is not kept.
    let ready: Vec<u64> = if crossing { ahead.ready.iter().copied().collect() } else { Vec::new() };
    let mut adopted: Vec<u64> = Vec::new();
    // The kit pieces `build_ahead_scenery` made for the maps coming into view are kept the same way, and shown; so are the models of
    // people standing in maps that are still drawn (`PersonModel`: made ahead, or by the rebuild before), carried over to
    // their places and parts instead of made again (a neighbour's person is the map's own person across the border, and back).
    let mut scenery_adopted: Vec<u64> = Vec::new();
    let cur_tag = map_tag(&m.id);
    // The maps the last crossing left to `build_ahead`: the rebuild made their scenery under the same tag as the ground made since, so a whole one is drawn
    // already, scenery and all (never made a second time).
    let was_late: Vec<u64> = ahead.late.iter().map(|id| map_tag(id)).collect();
    let mut kept_people: Vec<(PersonKey, Entity)> = Vec::new();
    // The border fill made ahead for this view (`BorderAhead`, in this map's frame) is taken at a crossing; any other goes.
    let fill_ahead = border_ahead.take(&m.id).filter(|_| crossing);
    let fill_ground = fill_ahead.as_ref().and_then(|(g, _)| *g);
    for (e, piece, person, mut t) in &mut old {
        if Some(e) == fill_ground {
            t.translation = Vec3::ZERO;
            c.entity(e).remove::<FillAhead>().try_insert(Visibility::Inherited);
            continue;
        }
        if let Some(PersonModel(key)) = person {
            if person_kept(*key, crossing, &wanted) {
                t.translation += shift.0;
                kept_people.push((*key, e));
            } else {
                c.entity(e).despawn();
            }
            continue;
        }
        match piece {
            Some(p) if scene_ahead.holds(p.0) => {
                if crossing && adopts(p.0, &wanted) {
                    t.translation += shift.0;
                    let real = p.0 ^ 2;
                    c.entity(e).try_insert((MapPiece(real), Visibility::Inherited)).remove::<AheadPiece>();
                    if !scenery_adopted.contains(&real) {
                        scenery_adopted.push(real);
                    }
                } else {
                    c.entity(e).despawn();
                }
            }
            Some(p) if ahead.holds(p.0) => {
                if crossing && wanted.contains(&p.0) && ready.contains(&p.0) {
                    t.translation += shift.0;
                    if !adopted.contains(&p.0) {
                        adopted.push(p.0);
                    }
                    if was_late.contains(&p.0) && !drawn.contains(&p.0) {
                        drawn.push(p.0);
                    }
                } else {
                    c.entity(e).despawn();
                }
            }
            Some(p) if crossing && p.0 != 0 && wanted.contains(&p.0) => {
                t.translation += shift.0;
                if !drawn.contains(&p.0) {
                    drawn.push(p.0);
                }
            }
            _ => c.entity(e).despawn(),
        }
    }
    ahead.clear();
    ahead.late.clear();
    scene_ahead.clear();
    // A map's Let's Go scenes are kept while the map is drawn (moved with the origin at a crossing), and despawned the frame it is not
    // (held-map-set: `keep_scenes` let go of its files the same frame, so its meshes and pictures go with its last entity).
    let mut kept = Vec::new();
    for (e, scene, mut transform, mut visibility, unsettled) in &mut scenes {
        let place = built.iter().find(|(id, _)| *id == scene.0);
        match place {
            // SV-10: and a scene made for another layout than the one the map shows (the Dunsparce Tunnel's dug-out tunnel) goes.
            Some(_) if scene_gone(&scenery, &field, &session, &preferences, &scene.0, scene.1)
                || scenery.off_layout(&scene.0, scene.1, s.world.map(&scene.0).layout_showing())
                || scenery.opened(&scene.0, scene.1, s.world.map(&scene.0)) => c.entity(e).despawn(),
            Some((_, o)) if preferences.letsgo_scenery => {
                *transform = scenery.scene_transform(&scene.0, *o);
                *visibility = kept_visibility(unsettled);
                kept.push((scene.0.clone(), scene.1));
            }
            _ => c.entity(e).despawn(),
        }
    }
    let started = std::time::Instant::now();
    // The spans of this rebuild, by source (stutter_smoke::RebuildSpans); the pieces of a border's crossing are given their scenes
    // over the next frames (`release_pieces`).
    let mut sp = super::stutter_smoke::RebuildSpans { map: m.id.clone(), crossing, ..default() };
    DEFER.with(|d| d.set(crossing));
    let (mut t_scene, mut t_geo, mut made_scenes) = (0f32, 0f32, 0usize);
    for (id, o) in built {
        let t0 = std::time::Instant::now();
        let map = s.world.map(id);
        let lg = preferences.letsgo_scenery && !map.indoor && scenery.scenes.contains_key(id.as_str());
        if lg {
            for (i, h) in residency.handles.get(id.as_str()).into_iter().flatten().enumerate() {
                if scene_gone(&scenery, &field, &session, &preferences, id, i) || scenery.off_layout(id, i, map.layout_showing()) || scenery.opened(id, i, map) {
                    continue;
                }
                if !kept.iter().any(|(k, j)| k == id && *j == i) {
                    made_scenes += 1;
                    if defers_scene(crossing, id, &m.id) {
                        c.spawn(deferred_scene_root(h.clone(), scenery.scene_transform(id, *o), id, i)).observe(settle_scene);
                    } else {
                        c.spawn((SceneRoot(h.clone()), scenery.scene_transform(id, *o), LetsGoScene(id.clone(), i))).observe(settle_scene);
                    }
                }
            }
        }
        t_scene += t0.elapsed().as_secs_f32() * 1000.;
        sp.scene_queue += t0.elapsed().as_secs_f32() * 1000.;
        let t1 = std::time::Instant::now();
        let overlay = scenery.overlay.contains(id.as_str());
        if !drawn.contains(&map_tag(id)) {
            // A map stands at its level (S2a, BL-3258), level with its neighbours; a height map's heights are above it.
            let base = if preferences.letsgo_scenery { scenery.level(id) } else { 0. };
            ORIGIN.with(|v| v.set(*o + Vec3::Y * base));
            TAG.with(|t| t.set(map_tag(id)));
            let ground = if lg { scenery.heights.get(id.as_str()) } else { None };
            let own = lg && scenery.own_ground.contains(id.as_str());
            let tint = ground_tint(&s.world, &scenery, id);
            // BUG-24511ded: a map beyond the one the player is in, whose terrain was not finished ahead, is made a slice a frame after the crossing.
            let waits = kit.ready && terrain_wanted(&scenery, &preferences, id) && terrain_waits_for_slices(crossing, id, &m.id, adopted.contains(&map_tag(id)));
            if waits {
                ahead.late.push(id.clone());
            }
            if (!lg || overlay) && !adopted.contains(&map_tag(id)) && !waits {
                if let (true, Some(g)) = (own, ground) {
                    timed!(sp.terrain, spawn_own_ground(&mut c, &a, &mut meshes, map, g, &tint));
                }
            }
            if let (true, Some(g), false, false) = (lg && kit.ready, ground, adopted.contains(&map_tag(id)), waits) {
                // The ground of the map beside this one at a point of this map's frame.
                let beyond = |x: f32, z: f32| {
                    cell_anywhere(&s.world, &maps, x + o.x, z + o.z)
                        .filter(|(n, _, _)| n.id != *id)
                        .map(|(n, _, no)| scenery.ground(preferences.letsgo_scenery, &n.id, x + o.x - no.x, z + o.z - no.z) - base)
                };
                let wet = super::world_fill::border_is_water(&s.world, map);
                timed!(sp.terrain, spawn_floor(&mut c, &a, &mut meshes, map, g, own, &beyond, scenery.sea_edges.get(id.as_str()).map_or(&[][..], |v| v.as_slice()), wet));
            }
            // Everything else: made ahead of the border (`SceneAhead`) when it could be, else here.
            if !scenery_adopted.contains(&map_tag(id)) {
                spawn_scenery(&mut c, &a, &mut meshes, &s.world, &maps, id, o, &preferences, &scenery, &kit, &rooms, &mut sp);
            }
            ORIGIN.with(|v| v.set(Vec3::ZERO));
            TAG.with(|t| t.set(0));
        }
        t_geo += t1.elapsed().as_secs_f32() * 1000.;
    }
    let t2 = std::time::Instant::now();
    let mut specs = Vec::new();
    match fill_ahead {
        Some((_, made)) => specs = made,
        None if zone => {}
        None if !inside => spawn_border_fill(&mut c, &a, &mut meshes, &s.world, &maps, &around, &scenery, &preferences, &kit, &mut specs),
        // an indoor harbour (the S.S. Anne's dock) has no border fill; its sea is the one sheet's too
        None => {
            if let Some((owner, pair)) = view_sea(&s.world, &maps, &scenery, &preferences) {
                spawn_made_water(&mut c, &a, &mut meshes, &owner, pair, Transform::default(), None);
            }
        }
    }
    trees.ahead.clear();
    // (one tree to a key: `tree_plan` keeps one index to a key, and a second tree with it would be made again every frame)
    let mut seen = std::collections::HashSet::new();
    specs.retain(|w| seen.insert(w.key));
    trees.want = specs;
    trees.dirty = true;
    trees.all_at_once = !crossing;
    let t_border = t2.elapsed().as_secs_f32() * 1000.;
    sp.border_fill = t_border;
    sp.scenery += t_border;
    sp.scenes_queued = made_scenes;
    sp.scenery += sp.scene_queue;
    if !zone { timed!(sp.terrain, match rooms.look(m).filter(|_| preferences.letsgo_scenery) {
        // A built room draws one mat per doorway itself (RC-16); the other ways through (stairs) keep theirs.
        Some((_, plan)) => {
            // RC-15: a stairs' own first step (the cell that warps beside the stairwell) is drawn as stairs, not as a mat; a cell an
            // escalator piece stands on (an escalator's warp cell) is the piece's: no mat there.
            let steps = firered_native_prototype::rooms::stair_steps(m, &plan);
            // RC-23: going up, the warp cell's first step is the stairs' own, of the kind of the piece it belongs to. A step the room has no stairs material
            // for gets no block, so it keeps its mat.
            let up: Vec<(Cell, &str)> = steps
                .iter()
                .filter(|(c, up)| *up && m.warps.iter().any(|w| w.at == *c && s.world.maps.iter().any(|n| n.id == w.map)))
                .map(|(c, _)| {
                    let beside = plan.pieces.iter().find(|p| p.stairs.is_some() && (p.cells.contains(c) || [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|d| p.cells.contains(&c.offset(*d)))));
                    let piece = beside.or_else(|| plan.pieces.iter().find(|p| p.stairs.is_some_and(|(way, _)| way)));
                    (*c, piece.map_or("", |p| if p.kind == "stairs" { "stairs up" } else { p.kind.as_str() }))
                })
                .collect();
            let skins = rooms.look(m).map(|(look, _)| look.step_skins.clone()).unwrap_or_default();
            let bare_step: Vec<Cell> = up.iter().filter(|(_, kind)| !skins.contains_key(*kind)).map(|(c, _)| *c).collect();
            let door: Vec<Cell> = plan.door_mats.iter().flatten().chain(plan.openings.iter()).chain(plan.door_cells.iter()).copied().chain(steps.iter().map(|(c, _)| *c).filter(|c| !bare_step.contains(c))).chain(plan.pieces.iter().filter(|p| p.kind.starts_with("escalator")).flat_map(|p| p.cells.iter().copied())).collect();
            // RC-15a: a way that leads to a place the game does not have gets no mat.
            let leads = |x: &firered_native_prototype::Mat| x.cells.iter().all(|c| m.warps.iter().filter(|w| w.at == *c).all(|w| s.world.maps.iter().any(|n| n.id == w.map)));
            let rest: Vec<firered_native_prototype::Mat> = firered_native_prototype::mats(m).into_iter().filter(|x| !x.cells.iter().any(|c| door.contains(c)) && leads(x) && !firered_native_prototype::rooms::room(m).is_some_and(|r| x.cells.iter().any(|c| r.bare.contains(c)))).collect();
            spawn_mats(&mut c, &a, &mut meshes, &rest);
            // RC-23 / room-low-blocks (a): one block to a run of step cells, in the stairs piece's own material (its treads'), as high as
            // their first step, joined to them. Going down the first step is the stairwell's rim: nothing is drawn.
            let (rows, cells) = rooms.look(m).map_or((1., 1.), |(look, _)| (look.wall_rows, look.wall.1));
            for (skin, runs) in step_blocks(&up, &skins) {
                let mut q = Quads { rows, ..Default::default() };
                for r in runs {
                    q.block(r, STEP_RISE, cells);
                }
                let (skin, strip) = skin;
                if let Some(strip) = strip {
                    q.wear(strip);
                }
                q.spawn(&mut c, &mut meshes, skin);
            }
        }
        None => spawn_markers(&mut c, &a, &mut meshes, m),
    }); }
    if zone {
        for (id, offset) in std::iter::once((m.id.clone(), Cell::default())).chain(m.joined.iter().cloned()) {
            ORIGIN.with(|v| v.set(Vec3::new(offset.0 as f32, 0., offset.1 as f32)));
            let mut ponds = super::zone_scene::water(s.world.map(&id));
            // FORM.md's `water`: a zone whose model holds its water gets no sheet and no shore ring from the game.
            let folder = zones.as_ref().and_then(|zones| zones.0.as_ref()).map(|(folder, _)| folder);
            let drawn = s.world.laid.as_deref().map_or_else(|| vec![(id.clone(), Cell::default())], |laid| laid.drawn(&id, Cell::default()));
            let holding: Vec<&String> = drawn.iter().map(|(zone, _)| zone).filter(|zone| folder.is_some_and(|f| firered_native_prototype::world_zone::holds_water(f, zone, s.world.map(&id).layout_showing()))).collect();
            if !holding.is_empty() {
                let zone_of = |x: i32, z: i32| s.world.laid.as_deref().map_or(id.as_str(), |laid| laid.file_at(&id, Cell(x, z)).0);
                ponds.iter_mut().for_each(|(_, cells)| cells.retain(|&(x, z)| !holding.iter().any(|held| held.as_str() == zone_of(x, z))));
                ponds.retain(|(_, cells)| !cells.is_empty());
            }
            let donor = zone_water_donor(&id, &scenery.scenes);
            spawn_pond_sheets(&mut c, &a, &mut meshes, &ponds, donor, "zone");
            // FORM.md's `sea`: the sides that end in water with nothing past them.
            if let Some(folder) = folder {
                let sides: Vec<_> = drawn.iter().flat_map(|(zone, _)| firered_native_prototype::world_zone::sea(folder, zone)).collect();
                if let Some((level, strip)) = super::zone_scene::sea_out(s.world.map(&id), &sides) {
                    // A neighbour's sea is not carried over another drawn zone's ground.
                    let lie: Vec<_> = std::iter::once((m.id.clone(), Cell::default())).chain(m.joined.iter().cloned())
                        .map(|(zone, at)| { let zone = s.world.map(&zone); (at, zone.width() as i32, zone.height() as i32) }).collect();
                    let out = (level, super::zone_scene::outside_zones(strip, offset, &lie));
                    // The sea carried past a zone's side wears that zone's own water, where its model holds it.
                    let own = drawn.iter().map(|(zone, _)| zone).find(|zone| holding.contains(zone) && !firered_native_prototype::world_zone::sea(folder, zone).is_empty());
                    spawn_pond_sheets(&mut c, &a, &mut meshes, &[out], own.map_or(donor, |zone| zone.as_str()), "zone");
                }
            }
            for (level, cells) in &ponds {      // the pale shore line along the bank: the donor's foam look, hidden until it is drawn
                c.spawn((geo(), Mesh3d(meshes.add(pond_foam_mesh(cells, *level))), MeshMaterial3d(a.colors[WATER].clone()), Visibility::Hidden, NotShadowCaster,
                         OuterFoam { map: donor.to_string() }, Transform::from_translation(origin())));
            }
        }
        ORIGIN.with(|v| v.set(Vec3::ZERO));
    }
    // What stands of the made world is kept where it is still drawn; the rest of it goes.
    let mut standing: std::collections::HashMap<String, Vec<Entity>> = Default::default();
    for (e, thing) in &stood {
        standing.entry(thing.0.clone()).or_default().push(e);
    }
    if let (true, Some(zones)) = (zone, &zones) {
        super::zone_scene::spawn(&mut c, &server, zones, m, s.world.laid.as_deref(), &mut standing, s.game.position);
    }
    for e in standing.into_values().flatten() {
        c.entity(e).despawn();
    }
    // RC-14: no sky outside an indoor map, built room or not: black outside it (the map's own indoor mark decides,
    // FireRed's MAP_TYPE_INDOOR). No outdoor sun colour there, nor under the ground (MC-7).
    // The sun's colour is the hour's, written every frame by daynight_scene::shine (white in a room or under the ground: map_light).
    let open = zone && super::zone_scene::open_sky(&mut Default::default(), zones.as_deref(), &s.world, &s.game.map, s.game.position);
    clear.0 = super::letsgo_material::outside_at(m.indoor && !rooms.scenes.contains_key(&m.source) && !open, false, look.sky());
    // SW-14: how long making the world took (the commands it queued, not the frame they are applied in).
    let ms = started.elapsed().as_secs_f32() * 1000.;
    if crossing {
        super::crossing_log::arm(&m.id);
        eprintln!("[S1] crossed into {}: {} map(s) kept, {} made, {ms:.1} ms [parts: scene-queue {t_scene:.1} ({made_scenes} spawned), geometry {t_geo:.1}, border-fill {t_border:.1}]", m.id, drawn.len(), maps.len() - drawn.len().min(maps.len()));
    } else if !inside {
        eprintln!("[S1] full rebuild at {}: {} map(s) made, {ms:.1} ms", m.id, maps.len());
    }
    // RC-10 (BL-3140): the people of every drawn neighbouring map stand at their places (world_fill::people_in_view);
    // they move once the player is in their map. Drawn with no id, so nothing moves them.
    // By the hide flag as it stands with MAP SCENES on; everyone of the exploration fixture with it off.
    let people_from = std::time::Instant::now();
    let flag = |f: u16| session.state.events.flag_get(f);
    let scenes = preferences.actor_scenes && preferences.field_scripts;
    let seen = |map: &str, n: &firered_native_prototype::Npc| field.actor_data.seen_from_outside(map, n, scenes.then_some(&flag as &dyn Fn(u16) -> bool));
    let mut claimed: Vec<Entity> = Vec::new();
    for p in super::world_fill::people_in_view(&s.world, &m.id, &maps, &seen).into_iter().filter(|p| p.map != m.id) {
        let at = Vec3::new(p.at.0 as f32, 0., p.at.1 as f32);
        let o = maps.iter().find(|(id, _)| *id == p.map).map_or(Vec3::ZERO, |(_, o)| *o);
        let lift = scenery.ground(preferences.letsgo_scenery, &p.map, at.x - o.x, at.z - o.z);
        if !firered_native_prototype::people_models::table().is_person(&p.graphics) {
            thing(&mut c, &a, &catalog, &p.graphics, 0, Cell(p.at.0, p.at.1), at + Vec3::Y * lift, 0., None, false, None, Vec2::ZERO, false);
            continue;
        }
        let pkey = (map_tag(&p.map), p.local_id);
        // (this person's model stands already: kept from the walk toward the border, or from before it)
        let standing = kept_people.iter().find(|(k, e)| *k == pkey && !claimed.contains(e)).map(|(_, e)| *e);
        if let Some(entity) = standing {
            claimed.push(entity);
            let y = models::npc_key(&p.graphics).map_or(0.025 + lift, |key| models::ahead_swim_y(&s.world, &scenery, preferences.letsgo_scenery, &p.map, at.x - o.x, at.z - o.z, key, &catalog, 0.025 + lift));
            carry_person(&mut c, &mut roles, entity, 0, Vec3::new(at.x, y, at.z));
            character(&mut c, &a, at, false, 0, Some(entity));
            continue;
        }
        sp.people_made += 1;
        let model = models::npc_key(&p.graphics).filter(|key| catalog.has(key)).map(|key| {
            let entity = timed!(sp.models, { let y = models::ahead_swim_y(&s.world, &scenery, preferences.letsgo_scenery, &p.map, at.x - o.x, at.z - o.z, key, &catalog, 0.025 + lift); models::spawn(&mut c, &catalog, key, models::Role::Npc(0), Vec3::new(at.x, y, at.z)) });
            c.entity(entity).try_insert((Geometry, PersonModel(pkey)));
            entity
        });
        character(&mut c, &a, at, false, 0, model);
    }
    // BL-3184: what a thing rests on is the furniture on its cell: the built room's piece at its measured top, else a table's height.
    let room = rooms.look(m).filter(|_| preferences.letsgo_scenery);
    let plan = m.indoor.then(|| room.as_ref().map(|(_, p)| p.clone()).unwrap_or_else(|| firered_native_prototype::rooms::plan(m)));
    let people = firered_native_prototype::people_models::table();
    // A thing the made zone's own piece stands for is drawn by that piece alone (zone_scene::show_things).
    let stood = zones.as_ref().filter(|_| zone).map(|z| super::zone_scene::stood_for(z, m, s.world.laid.as_deref(), field.line_map(&m.id), s.game.position)).unwrap_or_default();
    for n in &m.npcs {
        if n.invisible || stood.contains(&n.local_id) && !people.is_person(&n.graphics) {
            continue;
        }
        if !people.is_person(&n.graphics) {
            // D-1122: a doll rests on the piece under it, a doll in the wall row on the piece standing against that wall (rooms::doll_rest),
            // and is drawn on that piece's cell.
            let under = plan.as_ref().and_then(|p| {
                if n.is_doll() { firered_native_prototype::rooms::doll_rest(p, n.at) } else { firered_native_prototype::rooms::rest_under(p, n.at).map(|piece| (piece, n.at)) }
            });
            // (a piece one stands on is in `scenery.ground` already, for a thing as for a person: nothing is added for it here)
            let rest = under.filter(|(piece, _)| !piece.stand).map_or(0., |(piece, _)| room.as_ref().and_then(|(look, _)| look.pieces.get(&piece.kind)).map_or(firered_native_prototype::rooms::SURFACE_H, |art| if art.scene.is_none() { firered_native_prototype::rooms::SURFACE_H } else { art.rest.unwrap_or(art.size.y + art.bottom) }));
            // seel-in-armchair: a Pokemon on a seat is drawn to fit it
            let seat = under.filter(|(piece, _)| piece.stand && !n.is_doll() && people.row(&n.graphics).is_some_and(|r| r.kind == firered_native_prototype::people_models::Kind::Pokemon));
            let seat = seat.and_then(|(piece, _)| room.as_ref()?.0.pieces.get(&piece.kind)).map(|art| art.size.x);
            let drawn = under.map_or(n.at, |(_, cell)| cell);
            let mut ground = scenery.ground(preferences.letsgo_scenery, &m.id, drawn.0 as f32, drawn.1 as f32);
            let mut shift = Vec2::new((drawn.0 - n.at.0) as f32, (drawn.1 - n.at.1) as f32);
            // D-1539: on a made zone a thing whose cell holds furniture stands on the model's top there; a layer's `shown` point says
            // where that rule cannot place it.
            let mut rest = rest;
            if zone {
                let laid = s.world.laid.as_deref();
                if let Some([x, y, z]) = laid.and_then(|l| l.shown(&m.id, n.local_id)) {
                    // The point's own height: measured from the ground under the point, which every later frame adds again there.
                    ground = scenery.ground(preferences.letsgo_scenery, &m.id, x - 0.5, z - 0.5);
                    (shift, rest) = (Vec2::new(x - 0.5 - n.at.0 as f32, z - 0.5 - n.at.1 as f32), y - ground);
                } else if !m.terrain_walkable(n.at) {
                    let (made, cell) = laid.map_or((m.id.as_str(), n.at), |l| l.file_at(&m.id, n.at));
                    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path());
                    let top = folder.and_then(|f| firered_native_prototype::world_zone::top(f, made, cell));
                    rest = top.map_or(rest, |t| t - ground);
                }
            }
            thing(&mut c, &a, &catalog, &n.graphics, n.local_id, n.at, cell_position(n.at) + Vec3::new(shift.x, ground, shift.y), rest, room.as_ref().map(|(_, p)| p), n.is_doll(), seat, shift, m.indoor);
            continue;
        }
        let pkey = (cur_tag, n.local_id);
        // Where her layer says she stands off her cell's middle (a keeper behind a counter).
        let [x, z] = s.world.laid.as_deref().map_or([0.; 2], |laid| laid.off(&m.id, n.local_id));
        let stands = cell_position(n.at) + Vec3::new(x, 0., z);
        let spot = stands + Vec3::Y * (0.025 + scenery.ground(preferences.letsgo_scenery, &m.id, n.at.0 as f32, n.at.1 as f32));
        // (a model that stood as a neighbour's person until now, or was made ahead: it is this person now)
        let standing = kept_people.iter().find(|(k, e)| *k == pkey && !claimed.contains(e)).map(|(_, e)| *e);
        if let Some(entity) = standing {
            claimed.push(entity);
            carry_person(&mut c, &mut roles, entity, n.local_id, spot);
            character(&mut c, &a, stands, false, n.local_id, Some(entity));
            continue;
        }
        sp.people_made += 1;
        let model = models::npc_key(&n.graphics).filter(|key| catalog.has(key)).map(|key| {
            let entity = timed!(sp.models, models::spawn(&mut c, &catalog, key, models::Role::Npc(n.local_id), spot));
            c.entity(entity).try_insert((Geometry, PersonModel(pkey)));
            entity
        });
        character(&mut c, &a, stands, false, n.local_id, model);
    }
    // The models carried over that nobody stands for any more (a person who is gone, or hidden by its flag) go.
    for (_, e) in &kept_people {
        if !claimed.contains(e) {
            c.entity(*e).despawn();
        }
    }
    character(&mut c, &a, s.displayed, true, 0, None);
    DEFER.with(|d| d.set(false));
    sp.people = (people_from.elapsed().as_secs_f32() * 1000. - sp.models).max(0.);
    sp.total = started.elapsed().as_secs_f32() * 1000.;
    eprintln!("[SPANS] {}{}: total {:.1} ms = terrain {:.1} + scenery {:.1} (scene-queue {:.1}, border-fill {:.1}) + people {:.1} + models {:.1} (queue time; the scenes they name are made later)", m.id, if crossing { " (crossing)" } else { "" }, sp.total, sp.terrain, sp.scenery, sp.scene_queue, sp.border_fill, sp.people, sp.models);
    super::stutter_smoke::record_spans(sp);
}
/// The stand-in block of a person or a placed Pokemon is drawn when there is no model for it, when its models are off, or when its
/// load FAILED; never while the model is loading (nobody is seen as a block that turns into a person) and not once it is drawn.
pub(super) fn block_shown(models_on: bool, model: Option<models::Load>) -> bool {
    !models_on || matches!(model, None | Some(models::Load::Failed))
}
pub(super) fn animate(
    s: Res<Simulation>,
    p: Res<Preferences>,
    models: Query<&models::Character>,
    mut actors: Query<
        (&PlayerPart, &mut Transform, &mut Visibility, Option<&PlayerEmote>),
        (With<PlayerPart>, Without<SceneCamera>),
    >,
    mut npcs: Query<
        (&NpcPart, &mut Transform, &mut Visibility),
        (With<NpcPart>, Without<PlayerPart>, Without<SceneCamera>),
    >,
    field: Res<field_screen::Field>,
    mut camera: Single<
        (&mut Transform, &mut Projection),
        With<SceneCamera>,
    >,
    time: Res<Time>,
    // The last: what one of Let's Go's own cameras adds to the place's view (`box_adds`), eased.
    mut rig: Local<(Option<Vec3>, f32, String, f32, f32, [f32; 6])>,
    // TS-4: the trainer of the sighting under way, and whether it was out of the picture when it saw the player.
    mut look: Local<(Option<u16>, bool)>,
    shift: Res<WorldShift>,
    scenery: Res<models::Scenery>,
    mut close: ResMut<CameraClose>,
    mut view: ResMut<super::world_shots::ViewOverride>,
    exhibit: Res<super::exhibit::View>,
    (catalog, solid): (Res<models::Catalog>, Option<Res<super::zone_scene::ZoneSolid>>),
) {
    // A script's turn of the camera (world_shots::ViewOverride::cut): taken this frame, with no easing.
    let cut = std::mem::take(&mut view.cut);
    // Riding (R6): the look-at height and the longest boom come from the mount's measured top, by one function (riding::framing);
    // on foot they are the game's own.
    let (frame_height, frame_boom) = firered_native_prototype::riding::framing(
        catalog.carrier(&s.game).map_or(0., |(_, r)| r.top),
    );
    // A flyer ridden is a metre up and in the sky much higher: the camera follows it, and in the sky stands further off and tilts
    // further down (flight.rs, FL-7).
    let (sky_boom, sky_pitch) = firered_native_prototype::flight::camera_extra(&s.game);
    let (frame_height, frame_boom) = (frame_height + firered_native_prototype::flight::lift_m(&s.game), frame_boom + sky_boom);
    // A made zone's camera is Let's Go's, a room's (Some(true)) or the open air's.
    let made = (!s.world.map(&s.game.map).heights.is_empty()).then_some(s.world.map(&s.game.map).indoor);
    // How this place is seen (riding::view_of): its own row where one was measured, else its kind's.
    let row = firered_native_prototype::riding::view_on(&s.game.map, made, s.world.map(&s.game.map).map_type == "MAP_TYPE_UNDERGROUND");
    // A made room has one angle of its own, from what stands in it (`room_pitch`): the player's own turn of the pitch stays on top.
    let room = solid.as_deref().filter(|_| made == Some(true)).and_then(|solid| solid.room);
    let pitch = firered_native_prototype::riding::camera_pitch(p.pitch, row) + sky_pitch + room.zip(row).map_or(0., |(room, row)| room - row.pitch);
    let frame_boom = firered_native_prototype::riding::camera_boom(frame_boom, row);
    if shift.is_changed() {
        // Crossing into a connected map re-bases coordinates; carry the camera across.
        if let Some(t) = rig.0.as_mut() {
            *t += shift.0;
        }
    }
    for (part, mut transform, mut visible) in &mut npcs {
        if !part.emote {
            // A person's model follows the people's setting, a Pokemon placed as an object's the POKEMON models setting (BL-3184).
            let models_on = if part.pokemon { p.pokemon_models } else { p.trainer_models };
            let load = part.model.map(|e| models.get(e).map_or(models::Load::Failed, |m| m.load()));
            *visible = if block_shown(models_on, load) { Visibility::Inherited } else { Visibility::Hidden };
        }
        if part.marker {
            let near = field.actors.displayed(part.id).is_some_and(|(at, _)| (at[0] - s.displayed.x).hypot(at[1] - s.displayed.z) <= MARKER_RANGE);
            *visible = if near && field.actors.actors.iter().any(|a| a.object.local_id == part.id && a.present) { Visibility::Inherited } else { Visibility::Hidden };
        } else if part.emote {
            *visible = if field
                .actors
                .actors
                .iter()
                .any(|a| a.object.local_id == part.id && a.emote > 0 && a.emote_kind == part.kind)
            {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if let Some((at, facing)) = field.actors.displayed_apart(part.id) {
            let mut rotation = Quat::from_rotation_y((facing.0 as f32).atan2(facing.1 as f32));
            // The VS SEEKER's marks face the camera (TS-3), and the "X" bars lean over (their tilt).
            if part.emote && part.kind != firered_native_prototype::actors::EMOTE_EXCLAMATION {
                let to = camera.0.translation - Vec3::new(at[0], 0., at[1]);
                rotation = Quat::from_rotation_y(to.x.atan2(to.z));
            }
            transform.translation = Vec3::new(at[0], 0., at[1]) + rotation * part.offset;
            // A person who faces such a thing stands before it too (the rival at his ball).
            let cell = firered_native_prototype::Cell(at[0].round() as i32, at[1].round() as i32);
            if !part.pokemon && (at[0] - cell.0 as f32).hypot(at[1] - cell.1 as f32) < 0.01 {
                let (x, z) = s.world.laid.as_deref().map_or((0., 0.), |l| l.aside(&s.game.map, cell, facing));
                transform.translation += Vec3::new(x, 0., z);
            }
            // A mark stands on the same ground its person's model does (models.rs Role::Npc adds scenery.ground): on a Let's Go
            // scenery map with raised ground (Route 3) it would otherwise be drawn under the hill.
            if part.emote {
                transform.translation.y += scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]);
            }
            transform.rotation = rotation * Quat::from_rotation_z(part.tilt);
            // A person who wants a rematch waves (vs_seeker.rs wave_pose): the block stand-in lifts with him.
            if !part.emote {
                transform.translation.y += field.actors.wave_pose(part.id, time.elapsed_secs()).lift;
            }
        }
    }
    let yaw = if s.free_active && !s.game.script_locked {
        s.free.yaw
    } else {
        (s.game.facing.0 as f32).atan2(s.game.facing.1 as f32)
    };
    let rotation = Quat::from_rotation_y(yaw);
    // Things drawn off their cells (the lab's three balls): he stands before the one he faces, over his last step onto the cell.
    let (ax, az) = s.world.laid.as_deref().map_or((0., 0.), |l| l.aside(&s.game.map, s.game.position, s.game.facing));
    let there = (1. - (s.displayed.x - s.game.position.0 as f32).hypot(s.displayed.z - s.game.position.1 as f32)).clamp(0., 1.);
    for (part, mut t, mut visibility, emote) in &mut actors {
        t.translation = s.displayed + Vec3::new(ax, 0., az) * there + rotation * part.0;
        t.rotation = rotation * Quat::from_rotation_z(emote.map_or(0., |e| e.1));
        *visibility = if emote.is_some() {
            if field.actors.player_emote > 0 && field.actors.player_emote_kind == emote.map_or(0, |e| e.0) { Visibility::Inherited } else { Visibility::Hidden }
        } else if close.0 || (p.red_model && models::player_ready(&models)) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    // A close look at a thing (exhibit.rs): the camera frames it while FireRed's script shows its picture, and is the world's own
    // again the frame after (nothing is kept).
    if let Some(look) = exhibit.closeup.or(exhibit.framed) {
        *camera.0 = Transform::from_translation(look.eye).looking_at(look.target, Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: super::exhibit::FOV, near: 0.05, ..default() });
        return;
    }
    // S10: while the S.S. ANNE leaves, the eye stands on the gangway north of the player and looks south over him at the hull.
    if let Some(ship) = super::ss_anne_screen::camera_ship(&scenery, &field, &s.game.map) {
        let (eye, target) = firered_native_prototype::ss_anne_scene::departure_framing((s.displayed.x, s.displayed.z), ship);
        *camera.0 = Transform::from_xyz(eye.0, eye.1, eye.2).looking_at(Vec3::new(target.0, target.1, target.2), Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: super::exhibit::FOV, near: 0.05, ..default() });
        return;
    }
    let m = s.world.map(&s.game.map);
    if p.third_person {
        // Third-person rig: the look-at point trails the player slightly, the boom
        // snaps in against scenery and eases back out, like a normal 3D action game.
        let dt = time.delta_secs().min(0.1);
        // TS-4 (TRAINERS-who-see-you.md T-c): a trainer that sees the player from outside the picture is shown first:
        // the camera turns to it while its "!" shows, and comes back to the player as it walks in. The look is decided
        // once, as the sighting starts; a trainer already in the picture changes nothing.
        let focus = field.sighting_focus();
        match focus {
            // Before the camera has drawn a frame (a game that starts in a trainer's sight) there is no picture to be out of: not
            // decided yet. The first frame frames the player, and the look is taken from the next.
            Some((id, _)) if look.0 != Some(id) && rig.0.is_some() => {
                let out = field.actors.displayed(id).is_some_and(|(at, _)| !in_picture(&camera.0, head_of(&scenery, p.letsgo_scenery, &s.game.map, at)));
                *look = (Some(id), out);
            }
            // The talk after the walk-up (the trainer's script runs) is part of the same picture: the trainer stays the one framed until it ends.
            None if look.0.is_some() && field.active() => {}
            None => *look = (None, false),
            _ => {}
        }
        // The pair: the trainer walking up to RED or talking to him, near him. When the two stand along the camera's line of sight the one nearer hides the other (a trainer who
        // comes straight at him from ahead is behind RED), so the camera is turned about them (Let's Go turns the camera to the pair) and aims between them.
        let pair = look.0.filter(|_| focus.is_some() || field.active()).and_then(|id| field.actors.displayed(id)).filter(|(at, _)| {
            let d = (at[0] - s.displayed.x).hypot(at[1] - s.displayed.z);
            d > 0.2 && d <= PAIR_RANGE
        });
        let turn = pair.map_or(0., |(at, _)| pair_turn(p.angle, [s.displayed.x, s.displayed.z], at));
        rig.4 += (turn - rig.4) * (1. - (-4. * time.delta_secs().min(0.1)).exp());
        // Let's Go's own camera of the spot he stands on, where the place has one: our figures give way to it, eased over the step.
        let boxed = made.and_then(|_| firered_native_prototype::riding::camera_in(&s.world.map(&s.game.map).cameras, s.game.position));
        let wanted = boxed.zip(row).map_or([0.; 6], |(c, row)| box_adds(c, row, pitch - firered_native_prototype::riding::camera_pitch(p.pitch, Some(row)) - sky_pitch));
        // (walking over a join is no cut: the camera eases from one box to the next)
        let snap = cut || rig.0.is_none() || rig.2 != s.game.map && !(shift.is_changed() && shift.0 != Vec3::ZERO);
        let part = if snap { 1. } else { 1. - (-8. * time.delta_secs().min(0.1)).exp() };
        for (held, wanted) in rig.5.iter_mut().zip(wanted) {
            *held += (wanted - *held) * part;
        }
        let [add_pitch, add_boom, add_fov, add_up, add_south, add_angle] = rig.5;
        let (pitch, frame_boom) = (pitch + add_pitch, frame_boom + add_boom);
        let fov = firered_native_prototype::riding::camera_fov(row) + add_fov;
        let angle = p.angle + rig.4 + add_angle;
        let trainer = match (focus, *look) {
            (Some((id, false)), (_, true)) => field.actors.displayed(id).map(|(at, _)| head_of(&scenery, p.letsgo_scenery, &s.game.map, at)),
            _ => None,
        };
        // A script's camera object (Bill's scene, SpawnCameraObject) is what the camera looks at while it stands.
        let scripted = field.actors.camera_at().map(|at| head_of(&scenery, p.letsgo_scenery, &s.game.map, at));
        let red = s.displayed + Vec3::Y * (frame_height + add_up) + Vec3::Z * add_south;
        // A sighting shows the trainer WITH RED: the camera aims between them (a point on the drawn ground's own height, never on
        // FireRed's flat one); a script's camera object is looked at alone.
        let paired = pair.map(|(at, _)| head_of(&scenery, p.letsgo_scenery, &s.game.map, at));
        let goal = scripted.unwrap_or_else(|| trainer.or(paired).map_or(red, |t| sighting_goal(red, t)));
        // While it shows a trainer, the camera turns (eased) and never cuts.
        let reset = cut || (!look.1 && rig.0.is_none_or(|t| t.distance(goal) > 3.));
        let rate = if look.1 { 4. } else { 14. };
        let target = rig.0.filter(|_| !reset).map_or(goal, |t| t.lerp(goal, 1. - (-rate * dt).exp()));
        rig.0 = Some(target);
        // D-1146: arriving at a warp's cell in or touching a building's box, the building he has come out of is no wall for the boom; any other
        // arrival (or the next warp) ends it.
        if rig.2 != s.game.map {
            if let Ok(mut came) = scenery.came_out.lock() {
                *came = came_out_of(&s.world, &scenery, &s.game.map, s.game.position);
            }
        }
        rig.2 = s.game.map.clone();
        // Keep the camera out of solid scenery and RED whole in the frame (clear_view): the boom shortened, the camera lifted.
        // Without a Let's Go import nothing takes the fade, whatever the setting says.
        let letsgo = p.letsgo_scenery && !scenery.scenes.is_empty();
        // D-1561: in a made zone's open air the camera keeps its distance whatever stands behind RED; on any made zone it rises out of what
        // it would stand inside.
        let open_air = made == Some(false);
        // (a room with its one angle is looked at from that angle from every cell, at the same distance: nothing lifts or nears it)
        let (lifted, distance) = if open_air || room.is_some() || boxed.is_some() { (pitch, frame_boom) } else { eased_view(&s.world, &s.game.map, &scenery, letsgo, target, angle, pitch, frame_boom) };
        let lifted = solid.as_deref().filter(|_| made.is_some() && (room.is_none() || boxed.is_some())).map_or(lifted, |solid| out_of_solid(&solid.tops, target, angle, lifted, distance));
        let lift = lifted - pitch;
        rig.3 = if reset { lift } else { rig.3 + (lift - rig.3) * (1. - (-(if lift > rig.3 { 6. } else { 3.5 }) * dt).exp()) };
        let direction = boom_direction(angle, pitch + rig.3);
        // D-1146: it ends when the boom at his pitch no longer meets that building.
        let came = scenery.came_out.lock().ok().and_then(|g| g.clone());
        if came.as_ref().is_some_and(|b| !boom_meets(&s.world, &s.game.map, &scenery, target, direction, frame_boom, b)) {
            if let Ok(mut g) = scenery.came_out.lock() {
                *g = None;
            }
        }
        // While it is still being lifted the boom is what that way gives.
        let distance = boom_kept(open_air, room.is_some() || boxed.is_some(), distance, || clear_boom_up_to(&s.world, &s.game.map, &scenery, letsgo, target, direction, frame_boom));
        // A picture's own boom (world_shots, test runs only): as asked, whatever stands in the way.
        let (distance, reset) = match view.boom { Some(b) => (b, true), None => (distance, reset) };
        let boom = if reset || distance < rig.1 { distance } else { rig.1 + (distance - rig.1) * (1. - (-3.5 * dt).exp()) };
        rig.1 = boom;
        // Ride over Let's Go terrain instead of collapsing into the player on slopes; RED is never hidden by the camera.
        let eye = eye_of(target, direction, boom, |x, z| scenery.ground(p.letsgo_scenery, &s.game.map, x, z));
        if close.0 {
            close.0 = false;
        }
        // The lift's ride shakes the picture a pixel up and down (Task_ElevatorShake's SetCameraPanning).
        let shake = Vec3::Y * field.lift_shake();
        *camera.0 = Transform::from_translation(eye + shake).looking_at(target + shake, Vec3::Y);
        let (pan_x, pan_y) = field.legend_pan();
        let right = camera.0.right();
        camera.0.translation += right * pan_x - Vec3::Y * pan_y;
        *camera.1 = Projection::Perspective(PerspectiveProjection {
            fov,
            near: 0.05,
            ..default()
        });
        // What this frame drew with, for a tour still's camera record (world_shots): the real transform, the boom used and the one asked for.
        view.seen = Some(super::world_shots::SeenCamera::of(
            &camera.0,
            target + shake,
            fov,
            (boom, view.boom.unwrap_or(frame_boom)),
            (pitch + rig.3, pitch),
        ));
        return;
    }
    if close.0 {
        close.0 = false;
    }
    if !matches!(&*camera.1, Projection::Orthographic(_)) {
        *camera.1 = Projection::Orthographic(OrthographicProjection::default_3d());
    }
    let target = if let Some((framed, _)) = view.frame {
        framed
    } else if m.indoor {
        Vec3::new(
            (m.width() as f32 - 1.) / 2.,
            0.4,
            (m.height() as f32 - 1.) / 2.,
        )
    } else {
        s.displayed + Vec3::Y * 0.4
    };
    let offset = Vec3::new(p.angle.sin() * 22., 24., p.angle.cos() * 22.);
    let shake = Vec3::Y * field.lift_shake();
    *camera.0 = Transform::from_translation(target + offset + shake).looking_at(target + shake, Vec3::Y);
    let (pan_x, pan_y) = field.legend_pan();
    let right = camera.0.right();
    camera.0.translation += right * pan_x - Vec3::Y * pan_y;
    if let Projection::Orthographic(o) = &mut *camera.1 {
        o.scaling_mode = ScalingMode::FixedVertical {
            viewport_height: if let Some((_, high)) = view.frame {
                high
            } else if m.indoor {
                m.height() as f32 + 4.
            } else {
                19.
            },
        };
    }
}

/// The texture names (`<map>_ground`) of the maps whose ground picture the install holds, in map order.
pub(super) fn ground_pictures_held<'a>(maps: impl Iterator<Item = &'a str>, installed: &dyn Fn(&str) -> bool) -> Vec<String> {
    maps.filter(|id| installed(id)).map(|id| format!("{id}_ground")).collect()
}

#[path = "one_sea.rs"]
mod one_sea;

#[cfg(test)]
mod fill_sea_look_tests {
    use super::*;

    fn world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    /// Review of #1699: the importer's `sea` key is the only thing that says which water is the sea. A pond of the town RED stands in takes nothing from the
    /// routes beside it, a town's own sea and the dock's are under the sheet, and the sheet lies on no cell the key does not name.
    #[test]
    fn the_one_sheet_lies_on_the_cells_the_importer_names_and_on_no_other_water() {
        let world = world();
        let mut preferences = Preferences::load(std::env::temp_dir().join("fr3d-one-sheet-test-none.ini"));
        preferences.letsgo_scenery = true;
        for here in ["fuchsia", "route15", "route17", "pallet", "ssanne_exterior"] {
            let around = if world.map(here).indoor { vec![(here.to_string(), Vec3::ZERO)] } else { in_view(&world, here).1 };
            let mut scenery = models::Scenery::default();
            let mut keyed = 0;
            for (id, _) in &around {
                let m = world.map(id);
                let water: Vec<(i32, i32)> = (0..m.height() as i32).flat_map(|z| (0..m.width() as i32).map(move |x| (x, z)))
                    .filter(|&(x, z)| m.tiles[z as usize].as_bytes()[x as usize] == b'W').collect();
                if water.is_empty() {
                    continue;
                }
                let open = super::world_fill::border_is_water(&world, m) || m.indoor;
                let mut h = models::Heights::new(1, m.width(), m.height(), vec![0.; m.width() * m.height()]);
                if open || id == "pallet" {
                    h.water_top = water.iter().map(|&c| (c, -0.5)).collect();
                    h.sea = Some(models::SeaKey { level: -0.5, open, cells: water.iter().copied().collect() });
                    keyed += 1;
                } else {
                    h.water_top = water.iter().map(|&c| (c, 0.47)).collect();      // a pond above the sea
                }
                scenery.heights.insert(id.clone(), h);
            }
            assert!(keyed > 0, "{here}: the view has a sea");
            let (_, (sheet, _)) = view_sea(&world, &around, &scenery, &preferences).unwrap_or_else(|| panic!("{here}: no sea sheet"));
            let pos = sheet.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            assert!(pos.iter().all(|p| (p[1] + 0.5).abs() < 1e-4), "{here}: the sheet lies at the sea's level");
            let covered = |x: f32, z: f32| pos.chunks(4).any(|q| x > q[0][0] && x < q[2][0] && z > q[0][2] && z < q[2][2]);
            for (id, o) in &around {
                let m = world.map(id);
                for z in 0..m.height() as i32 {
                    for x in 0..m.width() as i32 {
                        let named = scenery.heights.get(id).and_then(|h| h.sea.as_ref()).is_some_and(|k| k.cells.contains(&(x, z)));
                        assert_eq!(covered(o.x + x as f32 + 0.1, o.z + z as f32 + 0.2), named, "{here}: {id} ({x}, {z})");
                    }
                }
            }
            // files of an earlier import name no sea: their own water is drawn and no sheet lies over it
            scenery.heights.values_mut().for_each(|h| h.sea = None);
            assert!(view_sea(&world, &around, &scenery, &preferences).is_none(), "{here}: a sheet without the key");
        }
    }

    /// The picture runs on from the made sheet: u = x / 6, v = -z / 6 in the map's own frame (every made `<map>_water.glb` has that rate).
    #[test]
    fn the_sea_sheet_runs_its_picture_at_the_made_sheets_rate() {
        assert_eq!(sea_uv(0., 0.), [0., 0.]);
        assert_eq!(sea_uv(6., -6.), [1., 1.]);
        assert_eq!(sea_uv(12., 3.), [2., -0.5]);
    }

    /// Height at the join: the sheet stays at its level; the bed lies SEA_BED_UNDER below it, in the picture's own coordinates; the colour is the sheet's.
    #[test]
    fn the_sea_keeps_the_sheets_height_and_a_bed_lies_under_it() {
        let pos = vec![[0., -0.5, 0.], [1., -0.5, 0.], [1., -0.5, 1.], [0., -0.5, 1.]];
        let local = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let (sea, bed) = made_water_meshes(pos, &local, vec![0, 1, 2, 0, 2, 3]);
        let ys = |m: &Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[1]).collect::<Vec<_>>();
        assert!(ys(&sea).iter().all(|y| *y == -0.5));
        assert!(ys(&bed).iter().all(|y| (*y - (-0.5 - SEA_BED_UNDER)).abs() < 1e-6));
        assert!(sea.attribute(Mesh::ATTRIBUTE_COLOR).is_some(), "the sheet has its vertex colour");
        assert!(bed.attribute(Mesh::ATTRIBUTE_COLOR).is_none());
    }





}

#[cfg(test)]
mod tests {


    /// berry-pond-flat-2: a pond's sheet is made as the made maps' water is: the sea's picture scale (`sea_uv`), and the made water of a map with one; the ten maps with a
    /// pond and no made water of their own wear a donor's.
    /// N1: a sheet wall is taken once over the room's side: a north wall of 20 cells runs its picture from 0 to 1, a tile repeats by its cells.
    /// ssanne-stair-block: every face of the step block shows the strip it is given, whole.
    #[test]
    fn a_step_block_wears_one_strip_of_its_picture() {
        let mut q = super::Quads { rows: 1., ..Default::default() };
        q.block(firered_native_prototype::rooms::Rect { lo: [3.5, 1.5], hi: [5.5, 2.5] }, 0.18, 2.);
        q.wear([[0.0, 0.01], [0.7, 0.11]]);
        for face in q.uv.chunks(4) {
            assert!(face.iter().any(|u| *u == [0.0, 0.01]) && face.iter().all(|u| (0.0..=0.7001).contains(&u[0]) && (0.0099..=0.1101).contains(&u[1])), "{face:?}");
        }
    }

    #[test]
    fn a_sheet_wall_is_taken_once_along_a_side() {
        let north = firered_native_prototype::rooms::Rect { lo: [-0.5, -0.5], hi: [19.5, -0.3] };
        let widest = |sheet| {
            let mut q = Quads { sheet, ..Default::default() };
            q.block(north, 2.8, 4.);
            q.uv[..4].iter().map(|u| u[0]).fold(0.0_f32, f32::max)
        };
        assert!((widest(Some([-0.5, -0.5, 20., 10.])) - 1.).abs() < 1e-6, "once");
        assert!(widest(None) > 4., "a tile repeats");
    }

    /// BUG-45abca52: a room that names a picture for each side: every outer wall shows that side's picture on its face to the room, and a
    /// partition with floor behind it keeps the room's.
    #[test]
    fn each_side_of_a_room_wears_its_own_wall() {
        use firered_native_prototype::rooms::{outer_sides, Rect};
        let floor: Vec<firered_native_prototype::Cell> = (0..3).flat_map(|x| (0..3).map(move |y| firered_native_prototype::Cell(x, y))).filter(|c| *c != firered_native_prototype::Cell(1, 1)).collect();
        let at = |x0: f32, z0: f32, x1: f32, z1: f32| Rect { lo: [x0, z0], hi: [x1, z1] };
        let walls = [at(-0.5, -1.5, 2.5, -0.5), at(2.5, -0.5, 3.5, 2.5), at(-0.5, 2.5, 2.5, 3.5), at(-1.5, -0.5, -0.5, 2.5)];
        for (side, normal) in [Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z, Vec3::X].into_iter().enumerate() {
            let mut room = Quads::default();
            let mut sides: [Option<(Quads, f32)>; 4] = std::array::from_fn(|_| Some((Quads::default(), 2.)));
            room.block_by_sides(walls[side], 2.8, 4., outer_sides(walls[side], &floor), &mut sides);
            for (k, other) in sides.iter().enumerate() {
                let n = other.as_ref().unwrap().0.nrm.len();
                assert_eq!(n, if k == side { 4 } else { 0 }, "side {side} into {k}");
            }
            assert!(sides[side].as_ref().unwrap().0.nrm.iter().all(|n| *n == normal.to_array()));
            assert_eq!(room.nrm.len(), 16, "three sides and the top stay the room's");
        }
        assert_eq!(outer_sides(at(0.5, 0.5, 1.5, 1.5), &floor), [false; 4], "a partition");
    }

    #[test]
    fn a_door_on_a_wall_is_never_lifted() {
        assert!(["back doorway", "cabin door", "elevator door", "doorway"].iter().all(|k| reaches_the_floor(k)));
        assert!(!reaches_the_floor("window") && !reaches_the_floor("picture"));
    }

    #[test]
    fn a_pond_sheet_has_the_made_waters_picture_scale_and_look() {
        let (pos, local, idx) = pond_sheet_points(-0.12, &[(18, 13), (19, 13)]);
        assert_eq!((pos.len(), idx.len()), (8, 12));
        let (sea, bed) = made_water_meshes(pos, &local, idx);
        let uv: Vec<[f32; 2]> = match sea.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(v)) => v.clone(),
            other => panic!("the sheet's picture coordinates: {other:?}"),
        };
        for (u, p) in uv.iter().zip(&local) {
            assert_eq!(*u, sea_uv(p[0], p[1]), "the sheet's picture scale is the sea's");
        }
        assert!(bed.attribute(Mesh::ATTRIBUTE_POSITION).is_some(), "a bed under the sheet");
        for (map, donor) in [
            ("berry_forest", "route22"), ("safari_zone_center", "route22"), ("safari_zone_east", "route22"), ("safari_zone_north", "route22"), ("safari_zone_west", "route22"),
            ("seafoam_islands_b4f", "seafoam_islands_b3f"), ("cerulean_cave_b1f", "cerulean_cave_1f"), ("icefall_cave_entrance", "seafoam_islands_b3f"),
            ("icefall_cave_back", "seafoam_islands_b3f"), ("navel_rock_base", "seafoam_islands_b3f"), ("kindle_road_ember_spa", "seafoam_islands_b3f"),      // ember-spa-water: its four hot springs are ponds with no made water of their own, a flat plain sheet in the 1.3.1 tour
            ("route19", "route20"),      // sea-past-the-edge: Route 19 has a sea past its edge and no made water sheet of its own (the 1.3.0 install: route19_bed.glb only)
            ("ssanne_exterior", "vermilion"),      // one-sea: the dock is under the game's sheet and writes no made water of its own
        ] {
            assert_eq!(pond_water_donor(map), donor, "{map}");
        }
        assert_eq!(pond_water_donor("route17"), "route17", "a map with made water of its own wears it");
        assert!(include_str!("presentation.rs").contains("pond_water_donor(donor).to_string(), made_water_meshes(pos"), "the sea wears the same donor as a pond of its map");
    }

    /// berry-pond-flat-2: a pond wears its donor's made water, and the donor's files are scenes of a map that is not in view (Berry Forest is nowhere near Route 22):
    /// they are asked for by the pond's map, only the water sheet, bed and foam file of the donor, none twice; a donor with no such files (a missing install) asks for nothing.
    #[test]
    fn a_pond_asks_for_its_donors_water_files_and_a_missing_one_asks_for_none() {
        let scenes: HashMap<String, Vec<String>> = HashMap::from([
            ("route22".to_string(), vec!["letsgo/route22_0.glb".to_string(), "letsgo/route22_water.glb".to_string(), "letsgo/route22_bed.glb".to_string(), "letsgo/route22_foam.glb".to_string()]),
            ("route17".to_string(), vec!["letsgo/route17_water.glb".to_string()]),
        ]);
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // The foam file is held too since a pond without made ground has a foam ring that wears the donor's foam material: without the file the ring never gets its look.
        let want = ["letsgo/route22_bed.glb".to_string(), "letsgo/route22_foam.glb".to_string(), "letsgo/route22_water.glb".to_string()];
        assert_eq!(donor_water_files(&ids(&["berry_forest"]), &scenes, &|_| false), want);
        assert_eq!(donor_water_files(&ids(&["safari_zone_east", "berry_forest", "safari_zone_west"]), &scenes, &|_| false), want, "none twice");
        assert!(donor_water_files(&ids(&["route17", "route22"]), &scenes, &|_| false).is_empty(), "a map with made water of its own asks for none");
        assert!(donor_water_files(&ids(&["seafoam_islands_b4f"]), &scenes, &|_| false).is_empty(), "a donor whose files the install lacks: the pond keeps the plain colour");
        assert!(donor_water_files(&ids(&["berry_forest"]), &HashMap::new(), &|_| false).is_empty());
        let no_foam = HashMap::from([("route22".to_string(), ids(&["letsgo/route22_water.glb", "letsgo/route22_bed.glb"]))]);
        assert_eq!(donor_water_files(&ids(&["berry_forest"]), &no_foam, &|_| false), ids(&["letsgo/route22_bed.glb", "letsgo/route22_water.glb"]), "a donor with no foam file asks for none");
    }

    /// 2.0.0 BUG-14d435ba: a zone's scene spawns none of its map's old files, so a pond of it must hold its OWN made water too, or it keeps the plain tint for good.
    #[test]
    fn a_zone_s_pond_holds_its_own_made_water_since_its_scene_spawns_none() {
        let own = |f: &str| format!("letsgo/pallet_{f}.glb");
        let scenes = HashMap::from([("pallet".to_string(), vec![own("0"), own("water"), own("bed"), own("foam")])]);
        let ids = ["pallet".to_string()];
        assert_eq!(donor_water_files(&ids, &scenes, &|m| m == "pallet"), [own("bed"), own("foam"), own("water")]);
        assert!(donor_water_files(&ids, &scenes, &|_| false).is_empty(), "a map drawn by its own scenery asks for none of its own");
        // Water the old import made no sheet for (Four Island): the sea of Route 20, or the zone's pond keeps the plain tint.
        let sea = HashMap::from([("route20".to_string(), vec!["letsgo/route20_water.glb".to_string(), "letsgo/route20_bed.glb".to_string()])]);
        let island = ["four_island".to_string()];
        assert_eq!(donor_water_files(&island, &sea, &|_| true), ["letsgo/route20_bed.glb", "letsgo/route20_water.glb"]);
        assert!(donor_water_files(&island, &sea, &|_| false).is_empty());
    }

    /// berry-pond-flat-2: Berry Forest (no made ground, so no pond of its own) draws its water as sheets, one a body, not a block a cell; a map with ground or a room draws none here.
    #[test]
    fn a_map_without_made_ground_draws_its_water_as_sheets() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let berry = world.map("berry_forest");
        let bodies = own_water_bodies(berry, false);
        let wet = berry.tiles.iter().map(|r| r.bytes().filter(|b| *b == b'W').count()).sum::<usize>();
        assert!(wet > 0 && !bodies.is_empty(), "Berry Forest has water: {wet} cells");
        assert_eq!(bodies.iter().map(|(_, cells)| cells.len()).sum::<usize>(), wet, "every water cell is in a body");
        let all: std::collections::HashSet<(i32, i32)> = bodies.iter().flat_map(|(_, cells)| cells.iter().copied()).collect();
        for (_, cells) in &bodies {
            for &(x, z) in cells {
                for (dx, dz) in [(1, 0), (0, 1)] {
                    let n = (x + dx, z + dz);
                    assert!(!all.contains(&n) || cells.contains(&n), "a body takes every water cell beside it: {:?} and {:?}", (x, z), n);
                }
            }
        }
        assert!(own_water_bodies(berry, true).is_empty(), "a map the importer made ground for has its water from the height file");
        assert!(own_water_bodies(world.map("cerulean_gym"), false).is_empty(), "a room has none");
    }

    /// store-counters (1F): a straight bar stretched along a run lies lengthwise whichever way the room faces, for a bar that is near a square too (0.8 by 0.8):
    /// south or north for a run along x, east or west for a run along z. A whole piece keeps its fit by cost.
    #[test]
    fn a_bar_is_turned_along_its_run() {
        use firered_native_prototype::rooms::Side;
        let fit = Vec3::new(0.8, 0.67, 0.8);
        for toward_sign in [1., -1.] {
            for (st, expect_axis_x) in [((6.92, 0.92), true), ((0.92, 2.92), false), ((4.92, 0.92), true)] {
                for bar in [true] {
                    let side = fill_run_side(st.0, st.1, fit, bar, &|s: Side| { let t = s.step(); toward_sign * (t.0 + t.1) as f32 });
                    assert_eq!(matches!(side, Side::South | Side::North), expect_axis_x, "run {st:?} toward {toward_sign}: {side:?}");
                }
            }
        }
        // a whole counter piece (no bar) is fitted by cost: a 5.6 by 3.6 piece on a run 0.92 by 2.92 lies along z too, as before
        let side = fill_run_side(0.92, 2.92, Vec3::new(5.6, 0.67, 3.6), false, &|_| 0.);
        assert!(matches!(side, Side::South | Side::North | Side::East | Side::West));
    }




    /// A land border (a map whose border blocks are trees or grass) is never sea: its ground past the edge stays grass.
    #[test]
    fn a_land_border_is_not_a_sea_border() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for id in ["pallet", "route1", "viridian", "pewter"] {
            let m = world.map(id);
            assert!(!crate::world_fill::border_is_water(&world, m), "{id}: border {:?} is land", m.border);
        }
    }
    /// BUG-5d7e1a40: what a border-fill cell is made of. A harbour keeps its skip on the side the import draws the sea (Vermilion's south) and
    /// takes the sea on the side it does not (its west); a cell whose border is land stays grass; a sea cell of a map with no sea level known
    /// (the Let's Go scenery off) stays grass, as before.
    #[test]
    fn a_fill_cell_is_skipped_where_the_import_draws_the_sea_sea_where_the_border_is_water_else_grass() {
        let cell = |local: (i32, i32), sea: bool| super::world_fill::FillCell { at: (0, 0), owner: 0, local, tree: None, sea };
        let (w, h) = (48, 40);
        let harbour = vec!["down".to_string()];
        assert_eq!(fill_kind(&cell((10, 45), true), &harbour, (w, h), Some(-0.5)), FillKind::Skip, "south of the harbour: the import's sea");
        assert_eq!(fill_kind(&cell((-3, 10), true), &harbour, (w, h), Some(-0.5)), FillKind::Sea(-0.5), "west of it: the border is water");
        assert_eq!(fill_kind(&cell((-3, 10), false), &harbour, (w, h), Some(-0.5)), FillKind::Grass, "a land border stays grass");
        assert_eq!(fill_kind(&cell((-3, 10), true), &harbour, (w, h), None), FillKind::Grass, "no sea level known: grass as before");
        assert_eq!(fill_kind(&cell((-3, 10), false), &[], (w, h), None), FillKind::Grass);
    }

    /// BUG-5d7e1a40, the guard: a Sevii sea map (border 630, every open edge a sea edge as the import writes them) keeps today's fill exactly past
    /// those edges: every cell there is skipped, none grass and none sea.
    #[test]
    fn a_sevii_sea_map_keeps_its_fill_exactly() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // The import's sea edges of a map made by rule: every side that meets no map.
        let open = |m: &firered_native_prototype::Map| -> Vec<String> {
            ["up", "down", "left", "right"].iter().filter(|d| !m.connections.iter().any(|c| c.direction == **d)).map(|d| d.to_string()).collect()
        };
        let (mut checked, mut cells_checked) = (0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor && m.border == vec![630; 4]) {
            let (maps, around) = in_view(&world, &m.id);
            let drawn: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
            for c in super::world_fill::border_cells(&world, &drawn, &around, &|_| false, 3).iter().filter(|c| around[c.owner].0 == m.id) {
                let (w, h) = (m.width() as i32, m.height() as i32);
                let (lx, lz) = c.local;
                let on_open_side = (lz < 0 && open(m).contains(&"up".to_string())) || (lz >= h && open(m).contains(&"down".to_string()))
                    || (lx < 0 && open(m).contains(&"left".to_string())) || (lx >= w && open(m).contains(&"right".to_string()));
                // Past a side the import draws the sea: nothing, as before. Past a side that meets a map (a gap beside a narrower neighbour) the
                // border is water too, so the cell is sea at the map's level, no longer grass.
                let want = if on_open_side { FillKind::Skip } else { FillKind::Sea(-0.5) };
                assert_eq!(fill_kind(c, &open(m), (w, h), Some(-0.5)), want, "{}: fill cell {:?}", m.id, c.local);
                cells_checked += 1;
            }
            checked += 1;
        }
        assert!(checked >= 5 && cells_checked > 100, "{checked} Sevii sea maps, {cells_checked} cells checked");
    }

    /// The plain-water log line names the map, the count and the path, and is not written when the path laid none.
    #[test]
    fn the_water_under_a_models_gap_wears_the_maps_water_and_not_the_flat_colour() {
        // Vermilion's gangway (26, 35..39): one bare water sample of two gets a quad at its place, just under the sea; a sample the ground covers gets none.
        let (pos, local, idx) = bare_water(&[true, true, false], &[false, true, false], 3, 0.5, 1.0);
        assert_eq!((pos.len(), local.len(), idx.len()), (4, 4, 6));
        assert!(pos.iter().all(|p| (p[1] - 0.97).abs() < 1e-6), "{pos:?}");
        assert_eq!((local[0], local[2]), ([-0.5, -0.5], [0., 0.]));
        let src = include_str!("presentation.rs").replace("\r\n", "\n");
        let body = src.split("\nfn spawn_hole_ground(").nth(1).and_then(|s| s.split("\n}\n").next()).expect("spawn_hole_ground");
        assert!(body.contains("spawn_made_water(") && !body.contains("a.colors[WATER]"), "{body}");
    }

    #[test]
    fn plain_water_is_logged_by_path_and_only_when_laid() {
        assert_eq!(plain_water_line("cerulean_gym", 2, "spawn_ponds").as_deref(), Some("plain water quads: cerulean_gym: 2 cells via spawn_ponds"));
        assert_eq!(plain_water_line("cerulean_gym", 0, "bare water fill"), None);
    }

    /// hotel-wall-top (BUG-5d0f9475): the lid of a full-height wall carries nothing of the wall's picture (its pale stripe lay on the lid as thin orange lines): one
    /// texel, one plain colour. A low block's top keeps its picture.
    #[test]
    fn a_full_walls_lid_is_one_plain_colour() {
        let rect = firered_native_prototype::rooms::Rect { lo: [2., 0.], hi: [2.2, 5.] };
        for (h, plain) in [(firered_native_prototype::rooms::WALL_HIGH, true), (0.6, false)] {
            let mut q = super::Quads { rows: 2.485, ..Default::default() };
            q.block(rect, h, 1.235);
            let top: Vec<[f32; 2]> = q.pos.iter().zip(&q.nrm).zip(&q.uv).filter(|((_, n), _)| n[1] > 0.5).map(|(_, uv)| *uv).collect();
            assert_eq!(top.len(), 4);
            assert_eq!(top.iter().all(|uv| *uv == top[0]), plain, "{h}: {top:?}");
        }
    }

    /// The gatehouse counters: a counter the game leaves out (RC-19) is drawn over its cells with its own straight bar
    /// (`RoomLook::left_out_bars`), not with blocks of the wall's picture; a kind with neither a piece nor a bar is blocks.
    #[test]
    fn a_left_out_counter_s_cells_are_drawn_with_its_bar() {
        use bevy::prelude::*;
        use std::collections::HashMap;
        let bar = (Handle::<Scene>::default(), Vec3::new(0.8, 0.65, 0.571));
        let look = super::models::RoomLook {
            floor: (Handle::default(), 1.),
            wall: (Handle::default(), 1.),
            wall_rows: 1.,
            wall_once: false,
            wall_sides: Default::default(),
            trim: Vec::new(),
            shell: Default::default(),
            shell_floor: None,
            shell_sides: Vec::new(),
            extras: Vec::new(),
            shut_door: None,
            pieces: HashMap::new(),
            panels: HashMap::new(),
            water: None,
            fill: Vec::new(),
            step_skins: HashMap::new(),
            left_out_bars: HashMap::from([("counter".to_string(), bar.clone())]),
        };
        let (whole, run) = super::fill_art(&look, "counter").expect("the left-out counter is drawn with its bar");
        assert!(whole.is_none(), "not its whole piece: the game leaves that out");
        assert_eq!(run.map(|(_, size)| size), Some(bar.1));
        assert!(super::fill_art(&look, "desk").is_none(), "no piece and no bar: blocks");
    }

    #[test]
    fn the_first_step_is_one_block_in_the_stairs_material() {
        use std::collections::HashMap;
        let skins = HashMap::from([("stairs up".to_string(), "tread")]);
        let got = super::step_blocks(&[(Cell(9, 2), "stairs up"), (Cell(10, 2), "stairs up"), (Cell(3, 5), "stairs")], &skins);
        assert_eq!(got.len(), 1, "a step of a kind with no stairs piece gets no block");
        assert_eq!(got[0].0, "tread", "the stairs piece's own material, not the wall's picture");
        assert_eq!(got[0].1.len(), 1, "one block to a run");
        assert!((got[0].1[0].size()[0] - 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_stairwell_is_drawn_from_inside_only() {
        use bevy::prelude::*;
        let faces = super::shaft_faces([1., 2.], [3., 4.], -1.3);
        let middle = Vec3::new(2., -0.65, 3.);
        for (corners, normal) in faces {
            let centre = corners.iter().sum::<Vec3>() / 4.;
            assert!((middle - centre).dot(normal) > 0., "a face at {centre} looks out of the shaft");
            assert!(corners.iter().all(|c| c.y <= 0.), "nothing of it stands over the floor");
        }
    }

    /// Route 11's gate 2F: the flight goes 2.4 down; a shaft 1.3 deep and dark hid it and was a plain navy pit (batch 3-5).
    #[test]
    fn a_stairwell_holds_its_whole_flight_between_walls_in_the_rooms_picture() {
        let q = super::shaft_quads([1., 2.], [3., 4.], -2.4, 1., 2.);
        assert!(q.pos.iter().map(|p| p[1]).fold(0., f32::min) <= -2.4, "no step is under the shaft's bottom");
        for face in q.uv.chunks(4) {
            for axis in 0..2 {
                assert!(face.iter().any(|u| (u[axis] - face[0][axis]).abs() > 0.5), "a face of one plain colour: {face:?}");
            }
        }
    }

    /// level-top-no-strip: a level quad never wears the strip for its cell's sake; a steep one of the same cell does, and so do a ledge, an edge, the dark
    /// behind a cave door and a water cell.
    #[test]
    fn a_level_quad_of_a_face_cell_is_ground_not_a_side() {
        for rise in [0.0, 0.01, 0.04] {
            assert!(!drawn_face(true, b'X', rise, false, false), "{rise}");
            assert!(drawn_face(true, b'X', rise, true, false), "a ledge's or an edge's own face, {rise}");
            assert!(drawn_face(true, b'X', rise, false, true), "behind a cave door, {rise}");
            assert!(drawn_face(true, b'W', rise, false, false), "under water, {rise}");
        }
        assert!(drawn_face(true, b'X', 0.2, false, false) && drawn_face(true, b'X', 0.75, false, false), "a slope and a wall of the cell stay faces");
        assert!(!drawn_face(false, b'X', 0.75, false, false));
    }

    #[test]
    fn a_ramp_is_ground_on_a_walked_cell_and_one_face_on_a_ledge_cell() {
        // D-1007, Route 1's ledge end: a column of quads rising 0.156, 0.219, 0.281, 0.344.
        let column = [0.156_f32, 0.219, 0.281, 0.344];
        assert!(!cell_is_face(b'.', column.iter().cloned(), 0.2), "a walkable cell is ground at any slope");
        assert!(!cell_is_face(b'g', column.iter().cloned(), 0.2));
        assert!(cell_is_face(b'L', column.iter().cloned(), 0.2), "a ledge cell is one face, the 0.156 quad too");
        assert!(cell_is_face(b'L', [0.0_f32, 0.0, 0.01].iter().cloned(), 0.2), "any rise on a ledge cell");
        assert!(!cell_is_face(b'L', [0.0_f32; 4].iter().cloned(), 0.2), "a flat ledge cell is ground");
        // a blocked cell is a face when any quad of it passes the steepness, all its quads then wear it: no flip inside the cell
        assert!(cell_is_face(b'X', column.iter().cloned(), 0.2));
        assert!(!cell_is_face(b'X', column[..1].iter().cloned(), 0.2));
        assert_eq!(ground_kind(cell_is_face(b'L', column.iter().cloned(), 0.2), false), 2);
        assert_eq!(ground_kind(cell_is_face(b'.', column.iter().cloned(), 0.2), false), 0);
    }
    #[test]
    fn lawn_cover_ends() {
        assert_eq!(lawn_cover(0., 0.), 1.);
        assert_eq!(lawn_cover(0.5, 0.), 1.);
        assert_eq!(lawn_cover(0.8, 0.), 0.);
        assert_eq!(lawn_cover(2.0, 0.), 0.);
    }
    #[test]
    fn lawn_cover_never_rises() {
        assert_eq!(lawn_cover(0., 0.), 1., "it starts whole");
        let mut last = f32::MAX;
        for k in 0..=30 {
            let w = lawn_cover(k as f32 * 0.05, 0.);
            assert!(w <= last + 1e-6, "slope {} raised the lawn", k as f32 * 0.05);
            last = w;
        }
        assert!(last < 1., "the lawn must fall somewhere");
    }
    #[test]
    fn lawn_gives_way_to_dirt() {
        assert_eq!(lawn_cover(0.2, 1.0), 0.);
        assert_eq!(lawn_cover(0.2, 0.5), 0.5);
    }
    #[test]
    fn corner_slope_reads_the_grid() {
        assert_eq!(corner_slope(&|_, _| 3.0, 1.0, 1.0, 0.25), 0.);
        let plane = |x: f32, z: f32| 0.4 * x + 0. * z;
        for (x, z) in [(1.0, 1.0), (1.25, 2.0), (2.5, 0.75)] {
            assert!((corner_slope(&plane, x, z, 0.25) - 0.4).abs() < 1e-5, "at ({x}, {z})");
        }
        // one corner asked from the quads that share it is one number: it depends on the corner alone
        assert_eq!(corner_slope(&plane, 1.0, 1.0, 0.25), corner_slope(&plane, 1.0, 1.0, 0.25));
    }
    #[test]
    fn face_lawn_only_on_a_blocked_hole_face() {
        assert!(wears_face_lawn(b'X', true, true, false, false, false));
        assert!(!wears_face_lawn(b'.', true, true, false, false, false), "a walked cell");
        assert!(!wears_face_lawn(b'L', true, true, false, false, false), "a ledge cell");
        assert!(!wears_face_lawn(b'W', true, true, false, false, false), "a water cell");
        assert!(!wears_face_lawn(b'X', true, true, true, false, false), "a cave");
        assert!(!wears_face_lawn(b'X', true, false, false, false, false), "FireRed's own ground");
        assert!(!wears_face_lawn(b'X', true, true, false, true, false), "a ledge quad");
        assert!(!wears_face_lawn(b'X', true, true, false, false, true), "an edge quad");
        assert!(!wears_face_lawn(b'X', false, true, false, false, false), "a cell that is no face");
    }
    #[test]
    fn a_gentle_foot_is_lawn_and_a_riser_is_cliff() {
        // a strip of three cells along x: walked (x under 0.5), blocked and gentle with a riser at its end (0.5 to 1.5), blocked and steep (over 1.5)
        let h = |x: f32, _z: f32| {
            if x <= 0.5 { 0. } else if x <= 1.25 { 0.3 * (x - 0.5) } else if x <= 1.5 { 0.225 + 2.0 * (x - 1.25) } else { 0.725 + 1.5 * (x - 1.5) }
        };
        let weight = |x: f32| lawn_cover(corner_slope(&h, x, 0., 0.25), 0.);
        assert_eq!(weight(0.75), 1., "the gentle foot");
        assert_eq!(weight(1.0), 1., "the gentle foot");
        assert_eq!(weight(1.25), 0., "the riser");
        assert_eq!(weight(1.5), 0., "the riser");
        assert_eq!(weight(2.0), 0., "the steep cell keeps the cliff picture");
    }
    #[test]
    fn the_end_wall_of_a_ledge_run_is_a_face_from_its_first_rise_not_in_steps() {
        for rise in [0.03_f32, 0.06, 0.09, 0.16, 0.47] {
            assert!(ledge_end_wall(true, rise), "rise {rise} in the end column is wall");
        }
        assert!(!ledge_end_wall(true, 0.0), "the level top is ground");
        assert!(!ledge_end_wall(false, 0.47), "only the end column");
    }
    /// Route 1's ledge end, Viridian's wedge and the west exit's wall (design GRID-EDGES-1221): a quad on an edge is a face from 0.8 of its width.
    #[test]
    fn a_quad_on_an_edge_that_rises_over_four_fifths_of_its_width_is_a_face() {
        assert!(edge_face(true, 0.155, 0.125) && edge_face(true, 0.185, 0.125), "Route 1's two side quads, which today's 0.2 calls grass");
        assert!(!edge_face(true, 0.03, 0.125), "the side's top row");
        assert!(!edge_face(false, 0.344, 0.125), "a slope inside a walked cell stays ground (D-1007)");
        assert!(edge_face(true, 0.63, 0.25), "the west exit's wall quad");
        assert!(edge_face(true, 0.23, 0.25), "Viridian's wedge");
        assert!(!edge_face(true, 0.105, 0.25));
    }
    /// The half-step itself: a step across a cell's border that the grid holds exactly is drawn as TWO quads of half the step each (a corner on the border is the mean of the
    /// samples either side), so a 0.31 step shows as 0.155 twice: under `STEEP` 0.2 both stay grass, one of them in the cell one walks on.
    #[test]
    fn a_step_on_a_cell_border_is_drawn_as_two_quads_of_half_the_step() {
        let (w, h, res) = (2usize, 1usize, 8usize);
        let row: Vec<f32> = (0..w * res).map(|i| if i < 8 { 1.50 } else { 1.19 }).collect();
        let g = models::Heights::new(res, w, h, (0..h * res).flat_map(|_| row.clone()).collect());
        let at = |i: usize| g.at(lattice(&g, i), 0.0);
        let (left, border, right) = (at(7), at(8), at(9));
        assert!(((left - border).abs() - 0.155).abs() < 0.002 && ((border - right).abs() - 0.155).abs() < 0.002, "{left} {border} {right}");
        assert!((left - border).abs() < 0.2 && edge_face(true, (left - border).abs(), 1. / res as f32));
    }
    /// A map whose import made no ground picture is never asked for one (it drew the block ground and logged "Path not found").
    #[test]
    fn a_map_absent_from_the_installed_ground_pictures_makes_no_request() {
        let installed = ["pallet", "route1"];
        let asked = std::cell::RefCell::new(Vec::new());
        let held = super::ground_pictures_held(["pallet", "viridian", "route1", "route2"].into_iter(), &|id| {
            asked.borrow_mut().push(id.to_string());
            installed.contains(&id)
        });
        assert_eq!(held, ["pallet_ground", "route1_ground"]);
        assert!(!held.iter().any(|n| n.starts_with("viridian") || n.starts_with("route2")));
    }
    /// BS-7, through the real path of the gust: a big hit's mark event is taken into the gust, grass near it leans away and a tree sways, one
    /// beyond the radius is not touched, and when the seconds are over every piece is exactly as the wind alone leaves it.
    #[test]
    fn a_big_hit_bends_the_grass_away_and_sways_the_trees_and_leaves_no_trace() {
        use super::super::battle_director::MarkEvent;
        let grass = Sway { base: Quat::IDENTITY, phase: 0., amount: 0.07 };
        let tree = Sway { base: Quat::IDENTITY, phase: 0., amount: 0.012 };
        let mut gust = Gust::default();
        let ev = MarkEvent { serial: 1, marks: vec![("scorch".into(), 1.0)], side: 1, kind: "FIRE".into(), clear: false };
        take_mark(&mut gust, Some(&ev), |side| {
            assert_eq!(side, 1);
            Vec3::new(10., 0., 10.)
        }, 5.);
        assert!(gust.strength > 0. && gust.born == 5.);
        // The same event is not taken twice.
        take_mark(&mut gust, Some(&ev), |_| panic!("taken twice"), 6.);
        let near = Vec3::new(12., 0., 10.);
        let bent = blown(&grass, gust.at, near, &gust, 5.4);
        assert!(bent != Quat::IDENTITY, "grass near the hit leans");
        // Away from the hit: the grass's top moves further from it (+x), not toward it.
        assert!((bent * Vec3::Y).x > 0., "the grass bends away from the hit");
        assert!(blown(&tree, gust.at, near, &gust, 5.4) != Quat::IDENTITY, "a tree near it sways");
        assert_eq!(blown(&grass, gust.at, Vec3::new(30., 0., 10.), &gust, 5.4), Quat::IDENTITY, "nothing beyond the radius");
        assert_eq!(blown(&grass, gust.at, near, &gust, 5. + firered_native_prototype::big_moments::GUST_SECS + 0.01), Quat::IDENTITY, "gone when the seconds are over");
    }

    use super::*;

    /// no-flat-strip (BUG-03882d61, rule P): Sevii pads and banks showed the cliff's strip laid flat and stacked up tall walls: brown planks.
    #[test]
    fn no_flat_sheet_wears_the_cliffs_strip_and_no_deep_side_repeats_it() {
        for cave in [false, true] {
            assert_eq!(made_look(Surface::Sheet, cave), if cave { LOOK_PATH } else { LOOK_LAWN });
            for drop in [0.25, 0.5, 1.0] {
                assert_eq!(made_look(Surface::Side { drop }, cave), LOOK_STRIP);
            }
            for drop in [1.01, 2.0, 3.0] {
                assert_eq!(made_look(Surface::Side { drop }, cave), LOOK_STONE);
            }
        }
        assert!((sheet_corner(0.2, Some(0.0)) + 0.3).abs() < 1e-6, "held under the sea");
        assert_eq!(sheet_corner(-2.0, Some(0.0)), -2.0);
        assert_eq!(sheet_corner(0.2, None), 0.2, "a land map's sheet lies where it did");
        // one place gives the cliff's picture out, so no drawer can lay it flat past the rule
        let source = include_str!("presentation.rs");
        assert_eq!(source.matches(concat!("a.kit_", "cliff")).count(), 1);
    }

    /// two-island-striped-field (BUG-2cf6cddb): the tall planked wall behind Six Island's harbour house is in no made file: `FillMesh::face_mesh` draws it, the
    /// side of the border land down to the sea. Over one step such a side wears the stone, never the cliff's strip repeated.
    #[test]
    fn the_tall_side_the_border_fill_draws_over_a_sevii_sea_wears_rock_not_the_strip() {
        let mut fill = FillMesh::default();
        fill.faces.push([[2.5, 2.7, 29.5], [3.5, 2.7, 29.5], [3.5, -0.4, 29.5], [2.5, -0.4, 29.5]]);
        assert!(fill.face_mesh(false).is_none(), "no strip on a side three tiles high");
        assert!(fill.face_mesh(true).is_some(), "the stone");
    }

    /// Diglett's Cave's south entrance: underground a flat floor is soil, never grass or the cliff picture's green band; a face stays cliff.
    #[test]
    fn an_underground_floor_is_never_grass_or_a_flat_sheet_of_cliff() {
        assert_eq!(made_look(Surface::Sheet, true), LOOK_PATH, "a cave's flat floor wears the path picture, not the cliff's stripes");
        assert_eq!(made_look(Surface::Sheet, false), LOOK_LAWN, "outdoors, sea map or made island or neither, the sheet is lawn");
        assert_eq!(ground_kind(false, true), 1);
        assert_eq!(ground_kind(true, true), 2);
        assert_eq!(ground_kind(false, false), 0);
        assert_eq!(ground_kind(true, false), 2);
    }

    /// MC-7: a cave is lit as a room is (no distance haze, a white sun); a field keeps its haze and its warm sun.
    #[test]
    fn a_cave_has_no_haze_and_a_white_sun() {
        let closed = (None, Color::WHITE);
        let open = (Some(Color::srgb_u8(170, 214, 235)), Color::srgb(1., 0.97, 0.9));
        assert_eq!(map_light(true), closed);
        assert_eq!(map_light(false), open);
    }

    /// route4-ground: the soil weights the field importer keeps a lawn by are this function's: every pin of the shared table.
    #[test]
    fn the_path_weights_are_the_importers_table() {
        let v = ground_pictures_table();
        let pins = v["pins"].as_array().expect("pins");
        assert!(pins.len() >= 5);
        for p in pins {
            let tiles: Vec<String> = p["tiles"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
            let (w, n) = (tiles[0].len(), tiles.len() * tiles[0].len());
            let m: firered_native_prototype::Map = serde_json::from_value(serde_json::json!({
                "id": "t", "name": "T", "indoor": false, "tiles": tiles, "cells": vec![1; n], "behaviors": vec![0; n],
                "props": [], "warps": [], "connections": [], "npcs": [], "signs": [], "spawn": [0, 0],
                "encounter_types": vec![0; n], "allow_running": true, "source": "test", "width": w,
                "bush_metatiles": [], "fence_metatiles": [], "stone_metatiles": [], "map_type": "MAP_TYPE_ROUTE", "border": [657, 657, 657, 657],
            })).expect("a made-up map");
            let got = path_weight(&m, p["x"].as_f64().unwrap() as f32, p["z"].as_f64().unwrap() as f32);
            assert!((got - p["weight"].as_f64().unwrap() as f32).abs() < 1e-3, "{p}: {got}");
        }
    }

    /// 0.17.1: a map with a measured area ground colour wears it; one without (an older import) and a cave stay white.
    #[test]
    fn the_grass_wears_its_areas_measured_colour() {
        assert_eq!(ground_base(Some([1.2, 0.9, 0.8]), false), [1.2, 0.9, 0.8]);
        assert_eq!(ground_base(None, false), [1., 1., 1.]);
        assert_eq!(ground_base(Some([1.2, 0.9, 0.8]), true), [1., 1., 1.]);
    }

    /// 0.17.1: a ledge face's cliff picture hangs from its terrace top: the same face at any height the map stands at wears the picture the same
    /// way (top of the picture at the top edge, one whole picture over FireRed's half-tile drop).
    #[test]
    fn a_ledge_faces_picture_hangs_from_its_top_at_any_height() {
        for top in [0.0f32, 1.5, 7.25] {
            assert_eq!(cliff_v(top, top), 0.);
            assert_eq!(cliff_v(top, top - 0.5), 1.);
            assert_eq!(cliff_v(top, top - 0.25), 0.5);
            assert_eq!(cliff_v(top, top + 0.1), 0., "never above the top");
        }
    }

    /// TS-4: a trainer ahead of the camera is in the picture; one behind it, or far to a side, is not.
    #[test]
    fn a_point_behind_or_beside_the_camera_is_out_of_the_picture() {
        let camera = Transform::from_translation(Vec3::new(0., 2., 5.)).looking_at(Vec3::new(0., 1., 0.), Vec3::Y);
        assert!(in_picture(&camera, Vec3::new(0., 1., 0.)), "straight ahead");
        assert!(in_picture(&camera, Vec3::new(2., 1., 0.)), "a little to the side");
        assert!(!in_picture(&camera, Vec3::new(0., 1., 9.)), "behind the camera");
        assert!(!in_picture(&camera, Vec3::new(30., 1., 0.)), "far to the side");
    }

    /// Owner, 2026-11-29: the camera went inside RED when a tree stood right behind him. A full boom
    /// changes nothing; a short one lifts the eye a little; the shortest hides him.
    /// S3 (SW-9): past a map's edge the camera's probe reads the neighbour's cell, so a tree of Viridian City
    /// stops the boom when RED stands at the top of Route 1.
    #[test]
    fn the_camera_probe_reads_the_neighbour_past_the_edge() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let near = neighbourhood(&world, "route1", 1);
        let (m, cell, _) = cell_anywhere(&world, &near, 10., 5.).unwrap();
        assert_eq!((m.id.as_str(), cell), ("route1", Cell(10, 5)));
        let (m, cell, o) = cell_anywhere(&world, &near, 10., -1.).unwrap();
        assert_eq!(m.id, "viridian", "one row north of Route 1");
        assert_eq!(cell, Cell((10. - o.x).round() as i32, m.height() as i32 - 1));
        assert!(cell_anywhere(&world, &near, 500., 500.).is_none());
    }

    /// held-map-set: the maps drawn (and so held, `keep_scenes`): for every map of the world, FireRed's own set (fieldmap.c:103-171,
    /// the map and the maps of its connections) and past it only the maps D-347 needs (within the fill's reach of a connection);
    /// inside, the room alone. Route 3 draws five maps, not the twenty the 12-08 tour held when it ran out of memory.
    #[test]
    fn the_maps_drawn_are_the_connections_and_the_maps_in_their_fill_for_every_map() {
        use crate::world_fill::FILL;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for m in &world.maps {
            let (drawn, _) = in_view(&world, &m.id);
            let ring1 = neighbourhood(&world, &m.id, 1);
            let in_ring1 = |id: &str| ring1.iter().any(|(r, _)| r == id);
            // FireRed's own set, as before: the drawn maps of ring 1 are exactly the map and its connections (fieldmap.c:103-171).
            let mut own: Vec<String> = drawn.iter().map(|(id, _)| id.clone()).filter(|id| in_ring1(id)).collect();
            let mut want: Vec<String> = std::iter::once(m.id.clone()).chain(m.connections.iter().filter(|_| !m.indoor).map(|c| c.map.clone())).collect();
            own.sort();
            want.sort();
            want.dedup();
            assert_eq!(own, want, "{}: the map and its connections", m.id);
            // Each map drawn past them is one the camera can see from a connection: within the fill's reach (`FILL`) of a ring-1 map (D-347).
            let rect = |id: &str, o: Vec3| {
                let d = world.map(id);
                (o.x.round() as i32, o.z.round() as i32, d.width() as i32, d.height() as i32)
            };
            for (id, o) in drawn.iter().filter(|(id, _)| !in_ring1(id)) {
                let (x, z, w, h) = rect(id, *o);
                let close = ring1.iter().any(|(n, no)| {
                    let (nx, nz, nw, nh) = rect(n, *no);
                    (nx - (x + w)).max(x - (nx + nw)).max(nz - (z + h)).max(z - (nz + nh)).max(0) <= FILL
                });
                assert!(close, "{}: {id} is drawn but is past the fill's reach of every connection", m.id);
            }
            if m.indoor {
                assert_eq!(drawn.len(), 1, "{}: inside, the room alone", m.id);
            }
        }
        // The case that ran out of memory (tmp\mem-breakdown-vermilion.md: 20 maps held on Route 3): the map, its two connections and
        // the two maps past them.
        let mut route3: Vec<String> = in_view(&world, "route3").0.into_iter().map(|(id, _)| id).collect();
        route3.sort();
        assert_eq!(route3, ["cerulean", "pewter", "route2", "route3", "route4"], "{route3:?}");
    }


    /// BUG-7ea60fd9: a floor keeps to its map's own cells.
    #[test]
    fn a_floor_keeps_to_its_maps_own_cells() {
        assert_eq!(floor_rect(15, 18), [-0.5, 14.5, -0.5, 17.5]);
    }
    /// Route 24's river ends at the map's edge and the border fill past it is the river's water (`world_fill::runs_on_water`): the striped WR-9 sheet
    /// under that water lies below every water surface of the map, so it is never in or over the water, and it reaches there at all (the fill is
    /// a border fill) with the sea over it.
    #[test]
    fn the_flat_floor_under_a_fills_water_ends_below_the_water() {
        for (lowest_ground_or_water, sea) in [(10.0_f32, 10.0_f32), (10.0, 10.4), (9.2, 9.6)] {
            let floor = flat_floor_y(lowest_ground_or_water);
            assert!(floor <= sea - FLAT_FLOOR_DEPTH, "floor {floor} under water {sea}");
            assert!(floor < sea, "the sheet ends below the water");
        }
    }




    /// RC-11b: one scale on all three axes, never more than a quarter up or down.
    #[test]
    fn a_piece_takes_one_scale_of_at_most_a_quarter() {
        assert_eq!(fit_scale(1.2, 2., 1., 1.), 1.2);
        assert_eq!(fit_scale(0.8, 1., 1., 1.), 0.8);
        assert_eq!(fit_scale(2., 2., 1., 1.), 1.25, "never blown up beyond a quarter");
        assert_eq!(fit_scale(0.5, 1., 1., 1.), 0.75, "scaled down by a quarter at most; the rest is listed");
    }

    /// RC-11j: furniture keeps its height; its depth or its width alone may be squeezed to a half.
    #[test]
    fn a_piece_keeps_its_height_and_each_floor_axis_is_squeezed_alone() {
        assert_eq!(squeeze_scale(1., 1., 1., 1.), Vec3::ONE);
        assert_eq!(squeeze_scale(7., 3., 6.85, 4.2), Vec3::new(1., 1., 3. / 4.2), "the Centers' counter: depth alone");
        assert_eq!(squeeze_scale(0.6, 2., 1., 1.), Vec3::new(0.6, 1., 1.), "width alone, never stretched");
        assert_eq!(squeeze_scale(0.4, 0.4, 1., 1.), Vec3::new(0.4, 1., 0.4), "both, past a half: counted, height kept");
    }

    /// C40: walking at what stands behind him, the camera's lift and boom move a little each tile (the pull eases in), never
    /// less than the guard at his own place.
    #[test]
    fn the_edge_pull_eases_in_and_keeps_the_guard() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scenery = models::Scenery::default();
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        // Pewter's south edge, the trees of row 24, a player walking south down column 45 toward them (the camera is south of him).
        let mut last: Option<(f32, f32)> = None;
        let mut worst_exact = 0f32;
        let mut worst_eased = 0f32;
        let mut prev_exact: Option<f32> = None;
        for row in 14..=23 {
            let target = Vec3::new(45., 0., row as f32) + Vec3::Y * 1.15;
            let (el, eb) = eased_view(&world, "pewter", &scenery, false, target, 0., 0.42, longest);
            let (xl, xb) = clear_view(&world, "pewter", &scenery, false, target, 0., 0.42, longest);
            assert!(el >= xl - 1e-4 && eb <= xb + 1e-4, "row {row}: the guard holds ({el} {xl} {eb} {xb})");
            assert!(eb >= MIN_BOOM, "row {row}: {eb}");
            if let Some((pl, _)) = last { worst_eased = worst_eased.max(el - pl); }
            if let Some(px) = prev_exact { worst_exact = worst_exact.max(xl - px); }
            last = Some((el, eb));
            prev_exact = Some(xl);
        }
        assert!(worst_exact == 0. || worst_eased < worst_exact, "eased {worst_eased} exact {worst_exact}");
    }

    /// What stands behind him never pulls the camera under the floor that keeps him whole in the frame: it is lifted over it
    /// (a tree row right behind him, Pewter City's south edge), and only as far as that needs; a free view is his own pitch.
    #[test]
    fn the_camera_is_lifted_over_what_stands_behind_him() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scenery = models::Scenery::default();
        // The trees of Pewter City's south-east corner (row 24) stand right behind a player on row 23, column 45.
        let target = Vec3::new(45., 0., 23.) + Vec3::Y * 1.15;
        assert!(clear_boom(&world, "pewter", &scenery, false, target, boom_direction(0., 0.42)) < MIN_BOOM);
        let (pitch, boom) = clear_view(&world, "pewter", &scenery, false, target, 0., 0.42, firered_native_prototype::riding::CAMERA_BOOM);
        let direction = boom_direction(0., pitch);
        assert!(boom >= MIN_BOOM && pitch > 0.42 && pitch <= PITCH_MOST, "{pitch} {boom}");
        assert!(clear_boom(&world, "pewter", &scenery, false, target, direction) >= MIN_BOOM, "the lifted way is clear");
        // Let's Go's trees there fade: the camera keeps his own pitch.
        assert_eq!(clear_view(&world, "pewter", &scenery, true, target, 0., 0.42, firered_native_prototype::riding::CAMERA_BOOM).0, 0.42);
        // Route 3's pocket (1, 12), a low stand-in block beside him: the camera is not lifted over it as over a tree.
        let (pitch, _) = clear_view(&world, "route3", &scenery, true, Vec3::new(1., 1.15, 12.), 0., 0.42, firered_native_prototype::riding::CAMERA_BOOM);
        assert!(pitch < 1.1, "{pitch}");
        // Every cell one can stand on, the four ways round: the camera keeps the floor.
        for map in ["pewter", "viridian", "route3", "viridian_center"] {
            let m = world.map(map);
            for at in (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).filter(|c| m.walkable(*c)) {
                for k in 0..4 {
                    let target = Vec3::new(at.0 as f32, 1.15, at.1 as f32);
                    for letsgo in [true, false] {
                        let (_, boom) = clear_view(&world, map, &scenery, letsgo, target, k as f32 * std::f32::consts::FRAC_PI_2, 0.42, firered_native_prototype::riding::CAMERA_BOOM);
                        assert!((MIN_BOOM..=4.6).contains(&boom), "{map} {at:?} {k}: {boom}");
                    }
                }
            }
        }
        // The floor keeps his feet inside the frame: 1.05 below its centre against half a height of 0.577 * the boom.
        assert!(MIN_BOOM * 30f32.to_radians().tan() >= 1.15 * 0.42f32.cos() * 1.19);
        // His eye is over his head, always.
        let eye = eye_of(target, direction, MIN_BOOM, |_, _| 5.);
        assert!(eye.y >= target.y + EYE_ABOVE_HEAD, "{eye:?}");
    }

    /// D-862 (#828): Viridian City's Pokemon Center (its door is the warp at (26, 26), the building FireRed's blocking cells x 24 to 28, rows 23
    /// to 26) drawn as a Let's Go building (its footprint with eaves, every cell covered, so the old rule faded it and kept the boom long) is
    /// SOLID for the boom up to its roof: with the camera turned north at the player just out of the door (26, 27) the boom ends before the
    /// footprint, clear_view lifts the camera until the eye is over the roof (or out of the footprint) with RED whole; a building lower than
    /// the player's head stops nothing; and with the camera behind him (south) the building changes nothing.
    #[test]
    fn the_boom_stops_at_a_sevii_islands_made_rock_though_its_cover_says_a_thing_that_fades() {
        // BUG-2561de2a: the import's cover is 1 on the made cliff, which the boom reads as "a thing that fades" and passes; the cells the importer lists
        // as `made_rock` stop it as any solid blocked cell does, and a map that lists none behaves as before.
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let scenery_with = |rock: bool| {
            let mut scenery = models::Scenery::default();
            scenery.scenes.insert("viridian".into(), vec!["viridian.glb".into()]);
            let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
            heights.cover = vec![1.; w * h];
            if rock {
                heights.made_rock = (0..w as i32).flat_map(|x| (0..h as i32).map(move |z| (x, z))).collect();
            }
            scenery.heights.insert("viridian".into(), heights);
            scenery
        };
        let target = Vec3::new(26., 1.15, 27.);
        let north = std::f32::consts::PI;
        let d = boom_direction(north, 0.42);
        let (listed, unlisted) = (scenery_with(true), scenery_with(false));
        let old = clear_boom(&world, "viridian", &unlisted, true, target, d);
        let new = clear_boom(&world, "viridian", &listed, true, target, d);
        assert!(new < old, "the boom stops at a listed cell: {new} against {old}");
        // a cell the list does not hold is as before
        let mut some = scenery_with(false);
        some.heights.get_mut("viridian").unwrap().made_rock.insert((0, 0));
        assert_eq!(clear_boom(&world, "viridian", &some, true, target, d), old);
    }

    #[test]
    fn a_lets_go_building_is_solid_for_the_boom_and_the_eye_lifts_over_its_roof() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian");
        let door = m.warps.iter().find(|w| w.map == "viridian_center").expect("Viridian City's warp into its Pokemon Center").at;
        assert_eq!(door, Cell(26, 26));
        let (w, h) = (m.width() as usize, m.height() as usize);
        let footprint = [23.5, 28.5, 22.5, 26.5];
        let scenery_with = |buildings: Vec<([f32; 4], f32)>| {
            let mut scenery = models::Scenery::default();
            scenery.scenes.insert("viridian".into(), vec!["viridian.glb".into()]);
            let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
            heights.cover = vec![1.; w * h];
            heights.tops = buildings.iter().map(|b| b.1).collect();
            heights.buildings = buildings.into_iter().map(|b| b.0).collect();
            scenery.heights.insert("viridian".into(), heights);
            scenery
        };
        let roof = 3.0;
        let (scenery, bare) = (scenery_with(vec![(footprint, roof)]), scenery_with(vec![]));
        let inside = |eye: Vec3| eye.x >= footprint[0] && eye.x <= footprint[1] && eye.z >= footprint[2] && eye.z <= footprint[3];
        let target = Vec3::new(26., 1.15, 27.);
        let north = std::f32::consts::PI;
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        // With no building known the faded cells let the boom end inside the Center.
        let old = clear_boom(&world, "viridian", &bare, true, target, boom_direction(north, 0.42));
        assert!(inside(target + boom_direction(north, 0.42) * old), "the old boom {old} ends outside the Center");
        // At his own pitch the boom ends before the footprint, 0.5 north of him.
        let boom = clear_boom(&world, "viridian", &scenery, true, target, boom_direction(north, 0.42));
        assert!(!inside(target + boom_direction(north, 0.42) * boom) && boom < MIN_BOOM, "boom {boom}");
        // The view is lifted over him until the boom is MIN_BOOM long, the eye over the roof where it is over the footprint.
        let (pitch, boom) = clear_view(&world, "viridian", &scenery, true, target, north, 0.42, longest);
        let eye = target + boom_direction(north, pitch) * boom;
        assert!(boom >= MIN_BOOM && pitch > 0.42 && pitch <= PITCH_MOST + 1e-5, "pitch {pitch} boom {boom} eye {eye:?}");
        assert!(!inside(eye) || eye.y >= roof, "the eye {eye:?} is inside the building under its roof {roof}");
        // The roof decides: a building lower than his head (0.8) is no wall for the boom.
        let low = scenery_with(vec![(footprint, 0.8)]);
        assert_eq!(
            clear_view(&world, "viridian", &low, true, target, north, 0.42, longest),
            clear_view(&world, "viridian", &bare, true, target, north, 0.42, longest)
        );
        // Behind him (south, the camera's own way) the building is not on the boom: the same view as with no building.
        assert_eq!(
            clear_view(&world, "viridian", &scenery, true, target, 0., 0.42, longest),
            clear_view(&world, "viridian", &bare, true, target, 0., 0.42, longest)
        );
        // The building he stands under, at its door cell (an open cell: the boom passes over it, and never ends there), with the camera
        // behind him (south, the way out of the door): the same view as with no building (D-1145; the cell (26, 25) the old assertion used
        // is a blocked cell of the Center nobody stands on).
        let door_at = Vec3::new(26., 1.15, 26.);
        assert_eq!(
            clear_view(&world, "viridian", &scenery, true, door_at, 0., 0.42, longest),
            clear_view(&world, "viridian", &bare, true, door_at, 0., 0.42, longest)
        );
    }

    /// D-1145 (BUG-5f1eae2c): Route 23's south gate (route23_height.json of 0.20.5: its box x 4.325 to 11.675, z 152.616 to 158.375, the roof
    /// 7.124 over the ground 3.32 there) stands over the player's own cell (8, 153) at the way in from Route 22. The own building was no wall for
    /// the boom, so the boom ran 3.95 south through the gate, and the eye stood at (8, 2.7, 156.6) over the ground, under the roof, in the
    /// shell of the building: the dark green blur. The own building's blocked cells stop the boom as any building's do, below its roof; its open
    /// cells let it pass. The numbers here are the file's over a flat ground at 0 (the roof 3.754 over it).
    #[test]
    fn the_players_own_building_stops_the_boom_over_its_blocked_cells_below_its_roof() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route23");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let gate = [4.325, 11.675, 152.616, 158.375];
        let top = 3.754;
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![gate];
        heights.tops = vec![top];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("route23".into(), vec!["letsgo/route23_0.glb".into()]);
        scenery.heights.insert("route23".into(), heights);
        let bare = {
            let mut s = models::Scenery::default();
            s.scenes.insert("route23".into(), vec!["letsgo/route23_0.glb".into()]);
            s.heights.insert("route23".into(), models::Heights::new(1, w, h, vec![0.; w * h]));
            s
        };
        let inside = |e: Vec3| e.x >= gate[0] && e.x <= gate[1] && e.z >= gate[2] && e.z <= gate[3] && e.y < top;
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let head = Vec3::new(8., 1.15, 153.);
        let (pitch, boom) = clear_view(&world, "route23", &scenery, true, head, 0., 0.42, longest);
        let eye = head + boom_direction(0., pitch) * boom;
        assert!(boom >= MIN_BOOM && !inside(eye), "the eye {eye:?} (pitch {pitch}, boom {boom}) is inside the gate under its roof {top}");
        // With no building known the view is his own (the old rule's, what the eye did at the gate).
        assert_eq!(clear_view(&world, "route23", &bare, true, head, 0., 0.42, longest).0, 0.42);
        // Not the building he came out of: (8, 152), a step out, is lifted over the roof as D-862 has it.
        let out = |z: f32| Vec3::new(8., 1.15, z);
        assert!(clear_view(&world, "route23", &scenery, true, out(152.), 0., 0.42, longest).0 > 0.42, "D-862's lift stays for a building he has not come out of");
        // D-1146 (owner: "Keep it behind RED"): the gate he has just come out of is no wall for the boom, from the door cell out five cells:
        // his own pitch, and the boom never steps by more than a cell's worth from one cell to the next.
        assert_eq!(came_out_of(&world, &scenery, "route23", Cell(8, 152)), None, "(8, 152) is no warp");
        assert_eq!(came_out_of(&world, &scenery, "route23", Cell(8, 153)), Some(("route23".to_string(), 0)), "arriving at the gate's door cell");
        *scenery.came_out.lock().unwrap() = Some(("route23".to_string(), 0));
        let mut last: Option<f32> = None;
        for z in (148..=153).rev() {
            let (pitch, boom) = eased_view(&world, "route23", &scenery, true, out(z as f32), 0., 0.42, longest);
            assert_eq!(pitch, 0.42, "(8, {z}) keeps his pitch behind him");
            assert!(last.is_none_or(|l| (l - boom).abs() <= 1.0), "the boom steps from {last:?} to {boom} at (8, {z})");
            last = Some(boom);
        }
        // The fade: with the eye inside the gate below its roof the flag is on; outside it, or for another map, off.
        assert!(eye_inside_came_out(&scenery, "route23", Vec3::new(8., 2.7, 156.6)));
        assert!(!eye_inside_came_out(&scenery, "route23", Vec3::new(8., 2.7, 150.)) && !eye_inside_came_out(&scenery, "route23", Vec3::new(8., 4., 156.6)));
        assert!(!eye_inside_came_out(&scenery, "pallet", Vec3::new(8., 2.7, 156.6)));
    }

    /// The camera as `animate` leaves it for a player at `head`: the eased view, its boom kept clear along the lifted way, the eye (over a flat ground at 0).
    fn arrival_eye(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, head: Vec3, angle: f32) -> (f32, f32, Vec3) {
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let (lifted, boom) = eased_view(world, map, scenery, true, head, angle, 0.42, longest);
        let direction = boom_direction(angle, lifted);
        let boom = boom.min(clear_boom_up_to(world, map, scenery, true, head, direction, longest).max(MIN_BOOM));
        (lifted, boom, eye_of(head, direction, boom, |_, _| 0.))
    }

    /// Viridian Forest's south gate, the figures of its shipped height file (box x 25.39 to 32.61, z 61.683 to 66.813, roof 3.233): the player comes out
    /// of its door onto the warp cell (29, 62) and walks one step north to (29, 61); the camera is behind him, to the south, in the gate. The boom
    /// (4.6) ended with the eye at y 3.03, 0.2 under the roof and 0.6 from the far wall, and every wall and the roof near it faded to a sheet
    /// (the tour's two pictures of the Forest's entry). The eye of an arrival out of a door stands CAME_MARGIN inside the roof and the wall the
    /// boom heads into, at his own pitch, the boom never under MIN_BOOM.
    #[test]
    fn the_eye_of_an_arrival_out_of_the_forests_gate_stands_inside_it_clear_of_its_roof_and_far_wall() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian_forest");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let gate = [25.39, 32.61, 61.683, 66.813];
        let top = 3.233;
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![gate];
        heights.tops = vec![top];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("viridian_forest".into(), vec!["letsgo/viridian_forest_0.glb".into()]);
        scenery.heights.insert("viridian_forest".into(), heights);
        assert_eq!(came_out_of(&world, &scenery, "viridian_forest", Cell(29, 62)), Some(("viridian_forest".to_string(), 0)), "the warp cell of the arrival");
        *scenery.came_out.lock().unwrap() = Some(("viridian_forest".to_string(), 0));
        for z in [62., 61.] {
            let (pitch, boom, eye) = arrival_eye(&world, "viridian_forest", &scenery, Vec3::new(29., 1.15, z), 0.);
            assert_eq!(pitch, 0.42, "(29, {z}): his own pitch, not lifted over the roof");
            assert!(boom >= MIN_BOOM, "(29, {z}): boom {boom}");
            assert!(eye.y <= top - CAME_MARGIN + 1e-4, "(29, {z}): the eye {eye:?} is within {CAME_MARGIN} of the roof {top}");
            assert!(eye.z <= gate[3] - CAME_MARGIN + 1e-4 && eye.z >= gate[2] && eye.x >= gate[0] && eye.x <= gate[1], "(29, {z}): the eye {eye:?} is not inside the gate with room before its far wall");
        }
        // The unlimited boom is what put the eye there: 4.6 at 0.42 from (29, 1.15, 62) is (29, 3.03, 66.2), 0.2 under the roof.
        let far = Vec3::new(29., 1.15, 62.) + boom_direction(0., 0.42) * firered_native_prototype::riding::CAMERA_BOOM;
        assert!(far.y > top - CAME_MARGIN, "{far:?}");
    }

    /// vp-camera-over-roof: the same arrival with the gate's figures of the 1.3.3 files (its box reaches z 68.125, roof 3.4): the eye stays at his own pitch
    /// under the roof.
    #[test]
    fn the_forest_gates_figures_of_the_made_file_keep_the_eye_under_its_roof() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian_forest");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![[25.2, 32.8, 61.683, 68.125]];
        heights.tops = vec![3.4];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("viridian_forest".into(), vec!["letsgo/viridian_forest_0.glb".into()]);
        scenery.heights.insert("viridian_forest".into(), heights);
        *scenery.came_out.lock().unwrap() = came_out_of(&world, &scenery, "viridian_forest", Cell(29, 62));
        let (pitch, _, eye) = arrival_eye(&world, "viridian_forest", &scenery, Vec3::new(29., 1.15, 62.), 0.);
        assert_eq!(pitch, 0.42, "not lifted over the roof: {eye:?}");
        assert!(eye.y < 3.4, "{eye:?}");
    }

    /// The gate's box is in its OWN map's frame (`building_over` takes the map's offset off the point): the player has just stepped over the border
    /// into Viridian and the camera, behind him to the north, is still in the gate on Route 2's south edge. The rule reads the box with the
    /// point in the gate's frame, so the eye keeps CAME_MARGIN of the gate's far wall there too (read in Viridian's frame it never held).
    #[test]
    fn the_eye_still_keeps_its_margin_in_a_gate_on_the_next_map_the_player_just_crossed_into() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut scenery = models::Scenery::default();
        for id in ["viridian", "route2"] {
            let m = world.map(id);
            let (w, h) = (m.width() as usize, m.height() as usize);
            let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
            heights.cover = vec![1.; w * h];
            if id == "route2" {
                heights.buildings = vec![[10.0, 14.0, 76.8, 79.5]];
                heights.tops = vec![5.0];
            }
            scenery.scenes.insert(id.into(), vec![format!("{id}.glb")]);
            scenery.heights.insert(id.into(), heights);
        }
        *scenery.came_out.lock().unwrap() = Some(("route2".to_string(), 0));
        // Route 2's origin in Viridian's frame is (12, -80): the gate's far (north) wall at Route 2 z 76.8 is Viridian z -3.2; he stands at Viridian (24, 1).
        let head = Vec3::new(24., 1.15, 1.);
        let (_, boom, eye) = arrival_eye(&world, "viridian", &scenery, head, std::f32::consts::PI);
        assert!(boom >= MIN_BOOM && boom < firered_native_prototype::riding::CAMERA_BOOM, "the boom is shortened inside the gate: {boom}");
        assert!(eye.z >= -3.2 + CAME_MARGIN - 1e-4, "the eye {eye:?} is within {CAME_MARGIN} of the gate's far wall");
    }

    /// BUG-da09eb6a: the Safari Zone's gate house stands seven rows over the cells before its door, so a player walking up to it stands under its
    /// roof. The boom found no end under that roof, the camera was lifted over it and the player was seen through the whole house. A building he
    /// stands under is no wall for the boom on its open cells, and it is cleared on the line to him (`stands_under`, the fade's lens flag).
    #[test]
    fn a_player_under_a_deep_roof_keeps_his_camera_and_the_roof_is_cleared() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("safari_zone_center");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![[21.835, 30.872, 22.188, 31.35]];
        heights.tops = vec![4.122];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("safari_zone_center".into(), vec!["letsgo/safari_zone_center_0.glb".into()]);
        scenery.heights.insert("safari_zone_center".into(), heights);
        let head = Vec3::new(26., 1.15, 29.);
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let (pitch, boom, eye) = arrival_eye(&world, "safari_zone_center", &scenery, head, std::f32::consts::PI);
        assert_eq!((pitch, boom), (0.42, longest), "his own view, not one over the roof: eye {eye:?}");
        assert!(stands_under(&scenery, "safari_zone_center", head), "the roof he stands under is cleared on the line to him");
        assert!(!stands_under(&scenery, "safari_zone_center", Vec3::new(26., 1.15, 21.)), "not from beside it");
        assert!(!stands_under(&scenery, "safari_zone_center", Vec3::new(26., 5., 29.)), "not from over its roof");
    }

    /// A town door that stays as it is: Viridian City's Center door (26, 26), RED arriving out of it with the camera to the south, away from the building
    /// (the default look): the boom never meets the Center, so the building he came out of changes nothing and the view is the one a player standing there
    /// with no building known has.
    #[test]
    fn a_town_door_with_the_camera_outside_is_the_view_it_was() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![[23.5, 28.5, 22.5, 26.5]];
        heights.tops = vec![3.0];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("viridian".into(), vec!["viridian.glb".into()]);
        scenery.heights.insert("viridian".into(), heights);
        let head = Vec3::new(26., 1.15, 26.);
        let without = arrival_eye(&world, "viridian", &scenery, head, 0.);
        assert_eq!(came_out_of(&world, &scenery, "viridian", Cell(26, 26)), Some(("viridian".to_string(), 0)));
        *scenery.came_out.lock().unwrap() = Some(("viridian".to_string(), 0));
        assert_eq!(arrival_eye(&world, "viridian", &scenery, head, 0.), without, "the door he came out of, the camera outside: nothing changes");
        // and the Forest's rule does not reach a boom that meets no building at all
        let (pitch, boom, _) = without;
        assert_eq!(pitch, 0.42);
        assert_eq!(boom, firered_native_prototype::riding::CAMERA_BOOM);
    }

    /// D-1146: the building he came out of ends when the boom at his pitch no longer meets it (turned the other way), and `came_out_of` takes
    /// a warp's cell in or touching a box only (Viridian City's Center door (26, 26), and a cell out of the box's reach is none).
    #[test]
    fn the_building_he_came_out_of_is_found_at_a_door_and_ends_when_the_boom_leaves_it() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("viridian");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![[23.5, 28.5, 22.5, 26.5]];
        heights.tops = vec![3.0];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("viridian".into(), vec!["viridian.glb".into()]);
        scenery.heights.insert("viridian".into(), heights);
        assert_eq!(came_out_of(&world, &scenery, "viridian", Cell(26, 26)), Some(("viridian".to_string(), 0)));
        assert_eq!(came_out_of(&world, &scenery, "viridian", Cell(26, 27)), None, "a cell that is no warp");
        let target = Vec3::new(26., 1.15, 27.);
        let building = ("viridian".to_string(), 0);
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        assert!(boom_meets(&world, "viridian", &scenery, target, boom_direction(std::f32::consts::PI, 0.42), longest, &building), "camera north: into the Center");
        assert!(!boom_meets(&world, "viridian", &scenery, target, boom_direction(0., 0.42), longest, &building), "camera south: out of it");
    }

    /// BUG-99f3e107: Route 7's east gate as 0.20.5 draws it (route7_height.json: the gate's box, overhangs included, x 14.765 to 20.779, z 8.4 to
    /// 11.6, its roof 2.42; the hut's box). Its wall stands on the far side of the column x 15 one walks out of its door (15, 10), under a
    /// canopy, and its box reaches 0.735 over that column. Walking north out of the door, RED was under the gate (his own building) at (15, 9)
    /// and the camera at his own pitch; at (15, 8), 0.4 out from under it, the boom along the column stopped at the box and the camera went over
    /// the roof, 80 degrees down from close (way-014: forward y -0.96). The box over a cell one walks on is open air under the eaves or a porch
    /// (`under_eaves`): the boom passes under it, and the camera keeps his pitch all the way out; the gate's body still holds the boom.
    #[test]
    fn the_boom_passes_under_a_porch_over_the_cells_one_walks_on() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route7");
        let door = m.warps.iter().find(|w| w.map == "route7_gate_east").expect("Route 7's door into its east gate").at;
        assert_eq!(door, Cell(15, 10));
        // The column out of the door is under the gate's eaves, its door too (a cell one walks on either side of it); the gate's own cells are
        // not, nor a door set in a wall between them (Viridian City's Pokemon Center).
        assert!([Cell(15, 9), door, Cell(15, 11), Cell(15, 8), Cell(15, 12)].into_iter().all(|c| under_eaves(m, c)), "the column and the ledge below");
        assert!(!under_eaves(m, Cell(16, 10)) && !under_eaves(m, Cell(16, 8)));
        assert!(!under_eaves(world.map("viridian"), Cell(26, 26)), "the Center's door, between its blocked cells");
        assert!(!under_eaves(world.map("seafoam_islands_1f"), Cell(6, 21)), "a cave's mouth is rock");
        let (w, h) = (m.width() as usize, m.height() as usize);
        let gate = [14.765, 20.779, 8.4, 11.6];
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = vec![1.; w * h];
        heights.buildings = vec![[5.878, 9.797, 12.134, 15.057], gate];
        heights.tops = vec![2.627, 2.42];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("route7".into(), vec!["letsgo/route7_0.glb".into()]);
        scenery.heights.insert("route7".into(), heights);
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let head = |at: Cell| Vec3::new(at.0 as f32, 1.15, at.1 as f32);
        // The camera a step leaves (`animate`): the eased view, its boom kept clear along the lifted way, the eye.
        let view = |at: Cell| {
            let (lifted, boom) = eased_view(&world, "route7", &scenery, true, head(at), 0., 0.42, longest);
            let direction = boom_direction(0., lifted);
            let boom = boom.min(clear_boom_up_to(&world, "route7", &scenery, true, head(at), direction, longest).max(MIN_BOOM));
            (lifted, boom, eye_of(head(at), direction, boom, |_, _| 0.))
        };
        let in_gate = |eye: Vec3| eye.x >= gate[0] && eye.x <= gate[1] && eye.z >= gate[2] && eye.z <= gate[3] && eye.y < 2.42;
        // Out of the door and north along the column: his own pitch and the whole boom, the eye out of the gate.
        for z in [10, 9, 8, 7, 6] {
            let (pitch, boom, eye) = view(Cell(15, z));
            assert!(pitch == 0.42 && (boom - longest).abs() < 1e-4 && !in_gate(eye), "(15, {z}): pitch {} degrees, boom {boom}, eye {eye:?}", pitch.to_degrees());
        }
        // The eye never stops under the eaves: a boom that would end there ends before them, as it did before.
        let short = clear_boom_up_to(&world, "route7", &scenery, true, head(Cell(15, 8)), boom_direction(0., 0.42), 2.);
        assert!(short < 0.5, "a boom of 2 from (15, 8) ends under the canopy: cut to {short}");
        // One column east, on the gate's own cells: the body stops the boom, and the eye is lifted over its roof.
        let (pitch, boom, eye) = view(Cell(16, 7));
        assert!(pitch > 0.42 && boom >= MIN_BOOM && !in_gate(eye), "(16, 7): pitch {pitch}, boom {boom}, eye {eye:?}");
    }

    /// Pallet Town drawn from Let's Go's scenery, by the import's own measures (0.20.2's pallet_height.json: its three buildings with their
    /// roofs, and how much of each cell its things cover, in tenths, `a` whole), RED one step out of a door with the camera at the game's own
    /// angle (south of him, looking north), as a shot's cut leaves it (`animate`: the eased view, its boom kept clear along the lifted way,
    /// `eye_of`). Out of his rival's door Oak's lab stands 2.4 behind him. FireRed's lab box, which nothing draws there, reached 0.2 into the
    /// open row in front of it and stopped the boom 1.3 from him, and the camera went 61 degrees down over him at 2.4 (the playtest's way-003
    /// still): he read as lying on the ground. Now the boom ends at Let's Go's own lab, his own place keeps the game's pitch, and the eye looks
    /// down on him at most 46 degrees, never under MIN_BOOM. Out of his own door and Oak's lab, which looked right, the view is the game's own
    /// and as it was. Where the kit's lab is drawn (no Let's Go scenery, or a map the scenery overlays) its box still holds the camera off.
    #[test]
    fn out_of_a_pallet_door_the_camera_keeps_a_framing_one_can_read() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("pallet");
        let below = |to: &str| m.warps.iter().find(|w| w.map == to).map(|w| Cell(w.at.0, w.at.1 + 1)).unwrap_or_else(|| panic!("Pallet Town's door into {to}"));
        let (rival, home, lab) = (below("rival_home"), below("home"), below("lab"));
        assert_eq!((rival, home, lab), (Cell(15, 8), Cell(6, 8), Cell(16, 14)));
        let cover = [
            "aaaaa606aa20008a8004aaa9",
            "aa8782026500003840019aaa",
            "7820000000000000000014aa",
            "9610000000000000000001aa",
            "aa400aaaaa0000aaaaa0019a",
            "aa600aaaaa0000aaaaa204aa",
            "a9100aaaaa2000aaaaa202aa",
            "aa10aaaaaa200aaaaaa2006a",
            "aa400222221000222221029a",
            "a910000000000000000005aa",
            "9000001220000aaaaa0002aa",
            "90000aaaaa002aaaaa000036",
            "4000000000002aaaaa00004a",
            "9200000000002aaaaa00009a",
            "a400000000000aaaaa00007a",
            "a10000000000000000000019",
            "4000000000000aaaa1000004",
            "300000000000002210000001",
            "90000000000000000000001a",
            "a6000000000000000000004a",
        ];
        let (w, h) = (m.width() as usize, m.height() as usize);
        assert_eq!((cover[0].len(), cover.len()), (w, h));
        // Oak's lab, the rival's house, RED's house.
        let lab_box = [12.222, 17.5, 10.396, 14.329];
        let pallet = |overlay: bool| {
            let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
            heights.cover = cover.iter().flat_map(|row| row.bytes().map(|b| if b == b'a' { 1. } else { f32::from(b - b'0') / 10. })).collect();
            heights.buildings = vec![lab_box, [13.504, 18.729, 4.346, 7.864], [4.511, 9.737, 4.346, 7.864]];
            heights.tops = vec![4.522, 4.2, 4.2];
            let mut scenery = models::Scenery::default();
            scenery.scenes.insert("pallet".into(), vec!["letsgo/pallet_0.glb".into()]);
            scenery.heights.insert("pallet".into(), heights);
            if overlay {
                scenery.overlay.insert("pallet".into());
            }
            scenery
        };
        let (scenery, overlaid) = (pallet(false), pallet(true));
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let head = |at: Cell| Vec3::new(at.0 as f32, 1.15, at.1 as f32);
        // The camera a shot's cut leaves: its pitch, its boom and its eye.
        let view = |scenery: &models::Scenery, letsgo: bool, at: Cell| {
            let (lifted, boom) = eased_view(&world, "pallet", scenery, letsgo, head(at), 0., 0.42, longest);
            let direction = boom_direction(0., lifted);
            let boom = boom.min(clear_boom_up_to(&world, "pallet", scenery, letsgo, head(at), direction, longest).max(MIN_BOOM));
            (lifted, boom, eye_of(head(at), direction, boom, |_, _| 0.))
        };
        // Out of the rival's door: at his own place the boom passes the open row and ends at Let's Go's lab, at the game's own pitch.
        let (pitch, boom) = clear_view(&world, "pallet", &scenery, true, head(rival), 0., 0.42, longest);
        assert_eq!(pitch, 0.42, "nothing drawn stands nearer than Let's Go's lab");
        assert!(boom >= MIN_BOOM && head(rival).z + boom * pitch.cos() < lab_box[2], "the boom {boom} ends before the lab's north wall");
        // The camera that shows him: whole, at most 46 degrees down, the eye out of every building.
        let (pitch, boom, eye) = view(&scenery, true, rival);
        assert!(pitch.to_degrees() <= 46. && boom >= MIN_BOOM, "out of the rival's door: pitch {} degrees, boom {boom}", pitch.to_degrees());
        let inside = |b: [f32; 4], top: f32| eye.x >= b[0] && eye.x <= b[1] && eye.z >= b[2] && eye.z <= b[3] && eye.y < top;
        assert!(!inside(lab_box, 4.522), "the eye {eye:?} is inside Oak's lab");
        // The fault, kept as the proof of the test: FireRed's lab box counted where Let's Go draws Pallet (as on a map the scenery overlays,
        // where the kit's lab is drawn) lifts the camera over him, steeper than 60 degrees.
        let (old, _, _) = view(&overlaid, true, rival);
        assert!(old.to_degrees() > 60., "with the lab box counted the camera goes over him: {} degrees", old.to_degrees());
        // Without Let's Go's scenery the kit's lab is drawn on its box, and its box still holds the camera off.
        let (kit, kit_boom, kit_eye) = view(&models::Scenery::default(), false, rival);
        assert!(kit > 0.42 && kit_boom >= MIN_BOOM && !(kit_eye.z >= 9.3 && kit_eye.z <= 12.7 && kit_eye.y < 3.9), "the kit's lab: {kit} {kit_boom} {kit_eye:?}");
        // Out of RED's own door and out of Oak's lab: the game's own view, the same as with the lab box counted.
        for at in [home, lab] {
            let (pitch, boom, _) = view(&scenery, true, at);
            assert!(pitch == 0.42 && (boom - longest).abs() < 1e-4, "{at:?}: pitch {pitch}, boom {boom}");
            let (was, was_boom, _) = view(&overlaid, true, at);
            assert_eq!((pitch, boom), (was, was_boom), "{at:?}: the view is as it was");
        }
    }

    /// Celadon City drawn from Let's Go's scenery, by the import's own measures (0.20.2's celadon_height.json: its ten building boxes with their
    /// roofs, and how much of each cell its things cover, in tenths, `a` whole, with the cells of celadon_walls.json bare, as the game reads it).
    fn celadon_scenery() -> models::Scenery {
        let cover = [
            "9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa8aa",
            "aa920aaaaaaaaaaaaaaaaaaaaaaa000000aaaaaaaaaaaaaaaaaaaaaaaaaa",
            "aaaa000000000000000000000000aaaaaaaaaaaaaa00000000000000a7a6",
            "aaa0000000000000000000000000aaaaaaaaaaaaaa00000000000000aaaa",
            "a58836820000000006935a5387a0aaaaaaaaaaaaaaaaaaaaaaaaaa00aaaa",
            "aaaaaaa6a00000001aa88aa8aaaaaaaaaaaaaaaaaa00000aaaaaaa00a6a6",
            "a5aa69a5aaaaaaaaa8a55a7aa84aaa5aaaaaa522100000000000aa00a8aa",
            "9a8aaaaaaaaaaaaaaaaaaaaaa05aaaaa5a675000000000000000aa00aaaa",
            "8aaaaaaaaaaaaaaaaaaaaaaa000aaaaaaa00000000aaaaaaaaa0aa00a8aa",
            "5aa8aaaaaaaaaaaaaaaaaaaa000aaaaaaaaaaaaaaaaaaaaaaaa0a0000aaa",
            "7aaaaaaaaaaaaaaaaaaaaaaa000aaaaaaaaaaaaaaaaaaaaaaaa0a6998988",
            "6aaa0000aaaaaaaaaaa50007000aaaaaaaaaaaaaaaaaaaaaaaa0aaaaaaaa",
            "9aaa0000aaaaaaaaaaa00000000122222100000051aaaaaaaaa000000000",
            "aaaa0000aaaaaaaaaaa00000000000000000000000000000000000000000",
            "aaaa0010aaaaaaaaaaa00000000000000000000000000000000000000000",
            "8a9a00000035311551000000000000000000000000000000000000000000",
            "aaaa000000000000000000000000000000000000000000000000aaaaaaaa",
            "aaaa000000000000000000000000000aaaaaaaaaaa0000000000a7a65a6a",
            "8aaa00000000000000000008aaaaaaaaaaaaaaaaaa000aaaaaaaaa8aaaaa",
            "aaaa00000000a8a00000000a200015aaaaaaaaaaaa000aaaaaaaaaa0aaaa",
            "aaaa00000003aa8000000000000000aaaaaaaaaaaa000aaaaaaaaa01aaa6",
            "aa8a00000001aa600000000a556561aaaaaaaaaaaa0000000000aa008aaa",
            "11000000000013000000000aaaaaa60aaaaaaaaaaa00000000000000aa8a",
            "00000000000000000000000aaaaaa5aaa0000000000000000000aa01aaaa",
            "0000000000000000000000002222210000000000000000000000aa01aaa5",
            "aaaaaaaa000000000000000000000000000000000000000000007a00aa8a",
            "aaaa555a00101001aaa00000000000000aaaaaaaaaaaaaaaaaa07a007aaa",
            "a8aaaaaaaaaaaaaaaaaa0000000000000aaaaaaaaaaaaaaaaaaa7a00aaa7",
            "a89aaaaaaaaaaaaaaaaaaaa0000000015aaaaaaaaaaaaaaaaaaaaa007aa5",
            "aaaaaaaaaaaaaaaaaaaaaaa800000002aa0aaaaaaaaaaaaaaaaaaa00aaaa",
            "aaaa0000aaaaaaa000000aa7000000003000020112222002222100009aa6",
            "aa6a00000000000000000aaa000000000000000000000000000000008aa6",
            "aaaa0000000000000000aaaa00000000000000000000000000000000a99a",
            "aaaa0000000000000000aaaa00000000000000000000000000000000aaa9",
            "aaaa0000000000000000a000aaaaaaaa7a7aaaaa0aaa7a7aaaa20000aaaa",
            "aaaa000000000000000000025aaaaaaaaaaaaaaa0aaa000000a00000aaa9",
            "a8aa00000000000000000001300000000000000000aa00000000000a6aa5",
            "a79a00000000000000000000000000000000000000aaaaaaaa0a00aa6aa9",
            "a6aa3a00000000000aaaaaaaaaaaaaaaaaaaaaaa00aaaaaaaaaaaaaa6aa9",
            "aaaaaaaaaaaaaaaaaaaaaaa7aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa8aa",
        ];
        let (w, h) = (cover[0].len(), cover.len());
        assert_eq!((w, h), (60, 40));
        let mut heights = models::Heights::new(1, w, h, vec![0.; w * h]);
        heights.cover = cover.iter().flat_map(|row| row.bytes().map(|b| if b == b'a' { 1. } else { f32::from(b - b'0') / 10. })).collect();
        heights.buildings = vec![
            [7.998, 18.337, 9.381, 14.893],
            [26.818, 33.183, 8.954, 11.804],
            [33.5, 41.45, 8.064, 11.064],
            [41.5, 50.6, 7.864, 12.004],
            [30.674, 41.076, 16.828, 22.213],
            [14.65, 18.55, 26.2, 29.2],
            [3.45, 7.35, 26.2, 29.2],
            [7.428, 14.572, 26.347, 30.608],
            [35.263, 51.244, 26.508, 29.786],
            [27.611, 41.311, 1.532, 5.951],
        ];
        heights.tops = vec![8.118, 5.152, 3.922, 3.922, 3.616, 4.42, 4.42, 4.508, 3.426, 5.532];
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("celadon".into(), vec!["letsgo/celadon_12.glb".into()]);
        scenery.heights.insert("celadon".into(), heights);
        scenery
    }

    /// The camera a shot's cut leaves RED one step out of a door of `map` (`animate`: the eased view, its boom kept clear along the lifted way,
    /// `eye_of`), at the game's own angle (south of him, looking north): its pitch, its boom and its eye.
    fn door_view(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, at: Cell) -> (f32, f32, Vec3) {
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let head = Vec3::new(at.0 as f32, 1.15, at.1 as f32);
        let (lifted, boom) = eased_view(world, map, scenery, true, head, 0., 0.42, longest);
        let direction = boom_direction(0., lifted);
        let boom = boom.min(clear_boom_up_to(world, map, scenery, true, head, direction, longest).max(MIN_BOOM));
        (lifted, boom, eye_of(head, direction, boom, |_, _| 0.))
    }

    /// BUG-6368a5ba (0.20.2 playtest, K09 way-005): out of Celadon's Game Corner RED stands at (34, 22), and the row behind him, (31..40, 23),
    /// is FireRed's fence. The import leaves its cells bare (celadon_walls.json: nothing it draws meets the walk there), so the game's own filler
    /// stands on them, the kit's fence, 0.77 high. Counted 3.6 high, as everything on a map with Let's Go's scenery was, it ended the boom 0.3
    /// behind him: the camera went 80 degrees down over him, his cap alone in the picture. The game's filler now stands its own height, as the
    /// kit's pieces do on a map the kit dresses: the boom passes over the fence and ends at the row across the street, where the fade ends,
    /// and the camera keeps the game's own pitch.
    #[test]
    fn out_of_celadon_s_game_corner_the_camera_passes_over_the_game_s_fence() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("celadon");
        let door = m.warps.iter().find(|w| w.map == "celadon_game_corner").map(|w| Cell(w.at.0, w.at.1 + 1)).expect("Celadon's door into the Game Corner");
        assert_eq!(door, Cell(34, 22));
        let scenery = celadon_scenery();
        let g = &scenery.heights["celadon"];
        // The cause: the cell behind him is the game's filler, a fence (no Let's Go thing covers it)...
        let filled = crate::world_fill::fillers(m, &|x, z| g.covered(x, z), false, &g.trees, false, 1);
        assert!(filled.iter().any(|(c, k)| *c == Cell(34, 23) && matches!(k, crate::world_fill::Filler::Fence { .. })), "(34, 23) is the game's fence");
        // ...and the game's own boom crosses it over the fence and under 3.6, nearer than MIN_BOOM: counted 3.6 high it ended the boom there.
        let into = 0.5 / 0.42_f32.cos();
        let over = 1.15 + into * 0.42_f32.sin();
        assert!(over > crate::world_fill::KIT_BLOCK_HIGH + 0.3 && over < 3.6 && into < MIN_BOOM, "the boom meets the fence's cell {into} out, {over} up");
        let head = Vec3::new(door.0 as f32, 1.15, door.1 as f32);
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let (pitch, boom) = clear_view(&world, "celadon", &scenery, true, head, 0., 0.42, longest);
        assert_eq!(pitch, 0.42, "nothing tall stands before the row across the street");
        // The boom passes the fence and the street and ends in the first cell of the row across it, (34, 26), where the fade ends.
        let reach = head.z + boom * pitch.cos();
        assert!(boom >= MIN_BOOM && boom < longest && reach > 25.5 && reach < 26.5, "the boom {boom} ends at the row across the street ({reach})");
        let (pitch, boom, eye) = door_view(&world, "celadon", &scenery, door);
        assert!(pitch == 0.42 && boom >= MIN_BOOM, "out of the Game Corner: pitch {} degrees, boom {boom}", pitch.to_degrees());
        assert!(!g.buildings.iter().any(|b| eye.x >= b[0] && eye.x <= b[1] && eye.z >= b[2] && eye.z <= b[3]), "the eye {eye:?} is in a building");
    }

    /// The doors of Celadon whose view nothing of the game's own stands in keep the game's own view: out of the Gym, (11, 31), nothing stands
    /// behind RED, and the boom is its whole 4.6; out of the Pokemon Center, (48, 12), under its eaves (D-862's own building), the game's own
    /// pitch, and the boom eased in only by the hedge six rows down, which Let's Go draws, past the fade, still counted 3.6 high.
    #[test]
    fn out_of_a_plain_celadon_door_the_camera_is_the_game_s_own() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("celadon");
        let below = |to: &str| m.warps.iter().find(|w| w.map == to).map(|w| Cell(w.at.0, w.at.1 + 1)).unwrap_or_else(|| panic!("Celadon's door into {to}"));
        let (gym, center) = (below("celadon_gym"), below("celadon_center"));
        assert_eq!((gym, center), (Cell(11, 31), Cell(48, 12)));
        let scenery = celadon_scenery();
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let (pitch, boom, _) = door_view(&world, "celadon", &scenery, gym);
        assert!(pitch == 0.42 && (boom - longest).abs() < 1e-4, "out of the Gym: pitch {pitch}, boom {boom}");
        let (pitch, boom, eye) = door_view(&world, "celadon", &scenery, center);
        assert!(pitch == 0.42 && boom > 4.3 && boom < longest, "out of the Pokemon Center: pitch {pitch}, boom {boom}");
        assert!(eye.z < 17.5, "the eye {eye:?} stays before the hedge");
    }

    /// D-861 (owner: "keep orbit everywhere"), a small built room: the gate house of Route 12 (Route12_NorthEntrance_1F), RED a few rows below
    /// the back wall, the camera turned north. The back wall stops no boom: the pitch stays the player's own and the boom its full 4.6
    /// (without Let's Go's room, the old rule lifted the camera over the wall); the full-height wall runs between the eye and him are cut
    /// away (`cut_walls` over the game's own footprints, `cut_footprints`), all of them on the back rows, and the others are not.
    #[test]
    fn a_small_rooms_back_wall_is_cut_away_and_the_orbit_stays() {
        use firered_native_prototype::rooms;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.maps.iter().find(|m| m.source == "Route12_NorthEntrance_1F").expect("the Route 12 gate house");
        assert!(rooms::built(m), "the gate house is a built room");
        let plan = rooms::plan(m);
        let first_row = plan.floor.iter().map(|c| c.1).min().unwrap();
        let mut row: Vec<Cell> = plan.floor.iter().copied().filter(|c| c.1 == first_row + 2).collect();
        // A column whose cell on the first floor row is wall: the door's column has no wall there for the old rule to lift over.
        row.retain(|c| !m.terrain_walkable(Cell(c.0, first_row)));
        row.sort_by_key(|c| c.0);
        let at = row[row.len() / 2];
        let target = Vec3::new(at.0 as f32, 1.15, at.1 as f32);
        let north = std::f32::consts::PI;
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let scenery = models::Scenery::default();
        // Not drawn from Let's Go's things: the back wall is solid, the camera goes overhead (the old way).
        let (old_pitch, _) = clear_view(&world, &m.id, &scenery, false, target, north, 0.42, longest);
        assert!(old_pitch > 0.42, "without the room's cut the wall lifts the camera: {old_pitch}");
        // Built in Let's Go's things: orbit and pitch stay.
        let (pitch, boom) = clear_view(&world, &m.id, &scenery, true, target, north, 0.42, longest);
        assert_eq!((pitch, boom), (0.42, longest), "the pitch and the boom stay");
        let eye = target + boom_direction(north, pitch) * boom;
        let walls: Vec<rooms::Rect> = cut_footprints(m, &plan).iter().map(|f| f.0).collect();
        let cut = cut_walls(&walls, eye, target);
        let crossed: Vec<&rooms::Rect> = walls.iter().zip(&cut).filter(|(_, c)| **c).map(|(r, _)| r).collect();
        assert!(!crossed.is_empty(), "the eye {eye:?} is behind the back wall: the line to RED crosses it");
        assert!(crossed.iter().all(|r| r.hi[1] <= first_row as f32 + 0.5), "only wall on the back rows is crossed: {crossed:?}");
        assert!(cut.iter().any(|c| !c), "the wall off the line stays");
    }

    /// The cut's test on a made-up plan: a wall the segment from the eye to the head crosses is cut, and so is one between them beside the
    /// line, within CUT_REACH of it where the line meets its row (as a run beside a doorway the line goes through); one far beside the line,
    /// one behind the head, one behind the eye and one the line only runs along (a side wall, the eye and the head on the same side) are not.
    /// BUG-eb16ea34: the S.S. Anne's cabin (its north and south blocks and its body) is cut like a built room's walls: RED in the doorway, the
    /// south block goes for a camera south of him, the body for one east of him.
    #[test]
    fn the_decks_cabin_boxes_are_cut_between_the_eye_and_red() {
        let r = |x0: f32, z0: f32, x1: f32, z1: f32| firered_native_prototype::rooms::Rect { lo: [x0, z0], hi: [x1, z1] };
        let boxes = [r(15.5, 4.5, 16.5, 7.5), r(15.5, 9.5, 16.5, 12.5), r(16.5, 4.5, 53.5, 12.5)];
        let head = Vec3::new(16., 1.15, 9.);
        assert_eq!(cut_walls(&boxes, Vec3::new(16., 3., 13.2), head), vec![false, true, false]);
        assert!(cut_walls(&boxes, Vec3::new(18.2, 3., 9.), head)[2], "the body is cut");
    }

    #[test]
    fn the_cut_takes_the_walls_between_the_eye_and_red() {
        use firered_native_prototype::rooms::Rect;
        let wall = |x: f32, z: f32| Rect { lo: [x - 0.5, z - 0.1], hi: [x + 0.5, z + 0.1] };
        let side = |x: f32, z0: f32, z1: f32| Rect { lo: [x - 0.1, z0], hi: [x + 0.1, z1] };
        let (eye, head) = (Vec3::new(5., 3., -4.), Vec3::new(5., 1.15, 4.));
        let walls = [wall(5., 0.), wall(6.8, 0.), wall(5., 6.), wall(5., -6.), wall(4.6, 1.), wall(9., 0.), side(3.5, -6., 6.)];
        assert_eq!(cut_walls(&walls, eye, head), vec![true, true, false, false, true, false, false]);
        assert!(6.8 - 0.5 - 5. < CUT_REACH && 9. - 0.5 - 5. > CUT_REACH);
    }

    /// silph-7f-arrival-hidden: Silph Co. 7F, RED at (5,8), the eye behind him to the south. The machine drawn in front of him is the fill's, at (5,10)
    /// and (5,11); it had no cut box at all (the only box in the log was the machine's own piece, cells 1 to 3, beside the line).
    #[test]
    fn a_fill_piece_between_the_eye_and_red_is_cut() {
        use firered_native_prototype::rooms::Side;
        let (eye, head) = (Vec3::new(5., 3.36, 12.04), Vec3::new(5., 1.15, 8.));
        let size = Vec3::new(3.1, 1.94, 2.56);
        let scale = fill_copies(1.55, 1.28, size, false).expect("a run the piece is laid on, at half its size")[0].1;
        let cuts: Vec<_> = [10., 11.].iter().filter_map(|&z| fill_cut(Vec3::new(5., 0., z), Side::East, size, scale)).collect();
        let boxes: Vec<_> = cuts.iter().map(|c| (c.rect, c.top)).collect();
        assert_eq!(cut_pieces(&boxes, &[false; 2], eye, head), vec![true, false], "the near one hides him; the line passes over the far one");
        assert!(fill_cut(Vec3::new(5., 0., 10.), Side::East, Vec3::new(1., 0.65, 1.), Vec3::ONE).is_none(), "a counter lower than his chest stays");
    }

    /// celadon-rooms-2: furniture higher than RED's chest that stands between the eye and him is cut, as the walls are. Celadon condo 3F: RED at
    /// (3, 10), the eye 2.4 behind him over a cupboard 1.7 high (cells 3,12 and 3,13); the desks at 0.65 are lower than his chest.
    #[test]
    fn the_cut_takes_furniture_higher_than_his_chest() {
        use firered_native_prototype::rooms::Rect;
        let (eye, head) = (Vec3::new(3., 1.86, 12.29), Vec3::new(3., 1.15, 10.));
        let cupboard = Rect { lo: [2.5, 11.5], hi: [3.5, 13.5] };
        let desk = Rect { lo: [2.5, 11.0], hi: [3.5, 12.0] };
        let beside = Rect { lo: [6.0, 11.5], hi: [7.0, 13.5] };
        let behind = Rect { lo: [2.5, 6.0], hi: [3.5, 7.0] };
        let got = cut_pieces(&[(cupboard, 1.7), (desk, 0.65), (beside, 1.7), (behind, 1.7)], &[false; 4], eye, head);
        assert_eq!(got, vec![true, false, false, false], "the cupboard under the eye, not a low desk, not one off the line, not one behind him");
    }

    /// celadon-rooms-2: how many built rooms have a piece higher than RED's chest on the camera's side of a walked cell. Over the game's own plans
    /// (`rooms::plan`) and the heights of the pieces Setup made (rooms.json: set FIRERED_ROOMS_JSON to its path; without it the count is not made).
    /// RED on each walked cell, the eye 2.4 behind him on each of the four sides and 1.86 up, as in Celadon condo 3F.
    #[test]
    fn rooms_with_a_piece_higher_than_his_chest_on_the_cameras_side_of_a_walked_cell() {
        use firered_native_prototype::rooms::{self, Class};
        let Some(path) = std::env::var_os("FIRERED_ROOMS_JSON") else {
            eprintln!("FIRERED_ROOMS_JSON is not set: the rooms' piece heights are made by Setup; nothing counted");
            return;
        };
        let made: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut hit: Vec<String> = Vec::new();
        let mut rooms_seen = 0;
        for m in world.maps.iter().filter(|m| m.indoor && rooms::built(m)) {
            let Some(room) = made["rooms"].get(m.source.as_str()) else { continue };
            rooms_seen += 1;
            let plan = rooms::plan(m);
            let top_of = |kind: &str| room["pieces"][kind]["y"][1].as_f64().unwrap_or(0.) as f32;
            let tall: Vec<(rooms::Rect, f32)> = plan.pieces.iter().filter(|p| p.class == Class::Piece).map(|p| (p.rect, top_of(&p.kind))).filter(|(_, t)| *t > CHEST).collect();
            if tall.is_empty() {
                continue;
            }
            let blocked: Vec<Cell> = plan.pieces.iter().filter(|p| p.class == Class::Piece).flat_map(|p| p.cells.clone()).collect();
            let walked = plan.floor.iter().filter(|c| !blocked.contains(c));
            let mut found = false;
            'cells: for c in walked {
                let head = Vec3::new(c.0 as f32, 1.15, c.1 as f32);
                for (dx, dz) in [(0., 2.4), (0., -2.4), (2.4, 0.), (-2.4, 0.)] {
                    let eye = Vec3::new(head.x + dx, 1.86, head.z + dz);
                    if cut_pieces(&tall, &vec![false; tall.len()], eye, head).contains(&true) {
                        found = true;
                        break 'cells;
                    }
                }
            }
            if found {
                hit.push(m.id.clone());
            }
        }
        eprintln!("{} of {} built rooms have such a piece: {hit:?}", hit.len(), rooms_seen);
        assert!(hit.iter().any(|id| id == "celadon_condo_3f"), "Celadon condo 3F, the room the rule is made for");
    }

    /// elevator-door-cut: Rocket Hideout B2F, RED at (25, 16), the eye at (29.2, 3.03, 16): the elevator door's car (cells 27 to 29, 15 and 16, 2.31 high) stands
    /// between the lens and him and is cut; a notice or a window hung on a wall (a few hundredths deep) is no piece for the cut, a shutter's box is.
    #[test]
    fn a_hung_thing_that_stands_out_of_its_wall_is_cut_like_a_piece() {
        use firered_native_prototype::rooms::Rect;
        let door = Rect { lo: [26.5, 14.5], hi: [29.5, 16.5] };
        let (eye, head) = (Vec3::new(29.2, 3.03, 16.), Vec3::new(25., 1.15, 16.));
        assert_eq!(cut_pieces(&[(door, 2.31)], &[false], eye, head), vec![true], "the door's car hides RED whole");
        assert!(stands_out_of_its_wall(2.05) && stands_out_of_its_wall(0.5), "an elevator door's car and a shutter's box");
        assert!(!stands_out_of_its_wall(0.2) && !stands_out_of_its_wall(0.03) && !stands_out_of_its_wall(0.0), "a window, a notice, a picture");
    }

    /// celadon-rooms-2: RED in an aisle between two tall shelves (their sides 0.5 from his middle), the eye 2.4 to 4.6 behind him, turned 0 to 3 degrees: neither
    /// shelf is cut, they hide nothing; and a piece at the edge of the line does not change twice for a step of 0.05 there and back.
    #[test]
    fn a_shelf_beside_him_is_not_cut_and_a_piece_at_the_edge_does_not_blink() {
        use firered_native_prototype::rooms::Rect;
        let head = Vec3::new(5., 1.15, 5.);
        let left = Rect { lo: [3.5, 4.0], hi: [4.5, 10.] };
        let right = Rect { lo: [5.5, 4.0], hi: [6.5, 10.] };
        for dist in [2.4f32, 3.5, 4.6] {
            for deg in [0f32, 1., 2., 3.] {
                let eye = Vec3::new(head.x + dist * deg.to_radians().sin(), 1.86, head.z + dist * deg.to_radians().cos());
                assert_eq!(cut_pieces(&[(left, 1.7), (right, 1.7)], &[false, false], eye, head), vec![false, false], "boom {dist}, turned {deg}");
            }
        }
        // a piece whose edge the line crosses: the eye is moved sideways 0.05 at a time and back; the line goes into the outline grown by 0.25 at x 5.75 and the piece stays hidden until it is clear of the outline grown by 0.4
        let piece = Rect { lo: [6.0, 6.0], hi: [7.0, 8.0] };
        let eye_at = |x: f32| Vec3::new(x, 1.86, 7.4);
        let mut state = [false];
        let mut changes = 0;
        for x in [5.7f32, 5.78, 5.72, 5.78, 5.72, 5.7] {
            let now = cut_pieces(&[(piece, 2.4)], &state, eye_at(x), head)[0];      // a tall unit: the line is under its top where it leaves the outline
            changes += (now != state[0]) as usize;
            state = [now];
        }
        assert!(changes == 1 && state[0], "{changes} changes for a step there and back (it goes once and stays)");
    }

    /// celadon-rooms-2: what stands inside a tall piece's outline (a plant on a cupboard) rides with it.
    #[test]
    fn a_thing_on_a_cupboard_goes_with_the_cupboard() {
        use firered_native_prototype::rooms::Rect;
        let cupboard = Rect { lo: [2.5, 11.5], hi: [3.5, 13.5] };
        assert_eq!(ride_with(&[cupboard], &[[3.0, 12.0], [3.0, 10.0], [6.0, 12.]]), vec![Some(0), None, None]);
    }

    /// What a built room hides while it stands between the eye and RED, as `spawn_room` marks it (`CutWall`): each full-height wall run
    /// (rooms::cut_runs) and the pane of each way out in a full-height wall, with how high each stands.
    fn cut_footprints(m: &firered_native_prototype::Map, plan: &firered_native_prototype::rooms::Plan) -> Vec<(firered_native_prototype::rooms::Rect, f32)> {
        use firered_native_prototype::rooms;
        let drawn = rooms::standing_walls(m, rooms::drawn_walls(m, plan)).0;
        rooms::cut_runs(&drawn)
            .into_iter()
            .map(|(r, _)| (r, rooms::WALL_HIGH))
            .chain(rooms::near_wall_runs(m, plan, &drawn).into_iter().map(|r| (r, rooms::WALL_HIGH)))
            .chain(exit_panes(plan).into_iter().filter(|(o, _, _)| rooms::in_full_height_wall(plan, *o)).map(|(_, at, size)| (footprint(at, size), at.y + size.y / 2.)))
            .collect()
    }

    /// Whether the segment from `eye` to `p` passes through one of `standing` (a footprint on the floor and how high it stands) under its top.
    fn hidden_by(standing: &[(firered_native_prototype::rooms::Rect, f32)], eye: Vec3, p: Vec3) -> bool {
        standing.iter().any(|(r, top)| {
            let (from, to) = ([eye.x, eye.z], [p.x, p.z]);
            let (mut lo, mut hi) = (0f32, 1f32);
            for axis in 0..2 {
                let d = to[axis] - from[axis];
                if d.abs() < 1e-6 {
                    if from[axis] <= r.lo[axis] || from[axis] >= r.hi[axis] {
                        return false;
                    }
                    continue;
                }
                let (a, b) = ((r.lo[axis] - from[axis]) / d, (r.hi[axis] - from[axis]) / d);
                lo = lo.max(a.min(b));
                hi = hi.min(a.max(b));
            }
            lo < hi && (eye.y + (p.y - eye.y) * lo).min(eye.y + (p.y - eye.y) * hi) < *top
        })
    }

    /// The camera a cut leaves RED at `at` of an indoor map with the camera turned to `angle` (`animate`: the eased view, its boom kept clear
    /// along the lifted way, `eye_of`): its pitch, its eye and his head.
    fn room_view(world: &firered_native_prototype::World, map: &str, at: Cell, angle: f32) -> (f32, Vec3, Vec3) {
        let scenery = models::Scenery::default();
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let head = Vec3::new(at.0 as f32, 1.15, at.1 as f32);
        let (lifted, boom) = eased_view(world, map, &scenery, true, head, angle, 0.42, longest);
        let direction = boom_direction(angle, lifted);
        let boom = boom.min(clear_boom_up_to(world, map, &scenery, true, head, direction, longest).max(MIN_BOOM));
        (lifted, eye_of(head, direction, boom, |_, _| 0.), head)
    }

    /// A rule of the cut: which of the footprints go, for the eye and RED's head.
    type Cut = fn(&[firered_native_prototype::rooms::Rect], Vec3, Vec3) -> Vec<bool>;
    /// The cut before BUG-2eaf883f: what the line from the eye to his head crosses, and nothing else.
    fn line_only(walls: &[firered_native_prototype::rooms::Rect], eye: Vec3, head: Vec3) -> Vec<bool> {
        walls.iter().map(|r| segment_crosses(r, [eye.x, eye.z], [head.x, head.z])).collect()
    }

    /// The points in the picture that what stands after the cut hides from the eye: RED's head and feet, and the middle (0.6 up) of each
    /// floor cell within `reach` of him that he himself sees from his own place (no full-height wall between). `footprints` are what the room
    /// marks for the cut; those `cut` takes are cut (the game's `cut_walls`, or `line_only`, the old rule), the rest stand.
    fn hidden_round_red(m: &firered_native_prototype::Map, plan: &firered_native_prototype::rooms::Plan, footprints: &[(firered_native_prototype::rooms::Rect, f32)], eye: Vec3, head: Vec3, reach: i32, cut: Cut) -> Vec<Vec3> {
        let rects: Vec<_> = footprints.iter().map(|f| f.0).collect();
        let standing: Vec<_> = footprints.iter().zip(cut(&rects, eye, head)).filter(|(_, cut)| !cut).map(|(f, _)| *f).collect();
        let walls: Vec<_> = firered_native_prototype::rooms::standing_walls(m, firered_native_prototype::rooms::drawn_walls(m, plan)).0.iter().filter(|b| b.height == firered_native_prototype::rooms::WALL_HIGH).map(|b| (b.rect, b.height)).collect();
        let middle = Vec3::new(head.x, 0.6, head.z);
        let camera = Transform::from_translation(eye).looking_at(head, Vec3::Y);
        let at = Cell(head.x.round() as i32, head.z.round() as i32);
        let mut points = vec![head, Vec3::new(head.x, 0.1, head.z)];
        points.extend(
            plan.floor.iter().filter(|c| (c.0 - at.0).abs() <= reach && (c.1 - at.1).abs() <= reach).map(|c| Vec3::new(c.0 as f32, 0.6, c.1 as f32)).filter(|p| !hidden_by(&walls, middle, *p)),
        );
        points.into_iter().filter(|p| in_picture(&camera, *p) && hidden_by(&standing, eye, *p)).collect()
    }

    /// nurse-dark-frame (BUG-a6e672b4): the Cerulean Center's monitor is the kit's frame shrunk along the wall (4.18 wide on two cells) and not in depth.
    /// Its back stands on the wall's face; moved off it by the width's scale it sank into the wall, and the dark screen set at its back with it.
    #[test]
    fn a_wall_piece_shrunk_along_the_wall_keeps_its_back_on_the_walls_face() {
        let (depth, scale) = (0.204, Vec3::new(0.75, 1., 1.));
        let back = off_the_wall(depth, scale) - depth * scale.z / 2.;
        assert!(back.abs() < 1e-6, "its back stands {back} off the face");
    }

    /// The four ways the map tour turns the camera (ride_smoke's VIEWS n, e, s, w: the camera south, east, north and west of RED).
    const TOUR_ANGLES: [(&str, f32); 4] = [("n", 0.), ("e", std::f32::consts::FRAC_PI_2), ("s", std::f32::consts::PI), ("w", 3. * std::f32::consts::FRAC_PI_2)];

    /// review-1700 M3: with the camera south of him, no near-wall part left standing hides a floor cell from the eye, wherever in any room RED stands.
    #[test]
    fn a_near_wall_hides_no_floor_from_any_cell_he_stands_on() {
        use firered_native_prototype::rooms;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut hiding = Vec::new();
        for m in world.maps.iter().filter(|m| rooms::built(m)) {
            let plan = rooms::plan(m);
            let runs = rooms::near_wall_runs(m, &plan, &rooms::standing_walls(m, rooms::drawn_walls(m, &plan)).0);
            if runs.is_empty() {
                continue;
            }
            let (_, eye, head) = room_view(&world, &m.id, m.spawn, 0.);
            let off = eye - head;
            let mut most = 0;
            for red in &plan.floor {
                let head = Vec3::new(red.0 as f32, head.y, red.1 as f32);
                let eye = head + off;
                let standing: Vec<_> = runs.iter().filter(|r| !super::near_wall_cut(eye, head)).map(|r| (*r, rooms::WALL_HIGH)).collect();
                most = most.max(plan.floor.iter().filter(|c| hidden_by(&standing, eye, Vec3::new(c.0 as f32, 0.6, c.1 as f32))).count());
            }
            if most > 0 {
                hiding.push((m.source.clone(), most));
            }
        }
        assert!(hiding.is_empty(), "{} rooms where a near wall hides floor: {hiding:?}", hiding.len());
    }

    /// BUG-2eaf883f, BUG-4d402d6b and BUG-ded6b030 (the 12-09 map tour): turned to a wall, the camera keeps its orbit (D-861) and stands past
    /// that wall, and the picture was one wall face: the Cerulean Center's 2F and the Copycat's house turned west (the tour's "w"), the Safari
    /// Zone's gate turned to look south over RED from past its back wall (the tour's "s"). The wall is cut away a whole run at a time
    /// (rooms::cut_runs): at their spawns, turned each of the tour's four ways, the eye keeps the game's pitch and RED and the floor round him
    /// are in sight; turned to that wall, the run cut is the whole wall. Cut a cell at a time (the old rule), the wall either side of the one
    /// cell the line met hid the floor beside him.
    #[test]
    fn turned_to_a_wall_the_whole_wall_is_cut_and_the_room_is_in_sight() {
        use firered_native_prototype::rooms;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (source, spawn, way) in [("CeruleanCity_PokemonCenter_2F", Cell(1, 7), 3), ("SaffronCity_CopycatsHouse_1F", Cell(3, 7), 3), ("FuchsiaCity_SafariZone_Entrance", Cell(4, 2), 2)] {
            let m = world.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("{source}"));
            assert!(rooms::built(m) && m.spawn == spawn, "{source}: a built room, RED at {spawn:?}");
            let plan = rooms::plan(m);
            let footprints = cut_footprints(m, &plan);
            for (name, angle) in TOUR_ANGLES {
                let (pitch, eye, head) = room_view(&world, &m.id, spawn, angle);
                assert_eq!(pitch, 0.42, "{source} {name}: the orbit and the pitch stay");
                let hidden = hidden_round_red(m, &plan, &footprints, eye, head, 2, cut_walls);
                assert!(hidden.is_empty(), "{source} {name}: the eye {eye:?} has walls left standing over {hidden:?}");
            }
            // Turned to that wall the eye stands past it, and the run the line crosses is the whole wall, not a cell of it.
            let (name, angle) = TOUR_ANGLES[way];
            let (_, eye, head) = room_view(&world, &m.id, spawn, angle);
            let rects: Vec<_> = footprints.iter().map(|f| f.0).collect();
            let cut: Vec<_> = rects.iter().zip(cut_walls(&rects, eye, head)).filter(|(_, c)| *c).map(|(r, _)| *r).collect();
            assert!(
                cut.iter().any(|r| r.size()[0].max(r.size()[1]) >= 5. && (0..2).any(|k| (eye[2 * k] < r.lo[k]) != (head[2 * k] < r.lo[k]))),
                "{source} {name}: the eye {eye:?} past a whole wall, cut {cut:?}"
            );
            // The proof: cut a cell at a time where the line meets it (the old rule), the wall left either side hides the floor beside him.
            let cells: Vec<_> = rooms::drawn_walls(m, &plan).iter().filter(|b| b.height == rooms::WALL_HIGH).map(|b| (b.rect, b.height)).collect();
            assert!(!hidden_round_red(m, &plan, &cells, eye, head, 2, line_only).is_empty(), "{source} {name}: a cell at a time the wall hides the floor beside him");
        }
    }

    /// The pane of light across a way out (D-562) that stands in a full-height wall, the gate house of Route 7 (its west ways out through the
    /// side wall): RED on the mat inside the middle one, the camera turned west, past the wall. The pane is cut with the wall: left standing,
    /// it is a glowing sheet over his feet.
    #[test]
    fn a_way_out_s_light_in_a_cut_wall_goes_with_it() {
        use firered_native_prototype::rooms;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.maps.iter().find(|m| m.source == "Route7_EastEntrance").expect("the Route 7 gate house");
        let plan = rooms::plan(m);
        let mut west: Vec<_> = exit_panes(&plan).into_iter().filter(|(o, _, _)| o.0 == 0 && rooms::in_full_height_wall(&plan, *o)).collect();
        west.sort_by_key(|(o, _, _)| o.1);
        assert_eq!(west.len(), 3, "the gate's three ways out west: {west:?}");
        let (o, at, size) = west[1];
        let mat = Cell(o.0 + 1, o.1);
        assert!(plan.floor.contains(&mat), "{mat:?} is the floor inside the way out");
        let (pitch, eye, head) = room_view(&world, &m.id, mat, TOUR_ANGLES[3].1);
        assert!(pitch == 0.42 && eye.x < at.x, "the eye {eye:?} stands past the west wall, the orbit kept ({pitch})");
        let footprints = cut_footprints(m, &plan);
        let rects: Vec<_> = footprints.iter().map(|f| f.0).collect();
        let pane = footprint(at, size);
        assert!(rects.iter().zip(cut_walls(&rects, eye, head)).any(|(r, c)| c && *r == pane), "the pane is cut");
        let hidden = hidden_round_red(m, &plan, &footprints, eye, head, 2, cut_walls);
        assert!(hidden.is_empty(), "the eye {eye:?} has things left standing over {hidden:?}");
        // The proof: left standing, the pane covers his feet.
        assert!(hidden_by(&[(pane, at.y + size.y / 2.)], eye, Vec3::new(head.x, 0.1, head.z)), "the pane stands between the eye and his feet");
    }

    /// Every built room, RED where one comes in (the map's spawn and the cell of each of its warps one stands on), the camera turned each
    /// of the tour's four ways: the orbit keeps the game's pitch, and nothing the room cuts is left standing over RED or the floor next to
    /// him that he sees from his own place.
    #[test]
    fn coming_into_any_built_room_the_camera_sees_red_whichever_way_it_is_turned() {
        use firered_native_prototype::rooms;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (mut rooms_seen, mut views, mut faults) = (0, 0, Vec::new());
        for m in world.maps.iter().filter(|m| rooms::built(m)) {
            rooms_seen += 1;
            let plan = rooms::plan(m);
            let footprints = cut_footprints(m, &plan);
            let mut places: Vec<Cell> = std::iter::once(m.spawn).chain(m.warps.iter().map(|w| w.at)).filter(|c| plan.floor.contains(c)).collect();
            places.sort_by_key(|c| (c.1, c.0));
            places.dedup();
            for at in places {
                for (name, angle) in TOUR_ANGLES {
                    let (_, eye, head) = room_view(&world, &m.id, at, angle);
                    views += 1;
                    let hidden = hidden_round_red(m, &plan, &footprints, eye, head, 1, cut_walls);
                    if !hidden.is_empty() {
                        // What hides each point: the footprints left standing between the eye and it.
                        let rects: Vec<_> = footprints.iter().map(|f| f.0).collect();
                        let cut = cut_walls(&rects, eye, head);
                        let by: Vec<_> = footprints.iter().zip(&cut).filter(|(f, c)| !**c && hidden.iter().any(|p| hidden_by(&[**f], eye, *p))).map(|(f, _)| f.0).collect();
                        faults.push(format!("{} {at:?} {name}: {hidden:?}, the eye {eye:?}, behind {by:?}", m.source));
                    }
                }
            }
        }
        assert!(rooms_seen >= 200 && views >= 4 * rooms_seen, "{rooms_seen} built rooms, {views} views");
        assert!(faults.is_empty(), "{} of {views} views have the room's cut walls left standing over RED:\n{}", faults.len(), faults.join("\n"));
    }

    /// A trainer who walks up to RED from straight ahead (or comes from behind him) stands in the camera's line of sight and is hidden behind him, through the walk-up and the talk:
    /// the camera is turned about the pair until the line between them is 65 degrees or more off its view; a trainer who already shows beside him changes nothing.
    #[test]
    fn a_trainer_in_reds_line_of_sight_is_turned_out_of_it_and_one_beside_him_is_left() {
        let red = [10_f32, 10.];
        let off_the_line = |angle: f32, trainer: [f32; 2]| {
            let view = (-angle.sin(), -angle.cos());
            let axis = (trainer[0] - red[0], trainer[1] - red[1]);
            ((axis.0 * view.0 + axis.1 * view.1) / axis.0.hypot(axis.1)).abs().acos().to_degrees()
        };
        for angle in [0_f32, 1.0, -2.2] {
            let view = (-angle.sin(), -angle.cos());
            for (name, trainer) in [("ahead", [red[0] + 2. * view.0, red[1] + 2. * view.1]), ("behind", [red[0] - 2. * view.0, red[1] - 2. * view.1]), ("nearly ahead", [red[0] + 2. * view.0 + 0.5 * view.1, red[1] + 2. * view.1 - 0.5 * view.0])] {
                let turn = pair_turn(angle, red, trainer);
                assert!(turn != 0., "angle {angle}, {name}: the camera is turned");
                assert!(turn.abs() <= std::f32::consts::FRAC_PI_2 + 1e-3, "angle {angle}, {name}: at most a quarter circle");
                assert!(off_the_line(angle + turn, trainer) >= 65. - 0.6, "angle {angle}, {name}: turned off the line ({})", off_the_line(angle + turn, trainer));
            }
            let beside = [red[0] + 2. * view.1, red[1] - 2. * view.0];
            assert_eq!(pair_turn(angle, red, beside), 0., "angle {angle}: one beside him is left");
        }
        assert_eq!(pair_turn(0., red, red), 0., "no line between two at one place");
    }
    /// A trainer's sighting on ground that stands above FireRed's flat height (Route 3 is lifted by Let's Go's terrain) and on a flat map:
    /// at every step of the trainer's walk to RED the camera (the sighting's goal, clear_view, eye_of: the walking camera's own path)
    /// stays above the drawn ground under it, and both heads are in the picture.
    #[test]
    fn a_sighting_keeps_the_camera_above_the_ground_with_red_and_the_trainer_in_view() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (map, level) in [("route3", 4.5_f32), ("route1", 0.)] {
            let m = world.map(map);
            let mut scenery = models::Scenery::default();
            scenery.bases.insert(map.to_string(), level);
            let ground = |x: f32, z: f32| scenery.ground(true, map, x, z);
            let red_at = (0..m.height() as i32).flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z))).find(|c| m.terrain_walkable(*c) && m.terrain_walkable(Cell(c.0, c.1 - 4)) && c.1 > 6).unwrap();
            let red_feet = Vec3::new(red_at.0 as f32, ground(red_at.0 as f32, red_at.1 as f32), red_at.1 as f32);
            let red = red_feet + Vec3::Y * 1.15;
            for step in 0..=8 {
                let trainer_at = [red_at.0 as f32, red_at.1 as f32 - 4. + step as f32 * 0.5];
                let trainer = head_of(&scenery, true, map, trainer_at);
                assert!(trainer.y >= ground(trainer_at[0], trainer_at[1]) + 1.1, "{map}: the trainer's head aims into the ground");
                let goal = sighting_goal(red, trainer);
                let (lifted, boom) = clear_view(&world, map, &scenery, true, goal, 0., 0.42, 4.6);
                let eye = eye_of(goal, boom_direction(0., lifted), boom, ground);
                assert!(eye.y >= ground(eye.x, eye.z) + 0.6 - 1e-3, "{map} step {step}: the eye {eye:?} is under the ground");
                let camera = Transform::from_translation(eye).looking_at(goal, Vec3::Y);
                assert!(in_picture(&camera, red) && in_picture(&camera, trainer), "{map} step {step}: RED or the trainer is out of the picture (eye {eye:?}, goal {goal:?})");
            }
        }
    }
    /// Area-change stutter, the walk a player takes: from Pallet Town up over its border into Route 1 by the game's own steps. The
    /// border fill's trees the player had before the border are the trees the map beyond wants too (a tree is the owner map's own
    /// cell), so the crossing frame makes at most a frame's budget of them (each is a scene the scene spawner makes in that frame:
    /// the 21-30 ms of the measured notes), the rest follow over the next frames nearest first, and the end state is exactly the
    /// trees wanted. Without keeping, every wanted tree was made in the crossing frame.
    #[test]
    fn a_border_walk_makes_at_most_a_frames_budget_of_trees_and_the_rest_follow() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scene = AssetId::<Scene>::default();
        let wanted = |map: &str| -> Vec<(TreeKey, Vec3)> {
            let (maps, around) = in_view(&world, map);
            let drawn: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
            super::world_fill::border_cells(&world, &drawn, &around, &|_| false, 3)
                .into_iter()
                .filter(|cell| cell.tree.is_some())
                .map(|cell| {
                    let id = around[cell.owner].0.as_str();
                    ((map_tag(id), cell.local.0, cell.local.1, scene), Vec3::new(cell.at.0 as f32 + 0.5, 0., cell.at.1 as f32 + 0.5))
                })
                .collect()
        };
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        game.position = Cell(12, 4);
        let before = wanted("pallet");
        let mut held: Vec<TreeKey> = before.iter().map(|w| w.0).collect();
        let up = firered_native_prototype::Input { direction: Some(Cell(0, -1)), run: false, interact: false };
        for _ in 0..600 {
            if game.map != "pallet" {
                break;
            }
            game.tick(&world, up);
        }
        assert_eq!(game.map, "route1", "the walk crosses the border");
        let after = wanted(&game.map);
        let here = Vec3::new(game.position.0 as f32, 0., game.position.1 as f32);
        let plan = tree_plan(&held, &after, here, TREES_PER_FRAME);
        assert!(after.len() > 4 * TREES_PER_FRAME, "Route 1 has a fill of trees worth keeping: {}", after.len());
        assert!(plan.make.len() <= TREES_PER_FRAME, "the crossing frame makes {} trees", plan.make.len());
        assert!(plan.keep.len() > after.len() / 4, "trees kept {} of {} wanted", plan.keep.len(), after.len());
        eprintln!("border trees: {} wanted at Pallet Town, {} wanted on Route 1; at the crossing {} kept, {} made now (without keeping: {})", before.len(), after.len(), plan.keep.len(), plan.make.len(), after.len());
        // The frames after the crossing: apply the plan until every wanted tree stands.
        let mut frames = 0;
        let mut plan = plan;
        loop {
            let mut next: Vec<TreeKey> = plan.keep.iter().map(|(n, _)| held[*n]).collect();
            next.extend(plan.make.iter().map(|i| after[*i].0));
            held = next;
            frames += 1;
            if plan.done {
                break;
            }
            plan = tree_plan(&held, &after, here, TREES_PER_FRAME);
            assert!(plan.make.len() <= TREES_PER_FRAME && frames < 2000);
        }
        let mut have = held.clone();
        let mut want: Vec<TreeKey> = after.iter().map(|w| w.0).collect();
        have.sort_by_key(|k| (k.0, k.1, k.2));
        want.sort_by_key(|k| (k.0, k.1, k.2));
        eprintln!("border trees: all stand after {frames} frames");
        assert_eq!(have, want, "after {frames} frames exactly the wanted trees stand");
    }

    /// The reviewer's fault in #433: `build_ahead` left TAG and ORIGIN at the map it built terrain for, so a rebuild whose per-map
    /// block never ran (every map in view already drawn) stamped its people, markers and the player with that map, and the next
    /// crossing kept and shifted them instead of making them again. Walks the real path of it: build ahead (early return and done),
    /// then what a rebuild makes next carries no map, and the pieces of the crossing and of the crossing back are one set.
    #[test]
    fn building_ahead_leaves_no_map_stamp_on_what_is_made_next() {
        let route2 = map_tag("route2");
        // the ways out of `build_ahead`: an early return while the stamp is set, and the end of the function
        let early = |bail: bool| {
            let _stamp = AheadStamp::set(Vec3::new(5., 2., -7.), route2);
            assert_eq!(geo().1.0, route2, "while it builds, its pieces carry the map");
            assert_eq!(origin(), Vec3::new(5., 2., -7.));
            if bail {
                return;
            }
        };
        for bail in [true, false] {
            early(bail);
            assert_eq!(geo().1.0, 0, "bail {bail}: a person or marker made after is nobody's map piece");
            assert_eq!(origin(), Vec3::ZERO, "bail {bail}");
        }
        // Crossing with all maps drawn, and back: only pieces that carry a map are kept; those carrying 0 are made again. After a
        // build-ahead the stamp is 0, so the marker made by a rebuild whose map block did not run is not kept by the next crossing.
        let wanted = [map_tag("pallet"), map_tag("route1")];
        let keeps = |piece: MapPiece, crossing: bool| crossing && piece.0 != 0 && wanted.contains(&piece.0);
        {
            let _stamp = AheadStamp::set(Vec3::ZERO, route2);
        }
        let marker = geo().1;
        assert!(!keeps(marker, true), "a marker made after building ahead is despawned and made again, not kept (doubled)");
        assert!(keeps(MapPiece(map_tag("route1")), true));
    }

    /// #746 (fault 3): the border fill made ahead a slice at a time (`fill_rows` with a moment already past: one cell a call) is the fill
    /// `rebuild` makes at once: the same ground and the same trees. On the real world, Route 1's view.
    #[test]
    fn a_border_fill_made_a_cell_at_a_time_is_the_fill_made_at_once() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scenery = models::Scenery::default();
        let preferences = Preferences::load(std::path::PathBuf::from("no-such-preferences.ini"));
        let tree = Handle::<Scene>::default();
        let (maps, around) = in_view(&world, "route1");
        let cells = fill_cells(&world, &maps, &around, &scenery, &preferences, 0);
        assert!(!cells.is_empty(), "Route 1's view has a border fill");
        let mut none = |_: f32, _: f32, _: f32| panic!("no stand-in tree with the kit's trees");
        let (mut whole, mut whole_trees) = (FillMesh::default(), Vec::new());
        assert_eq!(fill_rows(&mut whole, &cells, 0, None, &world, &around, &scenery, &preferences, Some((&tree, &[])), &mut whole_trees, &mut none), cells.len());
        let (mut sliced, mut sliced_trees, mut next, mut calls) = (FillMesh::default(), Vec::new(), 0, 0);
        while next < cells.len() {
            let past = Some(std::time::Instant::now());
            let after = fill_rows(&mut sliced, &cells, next, past, &world, &around, &scenery, &preferences, Some((&tree, &[])), &mut sliced_trees, &mut none);
            assert_eq!(after, next + 1, "a slice whose moment is past makes one cell");
            next = after;
            calls += 1;
        }
        assert_eq!(calls, cells.len());
        assert_eq!(sliced.pos, whole.pos);
        assert_eq!(sliced.uv, whole.uv);
        assert_eq!(sliced.idx, whole.idx);
        assert!(!whole_trees.is_empty(), "Route 1's view has border trees");
        let spec = |t: &TreeSpec| (t.key, t.at.to_array().map(f32::to_bits), t.seed);
        assert_eq!(sliced_trees.iter().map(spec).collect::<Vec<_>>(), whole_trees.iter().map(spec).collect::<Vec<_>>());
    }

    /// #746 (fault 3): a tree of the fill made ahead for the view across a border (in that map's frame, moved by its place in the current
    /// frame: `ahead_trees`) stands where the current view's fill has the same tree, so the trees both views share are one tree, and
    /// the crossing keeps it. Pallet Town and the view of Route 1 across its north border, on the real world.
    #[test]
    fn a_tree_made_ahead_across_a_border_stands_where_the_current_fill_has_it() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let scenery = models::Scenery::default();
        let preferences = Preferences::load(std::path::PathBuf::from("no-such-preferences.ini"));
        let tree = Handle::<Scene>::default();
        let mut none = |_: f32, _: f32, _: f32| panic!("no stand-in tree with the kit's trees");
        let fill = |map: &str, none: &mut dyn FnMut(f32, f32, f32)| {
            let (maps, around) = in_view(&world, map);
            let cells = fill_cells(&world, &maps, &around, &scenery, &preferences, 0);
            let (mut mesh, mut trees) = (FillMesh::default(), Vec::new());
            fill_rows(&mut mesh, &cells, 0, None, &world, &around, &scenery, &preferences, Some((&tree, &[])), &mut trees, none);
            trees
        };
        let here = fill("pallet", &mut none);
        let pallet = world.map("pallet");
        let vias = borders_near(&world, "pallet", (pallet.width() as i32 / 2, 0), AHEAD_NEAR);
        assert_eq!(vias, vec!["route1".to_string()], "at Pallet Town's north edge the border near is Route 1's");
        let job = FillJob { via: "route1".into(), around: Vec::new(), cells: Vec::new(), next: 0, fill: FillMesh::default(), trees: fill("route1", &mut none), done: true, parts: 3, ground: None };
        let ahead = ahead_trees(&world, "pallet", std::slice::from_ref(&job));
        assert_eq!(ahead.len(), job.trees.len());
        let mut shared = 0;
        for t in &ahead {
            if let Some(h) = here.iter().find(|h| h.key == t.key) {
                assert_eq!(h.at, t.at, "{:?}", t.key);
                shared += 1;
            }
        }
        assert!(shared > 0, "the two views share border trees");
        // Far from every border nothing is near.
        assert!(borders_near(&world, "pallet", (pallet.width() as i32 / 2, pallet.height() as i32 / 2), 2).is_empty());
    }

    /// #746 review (fault 5): `files_ahead` asks, on coming onto a map, for the people's files of every map a crossing from it can bring
    /// into view (FireRed's InitMap loads every connection with the map): indoors none; outdoors each file once, every person of every
    /// map in view of each outdoor neighbour counted, and none of a map no crossing brings into view. On the real world (Pallet Town: its
    /// neighbours Route 1 and Route 21 North and the maps in view of each).
    #[test]
    fn files_ahead_asks_each_file_of_the_maps_a_crossing_brings_into_view_once() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let table = firered_native_prototype::people_models::table();
        let by_name = |g: &str| Some(g.to_string());
        let inside = world.maps.iter().find(|m| m.indoor && m.npcs.iter().any(|n| table.is_person(&n.graphics))).unwrap();
        assert!(files_ahead(&world, &inside.id, &by_name).is_empty(), "{}: indoors no crossing, nothing asked", inside.id);
        let pallet = world.map("pallet");
        let mut wanted: Vec<String> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for c in pallet.connections.iter().filter(|c| !world.map(&c.map).indoor) {
            for (id, _) in in_view(&world, &c.map).0 {
                if seen.contains(&id) {
                    continue;
                }
                seen.push(id.clone());
                for n in world.map(&id).npcs.iter().filter(|n| table.is_person(&n.graphics)) {
                    if !wanted.contains(&n.graphics) {
                        wanted.push(n.graphics.clone());
                    }
                }
            }
        }
        let asked = files_ahead(&world, "pallet", &by_name);
        assert!(!asked.is_empty(), "the maps in view of Pallet Town's neighbours have people");
        let mut once = asked.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), asked.len(), "each file is asked once: {asked:?}");
        let (mut a, mut w) = (asked.clone(), wanted.clone());
        a.sort();
        w.sort();
        assert_eq!(a, w, "every person of every map a crossing from Pallet Town brings into view, and no other");
        // A map no crossing from Pallet Town brings into view (Cerulean City) adds none of its own people.
        let far: Vec<&String> = world.map("cerulean").npcs.iter().filter(|n| table.is_person(&n.graphics)).map(|n| &n.graphics).filter(|g| !wanted.contains(g)).collect();
        assert!(far.iter().all(|g| !asked.contains(g)), "{far:?}");
    }

    fn real_world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }
    /// Every cell of every outdoor map with a border (the corners too).
    fn outdoor_cells(world: &firered_native_prototype::World) -> Vec<(String, (i32, i32))> {
        let mut out = Vec::new();
        for m in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    out.push((m.id.clone(), (x, z)));
                }
            }
        }
        out
    }
    fn plan_at(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>) -> (Option<String>, Vec<String>) {
        files_ahead_plan(world, map, at, held_via, 0, 0, u64::MAX, &|_| 1, &|_| true).expect("outdoors")
    }

    /// crossing-ahead: at every cell the maps asked ahead are those in view of the neighbour across the NEAREST border within the ask line, minus
    /// those in view of the map, and no other border's: never the union of two borders (Route 5 asked Saffron's and Cerulean's together).
    #[test]
    fn ahead_scene_files_are_those_of_the_nearest_border_only() {
        let world = real_world();
        let (mut asked_cells, mut two_borders) = (0, 0);
        for (id, at) in outdoor_cells(&world) {
            let (via, got) = plan_at(&world, &id, at, None);
            let m = world.map(&id);
            let (w, h) = (m.width() as i32, m.height() as i32);
            let gap = |d: &str| match d { "up" => at.1, "down" => h - 1 - at.1, "left" => at.0, _ => w - 1 - at.0 };
            let near: Vec<i32> = m.connections.iter().filter(|c| !world.map(&c.map).indoor).map(|c| gap(&c.direction)).filter(|g| *g <= AHEAD_FAR).collect();
            assert_eq!(via.is_some(), !near.is_empty(), "{id} {at:?}: a border within {AHEAD_FAR} asks, none does not");
            let Some(via) = via else {
                assert!(got.is_empty(), "{id} {at:?}: beyond every line nothing is asked: {got:?}");
                continue;
            };
            asked_cells += 1;
            if near.len() > 1 {
                two_borders += 1;
            }
            let here: Vec<String> = in_view(&world, &id).0.into_iter().map(|(i, _)| i).collect();
            let want: Vec<String> = in_view(&world, &via).0.into_iter().map(|(i, _)| i).filter(|i| !here.contains(i) && !world.map(i).indoor).collect();
            assert_eq!(got, want, "{id} {at:?}: exactly the nearest border's ({via}) new maps");
            let nearest = m.connections.iter().filter(|c| c.map == via).map(|c| gap(&c.direction)).min().unwrap();
            assert!(near.iter().all(|g| *g >= nearest), "{id} {at:?}: {via} is the nearest of {near:?}");
        }
        assert!(asked_cells > 1000 && two_borders > 0, "cells asked {asked_cells}, with two borders in reach {two_borders}");
    }

    /// crossing-ahead: each border has its own line, 16 to ask and 20 to let go, judged for that border alone: held for border A, A still holds at 20
    /// and not at 21; not held, A is not asked at 17; and a border B that is held does not lift the line of the others.
    #[test]
    fn each_border_has_its_own_ask_and_let_go_line() {
        let world = real_world();
        let mut checked = 0;
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let (w, h) = (m.width() as i32, m.height() as i32);
            for c in m.connections.iter().filter(|c| !world.map(&c.map).indoor) {
                let at = |gap: i32| match c.direction.as_str() { "up" => (w / 2, gap), "down" => (w / 2, h - 1 - gap), "left" => (gap, h / 2), _ => (w - 1 - gap, h / 2) };
                // Only where this border alone is in reach at every distance tried: any other outdoor border further than the ask line.
                let alone = |p: (i32, i32)| m.connections.iter().filter(|o| o.map != c.map && !world.map(&o.map).indoor)
                    .all(|o| (match o.direction.as_str() { "up" => p.1, "down" => h - 1 - p.1, "left" => p.0, _ => w - 1 - p.0 }) > AHEAD_FAR);
                let room = if matches!(c.direction.as_str(), "up" | "down") { h } else { w };
                if room <= AHEAD_FAR_DROP + 1 || ![AHEAD_FAR, AHEAD_FAR + 1, AHEAD_FAR_DROP, AHEAD_FAR_DROP + 1].iter().all(|g| alone(at(*g))) {
                    continue;
                }
                let (held, _) = plan_at(&world, &m.id, at(AHEAD_FAR_DROP), Some(&c.map));
                assert_eq!(held.as_deref(), Some(c.map.as_str()), "{} -> {}: held, still held at {AHEAD_FAR_DROP}", m.id, c.map);
                assert_eq!(plan_at(&world, &m.id, at(AHEAD_FAR_DROP + 1), Some(&c.map)).0, None, "{}: let go past {AHEAD_FAR_DROP}", m.id);
                assert_eq!(plan_at(&world, &m.id, at(AHEAD_FAR + 1), None).0, None, "{}: not asked past {AHEAD_FAR} when not held", m.id);
                assert_eq!(plan_at(&world, &m.id, at(AHEAD_FAR), None).0.as_deref(), Some(c.map.as_str()), "{}: asked at {AHEAD_FAR}", m.id);
                checked += 1;
            }
        }
        assert!(checked > 5, "borders checked {checked}");
    }

    /// crossing-ahead: pacing across the margin (15, 17, 19, 17, 15, 19 tiles from a border) holds the same files every step: nothing is let go
    /// and asked again, so nothing is read again.
    #[test]
    fn pacing_over_the_margin_keeps_the_same_files() {
        let world = real_world();
        let (m, c) = world.maps.iter().filter(|m| !m.indoor && m.height() as i32 > 22)
            .find_map(|m| m.connections.iter().find(|c| c.direction == "up" && !world.map(&c.map).indoor && m.connections.iter().all(|o| o.direction == "up" || world.map(&o.map).indoor)).map(|c| (m, c))).expect("a map with one border up");
        let x = m.width() as i32 / 2;
        let mut via: Option<String> = None;
        let mut first: Option<Vec<String>> = None;
        for gap in [15, 17, 19, 17, 15, 19, 20] {
            let (v, maps) = plan_at(&world, &m.id, (x, gap), via.as_deref());
            assert_eq!(v.as_deref(), Some(c.map.as_str()), "{} at {gap}", m.id);
            assert_eq!(*first.get_or_insert_with(|| maps.clone()), maps, "{} at {gap}: the same maps every step", m.id);
            via = v;
        }
    }

    /// crossing-ahead: with two borders in reach the held one stays the pick unless another is nearer by `AHEAD_SWITCH` tiles. Pallet Town (20 tall)
    /// has Route 1 up and Route 21 north down: held for Route 1, the middle rows (10 tiles from the top, 9 from the bottom) keep Route 1 and keep
    /// the same maps; held for Route 21, the rows just above the middle keep Route 21; with a margin of more than four, the nearer border wins.
    #[test]
    fn the_held_border_stays_the_pick_over_the_middle_of_a_small_map_with_two_borders() {
        let world = real_world();
        let pallet = world.map("pallet");
        let (x, h) = (pallet.width() as i32 / 2, pallet.height() as i32);
        let pick = |z: i32, held: Option<&str>| plan_at(&world, "pallet", (x, z), held).0;
        assert_eq!(h, 20, "Pallet Town is 20 tall");
        assert_eq!(pick(10, None).as_deref(), Some("route21_north"), "nothing held: the nearer border (9 from the bottom, 10 from the top)");
        for z in [9, 10, 11] {
            assert_eq!(pick(z, Some("route1")).as_deref(), Some("route1"), "row {z}: held for Route 1, the nearer Route 21 is not more than 4 tiles nearer");
        }
        for z in [8, 9, 10] {
            assert_eq!(pick(z, Some("route21_north")).as_deref(), Some("route21_north"), "row {z}: held for Route 21, the pick stays");
        }
        assert_eq!(pick(15, Some("route1")).as_deref(), Some("route21_north"), "row 15: Route 21 is 4 from the bottom, 15 from the top: nearer by more than 4");
        assert_eq!(pick(4, Some("route21_north")).as_deref(), Some("route1"), "row 4: Route 1 is 4 from the top, 15 from the bottom");
        // The same maps at every step across the middle: nothing is let go and asked again.
        let first = plan_at(&world, "pallet", (x, 9), Some("route1")).1;
        assert!(!first.is_empty());
        for z in [10, 11, 10, 9, 11, 9] {
            assert_eq!(plan_at(&world, "pallet", (x, z), Some("route1")).1, first, "row {z}: the same maps");
        }
    }

    /// crossing-ahead: drawn + ahead is never above today's worst place: at every cell of every outdoor map (corners too, with the held border's
    /// let-go line), the weight of the drawn set plus the set asked is at most the heaviest drawn set of any map; the weights here are 10 to 16 a map (ten plus the
    /// length of the map's name modulo seven), so the cap is about a dozen maps' worth. The largest is printed.
    #[test]
    fn drawn_plus_ahead_is_never_above_the_worst_drawn_set() {
        let world = real_world();
        let weight = |id: &str| if world.map(id).indoor { 0 } else { 10 + (id.len() as u64 % 7) };
        let cap = scene_cap(&world, &weight);
        assert!(cap > 0);
        let mut largest = (0, String::new());
        for (id, at) in outdoor_cells(&world) {
            let drawn = drawn_weight(&world, &id, &weight);
            for held in [None, Some(world.map(&id).connections[0].map.clone())] {
                let (_, maps) = files_ahead_plan(&world, &id, at, held.as_deref(), 0, drawn, cap, &weight, &|_| true).unwrap();
                let total = drawn + maps.iter().map(|m| weight(m)).sum::<u64>();
                assert!(total <= cap.max(drawn), "{id} {at:?}: drawn {drawn} + ahead {maps:?} = {total} over the cap {cap}");
                if total > largest.0 {
                    largest = (total, id.clone());
                }
            }
        }
        println!("largest drawn + ahead: {} of cap {cap} (at {})", largest.0, largest.1);
        assert!(largest.0 <= cap, "{largest:?} over {cap}");
    }

    /// crossing-ahead: the property of the cap on a made-up world of four maps in a line (Pallet, Route 1, Viridian, Route 2: the real maps, cut to their own
    /// borders) whose middle maps are the heaviest (Route 1 and Viridian draw all four: 100 + 30 + 20 + 20 = 170, Pallet and Route 2 three, 150): at every cell and corner, with the held border's let-go line or without, and for the cap and
    /// for two smaller ones, the weight of the drawn set plus the set asked ahead is never above the cap (or the drawn set itself when that alone
    /// is over it). The cap is the heaviest drawn set of the four.
    #[test]
    fn drawn_plus_ahead_never_passes_the_cap_in_a_four_map_line_whose_middle_maps_are_the_heaviest() {
        let mut world = real_world();
        // Four real maps in a line: with three, every map is in view from every other (the fill's reach), so nothing is ever new ahead and the
        // test's "something is asked" could never hold, with the code or with a stand-in that asks everything. Route 2 is the map beyond Viridian.
        let line = ["pallet", "route1", "viridian", "route2"];
        world.maps.retain(|m| line.contains(&m.id.as_str()));
        for m in &mut world.maps {
            m.connections.retain(|c| line.contains(&c.map.as_str()));
            m.warps.clear();
        }
        assert_eq!(world.maps.len(), 4);
        let weight = |id: &str| match id { "route1" => 100, "viridian" => 30, _ => 20 };
        let cap = scene_cap(&world, &weight);
        assert_eq!(cap, 170, "the heaviest drawn set: Route 1 or Viridian, all four maps (100 + 30 + 20 + 20)");
        let mut asked_somewhere = false;
        for (id, at) in outdoor_cells(&world) {
            let drawn = drawn_weight(&world, &id, &weight);
            for cap in [cap, cap - 20, cap - 60] {
                for held in [None, Some(world.map(&id).connections[0].map.clone())] {
                    let (_, maps) = files_ahead_plan(&world, &id, at, held.as_deref(), 0, drawn, cap, &weight, &|_| true).unwrap();
                    asked_somewhere |= !maps.is_empty();
                    let total = drawn + maps.iter().map(|m| weight(m)).sum::<u64>();
                    assert!(total <= cap.max(drawn), "{id} {at:?} cap {cap}: drawn {drawn} + ahead {maps:?} = {total}");
                }
            }
        }
        assert!(asked_somewhere, "the made-up world asks something ahead at some cell");
    }

    /// crossing-ahead: a cap that BINDS, on a real map with two outdoor borders (the first found whose borders bring different new maps). The new
    /// maps of border A weigh 1000 each, everything else 1, and the cap is the drawn set plus exactly border B's new maps. At A's edge none of A's maps
    /// is asked (they do not fit), the drawn set is untouched (nothing asked is drawn already) and nothing of B's is asked in their place (the
    /// nearest border only); at B's edge all of B's maps are asked: the lighter border on the same map still is.
    #[test]
    fn a_border_whose_maps_do_not_fit_under_the_cap_asks_nothing_and_a_lighter_border_of_the_same_map_is_still_asked() {
        let world = real_world();
        let edge = |m: &firered_native_prototype::Map, d: &str| {
            let (w, h) = (m.width() as i32, m.height() as i32);
            match d { "up" => (w / 2, 0), "down" => (w / 2, h - 1), "left" => (0, h / 2), _ => (w - 1, h / 2) }
        };
        let mut found = None;
        'maps: for m in world.maps.iter().filter(|m| !m.indoor) {
            let borders: Vec<&firered_native_prototype::Connection> = m.connections.iter().filter(|c| !world.map(&c.map).indoor).collect();
            for a in &borders {
                for b in &borders {
                    if a.direction == b.direction || a.map == b.map {
                        continue;
                    }
                    let (na, nb) = (scene_maps_via(&world, &m.id, &a.map, &|_| true), scene_maps_via(&world, &m.id, &b.map, &|_| true));
                    if !na.is_empty() && !nb.is_empty() && na.iter().all(|x| !nb.contains(x)) {
                        found = Some((m, a.clone(), na, b.clone(), nb));
                        break 'maps;
                    }
                }
            }
        }
        let (m, a, new_a, b, new_b) = found.expect("a map whose two borders bring different new maps");
        let weight = |id: &str| if new_a.iter().any(|x| x == id) { 1000 } else { 1 };
        let drawn = drawn_weight(&world, &m.id, &weight);
        let cap = drawn + new_b.len() as u64;
        let drawn_set: Vec<String> = in_view(&world, &m.id).0.into_iter().map(|(id, _)| id).collect();
        let at_a = edge(m, &a.direction);
        let (via, maps) = files_ahead_plan(&world, &m.id, at_a, None, 0, drawn, cap, &weight, &|_| true).expect("outdoors");
        assert_eq!(via.as_deref(), Some(a.map.as_str()), "{}: at {a:?}'s edge the nearest border is A", m.id);
        assert!(maps.is_empty(), "{}: A's maps {new_a:?} weigh {} over a room of {}: none asked, got {maps:?}", m.id, new_a.iter().map(|x| weight(x)).sum::<u64>(), cap - drawn);
        assert!(maps.iter().all(|x| !drawn_set.contains(x)), "nothing already drawn is asked");
        assert_eq!(drawn_weight(&world, &m.id, &weight), drawn, "the drawn set is the same weight as before");
        let (via, maps) = files_ahead_plan(&world, &m.id, edge(m, &b.direction), None, 0, drawn, cap, &weight, &|_| true).expect("outdoors");
        assert_eq!(via.as_deref(), Some(b.map.as_str()));
        assert_eq!(maps, new_b, "{}: at B's edge the lighter border's maps all fit and are asked", m.id);
    }

    /// crossing-ahead: the cap is the heaviest drawn set; a map that would pass it is left out and a lighter one after it is taken.
    #[test]
    fn the_cap_is_the_heaviest_drawn_set_and_a_map_over_it_is_skipped() {
        let world = real_world();
        let heavy = |id: &str| if id == "pallet" { 700 } else { 100 };
        let cap = scene_cap(&world, &heavy);
        let worst = world.maps.iter().filter(|m| !m.indoor).map(|m| drawn_weight(&world, &m.id, &heavy)).max().unwrap();
        assert_eq!(cap, worst);
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let w = |id: &str| match id { "a" => 500, "b" => 100, _ => 300 };
        // (The drawn set is 600, not 800: with 800 drawn, c (300) after b (100) would reach 1200 and rightly be left out. The rule asserted is the
        // same: a passes the cap, b and c, 400 together, fit under it.)
        assert_eq!(within_cap(ids(&["a", "b", "c"]), 600, 1000, &w), ids(&["b", "c"]), "a (500) passes the cap, b and c (400) fit under it");
        assert_eq!(within_cap(ids(&["a", "b"]), 0, 1000, &w), ids(&["a", "b"]));
        assert!(within_cap(ids(&["a"]), 1000, 1000, &w).is_empty(), "nothing fits on a full cap");
    }

    /// crossing-ahead: indoors nothing changes (what is held ahead stays, so going back out reads nothing); the frames of a crossing wait for the
    /// drawn set: `pending` is above 0 for a map the held scenes were not chosen for, and for a drawn file still loading.
    #[test]
    fn indoors_ask_nothing_new_and_a_crossing_waits_for_the_drawn_set() {
        let world = real_world();
        let inside = world.maps.iter().find(|m| m.indoor).unwrap();
        assert!(files_ahead_plan(&world, &inside.id, (0, 0), None, 0, 0, u64::MAX, &|_| 1, &|_| true).is_none());
        let mut held = models::SceneResidency::default();
        held.for_map = "pallet".into();
        held.now = vec!["pallet".into()];
        held.handles.insert("pallet".into(), vec![Handle::default()]);
        assert_eq!(held.pending("route1", &|_| true), 1, "the held scenes are not chosen for this map yet");
        assert_eq!(held.pending("pallet", &|_| false), 1, "a drawn file still loading");
        assert_eq!(held.pending("pallet", &|_| true), 0, "all in: the ahead step may run");
        // The plan follows it: at the border of a map, files are asked with nothing pending and none while a drawn file is on its way.
        let pallet = world.map("pallet");
        let at = (pallet.width() as i32 / 2, 0);
        let (via, maps) = files_ahead_plan(&world, "pallet", at, None, 0, 0, u64::MAX, &|_| 1, &|_| true).expect("outdoors, nothing pending");
        assert!(via.is_some() && !maps.is_empty(), "at Pallet's top border something is asked: {via:?} {maps:?}");
        for pending in [1, 3] {
            assert!(files_ahead_plan(&world, "pallet", at, None, pending, 0, u64::MAX, &|_| 1, &|_| true).is_none(), "{pending} drawn maps still loading: nothing is asked");
        }
    }

    /// crossing-ahead: the let-go line is beyond the ask line, which is before the pieces are made.
    #[test]
    fn ahead_files_are_asked_before_the_pieces_and_let_go_with_a_margin() {
        assert!(AHEAD_FAR > AHEAD_NEAR && AHEAD_FAR_DROP > AHEAD_FAR);
    }

    /// The reviewer's question about `border_cells`: the trees wanted have one key each (the map owning the cell, the cell, the
    /// scene), whichever map the player is on, so `tree_plan`'s index loses none and nothing is made again every frame.
    #[test]
    fn the_border_fill_wants_each_tree_once() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut checked = 0;
        for m in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            let (maps, around) = in_view(&world, &m.id);
            let drawn: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
            let cells = super::world_fill::border_cells(&world, &drawn, &around, &|_| false, 3);
            let mut keys: Vec<(u64, i32, i32)> = cells.iter().map(|c| (map_tag(&around[c.owner].0), c.local.0, c.local.1)).collect();
            let n = keys.len();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), n, "{}: a cell of the border fill is wanted twice", m.id);
            checked += 1;
        }
        assert!(checked > 10, "{checked} maps checked");
    }

    /// The scenery ahead (`SceneAhead`) on the real world's borders: walking from far to a border and back, `build_ahead_scenery`'s
    /// rule (`plan_for`, `scene_moves`: within `AHEAD_NEAR` made, beyond `AHEAD_DROP` let go, one map a frame) holds each planned map's
    /// pieces once, holds nothing that is not planned, makes all of them at the border, and leaves none behind far from it.
    #[test]
    fn walking_to_a_border_and_back_makes_each_maps_pieces_once_and_leaves_none_behind() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (mut walks, mut made_total) = (0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            let (w, h) = (m.width() as i32, m.height() as i32);
            let gap = |dir: &str, at: (i32, i32)| match dir {
                "up" => at.1,
                "down" => h - 1 - at.1,
                "left" => at.0,
                _ => w - 1 - at.0,
            };
            for conn in &m.connections {
                let toward: Vec<(i32, i32)> = match conn.direction.as_str() {
                    "up" => (0..h).rev().map(|z| (w / 2, z)).collect(),
                    "down" => (0..h).map(|z| (w / 2, z)).collect(),
                    "left" => (0..w).rev().map(|x| (x, h / 2)).collect(),
                    _ => (0..w).map(|x| (x, h / 2)).collect(),
                };
                let walk: Vec<(i32, i32)> = toward.iter().chain(toward.iter().rev()).copied().collect();
                let mut held: Vec<u64> = Vec::new();
                for (step, at) in walk.iter().enumerate() {
                    let plan = plan_for(&world, &m.id, *at, ahead_limit(!held.is_empty(), 16), &|_| true);
                    let (gone, make) = scene_moves(&held, &plan);
                    held.retain(|t| !gone.contains(t));
                    if let Some(n) = make {
                        assert!(!held.contains(&ahead_tag(&plan[n].0)), "{}: {} is made while it is held", m.id, plan[n].0);
                        held.push(ahead_tag(&plan[n].0));
                        made_total += 1;
                    }
                    let mut planned: Vec<u64> = plan.iter().map(|(id, _)| ahead_tag(id)).collect();
                    let mut sorted = held.clone();
                    sorted.sort_unstable();
                    sorted.dedup();
                    assert_eq!(sorted.len(), held.len(), "{} step {step}: a map's pieces are held twice", m.id);
                    assert!(held.iter().all(|t| planned.contains(t)), "{} step {step}: pieces are held for a map that is not planned", m.id);
                    // beyond AHEAD_DROP of every border nothing is planned, so nothing is left behind there
                    let near = m.connections.iter().any(|c| gap(c.direction.as_str(), *at) <= AHEAD_DROP);
                    if !near {
                        assert!(plan.is_empty() && held.is_empty(), "{} step {step}: {} maps planned and {} held far from every border", m.id, plan.len(), held.len());
                    }
                    // at the border itself, as many frames as there are maps make them all
                    if step + 1 == toward.len() {
                        for _ in 0..=plan.len() {
                            let (gone, make) = scene_moves(&held, &plan);
                            held.retain(|t| !gone.contains(t));
                            if let Some(n) = make {
                                held.push(ahead_tag(&plan[n].0));
                            }
                        }
                        held.sort_unstable();
                        planned.sort_unstable();
                        planned.dedup();
                        assert_eq!(held, planned, "{} at the border: every planned map's pieces are made", m.id);
                    }
                }
                walks += 1;
            }
        }
        assert!(walks > 20 && made_total > 5, "{walks} walks made {made_total} maps' pieces");
    }

    /// What a crossing does with what was made ahead, on every border of the real world: it keeps the pieces of exactly the maps it
    /// draws and lets go of the rest, every map it brings into view was planned, and every person of those maps was wanted ahead,
    /// standing where the crossing's own rebuild puts it (the place ahead, moved by the crossing's shift).
    #[test]
    fn a_crossing_keeps_what_was_made_ahead_for_the_maps_it_brings_into_view() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let seen = |_: &str, _: &firered_native_prototype::Npc| true;
        let (mut pieces_checked, mut people_checked) = (0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            let before = in_view(&world, &m.id).0;
            let (w, h) = (m.width() as i32, m.height() as i32);
            for conn in m.connections.iter().filter(|c| !world.map(&c.map).indoor) {
                let at = match conn.direction.as_str() {
                    "up" => (w / 2, 0),
                    "down" => (w / 2, h - 1),
                    "left" => (0, h / 2),
                    _ => (w - 1, h / 2),
                };
                let plan = plan_for(&world, &m.id, at, AHEAD_NEAR, &|_| true);
                let after = in_view(&world, &conn.map).0;
                let wanted: Vec<u64> = after.iter().map(|(id, _)| map_tag(id)).collect();
                let newly: Vec<&String> = after.iter().map(|(id, _)| id).filter(|id| !before.iter().any(|(k, _)| k == *id) && !world.map(id).indoor).collect();
                for id in &newly {
                    assert!(plan.iter().any(|(k, _)| k == *id), "{} -> {}: {id} comes into view and was not planned", m.id, conn.map);
                }
                for (id, _) in &plan {
                    assert_eq!(adopts(ahead_tag(id), &wanted), after.iter().any(|(k, _)| k == id), "{} -> {}: {id} is kept exactly when it is drawn", m.id, conn.map);
                }
                pieces_checked += newly.len();
                let frame = neighbourhood(&world, &m.id, usize::MAX);
                let want = people_ahead(&world, &plan, &frame, &seen, &|_| true);
                let mut keys: Vec<PersonKey> = want.iter().map(|w| w.key).collect();
                keys.sort_unstable();
                keys.dedup();
                assert_eq!(keys.len(), want.len(), "{}: a person is wanted ahead twice", m.id);
                let back = after.iter().find(|(id, _)| *id == m.id).map(|(_, o)| *o);
                for p in super::world_fill::people_in_view(&world, &conn.map, &after, &seen).into_iter().filter(|p| p.map != conn.map && newly.iter().any(|id| **id == p.map)) {
                    if !firered_native_prototype::people_models::table().is_person(&p.graphics) {
                        continue;
                    }
                    let spec = want.iter().find(|w| w.key == (map_tag(&p.map), p.local_id));
                    let spec = spec.unwrap_or_else(|| panic!("{} -> {}: {} #{} is drawn after the crossing and was not made ahead", m.id, conn.map, p.map, p.local_id));
                    if let Some(back) = back {
                        let place = spec.at + back;
                        assert!((place.x - p.at.0 as f32).abs() < 1e-3 && (place.z - p.at.1 as f32).abs() < 1e-3, "{} -> {}: {} #{} stands at {place:?}, the rebuild puts it at {:?}", m.id, conn.map, p.map, p.local_id, p.at);
                    }
                    people_checked += 1;
                }
            }
        }
        assert!(pieces_checked > 5 && people_checked > 0, "{pieces_checked} maps and {people_checked} people checked");
    }

    /// The real path: the game's own movement (`Game::tick`) walks from Pallet Town over the border to Route 1 and back, and at every
    /// tick the ahead systems' rules run on where the player stands: the people's models made `PEOPLE_AHEAD_PER_FRAME` a frame at most
    /// (`tree_plan`), the maps' pieces one map a frame. At each crossing the people a rebuild draws are those standing (kept: `person_kept`)
    /// and the ones made then, nothing is doubled or left over, the pieces kept are the drawn maps' alone, and the crossing frame makes
    /// at most the budget of people.
    #[test]
    fn walking_across_a_border_and_back_doubles_nothing_and_the_crossing_frame_stays_in_the_budget() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let seen = |_: &str, _: &firered_native_prototype::Npc| true;
        let table = firered_native_prototype::people_models::table();
        let drawn_people = |map: &str| -> Vec<PersonKey> {
            let maps = in_view(&world, map).0;
            let mut keys: Vec<PersonKey> = super::world_fill::people_in_view(&world, map, &maps, &seen).iter().filter(|p| table.is_person(&p.graphics)).map(|p| (map_tag(&p.map), p.local_id)).collect();
            keys.sort_unstable();
            keys
        };
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        game.position = Cell(12, 4);
        // the people's models standing (every one: the map's own, the neighbours', and those made ahead), and the ones made ahead, hidden
        let mut standing: Vec<PersonKey> = drawn_people("pallet");
        let mut ahead_people: Vec<PersonKey> = Vec::new();
        let mut ahead_pieces: Vec<u64> = Vec::new();
        let mut crossings = 0;
        for (goal, direction) in [("route1", Cell(0, -1)), ("pallet", Cell(0, 1))] {
            let input = firered_native_prototype::Input { direction: Some(direction), run: false, interact: false };
            let mut ticks_near = 0;
            for _ in 0..1200 {
                let from = game.map.clone();
                game.tick(&world, input);
                if game.map == from {
                    // a frame of the systems on this place
                    let at = (game.position.0, game.position.1);
                    let here = Vec3::new(at.0 as f32, 0., at.1 as f32);
                    let plan = plan_for(&world, &game.map, at, ahead_limit(!ahead_pieces.is_empty() || !ahead_people.is_empty(), 16), &|_| true);
                    ticks_near += usize::from(!plan.is_empty());
                    let (gone, make) = scene_moves(&ahead_pieces, &plan);
                    ahead_pieces.retain(|t| !gone.contains(t));
                    if let Some(n) = make {
                        ahead_pieces.push(ahead_tag(&plan[n].0));
                    }
                    let frame = neighbourhood(&world, &game.map, usize::MAX);
                    let want = people_ahead(&world, &plan, &frame, &seen, &|_| true);
                    let spots: Vec<(PersonKey, Vec3)> = want.iter().map(|w| (w.key, w.at)).collect();
                    let moves = tree_plan(&ahead_people, &spots, here, PEOPLE_AHEAD_PER_FRAME);
                    assert!(moves.make.len() <= PEOPLE_AHEAD_PER_FRAME, "a frame makes {} people's models ahead", moves.make.len());
                    let dropped: Vec<PersonKey> = moves.drop.iter().map(|n| ahead_people[*n]).collect();
                    standing.retain(|k| !dropped.contains(k));
                    let mut next: Vec<PersonKey> = moves.keep.iter().map(|(n, _)| ahead_people[*n]).collect();
                    for i in &moves.make {
                        assert!(!standing.contains(&want[*i].key), "a person's model is made ahead while one stands for it");
                        next.push(want[*i].key);
                        standing.push(want[*i].key);
                    }
                    ahead_people = next;
                    continue;
                }
                // the crossing: `rebuild` keeps the models standing whose map is still drawn, and makes the rest of the people drawn
                let mut once = standing.clone();
                once.sort_unstable();
                once.dedup();
                assert_eq!(once.len(), standing.len(), "a person's model stands twice before the crossing");
                crossings += 1;
                assert_eq!(game.map, goal);
                let after = in_view(&world, &game.map).0;
                let wanted: Vec<u64> = after.iter().map(|(id, _)| map_tag(id)).collect();
                let drawn = drawn_people(&game.map);
                let kept: Vec<PersonKey> = standing.iter().copied().filter(|k| person_kept(*k, true, &wanted)).collect();
                let mut claimed: Vec<PersonKey> = Vec::new();
                let mut made: Vec<PersonKey> = Vec::new();
                for k in &drawn {
                    if kept.contains(k) && !claimed.contains(k) {
                        claimed.push(*k);
                    } else {
                        made.push(*k);
                    }
                }
                let left_over: Vec<PersonKey> = kept.iter().copied().filter(|k| !claimed.contains(k) && !drawn.contains(k)).collect();
                eprintln!("crossing into {}: {} people drawn, {} carried over, {} made now, {} let go; {ticks_near} ticks within reach of a border", game.map, drawn.len(), claimed.len(), made.len(), left_over.len());
                assert!(made.len() <= PEOPLE_AHEAD_PER_FRAME, "the crossing into {} makes {} people's models: {made:?}", game.map, made.len());
                // nothing doubled, nothing left standing but the drawn
                let mut now: Vec<PersonKey> = claimed.iter().chain(made.iter()).copied().collect();
                now.sort_unstable();
                assert_eq!(now, drawn, "after the crossing exactly the people drawn stand, each once");
                // the pieces: kept exactly those of drawn maps
                for t in &ahead_pieces {
                    let drawn_map = after.iter().any(|(id, _)| ahead_tag(id) == *t);
                    assert_eq!(adopts(*t, &wanted), drawn_map);
                }
                let mut pieces: Vec<u64> = ahead_pieces.iter().copied().filter(|t| adopts(*t, &wanted)).collect();
                pieces.sort_unstable();
                pieces.dedup();
                assert_eq!(pieces.len(), ahead_pieces.iter().filter(|t| adopts(**t, &wanted)).count(), "pieces of a map are kept twice");
                standing = drawn;
                ahead_people.clear();
                ahead_pieces.clear();
                break;
            }
        }
        assert_eq!(crossings, 2, "the walk crosses the border and comes back");
    }
    /// D-564: a water vertex on the shore is brighter and more see-through than one out in the pond.
    #[test]
    fn water_is_clearer_at_the_shore_than_out_in_the_pond() {
        let pond: std::collections::HashSet<(i32, i32)> = (0..5).flat_map(|x| (0..5).map(move |z| (x, z))).collect();
        let wet = |a: i32, b: i32| pond.contains(&(a, b));
        let at_bank = shore_tint(shore_distance(wet, 0, 0, -0.5, -0.5));
        let out = shore_tint(shore_distance(wet, 2, 2, 2.0, 2.0));
        assert!(at_bank[3] < out[3] && at_bank[0] > out[0], "{at_bank:?} {out:?}");
        // a small pond is mostly body, not all shore: a vertex 0.5 tile in from its bank is already the deep colour
        let small: std::collections::HashSet<(i32, i32)> = (0..4).flat_map(|x| (0..4).map(move |z| (x, z))).collect();
        let wet = |a: i32, b: i32| small.contains(&(a, b));
        assert_eq!(shore_tint(shore_distance(wet, 1, 1, 1.0, 1.0)), shore_tint(1.0));
        assert_eq!(shore_tint(1.0), [1.0, 1.0, 1.0, 0.9]);
        assert!(shore_distance(wet, 0, 0, 0.0, 0.0) > SHORE_WIDTH);
    }

}

#[cfg(test)]
mod seam_tint_tests {
    /// C32 (#742): a Let's Go scene of a corrected map is moved with its ground: each vertex, in its mesh's own frame (here scaled as Let's Go's
    /// models are, turned and ramped), ends up where it stood in the map's frame raised by the correction under it (`Heights::moved_at`),
    /// not moved across, and a vertex over ground the correction left is not moved at all.
    #[test]
    fn a_scene_vertex_rises_with_the_ground_under_it() {
        use bevy::prelude::{Quat, Vec3};
        let mut h = super::models::Heights::new(1, 4, 3, vec![0.; 12]);
        h.moved = vec![0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.0, 0.0, 0.0, 0.0];
        let to_map = bevy::math::Affine3A::from_scale_rotation_translation(Vec3::splat(0.01), Quat::from_rotation_y(0.7) * Quat::from_rotation_z(0.05), Vec3::new(1.5, 0.3, 1.0));
        let back = to_map.inverse();
        let points = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.25, 0.4, 1.0), Vec3::new(0.6, 1.7, 1.3), Vec3::new(1.0, 0.2, 2.0)];
        let mut positions: Vec<[f32; 3]> = points.iter().map(|p| back.transform_point3(*p).into()).collect();
        super::settle_positions(&mut positions, to_map, &|x, z| h.moved_at(x, z));
        for (p, q) in points.iter().zip(&positions) {
            let now = to_map.transform_point3(Vec3::from(*q));
            let want = *p + Vec3::Y * h.moved_at(p.x, p.z);
            assert!((now - want).length() < 1e-4, "{p} went to {now}, not {want}");
        }
        assert_eq!(h.moved_at(1.0, 2.0), 0.0);
        assert!(h.moved_at(2.25, 1.0) > 0.5);
    }

    /// C32 (#742): `settle` on a real World, as the observer runs it: a mesh one entity draws is moved in place (each vertex up by the
    /// correction under it), a mesh two entities draw is not copied and its two things move whole by the correction under their middles,
    /// and the report is measured (Assets<Mesh> before and after, mesh bytes). A scene with a fault (an index past a shared mesh's
    /// positions) is an error naming it, and nothing of that scene moves.
    #[test]
    fn settle_moves_a_scene_with_its_ground_and_refuses_a_broken_one() {
        use bevy::asset::RenderAssetUsages;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::mesh::{Indices, PrimitiveTopology};
        use bevy::prelude::*;
        fn tri(points: Vec<[f32; 3]>, idx: Vec<u32>) -> Mesh {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
                .with_inserted_indices(Indices::U32(idx))
        }
        fn world_with(moved: f32, shared_idx: Vec<u32>) -> (World, Entity, AssetId<Mesh>, [Entity; 2]) {
            let mut world = World::new();
            let mut scenery = super::models::Scenery::default();
            let mut h = super::models::Heights::new(1, 6, 6, vec![0.; 36]);
            h.moved = vec![moved; 36];
            scenery.heights.insert("route1".into(), h);
            world.insert_resource(scenery);
            world.insert_resource(super::SettledMeshes::default());
            let mut meshes = Assets::<Mesh>::default();
            let lone = meshes.add(tri(vec![[1., 0., 1.], [2., 0., 1.], [1., 0., 2.]], vec![0, 1, 2]));
            let shared = meshes.add(tri(vec![[3., 0., 3.], [4., 0., 3.], [3., 0., 4.]], shared_idx));
            world.insert_resource(meshes);
            let root = world.spawn((super::LetsGoScene("route1".into(), 0), Transform::default())).id();
            let node_a = world.spawn((Transform::default(), ChildOf(root))).id();
            let node_b = world.spawn((Transform::from_xyz(0., 0., 1.), ChildOf(root))).id();
            world.spawn((Transform::default(), ChildOf(node_a), Mesh3d(lone.clone())));
            let s1 = world.spawn((Transform::default(), ChildOf(node_a), Mesh3d(shared.clone()))).id();
            let s2 = world.spawn((Transform::default(), ChildOf(node_b), Mesh3d(shared.clone()))).id();
            (world, root, lone.id(), [s1, s2])
        }
        fn run(world: &mut World, root: Entity) -> Result<Option<super::SettleReport>, String> {
            world
                .run_system_once(
                    move |mut c: Commands,
                          roots: Query<&super::LetsGoScene>,
                          children: Query<&Children>,
                          mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
                          drawn: Query<&Mesh3d>,
                          scenery: Res<super::models::Scenery>,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut settled: ResMut<super::SettledMeshes>| {
                        let scene = roots.get(root).unwrap();
                        super::settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled)
                    },
                )
                .unwrap()
        }
        let ys = |w: &World, id: AssetId<Mesh>| -> Vec<f32> {
            match w.resource::<Assets<Mesh>>().get(id).unwrap().attribute(Mesh::ATTRIBUTE_POSITION) {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| v[1]).collect(),
                _ => panic!("no positions"),
            }
        };
        // A whole scene: moved by 0.5 everywhere.
        let (mut world, root, lone, [s1, s2]) = world_with(0.5, vec![0, 1, 2]);
        let r = run(&mut world, root).expect("a whole scene settles").expect("route1 was moved");
        assert_eq!((r.meshes, r.in_place, r.whole), (2, 1, 2), "{r:?}");
        assert_eq!(r.assets_before, r.assets_after, "no mesh was copied: {r:?}");
        assert_eq!(r.bytes_before, r.bytes_after, "{r:?}");
        assert_eq!(ys(&world, lone), vec![0.5, 0.5, 0.5]);
        for e in [s1, s2] {
            assert_eq!(world.get::<Transform>(e).unwrap().translation.y, 0.5, "the shared mesh's thing {e:?} moves whole");
        }
        // Settled once: a second instance does not move the lone mesh again.
        let r2 = run(&mut world, root).unwrap().unwrap();
        assert_eq!(r2.in_place, 0);
        assert_eq!(ys(&world, lone), vec![0.5, 0.5, 0.5]);
        // A broken scene: the shared mesh names a vertex it does not have. Nothing moves; the error names the fault.
        let (mut world, root, lone, [s1, _]) = world_with(0.5, vec![0, 1, 7]);
        let e = run(&mut world, root).expect_err("an index past the positions is an error");
        assert!(e.contains("index 7 past its 3 positions"), "{e}");
        assert_eq!(ys(&world, lone), vec![0., 0., 0.], "nothing of a broken scene moves");
        assert_eq!(world.get::<Transform>(s1).unwrap().translation.y, 0.);
    }
    /// empty-parts: a part that draws nothing (a cut took all its triangles: index list of no entries) and is drawn by two nodes was an error that left the whole scene
    /// unsettled (Route 17's fills). It is left out: the rest of its node settles as if it were not there, and a node of such parts only is no thing.
    #[test]
    fn a_shared_part_that_draws_nothing_is_left_out_of_the_settle() {
        use bevy::asset::RenderAssetUsages;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::mesh::{Indices, PrimitiveTopology};
        use bevy::prelude::*;
        let tri = |points: Vec<[f32; 3]>, idx: Vec<u32>| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_indices(Indices::U32(idx))
        };
        let mut world = World::new();
        let mut scenery = super::models::Scenery::default();
        let mut h = super::models::Heights::new(1, 6, 6, vec![0.; 36]);
        h.moved = vec![0.5; 36];
        scenery.heights.insert("route1".into(), h);
        world.insert_resource(scenery);
        world.insert_resource(super::SettledMeshes::default());
        let mut meshes = Assets::<Mesh>::default();
        let full = meshes.add(tri(vec![[3., 0., 3.], [4., 0., 3.], [3., 0., 4.]], vec![0, 1, 2]));
        let none = meshes.add(tri(vec![[1., 0., 1.], [2., 0., 1.], [1., 0., 2.]], vec![]));
        world.insert_resource(meshes);
        let root = world.spawn((super::LetsGoScene("route1".into(), 0), Transform::default())).id();
        let (mixed_a, mixed_b, only_a, only_b) = (
            world.spawn((Transform::default(), ChildOf(root))).id(),
            world.spawn((Transform::from_xyz(0., 0., 1.), ChildOf(root))).id(),
            world.spawn((Transform::default(), ChildOf(root))).id(),
            world.spawn((Transform::from_xyz(0., 0., 1.), ChildOf(root))).id(),
        );
        let part = |world: &mut World, node: Entity, mesh: &Handle<Mesh>| world.spawn((Transform::default(), ChildOf(node), Mesh3d(mesh.clone()))).id();
        let (full_a, empty_a) = (part(&mut world, mixed_a, &full), part(&mut world, mixed_a, &none));
        let (full_b, empty_b) = (part(&mut world, mixed_b, &full), part(&mut world, mixed_b, &none));
        let (only_empty_a, only_empty_b) = (part(&mut world, only_a, &none), part(&mut world, only_b, &none));
        let report = world
            .run_system_once(
                move |mut c: Commands,
                      roots: Query<&super::LetsGoScene>,
                      children: Query<&Children>,
                      mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
                      drawn: Query<&Mesh3d>,
                      scenery: Res<super::models::Scenery>,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut settled: ResMut<super::SettledMeshes>| {
                    let scene = roots.get(root).unwrap();
                    super::settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled)
                },
            )
            .unwrap()
            .expect("an empty shared part is no error")
            .expect("route1 was moved");
        assert_eq!(report.whole, 2, "the two nodes with a part that draws are things; the two with only empty parts are not: {report:?}");
        let y = |e: Entity| world.get::<Transform>(e).unwrap().translation.y;
        assert_eq!((y(full_a), y(full_b)), (0.5, 0.5), "the part that draws moves with its node");
        assert_eq!((y(empty_a), y(empty_b), y(only_empty_a), y(only_empty_b)), (0., 0., 0., 0.), "a part that draws nothing is left where it was");
    }
    /// settle-after-release: a scene made again after the main world let its meshes' bytes go (#732's `cpu_copies::release` calls
    /// `remove_untracked` once a mesh is on the GPU) settles with no error. The ground's correction slopes (0.1 a sample along x), so a
    /// wrong box would move the shared things by another amount: they end exactly where the first instance's did, by the box kept then
    /// (equal to `drawn_box` of the mesh), and the lone mesh is not moved again or read. A scene that fails after reading a box keeps no
    /// box; a lone mesh never settled and gone from `Assets<Mesh>` is still an error.
    #[test]
    fn a_scene_made_again_after_its_meshes_bytes_went_settles_by_the_kept_boxes() {
        use bevy::asset::RenderAssetUsages;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::mesh::{Indices, PrimitiveTopology};
        use bevy::prelude::*;
        fn tri(points: Vec<[f32; 3]>) -> Mesh {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
                .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
        }
        fn world() -> World {
            let mut world = World::new();
            let mut scenery = super::models::Scenery::default();
            let mut h = super::models::Heights::new(1, 6, 6, vec![0.; 36]);
            h.moved = (0..36).map(|k| (k % 6) as f32 * 0.1).collect();
            scenery.heights.insert("route1".into(), h);
            world.insert_resource(scenery);
            world.insert_resource(super::SettledMeshes::default());
            world.insert_resource(Assets::<Mesh>::default());
            world
        }
        // A scene: a lone mesh, and a mesh two glTF nodes' parts share (the second node 1 along z and 1 along x).
        fn scene(world: &mut World, lone: &Handle<Mesh>, shared: &Handle<Mesh>) -> (Entity, [Entity; 2]) {
            let root = world.spawn((super::LetsGoScene("route1".into(), 0), Transform::default())).id();
            let node_a = world.spawn((Transform::default(), ChildOf(root))).id();
            let node_b = world.spawn((Transform::from_xyz(1., 0., 1.), ChildOf(root))).id();
            world.spawn((Transform::default(), ChildOf(node_a), Mesh3d(lone.clone())));
            let s1 = world.spawn((Transform::default(), ChildOf(node_a), Mesh3d(shared.clone()))).id();
            let s2 = world.spawn((Transform::default(), ChildOf(node_b), Mesh3d(shared.clone()))).id();
            (root, [s1, s2])
        }
        fn run(world: &mut World, root: Entity) -> Result<Option<super::SettleReport>, String> {
            world
                .run_system_once(
                    move |mut c: Commands,
                          roots: Query<&super::LetsGoScene>,
                          children: Query<&Children>,
                          mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
                          drawn: Query<&Mesh3d>,
                          scenery: Res<super::models::Scenery>,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut settled: ResMut<super::SettledMeshes>| {
                        let scene = roots.get(root).unwrap();
                        super::settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled)
                    },
                )
                .unwrap()
        }
        let mut w = world();
        let lone = w.resource_mut::<Assets<Mesh>>().add(tri(vec![[1., 0., 1.], [2., 0., 1.], [1., 0., 2.]]));
        let shared = w.resource_mut::<Assets<Mesh>>().add(tri(vec![[3., 0., 3.], [4., 0., 3.], [3., 0., 4.]]));
        let want_box = super::drawn_box(w.resource::<Assets<Mesh>>().get(&shared).unwrap()).unwrap().expect("the shared mesh draws");
        let (root, [s1, s2]) = scene(&mut w, &lone, &shared);
        let first = run(&mut w, root).expect("the first instance settles").expect("route1 was moved");
        assert_eq!((first.in_place, first.whole), (1, 2), "{first:?}");
        let at = |w: &World, e: Entity| w.get::<Transform>(e).unwrap().translation;
        let (y1, y2) = (at(&w, s1), at(&w, s2));
        assert!((y1.y - y2.y).abs() > 0.05, "the slope moves the two things by different amounts: {y1} {y2}");
        assert_eq!(w.resource::<super::SettledMeshes>().1.get(&shared.id()), Some(&want_box), "the shared mesh's box is kept");
        // The bytes go (as cpu_copies::release does, once the meshes are on the GPU), and the scene is made again.
        w.resource_mut::<Assets<Mesh>>().remove_untracked(lone.id());
        w.resource_mut::<Assets<Mesh>>().remove_untracked(shared.id());
        let (again, [t1, t2]) = scene(&mut w, &lone, &shared);
        let second = run(&mut w, again).expect("a scene made again after its meshes' bytes went settles").expect("route1 was moved");
        assert_eq!((second.in_place, second.whole, second.bytes_before, second.bytes_after), (0, 2, 0, 0), "{second:?}");
        assert_eq!((at(&w, t1), at(&w, t2)), (y1, y2), "the shared things end exactly where the first instance's did");
        // A scene that fails after reading a box (its lone mesh has no positions to move) keeps no box and settles nothing.
        let mut w = world();
        let empty = w.resource_mut::<Assets<Mesh>>().add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
        let shared = w.resource_mut::<Assets<Mesh>>().add(tri(vec![[3., 0., 3.], [4., 0., 3.], [3., 0., 4.]]));
        let (root, _) = scene(&mut w, &empty, &shared);
        let e = run(&mut w, root).expect_err("a lone mesh with no positions is an error");
        assert!(e.contains("no Float32x3 positions"), "{e}");
        let kept = w.resource::<super::SettledMeshes>();
        assert!(kept.0.is_empty() && kept.1.is_empty(), "a broken scene keeps no box and settles no mesh");
        // A lone mesh never settled and gone from Assets<Mesh> is still a fault.
        let never = w.resource_mut::<Assets<Mesh>>().add(tri(vec![[1., 0., 1.], [2., 0., 1.], [1., 0., 2.]]));
        w.resource_mut::<Assets<Mesh>>().remove_untracked(never.id());
        let (root, _) = scene(&mut w, &never, &shared);
        let e = run(&mut w, root).expect_err("a lone mesh never settled and not in Assets<Mesh> is an error");
        assert!(e.contains("not settled yet, is not in Assets<Mesh>"), "{e}");
    }
    /// BUG route19-sea: a scene file read a second time puts its raw meshes back under the same asset ids and makes the scene again. The
    /// second `settle` must lift them once more: exactly one lift (0.5), not zero (the sea sheet staying under its lifted bed) and not two
    /// (1.0). A scene asset that is not the one modified leaves its meshes settled.
    #[test]
    fn a_scene_read_again_has_its_raw_meshes_moved_once_more() {
        use bevy::asset::RenderAssetUsages;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::mesh::{Indices, PrimitiveTopology};
        use bevy::prelude::*;
        fn tri() -> Mesh {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[1., 0., 1.], [2., 0., 1.], [1., 0., 2.]])
                .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
        }
        fn run(world: &mut World, root: Entity) {
            world
                .run_system_once(
                    move |mut c: Commands,
                          roots: Query<&super::LetsGoScene>,
                          children: Query<&Children>,
                          mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
                          drawn: Query<&Mesh3d>,
                          scenery: Res<super::models::Scenery>,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut settled: ResMut<super::SettledMeshes>| {
                        let scene = roots.get(root).unwrap();
                        super::settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled).unwrap();
                    },
                )
                .unwrap();
        }
        let mut w = World::new();
        let mut scenery = super::models::Scenery::default();
        let mut h = super::models::Heights::new(1, 6, 6, vec![0.; 36]);
        h.moved = vec![0.5; 36];
        scenery.heights.insert("route1".into(), h);
        w.insert_resource(scenery);
        w.insert_resource(super::SettledMeshes::default());
        w.init_resource::<Messages<AssetEvent<Scene>>>();
        w.insert_resource(Assets::<Mesh>::default());
        w.insert_resource(Assets::<Scene>::default());
        let sea = w.resource_mut::<Assets<Mesh>>().add(tri());
        let other = w.resource_mut::<Assets<Mesh>>().add(tri());
        // The scene assets: one file draws `sea`, another draws `other`.
        let mut sea_file = World::new();
        sea_file.spawn(Mesh3d(sea.clone()));
        let mut other_file = World::new();
        other_file.spawn(Mesh3d(other.clone()));
        let sea_scene = w.resource_mut::<Assets<Scene>>().add(Scene::new(sea_file));
        let _other_scene = w.resource_mut::<Assets<Scene>>().add(Scene::new(other_file));
        let root_a = w.spawn((super::LetsGoScene("route1".into(), 0), Transform::default())).id();
        let node_a = w.spawn((Transform::default(), ChildOf(root_a))).id();
        w.spawn((Transform::default(), ChildOf(node_a), Mesh3d(sea.clone())));
        let root_b = w.spawn((super::LetsGoScene("route1".into(), 1), Transform::default())).id();
        let node_b = w.spawn((Transform::default(), ChildOf(root_b))).id();
        w.spawn((Transform::default(), ChildOf(node_b), Mesh3d(other.clone())));
        let ys = |w: &World, id: AssetId<Mesh>| -> Vec<f32> {
            match w.resource::<Assets<Mesh>>().get(id).unwrap().attribute(Mesh::ATTRIBUTE_POSITION) {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| v[1]).collect(),
                _ => panic!("no positions"),
            }
        };
        run(&mut w, root_a);
        run(&mut w, root_b);
        assert_eq!(ys(&w, sea.id()), vec![0.5; 3]);
        assert_eq!(ys(&w, other.id()), vec![0.5; 3]);
        // The sea's file is read again: Bevy puts the raw meshes back under the same ids and says the scene asset was modified.
        w.resource_mut::<Assets<Mesh>>().insert(sea.id(), tri()).unwrap();
        w.resource_mut::<Assets<Mesh>>().insert(other.id(), tri()).unwrap();
        // Without the message nothing is known: a settle now would skip them (the fault).
        w.write_message(AssetEvent::<Scene>::Modified { id: sea_scene.id() });
        w.run_system_once(super::unsettle_modified_scenes).unwrap();
        run(&mut w, root_a);
        assert_eq!(ys(&w, sea.id()), vec![0.5; 3], "the raw sea mesh is lifted exactly once: not left at 0 and not lifted twice");
        // The other scene's file was not read again: its mesh, put back raw here, is not settled again by a settle of its own scene.
        run(&mut w, root_b);
        assert_eq!(ys(&w, other.id()), vec![0.; 3], "a scene asset that was not modified keeps its meshes marked settled");
        // Nothing more happens on a further settle of the same scene.
        run(&mut w, root_a);
        assert_eq!(ys(&w, sea.id()), vec![0.5; 3]);
    }
    /// BUG route19-sea (1.2.1): Bevy drops the `Modified` of a scene it added a few frames ago, so the instance is NOT made again and `settle`
    /// never runs for it: its meshes, put back raw under the same ids, must be lifted at once, on the live instance, by `unsettle_modified_scenes`.
    /// Shared things (moved whole by transform) are not moved a second time.
    mod relift {
        use bevy::asset::RenderAssetUsages;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::mesh::{Indices, PrimitiveTopology};
        use bevy::prelude::*;
        fn tri(x: f32) -> Mesh {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[x, 0., 1.], [x + 1., 0., 1.], [x, 0., 2.]])
                .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
        }
        struct Fix {
            w: World,
            root: Entity,
            sea: Handle<Mesh>,
            things: [Entity; 2],
        }
        /// One live instance of a scene file drawing a lone `sea` mesh and a shared mesh twice (two things whose transforms the first settle moved
        /// by 0.5), the sea settled (lifted by 0.5), then the file is read again: the raw sea is back under its id, `Modified` is sent.
        fn read_again() -> Fix {
            let mut w = World::new();
            let mut scenery = super::super::models::Scenery::default();
            let mut h = super::super::models::Heights::new(1, 6, 6, vec![0.; 36]);
            h.moved = vec![0.5; 36];
            scenery.heights.insert("route1".into(), h);
            w.insert_resource(scenery);
            w.insert_resource(super::super::SettledMeshes::default());
            w.init_resource::<Messages<AssetEvent<Scene>>>();
            w.insert_resource(Assets::<Mesh>::default());
            w.insert_resource(Assets::<Scene>::default());
            let sea = w.resource_mut::<Assets<Mesh>>().add(tri(1.));
            let shared = w.resource_mut::<Assets<Mesh>>().add(tri(5.));
            let mut file = World::new();
            file.spawn(Mesh3d(sea.clone()));
            let scene = w.resource_mut::<Assets<Scene>>().add(Scene::new(file));
            let root = w.spawn((super::super::LetsGoScene("route1".into(), 1), SceneRoot(scene.clone()), Transform::default())).id();
            let node_a = w.spawn((Transform::default(), ChildOf(root))).id();
            let node_b = w.spawn((Transform::from_xyz(0., 0.5, 1.), ChildOf(root))).id();
            w.entity_mut(node_a).insert(Transform::from_xyz(0., 0.5, 0.));
            w.spawn((Transform::default(), ChildOf(node_a), Mesh3d(sea.clone())));
            let t1 = w.spawn((Transform::from_xyz(0., 0.5, 0.), ChildOf(node_a), Mesh3d(shared.clone()))).id();
            let t2 = w.spawn((Transform::from_xyz(0., 0.5, 0.), ChildOf(node_b), Mesh3d(shared.clone()))).id();
            // The first settle (the instance's own): the sea is lifted once and marked settled.
            run_settle(&mut w, root);
            // Read again: the raw sea is back under the same id.
            w.resource_mut::<Assets<Mesh>>().insert(sea.id(), tri(1.)).unwrap();
            w.write_message(AssetEvent::<Scene>::Modified { id: scene.id() });
            Fix { w, root, sea, things: [t1, t2] }
        }
        fn run_settle(w: &mut World, root: Entity) {
            w.run_system_once(
                move |mut c: Commands,
                      roots: Query<&super::super::LetsGoScene>,
                      children: Query<&Children>,
                      mut parts: Query<(&mut Transform, Option<&ChildOf>)>,
                      drawn: Query<&Mesh3d>,
                      scenery: Res<super::super::models::Scenery>,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut settled: ResMut<super::super::SettledMeshes>| {
                    let scene = roots.get(root).unwrap();
                    super::super::settle(root, scene, &mut c, &children, &mut parts, &drawn, &scenery, &mut meshes, &mut settled).unwrap();
                },
            )
            .unwrap();
        }
        fn ys(w: &World, id: AssetId<Mesh>) -> Vec<f32> {
            match w.resource::<Assets<Mesh>>().get(id).unwrap().attribute(Mesh::ATTRIBUTE_POSITION) {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| v[1]).collect(),
                _ => panic!("no positions"),
            }
        }
        /// (a) The scene is not made again: the raw sea is lifted once, at once, by the modified-scene system alone.
        #[test]
        fn a_raw_mesh_put_back_is_lifted_at_once_though_the_scene_is_not_made_again() {
            let mut f = read_again();
            assert_eq!(ys(&f.w, f.sea.id()), vec![0.; 3], "read again: raw");
            // One schedule run twice, like the game's Update: the system's message reader keeps its place between runs. (`run_system_once` builds a
            // fresh reader each call, which reads the same message again; that is the harness, not the game.)
            let mut update = Schedule::default();
            update.add_systems(super::super::unsettle_modified_scenes);
            update.run(&mut f.w);
            assert_eq!(ys(&f.w, f.sea.id()), vec![0.5; 3], "lifted exactly once, with no settle after it");
            update.run(&mut f.w);
            assert_eq!(ys(&f.w, f.sea.id()), vec![0.5; 3], "a further run with no new message lifts nothing");
        }
        /// (b) The scene is made again too (Bevy did not drop the event): the instance's `settle` finds the mesh lifted and skips it. The order is the game's own: Update (the modified-scene system) runs before the SpawnScene schedule that makes the scene again.
        #[test]
        fn a_scene_made_again_after_the_relift_lifts_nothing_twice() {
            let mut f = read_again();
            f.w.run_system_once(super::super::unsettle_modified_scenes).unwrap();
            run_settle(&mut f.w, f.root);
            assert_eq!(ys(&f.w, f.sea.id()), vec![0.5; 3]);
        }
        /// (c) The things moved whole by transform are not moved a second time by the relift.
        #[test]
        fn the_things_drawn_by_shared_meshes_are_not_moved_again() {
            let mut f = read_again();
            let before: Vec<f32> = f.things.iter().map(|e| f.w.get::<Transform>(*e).unwrap().translation.y).collect();
            f.w.run_system_once(super::super::unsettle_modified_scenes).unwrap();
            let after: Vec<f32> = f.things.iter().map(|e| f.w.get::<Transform>(*e).unwrap().translation.y).collect();
            assert_eq!(before, after, "a kept instance's shared things stay where the first settle put them");
        }
    }
    /// C32 (map-seam-lines): the two sides of a border wear one tint: both maps ask for the shared edge tint and get the same colour, and at the
    /// edge the blend gives that tint itself (equal, not nearly equal).
    #[test]
    fn the_two_sides_of_a_border_wear_one_tint() {
        let (a, b) = ([0.9f32, 1.1, 0.7], [0.8f32, 1.3, 0.6]);
        // Both measured: the map whose id sorts first gives it, whichever side asks.
        assert_eq!(super::border_tint("route1", Some(a), "viridian_city", Some(b)), super::border_tint("viridian_city", Some(b), "route1", Some(a)));
        assert_eq!(super::border_tint("route1", Some(a), "viridian_city", Some(b)), Some(a));
        // Only the neighbour measured one (a map on FireRed's ground against a model's): that one, from either side.
        assert_eq!(super::border_tint("route1", None, "viridian_city", Some(b)), Some(b));
        assert_eq!(super::border_tint("viridian_city", Some(b), "route1", None), Some(b));
        // At the edge the tint itself, for any far colour; away from it the far colour.
        let far = [1.0f32 / 3.0, 0.1, 2.0 / 3.0];
        assert_eq!(super::edge_blend(far, a, 1.), a);
        assert_eq!(super::edge_blend(far, a, 0.), far);
    }
}

#[cfg(test)]
mod keep_scenes_tests {
    use super::*;
    use bevy::scene::ScenePlugin;

    /// held-map-set-door-lift, through the real path: `keep_scenes` as a system on the shipped world data and Bevy's own asset server, the
    /// player moved through the real doors by `Simulation::place`. Every outdoor map has a scene file, rooms have none (as shipped).
    ///   - Pallet Town: its set is drawn and held, nothing kept;
    ///   - in through the door to the player's home: the room is drawn, Pallet Town's whole set kept (the very handles it held);
    ///   - room to room (up to the bedroom and back down): the set stays kept, the same handles;
    ///   - back out to Pallet Town: the set is drawn again from the handles it kept, nothing kept;
    ///   - in again, then out to another set (Viridian City): Viridian's set is held, the Pallet Town maps not in it are let go;
    ///   - the Let's Go scenery turned off inside: nothing is held or kept, and turned on again inside, nothing outdoor comes back.
    #[test]
    fn the_outdoor_set_is_kept_through_a_building_and_let_go_for_another_set() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "pallet");
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut scenery = models::Scenery::default();
        for m in world.maps.iter().filter(|m| !m.indoor) {
            scenery.scenes.insert(m.id.clone(), vec![format!("fx/{}_0.glb", m.id)]);
        }
        let set = |m: &str| -> Vec<String> { in_view(&world, m).0.into_iter().map(|(id, _)| id).collect() };
        let sorted = |v: &[String]| -> Vec<String> {
            let mut v = v.to_vec();
            v.sort();
            v
        };
        let (pallet, viridian, home) = (set("pallet"), set("viridian"), set("home"));
        let gone: Vec<String> = pallet.iter().filter(|m| !viridian.contains(m)).cloned().collect();
        assert!(pallet.len() > 1 && !gone.is_empty(), "Pallet Town's set {pallet:?} must be more than one map and not all in Viridian's {viridian:?}");
        assert!(!world.map("pallet").indoor && world.map("home").indoor && world.map("bedroom").indoor);
        assert!(home.iter().all(|m| !scenery.scenes.contains_key(m)), "a room has no scene file: {home:?}");
        // The doors: where each one lands the player.
        let door = |from: &str, to: &str| world.map(from).warps.iter().find(|w| w.map == to).unwrap_or_else(|| panic!("{from} has no door to {to}")).to;
        let (into_home, into_bedroom, down_to_home, out_to_pallet) = (door("pallet", "home"), door("home", "bedroom"), door("bedroom", "home"), door("home", "pallet"));
        let viridian_spawn = world.map("viridian").spawn;

        let dir = firered_native_prototype::TestPath::new(format!("fr3d-keep-scenes-test-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin))
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(prefs)
            .insert_resource(scenery)
            .init_resource::<models::SceneResidency>()
            .add_systems(Update, keep_scenes);
        let go = |app: &mut App, map: &str, cell: Cell| {
            app.world_mut().resource_mut::<Simulation>().place(map, cell, None);
            app.update();
        };
        // (drawn, kept, the maps held with their handles' ids, sorted by map)
        let held = |app: &App| {
            let h = app.world().resource::<models::SceneResidency>();
            let mut ids: Vec<(String, Vec<AssetId<Scene>>)> = h.handles.iter().map(|(m, hs)| (m.clone(), hs.iter().map(|h| h.id()).collect())).collect();
            ids.sort();
            (h.now.clone(), h.kept.clone(), ids)
        };
        let maps = |ids: &[(String, Vec<AssetId<Scene>>)]| -> Vec<String> { ids.iter().map(|(m, _)| m.clone()).collect() };

        app.update();
        let (now, kept, outside) = held(&app);
        assert_eq!(now, pallet, "Pallet Town: its set is drawn");
        assert!(kept.is_empty(), "Pallet Town: nothing kept: {kept:?}");
        assert_eq!(maps(&outside), sorted(&pallet), "Pallet Town: its set is held");

        for (step, map, cell) in [("in through the door", "home", into_home), ("up the stairs", "bedroom", into_bedroom), ("down the stairs", "home", down_to_home)] {
            go(&mut app, map, cell);
            let (now, kept, ids) = held(&app);
            assert_eq!(now, set(map), "{step}: the room is drawn");
            assert_eq!(sorted(&kept), sorted(&pallet), "{step}: Pallet Town's whole set is kept");
            assert_eq!(ids, outside, "{step}: the very handles Pallet Town held, none let go or asked for again");
        }

        go(&mut app, "pallet", out_to_pallet);
        let (now, kept, ids) = held(&app);
        assert_eq!(now, pallet, "back out: Pallet Town's set is drawn");
        assert!(kept.is_empty(), "back out: nothing kept: {kept:?}");
        assert_eq!(ids, outside, "back out: drawn from the handles kept, nothing asked for again");

        go(&mut app, "home", into_home);
        go(&mut app, "viridian", viridian_spawn);
        let (now, kept, ids) = held(&app);
        assert_eq!(now, viridian, "out to another set: Viridian's set is drawn");
        assert!(kept.is_empty(), "out to another set: nothing kept: {kept:?}");
        assert_eq!(maps(&ids), sorted(&viridian), "out to another set: exactly Viridian's set is held");
        assert!(gone.iter().all(|m| !maps(&ids).contains(m)), "out to another set: the Pallet Town maps not in Viridian's set are let go: {gone:?}");

        go(&mut app, "home", into_home);
        assert_eq!(sorted(&held(&app).1), sorted(&viridian), "inside again: Viridian's set is kept");
        app.world_mut().resource_mut::<Preferences>().letsgo_scenery = false;
        app.update();
        let (now, kept, ids) = held(&app);
        assert!(now.is_empty() && kept.is_empty() && ids.is_empty(), "scenery off inside: nothing held or kept: {now:?} {kept:?} {ids:?}");
        app.world_mut().resource_mut::<Preferences>().letsgo_scenery = true;
        app.update();
        let (now, kept, ids) = held(&app);
        assert_eq!(now, home, "scenery on again inside: the room is drawn");
        assert!(kept.is_empty() && ids.is_empty(), "scenery on again inside: nothing outdoor comes back: {kept:?} {ids:?}");
    }
}

#[cfg(test)]
mod keep_scenes_ahead_tests {
    use super::*;
    use bevy::asset::{io::Reader, AssetLoader, LoadContext};
    use bevy::scene::ScenePlugin;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Whether the stand-in reader lets a scene file land (only this test's app reads through it).
    static OPEN: AtomicBool = AtomicBool::new(false);
    /// The tests of this module share `OPEN`, so they run one at a time.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    /// Stands in for the glTF reader only: a `.glb` is an empty scene labelled `Scene0`, and its read does not end while `OPEN` is false. The asset
    /// server, the load states and `keep_scenes` are the real ones.
    #[derive(Default)]
    struct GatedScenes;
    impl AssetLoader for GatedScenes {
        type Asset = Scene;
        type Settings = bevy::gltf::GltfLoaderSettings;
        type Error = std::io::Error;
        async fn load(&self, _: &mut dyn Reader, _: &Self::Settings, load: &mut LoadContext<'_>) -> Result<Scene, Self::Error> {
            while !OPEN.load(Ordering::SeqCst) {
                bevy::tasks::futures_lite::future::yield_now().await;
            }
            load.add_labeled_asset("Scene0".to_string(), Scene::new(bevy::ecs::world::World::new()));
            Ok(Scene::new(bevy::ecs::world::World::new()))
        }
        fn extensions(&self) -> &[&str] {
            &["glb"]
        }
    }

    /// The real `keep_scenes` system on the real world data in Bevy's asset server (the stand-in reader gated by `OPEN`), starting on Pallet Town;
    /// the returned path keeps the fixture files alive.
    fn keep_app(world: &firered_native_prototype::World) -> (App, firered_native_prototype::TestPath) {
        let game = firered_native_prototype::Game::new(world, "pallet");
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-keep-ahead-test-{}", firered_native_prototype::test_run_id()));
        let mut scenery = models::Scenery::default();
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let file = format!("fx/{}_0.glb", m.id);
            std::fs::create_dir_all(dir.join(&file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(&file), b"fixture").unwrap();
            scenery.scenes.insert(m.id.clone(), vec![file]);
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin))
            .init_asset_loader::<GatedScenes>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(prefs)
            .insert_resource(scenery)
            .init_resource::<models::SceneResidency>()
            .add_systems(Update, keep_scenes);
        (app, dir)
    }

    /// crossing-ahead, `keep_scenes` itself (the real system on the real world data, Bevy's asset server): at Pallet Town's top border, while a
    /// drawn file is still being read nothing is asked ahead; the frame the drawn set is in, the files of the nearest border (Route 1) are asked,
    /// and on every frame after the same handles are held: none is asked again.
    #[test]
    fn nothing_is_asked_ahead_while_a_drawn_file_is_pending_and_the_nearest_border_is_asked_once_none_is() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let here: Vec<String> = in_view(&world, "pallet").0.into_iter().map(|(id, _)| id).collect();
        let mut want: Vec<String> = in_view(&world, "route1").0.into_iter().map(|(id, _)| id).filter(|id| !here.contains(id) && !world.map(id).indoor).collect();
        want.sort();
        assert!(!want.is_empty(), "Route 1's view brings maps Pallet Town's does not");
        let top = Cell(world.map("pallet").width() as i32 / 2, 0);
        OPEN.store(false, Ordering::SeqCst);
        let (mut app, _dir) = keep_app(&world);
        app.world_mut().resource_mut::<Simulation>().place("pallet", top, None);
        let ahead = |app: &App| {
            let h = app.world().resource::<models::SceneResidency>();
            let mut ids: Vec<(String, Vec<AssetId<Scene>>)> = h.ahead.iter().map(|(m, hs)| (m.clone(), hs.iter().map(|h| h.id()).collect())).collect();
            ids.sort();
            ids
        };
        for _ in 0..30 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
            assert!(ahead(&app).is_empty(), "a drawn file is still being read: nothing is asked ahead");
        }
        assert!(!app.world().resource::<models::SceneResidency>().handles.is_empty(), "the drawn set is asked");
        OPEN.store(true, Ordering::SeqCst);
        let mut frames = 0;
        while ahead(&app).is_empty() {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
            frames += 1;
            assert!(frames < 3000, "the drawn set never came in, or the ahead files were never asked");
        }
        let first = ahead(&app);
        assert_eq!(first.iter().map(|(m, _)| m.clone()).collect::<Vec<_>>(), want, "exactly the nearest border's new maps");
        assert_eq!(app.world().resource::<models::SceneResidency>().ahead_via.as_deref(), Some("route1"));
        for _ in 0..20 {
            app.update();
            assert_eq!(ahead(&app), first, "the same files are held every frame after: none is asked again");
        }
        OPEN.store(false, Ordering::SeqCst);
    }

    /// crossing-ahead, `keep_scenes`: after a fly (a warp, a whiteout, a walk over a border that was not the held one) the files held ahead for the
    /// old place are let go on the frame of arrival, while the new drawn set is still being read, if the new place's plan does not name them; and
    /// nothing new is asked in that time. (Before: they stayed held on top of the new drawn set until it was in.)
    #[test]
    fn files_held_ahead_for_the_old_place_are_let_go_on_arrival_while_the_new_drawn_set_loads() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (mut app, _dir) = keep_app(&world);
        let held_ahead = |app: &App| {
            let mut ids: Vec<String> = app.world().resource::<models::SceneResidency>().ahead.keys().cloned().collect();
            ids.sort();
            ids
        };
        OPEN.store(true, Ordering::SeqCst);
        let top = Cell(world.map("pallet").width() as i32 / 2, 0);
        app.world_mut().resource_mut::<Simulation>().place("pallet", top, None);
        let mut frames = 0;
        while held_ahead(&app).is_empty() {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
            frames += 1;
            assert!(frames < 3000, "the ahead files were never asked");
        }
        let old = held_ahead(&app);
        // Fly to Cinnabar Island with the reader closed again: its drawn files are on their way, so `pending` is above 0.
        OPEN.store(false, Ordering::SeqCst);
        let there = world.map("cinnabar_island");
        let mid = Cell(there.width() as i32 / 2, there.height() as i32 / 2);
        app.world_mut().resource_mut::<Simulation>().place("cinnabar_island", mid, None);
        let drawn: Vec<String> = in_view(&world, "cinnabar_island").0.into_iter().map(|(id, _)| id).collect();
        assert!(old.iter().any(|m| !drawn.contains(m)), "some map held ahead at Pallet is not drawn at Cinnabar: {old:?}");
        let named = files_ahead_plan(&world, "cinnabar_island", (mid.0, mid.1), None, 0, 0, u64::MAX, &|_| 0, &|_| true).expect("outdoors").1;
        for _ in 0..5 {
            app.update();
            assert!(app.world().resource::<models::SceneResidency>().pending("cinnabar_island", &|_| false) > 0, "the new drawn set is still loading");
            let now = held_ahead(&app);
            assert!(now.iter().all(|m| named.contains(m)), "held ahead {now:?} is not what Cinnabar's plan names {named:?}: the old place's files are let go on arrival");
            assert!(now.iter().all(|m| old.contains(m)), "nothing new is asked while the drawn set loads: {now:?}");
        }
        OPEN.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod piece_animation_tests {
    use super::*;

    fn piece(anim: Option<std::sync::Arc<super::super::scene_anim::SceneAnimData>>) -> models::RoomPiece {
        models::RoomPiece { scene: None, joins: None, mirror: None, anim, react: 0., whole: None, size: Vec3::ONE, stand: None, base_back: 0., bottom: 0., unbound: false, repeat: false, rest: None, tops: None, door: None, lamp: None, lamp_mesh: None, run: None, fitted: Vec::new() }
    }

    /// `animate_piece` (the step `spawn_room` takes for every drawing of a piece): a piece with a sidecar's clip gets `SceneAnimRoot` with that
    /// clip and start 0; a piece with none gets nothing.
    #[test]
    fn a_drawing_of_a_piece_with_a_clip_plays_it_from_zero_and_one_without_stays_still() {
        let clip = std::sync::Arc::new(
            super::super::scene_anim::parse(r#"{"frames":100,"fps":30,"materials":{"pc02":{"Tex01_Translate_U":{"kind":3,"keys":[[0,0.0],[99,3.0]]}}}}"#).unwrap(),
        );
        let mut world = bevy::ecs::world::World::new();
        let (moving, still) = {
            let mut commands = world.commands();
            let mut a = commands.spawn_empty();
            animate_piece(&mut a, &piece(Some(clip.clone())));
            let a = a.id();
            let mut b = commands.spawn_empty();
            animate_piece(&mut b, &piece(None));
            (a, b.id())
        };
        world.flush();
        let root = world.get::<super::super::scene_anim::SceneAnimRoot>(moving).expect("the piece with a clip plays it");
        assert_eq!(*root.data, *clip);
        assert_eq!(root.clock_start, Some(0.));
        assert!(root.bound.is_none(), "bound when the scene instance is ready, not before");
        assert!(world.get::<super::super::scene_anim::SceneAnimRoot>(still).is_none());
    }
}

#[cfg(test)]
mod exit_light_tests {
    use super::*;

    /// The owner's photos (v0.19.4): the exit light was a solid cream/blue slab over the mat. It is light: added over what is behind it.
    #[test]
    fn the_exit_light_is_added_light_and_not_a_solid() {
        let m = exit_material();
        assert!(m.unlit);
        assert!(matches!(m.alpha_mode, AlphaMode::Add), "{:?}", m.alpha_mode);
    }

    /// S1 point 2 (the owner on Route 19's sea): the old block world's wave marks (a block 0.45 x 0.015 x 0.08 on every third water cell) floated
    /// 0.52 over an overlay map's sea, 395 of them on Route 19. A map drawn from Let's Go's terrain has water cells and spawns none.
    #[test]
    fn an_overlay_map_with_water_cells_spawns_no_wave_marks() {
        use bevy::ecs::system::RunSystemOnce;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.map("route19").clone();
        assert!(map.tiles.iter().any(|r| r.contains('W')), "Route 19 has water cells");
        let mut bevy_world = bevy::ecs::world::World::new();
        bevy_world.insert_resource(Assets::<Mesh>::default());
        let mut art = Art::default();
        art.colors = vec![Handle::default(); 64];
        let preferences = Preferences::load(std::path::PathBuf::from("no-such-preferences.ini"));
        let kit = models::Kit::default();
        let ground = models::Heights::new(1, map.tiles[0].len() + 1, map.tiles.len() + 1, vec![0.; (map.tiles[0].len() + 1) * (map.tiles.len() + 1)]);
        let marks = bevy_world
            .run_system_once(move |mut c: Commands, mut meshes: ResMut<Assets<Mesh>>| {
                spawn_map_blocks(&mut c, &art, &mut meshes, &map, &preferences, &kit, Some(&ground), false);
            })
            .map(|_| ())
            .ok();
        assert!(marks.is_some());
        let mut q = bevy_world.query::<&Transform>();
        let n = q.iter(&bevy_world).filter(|t| (t.scale - Vec3::new(0.45, 0.015, 0.08)).abs().max_element() < 1e-6).count();
        assert_eq!(n, 0, "no wave mark floats over the water of an overlay map");
    }

    /// vp-room-exit-pane (G21): the camera behind RED in the doorway stands beyond the pane (the pane is at the opening's outer edge): the pane
    /// is between it and him, so it is not drawn; from inside the room, looking out, it is. The Lab's way out (6, 11), the mat inside at (6, 10).
    #[test]
    fn the_pane_of_a_way_out_is_not_drawn_with_the_camera_outside_it() {
        let out = (0., 1.);                                        // from the mat (6, 10) to the opening (6, 11)
        let at = Vec3::new(6., 0.65, 11.5);                       // the pane, across the outer edge
        assert!(!exit_pane_seen(Vec3::new(6., 2.4, 14.), at, out), "the camera behind RED in the doorway: the pane is between them");
        assert!(exit_pane_seen(Vec3::new(6., 2.4, 7.), at, out), "from inside the room, looking out at the daylight");
        assert!(exit_pane_seen(Vec3::new(6., 2.4, 11.5), at, out), "on the pane's own plane it is edge on, kept");
        let west = (-1., 0.);                                      // a way out to the west: the pane at x = 4.5 over an opening at x = 5
        assert!(!exit_pane_seen(Vec3::new(2., 2., 6.), Vec3::new(4.5, 0.65, 6.), west));
        assert!(exit_pane_seen(Vec3::new(9., 2., 6.), Vec3::new(4.5, 0.65, 6.), west));
    }

    /// BUG-24511ded (map-pause-left), the amount of a neighbour's ground made in one frame: a slice whose time is up makes one row of the
    /// drawn lattice and hands back the next, so no frame after a crossing builds a whole map's ground.
    #[test]
    fn a_slice_whose_time_is_up_makes_one_row_of_ground() {
        use bevy::ecs::system::RunSystemOnce;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.map("route1").clone();
        let ground = models::Heights::new(2, map.tiles[0].len(), map.tiles.len(), vec![0.; map.tiles[0].len() * map.tiles.len() * 4]);
        let rows = ground_row_count(&map, &ground);
        assert!(rows > 40, "{rows}");
        let mut bevy_world = bevy::ecs::world::World::new();
        bevy_world.insert_resource(Assets::<Mesh>::default());
        let mut art = Art::default();
        art.colors = vec![Handle::default(); 64];
        let made = bevy_world
            .run_system_once(move |mut c: Commands, mut meshes: ResMut<Assets<Mesh>>| {
                let gone = std::time::Instant::now();
                [0, 1, rows / 2].map(|row| spawn_ground_rows(&mut c, &art, &mut meshes, &map, &ground, None, false, 0., &|_, _| [1.; 3], &|_, _| None, row, Some(gone)))
            })
            .unwrap();
        assert_eq!(made, [1, 2, rows / 2 + 1]);
    }

    /// vp-ledge-end (D-1273, G11): a ledge lip tapers to a point at each end of its drawn stretch, whole in the middle.
    #[test]
    fn a_ledge_lip_ends_in_a_point_at_each_end_of_its_drawn_stretch() {
        let t = lip_taper(&[true; 9], 0.125);
        assert_eq!(t.len(), 9);
        assert_eq!((t[0], t[8]), (0.0, 0.0), "a point at both ends of a run");
        assert!((t[1] - 0.5).abs() < 1e-6 && (t[7] - 0.5).abs() < 1e-6, "half the round a step in: {t:?}");
        assert!(t[2..=6].iter().all(|v| (*v - 1.0).abs() < 1e-6), "the whole round from LIP_TAPER on: {t:?}");
    }

    /// Where the ground stops falling across the ledge the lip stops too, and its end is a point there as well (not only at the run's ends).
    #[test]
    fn a_ledge_lip_ends_in_a_point_where_the_ground_stops_falling_across_the_ledge() {
        let t = lip_taper(&[true, true, true, true, true, false, false, true, true, true, true, true], 0.125);
        assert_eq!(t[4], 0.0, "the last drawn sample before the gap is a point");
        assert_eq!(t[7], 0.0, "the first drawn sample after the gap is a point");
        assert!(t[3] > 0.0 && t[3] < 1.0 && t[8] > 0.0 && t[8] < 1.0);
        assert_eq!(t[0], 0.0);
        assert_eq!(t[11], 0.0);
        assert_eq!(t[5], 0.0, "an undrawn sample carries no round");
    }

    /// A run too short to grow a whole round never reaches one (its middle is the highest point of the taper).
    #[test]
    fn a_short_ledge_lip_never_exceeds_its_taper() {
        let t = lip_taper(&[true; 3], 0.125);
        assert_eq!(t, vec![0.0, 0.5, 0.0]);
    }
}

#[cfg(test)]
mod piece_budget_tests {
    use super::*;

    /// What a frame may do for a fill made ahead: the frame the cells end builds no mesh, then one part a frame, the sea last.
    #[test]
    fn a_frame_builds_at_most_one_part_of_the_fill_made_ahead() {
        assert_eq!(finish_step(true, 0), Finish::Rows);
        let after: Vec<Finish> = (0..3).map(|parts| finish_step(false, parts)).collect();
        assert_eq!(after, [Finish::Lawns, Finish::Ground, Finish::Sea]);
    }

    /// The crossing's scenes are released by their nodes, not by their count (frame-stutter-cause): two scenes of 3000 nodes and two of 100
    /// are not one frame's work (Route 1's crossing spawned 8446 nodes in one frame, 38 ms). The first goes alone, then the next, then the two small.
    #[test]
    fn waiting_scenes_are_released_by_their_nodes_and_the_first_always_goes() {
        let mut waiting = vec![3000usize, 3000, 100, 100];
        let mut frames = Vec::new();
        while !waiting.is_empty() {
            let n = pieces_within_budget(waiting.iter().copied(), PIECE_NODES_PER_FRAME);
            frames.push(n);
            waiting.drain(..n);
        }
        assert_eq!(frames, vec![1, 1, 2]);
    }

    #[test]
    fn small_scenes_go_together_up_to_the_budget_and_no_frame_is_empty() {
        assert_eq!(pieces_within_budget([500usize; 10], 2000), 4);
        assert_eq!(pieces_within_budget([2000usize, 1], 2000), 1);
        assert_eq!(pieces_within_budget([1usize; 50], 2000), 50);
        assert_eq!(pieces_within_budget(Vec::<usize>::new(), 2000), 0);
        assert_eq!(pieces_within_budget([usize::MAX, 5], usize::MAX), 2);
    }
}

#[cfg(test)]
mod settle_queue_tests {
    use super::*;
    use bevy::prelude::World;
    use std::collections::VecDeque;

    fn roots(n: usize) -> (World, Vec<Entity>) {
        let mut w = World::new();
        let es = (0..n).map(|_| w.spawn(Unsettled).id()).collect();
        (w, es)
    }

    /// PAUSE-LEFT-1221 cut 3: one queued scene a frame, in the order they were instanced.
    #[test]
    fn one_scene_a_frame_from_the_settle_queue() {
        let (w, es) = roots(3);
        let mut q: VecDeque<Entity> = es.iter().copied().collect();
        let alive = |e: Entity| w.get::<Unsettled>(e).is_some();
        assert_eq!(settle_turn(&mut q, 1, alive), vec![es[0]]);
        assert_eq!(settle_turn(&mut q, 1, alive), vec![es[1]]);
        assert_eq!(q.len(), 1);
    }

    /// A root despawned before its turn is dropped without taking the turn: the next one is settled.
    #[test]
    fn a_root_gone_before_its_turn_is_dropped_not_settled() {
        let (mut w, es) = roots(3);
        w.despawn(es[0]);
        let mut q: VecDeque<Entity> = es.iter().copied().collect();
        let got = settle_turn(&mut q, 1, |e| w.get::<Unsettled>(e).is_some());
        assert_eq!(got, vec![es[1]], "the gone root is skipped, not counted as a frame's one");
    }

    /// A door, a Fly, a setting or a new game (`all_at_once`: n is `usize::MAX`) settles every queued scene in its frame.
    #[test]
    fn all_at_once_settles_every_queued_scene() {
        let (w, es) = roots(4);
        let mut q: VecDeque<Entity> = es.iter().copied().collect();
        assert_eq!(settle_turn(&mut q, usize::MAX, |e| w.get::<Unsettled>(e).is_some()), es);
        assert!(q.is_empty());
    }

    /// `rebuild` shows every kept scene every time it runs: one that waits for its settle stays hidden, else a crossing during the queue would draw it
    /// at the importer's height.
    #[test]
    fn an_unsettled_scene_stays_hidden_through_a_rebuild() {
        assert_eq!(kept_visibility(true), Visibility::Hidden);
        assert_eq!(kept_visibility(false), Visibility::Inherited);
    }

    /// The player's own map is never a later scene (`defers_scene`), so it is settled in its own frame, as before.
    #[test]
    fn the_players_own_map_is_settled_in_its_own_frame() {
        assert!(!defers_scene(true, "route2", "route2"));
        assert!(!is_settled_later(false, true), "a scene made whole is settled at once, moved map or not");
    }

    /// A map the correction did not move has nothing to settle: its scenes are never queued or hidden, deferred or not.
    #[test]
    fn a_map_the_correction_did_not_move_is_never_queued_or_hidden() {
        assert!(!is_settled_later(true, false));
        assert!(is_settled_later(true, true));
    }

    /// A deferred scene root carries the mark `settle_scene` reads; a root made whole does not.
    #[test]
    fn only_a_deferred_scene_root_is_marked_later() {
        let mut w = World::new();
        let later = w.spawn(deferred_scene_root(Handle::default(), Transform::default(), "route3", 0)).id();
        let whole = w.spawn((SceneRoot(Handle::default()), Transform::default(), LetsGoScene("route2".into(), 0))).id();
        assert!(w.get::<LaterScene>(later).is_some());
        assert!(w.get::<LaterScene>(whole).is_none());
    }
}

#[cfg(test)]
mod deferred_scene_tests {
    use super::*;

    /// PAUSE-LEFT-1221 cut 2: a border's crossing defers the scenes of the maps it brings into view, further out than the player's own.
    #[test]
    fn a_crossing_defers_the_scenes_of_the_maps_it_brings_into_view() {
        assert!(defers_scene(true, "route3", "route2"));
        assert!(defers_scene(true, "pewter", "route2"));
    }

    /// The player's own map is whole in the frame it is first seen: never deferred; and a door, a Fly, a setting or a new game (no crossing) defers nothing.
    #[test]
    fn the_players_own_map_and_every_non_crossing_rebuild_are_whole_at_once() {
        assert!(!defers_scene(true, "route2", "route2"), "his own map");
        assert!(!defers_scene(false, "route3", "route2"), "a door or a Fly");
        assert!(!defers_scene(false, "route2", "route2"));
    }

    /// A deferred scene root is found by the kept-scenes loop of `rebuild` (it asks for the scene, a transform and a visibility) and by the scenery check
    /// (it counts as waiting): else the next rebuild would spawn the scene again.
    #[test]
    fn a_deferred_scene_root_is_found_by_the_kept_loop_and_reads_as_waiting() {
        let mut world = bevy::prelude::World::new();
        let e = world.spawn(deferred_scene_root(Handle::default(), Transform::from_xyz(1., 2., 3.), "route3", 4)).id();
        let mut kept = world.query::<(Entity, &LetsGoScene, &mut Transform, &mut Visibility)>();
        let found: Vec<_> = kept.iter_mut(&mut world).map(|(en, sc, t, _)| (en, sc.0.clone(), sc.1, t.translation)).collect();
        assert_eq!(found, vec![(e, "route3".to_string(), 4, Vec3::new(1., 2., 3.))]);
        let mut waiting = world.query_filtered::<(), (With<Deferred>, Without<AheadPiece>)>();
        assert_eq!(waiting.iter(&world).count(), 1, "the scenery check counts it as a piece waiting for its scene");
        assert!(world.entity(e).get::<SceneRoot>().is_none(), "no scene instance yet: nothing is copied");
    }

    fn scene_of(nodes: usize) -> Scene {
        let mut w = bevy::prelude::World::new();
        for _ in 0..nodes {
            w.spawn_empty();
        }
        Scene::new(w)
    }

    /// The release: nearest first, up to the node budget a frame, the first always; each scene gets its root once and a later frame adds nothing.
    #[test]
    fn a_deferred_scene_is_given_its_root_once_nearest_first_within_the_budget() {
        let mut scenes = Assets::<Scene>::default();
        let (big_a, big_b, small) = (scenes.add(scene_of(1500)), scenes.add(scene_of(1500)), scenes.add(scene_of(100)));
        let mut world = bevy::prelude::World::new();
        let near = world.spawn(Deferred(big_a.clone())).id();
        let far = world.spawn(Deferred(big_b.clone())).id();
        let last = world.spawn(Deferred(small.clone())).id();
        let list = |world: &bevy::prelude::World| -> Vec<(f32, Entity, Handle<Scene>)> {
            [(1., near), (4., far), (9., last)].into_iter().filter_map(|(d, e)| world.get::<Deferred>(e).map(|x| (d, e, x.0.clone()))).collect()
        };
        let mut queue = bevy::ecs::world::CommandQueue::default();
        give_scenes(&mut Commands::new(&mut queue, &world), list(&world), &scenes, PIECE_NODES_PER_FRAME);
        queue.apply(&mut world);
        assert!(world.get::<SceneRoot>(near).is_some() && world.get::<Deferred>(near).is_none(), "the nearest goes first");
        assert!(world.get::<SceneRoot>(far).is_none(), "1500 + 1500 nodes are over a frame's 2000");
        let mut queue = bevy::ecs::world::CommandQueue::default();
        give_scenes(&mut Commands::new(&mut queue, &world), list(&world), &scenes, PIECE_NODES_PER_FRAME);
        queue.apply(&mut world);
        assert!(world.get::<SceneRoot>(far).is_some() && world.get::<SceneRoot>(last).is_some(), "the next frame: 1500 + 100 fit together");
        let mut queue = bevy::ecs::world::CommandQueue::default();
        give_scenes(&mut Commands::new(&mut queue, &world), list(&world), &scenes, PIECE_NODES_PER_FRAME);
        queue.apply(&mut world);
        assert_eq!(world.query::<&SceneRoot>().iter(&world).count(), 3, "nothing is given twice");
    }

    /// A door or a new game gives every waiting scene at once (`BorderTrees::all_at_once`: the budget is `usize::MAX`).
    #[test]
    fn with_no_budget_every_waiting_scene_goes_at_once() {
        let mut scenes = Assets::<Scene>::default();
        let handles: Vec<_> = (0..3).map(|_| scenes.add(scene_of(3000))).collect();
        let mut world = bevy::prelude::World::new();
        let es: Vec<Entity> = handles.iter().map(|h| world.spawn(Deferred(h.clone())).id()).collect();
        let list: Vec<_> = es.iter().zip(&handles).enumerate().map(|(i, (e, h))| (i as f32, *e, h.clone())).collect();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        give_scenes(&mut Commands::new(&mut queue, &world), list, &scenes, usize::MAX);
        queue.apply(&mut world);
        assert!(es.iter().all(|e| world.get::<SceneRoot>(*e).is_some() && world.get::<Deferred>(*e).is_none()));
    }
}

#[cfg(test)]
mod ahead_reach_tests {
    use super::*;

    /// frame-stutter-cause, the ground made in the crossing frame: a walk, a run, the bicycle and the Cycling Road's slope.
    #[test]
    fn the_faster_the_player_the_farther_ahead_the_ground_is_planned_and_a_walk_or_a_run_is_as_it_was() {
        for ticks in [16u8, 8, 32] {
            assert_eq!((ahead_reach(AHEAD_NEAR, ticks), ahead_reach(AHEAD_DROP, ticks)), (AHEAD_NEAR, AHEAD_DROP), "{ticks} frames a tile is as before");
        }
        assert_eq!(ahead_reach(AHEAD_NEAR, 6), 21, "the bicycle");
        assert_eq!(ahead_reach(AHEAD_NEAR, 4), 32, "the Cycling Road's slope");
        assert_eq!(ahead_reach(AHEAD_DROP, 4), 48);
        assert_eq!(ahead_limit(false, 16), AHEAD_NEAR);
        assert_eq!(ahead_limit(true, 16), AHEAD_DROP);
        assert_eq!(ahead_limit(false, 4), 32);
    }

    /// map-pause-left: the ground of a map beyond the one the player crosses into, that was not finished ahead, was made whole on the crossing's own frame
    /// (80 to 130 ms in the logs); it waits for `build_ahead`'s slices. The map he stands in, a map whose ground is whole, and every other rebuild are as before.
    #[test]
    fn a_crossing_leaves_the_ground_of_a_map_beyond_to_slices() {
        assert!(terrain_waits_for_slices(true, "viridian_city", "route1", false), "a map beyond, not finished ahead: it waits");
        assert!(!terrain_waits_for_slices(true, "route1", "route1", false), "the map the player stands in is made on the frame");
        assert!(!terrain_waits_for_slices(true, "viridian_city", "route1", true), "a map whose ground was made ahead is kept");
        assert!(!terrain_waits_for_slices(false, "viridian_city", "route1", false), "a door, a new game or a setting makes every map as before");
    }

    /// The maps left late are planned while they stay in view and are not whole, after the border's own plan, each in the view of the map he is on.
    #[test]
    fn the_maps_left_late_are_planned_while_in_view_and_not_whole() {
        let mut plan = vec![("route2".to_string(), "viridian_city".to_string())];
        let late = vec!["pewter".to_string(), "route2".to_string(), "route22".to_string(), "route21".to_string()];
        let in_view_now = vec!["route1".to_string(), "pewter".to_string(), "route2".to_string(), "route22".to_string()];
        late_plan(&mut plan, &late, &[map_tag("route22")], &in_view_now, "route1");
        assert_eq!(plan, vec![("route2".to_string(), "viridian_city".to_string()), ("pewter".to_string(), "route1".to_string())],
            "pewter is late and in view; route2 is planned already; route22 is whole; route21 is no longer in view");
        let mut none = Vec::new();
        late_plan(&mut none, &[], &[], &in_view_now, "route1");
        assert!(none.is_empty());
    }

    /// The pace the planners read: free movement's tiles a second (60 ticks / pace), else the step under way, else nothing (the last is kept).
    #[test]
    fn the_frames_a_tile_come_from_the_free_pace_or_the_step_under_way() {
        assert_eq!(ticks_a_tile(Some(3.75), None), Some(16));
        assert_eq!(ticks_a_tile(Some(7.5), None), Some(8));
        assert_eq!(ticks_a_tile(Some(10.), None), Some(6));
        assert_eq!(ticks_a_tile(Some(15.), Some(16)), Some(4), "free pace first");
        assert_eq!(ticks_a_tile(Some(0.), Some(4)), Some(4), "standing in free mode, a grid step under way");
        assert_eq!(ticks_a_tile(None, None), None);
        assert_eq!(ticks_a_tile(Some(0.), None), None);
    }

    /// At 4 frames a tile the ground of the neighbours of a map the size of Route 18 (about 63 ms in the crossing frame: 32 slices of 2 ms;
    /// twice that for the fills, scenery and people made in the same slices) is whole before the border; on foot nothing is planned earlier than
    /// before; and no more maps are ever held than the ones in view of the maps that touch this one.
    #[test]
    fn at_four_frames_a_tile_the_neighbours_ground_is_whole_before_the_border_and_no_more_maps_are_held() {
        let need_frames = 2 * (63.0 / AHEAD_SLICE_MS).ceil() as i32;
        let frames_before_border = |ticks: u8| ahead_reach(AHEAD_NEAR, ticks) * i32::from(ticks.min(16));
        assert!(frames_before_border(4) >= need_frames, "{} frames of slices before the border, {need_frames} needed", frames_before_border(4));
        assert!(frames_before_border(6) >= need_frames);
        assert!(frames_before_border(4) < need_frames * 4, "not planned absurdly early either");
        assert!(ahead_reach(AHEAD_NEAR, 4) * 4 >= need_frames && AHEAD_NEAR * 4 < need_frames, "at 8 tiles the old rule left 32 frames: that was the fault");
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut worst = (0usize, String::new());
        for m in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            let in_reach_of_a_neighbour: std::collections::HashSet<String> = m
                .connections
                .iter()
                .filter(|c| !world.map(&c.map).indoor)
                .flat_map(|c| in_view(&world, &c.map).0.into_iter().map(|(id, _)| id))
                .collect();
            let (w, h) = (m.width() as i32, m.height() as i32);
            for at in [(0, 0), (w / 2, h / 2), (w - 1, h - 1), (w / 2, 0), (0, h / 2)] {
                for ticks in [16u8, 6, 4] {
                    let plan = plan_for(&world, &m.id, at, ahead_limit(true, ticks), &|_| true);
                    let held: std::collections::HashSet<&String> = plan.iter().map(|(id, _)| id).collect();
                    assert!(held.iter().all(|id| in_reach_of_a_neighbour.contains(*id)), "{}: a map held that no neighbour has in view", m.id);
                    assert!(held.len() <= in_reach_of_a_neighbour.len(), "{}", m.id);
                    if held.len() > worst.0 {
                        worst = (held.len(), m.id.clone());
                    }
                    // on foot nothing is planned that the old limit did not plan
                    if ticks == 16 {
                        let old = plan_for(&world, &m.id, at, AHEAD_DROP, &|_| true);
                        assert_eq!(plan, old, "{}: a walk plans what it planned", m.id);
                    }
                }
            }
        }
        eprintln!("the most maps held at 4 frames a tile: {} ({})", worst.0, worst.1);
    }
}

#[cfg(test)]
mod view_set_golden_tests {
    use super::in_view;
    use std::collections::BTreeMap;

    /// route6-under-saffron: the maps `in_view` draws around every outdoor map, with their offsets, placed by the graph walk, as the importer's cut reads them
    /// (`tools/letsgo/view_set.py`, held against this by `test_view_set.py` through the same file). `FR_WRITE_VIEW_GOLDEN=1` writes the file.
    #[test]
    fn view_set_golden() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut now: BTreeMap<String, Vec<(String, i32, i32)>> = BTreeMap::new();
        for id in world.maps.iter().map(|m| m.id.clone()) {
            if world.map(&id).indoor {
                continue;
            }
            let drawn = in_view(&world, &id).0.into_iter().map(|(k, o)| (k, o.x.round() as i32, o.z.round() as i32)).collect();
            now.insert(id, drawn);
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/letsgo/view_set_golden.json");
        let text = serde_json::to_string_pretty(&now).unwrap();
        if std::env::var("FR_WRITE_VIEW_GOLDEN").is_ok() {
            std::fs::write(&path, text).unwrap();
            return;
        }
        let had: BTreeMap<String, Vec<(String, i32, i32)>> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(had, now, "the maps drawn around a map changed: run with FR_WRITE_VIEW_GOLDEN=1 and keep view_set.py the same");
    }
}

#[cfg(test)]
mod hole_rim_tests {
    use super::*;
    #[test]
    fn the_joint_is_whole_on_the_outline_and_gone_one_sample_out() {
        // 3 x 3 samples, the middle one a hole: the four corners round it are whole, the twelve others are not
        let mut holes = vec![false; 9];
        holes[4] = true;
        let whole = (0..=3).flat_map(|cj| (0..=3).map(move |ci| (ci, cj))).filter(|&(ci, cj)| joint_alpha(&holes, 3, 3, ci, cj) == 1.).count();
        assert_eq!(whole, 4);
        assert!((1..=2).all(|c| joint_alpha(&holes, 3, 3, c, c) == 1.));
        assert_eq!(joint_alpha(&holes, 3, 3, 0, 0), 0.);
        // the ring quad at the corner of the hole (sample 0) has exactly one whole corner: the one it shares with the hole
        let corners = [(0, 0), (0, 1), (1, 1), (1, 0)].map(|(ci, cj)| joint_alpha(&holes, 3, 3, ci, cj));
        assert_eq!(corners.iter().filter(|a| **a == 1.).count(), 1);
        assert!(!joint_diagonal(corners), "its whole corner is 2 (1, 1): the 0-2 diagonal starts at it");
        assert!(joint_diagonal([0., 1., 0., 0.]) && joint_diagonal([0., 0., 0., 1.]) && !joint_diagonal([1., 0., 0., 0.]) && !joint_diagonal([0., 1., 1., 0.]));
    }
    #[test]
    fn only_a_listed_outdoor_ring_sample_wears_the_joint() {
        assert!(wears_joint(false, true, false, b'.', false));
        assert!(!wears_joint(true, true, false, b'.', false), "a hole sample");
        assert!(!wears_joint(false, false, false, b'.', false), "an unlisted one");
        assert!(!wears_joint(false, true, true, b'.', false), "a cave");
        assert!(!wears_joint(false, true, false, b'W', false), "a water tile");
        assert!(!wears_joint(false, true, false, b'.', true), "a ledge quad");
    }
    #[test]
    fn a_corner_takes_the_mean_of_the_listed_samples_round_it() {
        // 3 samples across: sample 0 no hole and not listed, samples 1 and 2 holes with 32 and 7 (hundredths), 255 = not listed
        let (rim, holes) = ([255u8, 32, 7], [false, true, true]);
        assert!((hole_rim_corner(&rim, &holes, 3, 1, 1, 0) - 0.32).abs() < 1e-6, "a corner on the cut outline meets the model's edge");
        assert!((hole_rim_corner(&rim, &holes, 3, 1, 2, 0) - 0.195).abs() < 1e-6, "between two hole samples: their mean");
        assert_eq!(hole_rim_corner(&rim, &holes, 3, 1, 0, 0), 0., "no listed sample round it");
    }
    #[test]
    fn the_outline_corner_is_the_models_edge() {
        // holes [false, true], rim [8, 12] (hundredths): the corner between them is the mean of both listed samples
        assert!((hole_rim_corner(&[8, 12], &[false, true], 2, 1, 1, 0) - 0.10).abs() < 1e-6, "ring and hole sample both count");
        assert!((hole_rim_corner(&[8, 255], &[false, true], 2, 1, 1, 0) - 0.04).abs() < 1e-6, "a hole sample with no value counts as 0");
        assert!((hole_rim_corner(&[255, 12], &[false, true], 2, 1, 1, 0) - 0.12).abs() < 1e-6, "a ring sample with none is left out");
        assert_eq!(hole_rim_corner(&[255, 255, 255], &[true, true, true], 3, 1, 1, 0), 0., "a hole sample at the walked height is 0, not missing");
    }
    #[test]
    fn a_file_without_the_list_draws_as_before() {
        assert_eq!(hole_rim_corner(&[], &[false, true], 2, 1, 1, 0), 0.);
        assert_eq!(hole_rim_corner(&[], &[true, true, true], 3, 1, 2, 0), 0.);
    }
    #[test]
    fn the_walk_reads_the_walked_height_and_only_the_drawn_ground_eases() {
        // a flat walked height of 1.0; a hole of two samples (1, 2) of three whose rim is drawn 0.32 and 0.07 over it
        let mut g = models::Heights::new(1, 3, 1, vec![1.0; 3]);
        let before: Vec<f32> = [0.0f32, 0.5, 1.0, 1.5, 2.0].iter().map(|&x| g.at(x, 0.0)).collect();
        g.holes = vec![false, true, true];
        g.hole_rim = vec![255, 32, 7];
        let after: Vec<f32> = [0.0f32, 0.5, 1.0, 1.5, 2.0].iter().map(|&x| g.at(x, 0.0)).collect();
        assert_eq!(before, after, "the height RED stands on is the walked grid's, the rim does not move it");
        let drawn = hole_rim_corner(&g.hole_rim, &g.holes, 3, 1, 1, 0);
        assert!((g.at(1.0, 0.0) + drawn - 1.32).abs() < 1e-5, "the drawn ground at the cut outline is the model's edge, 0.32 over the walked height");
    }
}
#[cfg(test)]
mod hole_soil_tests {
    use super::*;

    /// hole-picture: a hole sample the model's ground covered wears that ground's weight; a lawn sample no dirt, a dirt sample whole dirt, the weight blended between;
    /// any sample without one keeps FireRed's cell (path_weight).
    #[test]
    fn a_marked_hole_sample_wears_the_models_weight_and_an_unmarked_one_the_cell() {
        let path = [0.5, 0.5, 0.5, 0.5];
        // 3 x 1 samples: lawn (2 of 9), dirt (9), no weight (255)
        let soil = [2u8, 9, 255];
        assert_eq!(hole_soil_weights(path, &soil, 3, 1, 2, 0), path, "an unmarked sample keeps the cell's weight");
        assert_eq!(hole_soil_weights(path, &[255u8; 3], 3, 1, 0, 0), path);
        assert_eq!(hole_soil_weights(path, &[], 3, 1, 0, 0), path, "an import with no key keeps the cell's weight");
        let lawn = hole_soil_weights(path, &[2, 2, 2], 3, 1, 1, 0);
        assert_eq!(lawn, [0.; 4], "a lawn sample is clean (no wash)");
        let dirt = hole_soil_weights(path, &[9, 9, 9], 3, 1, 1, 0);
        assert_eq!(dirt, [1.; 4], "a dirt sample is whole dirt");
        let edge = hole_soil_weights(path, &soil, 3, 1, 0, 0);
        assert!(edge[3] > edge[0], "the weight rises toward the dirt sample beside it: {edge:?}");
        assert_eq!(edge[0], 0.);
    }
}

#[cfg(test)]
mod pond_bank_tests {
    use super::pond_bank_quads;

    /// A body of two cells side by side has a wall on each of its six outer edges and none between the two cells; every wall runs from the ground's top to the floor.
    #[test]
    fn a_pond_of_two_cells_has_six_bank_walls_and_none_between_them() {
        let walls = pond_bank_quads(&[(3, 4), (4, 4)], 0.0, -0.4);
        assert_eq!(walls.len(), 6);
        assert!(walls.iter().all(|q| q[0][1] == 0.0 && q[1][1] == 0.0 && q[2][1] == -0.4 && q[3][1] == -0.4), "top to floor");
        assert!(walls.iter().all(|q| !(q[0][0] == 3.5 + 0.5 && q[1][0] == 4.0)), "nothing at the shared edge x = 4");
        assert!(!walls.iter().any(|q| q.iter().all(|p| p[0] == 4.0)), "no wall on the line between the two cells");
        let one = pond_bank_quads(&[(0, 0)], 0.0, -0.4);
        assert_eq!(one.len(), 4, "one cell: four walls");
        assert!(one.iter().any(|q| q.iter().all(|p| p[0] == 0.5)) && one.iter().any(|q| q.iter().all(|p| p[2] == -0.5)));
    }
}

#[cfg(test)]
mod pond_sunk_tests {
    use super::*;

    /// The ponds of a map with no made files lie POND_SINK under the kit's grass, not flush with it, and their bank walls run from the grass top to the bed.
    #[test]
    fn berry_forests_ponds_are_sunk_and_walled_to_the_bed() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let bodies = own_water_bodies(world.map("berry_forest"), false);
        assert!(!bodies.is_empty() && bodies.iter().all(|(level, _)| *level == -POND_SINK), "every body is sunk");
        let (level, cells) = &bodies[0];
        let mesh = pond_bank_mesh(cells, KIT_GROUND_TOP, *level - SEA_BED_UNDER);
        let walls = pond_bank_quads(cells, KIT_GROUND_TOP, *level - SEA_BED_UNDER).len();
        assert!(walls >= 4, "a body has at least four walls");
        assert_eq!(mesh.count_vertices(), walls * 4);
        assert_eq!(mesh.indices().map(|i| i.len()), Some(walls * 6));
        let ys: Vec<f32> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| p[1]).collect(),
            other => panic!("positions: {other:?}"),
        };
        assert!(ys.iter().all(|y| *y == KIT_GROUND_TOP || *y == *level - SEA_BED_UNDER), "top at the grass, foot at the bed");
    }
}

#[cfg(test)]
mod pond_foam_tests {
    use super::*;

    /// A two-cell pond has a foam strip on each of its six outer edges and none on the shared one; each lies 0.15 inside the shore at the sheet's level plus 0.002, with the
    /// donors' picture rates (0.69 a tile along the shore, v from 0.15 at the shore to 0.85).
    #[test]
    fn a_pond_of_two_cells_has_six_foam_strips_just_inside_its_shore() {
        let strips = pond_foam_strips(&[(3, 4), (4, 4)], -0.12);
        assert_eq!(strips.len(), 6);
        for (q, uv) in &strips {
            assert!(q.iter().all(|p| (p[1] - (-0.118)).abs() < 1e-6), "just over the sheet");
            assert_eq!([uv[0][1], uv[1][1], uv[2][1], uv[3][1]], [0.15, 0.15, 0.85, 0.85]);
        }
        // the strip along the north edge (z = 3.5) of cell (3, 4): shore line x 2.5..3.5 at z 3.5, inner line 0.15 further south
        let north = strips.iter().find(|(q, _)| q[0][2] == 3.5 && q[1][2] == 3.5 && q[0][0].min(q[1][0]) == 2.5).expect("the north strip of cell 3");
        assert!((north.0[2][2] - 3.65).abs() < 1e-6 && (north.0[3][2] - 3.65).abs() < 1e-6, "0.15 inside, towards the water");
        let (u0, u1) = (north.1[0][0], north.1[1][0]);
        assert!(((u1 - u0).abs() - FOAM_U_PER_TILE).abs() < 1e-5, "0.69 of picture along one tile of shore");
        assert!(!strips.iter().any(|(q, _)| q.iter().take(2).all(|p| p[0] == 3.5 && p[2] >= 3.5 && p[2] <= 4.5)), "no strip on the line between the cells");
    }
}

#[cfg(test)]
mod fill_true_size {
    use super::*;

    #[test]
    fn every_copy_is_inside_the_bound_and_the_copies_cover_the_run() {
        for (ww, dd, size) in [(1., 1., Vec3::new(1.4, 1., 1.)), (2., 1., Vec3::new(1.4, 1., 1.)), (6., 1., Vec3::new(1., 1., 1.)), (1., 1., Vec3::new(0.3, 1., 0.19)), (3., 2., Vec3::new(1., 1., 1.))] {
            let copies = fill_copies(ww, dd, size, false).unwrap_or_else(|| panic!("{ww} {dd} {size:?}: drawn"));
            let mut area = 0.;
            for (at, s) in &copies {
                assert!(s.x >= FILL_SCALE.0 - 1e-4 && s.x <= FILL_SCALE.1 + 1e-4 && s.z >= FILL_SCALE.0 - 1e-4 && s.z <= FILL_SCALE.1 + 1e-4 && s.y == 1., "{ww} {dd} {size:?} -> {s:?}");
                let (w, d) = (s.x * size.x, s.z * size.z);
                assert!(at.x.abs() + w / 2. <= ww / 2. + 1e-4 && at.y.abs() + d / 2. <= dd / 2. + 1e-4, "inside the run");
                area += w * d;
            }
            assert!((area - ww * dd).abs() < 1e-3, "{ww} {dd} {size:?}: the run is covered, {area}");
        }
    }

    #[test]
    fn a_piece_over_twice_its_run_is_not_drawn_and_a_bar_runs_the_length() {
        assert_eq!(fill_copies(1., 1., Vec3::new(4.93, 1., 1.92), false), None);
        assert_eq!(fill_copies(1., 1., Vec3::new(1., 1., 1.), false), Some(vec![(Vec2::ZERO, Vec3::ONE)]));
        let bar = fill_copies(7., 0.92, Vec3::new(1., 1., 1.), true).unwrap();
        assert!(bar.len() == 1 && (bar[0].1.x - 7.).abs() < 1e-5 && bar[0].1.z >= FILL_SCALE.0);
    }
}
#[cfg(test)]
mod open_edge_tests {
    use super::*;

    /// route24-sky-hole: a face closes every step between two quads that share an edge, and none is made where they agree.
    #[test]
    fn a_step_between_two_quads_is_closed_by_a_face() {
        let quad = |x: f32, y: f32| [Vec3::new(x, y, 0.), Vec3::new(x, y, 1.), Vec3::new(x + 1., y, 1.), Vec3::new(x + 1., y, 0.)];
        assert!(step_walls(&quad(1., 0.), Some(&quad(0., 0.)), None).is_empty());
        let walls = step_walls(&quad(1., 0.5), Some(&quad(0., 0.)), None);
        assert_eq!(walls.len(), 1);
        assert_eq!(walls[0].map(|p| (p.x, p.y, p.z)), [(1., 0., 0.), (1., 0., 1.), (1., 0.5, 1.), (1., 0.5, 0.)]);
        let above = [Vec3::new(0., 1., -1.), Vec3::new(0., 0.3, 0.), Vec3::new(1., 0.3, 0.), Vec3::new(1., 1., -1.)];
        assert_eq!(step_walls(&quad(0., 0.), None, Some(&above)).len(), 1);
    }

    /// Every map's made height file (FIRERED_MADE = an import's assets folder): lists the edges the hole ground leaves open before the faces, the list
    /// Route 24's cause is read from. Without the folder there is nothing to read and the test passes.
    #[test]
    fn the_open_edges_of_every_made_map_are_listed() {
        let Some(made) = std::env::var_os("FIRERED_MADE").map(std::path::PathBuf::from) else { return };
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(made.join("letsgo/scenery.json")).unwrap()).unwrap();
        let mut maps = 0;
        for (id, entry) in manifest.as_object().unwrap() {
            let (Some(m), Some(g)) = (world.maps.iter().find(|m| &m.id == id), models::heights_of(id, &made, entry)) else { continue };
            if g.holes.is_empty() {
                continue;
            }
            maps += 1;
            let cols = g.columns();
            let rows = g.holes.len() / cols.max(1);
            let mut fill = super::super::world_fill::hole_fill(&g.holes, cols, rows);
            super::super::world_fill::flat_ring(&mut fill, &g.holes, cols, &|i, j| {
                let at = |a: usize, b: usize| drawn_height(m, &g, &|_, _| None, lattice(&g, a), lattice(&g, b));
                let y = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
                y.iter().fold(f32::MIN, |a, b| a.max(*b)) - y.iter().fold(f32::MAX, |a, b| a.min(*b))
            });
            let none = |_: f32, _: f32| None;
            let quad = |i: usize, j: usize| fill[j * cols + i].then(|| ground_corners(m, &g, &none, i, j, true, 0.012));
            let mut open = Vec::new();
            for j in 0..rows {
                for i in 0..cols {
                    let Some(q) = quad(i, j) else { continue };
                    for wall in step_walls(&q, (i > 0).then(|| quad(i - 1, j)).flatten().as_ref(), (j > 0).then(|| quad(i, j - 1)).flatten().as_ref()) {
                        let rise = (0..2).map(|n| (wall[n].y - wall[3 - n].y).abs()).fold(0., f32::max);
                        open.push((wall[0].x, wall[0].z, wall[1].x, wall[1].z, rise));
                    }
                }
            }
            if !open.is_empty() {
                println!("{id}: {} open edge(s), the highest {:.2}: {:?}", open.len(), open.iter().fold(0f32, |a, e| a.max(e.4)), &open[..open.len().min(12)]);
            }
        }
        assert!(maps > 0, "no made map with a hole was read");
    }
}

#[cfg(test)]
mod sway_tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Marked(usize);

    /// cerulean-pieces: a written Transform sends a tree and every part of it to the graphics card again. A frame in which nothing moves marks
    /// nothing, and a tree that is hidden (the views built ahead, BorderTrees::ahead) is not swayed at all.
    #[test]
    fn a_frame_in_which_nothing_moves_marks_no_tree() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource({ let mut p = Preferences::load(std::path::PathBuf::from("no-such-preferences.ini")); p.effects = true; p })
            .insert_resource(battle_screen::Screen::new(true))
            .init_resource::<super::super::battle_director::Director>()
            .init_resource::<Gust>()
            .init_resource::<Marked>()
            .add_systems(Update, (sway, |q: Query<(), Changed<Transform>>, mut m: ResMut<Marked>| m.0 = q.iter().count()).chain());
        let tree = |phase| (Sway { base: Quat::IDENTITY, phase, amount: 0.05 }, Transform::default());
        app.world_mut().spawn((tree(1.0), Visibility::Inherited));
        app.world_mut().spawn((tree(2.0), Visibility::Hidden));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Marked>().0, 0, "no time has passed, nothing moved");
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(1));
        app.update();
        assert_eq!(app.world().resource::<Marked>().0, 1, "the seen tree sways, the hidden one does not");
    }
}

#[cfg(test)]
mod sway_seen_tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Marked(Vec<Entity>);

    /// BUG-20df8f14: most trees of the border fill stand outside the picture. One no mesh of which was drawn (camera or shadow) is not
    /// written again; a seen one and one still loading sway.
    #[test]
    fn a_tree_nothing_of_which_is_drawn_is_not_swayed() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource({ let mut p = Preferences::load(std::path::PathBuf::from("no-such-preferences.ini")); p.effects = true; p })
            .insert_resource(battle_screen::Screen::new(true))
            .init_resource::<super::super::battle_director::Director>()
            .init_resource::<Gust>()
            .init_resource::<Marked>()
            .add_systems(Update, (sway, |q: Query<Entity, (With<Sway>, Changed<Transform>)>, mut m: ResMut<Marked>| m.0 = q.iter().collect()).chain());
        let tree = || (Sway { base: Quat::IDENTITY, phase: 1.0, amount: 0.05 }, Transform::default());
        let w = app.world_mut();
        let mut with_part = |w: &mut bevy::ecs::world::World, seen: bool| {
            let mut view = ViewVisibility::default();
            if seen {
                view.set();
            }
            let root = w.spawn(tree()).id();
            let node = w.spawn(ChildOf(root)).id();
            w.spawn((ChildOf(node), Mesh3d(Handle::default()))).insert(view);
            root
        };
        let seen = with_part(w, true);
        let _behind = with_part(w, false);
        let loading = w.spawn(tree()).id();
        app.update();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(1));
        app.update();
        let mut swayed = app.world().resource::<Marked>().0.clone();
        swayed.sort();
        let mut want = vec![seen, loading];
        want.sort();
        assert_eq!(swayed, want);
    }
}

#[cfg(test)]
mod solid_camera_tests {
    use super::*;

    #[test]
    fn a_place_measured_otherwise_than_its_kind_has_its_own_view() {
        use firered_native_prototype::riding::view_of;
        let deck = view_of("ssanne_deck", Some(true)).unwrap();
        assert_eq!((deck.pitch.to_degrees().round(), deck.boom), (48., 13.7), "the ship's deck is looked down on from high and far");
        assert_eq!(view_of("viridian_forest", Some(false)), view_of("route1", Some(false)), "no row before a measurement");
        assert_eq!(view_of("ssanne_deck", None), None, "the old maps keep their own camera");
    }

    /// Let's Go's camera of a spot: the place's view gives way to it whole, a made room's own angle taken back.
    #[test]
    fn a_spot_s_own_camera_takes_the_place_of_its_view() {
        use firered_native_prototype::riding::{camera_fov, PlaceCamera};
        let row = seen_as("a_house");
        let spot = PlaceCamera { area: [0., 0., 4., 4.], eye: [0., 7., 7.], look: [1., 0.], fov: 35. };
        let [pitch, boom, fov, up, south, turn] = box_adds(&spot, row, 0.1);
        assert!((row.pitch + 0.1 + pitch - std::f32::consts::FRAC_PI_4).abs() < 1e-5, "45 degrees, whatever the room had added");
        assert!((row.boom + boom - 98f32.sqrt()).abs() < 1e-5);
        assert!((camera_fov(Some(row)) + fov - 35f32.to_radians()).abs() < 1e-5);
        assert_eq!((up + firered_native_prototype::riding::CAMERA_TARGET, south, turn), (1., 0., 0.));
    }

    /// An upright wall across x `from`..`to` at depth `z`, `height` high, as the two triangles of its face.
    fn wall(from: f32, to: f32, z: f32, height: f32) -> [[[f32; 3]; 3]; 2] {
        [[[from, 0., z], [to, 0., z], [to, height, z]], [[from, 0., z], [to, height, z], [from, height, z]]]
    }
    const LET_S_GO_S: f32 = firered_native_prototype::riding::CAMERA_PITCH_ROOM;
    fn seen_as(place: &str) -> firered_native_prototype::riding::View {
        firered_native_prototype::riding::view_of(place, Some(true)).unwrap()
    }

    /// Cerulean's gym: something of the room stands behind RED, and the camera came in from 11.4 cells to 2.2, against the mural, with
    /// him out of the view. A room's angle is chosen for the whole room, so its distance stays the place's too.
    #[test]
    fn a_made_room_keeps_its_distance_whatever_stands_behind_him() {
        assert_eq!(super::boom_kept(false, true, 11.4, || 0.5), 11.4);
        assert_eq!(super::boom_kept(true, false, 10.5, || 0.5), 10.5, "the open air too");
        assert_eq!(super::boom_kept(false, false, 4.6, || 0.5), MIN_BOOM, "anywhere else the boom still comes in");
        assert_eq!(super::boom_kept(false, false, 4.6, || 3.), 3.);
    }

    /// Let's Go's camera in a room stays behind the player up to the side walls, so the wall's cut edge and the dark past it show (a
    /// picture of Let's Go itself, a Pokemon Center by its right wall). At the floor's west end the line to him runs straight back:
    /// what stands behind him only further east is not on it. This replaces the stand-in that stopped the picture at the side walls.
    #[test]
    fn a_made_room_s_camera_stays_behind_him_at_a_side_wall() {
        let view = seen_as("a_house");
        let (pitch, hidden) = room_pitch(&wall(0.6, 20., 13.5, 12.), &[(Cell(0, 10), 0.)], view);
        assert_eq!((pitch, hidden), (view.pitch, Vec::new()));
    }

    /// The four cells where the player was not seen at all, the walls behind him where the room's model has them: (cells south of
    /// him, height) of each face. A measured camera stands as measured; the unmeasured condo is raised until it sees him.
    #[test]
    fn a_room_s_one_angle_sees_the_player_from_each_of_the_four_cells() {
        let rooms: [(&str, &[(f32, f32)]); 4] = [
            ("rocket_hideout_b1f", &[(1., 1.65), (2., 1.8)]),
            ("silph_co_11f", &[(1., 1.8), (4., 0.2)]),
            ("celadon_condo_1f", &[(1.1, 1.8), (5., 0.2)]),
            ("rocket_hideout_b4f", &[(2., 1.8), (2.2, 1.9), (2.4, 2.05)]),
        ];
        for (room, walls) in rooms {
            let faces: Vec<_> = walls.iter().flat_map(|&(south, top)| wall(0., 20., 10. + south, top)).collect();
            let view = seen_as(room);
            let (pitch, hidden) = room_pitch(&faces, &[(Cell(10, 10), 0.)], view);
            assert!(hidden.is_empty(), "{room}: still hidden at {}", pitch.to_degrees());
            if view.measured {
                assert_eq!(pitch, view.pitch, "{room}");
            } else {
                assert!(pitch > view.pitch && pitch.to_degrees() <= 55.01, "{room}: {}", pitch.to_degrees());
            }
        }
    }

    /// Let's Go's measured camera is not raised for a cell it hides: the cell is listed, to be judged beside Let's Go's picture.
    #[test]
    fn a_measured_camera_is_not_raised_and_lists_what_it_hides() {
        let view = seen_as("silph_co_11f");
        let (pitch, hidden) = room_pitch(&wall(0., 20., 10.5, 1.8), &[(Cell(10, 10), 0.), (Cell(10, 4), 0.)], view);
        assert_eq!((pitch, hidden), (view.pitch, vec![Cell(10, 10)]));
    }

    /// A house with low furniture keeps Let's Go's angle.
    #[test]
    fn a_house_keeps_let_s_go_s_angle() {
        let cells: Vec<_> = (2..8).map(|x| (Cell(x, 3), 0.)).collect();
        assert_eq!(room_pitch(&wall(0., 10., 5.5, 0.4), &cells, seen_as("a_house")), (LET_S_GO_S, Vec::new()));
    }

    /// One angle for the whole room: the cell that needs the most sets it, so it does not change as he walks.
    #[test]
    fn a_room_s_angle_is_the_whole_room_s() {
        let faces = wall(9.4, 10.6, 11., 1.8);
        let view = seen_as("celadon_condo_1f");
        let one = room_pitch(&faces, &[(Cell(10, 10), 0.)], view).0;
        let all: Vec<_> = (4..16).map(|x| (Cell(x, 10), 0.)).collect();
        assert!(one > LET_S_GO_S);
        assert_eq!(room_pitch(&faces, &all, view).0, one, "the open cells beside it change nothing");
    }

    /// The steepest is 55 degrees: what no angle up to it sees is listed (the room's own, or its maker's), and it raises nothing.
    #[test]
    fn a_cell_no_angle_under_the_cap_sees_is_listed() {
        let (pitch, hidden) = room_pitch(&wall(0., 20., 10.5, 3.), &[(Cell(10, 10), 0.), (Cell(10, 4), 0.)], seen_as("celadon_condo_1f"));
        assert_eq!((pitch, hidden), (LET_S_GO_S, vec![Cell(10, 10)]));
    }

    /// D-1561: Route 1's tree. Inside a crown the camera keeps its distance and looks from higher up; a cliff that only hides RED moves it not.
    #[test]
    fn the_camera_rises_out_of_a_solid_thing_and_is_not_moved_by_one_that_only_hides_him() {
        let target = Vec3::new(5., 1.15, 5.);
        let (pitch, boom) = (0.55, 10.5);
        let eye = |pitch: f32| target + boom_direction(0., pitch) * boom;
        let under = Cell(eye(pitch).x.round() as i32, eye(pitch).z.round() as i32);
        let crown: std::collections::HashMap<Cell, f32> = (-1..=1).map(|d| (Cell(under.0, under.1 + d), eye(pitch).y + 0.5)).collect();
        let raised = out_of_solid(&crown, target, 0., pitch, boom);
        assert!(raised > pitch, "the angle is raised: {raised}");
        let at = eye(raised);
        assert!(crown.get(&Cell(at.x.round() as i32, at.z.round() as i32)).is_none_or(|top| at.y > *top), "and the eye is out: {at:?}");
        let cliff = [(Cell(5, 8), 4.)].into();
        assert_eq!(out_of_solid(&cliff, target, 0., pitch, boom), pitch, "hidden is not inside");
    }
}

#[cfg(test)]
mod room_pitch_tests {
    /// The maker builds a room's walls for the angles its dress file names; the camera holds the same two.
    #[test]
    fn the_room_camera_s_angles_are_the_dress_file_s() {
        let dress: serde_json::Value = serde_json::from_str(include_str!("../tools/letsgo/world/dress.json")).unwrap();
        let degrees = |key: &str| (dress[key].as_f64().unwrap() as f32).to_radians();
        let unmeasured = firered_native_prototype::riding::view_of("no such place", Some(true)).unwrap();
        assert!((super::ROOM_PITCH_MOST - degrees("room_pitch_most")).abs() < 1e-4, "the steepest a room is raised to");
        assert!((unmeasured.pitch - degrees("room_pitch")).abs() < 1e-4, "a room with no measured camera: {}", unmeasured.pitch.to_degrees());
    }
}
