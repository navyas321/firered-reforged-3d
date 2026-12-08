//! Which picture an item shows (D-592, 0.19.0). The owner: "Use Let's Go 3D models and FireRed images only as backup". The order, first
//! one there wins:
//! 1. its Let's Go model, drawn by the game (the five balls Let's Go has a model of: src/item_balls.rs, in Let's Go's own view),
//! 2. Let's Go's own item icon (`letsgo_items/<key>.png`, tools/letsgo/import_letsgo_items.py),
//! 3. FireRed's icon (`items/icons/<key>.png`, tools/import_item_icons.py),
//! 4. the drawn family picture (ui_icons::Icon).
//!
//! `<key>` is the item's constant lowercase without ITEM_ (ITEM_PARALYZE_HEAL -> `paralyze_heal`): both importers write that name, and the
//! Let's Go one finds which Let's Go picture an item is by tools/letsgo/item_twins.json, never by the English name (Let's Go renamed some:
//! X SPECIAL is its X Sp. Atk).

/// What an item draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The picture the game draws from the item's Let's Go model, by the item's key.
    Model(String),
    /// A file under the assets folder: Let's Go's icon or FireRed's icon.
    File(String),
    /// Neither exists: the drawn family picture.
    Drawn,
}

/// The name an item's pictures are filed under: its constant (`itemId`) lowercase without ITEM_; None for the table's unused rows (ITEM_NONE)
/// and anything that is not an item constant.
pub fn key(constant: &str) -> Option<String> {
    constant.strip_prefix("ITEM_").filter(|k| !k.is_empty() && *k != "NONE").map(str::to_ascii_lowercase)
}

/// The files to try for an item, best first.
pub fn candidates(key: &str) -> [String; 2] {
    [format!("letsgo_items/{key}.png"), format!("items/icons/{key}.png")]
}

/// `Model` when the game draws the item from its model (`modelled`, by key), else the first of `candidates` that `exists`; `Drawn` when
/// none is there (or `constant` is no item's).
pub fn pick(constant: &str, modelled: &dyn Fn(&str) -> bool, exists: &dyn Fn(&str) -> bool) -> Pick {
    let Some(k) = key(constant) else { return Pick::Drawn };
    if modelled(&k) {
        return Pick::Model(k);
    }
    candidates(&k).into_iter().find(|f| exists(f)).map_or(Pick::Drawn, Pick::File)
}

/// How far a camera of vertical field of view `fov` (radians) stands from the middle of a ball of `radius` for the ball's outline to
/// span `fill` of the picture's height: the outline is the cone touching the sphere, of half angle a = asin(radius / distance), and
/// spans tan(a) / tan(fov / 2) of the picture; so tan(a) = x = fill tan(fov / 2) and distance = radius / sin(atan x) = radius sqrt(1 + x^2) / x.
pub fn ball_distance(radius: f32, fov: f32, fill: f32) -> f32 {
    let x = fill * (fov * 0.5).tan();
    radius * (1. + x * x).sqrt() / x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_items_key_is_its_constant() {
        assert_eq!(key("ITEM_PARALYZE_HEAL").as_deref(), Some("paralyze_heal"));
        assert_eq!(key("ITEM_POKE_BALL").as_deref(), Some("poke_ball"));
        assert_eq!(key("ITEM_NONE"), None);
        assert_eq!(key("MOVE_TACKLE"), None);
    }

    #[test]
    fn the_order_is_model_then_lets_go_icon_then_firered_then_drawn() {
        fn has<'a>(set: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
            move |f| set.iter().any(|s| *s == f)
        }
        let all = ["letsgo_items/master_ball.png", "items/icons/master_ball.png"];
        assert_eq!(pick("ITEM_MASTER_BALL", &|_| false, &has(&all)), Pick::File(all[0].into()));
        assert_eq!(pick("ITEM_MASTER_BALL", &|_| false, &has(&all[1..])), Pick::File(all[1].into()));
        assert_eq!(pick("ITEM_MASTER_BALL", &|_| false, &has(&[])), Pick::Drawn);
        assert_eq!(pick("ITEM_NONE", &|_| true, &|_| true), Pick::Drawn);
        // A ball the game draws from its model goes before both files.
        assert_eq!(pick("ITEM_MASTER_BALL", &|k| k == "master_ball", &has(&all)), Pick::Model("master_ball".into()));
        assert_eq!(pick("ITEM_POTION", &|k| k == "master_ball", &|_| true), Pick::File("letsgo_items/potion.png".into()));
    }

    /// The ball of Let's Go's real size (battle_stage BALL_RADIUS 0.0423 m), Let's Go's lens and its icons' 18 of 32 pixels: the camera
    /// stands 0.31330308 m from its middle (radius sqrt(1 + x^2) / x with x = 0.5625 tan(0.237663) = 0.13626066, in f32).
    #[test]
    fn the_ball_stands_where_its_outline_spans_the_fill() {
        assert_eq!(ball_distance(0.0423, 0.475_326, 18. / 32.).to_bits(), 1_050_700_099);
    }

    /// Setup's names are the game's: every row of the table the Let's Go importer files pictures by is an item of the game's own data
    /// (FireRed's and the ones the game adds), and the game looks that item up under the very file the importer writes.
    #[test]
    fn the_importers_files_are_the_names_the_game_looks_up() {
        let data = crate::core::Data::source();
        let table: serde_json::Value = serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/letsgo/item_twins.json"))).unwrap();
        let rows = table["items"].as_array().unwrap();
        assert_eq!(rows.len(), 232);
        for r in rows {
            let constant = r["firered"].as_str().unwrap();
            let id = data.ids[constant];
            assert_eq!(data.items[&id].fields["itemId"].as_str(), Some(constant));
            assert_eq!(key(constant).as_deref(), r["file"].as_str(), "{constant}");
        }
        // The four the reviewer named, by the number Let's Go files each under.
        let lg = |c: &str| rows.iter().find(|r| r["firered"] == c).map(|r| r["letsgo"].as_u64().unwrap());
        assert_eq!(["ITEM_PARALYZE_HEAL", "ITEM_X_SPECIAL", "ITEM_ELIXIR", "ITEM_MAX_ELIXIR"].map(lg), [Some(22), Some(61), Some(40), Some(41)]);
    }

    /// The one real-path test (D-592): an assets folder that holds only a FireRed icon for an item (what a Setup with no Let's Go
    /// items leaves) gives that icon, found the way the BAG and shops look for it, on the disk.
    #[test]
    fn an_item_with_only_a_firered_icon_shows_that_icon() {
        let root = std::env::temp_dir().join(format!("fr3d-item-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("items/icons")).unwrap();
        std::fs::write(root.join("items/icons/potion.png"), b"png").unwrap();
        let on_disk = |f: &str| root.join(f).is_file();
        assert_eq!(pick("ITEM_POTION", &|_| false, &on_disk), Pick::File("items/icons/potion.png".into()));
        // An item it has no picture for stays drawn; a Let's Go icon added in front wins.
        assert_eq!(pick("ITEM_ANTIDOTE", &|_| false, &on_disk), Pick::Drawn);
        std::fs::create_dir_all(root.join("letsgo_items")).unwrap();
        std::fs::write(root.join("letsgo_items/potion.png"), b"png").unwrap();
        assert_eq!(pick("ITEM_POTION", &|_| false, &on_disk), Pick::File("letsgo_items/potion.png".into()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
