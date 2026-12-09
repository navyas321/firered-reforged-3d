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
//! The render world reports that after every prepare, and the extract hands it to the main world with a count of extracts, so the main
//! world can tell which report saw its assets: an asset added by the main world's frame F is extracted at the end of F (extract number
//! `e`), prepared in the render frame that follows, and the first report that cannot have missed it is the one at extract `e + 1`.
use bevy::pbr::PreparedMaterial;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::erased_render_asset::ErasedRenderAssets;
use bevy::render::render_asset::RenderAssetBytesPerFrameLimiter;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};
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
    /// Meshes of the maps' scene files the main world has not handed to the render world yet (`models::MeshHandover`: Bevy writes every
    /// mesh it takes in during one frame, so they are given a budget a frame).
    pub held_back: usize,
}

impl GpuUploads {
    /// Everything the main world held when its extract number was `since` is on the GPU: two extracts later the report that follows
    /// the prepare of that extract has come, and it says the budget was not used up and no material waits for a picture, and no mesh
    /// is still held back by the main world.
    pub fn done_since(&self, since: u64) -> bool {
        !self.render_side || (self.extracts >= since + 2 && !self.busy && self.unprepared == 0 && self.held_back == 0)
    }
}

/// The render world's own note, written after the assets were prepared.
#[derive(Resource, Default)]
struct LastPrepare {
    busy: bool,
}

/// Whether the report looks at the materials the drawn meshes use (a walk over every mesh entity at each extract: the smokes ask for it, the game
/// itself does not need it).
#[derive(Resource)]
struct WatchMaterials(bool);

/// `GpuUploadsPlugin(true)`: a smoke run (stills are taken only when the materials are prepared too).
pub struct GpuUploadsPlugin(pub bool);

impl Plugin for GpuUploadsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuUploads>();
    }
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<LastPrepare>();
        render.insert_resource(WatchMaterials(self.0 || std::env::var_os("FR3D_RIDE_SMOKE").is_some()));
        render.add_systems(Render, note_prepare.after(RenderSystems::PrepareAssets).before(RenderSystems::Queue));
        render.add_systems(ExtractSchedule, report);
        // The ride smoke's report of the mount's draw from the render world (models::mount_render_report).
        if std::env::var_os("FR3D_RIDE_SMOKE").is_some() {
            render.add_systems(ExtractSchedule, super::models::mount_render_report);
        }
        app.world_mut().resource_mut::<GpuUploads>().render_side = true;
    }
}

fn note_prepare(limiter: Res<RenderAssetBytesPerFrameLimiter>, mut last: ResMut<LastPrepare>) {
    last.busy = limiter.max_bytes.is_some_and(|max| limiter.bytes_written.load(Ordering::Relaxed) >= max);
}

fn report(mut main: ResMut<MainWorld>, last: Res<LastPrepare>, watch: Res<WatchMaterials>, prepared: Res<ErasedRenderAssets<PreparedMaterial>>) {
    let unprepared = if watch.0 { unprepared_materials(&mut main, &prepared) } else { 0 };
    if let Some(mut uploads) = main.get_resource_mut::<GpuUploads>() {
        uploads.extracts += 1;
        uploads.busy = last.busy;
        uploads.unprepared = unprepared;
    }
}

/// How many distinct materials of the main world's drawn meshes (assets that exist there) the render world has not prepared.
fn unprepared_materials(main: &mut World, prepared: &ErasedRenderAssets<PreparedMaterial>) -> usize {
    use super::letsgo_material::FieldMaterial;
    let mut seen: HashSet<bevy::asset::UntypedAssetId> = HashSet::default();
    let mut missing = 0;
    let mut plain = main.query::<&MeshMaterial3d<StandardMaterial>>();
    let mut field = main.query::<&MeshMaterial3d<FieldMaterial>>();
    let plain_assets = main.get_resource::<Assets<StandardMaterial>>();
    let field_assets = main.get_resource::<Assets<FieldMaterial>>();
    for m in plain.iter(main) {
        let id = m.0.id();
        if plain_assets.is_some_and(|a| a.contains(id)) && seen.insert(id.untyped()) && prepared.get(id).is_none() {
            missing += 1;
        }
    }
    for m in field.iter(main) {
        let id = m.0.id();
        if field_assets.is_some_and(|a| a.contains(id)) && seen.insert(id.untyped()) && prepared.get(id).is_none() {
            missing += 1;
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The report that cannot have missed an asset is two extracts after the one the main world read, and only a prepare that did not use
    /// its budget up counts; a rig without a render side has nothing to wait for.
    #[test]
    fn done_is_the_second_extract_after_the_assets_with_the_budget_not_used_up() {
        let at = |extracts, busy| GpuUploads { render_side: true, extracts, busy, unprepared: 0, held_back: 0 };
        assert!(!at(10, false).done_since(10), "the report of the extract the assets were added at has not seen them uploaded");
        assert!(!at(11, false).done_since(10), "the extract that took them in is not yet the one after their prepare");
        assert!(at(12, false).done_since(10));
        assert!(!at(12, true).done_since(10), "a budget used up may leave assets waiting");
        assert!(GpuUploads::default().done_since(1_000), "no render side: nothing to upload");
        // A material waiting for a picture (RetryNextUpdate) uses no budget, so "not busy" is not "prepared".
        assert!(!GpuUploads { render_side: true, extracts: 12, busy: false, unprepared: 3, held_back: 0 }.done_since(10), "materials not prepared yet");
        assert!(!GpuUploads { render_side: true, extracts: 12, busy: false, unprepared: 0, held_back: 5 }.done_since(10), "meshes still held back");
    }
}
