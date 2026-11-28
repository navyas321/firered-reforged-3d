//! The game and its import tools travel inside the setup exe: a zip appended after the program,
//! followed by a 16-byte trailer (zip length, little-endian u64, then the magic below).
//! `--payload <zip>` uses a separate zip instead (development and tests).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 8] = b"FR3DPAY1";

/// A window onto part of a file, so the zip reader sees only the appended archive.
pub struct Region {
    file: File,
    start: u64,
    len: u64,
    pos: u64,
}

impl Read for Region {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.len.saturating_sub(self.pos);
        let n = (buf.len() as u64).min(left) as usize;
        if n == 0 {
            return Ok(0);
        }
        self.file.seek(SeekFrom::Start(self.start + self.pos))?;
        let read = self.file.read(&mut buf[..n])?;
        self.pos += read as u64;
        Ok(read)
    }
}

impl Seek for Region {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let next = match to {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::End(n) => self.len as i128 + n as i128,
            SeekFrom::Current(n) => self.pos as i128 + n as i128,
        };
        if next < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

pub type Archive = zip::ZipArchive<Region>;

/// Where the payload lives: this exe (normal) or a zip given on the command line.
#[derive(Clone, Debug)]
pub struct Source {
    pub path: PathBuf,
    appended: bool,
}

impl Source {
    pub fn locate(override_zip: Option<PathBuf>) -> Result<Self, String> {
        if let Some(path) = override_zip {
            return Ok(Self { path, appended: false });
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(Self { path: exe, appended: true })
    }

    pub fn open(&self) -> Result<Archive, String> {
        let damaged = "This setup file is incomplete or damaged. Download it again.".to_string();
        let mut file = File::open(&self.path).map_err(|_| damaged.clone())?;
        let total = file.metadata().map_err(|_| damaged.clone())?.len();
        let (start, len) = if self.appended {
            if total < 16 {
                return Err(damaged);
            }
            let mut trailer = [0u8; 16];
            file.seek(SeekFrom::Start(total - 16)).and_then(|_| file.read_exact(&mut trailer)).map_err(|_| damaged.clone())?;
            if &trailer[8..16] != MAGIC {
                return Err(damaged);
            }
            let len = u64::from_le_bytes(trailer[0..8].try_into().unwrap());
            // checked: a corrupt trailer must not overflow into a 'valid' length
            if len.checked_add(16).is_none_or(|n| n > total) {
                return Err(damaged);
            }
            (total - 16 - len, len)
        } else {
            (0, total)
        };
        zip::ZipArchive::new(Region { file, start, len, pos: 0 }).map_err(|_| damaged)
    }
}

/// Version string the payload carries (`version.txt`), e.g. "0.2.0".
pub fn version(archive: &mut Archive) -> String {
    let mut text = String::new();
    if let Ok(mut f) = archive.by_name("version.txt") {
        let _ = f.read_to_string(&mut text);
    }
    text.trim().to_string()
}

/// Total uncompressed size of the entries under `prefix`.
pub fn size_of(archive: &mut Archive, prefix: &str) -> u64 {
    (0..archive.len())
        .filter_map(|i| {
            let f = archive.by_index(i).ok()?;
            f.name().ok().filter(|n| n.starts_with(prefix)).map(|_| f.size())
        })
        .sum()
}

/// Extracts every entry under `prefix` into `dest` (prefix stripped). `keep(rel)` returning true
/// skips files that already exist there (the player's settings). `progress(bytes_done)` is
/// called as data is written; returning false cancels.
pub fn extract(
    archive: &mut Archive,
    prefix: &str,
    dest: &Path,
    keep: impl Fn(&str) -> bool,
    mut progress: impl FnMut(u64) -> bool,
) -> Result<(), String> {
    let mut done = 0u64;
    let mut buf = vec![0u8; 1 << 20];
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?.into_owned();
        let Some(rel) = name.strip_prefix(prefix).map(str::to_owned) else { continue };
        if rel.is_empty() {
            continue;
        }
        // Reject anything that would land outside the destination.
        let Some(safe) = entry.enclosed_name() else { return Err(format!("unsafe path in setup data: {rel}")) };
        let target = dest.join(safe.strip_prefix(prefix.trim_end_matches('/')).unwrap_or(&safe));
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            continue;
        }
        if target.exists() && keep(&rel) {
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let tmp = target.with_extension("setup-tmp");
        // Any failure (read, write, full disk, cancel) removes the half-written file.
        let written = (|| -> Result<(), String> {
            let mut out = File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
            loop {
                let n = entry.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    return Ok(());
                }
                io::Write::write_all(&mut out, &buf[..n]).map_err(|e| format!("{}: {e}", tmp.display()))?;
                done += n as u64;
                if !progress(done) {
                    return Err(crate::install::CANCELLED.into());
                }
            }
        })();
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        std::fs::rename(&tmp, &target).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("{}: {e}", target.display())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn appended_payload_round_trips_and_keeps_existing_settings() {
        let guard = crate::testdir::TestDir::new("payload");
        let dir = guard.path().to_path_buf();
        let mut zip_bytes = Vec::new();
        {
            let mut w = zip::ZipWriter::new(io::Cursor::new(&mut zip_bytes));
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("version.txt", o).unwrap();
            w.write_all(b"9.8.7\n").unwrap();
            w.start_file("game/a/b.txt", o).unwrap();
            w.write_all(b"hello").unwrap();
            w.start_file("game/config.ini", o).unwrap();
            w.write_all(b"default").unwrap();
            w.start_file("importer/x.py", o).unwrap();
            w.write_all(b"print(1)").unwrap();
            w.finish().unwrap();
        }
        let exe = dir.join("setup.exe");
        let mut f = File::create(&exe).unwrap();
        f.write_all(b"MZ pretend program bytes").unwrap();
        f.write_all(&zip_bytes).unwrap();
        f.write_all(&(zip_bytes.len() as u64).to_le_bytes()).unwrap();
        f.write_all(MAGIC).unwrap();
        drop(f);

        let src = Source { path: exe, appended: true };
        let mut archive = src.open().unwrap();
        assert_eq!(version(&mut archive), "9.8.7");
        assert_eq!(size_of(&mut archive, "game/"), 12);
        let out = dir.join("install");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("config.ini"), "mine").unwrap();
        extract(&mut archive, "game/", &out, |rel| rel == "config.ini", |_| true).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("a/b.txt")).unwrap(), "hello");
        assert_eq!(std::fs::read_to_string(out.join("config.ini")).unwrap(), "mine");
        assert!(!out.join("x.py").exists());

        // A truncated download is reported, not crashed on.
        let cut = dir.join("cut.exe");
        std::fs::write(&cut, b"MZ no payload here").unwrap();
        assert!(Source { path: cut, appended: true }.open().is_err());

        // A trailer whose length would overflow is "damaged", not a huge read.
        let evil = dir.join("evil.exe");
        let mut f = File::create(&evil).unwrap();
        f.write_all(b"MZ ").unwrap();
        f.write_all(&u64::MAX.to_le_bytes()).unwrap();
        f.write_all(MAGIC).unwrap();
        drop(f);
        assert!(Source { path: evil, appended: true }.open().is_err());

        // Cancelling mid-copy leaves no half-written ".setup-tmp" file behind.
        let mut archive = src.open().unwrap();
        let out2 = dir.join("install2");
        std::fs::create_dir_all(&out2).unwrap();
        assert!(extract(&mut archive, "game/", &out2, |_| false, |_| false).is_err());
        let leftovers: Vec<_> = walk(&out2).into_iter().filter(|p| p.extension().is_some_and(|e| e == "setup-tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
        }
        out
    }
}
