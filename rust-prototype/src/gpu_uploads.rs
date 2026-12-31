//! What the render side still has to upload (a still must not be taken while it does).
//!
//! The game lets the render world take `RENDER_ASSET_BYTES_PER_FRAME` of meshes and textures a frame (`RenderAssetBytesPerFrame`, so a
//! map's textures do not make one long frame). A place whose files have all loaded is therefore still being uploaded for many frames, and
//! a picture taken then shows the sky: the meshes it should draw are not on the GPU yet (finds c18-bike-world-not-drawn-1207 and the flat
//! stills of C02, the scent run and the screens runs). Bevy's own answer is in `prepare_assets`: it stops writing the frame the
//! budget is used up (`RenderAssetBytesPerFrameLimiter`, bytes written against `max_bytes`) and carries what is left to the next frame, so
//! a frame that ends with the budget NOT used up has uploaded everything that was waiting.
//!
//! A material whose pictures are not on the GPU yet answers `RetryNextUpdate` and is carried to the next frame WITHOUT using any budget, so
//! "the budget was not used up" does not say it was prepared: the report also counts the materials the drawn meshes use (the game's two
//! kinds, plain and the field's) that the render world has not prepared yet (`ErasedRenderAssets<PreparedMaterial>`, Bevy's own table).
//!
//! A mesh whose material and mesh are on the GPU is drawn only once its pipeline is made. After each frame's draw the render world reads,
//! for every view it measures, Bevy's own table of each shown mesh's pipeline (`SpecializedMaterialPipelineCache`, read the way
//! `specialize_material_meshes` reads it: an entry older than the mesh's or the view's last change is not the one drawn) and the pipeline's
//! state in the `PipelineCache`. A view is whole when every mesh it shows with a material has an entry for its current mesh, material and
//! view whose pipeline is `Ok`: the frame drew all of it (the cache makes pipelines before it draws, in the same `Render` set). A mesh with
//! no entry yet (not specialised, its material or mesh not prepared) makes the view short; so the reading is never "idle" before a pipeline
//! was even asked for (the global `waiting_pipelines()` count is 0 then).
//!
//! The render world reports that after every prepare and draw, and the extract hands it to the main world with a count of extracts, so the
//! main world can tell which report saw its assets: an asset added by the main world's frame F is extracted at the end of F (extract number
//! `e`), prepared and drawn in the render frame that follows, and the first report that cannot have missed it is the one at extract `e + 1`.
use bevy::ecs::system::SystemChangeTick;
use bevy::pbr::{EntitySpecializationTicks, PreparedMaterial, RenderMaterialInstances, SpecializedMaterialPipelineCache, ViewSpecializationTicks};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::erased_render_asset::ErasedRenderAssets;
use bevy::ecs::system::StaticSystemParam;
use bevy::render::render_asset::{prepare_assets, ExtractedAssets, PrepareAssetError, RenderAsset, RenderAssetBytesPerFrameLimiter, RenderAssets};
use bevy::render::texture::GpuImage;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::view::{ExtractedView, RenderVisibleEntities};
use bevy::render::{Extract, ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};
use bevy::shader::PipelineCacheError;
use std::sync::atomic::Ordering;

/// The main world's view of the render world's uploads.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct GpuUploads {
    /// A render world exists (a rig with no render side has nothing to upload, so nothing to wait for).
    pub render_side: bool,
    /// Extracts done so far (the main world's frames the render world has taken in).
    pub extracts: u64,
    /// The last prepare used up its whole budget: assets may still be waiting for the next frame.
    pub busy: bool,
    /// Materials in use by drawn meshes that the render world has not prepared (a picture of theirs is not on the GPU: `RetryNextUpdate`).
    pub unprepared: usize,
    /// Materials of every kind the render world holds prepared: what one frame has more than the last says how many it prepared
    /// (`crossing_log`; a log only).
    pub prepared: usize,
    /// Views (a smoke run: all of them) whose last frame did not draw every mesh they show (a pipeline not made yet), plus one while any
    /// pipeline of any kind (a shadow's, a prepass's) is still queued or being made.
    pub unmade: usize,
    /// What the main world shows that has not loaded yet (a smoke run only, see `loading`).
    pub loading: usize,
    /// What is shown and can never be drawn (a smoke run only; `NeverDrawn` names each): a step waiting for it would wait for ever.
    pub failed: usize,
    /// Meshes of the maps' scene files the main world has not handed to the render world yet (`models::MeshHandover`: Bevy writes every
    /// mesh it takes in during one frame, so they are given a budget a frame).
    pub held_back: usize,
}

