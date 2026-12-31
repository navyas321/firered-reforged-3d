//! The one true "the scenery is loaded" signal (0.18.1, `scenery-loaded-signal-never-settles`).
//!
//! It is true exactly when the scenery of the place the player stands on is DRAWN, and false before, for every kind of place:
//!
//! * an outdoor map or a cave with Let's Go scenery: every scene file of every drawn map has loaded with what it needs, its
//!   scene entity exists in the world, is fitted (`scenery_fit`) and is shown;
//! * a place with none (a room, a cave or a route the import has no scenery for): the pieces `rebuild` made for it exist and
//!   the scenes of those pieces (kit trees, a room's own scene) are instanced.
//!
//! Before this the tour waited for "a scene of this map exists and is fitted" for every map that is not indoor, which a cave or
//! a route with no Let's Go scenery never has (75 caves and 39 routes and towns of the shipped data), and for a room it waited
//! on a clock alone (`held_enough`), so neither ever reported a real state: the 60 s cap failed them and the pictures came out as
//! sky. A scene file that FAILED to load is never counted as loaded, and is named (`failed`), so a missing file is a fault with a
//! name, not a wait for a time to pass.
use super::*;
use bevy::asset::LoadState;
use bevy::scene::SceneInstance;
use std::collections::{HashMap, HashSet};

const IN_THE_DARK: &str = "the fade";
const NOT_TAKEN_UP: &str = "the way through is not taken up by the fade yet";
const STILL_ENTERING: &str = "the field is still taking the map in";

/// Whether nothing of the room itself is waited for in these lines of `waiting`.
fn bare(waiting: &[String]) -> bool {
    waiting.iter().all(|w| [IN_THE_DARK, NOT_TAKEN_UP, STILL_ENTERING].contains(&w.as_str()))
}

#[derive(Resource, Default)]
pub(super) struct SceneryLoaded {
    /// The map the verdict is for.
    pub map: String,
    /// The scenery of `map` is drawn.
    pub loaded: bool,
    /// The render side's extract count when `loaded` last became true for `map` (`gpu_uploads`): what was loaded is on the GPU once
    /// the render side reports two extracts later with its upload budget not used up.
    pub loaded_at: u64,
    /// Everything loaded for `map` is on the GPU and every mip chain is built: the textures of what was loaded go to the GPU a few MiB a
    /// frame (`RENDER_ASSET_BYTES_PER_FRAME`) after the files have landed, and a picture taken before shows the sky.
    pub uploaded: bool,
    /// The room is drawn whatever stands over it: nothing waits but the darkness itself and the field's entry (`bare`), and what was
    /// loaded by then is on the GPU. The darkness holds for it (`fade::update`); `loaded` cannot serve, it waits for the darkness.
    pub bare: bool,
    pub bare_at: u64,
    pub room_up: bool,
    /// What the scenery still waits for, named (empty when `loaded`).
    pub waiting: Vec<String>,
    /// What can never load: a scene file that failed, named.
    pub failed: Vec<String>,
    /// One line per scenery.json entry of the map in view, with its state (`entry_line`): worked out only while pictures are being shot, so a picture that
    /// shows less than it should names which state lied.
    pub entries: Vec<String>,
    /// The made zones' models and pieces of the place that are in the world.
    pub made_zone: usize,
    /// tour-log: what the mesh nodes shown in the pictured maps lack (worked out only while pictures are being shot; `tour_counts`).
    pub tour: TourCounts,
    /// The scenes whose mesh nodes lost a material, already named in the log: (map, scene, nodes), so each state is said once.
    pub reported: HashSet<(String, usize, usize)>,
}

impl SceneryLoaded {
    /// The scenery of `map` is drawn now.
    pub fn is(&self, map: &str) -> bool {
        self.loaded && self.map == map
    }
    /// What `map`'s own room still waits for, the first three lines of `waiting` (the darkness's log line names them).
    pub(super) fn own_lines(&self, map: &str) -> Vec<&str> {
        let not_the_room = [IN_THE_DARK, NOT_TAKEN_UP, STILL_ENTERING];
        if self.map != map {
            return Vec::new();
        }
        self.waiting.iter().map(String::as_str).filter(|w| !not_the_room.contains(w)).take(3).collect()
    }
    /// The darkness may lift on `map`: its room is drawn, or a file of it failed to load and never will be.
    pub fn room_up(&self, map: &str) -> bool {
        self.map == map && (self.room_up || !self.failed.is_empty())
    }
    /// ...and all of it is on the GPU (the game's own state, no count of frames).
    pub fn settled(&self, map: &str) -> bool {
        self.is(map) && self.uploaded
    }
}

/// An asset the asset server has asked for, still on its way: not in the store and its load state is Loading (a handle never asked for,
/// one that failed and one made by hand are not waited for: they would never arrive, and a fault is named by `failed`).
pub(super) fn in_flight<A: Asset>(assets: &Assets<A>, server: &AssetServer, handle: &Handle<A>) -> bool {
    assets.get(handle).is_none() && server.load_state(handle).is_loading()
}

/// The pictures a standard material draws with.
pub(super) fn standard_pictures(m: &StandardMaterial) -> impl Iterator<Item = &Handle<Image>> {
    [&m.base_color_texture, &m.normal_map_texture, &m.metallic_roughness_texture, &m.emissive_texture, &m.occlusion_texture].into_iter().flatten()
}

/// What a drawn glTF mesh still waits for before it is drawn the way the game draws it: a mesh that carries Let's Go material extras and has not been
/// given its field material (`letsgo_material::swap` leaves it so while the file's textures are held for it and not all taken, and until the swap
/// has run once). It draws with the plain glTF material meanwhile: the sea as a flat sheet or not at all, a hedge without its leaves. The count and
/// the first names (the material's own name), empty when every such mesh has been swapped.
fn swap_waiting<'a>(names: impl Iterator<Item = Option<&'a str>>) -> Option<String> {
    let names: Vec<&str> = names.map(|n| n.unwrap_or("a material")).collect();
    if names.is_empty() {
        return None;
    }
    let first: Vec<&str> = names.iter().take(3).copied().collect();
    Some(format!("{} meshes still to be given their Let's Go material ({})", names.len(), first.join(", ")))
}

/// One scenery.json entry of a map and what state it stands in, for the log of a shot: the file, whether it loaded with what it needs, whether its scene
/// entity was made, whether it is shown, and how many of its meshes have not been given their Let's Go material (the sea's FieldMaterial, a hedge's leaves).
/// Whether a scene root's scene is in the world. Its `SceneInstance` comes with the root, before the file has arrived.
pub(super) fn made(instance: Option<&SceneInstance>, spawner: &bevy::scene::SceneSpawner) -> bool {
    instance.is_some_and(|i| spawner.instance_is_ready(**i))
}

pub(super) fn entry_line(map: &str, i: usize, file: &str, loaded: bool, made: Option<bool>, unswapped: Option<usize>) -> String {
    let yn = |b: bool| if b { "yes" } else { "no" };
    format!(
        "scenery {map}[{i}] {file}: loaded {}, entity made {}, visible {}, material swapped {}",
        yn(loaded),
        yn(made.is_some()),
        made.map_or("-", yn),
        unswapped.map_or("-".to_string(), |n| if n == 0 { "yes".to_string() } else { format!("no ({n} meshes still plain)") })
    )
}

/// The mesh nodes under the scene `(map, index)`: (shown, not shown), by inherited visibility.
fn scene_mesh_nodes(meshes: &Query<(Entity, &Mesh3d, &InheritedVisibility)>, parents: &Query<&ChildOf>, owners: &Query<&presentation::LetsGoScene>, key: (&str, usize)) -> (usize, usize) {
    let (mut shown, mut hidden) = (0, 0);
    for (entity, _, visible) in meshes.iter() {
        let mut at = entity;
        let owner = loop {
            if let Ok(o) = owners.get(at) {
                break Some((o.0.as_str(), o.1));
            }
            match parents.get(at) {
                Ok(p) => at = p.parent(),
                Err(_) => break None,
            }
        };
        if owner == Some(key) {
            if visible.get() {
                shown += 1;
            } else {
                hidden += 1;
            }
        }
    }
    (shown, hidden)
}

/// Whether a picture a material binds is missing: `Some(false)` still on its way, `Some(true)` failed to load, `None` there (or never asked for).
fn picture_missing(images: &Assets<Image>, server: &AssetServer, handle: &Handle<Image>) -> Option<bool> {
    if images.get(handle).is_some() {
        return None;
    }
    match server.load_state(handle) {
        LoadState::Loading => Some(false),
        LoadState::Failed(_) => Some(true),
        _ => None,
    }
}

/// vp-scene-not-drawn: the mesh nodes of the scene `(map, index)` whose field material binds a picture that is (still on its way, failed): such a node is not drawn.
fn scene_pictures(
    meshes: &Query<(Entity, &Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<letsgo_material::FieldMaterial>>)>,
    parents: &Query<&ChildOf>,
    owners: &Query<&presentation::LetsGoScene>,
    field_materials: Option<&Assets<letsgo_material::FieldMaterial>>,
    images: &Assets<Image>,
    server: &AssetServer,
    key: (&str, usize),
) -> (usize, usize) {
    let (mut loading, mut lost) = (0, 0);
    for (entity, _, _, lg) in meshes.iter() {
        let Some(material) = lg.and_then(|m| field_materials.and_then(|a| a.get(&m.0))) else { continue };
        let mut at = entity;
        let owner = loop {
            if let Ok(o) = owners.get(at) {
                break Some((o.0.as_str(), o.1));
            }
            match parents.get(at) {
                Ok(p) => at = p.parent(),
                Err(_) => break None,
            }
        };
        if owner != Some(key) {
            continue;
        }
        let states: Vec<Option<bool>> = material.extension.pictures().map(|h| picture_missing(images, server, h)).collect();
        if states.contains(&Some(true)) {
            lost += 1;
        } else if states.contains(&Some(false)) {
            loading += 1;
        }
    }
    (loading, lost)
}

/// The shot log's third line of a scenery entry: its field-material nodes bound to a picture still on its way, and to one that failed.
pub(super) fn pictures_line(map: &str, i: usize, file: &str, loading: usize, failed: usize) -> String {
    format!("scenery {map}[{i}] {file}: materials with a picture still loading {loading}, failed {failed}")
}

