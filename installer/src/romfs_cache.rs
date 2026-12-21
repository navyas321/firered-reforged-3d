//! The unpacked Let's Go files, kept between Setup runs (owner 12-21, "Prioritize these": Setup unpacked the player's Let's Go files again at every
//! update, about 165 s on his install). They are kept in the install's own folder (`.setup-cache/letsgo-romfs`, about 6 GB) with a fingerprint of the
//! files they came from: each file's size, its modified time, and a hash of its first and of its last megabyte. A run whose files match reuses them;
//! on any mismatch (a file changed, added or removed, the cache half written, its folder damaged) the cache is refused and removed, and Setup unpacks again.
use std::path::{Path, PathBuf};

/// A megabyte: how much of each end of a file is hashed.
pub const END: u64 = 1 << 20;
/// The folder in the install that holds what is kept (Setup's own: uninstall removes it with the rest).
pub const FOLDER: &str = ".setup-cache";

pub struct Cache {
    root: PathBuf,
}

/// The fingerprint of the files the unpacked folder comes from (the game's, then its update's when it has one): one line each, with the file's size, its
/// modified time (seconds), and the SHA-1 of its first and of its last megabyte (the whole file when it is shorter).
pub fn fingerprint(files: &[&Path]) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut lines = Vec::new();
    for path in files {
        let meta = std::fs::metadata(path)?;
        let size = meta.len();
        let mtime = meta.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut f = std::fs::File::open(path)?;
        let mut hash_at = |from: u64| -> std::io::Result<String> {
            f.seek(SeekFrom::Start(from))?;
            let mut buf = Vec::new();
            (&mut f).take(END).read_to_end(&mut buf)?;
            Ok(sha1_smol::Sha1::from(&buf).digest().to_string())
        };
        let head = hash_at(0)?;
        let tail = hash_at(size.saturating_sub(END))?;
        lines.push(format!("size={size} mtime={mtime} head={head} tail={tail}"));
    }
    Ok(lines.join("\n"))
}

impl Cache {
    pub fn new(install: &Path) -> Self {
        Self { root: install.join(FOLDER).join("letsgo-romfs") }
    }

    fn fingerprint_file(&self) -> PathBuf {
        self.root.join("fingerprint.txt")
    }

    /// The kept unpacked folder when it was made from files with this fingerprint and is whole; else None, with what is kept removed
    /// (a copy that does not match is never kept beside the new one: it is 6 GB).
    pub fn lookup(&self, fingerprint: &str) -> Option<PathBuf> {
        let romfs = self.root.join("romfs");
        let kept = std::fs::read_to_string(self.fingerprint_file()).ok();
        if kept.as_deref() == Some(fingerprint) && !fingerprint.is_empty() && romfs.join("bin/archive").is_dir() {
            return Some(romfs);
        }
        if self.root.exists() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
        None
    }

    /// Keeps `unpacked` (the folder Setup just unpacked, whole) under this fingerprint and returns where it now is. The folder is moved (same drive: nothing is
    /// copied; else copied and the original removed); the fingerprint is written LAST, so a run that stops halfway leaves a folder no lookup accepts.
    pub fn store(&self, fingerprint: &str, unpacked: &Path) -> Result<PathBuf, String> {
        let _ = std::fs::remove_dir_all(&self.root);
        std::fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let romfs = self.root.join("romfs");
        if std::fs::rename(unpacked, &romfs).is_err() {
            crate::system::copy_dir(unpacked, &romfs).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_dir_all(unpacked);
        }
        let tmp = self.root.join("fingerprint.tmp");
        std::fs::write(&tmp, fingerprint).and_then(|()| std::fs::rename(&tmp, self.fingerprint_file())).map_err(|e| e.to_string())?;
        Ok(romfs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;

    fn file(dir: &Path, name: &str, len: usize, seed: u8) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, (0..len).map(|i| (i as u8).wrapping_add(seed)).collect::<Vec<u8>>()).unwrap();
        p
    }

    fn unpacked(dir: &Path) -> PathBuf {
        let p = dir.join("work/romfs");
        fs::create_dir_all(p.join("bin/archive")).unwrap();
        fs::write(p.join("bin/archive/a.bin"), b"model").unwrap();
        p
    }

    #[test]
    fn a_fingerprint_names_size_time_and_both_ends_of_each_file() {
        let t = TestDir::new("fp");
        let a = file(t.path(), "game.nsp", 3 << 20, 1);
        let fp = fingerprint(&[&a]).unwrap();
        assert!(fp.contains(&format!("size={}", 3 << 20)) && fp.contains("mtime=") && fp.contains("head=") && fp.contains("tail="), "{fp}");
        assert_eq!(fp, fingerprint(&[&a]).unwrap(), "the same file, the same fingerprint");
    }

