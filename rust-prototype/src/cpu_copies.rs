//! The scenery's meshes live on the GPU, not twice (the PC's memory blow-up of 2026-12-07: a ride smoke game took 9 to 13 GB).
//!
//! The glTF reader gives every mesh `RenderAssetUsages::default()` (MAIN_WORLD | RENDER_WORLD): the render world gets a copy for the GPU and
//! the main world keeps the vertex and index bytes for good, though nothing reads them after the entity's bounds are made (`calculate_bounds`
//! makes an entity's `Aabb` from the main world's mesh, once). The map scenes hold thousands of meshes, so those bytes were gigabytes.
//!
//! Here the mesh bytes go from the main world the frame after the bounds exist, for the meshes of the Let's Go scenery only (the people's
//! models read theirs: the eyes shift their picture coordinates, `models::set_eyes`). The bounds are kept by mesh so a scene that is spawned
//! again (its meshes are no longer in the main world for `calculate_bounds` to read) gives its entities the same box. The render world's copy
//! is untouched: the mesh is on the GPU as before, and goes when its last handle does (`AssetEvent::Unused`). A mesh that is not for the
//! render world yet (its `asset_usage` lacks `RENDER_WORLD`: held-map-set hands a scene file's meshes over a budget a frame) keeps its bytes
//! until it is, and lets them go the frame after.
use super::*;
use bevy::camera::primitives::Aabb;
use std::collections::HashMap;

/// The box of each scenery mesh whose bytes were let go, and what was let go.
#[derive(Resource, Default)]
pub(super) struct MeshBounds {
    by_mesh: HashMap<AssetId<Mesh>, Aabb>,
    /// Meshes whose entity got its box this frame: their bytes go next frame, after the render world's extract has taken its copy (a mesh that
    /// loaded this very frame is extracted at the frame's end, and a copy let go before that would never reach the GPU).
    due: Vec<AssetId<Mesh>>,
    /// Meshes whose entity has its box but that are not yet for the render world (`asset_usage` without `RENDER_WORLD`: a scene file's meshes
    /// wait to be handed over a budget a frame, held-map-set's `models::give_meshes`): their bytes are the only copy, so they stay until
    /// the mesh is for the render world, and go the frame after that.
    waiting: HashMap<AssetId<Mesh>, Aabb>,
    /// The meshes whose bytes this let go (`remove_untracked` returned them).
    let_go: std::collections::HashSet<AssetId<Mesh>>,
    /// `[mesh-gone]`: the meshes already named in the log as changed with no bytes in the main world, and the files already asked for again
    /// (once each: a second time only logs, so a file that keeps losing a mesh is not read in a loop).
    gone_said: std::collections::HashSet<AssetId<Mesh>>,
    pub reloaded: Vec<String>,
    /// `[mesh-usage]` lines (SEA-LOST-1221 s2): said in tool runs only (`GpuWatch { on }`).
    pub say_usage: bool,
    /// How many meshes were let go, and how many bytes (vertex + index) they held.
    pub released: usize,
    pub released_bytes: usize,
}

impl MeshBounds {
    /// A mesh whose bytes were let go (its handle still answers for the GPU's copy).
    pub fn released(&self, id: AssetId<Mesh>) -> bool {
        self.let_go.contains(&id)
    }
}

/// The scenery meshes the render world knows (a `RenderMesh`) that hold no slice in its mesh allocator: Bevy freed the GPU copy and put nothing back
/// (a mesh that changed in the frame its bytes went: vp-scene-not-drawn). Written each frame by a render-world system (`gpu_missing`), read by the main
/// world's scenery verdict and the picture tool.
#[derive(Resource, Clone, Default)]
pub(super) struct GpuMissing(pub std::sync::Arc<std::sync::Mutex<std::collections::HashSet<AssetId<Mesh>>>>);

/// Render world, after the allocator has allocated and freed: the ids of every `RenderMesh` with no vertex slice.
fn gpu_missing(
    allocator: Res<bevy::render::mesh::allocator::MeshAllocator>,
    meshes: Res<bevy::render::render_asset::RenderAssets<bevy::render::mesh::RenderMesh>>,
    out: Res<GpuMissing>,
) {
    // (a mesh with no vertices never gets a slice: Bevy's allocator skips a vertex buffer of size 0, so it is not a lost piece)
    let now: std::collections::HashSet<AssetId<Mesh>> = meshes.iter().filter(|(_, m)| m.vertex_count > 0).map(|(id, _)| id).filter(|id| allocator.mesh_vertex_slice(id).is_none()).collect();
    if let Ok(mut shared) = out.0.lock() {
        *shared = now;
    }
}

/// Render world, after the allocator has allocated and freed, in EVERY game (SEA-LOST-1221 change 2): keeps the set from what changed this frame only. An id the
/// extract lists as modified that has a `RenderMesh` and no slice is added; an id that has a slice, or no `RenderMesh` any more (removed), is dropped. No pass over all
/// the meshes: the set the main world reads (`bring_back`) is empty unless something is lost.
fn gpu_lost(
    allocator: Res<bevy::render::mesh::allocator::MeshAllocator>,
    meshes: Res<bevy::render::render_asset::RenderAssets<bevy::render::mesh::RenderMesh>>,
    extracted: Option<Res<bevy::render::render_asset::ExtractedAssets<bevy::render::mesh::RenderMesh>>>,
    out: Res<GpuMissing>,
) {
    let off = |id: &AssetId<Mesh>| meshes.get(*id).is_some_and(|m| m.vertex_count > 0) && allocator.mesh_vertex_slice(id).is_none();
    let Ok(mut set) = out.0.lock() else { return };
    set.retain(|id| off(id));
    for id in extracted.iter().flat_map(|x| x.modified.iter()) {
        if off(id) {
            set.insert(*id);
        }
    }
}

