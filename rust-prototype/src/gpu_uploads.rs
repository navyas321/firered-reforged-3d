//! What the render side still has to upload (a still must not be taken while it does).
//!
//! The game lets the render world take `RENDER_ASSET_BYTES_PER_FRAME` of meshes and textures a frame (`RenderAssetBytesPerFrame`, so a
//! map's textures do not make one long frame). A place whose files have all loaded is therefore still being uploaded for many frames, and
//! a picture taken then shows the sky: the meshes it should draw are not on the GPU yet (finds c18-bike-world-not-drawn-1207 and the flat
//! stills of C02, the scent run and the screens runs). Bevy's own answer is in `prepare_assets`: it stops writing the frame the
//! budget is used up (`RenderAssetBytesPerFrameLimiter`, bytes written against `max_bytes`) and carries what is left to the next frame, so
//! a frame that ends with the budget NOT used up has uploaded everything that was waiting.
//!
//! The render world reports that after every prepare, and the extract hands it to the main world with a count of extracts, so the main
//! world can tell which report saw its assets: an asset added by the main world's frame F is extracted at the end of F (extract number
//! `e`), prepared in the render frame that follows, and the first report that cannot have missed it is the one at extract `e + 1`.
use bevy::prelude::*;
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
}

impl GpuUploads {
    /// Everything the main world held when its extract number was `since` is on the GPU: two extracts later the report that follows
    /// the prepare of that extract has come, and it says the budget was not used up.
    pub fn done_since(&self, since: u64) -> bool {
        !self.render_side || (self.extracts >= since + 2 && !self.busy)
    }
}

/// The render world's own note, written after the assets were prepared.
#[derive(Resource, Default)]
struct LastPrepare {
    busy: bool,
}

pub struct GpuUploadsPlugin;

impl Plugin for GpuUploadsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuUploads>();
    }
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<LastPrepare>();
        render.add_systems(Render, note_prepare.after(RenderSystems::PrepareAssets).before(RenderSystems::Queue));
        render.add_systems(ExtractSchedule, report);
        app.world_mut().resource_mut::<GpuUploads>().render_side = true;
    }
}

fn note_prepare(limiter: Res<RenderAssetBytesPerFrameLimiter>, mut last: ResMut<LastPrepare>) {
    last.busy = limiter.max_bytes.is_some_and(|max| limiter.bytes_written.load(Ordering::Relaxed) >= max);
}

fn report(mut main: ResMut<MainWorld>, last: Res<LastPrepare>) {
    if let Some(mut uploads) = main.get_resource_mut::<GpuUploads>() {
        uploads.extracts += 1;
        uploads.busy = last.busy;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The report that cannot have missed an asset is two extracts after the one the main world read, and only a prepare that did not use
    /// its budget up counts; a rig without a render side has nothing to wait for.
    #[test]
    fn done_is_the_second_extract_after_the_assets_with_the_budget_not_used_up() {
        let at = |extracts, busy| GpuUploads { render_side: true, extracts, busy };
        assert!(!at(10, false).done_since(10), "the report of the extract the assets were added at has not seen them uploaded");
        assert!(!at(11, false).done_since(10), "the extract that took them in is not yet the one after their prepare");
        assert!(at(12, false).done_since(10));
        assert!(!at(12, true).done_since(10), "a budget used up may leave assets waiting");
        assert!(GpuUploads::default().done_since(1_000), "no render side: nothing to upload");
    }
}