/// The things a smoke run shows that can never be drawn, by name (see `never_drawn`): a smoke stops on the first report that has any.
#[derive(Resource, Debug, Clone, Default)]
pub struct NeverDrawn(pub Vec<String>);

/// What a smoke run shows that is still loading, by name (the first `STILL_LOADING_NAMED` of `GpuUploads.loading`): the hang guards print it.
#[derive(Resource, Debug, Clone, Default)]
pub struct StillLoading(pub Vec<String>);

/// How many of the things still loading `StillLoading` names.
pub const STILL_LOADING_NAMED: usize = 8;

impl GpuUploads {
    /// Everything the main world held when its extract number was `since` is on the GPU: two extracts later the report that follows
    /// the prepare of that extract has come, and it says the budget was not used up, no material waits for a picture and (a smoke run)
    /// every mesh shown was drawn with its pipeline, and no mesh is still held
    /// back by the main world.
    pub fn done_since(&self, since: u64) -> bool {
        !self.render_side || (self.extracts >= since + 2 && !self.busy && self.unprepared == 0 && self.unmade == 0 && self.held_back == 0)
    }

    /// What a way through's darkness waits for: what a player's game waits for. `unprepared` and `unmade` are counted by a test run's
    /// watch alone (a player's game has them 0): there they are printed (`upload_words`) and hold no darkness, so a film's black is a
    /// player's black. A still still waits for them (`done_since`).
    pub fn lifts_since(&self, since: u64) -> bool {
        !self.render_side || (self.extracts >= since + 2 && !self.busy && self.held_back == 0)
    }

    /// The report's counters as the darkness's log line names them, when nothing else of the place is waited for.
    pub fn upload_words(&self) -> String {
        format!("upload: unmade {}, held_back {}{}", self.unmade, self.held_back, if self.busy { ", busy" } else { "" })
    }

    /// `done_since`, and nothing shown is still loading: what a smoke's step waits for after a key (the key is read by the frame it was
    /// pressed in, so the report two extracts later has seen what it did).
    pub fn settled_since(&self, since: u64) -> bool {
        self.done_since(since) && self.loading == 0
    }
}

/// How a view's last frame drew the meshes it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViewDraw {
    /// Every mesh it shows with a material was drawn with its pipeline.
    Whole,
    /// A mesh it shows has no pipeline for its current mesh, material and view yet, or the pipeline is still queued or being made.
    Short,
    /// A mesh it shows has a pipeline that can never be made (its shader does not compile): it will never be drawn.
    Failed,
}

/// The main world's view of how each measured view (by its camera) was drawn: the views of cameras with `WatchDrawn`, and every view in a
/// smoke run.
#[derive(Resource, Debug, Clone, Default)]
pub struct ViewsDrawn {
    /// The extract that brought this report (the same count as `GpuUploads::extracts`).
    pub extracts: u64,
    pub views: HashMap<Entity, ViewDraw>,
}

impl ViewsDrawn {
    /// How camera `cam`'s view was drawn in the first frame that cannot have missed what the main world held at extract number `since`
    /// (or a later one); None until that report has come or while the view is not drawn at all.
    pub fn since(&self, cam: Entity, since: u64) -> Option<ViewDraw> {
        (self.extracts >= since + 2).then(|| self.views.get(&cam).copied()).flatten()
    }
}

/// A camera whose view's drawing is measured in every run (the portraits' cameras: their copy waits for their model's pipelines).
#[derive(Component)]
pub struct WatchDrawn;

/// The render world's own note, written after the assets were prepared.
#[derive(Resource, Default)]
struct LastPrepare {
    busy: bool,
}

