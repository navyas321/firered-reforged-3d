//! Which picture an item shows (D-592, 0.19.0). The owner: "Use Let's Go 3D models and FireRed images only as backup". The order, first
//! file that exists wins:
//! 1. a Let's Go `ob` 3D model rendered to the icon (`letsgo/items/render/<key>.png`, tools/letsgo/render_item_models.py: the balls),
//! 2. Let's Go's own item icon (`letsgo/items/<key>.png`, tools/letsgo/import_letsgo_items.py),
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
    [format!("letsgo/items/render/{k}.png"), format!("letsgo/items/{k}.png"), format!("items/icons/{k}.png")]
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
        let has = |set: &'static [&'static str]| move |f: &str| set.contains(&f);
        let all = ["letsgo/items/render/masterball.png", "letsgo/items/masterball.png", "items/icons/masterball.png"];
        assert_eq!(pick("MASTER BALL", &has(&all)), Pick::File(all[0].into()));
        assert_eq!(pick("MASTER BALL", &has(&all[1..])), Pick::File(all[1].into()));
        assert_eq!(pick("MASTER BALL", &has(&all[2..])), Pick::File(all[2].into()));
        assert_eq!(pick("MASTER BALL", &has(&[])), Pick::Drawn);
        assert_eq!(pick("", &|_| true), Pick::Drawn);
    }
}
