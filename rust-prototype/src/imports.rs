//! The game's start-up lines about the player's own game files (BL-2928 step A3, design SETUP-what-to-add-again.md 3.4, S-3 and D-58). The tables
//! behind them, and their tests, live in the small crate fr3d-import-lines (its tests compile in seconds); what needs the game's own modules stays here.
pub(super) use fr3d_import_lines::{never_made, recipes_on_disk, stale_scenery, still_missing};
use std::path::Path;

/// The line when the install lacks a file the item pictures need (item_balls::missing_files: a listed picture or ball model that is gone,
/// or a listing that is gone or cannot be read): those pictures in the BAG and the shops are blank until Setup makes the files again,
/// and the player is told which (the first three; the log names all). Shown at every start while it is true.
pub(super) fn stale_items(assets: &Path) -> Option<String> {
    let files = super::item_balls::missing_files(assets, &firered_native_prototype::item_picture::Listings::read(assets));
    (!files.is_empty()).then(|| {
        let more = match files.len() {
            n if n > 3 => format!(" and {} more", n - 3),
            _ => String::new(),
        };
        let named: Vec<&str> = files.iter().take(3).map(String::as_str).collect();
        format!("This install is missing or cannot read {}{more}, so some item pictures in your bag are blank: open FireRed Reforged 3D Setup from the Start menu to make them again.", named.join(", "))
    })
}

/// The line while the new maps are not finished: the Let's Go part of Setup has made files here, and the made world has no `whole` mark
/// (world_zone::folder), so the game shows FireRed's own places instead. Shown at every start while it is true.
pub(super) fn maps_unfinished(setting: Option<std::ffi::OsString>, assets: &Path) -> Option<String> {
    // (a first install that stopped holds none of Let's Go's files: only what Setup kept for its next run)
    let begun = assets.join("letsgo").is_dir() || assets.parent().is_some_and(|install| install.join(".setup-cache").is_dir());
    let unfinished = setting.is_none() && begun && firered_native_prototype::world_zone::folder(None, assets).is_none();
    unfinished.then(|| "The new maps are not finished, so the game shows FireRed's own places. Run Setup again to finish them (FireRed Reforged 3D Setup in the Start menu).".to_string())
}

#[cfg(test)]
mod tests {
    use super::maps_unfinished;

    /// A Setup that stopped while it made the maps leaves a game that starts on the other maps: the player is told at the start.
    #[test]
    fn maps_not_finished_are_said_at_the_start() {
        let assets = std::env::temp_dir().join(format!("fr3d-maps-unfinished-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&assets);
        std::fs::create_dir_all(&assets).unwrap();
        assert_eq!(maps_unfinished(None, &assets), None, "no Let's Go files were given: nothing is missing");
        let world = assets.join("letsgo").join("world");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("index.json"), "{}").unwrap();
        let line = maps_unfinished(None, &assets).expect("a world without its mark");
        assert!(line.contains("not finished") && line.contains("Run Setup again"), "{line}");
        assert_eq!(maps_unfinished(Some("0".into()), &assets), None, "the player's own setting asks for the other maps");
        std::fs::write(world.join("whole"), "").unwrap();
        assert_eq!(maps_unfinished(None, &assets), None, "a whole world says nothing");
        std::fs::remove_dir_all(&assets).unwrap();
    }

    /// Setup puts Let's Go's files into the game only when its whole run has ended: a first install that stopped has none of them, only the
    /// folder Setup keeps beside `assets` for the next run.
    #[test]
    fn a_first_setup_that_stopped_is_said_at_the_start() {
        let install = std::env::temp_dir().join(format!("fr3d-maps-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&install);
        let assets = install.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::create_dir_all(install.join(".setup-cache")).unwrap();
        assert!(maps_unfinished(None, &assets).is_some());
        std::fs::remove_dir_all(&install).unwrap();
    }
}