/// The shot log's second line of a scenery entry: its mesh nodes, shown and not shown.
pub(super) fn mesh_nodes_line(map: &str, i: usize, file: &str, shown: usize, hidden: usize, not_on_gpu: usize) -> String {
    format!("scenery {map}[{i}] {file}: mesh nodes {shown} shown, {hidden} not shown, {not_on_gpu} not on the GPU")
}


/// A material that is not in its store and is not on its way either: it was there and is gone, or was never made. The node never draws, and nothing
/// waits for it (`in_flight` is false). (A mesh's bytes being gone from the main world is NOT this: cpu_copies lets them go on purpose, 6439 of 6501
/// nodes of a whole picture; what a mesh lacks is a slice on the GPU, `off_gpu`.)
pub(super) fn lost<A: Asset>(assets: &Assets<A>, server: &AssetServer, handle: &Handle<A>) -> bool {
    assets.get(handle).is_none() && !server.load_state(handle).is_loading()
}

/// A scenery mesh that is not on the GPU: the render world's allocator holds no slice for it (`cpu_copies::GpuMissing`, written by a render-world
/// system), or it is still for the main world only (waiting in `models::give_meshes`' hand-over): either way a node of it draws nothing yet.
pub(super) fn off_gpu(id: AssetId<Mesh>, missing: &HashSet<AssetId<Mesh>>, meshes: &Assets<Mesh>) -> bool {
    missing.contains(&id) || meshes.get(id).is_some_and(|m| !m.asset_usage.contains(bevy::asset::RenderAssetUsages::RENDER_WORLD))
}

/// What a scene lost: its mesh nodes whose material is not in its store, and those whose mesh is not on the GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Lost {
    pub materials: usize,
    pub off_gpu: usize,
}

/// The lost nodes (`(entity, material lost, mesh not on the GPU)`, from the one pass over the mesh nodes `track` already makes) by the scene that owns
/// each: only the scenes in `drawn` (a person's model or a neighbour outside the set is not counted). The owner is looked for only for a lost node.
pub(super) fn lost_by_scene(
    nodes: &[(Entity, bool, bool)],
    parents: &Query<&ChildOf>,
    owners: &Query<&presentation::LetsGoScene>,
    drawn: &HashSet<(String, usize)>,
) -> HashMap<(String, usize), Lost> {
    let mut out: HashMap<(String, usize), Lost> = HashMap::new();
    for &(entity, material, gpu) in nodes {
        let mut at = entity;
        let owner = loop {
            if let Ok(o) = owners.get(at) {
                break Some((o.0.clone(), o.1));
            }
            match parents.get(at) {
                Ok(p) => at = p.parent(),
                Err(_) => break None,
            }
        };
        let Some(key) = owner.filter(|k| drawn.contains(k)) else { continue };
        let e = out.entry(key).or_default();
        e.materials += usize::from(material);
        e.off_gpu += usize::from(gpu);
    }
    out
}

/// The log line for a scene whose nodes lost a material (said once per state).
pub(super) fn lost_line(map: &str, i: usize, file: &str, l: &Lost) -> String {
    format!("[scenery] ERROR {map} scene {i} ({file}): {} mesh node(s) whose material is not in its store (never drawn)", l.materials)
}

/// The glTF meshes that carry Let's Go extras and have not been given their field material (no marker yet), with their material.
pub(super) type UnswappedMeshes<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static bevy::gltf::GltfMaterialName>, &'static MeshMaterial3d<StandardMaterial>),
    (With<bevy::gltf::GltfMaterialExtras>, Without<letsgo_material::LgSeen>, Without<letsgo_material::LgUnswappable>),
>;

/// The unswapped meshes under the scene roots of the given drawn scenes, grouped by scene: the names of those still to be swapped (hidden ones
/// included: a scene held hidden for its textures is exactly what a shot waits for) and the names of those whose glTF material failed to load
/// (`dead`: it can never be swapped). A mesh under any other scene (a person's model, a neighbour outside the drawn set) is not counted.
#[allow(clippy::type_complexity)]
fn owned_unswapped(
    meshes: &UnswappedMeshes,
    parents: &Query<&ChildOf>,
    owners: &Query<&presentation::LetsGoScene>,
    drawn: &HashSet<(String, usize)>,
    material_failed: impl Fn(&Handle<StandardMaterial>) -> bool,
) -> HashMap<(String, usize), (Vec<Option<String>>, Vec<String>)> {
    let mut out: HashMap<(String, usize), (Vec<Option<String>>, Vec<String>)> = HashMap::new();
    for (entity, name, material) in meshes.iter() {
        let mut at = entity;
        let owner = loop {
            if let Ok(o) = owners.get(at) {
                break Some((o.0.clone(), o.1));
            }
            match parents.get(at) {
                Ok(p) => at = p.parent(),
                Err(_) => break None,
            }
        };
        let Some(key) = owner.filter(|k| drawn.contains(k)) else { continue };
        let name = name.map(|n| n.0.clone());
        let e = out.entry(key).or_default();
        if material_failed(&material.0) {
            e.1.push(name.unwrap_or_else(|| "a material".to_string()));
        } else {
            e.0.push(name);
        }
    }
    out
}

/// tour-log: the state of one picture a material binds (`pic_state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pic {
    Present,
    /// Not in the store and not on its way: never asked for, or let go (a dropped handle).
    Missing,
    Loading,
    Failed,
}

/// The state of a picture handle in the store: present, still loading, failed, or missing (in no state the other log lines read).
pub(super) fn pic_state(images: &Assets<Image>, server: &AssetServer, handle: &Handle<Image>) -> Pic {
    if images.get(handle).is_some() {
        return Pic::Present;
    }
    match server.load_state(handle) {
        LoadState::Loading => Pic::Loading,
        LoadState::Failed(_) => Pic::Failed,
        _ => Pic::Missing,
    }
}

/// What one shown mesh node lacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NodeFacts {
    pub mesh_missing: bool,
    /// Its mesh has no slice in the render world's allocator (or is still for the main world only): it draws nothing.
    pub not_on_gpu: bool,
    pub material_missing: bool,
    /// The base colour picture of its material: None when the material binds none (or is missing).
    pub pic: Option<Pic>,
    /// Its own flag is not Hidden but an ancestor hides it (inherited visibility false).
    pub hidden_by_parent: bool,
    /// Inherited visibility true but the view does not see it (view visibility false: culled by the frustum or a stale bounding box).
    pub not_in_view: bool,
    /// Its render layers share no layer with the camera's.
    pub other_layers: bool,
}

/// The numbers of the tour-log line, over the mesh nodes shown (own flag not Hidden) in the pictured maps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TourCounts {
    pub nodes: usize,
    pub meshes_missing: usize,
    pub not_on_gpu: usize,
    pub materials_missing: usize,
    pub pictures_missing: usize,
    pub pictures_loading: usize,
    pub pictures_failed: usize,
    pub hidden_by_parent: usize,
    pub not_in_view: usize,
    pub other_layers: usize,
    /// The camera's render layers, written out.
    pub camera_layers: String,
}

pub(super) fn tally(facts: &[NodeFacts], camera_layers: String) -> TourCounts {
    let mut c = TourCounts { nodes: facts.len(), camera_layers, ..Default::default() };
    for f in facts {
        c.meshes_missing += usize::from(f.mesh_missing);
        c.not_on_gpu += usize::from(f.not_on_gpu);
        c.materials_missing += usize::from(f.material_missing);
        match f.pic {
            Some(Pic::Missing) => c.pictures_missing += 1,
            Some(Pic::Loading) => c.pictures_loading += 1,
            Some(Pic::Failed) => c.pictures_failed += 1,
            _ => {}
        }
        c.hidden_by_parent += usize::from(f.hidden_by_parent);
        c.not_in_view += usize::from(f.not_in_view);
        c.other_layers += usize::from(f.other_layers);
    }
    c
}

/// The line a picture's log carries (the GPU copy of a picture lives in the render world and cannot be asked from here: `not in view` and the
/// upload wait stand for it).
pub(super) fn tour_line(camera: &str, c: &TourCounts) -> String {
    format!(
        "tour-log: {camera} meshes missing {}, meshes not on the GPU {}, materials missing {}, pictures missing {} loading {} failed {}, hidden by parent {}, not in view {} (nodes {}, camera layers {}, nodes on other layers {})",
        c.meshes_missing, c.not_on_gpu, c.materials_missing, c.pictures_missing, c.pictures_loading, c.pictures_failed, c.hidden_by_parent, c.not_in_view, c.nodes, c.camera_layers, c.other_layers
    )
}

type TourNodes<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Mesh3d,
        &'static Visibility,
        &'static InheritedVisibility,
        &'static ViewVisibility,
        Option<&'static bevy::camera::visibility::RenderLayers>,
        Option<&'static MeshMaterial3d<StandardMaterial>>,
        Option<&'static MeshMaterial3d<letsgo_material::FieldMaterial>>,
    ),
>;

/// The facts of every mesh node under a scene of one of the `drawn` maps whose own flag is not Hidden.
#[allow(clippy::too_many_arguments)]
pub(super) fn node_facts(
    nodes: &TourNodes,
    parents: &Query<&ChildOf>,
    owners: &Query<&presentation::LetsGoScene>,
    zones: &Query<&super::zone_scene::ZonePiece>,
    drawn: &HashSet<String>,
    camera_layers: &bevy::camera::visibility::RenderLayers,
    mesh_assets: &Assets<Mesh>,
    standard: &Assets<StandardMaterial>,
    field: Option<&Assets<letsgo_material::FieldMaterial>>,
    images: &Assets<Image>,
    server: &AssetServer,
    on_no_gpu: &dyn Fn(AssetId<Mesh>) -> bool,
) -> Vec<NodeFacts> {
    let mut out = Vec::new();
    let tags: HashSet<u64> = drawn.iter().map(|m| presentation::map_tag(m)).collect();
    for (entity, mesh, own, inherited, view, layers, plain, lg) in nodes.iter() {
        if *own == Visibility::Hidden {
            continue;
        }
        let mut at = entity;
        let ours = loop {
            if let Ok(o) = owners.get(at) {
                break drawn.contains(o.0.as_str());
            }
            if let Ok(piece) = zones.get(at) {
                break tags.contains(&piece.0);
            }
            match parents.get(at) {
                Ok(p) => at = p.parent(),
                Err(_) => break false,
            }
        };
        if !ours {
            continue;
        }
        let mut f = NodeFacts { mesh_missing: mesh_assets.get(&mesh.0).is_none(), not_on_gpu: on_no_gpu(mesh.0.id()), ..Default::default() };
        if let Some(m) = plain {
            match standard.get(&m.0) {
                None => f.material_missing = true,
                Some(m) => f.pic = m.base_color_texture.as_ref().map(|h| pic_state(images, server, h)),
            }
        } else if let Some(m) = lg {
            match field.and_then(|a| a.get(&m.0)) {
                None => f.material_missing = true,
                Some(m) => f.pic = m.base.base_color_texture.as_ref().map(|h| pic_state(images, server, h)),
            }
        }
        f.hidden_by_parent = !inherited.get();
        f.not_in_view = inherited.get() && !view.get();
        f.other_layers = !layers.cloned().unwrap_or_default().intersects(camera_layers);
        out.push(f);
    }
    out
}