/// The render world's note of the last frame's draw.
#[derive(Resource, Default)]
struct LastDraw {
    views: HashMap<Entity, ViewDraw>,
    waiting: usize,
}

/// The cameras with `WatchDrawn`, taken in at each extract.
#[derive(Resource, Default)]
struct WatchedViews(HashSet<Entity>);

/// Whether the report looks at the materials the drawn meshes use, every view's pipelines and what is still loading (a walk over every
/// mesh entity at each extract: the smokes ask for it, the game itself does not need it).
#[derive(Resource)]
struct WatchMaterials(bool);

/// `GpuUploadsPlugin(true)`: a smoke run (stills are taken only when the materials are prepared too).
pub struct GpuUploadsPlugin(pub bool);

impl Plugin for GpuUploadsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuUploads>().init_resource::<ViewsDrawn>().init_resource::<NeverDrawn>().init_resource::<StillLoading>();
    }
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<LastPrepare>().init_resource::<LastDraw>().init_resource::<WatchedViews>();
        render.insert_resource(WatchMaterials(self.0 || std::env::var_os("FR3D_RIDE_SMOKE").is_some()));
        render.add_systems(Render, (note_prepare.after(RenderSystems::PrepareAssets).before(RenderSystems::Queue), note_draw.in_set(RenderSystems::Cleanup)));
        render.add_systems(ExtractSchedule, (report, watched));
        render.add_systems(Render, keep_on_gpu::<GpuImage>.in_set(RenderSystems::PrepareAssets).before(prepare_assets::<GpuImage>));
        // The ride smoke's report of the mount's draw from the render world (models::mount_render_report).
        if std::env::var_os("FR3D_RIDE_SMOKE").is_some() {
            render.add_systems(ExtractSchedule, super::models::mount_render_report);
        }
        app.world_mut().resource_mut::<GpuUploads>().render_side = true;
    }
}

/// The largest changed asset written whatever the frame's budget: a font's sheet of letters is 1 to 4 MiB.
const SMALL_UPDATE: usize = 4 << 20;

/// An asset already on the GPU that changes is written this frame (BUG-5e1a7c28). `prepare_assets` takes the old one off the GPU first and,
/// the frame's byte budget spent, carries the new one to the next frame: a font's sheet that gained a letter left its whole line of
/// text undrawn for that picture.
fn keep_on_gpu<A: RenderAsset>(mut extracted: ResMut<ExtractedAssets<A>>, mut held: ResMut<RenderAssets<A>>, param: StaticSystemParam<A::Param>) {
    let mut param = param.into_inner();
    let mut i = 0;
    while i < extracted.extracted.len() {
        let (id, source) = &extracted.extracted[i];
        let id = *id;
        if held.get(id).is_none() || A::byte_len(source).is_none_or(|n| n > SMALL_UPDATE) {
            i += 1;
            continue;
        }
        let (_, source) = extracted.extracted.remove(i);
        match A::prepare_asset(source, id, &mut param, held.get(id)) {
            Ok(made) => {
                held.insert(id, made);
            }
            Err(PrepareAssetError::RetryNextUpdate(source)) => {
                extracted.extracted.insert(i, (id, source));
                i += 1;
            }
            Err(PrepareAssetError::AsBindGroupError(e)) => error!("a changed asset: {e}"),
        }
    }
}

fn note_prepare(limiter: Res<RenderAssetBytesPerFrameLimiter>, mut last: ResMut<LastPrepare>) {
    last.busy = limiter.max_bytes.is_some_and(|max| limiter.bytes_written.load(Ordering::Relaxed) >= max);
}

fn watched(mut set: ResMut<WatchedViews>, cameras: Extract<Query<Entity, With<WatchDrawn>>>) {
    set.0.clear();
    set.0.extend(cameras.iter());
}

