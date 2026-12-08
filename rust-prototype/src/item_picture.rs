//! Which picture an item shows (D-592, 0.19.0). The owner: "Use Let's Go 3D models and FireRed images only as backup". The order, first
//! file that exists wins:
//! 1. a Let's Go `ob` 3D model rendered to the icon (`letsgo_items/render/<key>.png`, tools/letsgo/render_item_models.py: the balls),
//! 2. Let's Go's own item icon (`letsgo_items/<key>.png`, tools/letsgo/import_letsgo_items.py),
//! 3. FireRed's icon (`items/icons/<key>.png`),
//! 4. the drawn family picture (ui_icons::Icon).
//!
//! `<key>` is the item's English name with every letter and digit lowercased and the rest left out (import_letsgo_items.norm).

/// What an item draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// A file under the assets folder: Let's Go's render, Let's Go's icon, or FireRed's icon.
    File(String),
    /// None of the three exists: the drawn family picture.
    Drawn,
}

/// An item's name as the files are keyed: letters and digits, lowercase, the accented e an e.
pub fn key(name: &str) -> String {
    name.chars().filter_map(|c| match c {
        'é' | 'É' | '\u{fffd}' => Some('e'),
        c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
        _ => None,
    }).collect()
}

/// The files to try for an item, best first.
pub fn candidates(name: &str) -> [String; 3] {
    let k = key(name);
    [format!("letsgo_items/render/{k}.png"), format!("letsgo_items/{k}.png"), format!("items/icons/{k}.png")]
}

/// The first of `candidates` that `exists`; `Drawn` when none does (or the item has no name).
pub fn pick(name: &str, exists: &dyn Fn(&str) -> bool) -> Pick {
    if key(name).is_empty() {
        return Pick::Drawn;
    }
    candidates(name).into_iter().find(|f| exists(f)).map_or(Pick::Drawn, Pick::File)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_match_the_importer() {
        assert_eq!(key("POKé BALL"), "pokeball");
        assert_eq!(key("X SP. ATK"), "xspatk");
        assert_eq!(key("???"), "");
    }

    #[test]
    fn the_order_is_render_then_lets_go_icon_then_firered_then_drawn() {
        fn has<'a>(set: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
            move |f| set.iter().any(|s| *s == f)
        }
        let all = ["letsgo_items/render/masterball.png", "letsgo_items/masterball.png", "items/icons/masterball.png"];
        assert_eq!(pick("MASTER BALL", &has(&all)), Pick::File(all[0].into()));
        assert_eq!(pick("MASTER BALL", &has(&all[1..])), Pick::File(all[1].into()));
        assert_eq!(pick("MASTER BALL", &has(&all[2..])), Pick::File(all[2].into()));
        assert_eq!(pick("MASTER BALL", &has(&[])), Pick::Drawn);
        assert_eq!(pick("", &|_| true), Pick::Drawn);
    }

    /// The one real-path test (D-592): an assets folder that holds only a FireRed icon for an item (what a Setup with no Let's Go
    /// items leaves) gives that icon, found the way the BAG, shops, summary and party card look for it, on the disk.
    #[test]
    fn an_item_with_only_a_firered_icon_shows_that_icon() {
        let root = std::env::temp_dir().join(format!("fr3d-item-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("items/icons")).unwrap();
        std::fs::write(root.join("items/icons/potion.png"), b"png").unwrap();
        let on_disk = |f: &str| root.join(f).is_file();
        assert_eq!(pick("POTION", &on_disk), Pick::File("items/icons/potion.png".into()));
        // An item it has no picture for stays drawn; a Let's Go icon added in front wins.
        assert_eq!(pick("ANTIDOTE", &on_disk), Pick::Drawn);
        std::fs::create_dir_all(root.join("letsgo_items")).unwrap();
        std::fs::write(root.join("letsgo_items/potion.png"), b"png").unwrap();
        assert_eq!(pick("POTION", &on_disk), Pick::File("letsgo_items/potion.png".into()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
