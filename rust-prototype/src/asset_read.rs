//! How the game reads its asset files: each one whole, into a buffer of the file's own size.
//!
//! Bevy's own reader goes through `async-fs` over `blocking::Unblock`, which reserves an 8 MiB buffer for every file that is being read,
//! whatever its size, and every file the game asks for is being read at once. Some thousands of small room files asked in one frame took
//! over 20 GB of memory in one step, and the game ended with "memory allocation of 8388608 bytes failed".

use bevy::asset::io::{file::FileAssetReader, AssetReader, AssetReaderError, AssetSourceBuilder, PathStream, Reader, VecReader};
use std::path::{Path, PathBuf};

struct WholeFiles {
    root: PathBuf,
    /// Everything that is not the reading of a file's bytes is Bevy's own.
    files: FileAssetReader,
}

/// The default asset source of the game, over the folder `root`: given to the app before `AssetPlugin`.
pub(super) fn source(root: &Path) -> AssetSourceBuilder {
    let root = root.to_path_buf();
    AssetSourceBuilder::default().with_reader(move || {
        let files = FileAssetReader::new(&root);
        Box::new(WholeFiles { root: files.root_path().clone(), files })
    })
}

/// The file's bytes. Read where it is asked: the asset server asks from its own pool for reading.
fn whole(path: PathBuf) -> Result<VecReader, AssetReaderError> {
    match std::fs::read(&path) {
        Ok(bytes) => Ok(VecReader::new(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(AssetReaderError::NotFound(path)),
        Err(e) => Err(e.into()),
    }
}

impl AssetReader for WholeFiles {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        whole(self.root.join(path))
    }
    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        let mut meta = path.to_path_buf().into_os_string();
        meta.push(".meta");
        whole(self.root.join(meta))
    }
    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        self.files.read_directory(path).await
    }
    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.files.is_directory(path).await
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::{io::AssetSourceId, AssetApp, AssetPlugin, AssetServer};
    use bevy::prelude::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! { static LARGEST: Cell<usize> = const { Cell::new(0) }; }
    /// The tests' allocator: the system's, noting the largest block each thread asked for.
    struct Noting;
    unsafe impl GlobalAlloc for Noting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            let _ = LARGEST.try_with(|c| c.set(c.get().max(l.size())));
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static NOTING: Noting = Noting;

    #[test]
    fn reading_an_asset_file_reserves_no_more_than_the_file() {
        let dir = std::env::temp_dir().join(format!("fr3d-asset-read-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("rooms")).unwrap();
        let bytes: Vec<u8> = (0..3000u32).map(|i| i as u8).collect();
        std::fs::write(dir.join("rooms/a.glb"), &bytes).unwrap();
        let mut app = App::new();
        app.register_asset_source(AssetSourceId::Default, super::source(&dir));
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }));
        let source = app.world().resource::<AssetServer>().get_source(AssetSourceId::Default).unwrap();
        LARGEST.set(0);
        let got = bevy::tasks::block_on(async {
            let mut reader = source.reader().read(std::path::Path::new("rooms/a.glb")).await.unwrap();
            let mut got = Vec::new();
            reader.read_to_end(&mut got).await.unwrap();
            got
        });
        let largest = LARGEST.get();
        assert_eq!(got, bytes);
        assert!(largest < 64 * 1024, "reading a file of 3000 bytes reserved a block of {largest} bytes");
        assert!(matches!(
            bevy::tasks::block_on(source.reader().read(std::path::Path::new("rooms/none.glb"))),
            Err(bevy::asset::io::AssetReaderError::NotFound(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