/// tour-log: each frame while pictures are being shot, count what the shown mesh nodes of the pictured maps lack (`SceneryLoaded::tour`).
#[allow(clippy::too_many_arguments)]
pub(super) fn tour_counts(
    shots: Option<Res<super::world_shots::WorldShots>>,
    s: Res<Simulation>,
    mut out: ResMut<SceneryLoaded>,
    nodes: TourNodes,
    parents: Query<&ChildOf>,
    (owners, zones): (Query<&presentation::LetsGoScene>, Query<&super::zone_scene::ZonePiece>),
    cameras: Query<(&Camera, Option<&bevy::camera::visibility::RenderLayers>), (With<Camera3d>, Without<super::bend_layer::BendsScene>, Without<super::screen_layer::DrawsScreenValues>)>,
    (mesh_assets, standard, field, images, server): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>, Option<Res<Assets<letsgo_material::FieldMaterial>>>, Res<Assets<Image>>, Res<AssetServer>),
    gpu: Option<Res<super::cpu_copies::GpuMissing>>,
) {
    if !shots.as_deref().is_some_and(|w| w.active()) {
        return;
    }
    let map = s.game.map.clone();
    let drawn: HashSet<String> = if s.world.map(&map).indoor { std::iter::once(map).collect() } else { presentation::in_view(&s.world, &map).0.into_iter().map(|(id, _)| id).collect() };
    let layers = cameras.iter().find(|(c, _)| c.is_active).and_then(|(_, l)| l.cloned()).unwrap_or_default();
    let missing: HashSet<AssetId<Mesh>> = gpu.as_ref().map(|g| g.0.lock().map(|s| s.clone()).unwrap_or_default()).unwrap_or_default();
    let facts = node_facts(&nodes, &parents, &owners, &zones, &drawn, &layers, &mesh_assets, &standard, field.as_deref(), &images, &server, &|id| off_gpu(id, &missing, &mesh_assets));
    out.tour = tally(&facts, format!("{layers:?}"));
}

/// Whether the node is of the place the verdict is for: under a made zone's model or piece drawn for it (`tag`; the zones drawn
/// beside carry its tag), under a scene of the old kind that is counted as drawn, or under a piece of a map in view.
#[allow(clippy::too_many_arguments)]
fn of_the_place(
    entity: Entity,
    parents: &Query<&ChildOf>,
    zone_pieces: &Query<(&super::zone_scene::ZonePiece, Option<&SceneInstance>, Has<super::zone_scene::GivenUp>)>,
    owners: &Query<&presentation::LetsGoScene>,
    pieces: &Query<&presentation::MapPiece>,
    tag: u64,
    drawn_scenes: &HashSet<(String, usize)>,
    drawn_tags: &[u64],
) -> bool {
    for e in std::iter::successors(Some(entity), |e| parents.get(*e).ok().map(ChildOf::parent)).take(65) {
        if let Ok((piece, _, given_up)) = zone_pieces.get(e) {
            return piece.0 == tag && !given_up;
        }
        if let Ok(scene) = owners.get(e) {
            return drawn_scenes.contains(&(scene.0.clone(), scene.1));
        }
        if let Ok(piece) = pieces.get(e) {
            return drawn_tags.contains(&piece.0);
        }
    }
    false
}