    #[test]
    fn a_change_in_either_end_or_the_size_changes_the_fingerprint_a_change_in_the_middle_does_not() {
        let t = TestDir::new("fp2");
        let len = 4 << 20;
        let a = file(t.path(), "game.nsp", len, 1);
        let before = fingerprint(&[&a]).unwrap();
        let mut bytes = fs::read(&a).unwrap();
        let mtime = fs::metadata(&a).unwrap().modified().unwrap();
        let set_time = |p: &Path| fs::File::options().write(true).open(p).unwrap().set_modified(mtime).unwrap();
        bytes[100] ^= 1;
        fs::write(&a, &bytes).unwrap();
        set_time(&a);
        assert_ne!(fingerprint(&[&a]).unwrap(), before, "the first megabyte");
        bytes[100] ^= 1;
        bytes[len - 100] ^= 1;
        fs::write(&a, &bytes).unwrap();
        set_time(&a);
        assert_ne!(fingerprint(&[&a]).unwrap(), before, "the last megabyte");
        bytes[len - 100] ^= 1;
        bytes[len / 2] ^= 1;
        fs::write(&a, &bytes).unwrap();
        set_time(&a);
        assert_eq!(fingerprint(&[&a]).unwrap(), before, "the middle is not read (size and time stand for it)");
        fs::write(&a, &bytes[..len - 1]).unwrap();
        assert_ne!(fingerprint(&[&a]).unwrap(), before, "the size");
    }

    #[test]
    fn a_file_added_or_removed_changes_the_fingerprint() {
        let t = TestDir::new("fp3");
        let a = file(t.path(), "game.nsp", 1 << 20, 1);
        let u = file(t.path(), "update.nsp", 1 << 20, 2);
        assert_ne!(fingerprint(&[&a]).unwrap(), fingerprint(&[&a, &u]).unwrap());
        assert_ne!(fingerprint(&[&a, &u]).unwrap(), fingerprint(&[&u, &a]).unwrap(), "which is the game and which the update");
    }

    #[test]
    fn what_is_stored_is_found_again_by_its_fingerprint_and_kept_where_it_was_put() {
        let t = TestDir::new("store");
        let cache = Cache::new(&t.path().join("install"));
        let work = unpacked(t.path());
        assert!(cache.lookup("fp1").is_none(), "nothing kept yet");
        let kept = cache.store("fp1", &work).unwrap();
        assert!(kept.join("bin/archive/a.bin").is_file(), "the folder is there");
        assert!(kept.starts_with(t.path().join("install").join(".setup-cache")), "{kept:?}");
        assert!(!work.exists(), "it was moved, not copied: no second 6 GB");
        assert_eq!(cache.lookup("fp1"), Some(kept));
    }

    #[test]
    fn another_fingerprint_is_refused_and_what_was_kept_is_removed() {
        let t = TestDir::new("refuse");
        let cache = Cache::new(&t.path().join("install"));
        cache.store("fp1", &unpacked(t.path())).unwrap();
        assert!(cache.lookup("fp2").is_none(), "the files are not the same");
        assert!(cache.lookup("fp1").is_none(), "and the old copy is gone, not kept beside the new");
    }

    #[test]
    fn a_damaged_or_half_written_cache_is_refused() {
        let t = TestDir::new("damaged");
        let cache = Cache::new(&t.path().join("install"));
        let kept = cache.store("fp1", &unpacked(t.path())).unwrap();
        fs::remove_dir_all(kept.join("bin/archive")).unwrap();
        assert!(cache.lookup("fp1").is_none(), "the archive folder is gone");
        let t2 = TestDir::new("half");
        let cache2 = Cache::new(&t2.path().join("install"));
        let root = t2.path().join("install/.setup-cache/letsgo-romfs");
        fs::create_dir_all(root.join("romfs/bin/archive")).unwrap();
        assert!(cache2.lookup("fp1").is_none(), "a folder with no fingerprint file (an unpack that did not end) is refused");
    }

    #[test]
    fn a_second_store_replaces_the_first() {
        let t = TestDir::new("again");
        let cache = Cache::new(&t.path().join("install"));
        cache.store("fp1", &unpacked(t.path())).unwrap();
        let again = unpacked(t.path());
        fs::write(again.join("bin/archive/b.bin"), b"new").unwrap();
        let kept = cache.store("fp2", &again).unwrap();
        assert!(kept.join("bin/archive/b.bin").is_file());
        assert_eq!(cache.lookup("fp2"), Some(kept));
        assert!(cache.lookup("fp1").is_none());
    }
}
