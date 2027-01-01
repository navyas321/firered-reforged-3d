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
    pub(super) fn sea_bed(&self) -> Handle<StandardMaterial> {
        self.colors[SEA_BED].clone()
    }
}
#[derive(Resource, Default)]
pub(super) struct Art {
    cube: Handle<Mesh>,
    gem: Handle<Mesh>,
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
/// The bed under a laid sea: wet sand, as the bed inside a made zone, never the lawn's green (BUG-5e1a7bcd).
const SEA_BED: usize = 22;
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
        (170, 140, 100),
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
    // A made place's old ground picture is not asked (no ground is built for a made zone, `rebuild`): 418 of them were read at every
    // start, decoded and queued for their mip chains, and the first door waited out the queue in the dark.
    let held = ground_pictures_held(simulation.world.maps.iter(), &|id| super::models::asset_root().join(format!("textures/{id}_ground.png")).is_file());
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
        gem: meshes.add(gem_mesh()),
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
            shadows_enabled: sun_casts(std::env::var_os("FR3D_NO_SUN_SHADOW")),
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
            order: super::bend_layer::SCENE_ORDER,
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
    // Order 1: the feedback's composing camera (feedback.rs, 0) stands between the scene's cameras (bend_layer.rs) and this one.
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
/// A cut gem 0.34 across and 0.28 high, its point at the origin: eight sides, a flat table on top, the crown down to the girdle and
/// the pavilion down to the point. Every face has its own corners, so that each catches the light on its own.
fn gem_mesh() -> Mesh {
    const SIDES: usize = 8;
    const GIRDLE: (f32, f32) = (0.17, 0.17);
    const TABLE: (f32, f32) = (0.095, 0.28);
    let ring = |(radius, height): (f32, f32), i: usize| {
        let turn = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        Vec3::new(radius * turn.cos(), height, radius * turn.sin())
    };
    let mut faces: Vec<[Vec3; 3]> = Vec::new();
    for i in 0..SIDES {
        let (g0, g1) = (ring(GIRDLE, i), ring(GIRDLE, i + 1));
        let (t0, t1) = (ring(TABLE, i), ring(TABLE, i + 1));
        faces.push([Vec3::ZERO, g0, g1]);
        faces.push([g0, t0, t1]);
        faces.push([g0, t1, g1]);
        faces.push([Vec3::new(0., TABLE.1, 0.), t1, t0]);
    }
    let positions: Vec<[f32; 3]> = faces.iter().flatten().map(|v| v.to_array()).collect();
    let normals: Vec<[f32; 3]> = faces.iter().flat_map(|[a, b, c]| [(*b - *a).cross(*c - *a).normalize().to_array(); 3]).collect();
    let uvs = vec![[0.0f32, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

#[test]
fn a_gem_s_faces_all_look_outward() {
    let mesh = gem_mesh();
    let of = |name| mesh.attribute(name).and_then(|a| a.as_float3()).expect("made with it").to_vec();
    for (at, normal) in of(Mesh::ATTRIBUTE_POSITION).iter().zip(of(Mesh::ATTRIBUTE_NORMAL)) {
        let outward = Vec3::from_array(*at) - Vec3::new(0., 0.15, 0.);
        assert!(outward.dot(Vec3::from_array(normal)) > 0., "a face at {at:?} looks inward");
    }
}

/// BL-3184 (people-models.json, one table): a thing or a Pokemon FireRed places, drawn as what it is and never as a person. What is
/// drawn is `people_models::plan`'s decision, carried out here: its model where the player has it, a flat slab (the TOWN MAP: a plain
/// slab the game draws, not a picture of a map), or a small neutral post. A Pokemon also gets the post, shown while the POKEMON
/// models setting is off. `rest` is how high it lies above the ground: the top of the furniture on its cell. `at` stands on the ground.
/// `doll`: the object is a doll (D-1122, Npc::is_doll): a Pokemon's model drawn at a doll's size, resting on its furniture as a ball does.
/// `shift`: from the object's own cell to the cell it is drawn on (a doll in the wall row is drawn on the piece below it, D-1122).
fn thing(c: &mut Commands, a: &Art, catalog: &models::Catalog, graphics: &str, id: u16, cell: Cell, at: Vec3, rest: f32, built: Option<&firered_native_prototype::furniture_plan::Plan>, doll: bool, seat: Option<f32>, shift: Vec2, indoor: bool) -> Option<Entity> {
    use firered_native_prototype::people_models::{Plan, plan, table};
    let t = table();
    let room_has = matches!((t.room_has(graphics), built), (Some(kind), Some(p)) if firered_native_prototype::furniture_plan::has_beside(p, kind, cell));
    let drawn = plan(graphics, room_has, |key| catalog.has(key));
    let mut pokemon = false;
    let mut model = None;
    if let Plan::Model { key, pokemon: is_pokemon } = drawn {
        let size = if doll && is_pokemon { firered_native_prototype::people_models::doll_scale(t.foot_of_key(key), catalog.height(key)) } else if let (true, Some(width)) = (is_pokemon, seat) { firered_native_prototype::people_models::seat_scale(t.foot_of_key(key), width) } else { firered_native_prototype::people_models::resting_scale(graphics, indoor, rest) };
        // A flyer's doll is set down on its piece and held still: its idle holds it off the ground (BUG-5e1a7c31).
        let down = if doll && is_pokemon { t.doll_drop(key, size) } else { 0. };
        let rest = rest - down;
        let entity = models::spawn_sized(c, catalog, key, models::Role::Npc(id), at + Vec3::Y * (firered_native_prototype::furniture_plan::thing_lift(rest) + rest), size);
        c.entity(entity).try_insert((Geometry, models::Thing { rest, pokemon: is_pokemon, size, shift }));
        if down > 0. {
            c.entity(entity).entry::<models::Character>().and_modify(|mut held| held.pace = 0.);
        }
        if !is_pokemon {
            return Some(entity);
        }
        (pokemon, model) = (true, Some(entity));
    }
    if matches!(drawn, Plan::Nothing) {
        return None;
    }
    if let Plan::Gem([r, g, b]) = drawn {
        // A gem lies with its point on what holds it, as high as a ball lies.
        let offset = Vec3::new(shift.x, at.y + rest + firered_native_prototype::furniture_plan::thing_lift(rest), shift.y);
        let base = Vec3::new(at.x - shift.x, 0., at.z - shift.y);
        let colour = Color::srgb_u8(r, g, b);
        // (a little of its own light, so that it reads as blue or red in a cave)
        let part = c.spawn((geo(), Mesh3d(a.gem.clone()), Transform::from_translation(base + offset + origin()))).id();
        c.queue(move |world: &mut bevy::ecs::world::World| {
            let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
                base_color: colour,
                emissive: colour.to_linear() * 0.35,
                perceptual_roughness: 0.15,
                ..default()
            });
            world.entity_mut(part).insert(MeshMaterial3d(material));
        });
        c.entity(part).try_insert(NpcPart { id, offset, emote: false, kind: 0, tilt: 0., marker: false, model: None, pokemon: false });
        return None;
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
    model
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
        if firered_native_prototype::added_ids::is_master(npc) {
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
/// MT-6: the first local id of the Master Trainers (added_ids.rs: 300 and the kind), the bubble over their heads and how far it is seen.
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
                spawn_made_water(c, a, meshes, pond_water_donor(&m.id), made_water_meshes(pos, &local, idx, SEA_BED_UNDER), Transform::from_translation(origin()), None, None);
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
/// Meshes of the water of the maps last drawn, by what is in them.
pub(super) type KeptWater = std::collections::HashMap<u64, Handle<Mesh>>;
/// The mesh `make` gives for `of` (what it is made of): the one already made, where it is still held.
fn kept_water(kept: &mut KeptWater, meshes: &mut Assets<Mesh>, of: (u8, u32, &[(i32, i32)]), make: impl FnOnce() -> Mesh) -> Handle<Mesh> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    of.hash(&mut hash);
    let key = hash.finish();
    if let Some(handle) = kept.get(&key).filter(|handle| meshes.contains(handle.id())) {
        return handle.clone();
    }
    // (a view holds a handful of bodies of water: what is far behind is let go rather than held for the whole play)
    if kept.len() >= KEPT_WATER {
        kept.clear();
    }
    let handle = meshes.add(make());
    kept.insert(key, handle.clone());
    handle
}
const KEPT_WATER: usize = 96;
fn spawn_ponds(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, g: &models::Heights, map: &str) {
    spawn_pond_sheets(c, a, meshes, &mut KeptWater::default(), &g.ponds, map, "spawn_ponds");
}
/// berry-pond-flat-2: one surface per body of water, the shore line and the ripples included: the ponds of a height file (`spawn_ponds`) and the water of a map no
/// ground was made for (`own_water_bodies`).
fn spawn_pond_sheets(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, kept: &mut KeptWater, ponds: &[(f32, Vec<(i32, i32)>)], map: &str, path: &str) {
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
        let mut pair = None;
        let mut make = |bed: bool| {
            let (sheet, under) = pair.get_or_insert_with(|| {
                let (sheet, under) = made_water_meshes(pos.clone(), &local, idx.clone(), SEA_BED_UNDER);
                (Some(sheet), Some(under))
            });
            if bed { under.take() } else { sheet.take() }.expect("each asked once")
        };
        let level = level.to_bits();
        let sheet = kept_water(kept, meshes, (0, level, cells), || make(false));
        let bed = kept_water(kept, meshes, (1, level, cells), || make(true));
        lay_made_water(c, a, pond_water_donor(map), (sheet, bed), Transform::from_translation(origin()), None, None);
    }
}
/// berry-pond-flat-2: a pond's cells as a sheet at its level: two triangles a cell, the points as drawn and in the owner map's frame (what `made_water_meshes` takes).
pub(super) fn pond_sheet_points(level: f32, cells: &[(i32, i32)]) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    sheet_points(cells, |_| level)
}
/// `pond_sheet_points` with a height at each corner (corner (x, z): the north-west one of cell (x, z)).
fn sheet_points(cells: &[(i32, i32)], height: impl Fn((i32, i32)) -> f32) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut pos, mut local, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for &(x, z) in cells {
        let first = pos.len() as u32;
        for (dx, dz) in [(-0.5f32, -0.5f32), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)] {
            pos.push([x as f32 + dx, height((x + i32::from(dx > 0.), z + i32::from(dz > 0.))), z as f32 + dz]);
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
pub(super) fn zone_water_donor<'a>(map: &'a str, scenes: &HashMap<String, Vec<String>>) -> &'a str {
    let donor = pond_water_donor(map);
    let made = scenes.get(donor).into_iter().flatten().any(|f| super::letsgo_material::water_file(f).is_some_and(|(m, _)| m == donor));
    if made { donor } else { "route20" }
}
/// The SEAGALLOP's sea: the water of the harbour the boat leaves, where that map's zone holds its own (its look is recorded already, the
/// zone being drawn when the crossing begins), else the donor's.
pub(super) fn crossing_sea<'a>(map: &'a str, holds: bool, scenes: &HashMap<String, Vec<String>>) -> &'a str {
    if holds { map } else { zone_water_donor(map, scenes) }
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
/// The far sea's bed lies this far under it: a little over the sand the maker lays under a zone's own sheet, so that one bed is seen.
pub(super) const SEA_FLOOR_UNDER: f32 = 0.2;
/// The sea laid past the made zones' edges and the bed under it: the height it was laid at, its cells and the drawn zones (where
/// each lies), so that what a zone's own sheet turns out to cover is left out of the sheet and both lie with the zones' own water
/// (`letsgo_material::outer_water_look`). `carried`: every carried cell of the picture, so all of them pin the same corners.
#[derive(Component, Clone)]
pub(super) struct FarSea {
    pub level: f32,
    pub cells: Vec<(i32, i32)>,
    pub zones: Vec<(String, Cell)>,
    pub carried: std::sync::Arc<[(i32, i32)]>,
}
/// The sheet of cells of the place's frame, its picture by their places.
pub(super) fn far_sheet(level: f32, cells: &[(i32, i32)]) -> Mesh {
    let (pos, local, idx) = pond_sheet_points(level, cells);
    made_water_meshes(pos, &local, idx, SEA_FLOOR_UNDER).0
}
/// The far sea's sheet with a height at each corner.
pub(super) fn far_sheet_at(cells: &[(i32, i32)], heights: &super::zone_scene::Corners) -> Mesh {
    let (pos, local, idx) = sheet_points(cells, |c| heights.get(&c).copied().unwrap_or_default());
    made_water_meshes(pos, &local, idx, SEA_FLOOR_UNDER).0
}
/// Its bed, `heights` being the bed's own.
pub(super) fn far_bed_at(cells: &[(i32, i32)], heights: &super::zone_scene::Corners) -> Mesh {
    let (pos, local, idx) = sheet_points(cells, |c| heights.get(&c).copied().unwrap_or_default());
    made_water_meshes(pos, &local, idx, 0.).1
}
/// The sheet's picture coordinates of a point of the map's own frame.
pub(super) fn sea_uv(x: f32, z: f32) -> [f32; 2] {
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
pub(super) fn made_water_meshes(pos: Vec<[f32; 3]>, local: &[[f32; 2]], idx: Vec<u32>, under: f32) -> (Mesh, Mesh) {
    let n = pos.len();
    let sea = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, local.iter().map(|p| sea_uv(p[0], p[1])).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1., 1., 1., SEA_ALPHA]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_indices(Indices::U32(idx.clone()));
    let bed = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, local.to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.iter().map(|p| [p[0], p[1] - under, p[2]]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
        .with_inserted_indices(Indices::U32(idx));
    (sea, bed)
}
/// Lays the sea sheet and its bed of `map`: the sheet in the plain water colour until the map's own made water is drawn (`outer_water_look`, which
/// swaps it; a map with none keeps the colour), the bed hidden until then.
#[track_caller]
fn spawn_made_water(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, map: &str, (sea, bed): (Mesh, Mesh), at: Transform, parent: Option<Entity>, far: Option<(FarSea, FarSea)>) {
    lay_made_water(c, a, map, (meshes.add(sea), meshes.add(bed)), at, parent, far);
}
/// `spawn_made_water` with meshes already made.
#[track_caller]
/// `far`: for a sea past the made zones' edges, the sheet's and the bed's.
fn lay_made_water(c: &mut Commands, a: &Art, map: &str, (sea, bed): (Handle<Mesh>, Handle<Mesh>), at: Transform, parent: Option<Entity>, far: Option<(FarSea, FarSea)>) {
    // the caller's line, not this helper's: it says which water this is
    let from = SpawnedAt(std::panic::Location::caller());
    let mut one = |mesh: Handle<Mesh>, material: Handle<StandardMaterial>, bed_: bool| {
        let mut e = c.spawn((Mesh3d(mesh), MeshMaterial3d(material), at, NotShadowCaster, OuterWater { map: map.to_string(), bed: bed_ }));
        if parent.is_some() {
            e.insert((Geometry, MapPiece(0)));
        } else {
            e.insert(geo());
        }
        if bed_ {
            e.insert(Visibility::Hidden);
        }
        e.insert(from);
        if let Some(far) = &far {
            e.insert(if bed_ { far.1.clone() } else { far.0.clone() });
        }
        let id = e.id();
        if let Some(p) = parent {
            c.entity(p).add_child(id);
        }
    };
    one(sea, a.colors[WATER].clone(), false);
    one(bed, a.colors[SEA_BED].clone(), true);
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
        if firered_native_prototype::furniture_plan::is_broken_wall_warp(world, m, d.cell) && !doors.iter().any(|x| x.cell == d.cell) {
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
        // room inside draws them, and the way through open between them and the ground (firered_native_prototype::furniture_plan::BROKEN_WALL_HEIGHTS).
        if firered_native_prototype::furniture_plan::is_broken_wall_warp(world, m, d.cell) {
            // The gap: over a whole wall behind it (a Let's Go house's), the dark of the room shows between the rubble and the lintel-high stones at the sides.
            let low = firered_native_prototype::furniture_plan::BROKEN_WALL_HEIGHTS[1];
            block(c, a, at(0., (low + HIGH) / 2., 0.03), size(1., HIGH - low, 0.04), DARK);
            for (k, h) in firered_native_prototype::furniture_plan::BROKEN_WALL_HEIGHTS.into_iter().enumerate() {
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
        spawn_made_water(c, a, meshes, &owner, pair, Transform::default(), None, None);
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
    // the picture's coordinates are the world's place in the view's frame: it runs on across every map border (a made sea's sheet is
    // placed by the shader: letsgo_material::sea_place)
    let local: Vec<[f32; 2]> = pos.iter().map(|p| [p[0], p[2]]).collect();
    let donor = maps.iter().zip(around).find(|(m, _)| m.open).map(|(_, (id, _))| id)
        .or_else(|| around.iter().map(|(id, _)| id).find(|id| scenery.sea(on, id).is_some()))?;
    Some((pond_water_donor(donor).to_string(), made_water_meshes(pos, &local, idx, SEA_BED_UNDER)))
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
                    spawn_made_water(&mut c, &a, &mut meshes, &owner, pair, Transform::default(), j.ground, None);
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
pub(super) fn spawn_map_blocks(c: &mut Commands, a: &Art, meshes: &mut Assets<Mesh>, m: &firered_native_prototype::Map, preferences: &Preferences, kit: &models::Kit, ground: Option<&models::Heights>, own_ground: bool) {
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
    spawn_pond_sheets(c, a, meshes, &mut KeptWater::default(), &own_water, &m.id, "own_water_bodies");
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
                    let height = if z == 0 { 2.8 } else { firered_native_prototype::furniture_plan::BLOCK_HIGH };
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
    fn floor(&mut self, r: firered_native_prototype::floor_geom::Rect, y: f32, per: f32) {
        let p = [Vec3::new(r.lo[0], y, r.lo[1]), Vec3::new(r.hi[0], y, r.lo[1]), Vec3::new(r.hi[0], y, r.hi[1]), Vec3::new(r.lo[0], y, r.hi[1])];
        self.quad(p, Vec3::Y, p.map(|v| [v.x / per, v.z / per]));
    }
    /// A wall block: its four sides and its top, the picture running along each side.
    fn block(&mut self, r: firered_native_prototype::floor_geom::Rect, h: f32, per: f32) {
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
    fn lid(&mut self, r: firered_native_prototype::floor_geom::Rect, h: f32, per: f32) {
        self.floor(r, h, per);
        if h >= firered_native_prototype::furniture_plan::WALL_HIGH - 0.01 {
            let lid = self.uv.len() - 4;
            self.uv[lid..].fill([0., 0.]);
        }
    }
    /// The face of a wall block that a room's wall on side `side` (0 n, 1 e, 2 s, 3 w) shows to the room: a north wall's looks south.
    fn face(&mut self, r: firered_native_prototype::floor_geom::Rect, h: f32, per: f32, side: usize) {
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
    /// The part of a wall block from `y0` up to `y1`: its four sides and its top, the picture running on from the block under it.
    fn upper(&mut self, r: firered_native_prototype::floor_geom::Rect, y0: f32, y1: f32, per: f32) {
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
    fn trim(&mut self, r: firered_native_prototype::floor_geom::Rect, band: (f32, f32), h: f32, post: f32, per: f32) {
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
/// How far either side of the line from the eye to RED's head a wall that stands between them is cut too (cells, where the line meets the
/// wall's plane): the floor next to him stays in sight (a doorway the line passes through, the wall left either side of it).
pub(super) const CUT_REACH: f32 = 1.5;
/// Whether the segment from `from` to `to` on the floor plan meets the rectangle `r` (by slabs).
pub(super) fn segment_crosses(r: &firered_native_prototype::floor_geom::Rect, from: [f32; 2], to: [f32; 2]) -> bool {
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
/// The floor plan of a box standing at `at` (its centre) with the size `size`.
pub(super) fn footprint(at: Vec3, size: Vec3) -> firered_native_prototype::floor_geom::Rect {
    firered_native_prototype::floor_geom::Rect { lo: [at.x - size.x / 2., at.z - size.z / 2.], hi: [at.x + size.x / 2., at.z + size.z / 2.] }
}
/// How high RED's chest is above his feet: a piece that stands higher hides him (his head is 1.15 up; the fade's `above` starts under his waist).
pub(super) const CHEST: f32 = 0.85;
/// How far a piece's outline is grown for the line from the eye to RED's chest to hide it: RED's half width (a shelf he walks along stands 0.5 from his middle and hides nothing).
pub(super) const CUT_PIECE_MARGIN: f32 = 0.25;
/// A piece that is hidden shows again only when the line is clear of its outline grown by this much (the lens sees past the edge of what is close to it).
pub(super) const CUT_PIECE_KEEP: f32 = 0.4;
/// Where the segment from `from` to `to` on the floor plan is inside the rectangle `r`: the first and the last share of the way (by slabs).
pub(super) fn segment_span(r: &firered_native_prototype::floor_geom::Rect, from: [f32; 2], to: [f32; 2]) -> Option<(f32, f32)> {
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
/// RC-11b: one scale on all three axes, the one that fits the piece in its cells, never more than a quarter up or
/// down (a piece the importer could find no fitting one for stays too large and is listed).
pub(super) fn fit_scale(want_w: f32, want_d: f32, own_w: f32, own_d: f32) -> f32 {
    (want_w / own_w.max(0.01)).min(want_d / own_d.max(0.01)).clamp(0.75, 1.25)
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
pub(super) struct Slow(&'static str, std::time::Instant, String);
impl Slow {
    pub(super) fn new(name: &'static str) -> Self {
        Slow(name, std::time::Instant::now(), String::new())
    }
    /// How long the call has run (ms).
    pub(super) fn so_far(&self) -> f32 {
        self.1.elapsed().as_secs_f32() * 1000.
    }
    /// What the call's time went to, said after its line.
    pub(super) fn parts(&mut self, parts: String) {
        self.2 = parts;
    }
}
impl Drop for Slow {
    fn drop(&mut self) {
        let ms = self.1.elapsed().as_secs_f32() * 1000.;
        super::title_gate::system_time(self.0, ms);
        if ms > 3. {
            eprintln!("[SLOW] t={:.3} {} {ms:.1} ms{}", super::stutter_smoke::seconds(), self.0, self.2);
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
    /// The meshes of the made view's water, so that a crossing builds none it has (BUG-24511ded).
    water: KeptWater,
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
const PEOPLE_AHEAD_PER_FRAME: usize = 4;
/// The neighbours' people made each frame after a crossing; its own frame makes none (design/DESIGN-CROSSING-PAUSE-1222.md, B(3)).
const LATE_PEOPLE_PER_FRAME: usize = PEOPLE_AHEAD_PER_FRAME;

/// A neighbour map's person still to be made: where she stands, and how far from the player (squared tiles).
#[derive(Clone, Debug)]
pub(super) struct LatePerson {
    key: PersonKey,
    graphics: String,
    at: Vec3,
    y: f32,
    far: f32,
}

/// The neighbours' people a crossing left to the frames after it, nearest first.
#[derive(Resource, Default)]
pub(super) struct LatePeople {
    waiting: std::collections::VecDeque<LatePerson>,
    /// The list was held this frame, the crossing's own: the first asking after it gives nobody.
    crossing: bool,
}

impl LatePeople {
    /// Takes the whole list of a crossing's rebuild (the list before it goes).
    fn hold(&mut self, mut people: Vec<LatePerson>) {
        people.sort_by(|a, b| a.far.total_cmp(&b.far));
        self.waiting = people.into();
        self.crossing = true;
    }

    /// The `most` nearest still waiting; none on the frame the list was held.
    fn take(&mut self, most: usize) -> Vec<LatePerson> {
        if std::mem::take(&mut self.crossing) {
            return Vec::new();
        }
        let count = most.min(self.waiting.len());
        self.waiting.drain(..count).collect()
    }

    /// Nobody waits: every one was made at once.
    fn clear(&mut self) {
        self.waiting.clear();
        self.crossing = false;
    }
}

/// Makes a neighbour's person: her model where Let's Go has one, over the plain figure.
fn make_neighbour(c: &mut Commands, a: &Art, catalog: &models::Catalog, p: &LatePerson) {
    let model = models::npc_key(&p.graphics).filter(|key| catalog.has(key)).map(|key| {
        let entity = models::spawn(c, catalog, key, models::Role::Npc(0), Vec3::new(p.at.x, p.y, p.at.z));
        c.entity(entity).try_insert((Geometry, PersonModel(p.key)));
        entity
    });
    character(c, a, p.at, false, 0, model);
}

/// The frames after a crossing: the next nearest of the neighbours' people.
pub(super) fn make_late_people(mut c: Commands, a: Option<Res<Art>>, catalog: Res<models::Catalog>, mut late: ResMut<LatePeople>) {
    let Some(a) = a else { return };
    for p in late.take(LATE_PEOPLE_PER_FRAME) {
        make_neighbour(&mut c, &a, &catalog, &p);
    }
}

#[cfg(test)]
mod late_people_tests {
    use super::*;

    /// BUG-24511ded (design B(3)): a crossing's frame makes none of the neighbours' people; they follow, nearest first.
    #[test]
    fn a_crossing_s_frame_makes_no_person_and_the_nearest_stand_first() {
        let person = |far: f32| LatePerson { key: (1, far as u16), graphics: String::new(), at: Vec3::ZERO, y: 0., far };
        let ids = |list: Vec<LatePerson>| list.iter().map(|p| p.key.1).collect::<Vec<_>>();
        let mut late = LatePeople::default();
        late.hold([9., 1., 7., 3., 5., 8., 2.].map(person).into());
        assert_eq!(ids(late.take(3)), [0u16; 0], "the crossing's own frame makes none");
        assert_eq!((ids(late.take(3)), ids(late.take(3)), ids(late.take(3)), ids(late.take(3))), (vec![1, 2, 3], vec![5, 7, 8], vec![9], vec![]));
        late.hold([4., 6.].map(person).into());
        late.hold([2.].map(person).into());
        assert_eq!((ids(late.take(3)), ids(late.take(3))), (vec![], vec![2]), "the list before goes with its rebuild");
        // FireRed's maps: within 30 tiles of a crossing cell at most four newly shown people, so they all stand on the first
        // frame after; the most a crossing brings is 22 (Route 18 into Fuchsia City; Route 10 into Lavender Town): six frames
        late.hold((0..22).map(|i| person(if i < 4 { i as f32 } else { 1000. + i as f32 })).collect());
        let frames: Vec<Vec<u16>> = (0..8).map(|_| ids(late.take(LATE_PEOPLE_PER_FRAME))).collect();
        assert_eq!(frames.iter().map(Vec::len).collect::<Vec<_>>(), [0, 4, 4, 4, 4, 4, 2, 0]);
        assert_eq!(frames[1], [0, 1, 2, 3], "those within the reach first");
    }
}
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
/// The maps whose people a crossing from `map` over a border to one of `vias` would newly show: those bordering that neighbour
/// (world_fill::people_in_view) that do not border `map`, whose people stand already (design B(3), D-2151: she is made on the walk).
fn people_shown_by(world: &firered_native_prototype::World, map: &str, vias: &[String]) -> Vec<String> {
    let standing = neighbourhood(world, map, 1);
    let mut out: Vec<String> = Vec::new();
    for via in vias {
        for (id, _) in neighbourhood(world, via, 1) {
            if !standing.iter().any(|(near, _)| *near == id) && !world.map(&id).indoor && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}
/// The people (with a model) of `maps` (`people_shown_by`), standing at their places in the frame of the map the player is on (`frame`, the
/// offsets of every map in it). `seen(map, person)`: whether the person is drawn from outside its map (`actors::seen_from_outside`);
/// `model(graphics)`: whether there is a model for it.
fn people_ahead(
    world: &firered_native_prototype::World,
    maps: &[String],
    frame: &[(String, Vec3)],
    seen: &dyn Fn(&str, &firered_native_prototype::Npc) -> bool,
    model: &dyn Fn(&str) -> bool,
) -> Vec<AheadPersonSpec> {
    let table = firered_native_prototype::people_models::table();
    let mut out = Vec::new();
    for id in maps {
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
    (preferences, scenery, kit, catalog): (Res<Preferences>, Res<models::Scenery>, Res<models::Kit>, Res<models::Catalog>),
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
                spawn_scenery(&mut c, &a, &mut meshes, world, &maps, id, &o, &preferences, &scenery, &kit, &mut sp);
            }
            let ms = started.elapsed().as_secs_f32() * 1000.;
            eprintln!("[AHEAD] {id}: scenery {ms:.2} ms");
            sp.total = ms;
            super::stutter_smoke::record_spans(sp);
        }
        ahead.maps.push(tag);
    }
    // The people: of the maps a crossing over a border in reach would newly show, whether or not their ground is in view already.
    let vias = if world.map(&cur).indoor || !kit.ready { Vec::new() } else { borders_near(world, &cur, at, ahead_limit(held, pace.0)) };
    let shows = people_shown_by(world, &cur, &vias);
    if shows.is_empty() && ahead.people.is_empty() {
        return;
    }
    let flag = |f: u16| session.state.events.flag_get(f);
    let scenes = preferences.actor_scenes && preferences.field_scripts;
    let seen = |map: &str, n: &firered_native_prototype::Npc| field.actor_data.seen_from_outside(map, n, scenes.then_some(&flag as &dyn Fn(u16) -> bool));
    let frame = neighbourhood(world, &cur, usize::MAX);
    let want = people_ahead(world, &shows, &frame, &seen, &|g| models::npc_key(g).is_some_and(|k| catalog.has(k)));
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
        if std::env::var_os("FR3D_LOG_DRAWN").is_some() {
            eprintln!("neighbour person ahead: {} {} {} at {},{}", w.map, w.key.1, w.graphics, w.at.x, w.at.z);
        }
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
        if map.indoor {
            info!("[look] {}: blocks (no made place)", map.source);
        }
        timed!(sp.terrain, spawn_map_blocks(c, a, meshes, map, preferences, kit, ground, own));
        timed!(sp.terrain, spawn_spin_marks(c, a, meshes, map));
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
/// The scene camera's fog: the haze outdoors; indoors one that begins past anything drawn and so shows nothing. It stays all the
/// same: a mesh's pipeline is keyed by whether its camera has a fog, and a camera that lost it had every one built anew behind the
/// first door (BUG-5e1a7c74). None with the effects off, indoors and out.
fn camera_fog(effects: bool, haze: Option<Color>) -> Option<DistanceFog> {
    effects.then(|| {
        let (color, start, end) = haze.map_or((Color::NONE, 1e8, 2e8), |color| (color, 28., 120.));
        DistanceFog { color, falloff: FogFalloff::Linear { start, end }, ..default() }
    })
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
    let haze = map_light(m.closed_over()).0.map(|_| look.haze());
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
        if let Some(fog) = camera_fog(true, haze) {
            e.insert(fog);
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
    let cut_back = letsgo && m.indoor && firered_native_prototype::furniture_plan::built(m);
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
/// Whom the scene camera frames (TS-4): a sighting's trainer from its start (`drawn`: a picture has been drawn to be out of;
/// `out_of_picture` asks whether he shows in it), kept while his script runs.
fn next_look(look: (Option<u16>, bool), focus: Option<u16>, drawn: bool, active: bool, walker: Option<u16>, out_of_picture: impl FnOnce(u16) -> bool) -> (Option<u16>, bool) {
    match focus {
        Some(id) if look.0 != Some(id) && drawn => (Some(id), out_of_picture(id)),
        // The talk after the walk-up (the trainer's script runs) is part of the same picture: the trainer stays the one framed until it ends.
        None if look.0.is_some() && active => look,
        None => (walker, false),
        _ => look,
    }
}
/// What the scene camera aims at: a script's own camera object alone; else between RED and the one framed (a point on the drawn
/// ground's own height, never on FireRed's flat one); else RED.
fn scene_aim(scripted: Option<Vec3>, other: Option<Vec3>, red: Vec3) -> Vec3 {
    scripted.unwrap_or_else(|| other.map_or(red, |t| sighting_goal(red, t)))
}
/// Where the one framed counts for the aim (BUG-5e1a7bcf).
fn held_by_red(red: Vec3, other: Vec3) -> Vec3 {
    // (no farther than 4 cells over the ground: the aim, half way, then never leaves RED by more than 2, and he stays in the picture)
    let off = Vec3::new(other.x - red.x, 0., other.z - red.z);
    other - (off - off.clamp_length_max(4.))
}
/// Whether the one framed is given a talk's own view (talk_view: a turn, a rise, a draw-in): a sighting's trainer always; else one
/// still by RED (`held_by_red`'s reach) who stands, or speaks as he walks. One who walks off has no view sought for him: none holds
/// him, and the give-up view looks straight down on RED (BUG-5e1a7bcf, the S.S. ANNE's 2F).
fn talk_held(sighting: bool, line_up: bool, walking: bool, red: Vec3, other: Vec3) -> bool {
    sighting || (line_up || !walking) && held_by_red(red, other) == other
}
/// Whom a talk's camera frames where no sighting began it (BUG-94fa66d0): the one who walked in the running script, once a line is up.
/// A talk started by RED's own press walks nobody and leaves the camera where it is.
fn talk_walker(came: Option<u16>, line_up: bool, active: bool) -> Option<u16> {
    came.filter(|_| line_up && active)
}
/// Who the script speaks for by RED's own press: a person of the map, never a thing (a ball, a boulder) he pressed. `pressed`: the
/// local id, 0 for none; `people`: the map's local ids and graphics.
fn pressed_speaker<'a>(pressed: u16, mut people: impl Iterator<Item = (u16, &'a str)>) -> Option<u16> {
    Some(pressed).filter(|&id| id != 0 && people.any(|(local, graphics)| local == id && !firered_native_prototype::actors::Data::is_inanimate(graphics)))
}
/// `walker`, unless the running script has already shown a view of its own (`framed`, kept in `viewed`): after the Center's
/// machine the nurse, who only turned to it, is no new one to frame.
fn walker_after(walker: Option<u16>, viewed: &mut bool, framed: bool, active: bool) -> Option<u16> {
    *viewed = active && (*viewed || framed);
    walker.filter(|_| !*viewed)
}

/// What the field camera's picture is told from (camera_glide): a change of it is no cut.
#[derive(PartialEq)]
pub(super) enum Subject {
    /// The camera that follows RED: whom a talk or a sighting frames with him, the trainer alone, a script's camera object, a boat.
    Rig { framed: Option<u16>, alone: bool, scripted: bool, boat: Option<u16> },
    /// A thing looked at closely (exhibit.rs).
    Thing,
    /// The S.S. ANNE leaving.
    Ship,
}
/// The boat a script's camera holds: `(id, its line was up)`. A boat a script moves is looked at from its first step until the message
/// that follows it closes (Cinnabar: BILL speaks of the boat, which lies out of the picture); a script's end lets go of it too.
/// `sailing`: the boat walking now.
fn boat_look(held: Option<(u16, bool)>, sailing: Option<u16>, line_up: bool, active: bool) -> Option<(u16, bool)> {
    if !active {
        return None;
    }
    match (sailing, held) {
        (Some(id), _) => Some((id, false)),
        (None, Some((id, said))) if line_up || !said => Some((id, line_up)),
        _ => None,
    }
}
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
/// The least turn to the side of `sign` that leaves the line between RED and `other` 65 degrees or more off the view.
fn pair_turn_to(angle: f32, red: [f32; 2], other: [f32; 2], sign: f32) -> Option<f32> {
    let axis = (other[0] - red[0], other[1] - red[1]);
    let len = axis.0.hypot(axis.1).max(1e-3);
    let along = |a: f32| ((axis.0 * -a.sin() + axis.1 * -a.cos()) / len).abs();
    (1..=130).map(|degrees| sign * (degrees as f32).to_radians()).find(|&turn| along(angle + turn) <= 65_f32.to_radians().cos())
}
/// `pair_turn`, kept to a view that sees both (`sees(turn)`): its own side where that view does, else the other side's where that one
/// does, else no turn. Pallet's first scene turned the eye over BLUE's roof and OAK was gone behind it.
pub(super) fn pair_turn_seen(angle: f32, red: [f32; 2], other: [f32; 2], sees: impl Fn(f32) -> bool) -> f32 {
    let first = pair_turn(angle, red, other);
    if first == 0. || sees(first) {
        return first;
    }
    pair_turn_to(angle, red, other, -first.signum()).filter(|&turn| sees(turn)).unwrap_or(0.)
}
/// How far over its ground a person's head point lies (`head_of`).
const HEAD_POINT: f32 = 1.15;
/// Whether a talk's view shows both (reports of hidden speakers: a short one straight ahead of RED): the speaker's head and chest
/// and RED's head are each inside the picture above the text box, under no solid top, and not behind the other's body. `heads`:
/// RED's head point, the speaker's. The chest is half the head point's height over the ground, our figure: no file gives one.
pub(super) fn both_seen(top: impl Fn(Cell) -> Option<f32>, view: super::battle_sight::View, heads: [Vec3; 2]) -> bool {
    let body = |head: Vec3| super::battle_sight::Stand { feet: head - Vec3::Y * HEAD_POINT, height: super::battle_stage::FALLBACK_HEIGHT, radius: super::battle_stage::PERSON_RADIUS };
    let ahead = (view.look - view.eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let up = right.cross(ahead);
    let half = (view.lens.to_radians() / 2.).tan();
    // (the text box's top, as a height in the picture: -1 its foot, 1 its top)
    let text_box = -1. + 2. * (super::ui_tokens::TEXT_BOX_BOTTOM + super::ui_tokens::TEXT_BOX_H) / 720.;
    let in_picture = |p: Vec3| {
        let v = p - view.eye;
        let far = v.dot(ahead) * half;
        far > 0. && v.dot(right).abs() <= far * 16. / 9. && v.dot(up) <= far && v.dot(up) >= far * text_box
    };
    let [red, speaker] = heads;
    let chest = speaker - Vec3::Y * HEAD_POINT * 0.5;
    [(red, speaker), (speaker, red), (chest, red)]
        .iter()
        .all(|&(point, other)| in_picture(point) && !body(other).crosses(view.eye, point) && heads_seen(&top, view.eye, &[point]))
}
/// Whether a talk's view shows the speaker's face: in the picture above the text box, under no solid top and not behind RED's body.
/// RED covering his chest hides him not: Let's Go's own talks are so (D-1917). `heads` as for `both_seen`.
pub(super) fn face_seen(top: impl Fn(Cell) -> Option<f32>, view: super::battle_sight::View, heads: [Vec3; 2]) -> bool {
    let [red, speaker] = heads;
    let ahead = (view.look - view.eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let up = right.cross(ahead);
    let half = (view.lens.to_radians() / 2.).tan();
    let text_box = -1. + 2. * (super::ui_tokens::TEXT_BOX_BOTTOM + super::ui_tokens::TEXT_BOX_H) / 720.;
    // (his face stands a little over the head point, our figure; RED's body reaches his cap's top)
    let face = speaker + Vec3::Y * 0.15;
    let v = face - view.eye;
    let far = v.dot(ahead) * half;
    let body = super::battle_sight::Stand { feet: red - Vec3::Y * HEAD_POINT, height: firered_native_prototype::riding::RED_LINES[2], radius: super::battle_stage::PERSON_RADIUS };
    far > 0. && v.dot(right).abs() <= far * 16. / 9. && v.dot(up) <= far && v.dot(up) >= far * text_box && !body.crosses(view.eye, face) && heads_seen(top, view.eye, &[face])
}
/// `both_seen` of the camera as the game has it: `lens` is its field of view in radians, a sight's `View` counts in degrees.
pub(super) fn talk_sees(top: impl Fn(Cell) -> Option<f32>, eye: Vec3, look: Vec3, lens: f32, heads: [Vec3; 2]) -> bool {
    both_seen(top, super::battle_sight::View { eye, look, lens: lens.to_degrees() }, heads)
}
/// The view a talk is held in (design of the talk camera, 12-26): the first that shows both, `sees(turn, pitch, boom)`, in this
/// order. Play's own; a turn of 1 to 90 degrees, the side `first` turns to ahead of the other; a rise at play's angle in 14 steps
/// to the steepest; a turn with the camera drawn in to what stands clear (`clear(turn)`), never under the shortest boom; the other
/// end, risen as far as needed; else the steepest at play's angle, never play's own unchanged. -> (turn, pitch, boom).
pub(super) fn talk_view(pitch: f32, boom: f32, first: f32, clear: impl Fn(f32) -> f32, sees: impl Fn(f32, f32, f32) -> bool) -> (f32, f32, f32) {
    if sees(0., pitch, boom) {
        return (0., pitch, boom);
    }
    let side = if first < 0. { -1. } else { 1. };
    let turns = move || (1..=90).flat_map(move |d| [side, -side].map(|s| s * (d as f32).to_radians()));
    let rises = move || (0..=14).map(move |k| pitch + (PITCH_MOST - pitch).max(0.) * k as f32 / 14.);
    if let Some(turn) = turns().find(|&t| sees(t, pitch, boom)) {
        return (turn, pitch, boom);
    }
    if let Some(up) = rises().skip(1).find(|&up| sees(0., up, boom)) {
        return (0., up, boom);
    }
    let near = |t: f32| clear(t).clamp(MIN_BOOM.min(boom), boom);
    if let Some(turn) = turns().find(|&t| sees(t, pitch, near(t))) {
        return (turn, pitch, near(turn));
    }
    let back = std::f32::consts::PI;
    if let Some(up) = rises().find(|&up| sees(back, up, boom)) {
        return (back, up, boom);
    }
    (0., pitch.max(PITCH_MOST), boom)
}
#[cfg(test)]
mod talk_view_tests {
    use super::*;

    const PLAY: (f32, f32) = (0.66, 10.);
    /// BUG-5e1a7bf8: walking out of a camera box on Route 23 the view's start was a kick (17 of 640 across the picture in the first
    /// picture, then 11, 8, 6): the first picture after a box's figure changes moves the view no further than the next, in and out
    /// alike, and the view arrives without passing.
    #[test]
    fn the_view_gathers_speed_as_softly_as_it_loses_it() {
        let mut held = (0., 0.);
        for want in [1., 0.] {
            let mut moves = Vec::new();
            for _ in 0..60 {
                let next = soft_to(held, want, 1. / 60.);
                moves.push((next.0 - held.0).abs());
                assert!((next.0 - want) * (held.0 - want) >= -1e-4, "past it");
                held = next;
            }
            assert!(moves[0] < moves[1] && moves[1] < moves[2], "{:?}", &moves[..4]);
            assert!((held.0 - want).abs() < 0.001, "{}", held.0);
        }
    }
    /// BUG-5e1a7bf8: the eye walks over a step of two cells in the ground under it. Between two pictures its floor never jumps, and at
    /// every picture it stands over the ground right under it (the eye is 0.6 over its floor).
    #[test]
    fn the_eye_s_floor_never_steps_between_two_pictures() {
        let ground = |x: f32, _: f32| if x < 0. { 0. } else { 2. };
        let mut held: Option<(f32, f32)> = None;
        for k in 0..90 {
            let x = -3. + k as f32 * 4. / 60.;
            let next = eased_ground(held, Vec3::new(x, 0., 0.), 1. / 60., ground);
            assert!(held.is_none_or(|last| (next.0 - last.0).abs() <= 0.3), "picture {k}: {held:?} to {next:?}");
            assert!(next.0 + 0.6 >= ground(x, 0.), "picture {k}: the eye under the rock, floor {next:?}");
            held = Some(next);
        }
        assert!(held.is_some_and(|(floor, _)| floor > 1.99), "over the ledge at the end");
    }
    /// BUG-5e1a7bcf: a speaker walks 8 cells off and is taken away. On every picture after his line, the view asked of him is play's
    /// own: no rise, so the pitch and the eye's height over RED stay what they are in play.
    #[test]
    fn a_speaker_who_walks_off_takes_no_rise_with_him() {
        let red = Vec3::Y * HEAD_POINT;
        assert!(talk_held(false, true, false, red, red + Vec3::Z), "his line, a cell ahead");
        assert!(talk_held(false, false, false, red, red + Vec3::Z), "between two lines he stands: the view stays");
        for k in 1..=8 {
            let other = red + Vec3::new(-(k as f32), 0., 0.);
            assert!(!talk_held(false, false, true, red, other), "{k} cells off, walking with no line up");
        }
        assert!(!talk_held(false, true, false, red, red + Vec3::new(-8., 0., 0.)), "out of RED's reach");
        assert!(talk_held(true, false, true, red, red + Vec3::new(0., 0., 8.)), "a sighting's trainer walking up");
    }
    /// BUG-5e1a7c7f: the NURSE, two cells straight ahead over her counter, in Let's Go's own view of a Center (eye 2.44 up and 4.4
    /// south of his feet, looking 1.33 up): RED covers her chest, her face stands over his cap, as in Let's Go's picture
    /// (reference/talk-views-1231): she is not hidden and the view stays. One whose face is behind him is.
    #[test]
    fn a_speaker_whose_face_shows_over_red_is_not_hidden() {
        let (red, aim) = (Vec3::Y * HEAD_POINT, Vec3::Y * 1.333);
        let view = super::super::battle_sight::View { eye: Vec3::new(0., 2.44, 4.395), look: aim, lens: 35. };
        let nurse = red - Vec3::Z * 2.;
        assert!(!both_seen(|_| None, view, [red, nurse]), "her chest is behind him");
        assert!(face_seen(|_| None, view, [red, nurse]), "her face is over his cap");
        assert!(!face_seen(|_| None, view, [red, red - Vec3::Z * 0.8]), "a short way ahead he covers the face");
        assert!(!face_seen(|_| None, view, [red, red - Vec3::X * 9.]), "out of the picture");
        assert!(!face_seen(|c| (c == Cell(0, -1)).then_some(3.), view, [red, nurse]), "behind a wall");
    }
    /// RED on cell 0,0, the speaker one cell `ahead` (z), flat ground; the eye of a view of the pair, and whether it sees both.
    fn sees(speaker: Vec3, turn: f32, pitch: f32, boom: f32, top: impl Fn(Cell) -> Option<f32>) -> bool {
        let red = Vec3::Y * HEAD_POINT;
        let aim = sighting_goal(red, speaker);
        let eye = aim + boom_direction(turn, pitch) * boom;
        both_seen(top, super::super::battle_sight::View { eye, look: aim, lens: 42. }, [red, speaker])
    }

    /// BUG-5e1a7c47: the talk's sight asks the same solid figure as the camera: under a hanging lamp it neither turns nor rises.
    #[test]
    fn a_talk_under_a_hanging_lamp_keeps_play_s_view() {
        let level = |z: f32, y: f32| [[[-1.5, y, z - 0.5], [-1.5, y, z + 0.5], [2.5, y, z + 0.5]], [[-1.5, y, z - 0.5], [2.5, y, z + 0.5], [2.5, y, z - 0.5]]];
        let mut faces = level(3., 0.).to_vec();
        faces.extend(level(3., 2.6));
        faces.extend(level(3., 4.6));
        let mut tops: std::collections::HashMap<Cell, f32> = [(Cell(0, 3), 4.6), (Cell(1, 3), 4.6)].into();
        firered_native_prototype::world_zone::unhang(&mut tops, &faces, |_| Some(0.));
        let beside = Vec3::new(1., HEAD_POINT, 0.);
        let top = |cell| tops.get(&cell).copied();
        assert_eq!(talk_view(PLAY.0, PLAY.1, 1., |_| PLAY.1, |t, p, b| sees(beside, t, p, b, top)), (0., PLAY.0, PLAY.1), "a lamp is over the sight, not in it");
        // two made cells of the standing world, each with only a hung thing over its floor (from, to): Viridian Gym (13,16), Pewter Gym (10,4)
        for (from, to) in [(1.96, 3.3), (2.95, 2.95)] {
            let mut faces = level(3., 0.).to_vec();
            faces.extend(level(3., from));
            faces.extend(level(3., to));
            let mut tops: std::collections::HashMap<Cell, f32> = [(Cell(0, 3), to), (Cell(1, 3), to)].into();
            firered_native_prototype::world_zone::unhang(&mut tops, &faces, |_| Some(0.));
            let top = |cell| tops.get(&cell).copied();
            assert_eq!(talk_view(PLAY.0, PLAY.1, 1., |_| PLAY.1, |t, p, b| sees(beside, t, p, b, top)), (0., PLAY.0, PLAY.1), "hung from {from} to {to}");
        }
    }

    #[test]
    fn a_speaker_straight_ahead_behind_red_is_not_seen_and_the_least_turn_shows_him() {
        let speaker = Vec3::new(0., HEAD_POINT, -1.);
        let open = |_| None;
        let eye = sighting_goal(Vec3::Y * HEAD_POINT, speaker) + boom_direction(0., PLAY.0) * PLAY.1;
        assert!(heads_seen(open, eye, &[speaker]), "the old test saw him: RED's body was never asked");
        assert!(!sees(speaker, 0., PLAY.0, PLAY.1, open), "his chest is behind RED");
        let (turn, pitch, boom) = talk_view(PLAY.0, PLAY.1, 1., |_| PLAY.1, |t, p, b| sees(speaker, t, p, b, open));
        assert!(turn != 0. && turn.abs() < std::f32::consts::FRAC_PI_2 && (pitch, boom) == PLAY, "{turn} {pitch} {boom}");
        let beside = Vec3::new(1., HEAD_POINT, 0.);
        assert_eq!(talk_view(PLAY.0, PLAY.1, 1., |_| PLAY.1, |t, p, b| sees(beside, t, p, b, open)), (0., PLAY.0, PLAY.1), "play's view stays");
    }

    #[test]
    fn the_game_s_own_lens_sees_two_who_stand_side_by_side() {
        let (red, beside) = (Vec3::Y * HEAD_POINT, Vec3::new(1., HEAD_POINT, 0.));
        let aim = sighting_goal(red, beside);
        for row in [None, Some(firered_native_prototype::riding::View { fov: firered_native_prototype::riding::CAMERA_FOV_MADE, pitch: PLAY.0, boom: PLAY.1, measured: false })] {
            let lens = firered_native_prototype::riding::camera_fov(row);
            assert!(talk_sees(|_| None, aim + boom_direction(0., PLAY.0) * PLAY.1, aim, lens, [red, beside]), "{lens}");
        }
    }

    #[test]
    fn a_person_pressed_is_a_speaker_and_a_thing_is_not() {
        let people = [(1, "OBJ_EVENT_GFX_BOY"), (2, "OBJ_EVENT_GFX_ITEM_BALL")];
        assert_eq!(pressed_speaker(1, people.into_iter()), Some(1));
        assert_eq!(pressed_speaker(2, people.into_iter()), None, "a ball");
        assert_eq!(pressed_speaker(0, people.into_iter()), None, "nobody");
    }

    #[test]
    fn with_walls_on_both_sides_the_camera_rises() {
        let speaker = Vec3::new(0., HEAD_POINT, -1.);
        let corridor = |c: Cell| (c.0 != 0).then_some(4.);
        let (turn, pitch, _) = talk_view(PLAY.0, PLAY.1, 1., |_| PLAY.1, |t, p, b| sees(speaker, t, p, b, corridor));
        assert!(turn == 0. && pitch > PLAY.0, "{turn} {pitch}");
    }

    #[test]
    fn a_view_nothing_passes_is_never_play_s_own_unchanged() {
        assert_eq!(talk_view(PLAY.0, PLAY.1, -1., |_| 0., |_, _, _| false), (0., PITCH_MOST, PLAY.1));
    }
}
/// Where the eye of a turned view of the pair stands as it is drawn: `adds`, the camera box's own (`box_adds`: pitch, distance,
/// lens, the aim's lift and its way south, angle), on top of the place's `angle`, `pitch` and `boom`. The sight test takes this eye.
pub(super) fn drawn_eye(heads: [Vec3; 2], angle: f32, pitch: f32, boom: f32, adds: [f32; 6], ground_at: impl Fn(f32, f32) -> f32) -> Vec3 {
    let [add_pitch, add_boom, _, add_up, add_south, add_angle] = adds;
    let aim = sighting_goal(heads[0] + Vec3::new(0., add_up, add_south), heads[1]);
    eye_of(aim, boom_direction(angle + add_angle, pitch + add_pitch), boom + add_boom, ground_at)
}
/// Whether no line from `eye` to one of `heads` runs under the solid height of a cell it crosses (`top`, the camera's own measure,
/// D-1561): from 0.8 off the head, so his own cell's eave hides nobody. A few hundred look-ups, so it may be asked every frame.
pub(super) fn heads_seen(top: impl Fn(Cell) -> Option<f32>, eye: Vec3, heads: &[Vec3]) -> bool {
    heads.iter().all(|&head| {
        let way = eye - head;
        let steps = (way.length() * 10.).ceil() as i32;
        (8..steps).all(|k| {
            let p = head + way * (k as f32 / steps as f32);
            top(Cell(p.x.round() as i32, p.z.round() as i32)).is_none_or(|top| p.y >= top)
        })
    })
}
/// The scene camera for a made-up scene, no window and no assets: RED at cell 0,0 on flat ground, one other person, the game's own
/// steps in `animate`'s order, held still (no easing, no walls, no camera box).
#[cfg(test)]
pub(super) mod scene_rig {
    use super::*;

    pub(crate) struct Scene {
        /// The other person's cell from RED's, x east, z south.
        pub other: [f32; 2],
        /// The trainer a sighting has just begun with.
        pub focus: Option<u16>,
        /// A script runs.
        pub active: bool,
        /// The person the script last walked, and whether a line is up.
        pub came: Option<u16>,
        pub line_up: bool,
    }

    pub(crate) struct Shot {
        pub eye: Vec3,
        pub aim: Vec3,
    }

    pub(crate) const HEAD: f32 = 1.15;

    /// The camera's place and aim, the camera at his own angle `angle` (0: south of him).
    pub(crate) fn shot(scene: &Scene, angle: f32) -> Shot {
        let walker = talk_walker(scene.came, scene.line_up, scene.active);
        let look = next_look((None, false), scene.focus, true, scene.active, walker, |_| false);
        let pair = look.0.filter(|_| scene.focus.is_some() || scene.active).map(|_| scene.other);
        let turn = pair.map_or(0., |at| pair_turn(angle, [0., 0.], at));
        let aim = scene_aim(None, pair.map(|at| Vec3::new(at[0], HEAD, at[1])), Vec3::new(0., HEAD, 0.));
        let eye = eye_of(aim, boom_direction(angle + turn, 26f32.to_radians()), 6., |_, _| 0.);
        Shot { eye, aim }
    }

    /// Where a point stands on the picture, across and up, in tangents from its middle; none behind the eye.
    pub(crate) fn on_picture(shot: &Shot, point: Vec3) -> Option<[f32; 2]> {
        let camera = Transform::from_translation(shot.eye).looking_at(shot.aim, Vec3::Y);
        let seen = camera.rotation.inverse() * (point - shot.eye);
        (seen.z < 0.).then(|| [seen.x / -seen.z, seen.y / -seen.z])
    }

    /// How far apart the two heads stand across the picture (0: one behind the other).
    pub(crate) fn apart(scene: &Scene, angle: f32) -> f32 {
        let shot = shot(scene, angle);
        let red = on_picture(&shot, Vec3::new(0., HEAD, 0.)).expect("RED before the eye");
        let other = on_picture(&shot, Vec3::new(scene.other[0], HEAD, scene.other[1])).expect("the other before the eye");
        (red[0] - other[0]).abs()
    }

    #[test]
    fn a_trainer_who_saw_him_from_ahead_shows_beside_red_from_every_side() {
        for (angle, ahead) in [(0., [0., -1.]), (std::f32::consts::PI, [0., 1.]), (std::f32::consts::FRAC_PI_2, [-1., 0.])] {
            let scene = Scene { other: ahead, focus: Some(1), active: true, came: None, line_up: true };
            assert!(apart(&scene, angle) > 0.08, "angle {angle}: {}", apart(&scene, angle));
        }
    }

    /// BUG-94fa66d0: BLUE walks up from ahead with no sighting and speaks.
    #[test]
    fn who_walked_up_in_a_script_shows_beside_red_from_his_first_line() {
        let walked = |came, line_up| Scene { other: [0., -1.], focus: None, active: true, came, line_up };
        assert!(apart(&walked(Some(1), true), 0.) > 0.08, "{}", apart(&walked(Some(1), true), 0.));
        assert!(apart(&walked(Some(1), false), 0.) < 0.01, "not while he only walks");
        assert!(apart(&walked(None, true), 0.) < 0.01, "a talk by RED's own press moves nothing");
    }

    // A zone with a camera box looks flatter than the place's own angle: a head a wall hides from that eye is hidden.
    #[test]
    fn a_head_hidden_from_the_eye_a_camera_box_draws_reads_hidden() {
        let heads = [Vec3::new(0., 1.15, 0.), Vec3::new(0., 1.15, -1.)];
        let wall = |c: Cell| (c == Cell(0, 2)).then_some(2.2);
        let seen = |adds: [f32; 6]| heads_seen(wall, drawn_eye(heads, 0., 0.66, 10., adds, |_, _| 0.), &heads);
        assert!(seen([0.; 6]), "the place's own eye looks over the wall");
        assert!(!seen([-0.2, 0., 0., 0., 0., 0.]), "the box's flatter eye does not");
    }

    /// Pallet's first scene: RED on the trigger (9,0), OAK one south (9,1), the camera at home looking north at 32 degrees from 10.5.
    /// `pair_turn` swings the eye east, over BLUE's house (cells 12..15 by 3..6, 4.2 high), whose roof covers OAK; the player's own house
    /// stands the same way to the west.
    #[test]
    fn the_pair_is_turned_only_to_a_view_that_sees_both() {
        let house = |x0: i32, x1: i32| (x0..=x1).flat_map(|x| (3..=6).map(move |z| (Cell(x, z), 4.2f32)));
        let (red, oak) = ([9., 0.], [9., 1.]);
        let heads = [Vec3::new(9., HEAD, 0.), Vec3::new(9., HEAD, 1.)];
        let turned = |standing: &std::collections::HashMap<Cell, f32>| {
            pair_turn_seen(0., red, oak, |turn| heads_seen(|c| standing.get(&c).copied(), eye_of(sighting_goal(heads[0], heads[1]), boom_direction(turn, 32f32.to_radians()), 10.5, |_, _| 0.), &heads))
        };
        let first = pair_turn(0., red, oak);
        assert!(first > 0., "the eye swings east first: {first}");
        assert_eq!(turned(&Default::default()), first, "nothing stands there");
        let blue: std::collections::HashMap<Cell, f32> = house(12, 15).collect();
        assert!(!heads_seen(|c| blue.get(&c).copied(), eye_of(sighting_goal(heads[0], heads[1]), boom_direction(first, 32f32.to_radians()), 10.5, |_, _| 0.), &heads), "OAK behind BLUE's roof");
        assert_eq!(turned(&blue), -first, "the other side");
        let both: std::collections::HashMap<Cell, f32> = house(12, 15).chain(house(4, 7)).collect();
        assert_eq!(turned(&both), 0., "both sides hide him: no turn");
    }

    /// The cost, as a count and not a clock: a turn's choice reads the height map once each tenth of a tile along its lines, and it
    /// has at most four of them (two heads, two sides).
    #[test]
    fn the_sight_test_reads_the_height_map_a_bounded_number_of_times() {
        let heads = [Vec3::new(9., HEAD, 0.), Vec3::new(9., HEAD, 1.)];
        for standing in [None, Some(100.)] {
            let reads = std::cell::Cell::new(0);
            pair_turn_seen(0., [9., 0.], [9., 1.], |turn| {
                let eye = eye_of(sighting_goal(heads[0], heads[1]), boom_direction(turn, 32f32.to_radians()), 10.5, |_, _| 0.);
                heads_seen(|_| { reads.set(reads.get() + 1); standing }, eye, &heads)
            });
            assert!((1..=4 * 110).contains(&reads.get()), "{standing:?}: {}", reads.get());
        }
    }

    /// BUG-5e1a7bcf: BLUE runs off after the battle (S.S. ANNE 2F); the view went with him and RED left the picture.
    #[test]
    fn a_speaker_who_walks_8_cells_off_never_takes_red_out_of_the_picture() {
        let red = Vec3::new(0., HEAD, 0.);
        for dir in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let mut last = red;
            for step in 1..=32 {
                let speaker = red + dir * (step as f32 * 0.25);
                let aim = scene_aim(None, Some(held_by_red(red, speaker)), red);
                assert!(aim.distance(red) <= 2.001, "{dir:?} step {step}: {aim}");
                assert!(aim.distance(last) <= 0.126, "no jump: {dir:?} step {step}: {last} to {aim}");
                last = aim;
            }
        }
    }

    #[test]
    fn with_nobody_framed_the_camera_stays_behind_red() {
        let scene = Scene { other: [0., -1.], focus: None, active: false, came: None, line_up: false };
        assert!(apart(&scene, 0.) < 0.01);
        assert_eq!(shot(&scene, 0.).aim, Vec3::new(0., HEAD, 0.));
    }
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

/// The angles a lift tries, from `pitch` to the steepest.
fn lift_angles(pitch: f32) -> impl Iterator<Item = f32> {
    const STEPS: usize = 14;
    (0..=STEPS).map(move |k| pitch + (PITCH_MOST - pitch).max(0.) * k as f32 / STEPS as f32)
}

/// Whether the eye and the near end of its line at `lifted` are over everything solid (`tops`: the highest solid point over each cell).
fn is_clear(tops: &std::collections::HashMap<Cell, f32>, target: Vec3, angle: f32, lifted: f32, boom: f32) -> bool {
    let direction = boom_direction(angle, lifted);
    [0., 0.5, 1.].iter().all(|back| {
        let point = target + direction * (boom - back);
        tops.get(&Cell(point.x.round() as i32, point.z.round() as i32)).is_none_or(|&top| point.y > top)
    })
}

/// D-1561: the camera's angle on a made zone: raised only while the eye or the near end of its line would be inside something solid.
/// Its distance is kept, and what only stands between it and RED moves nothing.
pub(super) fn out_of_solid(tops: &std::collections::HashMap<Cell, f32>, target: Vec3, angle: f32, pitch: f32, boom: f32) -> f32 {
    // (under something higher than the steepest angle clears: the steepest)
    lift_angles(pitch).find(|&lifted| is_clear(tops, target, angle, lifted, boom)).unwrap_or(pitch.max(PITCH_MOST))
}

/// The lift of one of Let's Go's cameras (a zone's box): out of something solid only as far as RED stays in the picture (`keeps`), else
/// it stands as measured. The solid figure is the highest of anything in a cell, a ceiling light included, and a box looks at a point
/// beside RED, so the steep lift slid him off the picture on BLAINE's stage (BUG-5e1a7c47).
pub(super) fn box_out_of_solid(tops: &std::collections::HashMap<Cell, f32>, target: Vec3, angle: f32, pitch: f32, boom: f32, keeps: impl Fn(f32) -> bool) -> f32 {
    lift_angles(pitch)
        .take_while(|&lifted| keeps(lifted))
        .find(|&lifted| is_clear(tops, target, angle, lifted, boom))
        .unwrap_or(pitch)
}

/// Whether RED, standing on `feet`, is whole in the picture of the eye at `eye` looking at `target` with the lens `fov` (top to bottom, radians).
pub(super) fn red_in_frame(eye: Vec3, target: Vec3, fov: f32, feet: Vec3) -> bool {
    let camera = Transform::from_translation(eye).looking_at(target, Vec3::Y).compute_affine().inverse();
    let tall = (fov / 2.).tan();
    [feet, feet + Vec3::Y * firered_native_prototype::riding::RED_LINES[2]].iter().all(|&point| {
        let local = camera.transform_point3(point);
        local.z < -0.1 && (local.y / local.z).abs() <= tall && (local.x / local.z).abs() <= tall * 16. / 9.
    })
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
        let body = feet + Vec3::Y * firered_native_prototype::riding::RED_LINES[0];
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

/// One picture of a figure on its way to `want`, from rest and to rest (a critically damped spring): `held` = (value, speed). The
/// first picture after `want` changes moves it least, so the view gathers speed as softly as it loses it (BUG-5e1a7bf8).
pub(super) fn soft_to(held: (f32, f32), want: f32, dt: f32) -> (f32, f32) {
    const RATE: f32 = 16.;
    let (off, speed) = (held.0 - want, held.1);
    let (push, fade) = ((speed + RATE * off) * dt, (-RATE * dt).exp());
    (want + (off + push) * fade, (speed - RATE * push) * fade)
}

/// The ground the eye is kept over, eased: a camera box carries the eye across a ledge of rock, and the ground right under it steps in
/// one picture (BUG-5e1a7bf8: RED was hidden to the waist, then the view jumped). `at`: where the eye would be; the highest ground a
/// cell round it is the aim, so the eye has begun to rise before it is over the ledge. `held`: the last picture's (height, speed), none
/// at a cut.
pub(super) fn eased_ground(held: Option<(f32, f32)>, at: Vec3, dt: f32, ground_at: impl Fn(f32, f32) -> f32) -> (f32, f32) {
    let near = [-1., 0., 1.];
    let want = near.iter().flat_map(|&dx| near.map(|dz| (dx, dz))).map(|(dx, dz)| ground_at(at.x + dx, at.z + dz)).fold(f32::MIN, f32::max);
    held.map_or((want, 0.), |held| soft_to(held, want, dt))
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
pub(super) fn border_ahead(world: &firered_native_prototype::World, map: &str, at: (i32, i32), held_via: Option<&str>, duration: u8) -> Option<String> {
    // The line lies farther the faster he goes (design crossing-pause, card D): the files get the time a walk gives them.
    let line = ahead_reach(AHEAD_FAR, duration);
    nearest_border(world, map, at, held_via, &|via| if held_via == Some(via) { line + AHEAD_SWITCH } else { line })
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
pub(super) fn hold_donor_water<'a>(c: &mut Commands, held: &mut HashMap<String, Entity>, maps: impl IntoIterator<Item = &'a String>, scenes: &HashMap<String, Vec<String>>, load: &dyn Fn(&str) -> Handle<Scene>, zone: &dyn Fn(&str) -> bool) {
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
    mut old: Query<(Entity, Option<&MapPiece>, Option<&PersonModel>, &mut Transform), (With<Geometry>, Without<LetsGoScene>, Without<super::zone_scene::Stood>, Without<super::zone_scene::Leaving>)>,
    mut last_settings: Local<(Option<(bool, bool)>, Option<(String, Cell)>)>,
    preferences: Res<Preferences>,
    catalog: Res<models::Catalog>,
    scenery: Res<models::Scenery>,
    mut scenes: Query<(Entity, &LetsGoScene, &mut Transform, &mut Visibility, Has<Unsettled>)>,
    mut shift: ResMut<WorldShift>,
    kit: Res<models::Kit>,
    (mut clear, mut sun, mut roles, look): (ResMut<ClearColor>, Query<&mut DirectionalLight, With<SceneSun>>, Query<&mut models::Character>, Res<super::daynight_scene::DayLook>),
    (field, session, residency, zones, server, mut zones_ahead, stood): (Res<field_screen::Field>, Res<super::persistence::Session>, Res<models::SceneResidency>, Option<Res<super::zone_scene::ZoneScenes>>, Res<AssetServer>, Option<ResMut<super::zone_scene::ZonesAhead>>, Query<(Entity, &super::zone_scene::Stood, Has<super::zone_scene::MadeAhead>)>),
    mut sea_line: Option<ResMut<super::letsgo_material::FadeLine>>,
    (mut trees, fade, mut ahead, mut scene_ahead, mut border_ahead, mut late): (ResMut<BorderTrees>, Option<Res<super::fade::Fade>>, ResMut<TerrainAhead>, ResMut<SceneAhead>, ResMut<BorderAhead>, Option<ResMut<LatePeople>>),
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
    super::crossing_log::flush_from(&mut c);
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
    if let Some(line) = sea_line.as_mut() {
        // the made sea's picture is read by the place in the world, in the frame the drawn zones share; 60 is a whole number of the
        // picture's 6 cells, which keeps the figures small
        let frame = scenery.sea_frame.get(&m.id).copied().unwrap_or([0; 2]);
        line.0.sea = Vec4::new((frame[0] as f32 + 0.5).rem_euclid(60.), (frame[1] as f32 + 0.5).rem_euclid(60.), 0., 0.);
    }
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
                spawn_scenery(&mut c, &a, &mut meshes, &s.world, &maps, id, o, &preferences, &scenery, &kit, &mut sp);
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
                spawn_made_water(&mut c, &a, &mut meshes, &owner, pair, Transform::default(), None, None);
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
    if !zone {
        timed!(sp.terrain, spawn_markers(&mut c, &a, &mut meshes, m));
    }
    if zone {
        let mut seas: Vec<super::zone_scene::SeaZone> = Vec::new();
        let mut reach: Vec<(String, Cell)> = Vec::new();
        // the water the far sea wears: a zone's own where its model holds it and names a side, else the first such zone's donor
        let (mut own_look, mut donor_look): (Option<String>, Option<String>) = (None, None);
        // The grids of what is drawn (never of a part or neighbour that is not), and their box in the place's cells: the far sea is carried past all of them.
        let grids = s.world.laid.as_deref().map_or_else(
            || std::iter::once((m.id.clone(), Cell::default())).chain(m.joined.iter().cloned()).map(|(place, at)| firered_native_prototype::world_layer::SeaGrid { place, at, part: None }).collect(),
            |laid| laid.sea_grids(&m.id, s.game.position, &m.joined, (m.width() as i32, m.height() as i32)));
        let around = grids.iter().fold([0, 0, 0, 0], |a: [i32; 4], g| {
            let (w, h) = g.part.as_ref().map_or_else(|| { let z = s.world.map(&g.place); (z.width() as i32, z.height() as i32) }, |(_, _, size)| *size);
            [a[0].min(g.at.0), a[1].min(g.at.1), a[2].max(g.at.0 + w), a[3].max(g.at.1 + h)]
        });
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
            spawn_pond_sheets(&mut c, &a, &mut meshes, &mut ahead.water, &ponds, donor, "zone");
            // FORM.md's `sea`: the sides that end in water with nothing past them, grid by grid.
            if let Some(folder) = folder {
                for grid in grids.iter().filter(|g| g.place == id) {
                    let map = match &grid.part {
                        Some((_, by, size)) => std::borrow::Cow::Owned(super::zone_scene::part(s.world.map(&id), *by, *size)),
                        None => std::borrow::Cow::Borrowed(s.world.map(&id)),
                    };
                    let shown = match &grid.part {
                        Some((zone, _, _)) => vec![(zone.clone(), Cell::default())],
                        None => drawn.clone(),
                    };
                    let sides: Vec<_> = shown.iter().flat_map(|(zone, _)| firered_native_prototype::world_zone::sea(folder, zone)).collect();
                    let out = super::zone_scene::sea_out(&map, &sides, [around[0] - grid.at.0, around[1] - grid.at.1, around[2] - grid.at.0, around[3] - grid.at.1]);
                    let own = out.as_ref().map_or_else(Vec::new, |(level, _)| super::zone_scene::water(&map).into_iter().filter(|(at, _)| at == level).flat_map(|(_, cells)| cells).collect());
                    if out.is_some() {
                        donor_look.get_or_insert_with(|| donor.to_string());
                        if own_look.is_none() {
                            own_look = shown.iter().map(|(zone, _)| zone).find(|zone| holding.contains(zone) && !firered_native_prototype::world_zone::sea(folder, zone).is_empty()).cloned();
                        }
                    }
                    reach.extend(shown.iter().map(|(zone, at)| (zone.clone(), Cell(grid.at.0 + at.0, grid.at.1 + at.1))));
                    seas.push(super::zone_scene::SeaZone { at: grid.at, width: map.width() as i32, height: map.height() as i32, out, own, bare: super::zone_scene::bare(&map, &sides).into_iter().collect() });
                }
            }
            for (level, cells) in &ponds {      // the pale shore line along the bank: the donor's foam look, hidden until it is drawn
                let foam = kept_water(&mut ahead.water, &mut meshes, (2, level.to_bits(), cells), || pond_foam_mesh(cells, *level));
                c.spawn((geo(), Mesh3d(foam), MeshMaterial3d(a.colors[WATER].clone()), Visibility::Hidden, NotShadowCaster,
                         OuterFoam { map: donor.to_string() }, Transform::from_translation(origin())));
            }
        }
        ORIGIN.with(|v| v.set(Vec3::ZERO));
        // The sea past the zones' edges is one sheet and one bed, each cell once, laid when every drawn zone has been read.
        if let Some(look) = own_look.or(donor_look) {
            let far = super::zone_scene::far_sea(&seas);
            let carried: std::sync::Arc<[(i32, i32)]> = far.iter().flat_map(|(_, cells)| cells.iter().copied()).collect();
            for (level, bed) in super::zone_scene::sea_bed(&seas) {
                let cells = far.iter().find(|(at, _)| *at == level).map_or_else(Vec::new, |(_, cells)| cells.clone());
                let (pos, local, idx) = pond_sheet_points(level, &bed);
                let pair = (far_sheet(level, &cells), made_water_meshes(pos, &local, idx, SEA_FLOOR_UNDER).1);
                let under = FarSea { level, cells: bed, zones: reach.clone(), carried: carried.clone() };
                let laid = (FarSea { level, cells, zones: reach.clone(), carried: carried.clone() }, under);
                spawn_made_water(&mut c, &a, &mut meshes, pond_water_donor(&look), pair, Transform::default(), None, Some(laid));
            }
        }
    }
    // What stands of the made world is kept where it is still drawn; the rest of it goes.
    let mut standing: std::collections::HashMap<String, Vec<Entity>> = Default::default();
    let mut ahead: std::collections::HashSet<Entity> = Default::default();
    for (e, thing, waits) in &stood {
        standing.entry(thing.0.clone()).or_default().push(e);
        if waits {
            ahead.insert(e);
        }
    }
    if let (true, Some(zones)) = (zone, &zones) {
        super::zone_scene::spawn(&mut c, &server, zones, m, s.world.laid.as_deref(), &mut standing, &ahead, s.game.position, zones_ahead.as_deref_mut());
    }
    for e in standing.into_values().flatten() {
        // (a walk over a border only hides them: the despawn is a budget a frame after, BUG-24511ded)
        if crossing {
            super::zone_scene::leave(&mut c, e);
        } else {
            c.entity(e).despawn();
        }
    }
    // RC-14: no sky outside an indoor map, built room or not: black outside it (the map's own indoor mark decides,
    // FireRed's MAP_TYPE_INDOOR). No outdoor sun colour there, nor under the ground (MC-7).
    // The sun's colour is the hour's, written every frame by daynight_scene::shine (white in a room or under the ground: map_light).
    let open = zone && super::zone_scene::open_sky(&mut Default::default(), zones.as_deref(), &s.world, &s.game.map, s.game.position);
    clear.0 = super::letsgo_material::outside_at(m.closed_over() && !open, false, look.sky());
    // SW-14: how long making the world took (the commands it queued, not the frame they are applied in).
    let ms = started.elapsed().as_secs_f32() * 1000.;
    if crossing {
        super::crossing_log::arm(&m.id);
        eprintln!("[S1] crossed into {}: {} map(s) kept, {} made, {ms:.1} ms [parts: scene-queue {t_scene:.1} ({made_scenes} spawned), geometry {t_geo:.1}, border-fill {t_border:.1}]", m.id, drawn.len(), maps.len() - drawn.len().min(maps.len()));
    } else if !inside {
        eprintln!("[S1] full rebuild at {}: {} map(s) made, {ms:.1} ms", m.id, maps.len());
    }
    // RC-10 (BL-3140): the people of every drawn bordering map stand at their places (world_fill::people_in_view);
    // they move once the player is in their map. Drawn with no id, so nothing moves them.
    // By the hide flag as it stands with MAP SCENES on; everyone of the exploration fixture with it off.
    let people_from = std::time::Instant::now();
    let flag = |f: u16| session.state.events.flag_get(f);
    let scenes = preferences.actor_scenes && preferences.field_scripts;
    let seen = |map: &str, n: &firered_native_prototype::Npc| field.actor_data.seen_from_outside(map, n, scenes.then_some(&flag as &dyn Fn(u16) -> bool));
    let mut claimed: Vec<Entity> = Vec::new();
    // (the neighbours' people not yet standing: on a crossing the nearest are made in this frame and the rest follow, BUG-24511ded)
    let mut unmade: Vec<LatePerson> = Vec::new();
    for p in super::world_fill::people_in_view(&s.world, &m.id, &maps, &seen).into_iter().filter(|p| p.map != m.id) {
        let at = Vec3::new(p.at.0 as f32, 0., p.at.1 as f32);
        let o = maps.iter().find(|(id, _)| *id == p.map).map_or(Vec3::ZERO, |(_, o)| *o);
        let lift = scenery.ground(preferences.letsgo_scenery, &p.map, at.x - o.x, at.z - o.z);
        if !firered_native_prototype::people_models::table().is_person(&p.graphics) {
            // (a cut tree of a bordering place stands as its layer says from here too, D-1743)
            let cell = firered_native_prototype::Cell(p.at.0 - o.x as i32, p.at.1 - o.z as i32);
            let pose = s.world.laid.as_deref().filter(|_| p.graphics.ends_with("_CUT_TREE")).map(|l| l.pose(&p.map, cell)).filter(|p| *p != ([0., 0.], 0.));
            let spot = at + Vec3::Y * lift + pose.map_or(Vec3::ZERO, |([x, z], _)| Vec3::new(x, 0., z));
            let stood = thing(&mut c, &a, &catalog, &p.graphics, 0, Cell(p.at.0, p.at.1), spot, 0., None, false, None, Vec2::ZERO, false);
            if let (Some(entity), Some((_, turn))) = (stood, pose) {
                c.entity(entity).entry::<Transform>().and_modify(move |mut t| t.rotate_y(turn));
            }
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
        if std::env::var_os("FR3D_LOG_DRAWN").is_some() {
            eprintln!("neighbour person: {} {} {} at {},{}", p.map, p.local_id, p.graphics, at.x, at.z);
        }
        let y = models::npc_key(&p.graphics).map_or(0.025 + lift, |key| models::ahead_swim_y(&s.world, &scenery, preferences.letsgo_scenery, &p.map, at.x - o.x, at.z - o.z, key, &catalog, 0.025 + lift));
        let from_him = Vec2::new(at.x - s.game.position.0 as f32, at.z - s.game.position.1 as f32).length_squared();
        unmade.push(LatePerson { key: pkey, graphics: p.graphics.clone(), at, y, far: from_him });
    }
    if let Some(late) = late.as_mut().filter(|_| crossing) {
        late.hold(std::mem::take(&mut unmade));
    } else if let Some(late) = late.as_mut() {
        late.clear();      // (under a door's darkness every one is made at once)
    }
    for p in unmade {
        sp.people_made += 1;
        timed!(sp.models, make_neighbour(&mut c, &a, &catalog, &p));
    }
    // BL-3184: what a thing rests on is the furniture on its cell: the built room's piece at its measured top, else a table's height.
    let plan = m.indoor.then(|| firered_native_prototype::furniture_plan::plan(m));
    let people = firered_native_prototype::people_models::table();
    // A thing the made zone's own piece stands for is drawn by that piece alone (zone_scene::show_things).
    let stood = zones.as_ref().filter(|_| zone).map(|z| super::zone_scene::stood_for(z, m, s.world.laid.as_deref(), field.line_map(&m.id), s.game.position)).unwrap_or_default();
    for n in &m.npcs {
        if n.invisible || stood.contains(&n.local_id) && !people.is_person(&n.graphics) {
            continue;
        }
        if !people.is_person(&n.graphics) {
            // D-1122: a doll rests on the piece under it, a doll in the wall row on the piece standing against that wall (firered_native_prototype::furniture_plan::doll_rest),
            // and is drawn on that piece's cell.
            let under = plan.as_ref().and_then(|p| {
                if n.is_doll() { firered_native_prototype::furniture_plan::doll_rest(p, n.at) } else { firered_native_prototype::furniture_plan::rest_under(p, n.at).map(|piece| (piece, n.at)) }
            });
            // (a piece one stands on is in `scenery.ground` already, for a thing as for a person: nothing is added for it here)
            let rest = under.filter(|(piece, _)| !piece.stand).map_or(0., |(piece, _)| firered_native_prototype::furniture_plan::SURFACE_H);
            // seel-in-armchair: a Pokemon on a seat is drawn to fit it
            let seat = under.filter(|(piece, _)| piece.stand && !n.is_doll() && people.row(&n.graphics).is_some_and(|r| r.kind == firered_native_prototype::people_models::Kind::Pokemon));
            let seat = seat.map(|_| firered_native_prototype::furniture_plan::SEAT_W);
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
                } else {
                    let (made, cell) = laid.map_or((m.id.as_str(), n.at), |l| l.file_at(&m.id, n.at));
                    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path());
                    let walked = m.terrain_walkable(n.at);
                    if n.is_doll() {
                        if let Some((top, on)) = folder.and_then(|f| firered_native_prototype::world_zone::doll_top(f, made, cell, ground, walked)) {
                            // (a doll in the wall row is drawn on the piece south of it)
                            let drawn = Cell(n.at.0 + on.0 - cell.0, n.at.1 + on.1 - cell.1);
                            ground = scenery.ground(preferences.letsgo_scenery, &m.id, drawn.0 as f32, drawn.1 as f32);
                            shift = Vec2::new((drawn.0 - n.at.0) as f32, (drawn.1 - n.at.1) as f32);
                            rest = top - ground;
                        } else {
                            // (no piece of the made room under it: on the floor, whatever FireRed's furniture was)
                            ground = scenery.ground(preferences.letsgo_scenery, &m.id, n.at.0 as f32, n.at.1 as f32);
                            (shift, rest) = (Vec2::ZERO, 0.);
                        }
                    } else {
                        // BUG-5e1a7c41: on what is drawn under its own point; a walked cell takes a step or a plank, never more.
                        let most = if walked { firered_native_prototype::world_zone::STEP_MOST } else { firered_native_prototype::world_zone::FURNITURE_MOST };
                        if let Some(top) = folder.and_then(|f| firered_native_prototype::world_zone::face_under(f, made, cell, ground, most)) {
                            rest = top - ground;
                        }
                    }
                }
                // A ball lies on what is under part of it and keeps out of what stands beside it (BUG-5e1a7c41).
                if n.graphics.ends_with("ITEM_BALL") {
                    let (made, cell) = laid.map_or((m.id.as_str(), n.at), |l| l.file_at(&m.id, n.at));
                    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path());
                    let at = match laid.and_then(|l| l.shown(&m.id, n.local_id)) {
                        Some([x, _, z]) => [x, z],
                        None => [cell.0 as f32 + 0.5, cell.1 as f32 + 0.5],
                    };
                    if let Some(round) = folder.and_then(|f| firered_native_prototype::world_zone::round_over(f, made, at)) {
                        let (aside, height) = firered_native_prototype::world_zone::ball_rest(&round, ground + rest);
                        (shift, rest) = (shift + Vec2::from(aside), height - ground);
                    }
                }
            }
            thing(&mut c, &a, &catalog, &n.graphics, n.local_id, n.at, cell_position(n.at) + Vec3::new(shift.x, ground, shift.y), rest, plan.as_ref().filter(|_| firered_native_prototype::furniture_plan::built(m)), n.is_doll(), seat, shift, m.indoor);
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
    super::crossing_log::flush_to(&mut c);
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
    // (the seventh: the boat a script's camera holds, `boat_look`)
    mut held: Local<((Option<Vec3>, f32, String, f32, f32, [f32; 6], Option<(u16, bool)>, Option<(f32, f32)>, [f32; 6]), super::camera_glide::Glide<Subject>)>,
    // TS-4: the trainer of the sighting under way, and whether it was out of the picture when it saw the player.
    mut look: Local<(Option<u16>, bool)>,
    shift: Res<WorldShift>,
    scenery: Res<models::Scenery>,
    mut close: ResMut<CameraClose>,
    mut view: ResMut<super::world_shots::ViewOverride>,
    exhibit: Res<super::exhibit::View>,
    (catalog, solid, mut viewed): (Res<models::Catalog>, Option<Res<super::zone_scene::ZoneSolid>>, Local<bool>),
) {
    // (the nine of the rig, and the glide beside them: a tuple of ten has no default)
    let (rig, glide) = &mut *held;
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
    let row = firered_native_prototype::riding::view_on(&s.game.map, made, s.world.map(&s.game.map).under_rock());
    // A made room has one angle of its own, from what stands in it (`room_pitch`): the player's own turn of the pitch stays on top.
    let room = solid.as_deref().filter(|_| made == Some(true)).and_then(|solid| solid.room);
    let pitch = firered_native_prototype::riding::camera_pitch(p.pitch, row) + sky_pitch + room.zip(row).map_or(0., |(room, row)| room - row.pitch);
    let frame_boom = firered_native_prototype::riding::camera_boom(frame_boom, row);
    if shift.is_changed() {
        // Crossing into a connected map re-bases coordinates; carry the camera across.
        glide.shifted(shift.0);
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
                let ground = scenery.ground(p.letsgo_scenery, &s.game.map, at[0], at[1]);
                // Over one who treads water the mark is over his head where it now is (swim::feet).
                let key = field.actors.actors.iter().find(|a| a.object.local_id == part.id).and_then(|a| models::npc_key(&a.object.graphics));
                transform.translation.y += key.map_or(ground, |key| models::ahead_swim_y(&s.world, &scenery, p.letsgo_scenery, &s.game.map, at[0], at[1], key, &catalog, ground));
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
    // (noted ahead of the return below, which the view it notes takes)
    walker_after(None, &mut viewed, exhibit.framed.is_some(), field.active());
    // A close look at a thing (exhibit.rs): the camera frames it while FireRed's script shows its picture, and is the world's own
    // again the frame after (nothing is kept).
    if let Some(look) = exhibit.closeup.or(exhibit.framed) {
        let (eye, target, fov) = glide.step(Subject::Thing, (look.eye, look.target, super::exhibit::FOV), time.delta_secs().min(0.1), cut);
        *camera.0 = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov, near: 0.05, ..default() });
        return;
    }
    // S10: while the S.S. ANNE leaves, the eye stands on the gangway north of the player and looks south over him at the hull.
    if let Some(ship) = super::ss_anne_screen::camera_ship(&scenery, &field, &s.game.map) {
        let (eye, target) = firered_native_prototype::ss_anne_scene::departure_framing((s.displayed.x, s.displayed.z), ship);
        let (eye, target, fov) = glide.step(Subject::Ship, (Vec3::from(eye), Vec3::from(target), super::exhibit::FOV), time.delta_secs().min(0.1), cut);
        *camera.0 = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov, near: 0.05, ..default() });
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
        // Before the camera has drawn a frame (a game that starts in a trainer's sight) there is no picture to be out of: not
        // decided yet. The first frame frames the player, and the look is taken from the next.
        // Someone who walked in the script (BLUE on Nugget Bridge) is framed from his first line on, as a sighting's trainer is.
        // Else the one RED pressed, a person and not a thing: who he talks to is framed as one who walked to him is.
        let pressed = pressed_speaker(field.spoken_to(), s.world.map(&s.game.map).npcs.iter().map(|n| (n.local_id, n.graphics.as_str())));
        let walker = walker_after(talk_walker(field.came().or(pressed), s.game.dialogue.is_some(), field.active()), &mut viewed, false, field.active());
        *look = next_look(*look, focus.map(|f| f.0), rig.0.is_some(), field.active(), walker, |id| {
            field.actors.displayed(id).is_some_and(|(at, _)| !in_picture(&camera.0, head_of(&scenery, p.letsgo_scenery, &s.game.map, at)))
        });
        // The pair: the trainer walking up to RED or talking to him, near him. When the two stand along the camera's line of sight the one nearer hides the other (a trainer who
        // comes straight at him from ahead is behind RED), so the camera is turned about them (Let's Go turns the camera to the pair) and aims between them.
        let pair = look.0.filter(|_| focus.is_some() || field.active()).and_then(|id| field.actors.displayed(id));
        // Let's Go's own camera of the spot he stands on, where the place has one: our figures give way to it, eased over the step.
        // (a box of two eyes slides between them as he walks it: by where he is drawn, not by the cell's step)
        let boxed = made.and_then(|_| firered_native_prototype::riding::camera_in(&s.world.map(&s.game.map).cameras, s.game.position)).map(|c| c.seen(s.displayed.z + 0.5));
        let wanted = boxed.zip(row).map_or([0.; 6], |(c, row)| box_adds(&c, row, pitch - firered_native_prototype::riding::camera_pitch(p.pitch, Some(row)) - sky_pitch));
        // A talk whose speaker's face the resting view shows keeps that view: no turn and no aim between them (BUG-5e1a7c7f). A
        // sighting's trainer is framed as ever.
        let pair = pair.filter(|&(at, _)| {
            let red = head_of(&scenery, p.letsgo_scenery, &s.game.map, [s.displayed.x, s.displayed.z]);
            let [add_pitch, add_boom, add_fov, add_up, add_south, add_angle] = wanted;
            let aim = s.displayed + Vec3::Y * (frame_height + add_up) + Vec3::Z * add_south;
            let eye = eye_of(aim, boom_direction(p.angle + add_angle, pitch + add_pitch), frame_boom + add_boom, |x, z| scenery.ground(p.letsgo_scenery, &s.game.map, x, z));
            let tops = solid.as_deref().filter(|_| made.is_some());
            let lens = (firered_native_prototype::riding::camera_fov(row) + add_fov).to_degrees();
            let view = super::battle_sight::View { eye, look: aim, lens };
            focus.is_some() || !face_seen(|cell| tops.and_then(|solid| solid.tops.get(&cell).copied()), view, [red, head_of(&scenery, p.letsgo_scenery, &s.game.map, at)])
        });
        // The view both are seen in (talk_view), asked of the eye as it will be drawn, the camera box's own additions in.
        let speaks = |at: [f32; 2]| talk_held(focus.is_some(), s.game.dialogue.is_some(), look.0.is_some_and(|id| field.actors.moving(id)), head_of(&scenery, p.letsgo_scenery, &s.game.map, [s.displayed.x, s.displayed.z]), head_of(&scenery, p.letsgo_scenery, &s.game.map, at));
        let (turn, rise, nearer) = pair.filter(|&(at, _)| speaks(at)).map_or((0., 0., 0.), |(at, _)| {
            let red = head_of(&scenery, p.letsgo_scenery, &s.game.map, [s.displayed.x, s.displayed.z]);
            let other = head_of(&scenery, p.letsgo_scenery, &s.game.map, at);
            let tops = solid.as_deref().filter(|_| made.is_some());
            let [add_pitch, add_boom, add_fov, add_up, add_south, add_angle] = wanted;
            let aim = sighting_goal(red + Vec3::new(0., add_up, add_south), other);
            let lens = firered_native_prototype::riding::camera_fov(row) + add_fov;
            let (turn, up, boom) = talk_view(pitch, frame_boom, pair_turn(p.angle + wanted[5], [s.displayed.x, s.displayed.z], at), |turn| {
                clear_boom_up_to(&s.world, &s.game.map, &scenery, p.letsgo_scenery && !scenery.scenes.is_empty(), aim, boom_direction(p.angle + turn + add_angle, pitch + add_pitch), frame_boom + add_boom) - add_boom
            }, |turn, up, boom| {
                let eye = drawn_eye([red, other], p.angle + turn, up, boom, wanted, |x, z| scenery.ground(p.letsgo_scenery, &s.game.map, x, z));
                talk_sees(|cell| tops.and_then(|solid| solid.tops.get(&cell).copied()), eye, aim, lens, [red, other])
            });
            (turn, up - pitch, boom - frame_boom)
        });
        rig.4 += (turn - rig.4) * (1. - (-4. * time.delta_secs().min(0.1)).exp());
        // (walking over a join is no cut: the camera eases from one box to the next)
        let snap = cut || rig.0.is_none() || rig.2 != s.game.map && !(shift.is_changed() && shift.0 != Vec3::ZERO);
        // (a talk's rise and drawing in ease in with the box's figures, and out again when the talk ends)
        let mut framed = wanted;
        framed[0] += rise;
        framed[1] += nearer;
        for (k, wanted) in framed.into_iter().enumerate() {
            (rig.5[k], rig.8[k]) = if snap { (wanted, 0.) } else { soft_to((rig.5[k], rig.8[k]), wanted, dt) };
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
        // A sighting shows the trainer WITH RED; a script's camera object is looked at alone.
        let paired = pair.map(|(at, _)| head_of(&scenery, p.letsgo_scenery, &s.game.map, at)).map(|other| if focus.is_none() { held_by_red(red, other) } else { other });
        // On a made zone a boat a script moves is looked at as its camera object is.
        rig.6 = boat_look(rig.6, field.actors.boat_walking().filter(|_| made.is_some()), s.game.dialogue.is_some(), field.active());
        let boat = rig.6.and_then(|(id, _)| field.actors.displayed(id)).map(|(at, _)| head_of(&scenery, p.letsgo_scenery, &s.game.map, at));
        let goal = scene_aim(scripted.or(boat), trainer.or(paired), red);
        // While it shows a trainer or turns to a boat, the camera turns (eased) and never cuts.
        let eased = look.1 || boat.is_some();
        let reset = cut || (!eased && rig.0.is_none_or(|t| t.distance(goal) > 3.));
        let rate = if eased { 4. } else { 14. };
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
        let lifted = solid.as_deref().filter(|_| made.is_some() && (room.is_none() || boxed.is_some())).map_or(lifted, |solid| if boxed.is_some() {
            box_out_of_solid(&solid.tops, target, angle, lifted, distance, |raised| red_in_frame(target + boom_direction(angle, raised) * distance, target, fov, s.displayed))
        } else {
            out_of_solid(&solid.tops, target, angle, lifted, distance)
        });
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
        let floor = eased_ground(rig.7.filter(|_| !reset), target + direction * boom, dt, |x, z| scenery.ground(p.letsgo_scenery, &s.game.map, x, z));
        rig.7 = Some(floor);
        let eye = eye_of(target, direction, boom, |_, _| floor.0);
        if close.0 {
            close.0 = false;
        }
        // The lift's ride shakes the picture a pixel up and down (Task_ElevatorShake's SetCameraPanning).
        let shake = Vec3::Y * field.lift_shake();
        // Whom the picture is told from: a change of it (a talk begins or ends, a script's camera comes or goes) is moved over to.
        let subject = Subject::Rig { framed: pair.and(look.0), alone: trainer.is_some(), scripted: scripted.is_some(), boat: rig.6.map(|b| b.0) };
        let (eye, look_at, fov) = glide.step(subject, (eye + shake, target + shake, fov), dt, snap);
        *camera.0 = Transform::from_translation(eye).looking_at(look_at, Vec3::Y);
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
            look_at,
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

/// The texture names (`<map>_ground`) of the maps that draw their own ground from a picture (no heights of their own: not a made
/// place) and whose picture the install holds, in map order.
pub(super) fn ground_pictures_held<'a>(maps: impl Iterator<Item = &'a firered_native_prototype::Map>, installed: &dyn Fn(&str) -> bool) -> Vec<String> {
    maps.filter(|m| m.heights.is_empty() && installed(&m.id)).map(|m| format!("{}_ground", m.id)).collect()
}

#[path = "one_sea.rs"]
mod one_sea;

#[cfg(test)]
mod ground_picture_tests {
    use super::*;

    #[test]
    fn a_made_place_s_old_ground_picture_is_not_asked() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let old = world.map("pallet").clone();
        let mut made = world.map("route1").clone();
        made.heights = vec![0.; made.width() * made.height()];
        let held = ground_pictures_held([&old, &made].into_iter(), &|_| true);
        assert_eq!(held, vec![format!("{}_ground", old.id)], "the made place's old picture is asked");
    }
}

#[cfg(test)]
mod crossing_sea_tests {
    use super::*;

    /// BUG-5e1a7c7d: the crossing asked for the water of a zone 'route20' that today's world does not make, and stayed flat.
    #[test]
    fn the_crossing_s_sea_is_water_the_world_holds() {
        let scenes = HashMap::new();
        assert_eq!(crossing_sea("two_island_harbor", true, &scenes), "two_island_harbor");
        assert_eq!(crossing_sea("two_island_harbor", false, &scenes), zone_water_donor("two_island_harbor", &scenes));
    }
}

#[cfg(test)]
mod fill_sea_look_tests {
    use super::*;

    fn world() -> firered_native_prototype::World {
        firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }





}

#[cfg(test)]
mod tests {

    /// neighbour-people: only a map that borders the player's own stands its people. The maps drawn around one take in maps further off, and on the made zones'
    /// sizes the joins laid end to end put far maps over near ones (Route 16's riders and Celadon's people stood in Route 3's frame, sunk into its ground).
    #[test]
    fn only_a_bordering_map_stands_its_people() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let seen = |_: &str, _: &firered_native_prototype::Npc| true;
        let mut further = 0;
        for start in world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()) {
            let drawn = super::in_view(&world, &start.id).0;
            let near: Vec<String> = super::neighbourhood(&world, &start.id, 1).into_iter().map(|(id, _)| id).collect();
            further += drawn.iter().filter(|(id, _)| !near.contains(id) && !world.map(id).npcs.is_empty()).count();
            for p in crate::world_fill::people_in_view(&world, &start.id, &drawn, &seen) {
                assert!(near.contains(&p.map), "{}: {} {} is drawn around it", start.id, p.map, p.local_id);
            }
            let frame = super::neighbourhood(&world, &start.id, usize::MAX);
            let shows = super::people_shown_by(&world, &start.id, &near[1..]);
            for p in super::people_ahead(&world, &shows, &frame, &seen, &|_| true) {
                assert!(!near.contains(&p.map), "{}: {} stands already", start.id, p.map);
                assert!(near[1..].iter().any(|via| super::neighbourhood(&world, via, 1).iter().any(|(id, _)| *id == p.map)), "{}: {} is made ahead", start.id, p.map);
            }
        }
        assert!(further > 0, "the case: a drawn map with people that does not border the player's");
    }


    /// BUG-24511ded, D-2151: whoever a crossing would newly show is made on the walk to the border, no more than the count a frame.
    #[test]
    fn who_a_crossing_newly_shows_is_made_on_the_walk_to_the_border() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let seen = |_: &str, _: &firered_native_prototype::Npc| true;
        let table = firered_native_prototype::people_models::table();
        let mut crossings = 0;
        for start in world.maps.iter().filter(|m| !m.indoor) {
            let standing: Vec<String> = super::neighbourhood(&world, &start.id, 1).into_iter().map(|(id, _)| id).collect();
            let frame = super::neighbourhood(&world, &start.id, usize::MAX);
            let (w, h) = (start.width() as i32, start.height() as i32);
            for border in start.connections.iter().filter(|c| !world.map(&c.map).indoor) {
                let drawn = super::in_view(&world, &border.map).0;
                let new: Vec<_> = crate::world_fill::people_in_view(&world, &border.map, &drawn, &seen).into_iter()
                    .filter(|p| !standing.contains(&p.map) && table.is_person(&p.graphics)).map(|p| (super::map_tag(&p.map), p.local_id)).collect();
                if new.is_empty() {
                    continue;
                }
                crossings += 1;
                let mut held = Vec::new();
                // the last cells to that border, one frame each (a walked tile is sixteen)
                for gap in (0..=8).rev() {
                    let at = match border.direction.as_str() {
                        "up" => (w / 2, gap),
                        "down" => (w / 2, h - 1 - gap),
                        "left" => (gap, h / 2),
                        _ => (w - 1 - gap, h / 2),
                    };
                    let shows = super::people_shown_by(&world, &start.id, &super::borders_near(&world, &start.id, at, 8));
                    let want = super::people_ahead(&world, &shows, &frame, &seen, &|_| true);
                    let spots: Vec<_> = want.iter().map(|p| (p.key, p.at)).collect();
                    let moves = super::tree_plan(&held, &spots, bevy::math::Vec3::new(at.0 as f32, 0., at.1 as f32), super::PEOPLE_AHEAD_PER_FRAME);
                    assert!(moves.make.len() <= super::PEOPLE_AHEAD_PER_FRAME);
                    let mut next: Vec<_> = moves.keep.iter().map(|(n, _)| held[*n]).collect();
                    next.extend(moves.make.iter().map(|i| spots[*i].0));
                    held = next;
                }
                for p in &new {
                    assert!(held.contains(p), "{} -> {}: {p:?} is not standing at the border", start.id, border.map);
                }
            }
        }
        assert!(crossings >= 32, "{crossings}");
    }

    /// berry-pond-flat-2: a pond's sheet is made as the made maps' water is: the sea's picture scale (`sea_uv`), and the made water of a map with one; the ten maps with a
    /// pond and no made water of their own wear a donor's.
    /// N1: a sheet wall is taken once over the room's side: a north wall of 20 cells runs its picture from 0 to 1, a tile repeats by its cells.
    /// ssanne-stair-block: every face of the step block shows the strip it is given, whole.
    #[test]
    fn a_step_block_wears_one_strip_of_its_picture() {
        let mut q = super::Quads { rows: 1., ..Default::default() };
        q.block(firered_native_prototype::floor_geom::Rect { lo: [3.5, 1.5], hi: [5.5, 2.5] }, 0.18, 2.);
        q.wear([[0.0, 0.01], [0.7, 0.11]]);
        for face in q.uv.chunks(4) {
            assert!(face.iter().any(|u| *u == [0.0, 0.01]) && face.iter().all(|u| (0.0..=0.7001).contains(&u[0]) && (0.0099..=0.1101).contains(&u[1])), "{face:?}");
        }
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




    /// hotel-wall-top (BUG-5d0f9475): the lid of a full-height wall carries nothing of the wall's picture (its pale stripe lay on the lid as thin orange lines): one
    /// texel, one plain colour. A low block's top keeps its picture.
    #[test]
    fn a_full_walls_lid_is_one_plain_colour() {
        let rect = firered_native_prototype::floor_geom::Rect { lo: [2., 0.], hi: [2.2, 5.] };
        for (h, plain) in [(firered_native_prototype::furniture_plan::WALL_HIGH, true), (0.6, false)] {
            let mut q = super::Quads { rows: 2.485, ..Default::default() };
            q.block(rect, h, 1.235);
            let top: Vec<[f32; 2]> = q.pos.iter().zip(&q.nrm).zip(&q.uv).filter(|((_, n), _)| n[1] > 0.5).map(|(_, uv)| *uv).collect();
            assert_eq!(top.len(), 4);
            assert_eq!(top.iter().all(|uv| *uv == top[0]), plain, "{h}: {top:?}");
        }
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

    /// TS-4: a trainer ahead of the camera is in the picture; one behind it, or far to a side, is not.
    #[test]
    fn a_point_behind_or_beside_the_camera_is_out_of_the_picture() {
        let camera = Transform::from_translation(Vec3::new(0., 2., 5.)).looking_at(Vec3::new(0., 1., 0.), Vec3::Y);
        assert!(in_picture(&camera, Vec3::new(0., 1., 0.)), "straight ahead");
        assert!(in_picture(&camera, Vec3::new(2., 1., 0.)), "a little to the side");
        assert!(!in_picture(&camera, Vec3::new(0., 1., 9.)), "behind the camera");
        assert!(!in_picture(&camera, Vec3::new(30., 1., 0.)), "far to the side");
    }


    /// BUG-7ea60fd9: a floor keeps to its map's own cells.
    #[test]
    fn a_floor_keeps_to_its_maps_own_cells() {
        assert_eq!(floor_rect(15, 18), [-0.5, 14.5, -0.5, 17.5]);
    }




    /// RC-11b: one scale on all three axes, never more than a quarter up or down.
    #[test]
    fn a_piece_takes_one_scale_of_at_most_a_quarter() {
        assert_eq!(fit_scale(1.2, 2., 1., 1.), 1.2);
        assert_eq!(fit_scale(0.8, 1., 1., 1.), 0.8);
        assert_eq!(fit_scale(2., 2., 1., 1.), 1.25, "never blown up beyond a quarter");
        assert_eq!(fit_scale(0.5, 1., 1., 1.), 0.75, "scaled down by a quarter at most; the rest is listed");
    }

    /// The camera as `animate` leaves it for a player at `head`: the eased view, its boom kept clear along the lifted way, the eye (over a flat ground at 0).
    fn arrival_eye(world: &firered_native_prototype::World, map: &str, scenery: &models::Scenery, head: Vec3, angle: f32) -> (f32, f32, Vec3) {
        let longest = firered_native_prototype::riding::CAMERA_BOOM;
        let (lifted, boom) = eased_view(world, map, scenery, true, head, angle, 0.42, longest);
        let direction = boom_direction(angle, lifted);
        let boom = boom.min(clear_boom_up_to(world, map, scenery, true, head, direction, longest).max(MIN_BOOM));
        (lifted, boom, eye_of(head, direction, boom, |_, _| 0.))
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

    /// Whether the segment from `eye` to `p` passes through one of `standing` (a footprint on the floor and how high it stands) under its top.
    fn hidden_by(standing: &[(firered_native_prototype::floor_geom::Rect, f32)], eye: Vec3, p: Vec3) -> bool {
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
    type Cut = fn(&[firered_native_prototype::floor_geom::Rect], Vec3, Vec3) -> Vec<bool>;
    /// The cut before BUG-2eaf883f: what the line from the eye to his head crosses, and nothing else.
    fn line_only(walls: &[firered_native_prototype::floor_geom::Rect], eye: Vec3, head: Vec3) -> Vec<bool> {
        walls.iter().map(|r| segment_crosses(r, [eye.x, eye.z], [head.x, head.z])).collect()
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

    /// After a view the script framed for itself (the Center's machine), nobody who only moved in it is framed anew: the camera
    /// is the one held when it began. The next script frames as ever.
    #[test]
    fn no_new_look_begins_after_a_framed_view_in_the_same_script() {
        let mut viewed = false;
        assert_eq!(walker_after(None, &mut viewed, false, true), None, "her words before it: nobody walked");
        assert_eq!(walker_after(Some(1), &mut viewed, true, true), None, "the framed view");
        assert_eq!(walker_after(Some(1), &mut viewed, false, true), None, "she speaks on: the held camera stays");
        assert_eq!(walker_after(None, &mut viewed, false, false), None);
        assert_eq!(walker_after(Some(3), &mut viewed, false, true), Some(3), "another script");
    }

    #[test]
    fn a_boat_a_script_moves_is_looked_at_until_the_line_after_it_closes() {
        let mut held = boat_look(None, None, false, true);
        assert_eq!(held, None, "no boat moves");
        held = boat_look(held, Some(4), false, true);
        assert_eq!(held, Some((4, false)), "it sails in");
        held = boat_look(held, None, false, true);
        assert_eq!(held, Some((4, false)), "arrived, the line not yet up");
        held = boat_look(held, None, true, true);
        assert_eq!(held, Some((4, true)), "the line about the boat");
        held = boat_look(held, None, false, true);
        assert_eq!(held, None, "the line closed: RED again");
        assert_eq!(boat_look(Some((4, false)), None, false, false), None, "the script is over");
        assert_eq!(boat_look(None, Some(4), false, false), None, "a boat that moves by no script");
    }

    #[test]
    fn who_walked_up_in_a_script_is_framed_once_he_speaks() {
        assert_eq!(talk_walker(Some(3), true, true), Some(3), "he walked up and speaks");
        assert_eq!(talk_walker(None, true, true), None, "a talk by RED's own press");
        assert_eq!(talk_walker(Some(3), false, true), None, "no line yet");
        assert_eq!(talk_walker(Some(3), true, false), None, "the script is over");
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

}

#[cfg(test)]
mod seam_tint_tests {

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
    }
}

#[cfg(test)]
mod keep_scenes_tests {
    use super::*;
    use bevy::scene::ScenePlugin;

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

}

#[cfg(test)]
mod piece_budget_tests {
    use super::*;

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

}

#[cfg(test)]
mod deferred_scene_tests {
    use super::*;

    fn scene_of(nodes: usize) -> Scene {
        let mut w = bevy::prelude::World::new();
        for _ in 0..nodes {
            w.spawn_empty();
        }
        Scene::new(w)
    }

}

#[cfg(test)]
mod ahead_reach_tests {
    use super::*;

}

#[cfg(test)]
mod view_set_golden_tests {
    use super::in_view;
    use std::collections::BTreeMap;

}

#[cfg(test)]
mod hole_rim_tests {
    use super::*;
}
#[cfg(test)]
mod hole_soil_tests {
    use super::*;

}

#[cfg(test)]
mod pond_bank_tests {
    use super::pond_bank_quads;

}

#[cfg(test)]
mod pond_sunk_tests {
    use super::*;

}

#[cfg(test)]
mod pond_foam_tests {
    use super::*;

}

#[cfg(test)]
mod fill_true_size {
    use super::*;

}
#[cfg(test)]
mod open_edge_tests {
    use super::*;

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
        let spot = PlaceCamera { area: [0., 0., 4., 4.], eye: [0., 7., 7.], look: [1., 0.], fov: 35., north: None };
        let [pitch, boom, fov, up, south, turn] = box_adds(&spot, row, 0.1);
        // (the eye is the file's from his feet: 6 up and 7 south of the point looked at, which is 1 above them)
        assert!((row.pitch + 0.1 + pitch - (6f32 / 7.).atan()).abs() < 1e-5, "the box's angle, whatever the room had added");
        assert!((row.boom + boom - 85f32.sqrt()).abs() < 1e-5);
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

    /// BUG-5e1a7c47, CINNABAR GYM: the box camera of BLAINE's stage looks at a point south of RED, and a ceiling light over the wall behind
    /// him counted as something the eye stood inside: from (21,10) on the camera hung steeply and RED slid off the picture. On every cell
    /// of the stage he is whole in it.
    #[test]
    fn a_box_camera_keeps_red_in_the_picture_on_every_cell_of_blaine_s_stage() {
        use firered_native_prototype::riding::PlaceCamera;
        let stage = PlaceCamera { area: [8., 5.8, 24., 17.8], eye: [0., 1.57, 4.49], look: [1.33, 1.58], fov: 35., north: None };
        let view = stage.view();
        // the light over (16..26, 13), 4.59 high, with only the floor under it
        let tops: std::collections::HashMap<Cell, f32> = (8..27).map(|x| (Cell(x, 13), 4.59)).collect();
        let mut lost = Vec::new();
        for z in 8..18 {
            for x in 9..24 {
                let feet = Vec3::new(x as f32, 0.37, z as f32);
                let target = feet + Vec3::new(0., stage.look[0], stage.look[1]);
                let keeps = |raised: f32| red_in_frame(target + boom_direction(0., raised) * view.boom, target, view.fov, feet);
                let lifted = box_out_of_solid(&tops, target, 0., view.pitch, view.boom, keeps);
                // (and as large as Let's Go's own frames of this stage show him: 0.46 and 0.41 of the picture's height)
                let camera = Transform::from_translation(target + boom_direction(0., lifted) * view.boom).looking_at(target, Vec3::Y).compute_affine().inverse();
                let up = |point: Vec3| {
                    let local = camera.transform_point3(point);
                    local.y / -local.z / (view.fov / 2.).tan() / 2.
                };
                let share = up(feet + Vec3::Y * firered_native_prototype::riding::RED_LINES[2]) - up(feet);
                if !keeps(lifted) || !(0.40..=0.55).contains(&share) {
                    lost.push((x, z));
                }
            }
        }
        assert!(lost.is_empty(), "RED is out of the picture, or not about half of it high, from {lost:?}");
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
        // the maker shuts cells by the same views (dress.json `views`, hidden_feet.py)
        let views = &dress["views"];
        let row = |v: &serde_json::Value| (v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32);
        let kinds = [("room", "no such place"), ("house", "x_house1"), ("center", "x_center"), ("lab", "lab"), ("gym", "x_gym")].map(|(key, place)| (place.to_string(), row(&views[key])));
        let places = views["places"].as_object().unwrap().iter().map(|(key, v)| (if key.ends_with('_') { format!("{key}1f") } else { key.clone() }, row(v)));
        for (place, (pitch, boom)) in kinds.into_iter().chain(places) {
            let view = firered_native_prototype::riding::view_of(&place, Some(true)).unwrap();
            assert!((view.pitch.to_degrees() - pitch).abs() < 1e-3 && (view.boom - boom).abs() < 1e-4, "{place}");
        }
        assert!((views["target"].as_f64().unwrap() as f32 - firered_native_prototype::riding::CAMERA_TARGET).abs() < 1e-4);
        assert_eq!(views["room_pitch_most"], dress["room_pitch_most"]);
        let lines: Vec<f32> = views["lines"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
        assert_eq!(lines, firered_native_prototype::riding::RED_LINES, "the heights RED is looked for at");
    }
}

/// The sun casts its shadows unless a picture tool asks for the same view without them (`FR3D_NO_SUN_SHADOW` set): the one
/// measurement that says whether a mark on a thing is the shadow map's.
fn sun_casts(off: Option<std::ffi::OsString>) -> bool {
    off.is_none()
}

#[cfg(test)]
mod gate_dark_tests {
    use super::*;

    /// BUG-5e1a7c74 (a gate house black 3.6 s at its first door): Bevy builds every mesh pipeline anew for a camera that lost its
    /// fog, so indoors the camera keeps one, and it shows nothing.
    #[test]
    fn indoors_the_camera_keeps_a_fog_that_shows_nothing() {
        let out = camera_fog(true, Some(Color::WHITE)).expect("the haze");
        assert!(matches!(out.falloff, FogFalloff::Linear { start, end } if start == 28. && end == 120.));
        let room = camera_fog(true, None).expect("a fog indoors too");
        assert!(matches!(room.falloff, FogFalloff::Linear { start, end } if start > 1e6 && end > start), "nothing is that far");
        assert!(camera_fog(false, None).is_none() && camera_fog(false, Some(Color::WHITE)).is_none(), "effects off: none anywhere");
    }
}
#[cfg(test)]
mod sun_tests {
    #[test]
    fn the_suns_shadows_are_off_only_when_a_tool_asks() {
        assert!(super::sun_casts(None));
        assert!(!super::sun_casts(Some("1".into())));
    }
}

/// BUG-24511ded: every crossing built the water sheets of every map in view anew, those that stayed in view too.
#[cfg(test)]
mod water_kept_tests {
    use super::*;

    #[test]
    fn the_water_of_a_map_still_in_view_is_not_built_again() {
        let (mut kept, mut meshes) = (KeptWater::default(), Assets::<Mesh>::default());
        let cells = [(1, 2), (2, 2)];
        let make = || Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        let first = kept_water(&mut kept, &mut meshes, (0, 1.0_f32.to_bits(), &cells), make);
        let again = kept_water(&mut kept, &mut meshes, (0, 1.0_f32.to_bits(), &cells), || panic!("built again"));
        assert_eq!((first.id(), meshes.len()), (again.id(), 1));
        let bed = kept_water(&mut kept, &mut meshes, (1, 1.0_f32.to_bits(), &cells), make);
        let higher = kept_water(&mut kept, &mut meshes, (0, 2.0_f32.to_bits(), &cells), make);
        assert!(bed != first && higher != first && meshes.len() == 3, "another part and another level are meshes of their own");
    }
}
