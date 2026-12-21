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
