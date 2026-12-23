//! D-1426: a Setup that was stopped goes on from every map and room that is whole. The scenery folder a stopped run was making is kept in the
//! install's `.setup-cache/letsgo-made`, with a stamp (this Setup, these game files, what was asked for), and handed to the next run that has the
//! same stamp. Which maps and rooms in it are whole is the importer's to say (tools/letsgo/goes_on.py): a half-written one is made again.

use std::path::{Path, PathBuf};

/// In the work folder while the scripts run: the install's folder on the first line, the stamp after it. Gone once they have ended well.
const MARKER: &str = "goes-on.txt";

fn kept(install: &Path) -> PathBuf {
    install.join(crate::romfs_cache::FOLDER).join("letsgo-made")
}

fn made(work: &Path) -> PathBuf {
    ["importer", "repo", "rust-prototype", "assets", "letsgo"].iter().fold(work.to_path_buf(), |p, s| p.join(s))
}

/// What a kept folder was made for: any difference and it is not used.
pub fn stamp(game_files: &str, scripts: &[&str], field_maps: Option<&str>, rooms: Option<&str>) -> String {
    format!("setup={}\ngame={game_files}\nscripts={}\nmaps={}\nrooms={}\n", env!("CARGO_PKG_VERSION"), scripts.join(","), field_maps.unwrap_or("*"), rooms.unwrap_or("*"))
}

/// The scripts are about to run over the work folder's scenery: from here a stop keeps it.
pub fn begin(work: &Path, install: &Path, stamp: &str) {
    let _ = std::fs::write(work.join(MARKER), format!("{}\n{stamp}", install.display()));
}

/// The scripts ended well: nothing is kept, and the importer's room records do not go into the game.
pub fn end(work: &Path, install: &Path) {
    let _ = std::fs::remove_file(work.join(MARKER));
    let _ = std::fs::remove_dir_all(made(work).join("rooms").join(".made"));
    let _ = std::fs::remove_dir_all(kept(install));
}

/// Moves the scenery of a stopped run's work folder into the install, ahead of the work folder's removal. Nothing is done for a folder whose
/// scripts were not running, or for an install without its `.setup-cache` (an uninstalled one must not be written into).
pub fn keep(work: &Path) {
    let Ok(text) = std::fs::read_to_string(work.join(MARKER)) else { return };
    let Some((install, stamp)) = text.split_once('\n') else { return };
    let (install, made) = (Path::new(install), made(work));
    if !made.is_dir() || !install.join(crate::romfs_cache::FOLDER).is_dir() {
        return;
    }
    let root = kept(install);
    let _ = std::fs::remove_dir_all(&root);
    // The stamp is written last: a copy that stops halfway leaves a folder no run takes.
    if std::fs::create_dir_all(&root).is_ok() && move_folder(&made, &root.join("letsgo")) {
        let tmp = root.join("stamp.tmp");
        let _ = std::fs::write(&tmp, stamp).and_then(|()| std::fs::rename(&tmp, root.join("stamp.txt")));
    }
    let _ = std::fs::remove_file(work.join(MARKER));
}

/// Puts the kept scenery at `into` (the work folder's) when its stamp is this run's; whatever is kept is gone afterwards.
pub fn take(install: &Path, stamp: &str, into: &Path) -> bool {
    let root = kept(install);
    let ours = std::fs::read_to_string(root.join("stamp.txt")).is_ok_and(|s| s == stamp) && root.join("letsgo").is_dir();
    let taken = ours && {
        let _ = std::fs::remove_dir_all(into);
        into.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && move_folder(&root.join("letsgo"), into)
    };
    let _ = std::fs::remove_dir_all(&root);
    taken
}

/// By a rename on one drive, else by a copy; a copy that fails leaves nothing behind.
fn move_folder(from: &Path, to: &Path) -> bool {
    if std::fs::rename(from, to).is_ok() {
        return true;
    }
    let copied = crate::system::copy_dir(from, to).is_ok();
    if !copied {
        let _ = std::fs::remove_dir_all(to);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;

    fn folders(t: &TestDir) -> (PathBuf, PathBuf, PathBuf) {
        let (install, work) = (t.path().join("install"), t.path().join("work"));
        fs::create_dir_all(install.join(crate::romfs_cache::FOLDER)).unwrap();
        let scenery = made(&work);
        fs::create_dir_all(scenery.join("rooms/.made")).unwrap();
        fs::write(scenery.join("pallet_0.glb"), b"whole map").unwrap();
        fs::write(scenery.join("rooms/.made/bedroom.json"), b"{}").unwrap();
        (install, work, scenery)
    }

    #[test]
    fn a_stop_keeps_the_scenery_and_the_same_run_takes_it_up() {
        let t = TestDir::new("goes-on");
        let (install, work, _) = folders(&t);
        let s = stamp("game", &["a.py"], None, None);
        begin(&work, &install, &s);
        keep(&work);
        let into = t.path().join("next/letsgo");
        assert!(take(&install, &s, &into));
        assert_eq!(fs::read(into.join("pallet_0.glb")).unwrap(), b"whole map");
        assert!(into.join("rooms/.made/bedroom.json").is_file(), "the importer reads its records");
        assert!(!kept(&install).exists(), "handed over once");
    }

    #[test]
    fn another_setup_game_or_choice_does_not_take_it_and_it_is_removed() {
        let t = TestDir::new("goes-on-stamp");
        let (install, work, _) = folders(&t);
        begin(&work, &install, &stamp("game", &["a.py"], None, None));
        keep(&work);
        let into = t.path().join("next/letsgo");
        assert!(!take(&install, &stamp("other game", &["a.py"], None, None), &into));
        assert!(!into.exists() && !kept(&install).exists());
        assert_ne!(stamp("g", &["a.py"], None, None), stamp("g", &["a.py"], Some("pallet"), None));
    }

    #[test]
    fn a_folder_the_scripts_never_ran_over_is_not_kept() {
        let t = TestDir::new("goes-on-half-copy");
        let (install, work, scenery) = folders(&t);
        keep(&work);
        assert!(scenery.is_dir() && !kept(&install).exists(), "stopped while the game's files were being copied");
    }

    #[test]
    fn a_keep_that_stopped_before_its_stamp_is_taken_by_no_run() {
        let t = TestDir::new("goes-on-no-stamp");
        let (install, _, _) = folders(&t);
        fs::create_dir_all(kept(&install).join("letsgo")).unwrap();
        assert!(!take(&install, &stamp("game", &[], None, None), &t.path().join("next/letsgo")));
    }

    #[test]
    fn a_run_that_ended_well_leaves_nothing_and_no_record_goes_into_the_game() {
        let t = TestDir::new("goes-on-end");
        let (install, work, scenery) = folders(&t);
        begin(&work, &install, "s");
        fs::create_dir_all(kept(&install)).unwrap();
        end(&work, &install);
        assert!(!scenery.join("rooms/.made").exists() && !kept(&install).exists());
        keep(&work);
        assert!(scenery.is_dir() && !kept(&install).exists());
    }

    #[test]
    fn an_uninstalled_game_is_not_written_into() {
        let t = TestDir::new("goes-on-uninstalled");
        let (install, work, _) = folders(&t);
        begin(&work, &install, "s");
        fs::remove_dir_all(&install).unwrap();
        keep(&work);
        assert!(!install.exists());
    }
}
