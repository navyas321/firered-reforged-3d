//! Which picture an item shows (D-592, 0.19.0). The owner: "Use Let's Go 3D models and FireRed images only as backup". The order, first
//! one Setup's listings name wins:
//! 1. its Let's Go model, drawn by the game (the five balls Let's Go has a model of: src/item_balls.rs, in Let's Go's own view),
//! 2. Let's Go's own item icon (`letsgo_items/<key>.png`, tools/letsgo/import_letsgo_items.py),
//! 3. FireRed's icon (`items/icons/<key>.png`, tools/import_item_icons.py),
//! 4. the drawn family picture (ui_icons::Icon).
//!
//! `<key>` is the item's constant lowercase without ITEM_ (ITEM_PARALYZE_HEAL -> `paralyze_heal`): both importers write that name, and the
//! Let's Go one finds which Let's Go picture an item is by tools/letsgo/item_twins.json, never by the English name (Let's Go renamed some:
//! X SPECIAL is its X Sp. Atk).
//!
//! The choice is made from what Setup made, as its listings say (letsgo_items/items.json, items/icons/icons.json), never from which files
//! are on the disk: an item a listing names shows that picture, and when the file is gone the picture is blank (never the next one in
//! its place), the log names the file (`Listings::gaps`) and Setup makes the group again (installer notes.rs: the group is "damaged").
//! A listing Setup made (its folder's import.json has the group's note) that is gone or cannot be read leaves every item blank: which items
//! it names is not known.
use std::collections::BTreeMap;
use std::path::Path;

/// What an item draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The picture the game draws from the item's Let's Go model, by the item's key.
    Model(String),
    /// A file under the assets folder a listing names: Let's Go's icon or FireRed's icon.
    File(String),
    /// Nothing: a listing Setup made is gone or cannot be read, so which picture the item has is not known (Setup makes it again).
    Blank,
    /// No listing names the item: the drawn family picture.
    Drawn,
}

/// The name an item's pictures are filed under: its constant (`itemId`) lowercase without ITEM_; None for the table's unused rows (ITEM_NONE)
/// and anything that is not an item constant.
pub fn key(constant: &str) -> Option<String> {
    constant.strip_prefix("ITEM_").filter(|k| !k.is_empty() && *k != "NONE").map(str::to_ascii_lowercase)
}

/// What one importer's listing says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing {
    /// Setup did not make this group (its folder has no note of it): the game does without it.
    NotMade,
    /// Setup made it, but the listing (this file) is gone or cannot be read.
    Unreadable(String),
    /// {the item's key: its picture's file}.
    Lists(BTreeMap<String, String>),
}

/// Let's Go's view of a ball, as the importer wrote it (items.json `ball_view`, tools/letsgo/import_letsgo_items.py), and the balls the
/// game draws from their models in it.
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub struct BallView {
    /// The camera's turn, x, y, z, w.
    pub rotation: [f32; 4],
    /// Its vertical field of view, radians.
    pub fov: f32,
    /// The share of the picture's side the ball spans.
    pub fill: f32,
    /// {the item's key: the model's key} of the balls with a model.
    pub balls: BTreeMap<String, String>,
}

/// Both importers' listings, and Let's Go's view of the balls the game draws (None without a readable Let's Go listing).
#[derive(Clone, Debug, PartialEq)]
pub struct Listings {
    pub letsgo: Listing,
    pub firered: Listing,
    pub view: Option<BallView>,
}

/// The listing files, under the assets folder, and the group each is the listing of (installer/recipes.json).
pub const LETSGO_LISTING: &str = "letsgo_items/items.json";
pub const FIRERED_LISTING: &str = "items/icons/icons.json";

#[derive(serde::Deserialize)]
struct LetsGoFile {
    items: BTreeMap<String, LetsGoItem>,
    ball_view: BallView,
}
#[derive(serde::Deserialize)]
struct LetsGoItem {
    file: String,
}
#[derive(serde::Deserialize)]
struct FireRedFile {
    items: BTreeMap<String, serde::de::IgnoredAny>,
}