/// Puts the watcher in the render world and its shared set in both worlds (no render sub app, as in a test: nothing is watched). `full`: the tool runs (the picture
/// tool, the story bot, the smokes: `qa`) read every render mesh each frame; a player's game keeps the set from the changed ids only (`gpu_lost`).
fn watch_gpu(app: &mut App, full: bool) {
    use bevy::render::{Render, RenderApp, RenderSystems};
    let shared = GpuMissing::default();
    app.insert_resource(shared.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        if full {
            render.insert_resource(shared).add_systems(Render, gpu_missing.in_set(RenderSystems::Prepare));
        } else {
            render.insert_resource(shared).add_systems(Render, gpu_lost.in_set(RenderSystems::Prepare));
        }
    }
}

/// The plugin that does `watch_gpu`, in every game; `on` (a tool or test run) is the full scan and the `[mesh-usage]` lines: added after the render plugins, so the render sub app is there.
pub(super) struct GpuWatch {
    pub on: bool,
}
impl Plugin for GpuWatch {
    fn build(&self, _app: &mut App) {}
    fn finish(&self, app: &mut App) {
        watch_gpu(app, self.on);
        if self.on {
            app.init_resource::<MeshBounds>();
            app.world_mut().resource_mut::<MeshBounds>().say_usage = true;
        }
    }
}

/// A scenery mesh a drawn map uses that holds no slice on the card (`bring_back`).
#[derive(Debug, Clone)]
pub(super) struct Lost {
    pub id: AssetId<Mesh>,
    pub file: String,
    pub map: String,
    pub frames: u32,
    pub bytes: bool,
    pub waiting: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Back {
    HandOver(AssetId<Mesh>),
    Reload(String),
    Error(String),
}
/// The hand-over of the scene files' meshes (`models::collect_meshes`, `bring_back`, `models::give_meshes`, in that order), in every game and in the tests that
/// run the game's own setup (main.rs adds it where it added the two systems).
pub(super) struct HandOver;
impl Plugin for HandOver {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::models::MeshHandover>()
            .add_systems(Update, (crate::models::collect_meshes, bring_back, crate::models::give_meshes).chain().after(presentation::keep_scenes));
    }
}

/// Frames a mesh has had no slice on the card before `bring_back` acts (a normal hand-over step is shorter, and `waiting` covers the usual case).
pub(super) const BACK_AFTER: u32 = 30;

/// What to do for the meshes of drawn maps that hold no slice on the card (SEA-LOST-1221 change 3): one with its bytes in the main world is handed over; one with
/// none has its file read again, once a file for each call and twice at most (`tried`, by file), then the error line, then nothing. A mesh under `BACK_AFTER`
/// frames, one of a map not drawn, or one the hand-over still waits for, is left.
pub(super) fn back_plan(lost: &[Lost], drawn: &[String], tried: &mut HashMap<String, u8>) -> Vec<Back> {
    let mut out = Vec::new();
    let mut filed: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for l in lost {
        if l.frames < BACK_AFTER || l.waiting || !drawn.contains(&l.map) {
            continue;
        }
        if l.bytes {
            // two hand-overs of one mesh at most, then the error line once: a mesh that never takes a slice is not handed over for ever
            let n = tried.entry(format!("{}#{:?}", l.file, l.id)).or_insert(0);
            match *n {
                0 | 1 => out.push(Back::HandOver(l.id)),
                2 => out.push(Back::Error(l.file.clone())),
                _ => continue,
            }
            *n += 1;
            continue;
        }
        if !filed.insert(l.file.as_str()) {
            continue;
        }
        let n = tried.entry(l.file.clone()).or_insert(0);
        match *n {
            0 | 1 => out.push(Back::Reload(l.file.clone())),
            2 => out.push(Back::Error(l.file.clone())),
            _ => continue,
        }
        *n += 1;
    }
    out
}

/// Main world, Update before `give_meshes`: brings back a scenery mesh of a drawn map that has no slice on the card (`GpuMissing`) for `BACK_AFTER` frames: handed
/// over when its bytes are there, else its file read again (`back_plan`). Costs a frame the lock of a set that is empty unless something is lost.
pub(super) fn bring_back(
    missing: Option<Res<GpuMissing>>,
    server: Res<AssetServer>,
    scenery: Res<crate::models::Scenery>,
    held: Res<crate::models::SceneResidency>,
    hand: Res<crate::models::MeshHandover>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut frames: Local<HashMap<AssetId<Mesh>, u32>>,
    mut tried: Local<HashMap<String, u8>>,
    mut owner: Local<HashMap<String, String>>,
) {
    use bevy::asset::RenderAssetUsages;
    let Some(missing) = missing else { return };
    let set: Vec<AssetId<Mesh>> = missing.0.lock().map(|s| s.iter().copied().collect()).unwrap_or_default();
    frames.retain(|id, _| set.contains(id));
    if set.is_empty() {
        return;
    }
    if owner.is_empty() {
        *owner = scenery.scenes.iter().flat_map(|(m, files)| files.iter().map(move |f| (f.replace('\\', "/"), m.clone()))).collect();
    }
    tried.retain(|f, _| owner.get(f.split('#').next().unwrap_or(f)).is_some_and(|m| held.now.contains(m)));
    let mut lost = Vec::new();
    for id in set {
        let n = frames.entry(id).or_insert(0);
        *n += 1;
        let Some(file) = server.get_path(id).map(|p| p.without_label().path().to_string_lossy().replace('\\', "/")) else { continue };
        let Some(map) = owner.get(&file) else { continue };
        lost.push(Lost { id, file, map: map.clone(), frames: *n, bytes: meshes.get(id).is_some(), waiting: hand.waiting.iter().any(|(w, _, _)| *w == id) });
    }
    lost.sort_by(|a, b| (a.file.as_str(), a.frames).cmp(&(b.file.as_str(), b.frames)));
    let t = crate::stutter_smoke::seconds();
    for act in back_plan(&lost, &held.now, &mut tried) {
        match act {
            Back::HandOver(id) => {
                if let Some(mesh) = meshes.get_mut(id) {
                    mesh.asset_usage = RenderAssetUsages::default();
                }
                frames.insert(id, 0);
                eprintln!("[mesh-back] t={t:.3} {id:?} has no slice on the GPU: handed over again");
            }
            Back::Reload(file) => {
                for l in lost.iter().filter(|l| l.file == file) {
                    frames.insert(l.id, 0);
                }
                eprintln!("[mesh-back] t={t:.3} {file}: a mesh with no slice on the GPU and no bytes: the file is read again");
                server.reload(file);
            }
            Back::Error(file) => eprintln!("[mesh-back] ERROR {file}: still not on the GPU"),
        }
    }
}