/// Works the verdict out each frame, after the place is built (`rebuild`), its scenes given their pieces and fitted.
#[allow(clippy::too_many_arguments)]
pub(super) fn track(
    mut out: ResMut<SceneryLoaded>,
    s: Res<Simulation>,
    preferences: Res<Preferences>,
    scenery: Res<models::Scenery>,
    residency: Res<models::SceneResidency>,
    server: Res<AssetServer>,
    fade: Option<Res<super::fade::Fade>>,
    pipelines: Option<Res<super::title_gate::PipelinesIdle>>,
    (uploads, mip): (Option<Res<super::gpu_uploads::GpuUploads>>, Option<Res<letsgo_material::MipWork>>),
    (field, session): (Res<field_screen::Field>, Res<persistence::Session>),
    scenes: Query<(&presentation::LetsGoScene, Option<&scenery_fit::Fitted>, &Visibility, Has<Children>)>,
    roots: Query<(&SceneRoot, Option<&SceneInstance>, Option<&presentation::MapPiece>, Option<&presentation::LetsGoScene>, Option<&super::zone_scene::ZonePiece>)>,
    (pieces, zone_pieces, spawner): (Query<&presentation::MapPiece>, Query<(&super::zone_scene::ZonePiece, Option<&SceneInstance>, Has<super::zone_scene::GivenUp>)>, Res<bevy::scene::SceneSpawner>),
    deferred: Query<(), (With<presentation::Deferred>, Without<presentation::AheadPiece>)>,
    listing: (
        Option<Res<super::world_shots::WorldShots>>,
        UnswappedMeshes,
        Query<&ChildOf>,
        Query<&presentation::LetsGoScene>,
        Query<(Entity, &Mesh3d, &InheritedVisibility)>,
    ),
    drawn_assets: (
        Query<(Entity, &Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>, Option<&MeshMaterial3d<letsgo_material::FieldMaterial>>)>,
        Res<Assets<Mesh>>,
        Res<Assets<StandardMaterial>>,
        Option<Res<Assets<letsgo_material::FieldMaterial>>>,
        Res<Assets<Image>>,
        Option<Res<super::cpu_copies::GpuMissing>>,
    ),
) {
    let map = s.game.map.clone();
    let mut waiting: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let (shots, unswapped_q, parents, owners, mesh_nodes) = listing;
    let mut entries: Vec<String> = Vec::new();
    let listing = shots.as_deref().is_some_and(|w| w.active());
    if s.dirty {
        waiting.push("the place is not built".to_string());
    }
    if fade.as_ref().is_some_and(|f| !f.lifted() || f.fresh) {
        waiting.push(IN_THE_DARK.to_string());
    }
    // The render side: a mesh whose pipeline is still being compiled is not drawn at all (the picture shows the sky only), so the place is not
    // on the screen while any pipeline waits (a window run reports it; a run with no render side has no such resource).
    if pipelines.as_ref().is_some_and(|p| !p.0) {
        waiting.push("the render pipelines are still compiling".to_string());
    }
    // A way through that the fade has not taken up yet (the frame after the warp, before `fade::update` spawns the darkness), and the field's
    // own entry (the map's entry scripts, a script's screen fade): the map is not on the screen yet, whatever is drawn under the dark.
    if s.went_through {
        waiting.push(NOT_TAKEN_UP.to_string());
    }
    // The field has not loaded this map's people and layout yet: its next update does, and rebuilds the place once more.
    if field.taken_in != map {
        waiting.push("the field has not taken the map in yet".to_string());
    }
    if field.in_transition() {
        waiting.push(STILL_ENTERING.to_string());
    }
    // What is drawn must be there: a mesh whose asset is still on its way, or whose material or picture is, is counted in view by its visibility
    // and draws nothing (the pictures showed the trees with no ground, and a place with nothing at all, while every piece was "in view").
    let (meshes, mesh_assets, standard, field_materials, images, gpu) = drawn_assets;
    let here = s.world.map(&map);
    // The maps in the picture: every map in view outdoors, the room itself indoors.
    let drawn: Vec<String> = if here.indoor { vec![map.clone()] } else { presentation::in_view(&s.world, &map).0.into_iter().map(|(id, _)| id).collect() };
    let drawn_tags: Vec<u64> = drawn.iter().map(|id| presentation::map_tag(id)).collect();
    let tag = presentation::map_tag(&map);
    // Only the scenes of the maps counted as drawn hold the verdict (never a person's model or a neighbour's scene outside the set).
    let mut drawn_scenes: HashSet<(String, usize)> = HashSet::new();
    // A made zone (it has heights of its own) is drawn by zone_scene's model and pieces: the old map's scenes are not drawn on it.
    let old_scenes = preferences.letsgo_scenery && !here.indoor && here.heights.is_empty();
    if old_scenes {
        for id in drawn.iter().filter(|id| scenery.scenes.contains_key(id.as_str())) {
            for i in 0..scenery.scenes[id.as_str()].len() {
                if !(presentation::scene_gone(&scenery, &field, &session, &preferences, id, i) || scenery.off_layout(id, i, s.world.map(id).layout_showing())) {
                    drawn_scenes.insert((id.clone(), i));
                }
            }
        }
    }
    // The place's own pictures whose mip chains wait or are being built.
    let mut unbuilt: HashSet<AssetId<Image>> = HashSet::new();
    let building = mip.as_ref().map(|m| &m.1).filter(|set| !set.is_empty());
    let (mut no_mesh, mut no_material, mut no_picture) = (0usize, 0usize, 0usize);
    // The nodes that can never be drawn: found in the same pass (a lookup the pass makes anyway), the owner of each only afterwards.
    let mut lost_nodes: Vec<(Entity, bool, bool)> = Vec::new();
    let gpu_missing: HashSet<AssetId<Mesh>> = gpu.as_ref().map(|g| g.0.lock().map(|s| s.clone()).unwrap_or_default()).unwrap_or_default();
    for (entity, mesh, plain, lg) in &meshes {
        // What stands for another place (a view read ahead, a piece kept from the room left) holds nothing.
        if !of_the_place(entity, &parents, &zone_pieces, &owners, &pieces, tag, &drawn_scenes, &drawn_tags) {
            continue;
        }
        let on_no_gpu = off_gpu(mesh.0.id(), &gpu_missing, &mesh_assets);
        if in_flight(&mesh_assets, &server, &mesh.0) {
            no_mesh += 1;
        }
        let mut material_gone = false;
        if let Some(m) = plain {
            match standard.get(&m.0) {
                None => {
                    let loading = server.load_state(&m.0).is_loading();
                    no_material += usize::from(loading);
                    material_gone |= !loading;
                }
                Some(m) => {
                    no_picture += usize::from(standard_pictures(m).any(|h| in_flight(&images, &server, h)));
                    if let Some(building) = building {
                        unbuilt.extend(standard_pictures(m).map(Handle::id).filter(|id| building.contains(id)));
                    }
                }
            }
        }
        if let Some(m) = lg {
            match field_materials.as_ref().and_then(|a| a.get(&m.0)) {
                None => {
                    let loading = server.load_state(&m.0).is_loading();
                    no_material += usize::from(loading);
                    material_gone |= !loading;
                }
                Some(m) => {
                    no_picture += usize::from(standard_pictures(&m.base).chain(m.extension.pictures()).any(|h| in_flight(&images, &server, h)));
                    if let Some(building) = building {
                        unbuilt.extend(standard_pictures(&m.base).chain(m.extension.pictures()).map(Handle::id).filter(|id| building.contains(id)));
                    }
                }
            }
        }
        if on_no_gpu || material_gone {
            lost_nodes.push((entity, material_gone, on_no_gpu));
        }
    }
    if !unbuilt.is_empty() {
        waiting.push(format!("{} of the place's pictures' mip chains are not built", unbuilt.len()));
    }
    if no_mesh > 0 {
        waiting.push(format!("{no_mesh} meshes still loading"));
    }
    if no_material > 0 {
        waiting.push(format!("{no_material} materials still loading"));
    }
    if no_picture > 0 {
        waiting.push(format!("{no_picture} materials with a picture still loading"));
    }
    let lost_scenes = if lost_nodes.is_empty() { HashMap::new() } else { lost_by_scene(&lost_nodes, &parents, &owners, &drawn_scenes) };
    let owned = owned_unswapped(&unswapped_q, &parents, &owners, &drawn_scenes, |h| matches!(server.load_state(h), LoadState::Failed(_)));
    for ((id, i), (_, dead)) in owned.iter().filter(|(_, (_, dead))| !dead.is_empty()) {
        let file = scenery.scenes[id.as_str()].get(*i).cloned().unwrap_or_default();
        for name in dead {
            let line = format!("{file} (the material {name} failed to load)");
            if !failed.contains(&line) {
                failed.push(line);
            }
        }
    }
    // A made zone's model and pieces are dressed by the same swap: a mesh of theirs still plain is waited for, one whose material failed is named.
    let zone_tag = tag;
    let mut zone_plain: Vec<Option<&str>> = Vec::new();
    for (_, name, material) in unswapped_q.iter().filter(|(e, ..)| super::zone_scene::in_zone(*e, &parents, &zone_pieces, zone_tag)) {
        let name = name.map(|n| n.0.as_str());
        if matches!(server.load_state(&material.0), LoadState::Failed(_)) {
            failed.push(format!("a made zone's mesh (the material {} failed to load)", name.unwrap_or("a material")));
        } else {
            zone_plain.push(name);
        }
    }
    if let Some(line) = swap_waiting(owned.values().flat_map(|(plain, _)| plain.iter().map(|n| n.as_deref())).chain(zone_plain)) {
        waiting.push(line);
    }
    if old_scenes {
        if residency.for_map != map {
            waiting.push("the scenes are not chosen for this map".to_string());
        }
        for id in drawn.iter().filter(|id| scenery.scenes.contains_key(id.as_str())) {
            for (i, file) in scenery.scenes[id.as_str()].iter().enumerate() {
                // (SV-10: a scene made for another layout than the one the map shows is not drawn: nothing waits for it)
                if presentation::scene_gone(&scenery, &field, &session, &preferences, id, i) || scenery.off_layout(id, i, s.world.map(id).layout_showing()) {
                    continue;
                }
                if listing {
                    let handle = residency.handles.get(id.as_str()).and_then(|hs| hs.get(i));
                    let shown = scenes.iter().find(|(sc, ..)| sc.0 == *id && sc.1 == i).map(|(_, _, v, _)| *v != Visibility::Hidden);
                    let plain = shown.map(|_| owned.get(&(id.clone(), i)).map_or(0, |(p, d)| p.len() + d.len()));
                    entries.push(entry_line(id, i, file, handle.is_some_and(|h| server.is_loaded_with_dependencies(h)), shown, plain));
                    // vp-scene-not-drawn: how many mesh nodes the scene instance holds and how many of them are not shown, so a run that lost nodes names the scene.
                    let (drawn_nodes, hidden_nodes) = scene_mesh_nodes(&mesh_nodes, &parents, &owners, (id.as_str(), i));
                    // a node whose material is lost is visible and draws nothing: it counts as not shown; one whose mesh is not on the GPU is counted beside
                    let off = lost_scenes.get(&(id.clone(), i)).copied().unwrap_or_default();
                    let gone = off.materials.min(drawn_nodes);
                    let (drawn_nodes, hidden_nodes) = (drawn_nodes - gone, hidden_nodes + gone);
                    entries.push(mesh_nodes_line(id, i, file, drawn_nodes, hidden_nodes, off.off_gpu));
                    // A field material draws nothing while a picture it binds is missing (Bevy tries again next update) and for good when that picture failed.
                    let (loading, lost) = scene_pictures(&meshes, &parents, &owners, field_materials.as_deref(), &images, &server, (id.as_str(), i));
                    entries.push(pictures_line(id, i, file, loading, lost));
                }
                if let Some(l) = lost_scenes.get(&(id.clone(), i)) {
                    // A node whose material is gone never draws: said once per state in the log. A node whose mesh is not on the GPU is waited for (a hand-over
                    // still going on is nothing to say; one that never ends is named by the shot at its cap).
                    if l.materials > 0 && out.reported.insert((id.clone(), i, l.materials)) {
                        eprintln!("{}", lost_line(id, i, file, l));
                    }
                    if l.materials > 0 || l.off_gpu > 0 {
                        waiting.push(format!("{file} ({} mesh node(s) with no material in its store, {} not on the GPU)", l.materials, l.off_gpu));
                    }
                }
                match residency.handles.get(id.as_str()).and_then(|hs| hs.get(i)) {
                    None => waiting.push(format!("{file} (not asked for yet)")),
                    Some(h) if models::load_failed(&server, h) => failed.push(file.clone()),
                    Some(h) if !server.is_loaded_with_dependencies(h) => waiting.push(format!("{file} (loading)")),
                    Some(_) => match scenes.iter().find(|(sc, ..)| sc.0 == *id && sc.1 == i) {
                        None => waiting.push(format!("{file} (not made into the world yet)")),
                        // BUG-2eb0e4f3: a scene whose parts stand and hold no mesh has nothing to fit and nothing to draw: `scenery_fit::fit` never marks it.
                        Some((_, None, _, true)) if scene_mesh_nodes(&mesh_nodes, &parents, &owners, (id.as_str(), i)) == (0, 0) => {}
                        Some((_, None, ..)) => waiting.push(format!("{file} (not fitted)")),
                        Some((_, _, Visibility::Hidden, _)) => waiting.push(format!("{file} (not shown)")),
                        Some(_) => {}
                    },
                }
            }
        }
    }
    // Whatever else `rebuild` made for the place: something stands, nothing waits for its scene, every scene is instanced.
    if !pieces.iter().any(|p| p.0 == tag) && !zone_pieces.iter().any(|(z, ..)| z.0 == tag) && !scenes.iter().any(|(sc, ..)| sc.0 == map) {
        waiting.push("nothing of the place is drawn yet".to_string());
    }
    if !deferred.is_empty() {
        waiting.push(format!("{} pieces waiting for their scene", deferred.iter().count()));
    }
    for (root, instance, piece, scene, zone_piece) in &roots {
        let instanced = made(instance, &spawner);
        // People's models and the like carry no map's mark: the title and the fade wait for those on their own.
        if instanced || !(scene.is_some() || zone_piece.is_some() || piece.is_some_and(|p| p.0 != 0)) {
            continue;
        }
        // Nor is another place's root waited for: a piece made ahead or left from the room left, a scene or a map's piece not drawn here.
        let elsewhere = match (zone_piece, scene) {
            (Some(z), _) => z.0 != tag,
            (None, Some(sc)) => !drawn_scenes.contains(&(sc.0.clone(), sc.1)),
            (None, None) => piece.is_some_and(|p| !drawn_tags.contains(&p.0)),
        };
        if elsewhere {
            continue;
        }
        let path = root.0.path().map_or("a scene".to_string(), |p| p.path().to_string_lossy().to_string());
        if models::load_failed(&server, &root.0) || matches!(server.load_state(&root.0), LoadState::Failed(_)) {
            if !failed.contains(&path) {
                failed.push(path);
            }
        } else {
            waiting.push(format!("{path} (not instanced)"));
        }
    }
    out.made_zone = zone_pieces.iter().filter(|(z, instance, _)| z.0 == tag && made(*instance, &spawner)).count();
    let loaded = waiting.is_empty() && failed.is_empty();
    if listing && out.entries != entries {
        out.entries = entries;
    }
    // The upload: noted when everything has loaded, true once the render side says it has taken all of it (gpu_uploads).
    let now = uploads.as_deref().copied().unwrap_or_default();
    if loaded && !(out.loaded && out.map == map) {
        out.loaded_at = now.extracts;
    }
    out.uploaded = loaded && now.done_since(out.loaded_at);
    let drawn = bare(&waiting) && failed.is_empty();
    if drawn && !(out.bare && out.map == map) {
        out.bare_at = now.extracts;
    }
    out.bare = drawn;
    out.room_up = drawn && now.lifts_since(out.bare_at);
    if out.map != map || out.loaded != loaded || out.waiting != waiting || out.failed != failed {
        out.map = map;
        out.loaded = loaded;
        out.waiting = waiting;
        out.failed = failed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The darkness asks whether the room is drawn: its own lines, the fade's and the field's entry, do not count against it.
    #[test]
    fn under_the_darkness_the_room_is_drawn_when_only_the_darkness_and_the_entry_still_wait() {
        let lines = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert!(bare(&lines(&[])) && bare(&lines(&[IN_THE_DARK, NOT_TAKEN_UP, STILL_ENTERING])));
        assert!(!bare(&lines(&[IN_THE_DARK, "the render pipelines are still compiling"])));
        assert!(!bare(&lines(&["3 meshes still loading"])));
    }

    /// BUG-7a1f75ef: a made zone's model that has not arrived is not in the world, whatever its root carries: no picture is asked for yet.
    #[test]
    fn a_root_whose_scene_has_not_arrived_is_not_made() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::scene::{ScenePlugin, SceneSpawner};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin));
        let late = app.world_mut().resource_mut::<Assets<Scene>>().reserve_handle();
        let root = app.world_mut().spawn(SceneRoot(late.clone())).id();
        let is_made = move |app: &mut App| app.world_mut()
            .run_system_once(move |roots: Query<Option<&SceneInstance>>, spawner: Res<SceneSpawner>| made(roots.get(root).unwrap(), &spawner))
            .unwrap();
        app.update();
        assert!(app.world().get::<SceneInstance>(root).is_some(), "the root has its SceneInstance already");
        assert!(!is_made(&mut app), "its scene has not arrived");
        app.world_mut().resource_mut::<Assets<Scene>>().insert(late.id(), Scene::new(bevy::ecs::world::World::new())).unwrap();
        app.update();
        app.update();
        assert!(is_made(&mut app));
    }
    use bevy::asset::{io::Reader, AssetLoader, LoadContext};
    use bevy::scene::ScenePlugin;
    use bevy::ecs::system::RunSystemOnce;

    /// Stands in for the glTF reader only: every `.glb` of the fixture folder is a scene of one named mesh part, labelled `Scene0` as the
    /// real reader labels it. The asset server, the load states, the scene spawner and every system of the game are the real ones.
    #[derive(Default)]
    struct FixtureScenes;
    impl AssetLoader for FixtureScenes {
        type Asset = Scene;
        type Settings = ();
        type Error = std::io::Error;
        async fn load(&self, _: &mut dyn Reader, _: &(), load: &mut LoadContext<'_>) -> Result<Scene, Self::Error> {
            let bare = format!("{:?}", load.path()).contains("bare");
            let part = || {
                let mut w = bevy::ecs::world::World::new();
                // (a file named "bare" holds a node and no mesh, as a donor's sea file does once the sea is taken out of it)
                match bare {
                    true => w.spawn(Name::new("fixture node")),
                    false => w.spawn((Name::new("fixture part"), Mesh3d(Handle::default()))),
                };
                Scene::new(w)
            };
            load.add_labeled_asset("Scene0".to_string(), part());
            Ok(part())
        }
        fn extensions(&self) -> &[&str] {
            &["glb"]
        }
    }

    /// The scenery signal, through the real path: the game's own systems together (`keep_scenes`, `rebuild`,
    /// `release_pieces`, `scenery_fit::fit` and `track`, on the real asset server and scene spawner, no window), on an outdoor map, a cave
    /// with Let's Go scenery, a cave with none and a room. On each the signal is false in the frame the player arrives, true ONLY once the
    /// scenery entities of the place exist (its scenes made, fitted and shown, its pieces there, every scene instanced), and does turn true.
    #[test]
    fn the_scenery_signal_is_true_only_once_the_scenery_is_drawn_outdoors_in_caves_and_in_rooms() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-scenery-loaded-signal-test-{}", firered_native_prototype::test_run_id()));
        for f in ["letsgo/kit/tree.glb", "letsgo/kit/tree3.glb", "letsgo/kit/grass.glb", "letsgo/kit/flower.glb", "fx/route1_0.glb", "fx/route1_bare.glb", "fx/mt_moon_1f_0.glb", "fx/mt_moon_1f_fills.glb"] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), b"fixture").unwrap();
        }
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route1");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("route1".into(), vec!["fx/route1_0.glb".into(), "fx/route1_bare.glb".into()]);
        scenery.scenes.insert("mt_moon_1f".into(), vec!["fx/mt_moon_1f_0.glb".into(), "fx/mt_moon_1f_fills.glb".into()]);
        scenery.caves.insert("mt_moon_1f".into());
        // The places: (what it is, map). The cave without scenery is one of the shipped data's 75; the room one of its 237.
        let kinds = |t: &str| world.maps.iter().find(|m| m.map_type == t && !m.indoor && !scenery.scenes.contains_key(&m.id)).map(|m| m.id.clone()).unwrap();
        let places = [
            ("outdoor map", "route1".to_string()),
            ("cave with scenery", "mt_moon_1f".to_string()),
            ("cave without scenery", kinds("MAP_TYPE_UNDERGROUND")),
            ("room", "lab".to_string()),
        ];
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset_loader::<FixtureScenes>()
            .register_type::<Name>()
            .register_type::<Mesh3d>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<bevy::camera::visibility::InheritedVisibility>()
            .register_type::<bevy::camera::visibility::ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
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
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(scenery)
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::SettledMeshes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<presentation::BorderAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .init_resource::<SceneryLoaded>()
            .add_systems(Startup, presentation::setup)
            .add_systems(
                Update,
                (
                    presentation::keep_scenes,
                    presentation::rebuild,
                    presentation::release_pieces,
                    scenery_fit::fit,
                    track,
                )
                    .chain(),
            );
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        app.update();
        for (what, map) in places {
            let spawn = app.world().resource::<Simulation>().world.map(&map).spawn;
            app.world_mut().resource_mut::<Simulation>().place(&map, spawn, Some(Cell(0, 1)));
            // The place is built and drawn, but the field has not taken the map in (it does in its own update, and rebuilds once more): the signal waits.
            for _ in 0..300 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
            assert!(!app.world().resource::<SceneryLoaded>().is(&map), "{what} {map}: true before the field took the map in: {:?}", app.world().resource::<SceneryLoaded>().waiting);
            app.world_mut().resource_mut::<field_screen::Field>().take_in(&map);
            let want = app.world().resource::<models::Scenery>().scenes.get(&map).map_or(0, |f| f.len());
            let lg = want > 0;
            let tag = presentation::map_tag(&map);
            let mut turned_true_at = None;
            // Before the place is built at all (the frame the player arrives, before any system has run) the signal is not true for it.
            assert!(!app.world().resource::<SceneryLoaded>().is(&map), "{what} {map}: true before the place is built");
            // (until the scenery is there, however long a loaded PC takes to read it: the minutes only stop a hang)
            let started = std::time::Instant::now();
            for frame in (0u64..).take_while(|_| started.elapsed() < std::time::Duration::from_secs(180)) {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
                let w = app.world_mut();
                let signal = w.resource::<SceneryLoaded>().is(&map);
                // What the world holds for this place, counted here, not by the system under test.
                let made = w.query::<(&presentation::LetsGoScene, Option<&scenery_fit::Fitted>, &Visibility)>().iter(w).filter(|(s, _, _)| s.0 == map).map(|(s, f, v)| (f.is_some() || (s.0 == "route1" && s.1 == 1)) && *v != Visibility::Hidden).collect::<Vec<_>>();      // (BUG-2eb0e4f3: the bare scene is never fitted)
                let pieces = w.query::<&presentation::MapPiece>().iter(w).filter(|p| p.0 == tag).count();
                let unmade = w.query::<(&SceneRoot, Has<SceneInstance>, &presentation::MapPiece)>().iter(w).filter(|(_, instanced, p)| !*instanced && p.0 != 0).count()
                    + w.query::<(&SceneRoot, Has<SceneInstance>, &presentation::LetsGoScene)>().iter(w).filter(|(_, instanced, _)| !*instanced).count();
                let drawn = made.len() == want && made.iter().all(|m| *m) && (pieces > 0 || lg) && unmade == 0;
                // True ONLY once the scenery is there: never ahead of it.
                assert!(!signal || drawn, "{what} {map}: the signal is true at frame {frame} with {} of {want} scene(s) made and shown, {pieces} piece(s), {unmade} scene(s) not instanced", made.len());
                if signal {
                    turned_true_at = Some(frame);
                    break;
                }
                assert!(w.resource::<SceneryLoaded>().failed.is_empty(), "{what} {map}: a fixture file failed: {:?}", w.resource::<SceneryLoaded>().failed);
            }
            let at = turned_true_at.unwrap_or_else(|| panic!("{what} {map}: the signal never turned true; it waits for {:?}", app.world().resource::<SceneryLoaded>().waiting));
            // (The scenery was given its frames to load before the field took the map in, so it may be true at once now.)
            let _ = (lg, at);
            // The removal page, step 6: an indoor FireRed map is drawn by spawn_map_blocks, whatever rooms folder lies beside it.
            if what == "room" {
                let w = app.world_mut();
                let stand = |w: &mut bevy::ecs::world::World| w.query_filtered::<&Transform, With<Mesh3d>>().iter(w).map(|t| format!("{:.3?} {:.3?}", t.translation, t.scale)).collect::<Vec<_>>();
                let mut drawn = stand(w);
                let room = w.resource::<Simulation>().world.map(&map).clone();
                w.run_system_once(move |mut c: Commands, a: Res<presentation::Art>, mut meshes: ResMut<Assets<Mesh>>, preferences: Res<Preferences>, kit: Res<models::Kit>| {
                    presentation::spawn_map_blocks(&mut c, &a, &mut meshes, &room, &preferences, &kit, None, false);
                })
                .unwrap();
                let mut both = stand(w);
                let blocks = both.len() - drawn.len();
                assert!(blocks > 0, "{map}: the blocks draw something");
                for d in &drawn {
                    if let Some(i) = both.iter().position(|b| b == d) {
                        both.swap_remove(i);
                    }
                }
                // What is left is the blocks just drawn: every one of them stood already.
                drawn.sort();
                let missing = both.iter().filter(|b| drawn.binary_search(b).is_err()).count();
                assert_eq!(missing, 0, "{map}: {missing} of {blocks} blocks were not drawn by the game");
            }
        }
        // A warp through the real path (`warp_to`, as the game's doors and scripts make it): the place is built and its scenery drawn under the
        // dark, yet the signal stays false while the way through is not taken up by the fade, while the fade is dark or just started, and while
        // the field is taking the map in; it is true once all three are over.
        let route = "route1";
        app.world_mut().resource_scope(|w, mut field: Mut<field_screen::Field>| {
            w.resource_scope(|w, mut session: Mut<persistence::Session>| {
                w.resource_scope(|_, mut sim: Mut<Simulation>| {
                    let spawn = sim.world.map(route).spawn;
                    field_screen::warp_to(&mut field, &mut session, &mut sim, route, spawn).unwrap();
                });
            });
            field.begin_entering();
        });
        let settle = |app: &mut App| {
            for _ in 0..600 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
        };
        let until = |app: &mut App, done: &dyn Fn(&mut App) -> bool| {
            let started = std::time::Instant::now();
            while !done(app) && started.elapsed() < std::time::Duration::from_secs(180) {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
        };
        assert!(app.world().resource::<Simulation>().went_through, "the warp left the way through to be taken up");
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the fade has not taken the way through up: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<Simulation>().went_through = false;
        app.world_mut().resource_mut::<fade::Fade>().fresh = true;
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the darkness was just started: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<fade::Fade>().fresh = false;
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while the field is taking the map in: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().resource_mut::<field_screen::Field>().take_in(route);
        app.world_mut().resource_mut::<field_screen::Field>().entering_over();
        // And while a render pipeline waits to be compiled (the meshes that need it are not drawn).
        app.world_mut().insert_resource(title_gate::PipelinesIdle(false));
        settle(&mut app);
        assert!(!app.world().resource::<SceneryLoaded>().is(route), "true while a pipeline is compiling: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        app.world_mut().insert_resource(title_gate::PipelinesIdle(true));
        settle(&mut app);
        until(&mut app, &|app| app.world().resource::<SceneryLoaded>().is(route));
        assert!(app.world().resource::<SceneryLoaded>().is(route), "never true after the way through: {:?}", app.world().resource::<SceneryLoaded>().waiting);
        // An asset that is on its way keeps it false: a handle the server was asked for and has not given yet is waited for, one it has given, one that
        // failed and one made by hand are not.
        let server = app.world().resource::<AssetServer>().clone();
        let images = app.world().resource::<Assets<Image>>();
        let asked: Handle<Image> = server.load("fx/probe-picture.png");
        assert!(in_flight(images, &server, &asked), "a picture the server was asked for is on its way");
        assert!(!in_flight(images, &server, &Handle::default()), "a handle never asked for is not waited for");
        let made = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
        assert!(!in_flight(app.world().resource::<Assets<Image>>(), &server, &made), "a picture made by hand is there");
        until(&mut app, &|app| !in_flight(app.world().resource::<Assets<Image>>(), &server, &asked));
        settle(&mut app);
        until(&mut app, &|app| app.world().resource::<SceneryLoaded>().is(route));
        assert!(!in_flight(app.world().resource::<Assets<Image>>(), &server, &asked), "a picture that failed to load (no reader here) is not waited for for ever");
        assert!(app.world().resource::<SceneryLoaded>().is(route), "false once nothing is on its way: {:?}", app.world().resource::<SceneryLoaded>().waiting);
    }

    /// flower-beds: a map drawn by its own model has no blocks, so its flower cells get the kit's flower from `spawn_scenery`, on every one (Celadon's
    /// beds stood bare).
    #[test]
    fn a_map_drawn_by_its_own_model_has_a_flower_on_every_flower_cell() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-model-beds-test-{}", firered_native_prototype::test_run_id()));
        for f in ["letsgo/kit/flower.glb", "fx/celadon_0.glb"] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), b"fixture").unwrap();
        }
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "celadon");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("celadon".into(), vec!["fx/celadon_0.glb".into()]);
        let beds = world.map("celadon").tiles.iter().flat_map(|row| row.bytes()).filter(|tile| *tile == b'f').count();
        assert!(beds > 0, "Celadon has flower beds");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset_loader::<FixtureScenes>()
            .register_type::<Name>()
            .register_type::<Mesh3d>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<bevy::camera::visibility::InheritedVisibility>()
            .register_type::<bevy::camera::visibility::ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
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
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(scenery)
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::SettledMeshes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<presentation::BorderAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .init_resource::<SceneryLoaded>()
            .add_systems(Startup, presentation::setup)
            .add_systems(
                Update,
                (
                    presentation::keep_scenes,
                    presentation::rebuild,
                    presentation::release_pieces,
                    scenery_fit::fit,
                    track,
                )
                    .chain(),
            );
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        app.update();
        let spawn = world.map("celadon").spawn;
        app.world_mut().resource_mut::<Simulation>().place("celadon", spawn, Some(Cell(0, 1)));
        for _ in 0..30 {
            app.update();
        }
        let tag = presentation::map_tag("celadon");
        let w = app.world_mut();
        let flowers = w.query::<(&SceneRoot, &presentation::MapPiece)>().iter(w)
            .filter(|(scene, piece)| piece.0 == tag && scene.0.path().is_some_and(|p| p.to_string().starts_with("letsgo/kit/flower.glb")))
            .count();
        assert_eq!(flowers, beds, "a flower on every flower cell");
    }

    /// The game's own drawing systems and the signal on `map` as a made zone, the old map file of the place lying beside the made world
    /// (a player's folder holds both). Returns what the signal says before anything of the zone can be drawn, and after.
    fn a_made_zone_s_signal(map: &str) -> (bool, bool, Vec<String>) {
        a_made_zone_s_signal_with(map, &|_| {})
    }

    /// The same, with `meanwhile` done to the world once the zone stands.
    fn a_made_zone_s_signal_with(map: &str, meanwhile: &dyn Fn(&mut App)) -> (bool, bool, Vec<String>) {
        use crate::zone_scene::ZoneScenes;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-zone-scenery-{map}-{}", firered_native_prototype::test_run_id()));
        for f in [format!("world/models/{map}.glb"), format!("fx/{map}_0.glb"), "slow.never".to_string()] {
            std::fs::create_dir_all(dir.join(&f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(&f), b"fixture").unwrap();
        }
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let zone = world.maps.iter_mut().find(|m| m.id == map).unwrap();
        zone.heights = vec![0.; zone.width() * zone.height()];
        zone.connections.clear();
        let mut game = firered_native_prototype::Game::new(&world, map);
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert(map.into(), vec![format!("fx/{map}_0.glb")]);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset_loader::<FixtureScenes>()
            .register_type::<Name>()
            .register_type::<Mesh3d>()
            .register_type::<Transform>()
            .register_type::<GlobalTransform>()
            .register_type::<bevy::transform::components::TransformTreeChanged>()
            .register_type::<Visibility>()
            .register_type::<bevy::camera::visibility::InheritedVisibility>()
            .register_type::<bevy::camera::visibility::ViewVisibility>()
            .register_type::<bevy::camera::visibility::VisibilityClass>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world,
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(scenery)
            .insert_resource(ZoneScenes(None))
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::SettledMeshes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<presentation::BorderAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .init_resource::<SceneryLoaded>()
            .add_systems(Startup, presentation::setup)
            .add_systems(Update, (presentation::keep_scenes, presentation::rebuild, presentation::release_pieces, scenery_fit::fit, track).chain());
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        app.update();
        app.world_mut().resource_mut::<field_screen::Field>().take_in(map);
        app.world_mut().resource_mut::<field_screen::Field>().entering_over();
        let settle = |app: &mut App| {
            for _ in 0..100 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.update();
            }
        };
        settle(&mut app);
        let before = app.world().resource::<SceneryLoaded>().is(map);
        app.world_mut().insert_resource(ZoneScenes(Some((dir.join("world"), "world".into()))));
        app.world_mut().resource_mut::<Simulation>().dirty = true;
        settle(&mut app);
        app.init_asset_loader::<NeverLoads>();
        meanwhile(&mut app);
        app.update();
        let loaded = app.world().resource::<SceneryLoaded>();
        (before, loaded.is(map), loaded.waiting.clone())
    }

    /// A picture that stays on its way: its file is there and its read never ends.
    #[derive(Default)]
    struct NeverLoads;
    impl AssetLoader for NeverLoads {
        type Asset = Image;
        type Settings = ();
        type Error = std::io::Error;
        async fn load(&self, _: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<Image, Self::Error> {
            std::future::pending().await
        }
        fn extensions(&self) -> &[&str] {
            &["never"]
        }
    }

    /// A mesh node under `parent` (none: under no piece of any place) that draws with `picture`.
    fn node(app: &mut App, parent: Option<Entity>, picture: Handle<Image>) {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::default());
        let material = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color_texture: Some(picture), ..default() });
        let node = app.world_mut().spawn((Mesh3d(mesh), MeshMaterial3d(material))).id();
        if let Some(parent) = parent {
            app.world_mut().entity_mut(node).insert(ChildOf(parent));
        }
    }

    fn a_piece(app: &mut App) -> Entity {
        app.world_mut().query_filtered::<Entity, With<crate::zone_scene::ZonePiece>>().iter(app.world()).next().expect("a piece stands")
    }

    /// Five pictures that wait for their mip chains, bound by nothing.
    fn a_queue_of_five(app: &mut App) -> Vec<Handle<Image>> {
        let queued: Vec<Handle<Image>> = (0..5).map(|_| app.world_mut().resource_mut::<Assets<Image>>().add(Image::default())).collect();
        app.world_mut().insert_resource(letsgo_material::MipWork(queued.len(), queued.iter().map(Handle::id).collect()));
        queued
    }

    /// BUG-24511ded: the queue of the whole game's pictures (418 old ground pictures at every start) held the first door in the dark.
    #[test]
    fn a_picture_no_node_of_the_room_draws_does_not_hold_the_darkness() {
        let (_, up, waiting) = a_made_zone_s_signal_with("pallet", &|app| {
            a_queue_of_five(app);
        });
        assert!(up, "another place's picture in the queue holds the room: {waiting:?}");
        let (_, up, waiting) = a_made_zone_s_signal_with("pallet", &|app| {
            let queued = a_queue_of_five(app);
            let piece = a_piece(app);
            node(app, Some(piece), queued[2].clone());
        });
        assert!(!up && waiting.iter().any(|w| w.contains("1 of the place's pictures' mip chains")), "its own picture without its chain holds it: {waiting:?}");
    }

    /// Each way of coming into a made place: its room is up whatever the queue holds. Doors, stairs, cave mouths and gate houses end in
    /// the one move (`Simulation::place` and `went_through`), as `warp_to` does (the rope's and FLY's way); a whiteout has its own.
    #[test]
    fn no_kind_of_arrival_waits_for_the_whole_game_s_queue() {
        let rows = [("a door", "home", false), ("a stair", "bedroom", false), ("a cave's mouth", "mt_moon_1f", false),
            ("a gate house", "route2_gate_south", false), ("under the sky by warp_to", "pallet", false), ("a whiteout", "viridian_center", true)];
        for (by, to, whiteout) in rows {
            let up = std::cell::RefCell::new((false, Vec::new()));
            a_made_zone_s_signal_with(to, &|app| {
                a_queue_of_five(app);
                app.world_mut().resource_scope(|w, mut field: Mut<field_screen::Field>| {
                    w.resource_scope(|w, mut session: Mut<persistence::Session>| {
                        w.resource_scope(|_, mut sim: Mut<Simulation>| {
                            let spawn = sim.world.map(to).spawn;
                            if whiteout {
                                field.set_whiteout_to(to, spawn);
                                field_screen::whiteout_arrives(&mut field, &mut sim);
                            } else {
                                field_screen::warp_to(&mut field, &mut session, &mut sim, to, spawn).unwrap();
                            }
                            assert!(sim.went_through, "{by}: the way through is made");
                            // (the darkness takes it up, as `fade::update` does: the place is built under it)
                            sim.went_through = false;
                        });
                    });
                    field.take_in(to);
                    field.entering_over();
                });
                for _ in 0..100 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    app.update();
                }
                let loaded = app.world().resource::<SceneryLoaded>();
                *up.borrow_mut() = (loaded.room_up(to), loaded.waiting.clone());
            });
            let (up, waiting) = up.into_inner();
            assert!(up, "{by} into {to}: the room waits for another place's pictures: {waiting:?}");
        }
    }

    #[test]
    fn a_mesh_on_its_way_that_is_not_the_place_s_does_not_hold_it() {
        for of_the_place in [false, true] {
            let (_, up, waiting) = a_made_zone_s_signal_with("pallet", &|app| {
                let slow: Handle<Image> = app.world().resource::<AssetServer>().load("slow.never");
                let piece = of_the_place.then(|| a_piece(app));
                node(app, piece, slow);
            });
            assert_eq!(up, !of_the_place, "under the place's piece: {of_the_place}: {waiting:?}");
            assert_eq!(waiting.iter().any(|w| w.contains("picture still loading")), of_the_place, "{waiting:?}");
        }
    }

    #[test]
    fn a_piece_made_ahead_does_not_hold_the_place() {
        for tag in [crate::zone_scene::AHEAD_TAG, presentation::map_tag("pallet")] {
            let (_, _, waiting) = a_made_zone_s_signal_with("pallet", &|app| {
                let late = app.world_mut().resource_mut::<Assets<Scene>>().reserve_handle();
                app.world_mut().spawn((SceneRoot(late), crate::zone_scene::ZonePiece(tag)));
            });
            assert_eq!(waiting.iter().any(|w| w.contains("(not instanced)")), tag != crate::zone_scene::AHEAD_TAG, "{waiting:?}");
        }
    }

    /// BUG-0b3ad30b: a made zone is drawn by its own model and pieces, none of the old kind: they are the place's scenery, loaded when
    /// they are and not before; the old map's scenes, which are not drawn on a zone, are not waited for. A room and an outdoor place.
    #[test]
    fn a_made_zone_s_model_is_the_place_s_scenery() {
        for map in ["bedroom", "pallet"] {
            let (before, after, waiting) = a_made_zone_s_signal(map);
            assert!(!before || map == "pallet", "{map}: loaded with nothing of the zone drawn");
            assert!(after, "{map}: the zone is drawn and the signal stays false: {waiting:?}");
        }
    }

    /// A made zone whose mesh still wears the file's plain material is not loaded: a picture taken then shows a hedge without its leaves.
    #[test]
    fn a_made_zone_s_plain_mesh_is_not_loaded() {
        let dress = |app: &mut App, seen: bool| {
            let piece = app.world_mut().query_filtered::<Entity, With<crate::zone_scene::ZonePiece>>().iter(app.world()).next().expect("a piece stands");
            let mut mesh = app.world_mut().spawn((ChildOf(piece), MeshMaterial3d(Handle::<StandardMaterial>::default()), bevy::gltf::GltfMaterialExtras { value: "{}".into() }, bevy::gltf::GltfMaterialName("hedge".into())));
            if seen {
                mesh.insert(letsgo_material::LgSeen);
            }
        };
        let (_, plain, waiting) = a_made_zone_s_signal_with("pallet", &|app| dress(app, false));
        assert!(!plain && waiting.iter().any(|w| w.contains("hedge")), "loaded with a plain mesh: {waiting:?}");
        let (_, dressed, waiting) = a_made_zone_s_signal_with("pallet", &|app| dress(app, true));
        assert!(dressed, "dressed: {waiting:?}");
    }

    #[test]
    fn a_scenes_unloaded_pictures_are_named_in_the_shot_log() {
        assert_eq!(pictures_line("viridian", 2, "viridian_1.glb", 4, 1), "scenery viridian[2] viridian_1.glb: materials with a picture still loading 4, failed 1");
    }

    #[test]
    fn a_scenes_mesh_nodes_are_named_in_the_shot_log() {
        assert_eq!(mesh_nodes_line("viridian", 2, "viridian_1.glb", 120, 3, 0), "scenery viridian[2] viridian_1.glb: mesh nodes 120 shown, 3 not shown, 0 not on the GPU");
    }
    /// The log of a shot names each entry's state, so the state that lied is read, not guessed.
    #[test]
    fn an_entry_line_names_each_state() {
        assert_eq!(
            entry_line("pallet", 3, "pallet_water.glb", true, Some(true), Some(0)),
            "scenery pallet[3] pallet_water.glb: loaded yes, entity made yes, visible yes, material swapped yes"
        );
        assert_eq!(
            entry_line("pallet", 3, "pallet_water.glb", true, Some(false), Some(2)),
            "scenery pallet[3] pallet_water.glb: loaded yes, entity made yes, visible no, material swapped no (2 meshes still plain)"
        );
        assert_eq!(
            entry_line("pallet", 0, "pallet_0.glb", false, None, None),
            "scenery pallet[0] pallet_0.glb: loaded no, entity made no, visible -, material swapped -"
        );
    }

    /// A scene held for its textures, or a mesh whose swap has not run, is not "loaded": it draws with the plain glTF material (the pond's sea
    /// missing, the hedge row bare). Both are the same state in the world: a glTF mesh with Let's Go extras and no `LgSeen`.
    #[test]
    fn a_mesh_waiting_for_its_lets_go_material_is_not_loaded() {
        assert_eq!(swap_waiting(std::iter::empty()), None, "nothing waits: loaded");
        assert_eq!(
            swap_waiting([Some("sea_com"), None].into_iter()).as_deref(),
            Some("2 meshes still to be given their Let's Go material (sea_com, a material)")
        );
        let mut app = App::new();
        let held = app.world_mut().spawn((MeshMaterial3d::<StandardMaterial>::default(), bevy::gltf::GltfMaterialExtras { value: "{}".into() }, bevy::gltf::GltfMaterialName("sea_com".into()))).id();
        let waiting = |app: &mut App| {
            app.world_mut()
                .run_system_once(|q: Query<Option<&bevy::gltf::GltfMaterialName>, (With<MeshMaterial3d<StandardMaterial>>, With<bevy::gltf::GltfMaterialExtras>, Without<letsgo_material::LgSeen>, Without<letsgo_material::LgUnswappable>)>| {
                    swap_waiting(q.iter().map(|n| n.map(|n| n.0.as_str())))
                })
                .unwrap()
        };
        assert!(waiting(&mut app).is_some_and(|l| l.contains("sea_com")), "a held scene's mesh: not loaded");
        app.world_mut().entity_mut(held).insert(letsgo_material::LgSeen);
        assert_eq!(waiting(&mut app), None, "swapped: loaded");
        app.world_mut().entity_mut(held).remove::<letsgo_material::LgSeen>().insert(letsgo_material::LgUnswappable);
        assert_eq!(waiting(&mut app), None, "a mesh that can never be swapped is named by the swap's own error, not waited for");
    }

    /// A world with a scene root of map `id` (index 0) holding one unswapped mesh (Let's Go extras, plain material, no marker), and one such mesh
    /// under a person's model that is no map's scene. `scene_visibility` is the scene's own (a scene held for its textures is hidden).
    fn world_with_unswapped(id: &str, scene_visibility: Visibility, material: Handle<StandardMaterial>) -> (App, Entity, Entity) {
        let mut app = App::new();
        let scene = app.world_mut().spawn((presentation::LetsGoScene(id.to_string(), 0), scene_visibility)).id();
        let part = |app: &mut App, parent: Entity, material: Handle<StandardMaterial>| {
            app.world_mut()
                .spawn((ChildOf(parent), MeshMaterial3d(material), bevy::gltf::GltfMaterialExtras { value: "{}".into() }, bevy::gltf::GltfMaterialName("hedge".into())))
                .id()
        };
        let mesh = part(&mut app, scene, material.clone());
        let person = app.world_mut().spawn_empty().id();
        part(&mut app, person, material);
        (app, scene, mesh)
    }

    fn owned_of(app: &mut App, drawn: &[(&str, usize)], failed: bool) -> HashMap<(String, usize), (Vec<Option<String>>, Vec<String>)> {
        let drawn: HashSet<(String, usize)> = drawn.iter().map(|(m, i)| (m.to_string(), *i)).collect();
        app.world_mut()
            .run_system_once(move |m: UnswappedMeshes, p: Query<&ChildOf>, o: Query<&presentation::LetsGoScene>| owned_unswapped(&m, &p, &o, &drawn, |_| failed))
            .unwrap()
    }

    /// A hidden unswapped mesh of a drawn map waits (a scene held hidden for its textures is what the shot waits for); one under a scene outside
    /// the drawn set, or under no map's scene (a person), does not.
    #[test]
    fn only_unswapped_meshes_of_drawn_scenes_hold_the_shot() {
        let (mut app, _scene, _mesh) = world_with_unswapped("pallet", Visibility::Hidden, Handle::default());
        let drawn = owned_of(&mut app, &[("pallet", 0)], false);
        assert_eq!(drawn.len(), 1, "only the drawn map's scene is counted, not the person's mesh");
        assert_eq!(drawn[&("pallet".to_string(), 0)].0, vec![Some("hedge".to_string())], "the hidden mesh of a drawn map waits");
        assert!(swap_waiting(drawn.values().flat_map(|(p, _)| p.iter().map(|n| n.as_deref()))).is_some_and(|l| l.contains("hedge")));
        let outside = owned_of(&mut app, &[("route1", 0)], false);
        assert!(outside.is_empty(), "a scene outside the drawn set does not hold the shot: {outside:?}");
    }

    /// A mesh whose glTF material failed to load can never be swapped: it is counted as failed at once, not waited for.
    #[test]
    fn a_mesh_whose_material_failed_to_load_is_failed_not_waiting() {
        let (mut app, _scene, _mesh) = world_with_unswapped("pallet", Visibility::Inherited, Handle::default());
        let owned = owned_of(&mut app, &[("pallet", 0)], true);
        let (plain, dead) = &owned[&("pallet".to_string(), 0)];
        assert!(plain.is_empty(), "not a wait");
        assert_eq!(dead, &vec!["hedge".to_string()], "named as failed");
    }

    /// tour-log: a made-up world. A node whose picture handle was dropped counts as a missing picture, one still on its way as loading; a child of a
    /// hidden parent counts as hidden by parent (its own flag is not Hidden); a shown node the view does not see counts as not in view; a node whose
    /// mesh or material asset is gone counts as such; a node under another map or hidden by its own flag is not counted.
    #[test]
    fn the_tour_log_counts_what_shown_nodes_lack() {
        use bevy::camera::visibility::RenderLayers;
        let dir = std::env::temp_dir().join("tour-log-counts-probe");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Cuboid::default()));
        let gone_mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::from(Cuboid::default()));
        app.world_mut().resource_mut::<Assets<Mesh>>().remove(&gone_mesh);
        let present = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
        let dropped = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
        app.world_mut().resource_mut::<Assets<Image>>().remove(&dropped);
        let loading: Handle<Image> = server.load("fx/loading-probe.png");
        let mut material = |tex: Handle<Image>| app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color_texture: Some(tex), ..default() });
        let (m_ok, m_dropped, m_loading) = (material(present), material(dropped), material(loading));
        let gone_material = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        app.world_mut().resource_mut::<Assets<StandardMaterial>>().remove(&gone_material);
        let root = |app: &mut App, map: &str, own: Visibility, inherited: InheritedVisibility| app.world_mut().spawn((presentation::LetsGoScene(map.to_string(), 0), own, inherited)).id();
        let node = |app: &mut App, parent: Entity, mesh: &Handle<Mesh>, m: &Handle<StandardMaterial>, own: Visibility, inherited: InheritedVisibility| {
            app.world_mut().spawn((ChildOf(parent), Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), own, inherited, ViewVisibility::default())).id()
        };
        let shown = root(&mut app, "pallet", Visibility::Inherited, InheritedVisibility::VISIBLE);
        let hidden_root = root(&mut app, "pallet", Visibility::Hidden, InheritedVisibility::HIDDEN);
        let other_map = root(&mut app, "route1", Visibility::Inherited, InheritedVisibility::VISIBLE);
        node(&mut app, shown, &mesh, &m_ok, Visibility::Inherited, InheritedVisibility::VISIBLE); // fine, only not in view (default view visibility)
        node(&mut app, shown, &mesh, &m_dropped, Visibility::Inherited, InheritedVisibility::VISIBLE); // dropped picture
        node(&mut app, shown, &mesh, &m_loading, Visibility::Inherited, InheritedVisibility::VISIBLE); // picture still loading
        node(&mut app, shown, &gone_mesh, &m_ok, Visibility::Inherited, InheritedVisibility::VISIBLE); // mesh asset gone
        node(&mut app, shown, &mesh, &gone_material, Visibility::Inherited, InheritedVisibility::VISIBLE); // material asset gone
        node(&mut app, hidden_root, &mesh, &m_ok, Visibility::Inherited, InheritedVisibility::HIDDEN); // child of a hidden parent
        node(&mut app, shown, &mesh, &m_ok, Visibility::Hidden, InheritedVisibility::HIDDEN); // own flag hidden: not counted here
        node(&mut app, other_map, &mesh, &m_dropped, Visibility::Inherited, InheritedVisibility::VISIBLE); // another map: not counted
        // A made zone's model and pieces are the place's scenery too: the line counted none of their meshes (BUG-7a1f75ef).
        let zone = app.world_mut().spawn((super::super::zone_scene::ZonePiece(presentation::map_tag("pallet")), Visibility::Inherited, InheritedVisibility::VISIBLE)).id();
        node(&mut app, zone, &mesh, &m_ok, Visibility::Inherited, InheritedVisibility::VISIBLE);
        let drawn: HashSet<String> = ["pallet".to_string()].into_iter().collect();
        let counts = app
            .world_mut()
            .run_system_once(move |nodes: TourNodes, p: Query<&ChildOf>, o: Query<&presentation::LetsGoScene>, z: Query<&super::super::zone_scene::ZonePiece>, mesh_assets: Res<Assets<Mesh>>, standard: Res<Assets<StandardMaterial>>, images: Res<Assets<Image>>, server: Res<AssetServer>| {
                tally(&node_facts(&nodes, &p, &o, &z, &drawn, &RenderLayers::default(), &mesh_assets, &standard, None, &images, &server, &|_| false), "Layer0".into())
            })
            .unwrap();
        // The hidden root has no Mesh3d; the parent of the sixth node is the hidden_root, whose own flag is Hidden but the NODE's own flag is Inherited.
        assert_eq!(counts.nodes, 7, "{counts:?}");
        assert_eq!(counts.meshes_missing, 1, "{counts:?}");
        assert_eq!(counts.materials_missing, 1, "{counts:?}");
        assert_eq!(counts.pictures_missing, 1, "a node with a dropped picture handle counts as missing: {counts:?}");
        assert_eq!(counts.pictures_loading, 1, "{counts:?}");
        assert_eq!(counts.pictures_failed, 0, "{counts:?}");
        assert_eq!(counts.hidden_by_parent, 1, "a child of a hidden parent counts as hidden by parent: {counts:?}");
        assert_eq!(counts.not_in_view, 6, "the six shown nodes the view does not see: {counts:?}");
        assert_eq!(counts.other_layers, 0, "{counts:?}");
        assert_eq!(
            tour_line("viridian-02", &counts),
            "tour-log: viridian-02 meshes missing 1, meshes not on the GPU 0, materials missing 1, pictures missing 1 loading 1 failed 0, hidden by parent 1, not in view 6 (nodes 7, camera layers Layer0, nodes on other layers 0)"
        );
    }

    /// The detector, without a window: a scenery node whose mesh the render world has no slice for (`off_gpu`) is found with its scene; a node whose mesh
    /// is on the GPU is not, and a node of a scene outside the drawn set is not counted. A mesh whose bytes are gone from the main world is the designed
    /// state of scenery and is NOT a finding.
    #[test]
    fn a_scenery_node_whose_mesh_has_no_gpu_copy_is_found_with_its_scene() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<Mesh>().init_asset::<StandardMaterial>();
        let (kept, no_slice, waiting) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            let mut held = Mesh::from(Cuboid::default());
            held.asset_usage = bevy::asset::RenderAssetUsages::MAIN_WORLD;
            (meshes.add(Mesh::from(Cuboid::default())), meshes.add(Mesh::from(Cuboid::default())), meshes.add(held))
        };
        let scene = |w: &mut bevy::ecs::world::World, map: &str, i: usize| w.spawn(presentation::LetsGoScene(map.to_string(), i)).id();
        let (a, b, outside) = (scene(app.world_mut(), "route22", 3), scene(app.world_mut(), "route22", 3), scene(app.world_mut(), "pallet", 0));
        let node = |w: &mut bevy::ecs::world::World, parent: Entity, h: &Handle<Mesh>| w.spawn((Mesh3d(h.clone()), ChildOf(parent))).id();
        node(app.world_mut(), a, &kept);
        node(app.world_mut(), b, &no_slice);
        node(app.world_mut(), b, &waiting);
        node(app.world_mut(), outside, &no_slice);
        // The render world's allocator holds no slice for `no_slice`; `waiting` is still for the main world only; `kept` is on the GPU.
        let missing: HashSet<AssetId<Mesh>> = [no_slice.id()].into_iter().collect();
        let found = app
            .world_mut()
            .run_system_once(move |meshes: Res<Assets<Mesh>>, q: Query<(Entity, &Mesh3d)>, parents: Query<&ChildOf>, owners: Query<&presentation::LetsGoScene>| {
                let nodes: Vec<(Entity, bool, bool)> = q.iter().filter(|(_, m)| off_gpu(m.0.id(), &missing, &meshes)).map(|(e, _)| (e, false, true)).collect();
                let drawn: HashSet<(String, usize)> = [("route22".to_string(), 3)].into_iter().collect();
                lost_by_scene(&nodes, &parents, &owners, &drawn)
            })
            .unwrap();
        assert_eq!(found.len(), 1, "only the drawn scene: {found:?}");
        assert_eq!(found[&("route22".to_string(), 3)], Lost { materials: 0, off_gpu: 2 });
        assert_eq!(mesh_nodes_line("route22", 3, "route22_3.glb", 66, 0, 2), "scenery route22[3] route22_3.glb: mesh nodes 66 shown, 0 not shown, 2 not on the GPU");
    }
}