/// After the frame's draw (`Cleanup`: the pipeline cache made what it could in `Render`, before the draw): each measured view's state.
#[allow(clippy::too_many_arguments)]
fn note_draw(
    mut last: ResMut<LastDraw>,
    (watch, watched): (Res<WatchMaterials>, Res<WatchedViews>),
    views: Query<(&ExtractedView, &RenderVisibleEntities)>,
    (instances, made, entity_ticks, view_ticks): (Res<RenderMaterialInstances>, Res<SpecializedMaterialPipelineCache>, Res<EntitySpecializationTicks>, Res<ViewSpecializationTicks>),
    pipelines: Res<PipelineCache>,
    ticks: SystemChangeTick,
) {
    last.views.clear();
    last.waiting = pipelines.waiting_pipelines().count();
    for (view, visible) in &views {
        let cam = view.retained_view_entity.main_entity.id();
        if !watch.0 && !watched.0.contains(&cam) {
            continue;
        }
        // A view with no table drew no material meshes (`specialize_material_meshes` makes one for every view with a 3D phase).
        let Some(table) = made.get(&view.retained_view_entity) else { continue };
        let view_tick = view_ticks.get(&view.retained_view_entity).copied();
        let state = visible
            .iter::<Mesh3d>()
            .filter(|(_, e)| instances.instances.contains_key(e))
            .map(|(_, e)| {
                let entity_tick = entity_ticks.get(e).map(|t| t.system_tick);
                match table.get(e) {
                    Some((at, id)) if [view_tick, entity_tick].iter().all(|t| t.is_some_and(|t| !t.is_newer_than(*at, ticks.this_run()))) => pipeline_draw(pipelines.get_render_pipeline_state(*id)),
                    _ => ViewDraw::Short,
                }
            })
            .max()
            .unwrap_or(ViewDraw::Whole);
        // A camera's sub-views (none here, but a view per cascade is Bevy's way): the worst of them.
        let at = last.views.entry(cam).or_insert(ViewDraw::Whole);
        *at = (*at).max(state);
    }
}

/// A pipeline's state as a draw: made, still to come (queued, being made, or a shader not loaded yet: the cache asks again), or never.
fn pipeline_draw(state: &CachedPipelineState) -> ViewDraw {
    match state {
        CachedPipelineState::Ok(_) => ViewDraw::Whole,
        CachedPipelineState::Err(PipelineCacheError::ShaderNotLoaded(_) | PipelineCacheError::ShaderImportNotYetAvailable) => ViewDraw::Short,
        CachedPipelineState::Err(_) => ViewDraw::Failed,
        CachedPipelineState::Queued | CachedPipelineState::Creating(_) => ViewDraw::Short,
    }
}

fn report(mut main: ResMut<MainWorld>, last: Res<LastPrepare>, drawn: Res<LastDraw>, watch: Res<WatchMaterials>, prepared: Res<ErasedRenderAssets<PreparedMaterial>>) {
    let mut never = Vec::new();
    let unprepared = if watch.0 { unprepared_materials(&mut main, &prepared, &mut never) } else { 0 };
    let mut waiting = Vec::new();
    let loading = if watch.0 { loading(&mut main, &mut never, &mut waiting) } else { 0 };
    if watch.0 {
        let mut failed_views: Vec<Entity> = drawn.views.iter().filter(|(_, v)| **v == ViewDraw::Failed).map(|(e, _)| *e).collect();
        failed_views.sort();
        never.extend(failed_views.into_iter().map(|cam| format!("camera {cam}: a mesh it shows has a pipeline that can never be made (its shader does not compile)")));
    }
    let unmade = if watch.0 { drawn.views.values().filter(|v| **v != ViewDraw::Whole).count() + usize::from(drawn.waiting > 0) } else { 0 };
    let mut extracts = 0;
    if let Some(mut uploads) = main.get_resource_mut::<GpuUploads>() {
        uploads.extracts += 1;
        uploads.busy = last.busy;
        uploads.unprepared = unprepared;
        uploads.prepared = prepared.iter().count();
        uploads.unmade = unmade;
        uploads.loading = loading;
        uploads.failed = never.len();
        extracts = uploads.extracts;
    }
    if let Some(mut n) = main.get_resource_mut::<NeverDrawn>() {
        n.0 = never;
    }
    if let Some(mut w) = main.get_resource_mut::<StillLoading>() {
        w.0 = waiting;
    }
    if let Some(mut views) = main.get_resource_mut::<ViewsDrawn>() {
        views.extracts = extracts;
        views.views.clone_from(&drawn.views);
    }
}