/// A file of the install: None when it is not there, its text when it is read. Any other failure to read it (a file that is there and
/// cannot be read) is the error, never taken for "not there".
fn read_file(path: &Path) -> Result<Option<String>, std::io::Error> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether Setup made `group` into `folder` (the folder's import.json holds its note, installer notes.rs): false with no import.json; an
/// import.json that is there and cannot be read or is not Setup's JSON is the error (which groups it notes is not known).
fn made(assets: &Path, folder: &str, group: &str) -> Result<bool, ()> {
    match read_file(&assets.join(folder).join("import.json")) {
        Ok(None) => Ok(false),
        Ok(Some(t)) => serde_json::from_str::<serde_json::Value>(&t).map(|notes| notes.as_array().into_iter().flatten().any(|n| n["group"] == group)).map_err(|_| ()),
        Err(_) => Err(()),
    }
}

impl Listings {
    /// The listings of the install whose assets folder is `assets`. A listing that is there is read whether or not a note says so (an
    /// install from before the notes); one that is there and cannot be read or parsed is `Unreadable`; one that is not there is `Unreadable`
    /// when a note says Setup made it (or the note itself cannot be read: then which groups were made is not known), else `NotMade`.
    pub fn read(assets: &Path) -> Self {
        let (letsgo, view) = match read_file(&assets.join(LETSGO_LISTING)) {
            Ok(Some(t)) => match serde_json::from_str::<LetsGoFile>(&t) {
                Ok(l) => (Listing::Lists(l.items.into_iter().map(|(k, i)| (k, i.file)).collect()), Some(l.ball_view)),
                Err(_) => (Listing::Unreadable(LETSGO_LISTING.into()), None),
            },
            Err(_) => (Listing::Unreadable(LETSGO_LISTING.into()), None),
            Ok(None) => match made(assets, "letsgo_items", "letsgo_items") {
                Ok(false) => (Listing::NotMade, None),
                Ok(true) => (Listing::Unreadable(LETSGO_LISTING.into()), None),
                Err(()) => (Listing::Unreadable("letsgo_items/import.json".into()), None),
            },
        };
        let firered = match read_file(&assets.join(FIRERED_LISTING)) {
            Ok(Some(t)) => match serde_json::from_str::<FireRedFile>(&t) {
                Ok(l) => Listing::Lists(l.items.into_keys().map(|k| { let f = format!("items/icons/{k}.png"); (k, f) }).collect()),
                Err(_) => Listing::Unreadable(FIRERED_LISTING.into()),
            },
            Err(_) => Listing::Unreadable(FIRERED_LISTING.into()),
            Ok(None) => match made(assets, "items", "firered_items") {
                Ok(false) => Listing::NotMade,
                Ok(true) => Listing::Unreadable(FIRERED_LISTING.into()),
                Err(()) => Listing::Unreadable("items/import.json".into()),
            },
        };
        Listings { letsgo, firered, view }
    }

    fn modelled(&self, key: &str) -> bool {
        self.view.as_ref().is_some_and(|v| v.balls.contains_key(key))
    }

    /// What the listings name that the install does not have: a listing that is gone or cannot be read, and each listed picture file not
    /// on the disk. Setup's rule (installer notes.rs `files_missing`): Let's Go's icons of the balls it draws from models are not needed
    /// (item_balls checks the models); FireRed's listing needs every icon it names.
    pub fn gaps(&self, assets: &Path) -> Vec<String> {
        let mut gaps = Vec::new();
        for (l, lets_go) in [(&self.letsgo, true), (&self.firered, false)] {
            match l {
                Listing::NotMade => {}
                Listing::Unreadable(f) => gaps.push(f.clone()),
                Listing::Lists(files) => gaps.extend(files.iter().filter(|(k, f)| !(lets_go && self.modelled(k)) && !assets.join(f).is_file()).map(|(_, f)| f.clone())),
            }
        }
        gaps
    }
}

/// The item's picture by the owner's order, from the listings: `Model` for a ball the game draws, else the first listing that names it
/// (Let's Go's, then FireRed's); `Blank` when a listing Setup made cannot be read (it might have named the item); `Drawn` when none
/// names it (or `constant` is no item's).
pub fn pick(constant: &str, listings: &Listings) -> Pick {
    let Some(k) = key(constant) else { return Pick::Drawn };
    if listings.modelled(&k) {
        return Pick::Model(k);
    }
    for l in [&listings.letsgo, &listings.firered] {
        match l {
            Listing::NotMade => {}
            Listing::Unreadable(_) => return Pick::Blank,
            Listing::Lists(files) => {
                if let Some(f) = files.get(&k) {
                    return Pick::File(f.clone());
                }
            }
        }
    }
    Pick::Drawn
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

    fn lists(pairs: &[(&str, &str)]) -> Listing {
        Listing::Lists(pairs.iter().map(|(k, f)| (k.to_string(), f.to_string())).collect())
    }

    #[test]
    fn the_order_is_model_then_lets_go_icon_then_firered_then_drawn() {
        let mut l = Listings { letsgo: lists(&[("master_ball", "letsgo_items/master_ball.png"), ("potion", "letsgo_items/potion.png")]), firered: lists(&[("master_ball", "items/icons/master_ball.png"), ("antidote", "items/icons/antidote.png")]), view: None };
        assert_eq!(pick("ITEM_MASTER_BALL", &l), Pick::File("letsgo_items/master_ball.png".into()));
        assert_eq!(pick("ITEM_ANTIDOTE", &l), Pick::File("items/icons/antidote.png".into()));
        assert_eq!(pick("ITEM_ESCAPE_ROPE", &l), Pick::Drawn);
        assert_eq!(pick("ITEM_NONE", &l), Pick::Drawn);
        // A ball the game draws from its model goes before both files.
        l.view = Some(BallView { rotation: [0., 0., 0., 1.], fov: 0.5, fill: 0.5, balls: BTreeMap::from([("master_ball".into(), "ball_master".into())]) });
        assert_eq!(pick("ITEM_MASTER_BALL", &l), Pick::Model("master_ball".into()));
        assert_eq!(pick("ITEM_POTION", &l), Pick::File("letsgo_items/potion.png".into()));
        // A listing Setup made that cannot be read: blank, never FireRed's icon or the drawn picture in its place.
        l.letsgo = Listing::Unreadable(LETSGO_LISTING.into());
        l.view = None;
        assert_eq!(pick("ITEM_POTION", &l), Pick::Blank);
        assert_eq!(pick("ITEM_ANTIDOTE", &l), Pick::Blank);
        // Without Let's Go's items made, FireRed's icons are the item's pictures (Let's Go is an optional game).
        l.letsgo = Listing::NotMade;
        assert_eq!(pick("ITEM_ANTIDOTE", &l), Pick::File("items/icons/antidote.png".into()));
        assert_eq!(pick("ITEM_POTION", &l), Pick::Drawn);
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
        assert_eq!(rows.len(), 238);
        // Every item of the game's data is a row or is recorded as having no Let's Go line or picture (`none`, written by the same tool): a
        // forgotten item (12-09: six Mega Stones the old tool missed) fails here by name. TMs and HMs are never matched.
        let none: Vec<&str> = table["none"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(none.len(), 30);
        let named: std::collections::HashSet<&str> = rows.iter().map(|r| r["firered"].as_str().unwrap()).chain(none.iter().copied()).collect();
        let tm_hm = |c: &str| (c.starts_with("ITEM_TM") || c.starts_with("ITEM_HM")) && c.len() > 7 && c[7..].bytes().all(|b| b.is_ascii_digit());
        for item in data.items.values() {
            let constant = item.fields.get("itemId").and_then(|v| v.as_str()).expect("every item of the game's data has its itemId");
            if constant != "ITEM_NONE" && !tm_hm(constant) {
                assert!(named.contains(constant), "{constant}: neither a row of item_twins.json nor in its `none` list (run tools/make_item_twins.py)");
            }
        }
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

    /// The real path (D-592): listings on a disk, read as the game reads them. A listed picture that is gone stays the listed file (the
    /// game shows it blank) and is named; only an item no listing names is drawn.
    #[test]
    fn a_listed_picture_that_is_gone_is_named_and_never_replaced() {
        let root = std::env::temp_dir().join(format!("fr3d-item-picture-{}", crate::test_run_id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("items/icons")).unwrap();
        std::fs::create_dir_all(root.join("letsgo_items")).unwrap();
        assert_eq!(Listings::read(&root), Listings { letsgo: Listing::NotMade, firered: Listing::NotMade, view: None });
        std::fs::write(root.join("items/icons/icons.json"), r#"{"size": 96, "items": {"potion": {"item": "ITEM_POTION"}, "antidote": {"item": "ITEM_ANTIDOTE"}}}"#).unwrap();
        std::fs::write(root.join("items/icons/potion.png"), b"png").unwrap();
        std::fs::write(root.join("items/icons/antidote.png"), b"png").unwrap();
        std::fs::write(root.join("letsgo_items/items.json"), r#"{"size": 128, "items": {"potion": {"file": "letsgo_items/potion.png"}, "poke_ball": {"file": "letsgo_items/poke_ball.png"}}, "ball_view": {"rotation": [0, 0, 0, 1], "fov": 0.5, "fill": 0.5, "balls": {"poke_ball": "ball_poke"}}}"#).unwrap();
        std::fs::write(root.join("letsgo_items/poke_ball.png"), b"png").unwrap();
        let l = Listings::read(&root);
        // Let's Go's potion is listed but not on the disk: it stays Let's Go's file (blank), never FireRed's potion.png that is there.
        assert_eq!(pick("ITEM_POTION", &l), Pick::File("letsgo_items/potion.png".into()));
        assert_eq!(l.gaps(&root), ["letsgo_items/potion.png"]);
        // The ball is drawn from its model even with its Let's Go icon on the disk.
        assert_eq!(pick("ITEM_POKE_BALL", &l), Pick::Model("poke_ball".into()));
        assert_eq!(pick("ITEM_ANTIDOTE", &l), Pick::File("items/icons/antidote.png".into()));
        assert_eq!(pick("ITEM_ESCAPE_ROPE", &l), Pick::Drawn);
        // FireRed's listing needs every icon it names, the balls' too (Setup's rule).
        std::fs::write(root.join("items/icons/icons.json"), r#"{"size": 96, "items": {"potion": {}, "antidote": {}, "poke_ball": {}}}"#).unwrap();
        assert_eq!(Listings::read(&root).gaps(&root), ["letsgo_items/potion.png", "items/icons/poke_ball.png"]);
        // A listing that cannot be read is named, and every item is blank (FireRed's listing still names its missing ball icon).
        std::fs::write(root.join("letsgo_items/items.json"), b"{").unwrap();
        let l = Listings::read(&root);
        assert_eq!(l.gaps(&root), [LETSGO_LISTING, "items/icons/poke_ball.png"]);
        assert_eq!(pick("ITEM_POKE_BALL", &l), Pick::Blank);
        assert_eq!(pick("ITEM_ANTIDOTE", &l), Pick::Blank);
        // One without Let's Go's view of the balls is one that cannot be read.
        std::fs::write(root.join("letsgo_items/items.json"), r#"{"size": 128, "items": {}}"#).unwrap();
        assert_eq!(Listings::read(&root).letsgo, Listing::Unreadable(LETSGO_LISTING.into()));
        // Gone, with Setup's note saying it made the group: the same.
        std::fs::remove_file(root.join("letsgo_items/items.json")).unwrap();
        std::fs::write(root.join("letsgo_items/import.json"), r#"[{"group": "letsgo_items", "recipe": 1, "rows": ["letsgo_items-1"]}]"#).unwrap();
        assert_eq!(Listings::read(&root).letsgo, Listing::Unreadable(LETSGO_LISTING.into()));
        // Gone, with a note that is not Setup's JSON: which groups it notes is not known, so the note is named, never "not made".
        std::fs::write(root.join("letsgo_items/import.json"), b"[{").unwrap();
        assert_eq!(Listings::read(&root).letsgo, Listing::Unreadable("letsgo_items/import.json".into()));
        // A listing that is a folder (there, and cannot be read as a file): named, never "not made".
        std::fs::remove_file(root.join("letsgo_items/import.json")).unwrap();
        std::fs::create_dir_all(root.join("letsgo_items/items.json")).unwrap();
        assert_eq!(Listings::read(&root).letsgo, Listing::Unreadable(LETSGO_LISTING.into()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