/// Whether `entity` is part of a Let's Go scene (it or an ancestor carries the scene's mark).
fn in_scenery(entity: Entity, parents: &Query<&ChildOf>, scenes: &Query<(), With<presentation::LetsGoScene>>) -> bool {
    let mut at = entity;
    // A scene's parts stand a few levels under its root; the walk ends at a root.
    loop {
        if scenes.contains(at) {
            return true;
        }
        match parents.get(at) {
            Ok(parent) => at = parent.parent(),
            Err(_) => return false,
        }
    }
}

/// Lets go of the main world's bytes of each scenery mesh whose entity just got its box, remembering the box. Per mesh, not per entity: a mesh
/// that any entity outside the scenery also uses (a person's model reads its bytes, `models::set_eyes`) keeps them.
pub(super) fn release(
    new: Query<(Entity, &Mesh3d, &Aabb), Added<Aabb>>,
    every: Query<(Entity, &Mesh3d)>,
    parents: Query<&ChildOf>,
    scenes: Query<(), With<presentation::LetsGoScene>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut kept: ResMut<MeshBounds>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    server: Res<AssetServer>,
    hand: Option<Res<crate::models::MeshHandover>>,
) {
    // The meshes this frame's extract reads as new or changed (this runs after the asset events are sent): Bevy frees the render world's copy of
    // every `Modified` id (MeshAllocator::free_meshes) and puts back only what it can extract, so a mesh that changed this frame keeps its bytes
    // for this extract and goes on a quiet frame (a mesh whose bytes went in the frame it changed was never drawn again: vp-scene-not-drawn).
    let mut changed: std::collections::HashSet<AssetId<Mesh>> = std::collections::HashSet::new();
    let mut modified: Vec<AssetId<Mesh>> = Vec::new();
    let mut again: Vec<AssetId<Mesh>> = Vec::new();
    let waiting_for = |id: AssetId<Mesh>| hand.as_ref().is_some_and(|h| h.waiting.iter().any(|(w, _, _)| *w == id));
    for e in events.read() {
        let (kind, id) = match e {
            AssetEvent::Added { id } => {
                changed.insert(*id);
                ("Added", *id)
            }
            AssetEvent::Modified { id } => {
                changed.insert(*id);
                modified.push(*id);
                ("Modified", *id)
            }
            _ => continue,
        };
        let value = meshes.get(id);
        // SEA-LOST-1221 change 4: bytes put back for both worlds (a file read again, or the hand-over of a copy that landed over a mesh) go again on the next
        // quiet frame, as the first ones did.
        if kept.let_go.contains(&id) && value.is_some_and(for_render_world) {
            again.push(id);
        }
        if kept.say_usage && kind == "Modified" && value.is_none_or(|m| !for_render_world(m)) {
            if let Some(path) = server.get_path(id).filter(|p| p.to_string().contains(".glb#")) {
                eprintln!("[mesh-usage] t={:.3} {path} {kind}: value {}, in the hand-over list {}", crate::stutter_smoke::seconds(),
                    if value.is_none() { "absent" } else { "main world only" }, if waiting_for(id) { "yes" } else { "no" });
            }
        }
    }
    for id in again {
        if kept.let_go.remove(&id) && !kept.due.contains(&id) {
            kept.due.push(id);
        }
    }
    // The meshes due from the frame before: the extract between the two frames has taken the render world's copy.
    if !kept.due.is_empty() {
        let outside: std::collections::HashSet<AssetId<Mesh>> =
            every.iter().filter(|(e, _)| !in_scenery(*e, &parents, &scenes)).map(|(_, m)| m.0.id()).collect();
        let mut later: Vec<AssetId<Mesh>> = Vec::new();
        for id in std::mem::take(&mut kept.due) {
            if changed.contains(&id) {
                later.push(id);
                continue;
            }
            if outside.contains(&id) {
                // Shared with something that reads it: its bytes stay and nothing is restored for it.
                kept.by_mesh.remove(&id);
                continue;
            }
            if let Some(gone) = meshes.remove_untracked(id) {
                kept.let_go.insert(id);
                kept.released += 1;
                kept.released_bytes += gone.get_vertex_buffer_size() + gone.get_index_buffer_bytes().map_or(0, <[u8]>::len);
            }
        }
        kept.due.extend(later);
    }
    // A change for a mesh that has no bytes in the main world: the state in which Bevy frees its GPU copy and has nothing to put back. The rule
    // above should leave none; if one is met the file is read again (once), which puts every mesh of it back with bytes, and it is said.
    for id in modified {
        // (change 4: not only a mesh with no bytes: a value that is there but for the main world only, that no hand-over waits for, is the same loss)
        if !kept.let_go.contains(&id) || meshes.get(id).is_some_and(|m| for_render_world(m) || waiting_for(id)) {
            continue;
        }
        let path = server.get_path(id).map(|p| p.without_label().to_string());
        if let Some((line, ask)) = gone_line(&mut kept, id, path.as_deref()) {
            eprintln!("{line}");
            if let (true, Some(file)) = (ask, path) {
                server.reload(file);
            }
        }
    }
    // The meshes that waited and are now for the render world: the extract that ends this frame takes their copy.
    if !kept.waiting.is_empty() {
        let kept = &mut *kept;
        kept.waiting.retain(|id, aabb| match meshes.get(*id) {
            // Gone from the main world without this (its last handle dropped, or made for the render world only, which the extract takes
            // out): its box is kept for an entity of it spawned again, as for the ones let go here.
            None => {
                kept.by_mesh.insert(*id, *aabb);
                false
            }
            Some(m) if for_render_world(m) => {
                kept.by_mesh.insert(*id, *aabb);
                kept.due.push(*id);
                false
            }
            Some(_) => true,
        });
    }
    for (entity, mesh, aabb) in &new {
        let id = mesh.0.id();
        // Another entity of the same mesh that has no box yet is given it by `restore`, not by the bytes.
        if kept.by_mesh.contains_key(&id) || kept.waiting.contains_key(&id) || !in_scenery(entity, &parents, &scenes) {
            continue;
        }
        if meshes.get(id).is_some_and(for_render_world) {
            kept.by_mesh.insert(id, *aabb);
            kept.due.push(id);
        } else {
            kept.waiting.insert(id, *aabb);
        }
    }
}
/// The `[mesh-gone]` line for mesh `id` (changed with no bytes in the main world), once per mesh; the file is noted in `reloaded` the first time only
/// (the caller asks the asset server to read it again then), a second mesh of the same file only logs. The bool: ask for the file now. None when `id` was said already.
fn gone_line(kept: &mut MeshBounds, id: AssetId<Mesh>, path: Option<&str>) -> Option<(String, bool)> {
    if !kept.gone_said.insert(id) {
        return None;
    }
    let file = path.unwrap_or("(no file)");
    let ask = path.is_some() && !kept.reloaded.iter().any(|f| f == file);
    if ask {
        kept.reloaded.push(file.to_string());
    }
    Some((format!("[mesh-gone] {id:?} ({file}) changed with no bytes in the main world: {}", if ask { "its file is read again" } else { "its file was read again already" }), ask))
}
/// Whether the render world takes a copy of the mesh (its bytes in the main world are then not the only ones).
fn for_render_world(mesh: &Mesh) -> bool {
    mesh.asset_usage.contains(bevy::asset::RenderAssetUsages::RENDER_WORLD)
}
/// An entity of a mesh whose bytes were let go gets the mesh's box (`calculate_bounds` has nothing to read for it).
pub(super) fn restore(mut c: Commands, kept: Res<MeshBounds>, boxless: Query<(Entity, &Mesh3d), Without<Aabb>>) {
    if kept.by_mesh.is_empty() {
        return;
    }
    for (entity, mesh) in &boxless {
        if let Some(aabb) = kept.by_mesh.get(&mesh.0.id()) {
            c.entity(entity).try_insert(*aabb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> Mesh {
        Mesh::from(Rectangle::new(2., 2.))
    }

    /// A scenery mesh's bytes go from the main world once its entity has its box, the entity keeps the box, and a later entity of the same mesh
    /// is given the same box without the bytes; a mesh outside the scenery keeps its bytes.
    #[test]
    fn scenery_meshes_are_let_go_after_their_box_and_later_entities_get_the_box() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default()).init_asset::<Mesh>().init_resource::<MeshBounds>();
        // (where the game runs them: PostUpdate after the asset events are sent, so `release` reads this frame's events as the extract will)
        app.add_systems(PostUpdate, (bevy::camera::visibility::calculate_bounds, release, restore).chain().after(bevy::asset::AssetEventSystems));
        let scenery = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let person = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("pallet".into(), 0)).id();
        let part = app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root))).id();
        let body = app.world_mut().spawn(Mesh3d(person.clone())).id();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_some(), "the bytes stay the frame the box is made: the extract has not taken its copy yet");
        app.update();
        let meshes = app.world().resource::<Assets<Mesh>>();
        assert!(meshes.get(&scenery).is_none(), "the scenery mesh's bytes are let go");
        assert!(meshes.get(&person).is_some(), "a person's mesh keeps its bytes (the eyes read them)");
        let boxed = *app.world().get::<Aabb>(part).expect("the part has its box");
        assert!(app.world().get::<Aabb>(body).is_some());
        assert!(app.world().resource::<MeshBounds>().released(scenery.id()) && app.world().resource::<MeshBounds>().released == 1);
        // A mesh a scenery part and a person share keeps its bytes (the person's eyes read them), though the part got its box first.
        let shared = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        app.world_mut().spawn((Mesh3d(shared.clone()), ChildOf(root)));
        app.world_mut().spawn(Mesh3d(shared.clone()));
        app.update();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&shared).is_some(), "a mesh shared with an entity outside the scenery keeps its bytes");
        assert!(!app.world().resource::<MeshBounds>().released(shared.id()));
        // A scene spawned again: its part has no bytes to make a box from, and gets the one kept.
        let again = app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root))).id();
        app.update();
        assert_eq!(*app.world().get::<Aabb>(again).expect("the box is restored"), boxed);
    }

    /// A main world with Bevy's own mesh extract (`RenderAssetPlugin<RenderMesh>`) on a real render sub app, and `release` / `restore` where the
    /// game runs them (PostUpdate, after the bounds and after the asset events are sent, main.rs).
    fn with_render_world() -> App {
        with_render_world_at(None)
    }
    /// (`folder`: the asset server reads its files from there, for a test whose mesh comes from a file)
    fn with_render_world_at(folder: Option<&std::path::Path>) -> App {
        use bevy::app::SubApp;
        use bevy::render::{mesh::RenderMesh, render_asset::RenderAssetPlugin, ExtractSchedule, RenderApp};
        let mut app = App::new();
        if folder.is_some() {
            app.add_plugins(bevy::app::TaskPoolPlugin::default());
        }
        app.add_plugins(AssetPlugin { file_path: folder.map_or_else(|| AssetPlugin::default().file_path, |f| f.to_string_lossy().into()), ..default() }).init_asset::<Mesh>().init_resource::<MeshBounds>();
        app.add_systems(PostUpdate, (bevy::camera::visibility::calculate_bounds, release, restore).chain().after(bevy::asset::AssetEventSystems));
        let mut render = SubApp::new();
        render.add_schedule(Schedule::new(ExtractSchedule));
        app.insert_sub_app(RenderApp, render);
        app.add_plugins(RenderAssetPlugin::<RenderMesh>::default());
        app
    }
    /// What `RenderPlugin`'s extract does (bevy_render 0.17.3 lib.rs 457-469): the main world goes into the render world as `MainWorld`, the
    /// extract schedule runs, and the world comes back. `MainWorld`'s field is private, so the world is swapped in through its DerefMut.
    fn extract(app: &mut App) {
        use bevy::render::{ExtractSchedule, MainWorld, RenderApp};
        let mut main = std::mem::take(app.world_mut());
        let render = app.sub_app_mut(RenderApp);
        let mut slot = MainWorld::default();
        std::mem::swap(&mut *slot, &mut main);
        render.world_mut().insert_resource(slot);
        render.world_mut().run_schedule(ExtractSchedule);
        let mut slot = render.world_mut().remove_resource::<MainWorld>().expect("the extract leaves MainWorld in the render world");
        std::mem::swap(&mut *slot, &mut main);
        *app.world_mut() = main;
    }
    /// The meshes the last extract took for the render world, with their vertex bytes.
    fn taken(app: &App) -> Vec<(AssetId<Mesh>, usize)> {
        use bevy::render::{mesh::RenderMesh, render_asset::ExtractedAssets, RenderApp};
        app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>().extracted.iter().map(|(id, m)| (*id, m.get_vertex_buffer_size())).collect()
    }

    /// A scenery mesh for the main world only (held-map-set: not handed to the render world yet) is not extracted and keeps its bytes, the only
    /// copy, frame after frame; the frame it is for the render world too, the extract that ends that frame takes it whole while the main world
    /// still holds it, and the frame after the bytes go (Bevy's own extract, as `a_released_meshs_copy_reaches_the_render_world_first`).
    #[test]
    fn a_mesh_not_yet_for_the_render_world_keeps_its_bytes_until_it_is() {
        use bevy::asset::RenderAssetUsages;
        let mut app = with_render_world();
        let mut held = quad();
        held.asset_usage = RenderAssetUsages::MAIN_WORLD;
        let bytes = held.get_vertex_buffer_size();
        assert!(bytes > 0);
        let held = app.world_mut().resource_mut::<Assets<Mesh>>().add(held);
        let root = app.world_mut().spawn(presentation::LetsGoScene("route1".into(), 0)).id();
        let part = app.world_mut().spawn((Mesh3d(held.clone()), ChildOf(root))).id();
        // The frame it arrives in: its box is made from the bytes; the render world takes nothing.
        app.update();
        extract(&mut app);
        assert!(app.world().get::<Aabb>(part).is_some(), "the part has its box");
        assert_eq!(taken(&app), Vec::<(AssetId<Mesh>, usize)>::new(), "a mesh for the main world only is not extracted");
        // The next frame: it still waits, so its bytes stay.
        app.update();
        extract(&mut app);
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_some(), "the only copy of the bytes stays while the mesh waits");
        assert!(!app.world().resource::<MeshBounds>().released(held.id()) && app.world().resource::<MeshBounds>().released == 0);
        // Handed over (as models::give_meshes does, in Update): for both worlds. The extract that ends this frame takes it whole.
        app.world_mut().resource_mut::<Assets<Mesh>>().get_mut(&held).unwrap().asset_usage = RenderAssetUsages::default();
        app.update();
        extract(&mut app);
        assert_eq!(taken(&app), vec![(held.id(), bytes)], "the render world took the mesh whole at the extract of the frame it was handed over");
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_some(), "the main world still held it then");
        // The frame after, the main world's bytes go.
        app.update();
        extract(&mut app);
        assert!(app.world().resource::<Assets<Mesh>>().get(&held).is_none(), "the frame after, they go");
        assert!(app.world().resource::<MeshBounds>().released(held.id()) && app.world().resource::<MeshBounds>().released == 1);
    }

    /// The render world takes its copy of a scenery mesh at the extract that ends the frame the mesh arrived in; the main world lets go of the
    /// bytes a frame after that, so the GPU's copy is whole (Bevy's own `RenderAssetPlugin` extract, run on a real sub app and main world).
    #[test]
    fn a_released_meshs_copy_reaches_the_render_world_first() {
        use bevy::render::{mesh::RenderMesh, render_asset::ExtractedAssets, RenderApp};
        let mut app = with_render_world();
        let scenery = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let bytes = app.world().resource::<Assets<Mesh>>().get(&scenery).unwrap().get_vertex_buffer_size();
        assert!(bytes > 0);
        let root = app.world_mut().spawn(presentation::LetsGoScene("pallet".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(scenery.clone()), ChildOf(root)));
        // The frame the mesh arrived in: its box is made, and the extract that ends the frame takes the whole copy.
        app.update();
        extract(&mut app);
        assert_eq!(taken(&app), vec![(scenery.id(), bytes)], "the render world took the mesh whole at the extract of its first frame");
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_some(), "the main world still held it then");
        // The next frame lets the main world's bytes go; nothing is extracted for that (Removed is not Unused) and the render world keeps its copy.
        app.update();
        extract(&mut app);
        assert!(app.world().resource::<Assets<Mesh>>().get(&scenery).is_none(), "the main world let the bytes go");
        let second = app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>();
        assert!(second.extracted.is_empty() && second.removed.is_empty(), "the release is no removal for the render world: {:?}", second.removed);
    }

    /// A scenery mesh that changes in the frame its bytes are due to go is still given to the render world: Bevy frees the GPU copy of every id in
    /// `ExtractedAssets::modified` (MeshAllocator::free_meshes), so every such id must also be in `extracted`.
    fn changed_in_the_frame_the_bytes_go(change: impl Fn(&mut App, &Handle<Mesh>)) {
        use bevy::render::{mesh::RenderMesh, render_asset::ExtractedAssets, RenderApp};
        let mut app = with_render_world();
        let cliff = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("route22".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(cliff.clone()), ChildOf(root)));
        app.update(); // the box is made, the mesh is due
        extract(&mut app); // the render world takes the first copy
        // What side_uv_cliffs, plain_broadleaf_trees, give_meshes, settle and a second read of the file do, in Update of the next frame:
        change(&mut app, &cliff);
        app.update();
        extract(&mut app);
        let x = app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>();
        let taken: Vec<_> = x.extracted.iter().map(|(id, _)| *id).collect();
        assert!(!x.modified.is_empty(), "the change reached the extract");
        for id in &x.modified {
            assert!(taken.contains(id), "{id:?} changed and was not extracted: Bevy frees its GPU copy and the piece is never drawn again");
        }
        // The quiet frame after, the bytes go as before.
        app.update();
        extract(&mut app);
        assert!(app.world().resource::<Assets<Mesh>>().get(&cliff).is_none() && app.world().resource::<MeshBounds>().released(cliff.id()));
    }

    #[test]
    fn a_mesh_changed_in_the_frame_its_bytes_go_still_reaches_the_render_world() {
        changed_in_the_frame_the_bytes_go(|app, cliff| {
            app.world_mut().resource_mut::<Assets<Mesh>>().get_mut(cliff).expect("the bytes are still there in Update").insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.5f32, 0.5]; 4]);
        });
    }

    /// The same for a file read a second time: the asset server puts the mesh back under the same id (`Assets::insert`: Modified).
    #[test]
    fn a_mesh_put_back_by_a_second_read_in_the_frame_its_bytes_go_still_reaches_the_render_world() {
        changed_in_the_frame_the_bytes_go(|app, cliff| {
            app.world_mut().resource_mut::<Assets<Mesh>>().insert(cliff.id(), quad()).expect("insert");
        });
    }

    /// A change for a mesh that has no bytes in the main world is named once and its file asked for again once; a second mesh of that file only logs.
    #[test]
    fn a_change_for_a_mesh_with_no_bytes_is_named_once_and_its_file_asked_for_once() {
        let mut kept = MeshBounds::default();
        let mut store = Assets::<Mesh>::default();
        let (ha, hb) = (store.reserve_handle(), store.reserve_handle());
        let (a, b) = (ha.id(), hb.id());
        let first = gone_line(&mut kept, a, Some("letsgo/route22_1.glb")).expect("said");
        assert!(first.1 && first.0.starts_with("[mesh-gone]") && first.0.contains("route22_1.glb") && first.0.ends_with("its file is read again"), "{first:?}");
        assert!(gone_line(&mut kept, a, Some("letsgo/route22_1.glb")).is_none(), "one mesh is named once");
        let second = gone_line(&mut kept, b, Some("letsgo/route22_1.glb")).expect("said");
        assert!(!second.1 && second.0.ends_with("its file was read again already"), "{second:?}");
        assert_eq!(kept.reloaded, vec!["letsgo/route22_1.glb".to_string()]);
        // In the system: a Modified sent for an id let go, with no bytes, reaches the line.
        let mut app = with_render_world();
        let cliff = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("route22".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(cliff.clone()), ChildOf(root)));
        app.update();
        app.update();
        app.update();
        assert!(app.world().resource::<MeshBounds>().released(cliff.id()));
        app.world_mut().write_message(AssetEvent::<Mesh>::Modified { id: cliff.id() });
        app.update();
        assert!(app.world().resource::<MeshBounds>().gone_said.contains(&cliff.id()), "the change for a mesh with no bytes is met");
    }

    /// A player's game and a tool run both have the shared set in both worlds (SEA-LOST-1221 change 2); the tool run alone reads every render mesh each frame
    /// and says `[mesh-usage]`.
    #[test]
    fn the_gpu_watch_is_in_every_game_and_a_tool_run_scans_all() {
        use bevy::render::RenderApp;
        let mut off = with_render_world();
        GpuWatch { on: false }.finish(&mut off);
        let (main_off, render_off) = (off.world().get_resource::<GpuMissing>().expect("main"), off.sub_app(RenderApp).world().get_resource::<GpuMissing>().expect("render"));
        assert!(std::sync::Arc::ptr_eq(&main_off.0, &render_off.0), "a player's game watches too, by the changed ids");
        assert!(!off.world().resource::<MeshBounds>().say_usage, "and says no [mesh-usage] line");
        let mut on = with_render_world();
        GpuWatch { on: true }.finish(&mut on);
        let (main, render) = (on.world().get_resource::<GpuMissing>().expect("main"), on.sub_app(RenderApp).world().get_resource::<GpuMissing>().expect("render"));
        assert!(std::sync::Arc::ptr_eq(&main.0, &render.0), "one set, both worlds");
        assert!(on.world().resource::<MeshBounds>().say_usage);
    }

    /// Row mesh-never-uploaded (SEA-LOST-1221, change 1): a file read again puts a main-world-only copy over a mesh that is on the card (its bytes still in the main
    /// world: `Modified`). Bevy frees the card's copy of every `modified` id and takes back only what it extracts, so every such id must be extracted again. The
    /// app runs the two systems of the hand-over as the game does (Update), the extract, and a scene file's mesh read for the main world only.
    #[test]
    fn a_main_world_copy_over_a_mesh_on_the_gpu_is_extracted_again() {
        use bevy::render::{mesh::RenderMesh, render_asset::ExtractedAssets, RenderApp};
        use bevy::asset::RenderAssetUsages;
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-gpu-again-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("a.glb"), b"x").expect("file");
        let mut app = with_render_world_at(Some(&dir));
        app.register_asset_loader(crate::models::mesh_handover_tests::OneMesh)
            .init_resource::<crate::models::MeshHandover>()
            .init_resource::<crate::gpu_uploads::GpuUploads>()
            .insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(usize::MAX))
            .insert_resource(crate::models::SceneResidency { for_map: "pallet".into(), now: vec!["pallet".into()], ..default() })
            .insert_resource({
                let mut scenery = crate::models::Scenery::default();
                scenery.scenes = HashMap::from([("pallet".to_string(), vec!["a.glb".to_string()])]);
                scenery
            })
            .add_systems(Update, (crate::models::collect_meshes, crate::models::give_meshes).chain());
        let handle: Handle<Mesh> = app.world().resource::<AssetServer>().load("a.glb");
        let root = app.world_mut().spawn(presentation::LetsGoScene("pallet".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(handle.clone()), ChildOf(root)));
        // (the read of the file ends by itself; then the mesh is handed over and extracted in the frame it lands)
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            app.update();
            extract(&mut app);
            if taken(&app).iter().any(|(id, _)| *id == handle.id()) {
                break;
            }
            assert!(std::time::Instant::now() < until, "the mesh was never extracted: {:?}", app.world().resource::<AssetServer>().load_state(&handle));
        }
        assert!(app.world().resource::<Assets<Mesh>>().get(&handle).is_some(), "the main world still holds the bytes the frame the card took them");
        // The file is read again: the main-world-only copy lands over it while the bytes are still there.
        let mut copy = quad();
        copy.asset_usage = RenderAssetUsages::MAIN_WORLD;
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(&handle, copy).expect("insert");
        let mut seen = false;
        for _ in 0..3 {
            app.update();
            extract(&mut app);
            let x = app.sub_app(RenderApp).world().resource::<ExtractedAssets<RenderMesh>>();
            let taken: Vec<_> = x.extracted.iter().map(|(id, _)| *id).collect();
            for id in &x.modified {
                seen = true;
                assert!(taken.contains(id), "{id:?} changed and was not extracted: Bevy frees its GPU copy and nothing puts it back");
            }
        }
        assert!(seen, "the copy over it reached the extract as a change");
    }

    /// SEA-LOST-1221 change 4: a change to a main-world-only value of a mesh whose bytes were let go, that no hand-over waits for, is named (`[mesh-gone]`).
    #[test]
    fn a_change_to_a_main_world_only_value_is_named() {
        use bevy::asset::RenderAssetUsages;
        let mut app = with_render_world();
        let cliff = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("route11".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(cliff.clone()), ChildOf(root)));
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<MeshBounds>().released(cliff.id()));
        let mut copy = quad();
        copy.asset_usage = RenderAssetUsages::MAIN_WORLD;
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(&cliff, copy).expect("insert");
        // (a slot with no value takes the copy as `Added`; the loss is the `Modified` that follows a second put over it, which Bevy answers by freeing the card's copy)
        app.world_mut().write_message(AssetEvent::<Mesh>::Modified { id: cliff.id() });
        app.update();
        assert!(app.world().resource::<MeshBounds>().gone_said.contains(&cliff.id()), "a main-world-only copy over a mesh that was let go is met");
    }

    /// SEA-LOST-1221 change 4: a file read again puts the bytes of a let-go mesh back for both worlds (`Added`); they go again on the next quiet frame.
    #[test]
    fn the_bytes_of_a_file_read_again_go_again() {
        let mut app = with_render_world();
        let cliff = app.world_mut().resource_mut::<Assets<Mesh>>().add(quad());
        let root = app.world_mut().spawn(presentation::LetsGoScene("route11".into(), 0)).id();
        app.world_mut().spawn((Mesh3d(cliff.clone()), ChildOf(root)));
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<MeshBounds>().released(cliff.id()) && app.world().resource::<Assets<Mesh>>().get(&cliff).is_none());
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(&cliff, quad()).expect("insert");
        app.update();
        app.update();
        app.update();
        assert!(app.world().resource::<Assets<Mesh>>().get(&cliff).is_none(), "the bytes of the copy that came back are let go again");
    }

    fn lost(id: AssetId<Mesh>, file: &str, map: &str, frames: u32, bytes: bool) -> Lost {
        Lost { id, file: file.into(), map: map.into(), frames, bytes, waiting: false }
    }

    /// SEA-LOST-1221 change 3, `back_plan` alone: a mesh a drawn map uses that has had no slice on the card for 30 frames is handed over when its bytes are in the
    /// main world, else its file is read again, once a file and twice at most, then an error line; a map not drawn, a mesh under 30 frames or one that waits for
    /// the hand-over is left.
    #[test]
    fn a_wanted_mesh_off_the_gpu_is_handed_over_or_its_file_read_once() {
        let mut store = Assets::<Mesh>::default();
        let (a, b) = (store.reserve_handle().id(), store.reserve_handle().id());
        let drawn = vec!["route11".to_string()];
        let mut tried = HashMap::new();
        // Bytes there: handed over, twice at most for one mesh, then the error line once, then nothing (a mesh that never takes a slice).
        let there = [lost(a, "letsgo/route11_4.glb", "route11", 30, true)];
        assert_eq!(back_plan(&there, &drawn, &mut tried), vec![Back::HandOver(a)]);
        assert_eq!(back_plan(&there, &drawn, &mut tried), vec![Back::HandOver(a)]);
        assert_eq!(back_plan(&there, &drawn, &mut tried), vec![Back::Error("letsgo/route11_4.glb".into())]);
        assert_eq!(back_plan(&there, &drawn, &mut tried), Vec::<Back>::new());
        tried.clear();
        // Bytes gone: the file is read again once for both of its meshes.
        let both = [lost(a, "letsgo/route11_4.glb", "route11", 30, false), lost(b, "letsgo/route11_4.glb", "route11", 31, false)];
        assert_eq!(back_plan(&both, &drawn, &mut tried), vec![Back::Reload("letsgo/route11_4.glb".into())]);
        // The second try (a holding later still lost), then the error, then nothing.
        assert_eq!(back_plan(&both, &drawn, &mut tried), vec![Back::Reload("letsgo/route11_4.glb".into())]);
        assert_eq!(back_plan(&both, &drawn, &mut tried), vec![Back::Error("letsgo/route11_4.glb".into())]);
        assert_eq!(back_plan(&both, &drawn, &mut tried), Vec::<Back>::new());
        // Not yet 30 frames, a map not drawn, a mesh the hand-over still holds: nothing.
        let mut fresh = HashMap::new();
        assert!(back_plan(&[lost(a, "f.glb", "route11", 29, false)], &drawn, &mut fresh).is_empty());
        assert!(back_plan(&[lost(a, "f.glb", "lavender", 99, false)], &drawn, &mut fresh).is_empty());
        let mut waits = lost(a, "f.glb", "route11", 99, true);
        waits.waiting = true;
        assert!(back_plan(&[waits], &drawn, &mut fresh).is_empty() && fresh.is_empty());
    }

    /// SEA-LOST-1221 change 3 through the game's own setup (`HandOver`, the plugin main.rs adds): a mesh put into `GpuMissing` by hand and left there for
    /// 30 frames is handed over (its usage is set again: a `Modified` for it), and not before.
    #[test]
    fn a_mesh_left_in_gpu_missing_for_30_frames_is_handed_over_by_the_game_setup() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-bring-back-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("a.glb"), b"x").expect("file");
        #[derive(Resource, Default)]
        struct Seen(Vec<AssetId<Mesh>>);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }))
            .init_asset::<Mesh>()
            .register_asset_loader(crate::models::mesh_handover_tests::OneMesh)
            .init_resource::<crate::gpu_uploads::GpuUploads>()
            .init_resource::<Seen>()
            .insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(usize::MAX))
            .insert_resource(crate::models::SceneResidency { for_map: "pallet".into(), now: vec!["pallet".into()], ..default() })
            .insert_resource({
                let mut scenery = crate::models::Scenery::default();
                scenery.scenes = HashMap::from([("pallet".to_string(), vec!["a.glb".to_string()])]);
                scenery
            })
            .insert_resource(GpuMissing::default())
            .add_plugins(HandOver)
            .add_systems(Last, |mut ev: MessageReader<AssetEvent<Mesh>>, mut seen: ResMut<Seen>| {
                for e in ev.read() {
                    if let AssetEvent::Modified { id } = e {
                        seen.0.push(*id);
                    }
                }
            });
        let handle: Handle<Mesh> = app.world().resource::<AssetServer>().load("a.glb");
        while !matches!(app.world().resource::<AssetServer>().load_state(&handle), bevy::asset::LoadState::Loaded) {
            app.update();
        }
        for _ in 0..4 {
            app.update();
        }
        app.world_mut().resource_mut::<Seen>().0.clear();
        app.world().resource::<GpuMissing>().0.lock().unwrap().insert(handle.id());
        for _ in 0..(BACK_AFTER - 1) {
            app.update();
        }
        assert!(app.world().resource::<Seen>().0.is_empty(), "not before 30 frames");
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<Seen>().0.contains(&handle.id()), "30 frames in the set: handed over again");
    }
}