/// How many distinct materials of the main world's drawn meshes (assets that exist there) the render world has not prepared. A material
/// one of whose pictures failed to load is never prepared (its bind group waits for the picture for ever): it goes to `never`, by name,
/// and is not counted as waiting.
fn unprepared_materials(main: &mut World, prepared: &ErasedRenderAssets<PreparedMaterial>, never: &mut Vec<String>) -> usize {
    use super::letsgo_material::FieldMaterial;
    use bevy::asset::{LoadState, VisitAssetDependencies};
    let mut seen: HashSet<bevy::asset::UntypedAssetId> = HashSet::default();
    let mut missing = 0;
    let mut plain = main.query::<&MeshMaterial3d<StandardMaterial>>();
    let mut field = main.query::<&MeshMaterial3d<FieldMaterial>>();
    let world: &World = main;
    let (Some(server), plain_assets, field_assets) = (world.get_resource::<AssetServer>(), world.get_resource::<Assets<StandardMaterial>>(), world.get_resource::<Assets<FieldMaterial>>()) else {
        return 0;
    };
    // The pictures of a material that failed to load, by path.
    let failed_of = |ids: &mut dyn Iterator<Item = bevy::asset::UntypedAssetId>| -> Vec<String> {
        ids.filter(|id| matches!(server.get_load_state(*id), Some(LoadState::Failed(_)))).map(|id| server.get_path(id).map_or_else(|| format!("{id:?}"), |p| p.to_string())).collect()
    };
    let mut wait_or_fail = |what: String, pictures: Vec<String>, never: &mut Vec<String>| {
        if pictures.is_empty() {
            missing += 1;
        } else {
            never.push(format!("{what}: its picture(s) {pictures:?} failed to load"));
        }
    };
    for m in plain.iter(world) {
        let id = m.0.id();
        let Some(mat) = plain_assets.and_then(|a| a.get(id)) else { continue };
        if seen.insert(id.untyped()) && prepared.get(id).is_none() {
            let mut deps = Vec::new();
            mat.visit_dependencies(&mut |d| deps.push(d));
            wait_or_fail(format!("material {id:?}"), failed_of(&mut deps.into_iter()), never);
        }
    }
    for m in field.iter(world) {
        let id = m.0.id();
        let Some(mat) = field_assets.and_then(|a| a.get(id)) else { continue };
        if seen.insert(id.untyped()) && prepared.get(id).is_none() {
            let mut deps = Vec::new();
            mat.base.visit_dependencies(&mut |d| deps.push(d));
            deps.extend(mat.extension.pictures().map(|h| h.id().untyped()));
            wait_or_fail(format!("Let's Go material {id:?}"), failed_of(&mut deps.into_iter()), never);
        }
    }
    missing
}

