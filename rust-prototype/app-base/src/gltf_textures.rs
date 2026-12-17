//! The asset threads' stack overflow (C13, BUG-5f634f36; the battle pictures before it, #609): "thread 'IO Task Pool (3)' has
//! overflowed its stack", exit 0xC00000FD, in one launch and not the next.
//!
//! The cause: bevy_gltf 0.17.3 loads the textures of a file of more than one texture through `IoTaskPool::scope`. `scope` blocks the IO
//! thread the load is polled on and, while it waits, runs the pool's other tasks on that same stack (bevy_tasks 0.17.3 task_pool.rs
//! `execute_global_scope`): other glTF loads, which open scopes of their own inside it. How deep that goes is how many loads are queued at
//! that moment, so a thread's stack ran out when many models were asked for at once. A bigger stack only moves that point.
//! Upstream's own report is bevyengine/bevy#15271, and its open fix bevyengine/bevy#26589 is the change taken here.
//! The rule (vendor/bevy_gltf, Cargo.toml `[patch.crates-io]`): a glTF's textures load one after another inside the load itself, so one
//! load is never polled inside another on a thread, whatever is queued; the pools keep Bevy's own stack (#609's 32 MiB is gone).

#[cfg(test)]
mod tests {
    use bevy::asset::io::Reader;
    use bevy::asset::{AssetLoader, LoadContext, LoadState};
    use bevy::gltf::{Gltf, GltfLoader, GltfLoaderSettings};
    use bevy::prelude::*;
    use std::cell::Cell;
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll};

    thread_local! {
        /// How many glTF loads this thread is polling right now, one inside the other.
        static POLLING: Cell<usize> = const { Cell::new(0) };
    }
    /// The most glTF loads one thread was ever polling at once.
    static DEEPEST: AtomicUsize = AtomicUsize::new(0);

    /// A load future, counted while it is being polled on its thread.
    struct Counted<F>(F);
    impl<F: Future + Unpin> Future for Counted<F> {
        type Output = F::Output;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
            let depth = POLLING.with(|d| {
                d.set(d.get() + 1);
                d.get()
            });
            DEEPEST.fetch_max(depth, Ordering::SeqCst);
            let out = Pin::new(&mut self.0).poll(cx);
            POLLING.with(|d| d.set(d.get() - 1));
            out
        }
    }

    /// The game's glTF loader itself (the one GltfPlugin registers), every poll of its load counted.
    struct CountedGltf(GltfLoader);
    impl AssetLoader for CountedGltf {
        type Asset = Gltf;
        type Settings = GltfLoaderSettings;
        type Error = bevy::gltf::GltfError;
        async fn load(&self, reader: &mut dyn Reader, settings: &GltfLoaderSettings, load_context: &mut LoadContext<'_>) -> Result<Gltf, Self::Error> {
            Counted(Box::pin(self.0.load(reader, settings, load_context))).await
        }
        fn extensions(&self) -> &[&str] {
            &["counted"]
        }
    }

    /// A 1x1 PNG (RGBA, one transparent pixel).
    const PNG: [u8; 67] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    /// A binary glTF holding two textures, each its own embedded PNG: a file of more than one texture, as every person and scenery model is.
    fn two_texture_glb() -> Vec<u8> {
        let second = PNG.len().next_multiple_of(4);
        let mut bin = PNG.to_vec();
        bin.resize(second, 0);
        bin.extend_from_slice(&PNG);
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{n}}},{{"buffer":0,"byteOffset":{second},"byteLength":{n}}}],"images":[{{"bufferView":0,"mimeType":"image/png"}},{{"bufferView":1,"mimeType":"image/png"}}],"textures":[{{"source":0}},{{"source":1}}]}}"#,
            bin.len(),
            n = PNG.len(),
        );
        let mut json = json.into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        bin.resize(bin.len().next_multiple_of(4), 0);
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(json.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&json);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(&bin);
        glb
    }

    /// Many models asked for at once, as the field asks for its people and scenery: through the asset server and the IO pool the game
    /// uses, with the glTF loader the game uses. Every file loads, and no load is ever polled inside another load on one thread (the
    /// nesting that overflowed the stack).
    #[test]
    fn many_glb_loads_at_once_never_run_one_inside_another_on_an_io_thread() {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-gltf-nesting-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&dir).expect("the test makes its own folder");
        let glb = two_texture_glb();
        let files = 32;
        for i in 0..files {
            std::fs::write(dir.join(format!("m{i}.counted")), &glb).unwrap();
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }))
            .init_asset::<Image>()
            .init_asset::<Gltf>()
            .init_asset::<bevy::gltf::GltfNode>()
            .init_asset::<bevy::gltf::GltfPrimitive>()
            .init_asset::<bevy::gltf::GltfMesh>()
            .init_asset::<bevy::gltf::GltfSkin>()
            .register_asset_loader(CountedGltf(GltfLoader {
                supported_compressed_formats: bevy::image::CompressedImageFormats::NONE,
                custom_vertex_attributes: Default::default(),
                default_sampler: Default::default(),
                default_use_model_forward_direction: false,
            }));
        let server = app.world().resource::<AssetServer>().clone();
        let handles: Vec<Handle<Gltf>> = (0..files).map(|i| server.load(format!("m{i}.counted"))).collect();
        // Each file's two textures, held as the game holds what it draws (a labeled asset nobody holds is let go once its file has loaded).
        let textures: Vec<(String, Handle<Image>)> = (0..files)
            .flat_map(|i| (0..2).map(move |t| format!("m{i}.counted#{}", bevy::gltf::GltfAssetLabel::Texture(t))))
            .map(|path| (path.clone(), server.load(path)))
            .collect();
        // The loads end by themselves: each is loaded or has failed, and the test looks only then.
        while handles.iter().any(|h| matches!(server.load_state(h), LoadState::NotLoaded | LoadState::Loading)) {
            app.update();
        }
        let failed: Vec<String> = handles.iter().filter_map(|h| match server.load_state(h) {
            LoadState::Failed(e) => Some(e.to_string()),
            _ => None,
        }).collect();
        std::fs::remove_dir_all(&dir).expect("the test removes its own folder");
        assert!(failed.is_empty(), "every model loads: {failed:?}");
        let images = app.world().resource::<Assets<Image>>();
        for (path, handle) in &textures {
            assert!(images.get(handle).is_some(), "{path} is loaded");
        }
        assert_eq!(DEEPEST.load(Ordering::SeqCst), 1, "a glTF load was polled inside another glTF load on one IO thread");
    }
}