/// What the main world shows that has not loaded yet: a shown UI picture whose image the asset server is still bringing in (not in
/// `Assets<Image>` and its load state Loading), a shown text whose font is, a scene not spawned whole (`SceneSpawner::instance_is_ready`; hidden ones too: a model is spawned
/// hidden and shown once it is ready, models::spawn), and a shown Let's Go mesh whose material `letsgo_material::swap` has not taken yet.
/// A UI picture, font or scene whose load failed is not counted: it never comes, and what shows it is the step's own check. What can never
/// be drawn goes to `never`, by name: a shown mesh whose mesh failed to load, and a Let's Go mesh `swap` can never take (no scene file above
/// it: `LgUnswappable`).
fn loading(main: &mut World, never: &mut Vec<String>, waiting: &mut Vec<String>) -> usize {
    use bevy::asset::LoadState;
    use bevy::gltf::GltfMaterialExtras;
    use bevy::scene::{SceneInstance, SceneSpawner};
    use super::letsgo_material::{LgSeen, LgUnswappable};
    let mut ui = main.query::<(&ImageNode, &InheritedVisibility)>();
    let mut texts = main.query::<(&TextFont, &InheritedVisibility)>();
    let mut scenes = main.query::<(&SceneRoot, Option<&SceneInstance>)>();
    let mut unswapped = main.query_filtered::<(Entity, &InheritedVisibility, Has<LgUnswappable>), (With<GltfMaterialExtras>, With<MeshMaterial3d<StandardMaterial>>, Without<LgSeen>)>();
    let mut meshes = main.query::<(Entity, &Mesh3d, &InheritedVisibility)>();
    let world: &World = main;
    let (Some(server), Some(images), Some(fonts), Some(spawner), Some(scene_assets)) =
        (world.get_resource::<AssetServer>(), world.get_resource::<Assets<Image>>(), world.get_resource::<Assets<Font>>(), world.get_resource::<SceneSpawner>(), world.get_resource::<Assets<Scene>>())
    else {
        return 0;
    };
    let failed = |id: bevy::asset::UntypedAssetId| matches!(server.get_load_state(id), Some(LoadState::Failed(_)));
    // Only what the asset server is still bringing in waits (the rule of scenery_loaded's `in_flight`). "Not in the store" alone is not
    // loading: a picture the game made (Assets::add) has no load state, and one only the render world uses (RenderAssetUsages::RENDER_WORLD:
    // ui_icons.rs's icons) leaves the main world's Assets<Image> at its extract (bevy_render 0.17.3 src/render_asset.rs 284-290,
    // `assets.remove(id)`). #705's stills (12-09) waited 60000 frames on three such icons, on the GPU all along.
    let in_flight = |id: bevy::asset::UntypedAssetId| matches!(server.get_load_state(id), Some(LoadState::Loading));
    let path = |id: bevy::asset::UntypedAssetId| server.get_path(id).map_or_else(|| format!("{id:?}"), |p| p.to_string());
    let mut name = |what: String| {
        if waiting.len() < STILL_LOADING_NAMED {
            waiting.push(what);
        }
    };
    let image_waits = |h: &Handle<Image>| !images.contains(h.id()) && in_flight(h.id().untyped());
    let mut n = 0;
    for (i, _) in ui.iter(world).filter(|(i, v)| v.get() && image_waits(&i.image)) {
        n += 1;
        name(format!("UI picture {}", path(i.image.id().untyped())));
    }
    for (t, _) in texts.iter(world).filter(|(t, v)| v.get() && !fonts.contains(t.font.id()) && in_flight(t.font.id().untyped())) {
        n += 1;
        name(format!("font {}", path(t.font.id().untyped())));
    }
    for (root, instance) in scenes
        .iter(world)
        .filter(|(root, instance)| !failed(root.0.id().untyped()) && !(scene_assets.contains(root.0.id()) && instance.is_some_and(|i| spawner.instance_is_ready(**i))))
    {
        n += 1;
        let state = if !scene_assets.contains(root.0.id()) { format!("not loaded ({:?})", server.get_load_state(root.0.id())) } else if instance.is_none() { "no instance".into() } else { "instance not ready".into() };
        name(format!("scene {}: {state}", path(root.0.id().untyped())));
    }
    for (e, v, unswappable) in unswapped.iter(world) {
        if unswappable {
            never.push(format!("Let's Go mesh {e}: no scene file above it, so its material can never be swapped"));
        } else if v.get() {
            n += 1;
            name(format!("Let's Go mesh {e}: material not swapped yet"));
        }
    }
    for (e, mesh, v) in meshes.iter(world) {
        if v.get() && failed(mesh.0.id().untyped()) {
            never.push(format!("mesh of {e}: {} failed to load", path(mesh.0.id().untyped())));
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The report that cannot have missed an asset is two extracts after the one the main world read, and only a prepare that did not use
    /// its budget up counts; a rig without a render side has nothing to wait for.
    #[test]
    fn done_is_the_second_extract_after_the_assets_with_the_budget_not_used_up() {
        let at = |extracts, busy| GpuUploads { render_side: true, extracts, busy, ..default() };
        assert!(!at(10, false).done_since(10), "the report of the extract the assets were added at has not seen them uploaded");
        assert!(!at(11, false).done_since(10), "the extract that took them in is not yet the one after their prepare");
        assert!(at(12, false).done_since(10));
        assert!(!at(12, true).done_since(10), "a budget used up may leave assets waiting");
        assert!(GpuUploads::default().done_since(1_000), "no render side: nothing to upload");
        // A material waiting for a picture (RetryNextUpdate) uses no budget, so "not busy" is not "prepared".
        assert!(!GpuUploads { render_side: true, extracts: 12, unprepared: 3, ..default() }.done_since(10), "materials not prepared yet");
        assert!(!GpuUploads { render_side: true, extracts: 12, held_back: 5, ..default() }.done_since(10), "meshes still held back");
        // A shown mesh whose pipeline is not made was not drawn: the frame is not the picture.
        assert!(!GpuUploads { render_side: true, extracts: 12, unmade: 1, ..default() }.done_since(10), "a pipeline not made yet");
        // The darkness does not wait for what only a test run's watch counts: with the watch on it answers as a player's game.
        let watched = GpuUploads { render_side: true, extracts: 12, unmade: 4, unprepared: 3, loading: 2, ..default() };
        assert!(watched.lifts_since(10) && !watched.done_since(10), "the watch holds no lift, and a still still waits");
        assert!(!at(11, false).lifts_since(10) && !at(12, true).lifts_since(10), "extracted and prepared, as a player's");
        assert!(!GpuUploads { render_side: true, extracts: 12, held_back: 5, ..default() }.lifts_since(10));
        assert_eq!(watched.upload_words(), "upload: unmade 4, held_back 0");
        assert_eq!(GpuUploads { busy: true, held_back: 5, ..watched }.upload_words(), "upload: unmade 4, held_back 5, busy");
        // A step after a key also waits for what is still loading; a still does not (its own wait is the uploads').
        let loading = GpuUploads { render_side: true, extracts: 12, loading: 2, ..default() };
        assert!(loading.done_since(10) && !loading.settled_since(10), "a picture of the screen not loaded yet");
    }

    /// A view's report counts only from the second extract after the main world's change, and a view not drawn at all has none.
    #[test]
    fn a_view_is_read_from_the_report_that_drew_the_change() {
        let cam = Entity::from_raw_u32(7).unwrap();
        let mut d = ViewsDrawn { extracts: 11, ..default() };
        d.views.insert(cam, ViewDraw::Whole);
        assert_eq!(d.since(cam, 10), None, "the report of the extract that took the change in is the frame before it");
        d.extracts = 12;
        assert_eq!(d.since(cam, 10), Some(ViewDraw::Whole));
        assert_eq!(d.since(Entity::from_raw_u32(8).unwrap(), 10), None, "a camera not drawn has no reading");
    }

    /// A pipeline still to come is short, a shader not loaded yet too (the cache asks again), one that cannot compile has failed.
    #[test]
    fn pipeline_states_as_draws() {
        assert_eq!(pipeline_draw(&CachedPipelineState::Queued), ViewDraw::Short);
        assert_eq!(pipeline_draw(&CachedPipelineState::Err(PipelineCacheError::ShaderImportNotYetAvailable)), ViewDraw::Short);
        assert_eq!(pipeline_draw(&CachedPipelineState::Err(PipelineCacheError::CreateShaderModule("x".into()))), ViewDraw::Failed);
        assert!(ViewDraw::Failed > ViewDraw::Short && ViewDraw::Short > ViewDraw::Whole, "a view is as bad as its worst mesh");
    }

    /// #705's stills (12-09): the team smoke's first step waited 60000 frames on three UI icons that ui_icons.rs draws for the render world
    /// only (RenderAssetUsages::RENDER_WORLD): Bevy takes such an image out of the main world's Assets<Image> at its extract (bevy_render
    /// 0.17.3 src/render_asset.rs 284-290), so it was "not in the store" for ever though it was on the GPU. Through the game's own `loading`
    /// on a real asset server: a shown picture in the store does not wait, nor one the extract took out, and one the server is reading does,
    /// by its path.
    #[test]
    fn a_ui_picture_waits_only_while_the_asset_server_brings_it_in() {
        use bevy::asset::RenderAssetUsages;
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::scene::ScenePlugin)).init_asset::<Image>().init_asset::<bevy::text::Font>();
        let icon = Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![255; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        let made = app.world_mut().resource_mut::<Assets<Image>>().add(icon);
        app.world_mut().spawn((ImageNode::new(made.clone()), InheritedVisibility::VISIBLE));
        let (mut never, mut waiting) = (Vec::new(), Vec::new());
        assert_eq!(loading(app.world_mut(), &mut never, &mut waiting), 0, "a picture in the store: {waiting:?}");
        // What the extract does to a render-world-only asset (render_asset.rs 287: `assets.remove(id)`).
        assert!(app.world_mut().resource_mut::<Assets<Image>>().remove(&made).is_some());
        assert_eq!(loading(app.world_mut(), &mut never, &mut waiting), 0, "a picture the render world took: {waiting:?}");
        // A picture the asset server is reading is still loading, named by its path.
        let asked: Handle<Image> = app.world().resource::<AssetServer>().load("never/here.png");
        assert!(matches!(app.world().resource::<AssetServer>().get_load_state(asked.id()), Some(bevy::asset::LoadState::Loading)), "asked for and not yet read");
        app.world_mut().spawn((ImageNode::new(asked), InheritedVisibility::VISIBLE));
        assert_eq!(loading(app.world_mut(), &mut never, &mut waiting), 1);
        assert_eq!(waiting, vec!["UI picture never/here.png".to_string()]);
        assert!(never.is_empty(), "{never:?}");
    }
}

#[cfg(test)]
mod keep_on_gpu_tests {
    use super::*;
    use bevy::ecs::system::{RunSystemOnce, SystemParamItem};
    use bevy::render::render_asset::PrepareNextFrameAssets;

    /// An image's stand-in on a GPU that is not there: its first byte.
    struct Held(u8);
    impl RenderAsset for Held {
        type SourceAsset = Image;
        type Param = ();
        fn byte_len(image: &Image) -> Option<usize> {
            image.data.as_ref().map(Vec::len)
        }
        fn prepare_asset(image: Image, _: AssetId<Image>, _: &mut SystemParamItem<()>, _: Option<&Self>) -> Result<Self, PrepareAssetError<Image>> {
            Ok(Held(image.data.as_ref().map_or(0, |d| d[0])))
        }
    }

    /// BUG-5e1a7c28: the frame's budget is spent and the sheet of letters on the GPU gains a letter. Bevy alone takes the old sheet off and
    /// puts the new one off to the next frame (the line is not drawn); with `keep_on_gpu` ahead of it the new sheet stands in the same frame.
    #[test]
    fn a_changed_sheet_is_never_off_the_gpu_for_a_frame() {
        let id = AssetId::<Image>::default();
        let after = |ours: bool| {
            let mut world = World::new();
            let mut held = RenderAssets::<Held>::default();
            held.insert(id, Held(1));
            let mut sheet = Image::default();
            sheet.data = Some(vec![2; 4]);
            let mut extracted = ExtractedAssets::<Held>::default();
            extracted.extracted.push((id, sheet));
            extracted.modified.insert(id);
            let spent = RenderAssetBytesPerFrameLimiter { max_bytes: Some(1), ..default() };
            spent.bytes_written.store(100, Ordering::Relaxed);
            world.insert_resource(held);
            world.insert_resource(extracted);
            world.insert_resource(spent);
            world.init_resource::<PrepareNextFrameAssets<Held>>();
            if ours {
                world.run_system_once(keep_on_gpu::<Held>).unwrap();
            }
            world.run_system_once(prepare_assets::<Held>).unwrap();
            world.resource::<RenderAssets<Held>>().get(id).map(|h| h.0)
        };
        assert_eq!(after(false), None, "Bevy alone: off the GPU for this frame");
        assert_eq!(after(true), Some(2), "the new sheet in the same frame");
    }
}
