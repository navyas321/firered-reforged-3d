//! Who is who (BL-3109, D-291; design PEOPLE-models-for-every-kind.md, rules PM-1, PM-2, PM-6 to PM-9): FireRed's
//! object picture (`OBJ_EVENT_GFX_<kind>`) to the model that draws it, read from `people-models.json`. Nothing here
//! chooses a model: a kind with no row is drawn as the stand-in and counted.
//!
//! A row's model key in the character catalog (assets/models/slice-models.json), the same rule as
//! tools/letsgo/import_letsgo_trainers.py's `model_key`:
//! - a pack: the pack's name (`tr0005_00_mother`), with `-<clip>` when the row names its standing clip; the
//!   player's own pack keeps the player's key (`red`);
//! - a kit piece: `kit_<name>`, with `@<size>` when the row gives a size;
//! - a thing of Let's Go's field objects: `thing_<name>` (import_letsgo_things.py);
//! - a Pokemon: its species key (`SPECIES_NIDORAN_F` is `nidoran_f`, as models::species_key).
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct File {
    player: Player,
    aliases: HashMap<String, String>,
    /// A trainer's own picture (TRAINER_PIC_...) to the pack that draws it.
    #[serde(default)]
    pics: BTreeMap<String, Row>,
    kinds: BTreeMap<String, Row>,
    /// What a close view (exhibit.rs) shows for a species a script names (VAR_0x8004): the thing's name; the key is `thing_<name>`.
    #[serde(default)]
    exhibits: BTreeMap<String, ExhibitRow>,
}
/// A thing a close look shows (exhibit.rs), made from a part of a Let's Go room by import_letsgo_things.py: its name (the model is
/// `thing_<name>`), the room (`t003r01/t003r0101_00`: its folder and model under bin/field/model, the textures in
/// bin/archive/field/<folder>.gfpak) and the part's material.
#[derive(Clone, Debug, Deserialize)]
pub struct ExhibitRow {
    pub name: String,
    pub room: String,
    pub part: String,
}
#[derive(Deserialize)]
struct Player {
    key: String,
    pack: String,
}
/// What a row is, said outright by the row (BL-3184): the one place the game asks whether something is a person. A person
/// may turn to the player and gesture as it speaks; a Pokemon placed in the world follows the POKEMON models setting; a thing
/// (a ball, a tree, a fossil, a map) stands as it is. A row with no kind fails the table (`parse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Person,
    Pokemon,
    Thing,
}
/// One row of the table, as people-models.json writes it (notes and reasons are for people, not read here).
#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    /// What the row is: a person, a Pokemon or a thing.
    pub kind: Kind,
    #[serde(default)]
    pub pack: Option<String>,
    /// The pack's clip to stand in, by its name in the pack (PM-9), when it is not the usual standing one.
    #[serde(default)]
    pub clip: Option<String>,
    #[serde(default)]
    pub kit: Option<String>,
    /// A thing of Let's Go's field objects (0.10.5, BL-3184), by the name import_letsgo_things.py gives it: the fossil, the amber.
    #[serde(default)]
    pub object: Option<String>,
    /// A factor of the model's own size (PM-9).
    #[serde(default)]
    pub size: Option<f32>,
    #[serde(default)]
    pub pokemon: Option<String>,
    /// "room" or "area": drawn as part of what it stands in, counted as known (nothing is drawn for it).
    #[serde(default)]
    pub with: Option<String>,
    /// A thing drawn as a flat picture lying on what its cell holds (0.10.5, BL-3184), by the picture's name: the TOWN MAP's `map`.
    #[serde(default)]
    pub flat: Option<String>,
    /// A cut gem the game builds itself, in this colour (red, green, blue): the RUBY and the SAPPHIRE, of which Let's Go and
    /// Brilliant Diamond have no model.
    #[serde(default)]
    pub gem: Option<[u8; 3]>,
    /// The kind of furniture of a built room that already is this thing (`town map`): where such a piece covers the thing's
    /// cell or a cell beside it, the thing is not drawn at all.
    #[serde(default)]
    pub room_has: Option<String>,
    /// The variable a script sets the picture through (PM-8), e.g. VAR_OBJ_GFX_ID_0.
    #[serde(default)]
    pub variable: Option<String>,
    /// FireRed's picture number, where a script sets the variable to it or the map data writes the number.
    #[serde(default)]
    pub id: Option<u16>,
    /// The key an import made before this table gave the kind (BL-3109 review N1): drawn while the player's models are
    /// still that import's, until Setup adds the files again (the recipe raise offers it).
    #[serde(default)]
    pub was: Option<String>,
    /// A Pokemon's footprint at the size it is drawn, in metres from the model's own origin: half its width, how far it reaches behind
    /// (the tail) and in front of it (the nose), measured from its model's bounds (the Let's Go import). `settle` reads it.
    #[serde(default)]
    pub foot: Option<[f32; 3]>,
    /// A flyer's: how far over its model's origin the lowest point of the first frame of its idle stands, in metres at its own
    /// size (read from the Let's Go model). Its doll is set down by it (`doll_drop`).
    #[serde(default)]
    pub hover: Option<f32>,
    /// A trainer picture's row (`pics`) that says the pack is the CLASS's own model: a placed trainer of that class is drawn with it on the map and in
    /// its battle, not with the shared walking picture FireRed lends the class (BIRD KEEPER and JUGGLER walk as a ROCKER). Unmarked rows keep the
    /// picture's model (a RANGER has no model of its own: its row is only a stand-in).
    #[serde(default)]
    pub own: bool,
    /// The class's own model from Brilliant Diamond (bd-trainer-classes): the catalog key of the person Setup makes from the player's Brilliant Diamond files
    /// (`bd_trainer_...`). Where the catalog holds it the row is the class's own model on the map and in a battle (as `own` says); where it does not, the row is
    /// what `pack` and `own` say: the Let's Go stand-in.
    #[serde(default)]
    pub bd: Option<String>,
    #[serde(skip)]
    key: Option<String>,
}
impl Row {
    /// The catalog key of the model that draws this kind, if a model does: the Brilliant Diamond person when the catalog holds it, else the pack's.
    pub fn key(&self) -> Option<&str> {
        self.key_in(bd_held)
    }
    /// `key` against a given test of which Brilliant Diamond people are held.
    pub fn key_in(&self, held: impl Fn(&str) -> bool) -> Option<&str> {
        self.bd.as_deref().filter(|k| held(k)).or(self.key.as_deref())
    }
    /// Whether the row is the CLASS's own model (see `own`): marked so, or a Brilliant Diamond person the catalog holds.
    pub fn is_own(&self) -> bool {
        self.is_own_in(bd_held)
    }
    /// `is_own` against a given test of which Brilliant Diamond people are held.
    pub fn is_own_in(&self, held: impl Fn(&str) -> bool) -> bool {
        self.own || self.bd.as_deref().is_some_and(held)
    }
}
/// The prefix of the keys Setup holds Brilliant Diamond's people under (`bdsp_people.BD_PREFIX`).
pub const BD_PREFIX: &str = "bd_trainer_";
static BD_HELD: OnceLock<BTreeSet<String>> = OnceLock::new();
/// The catalog says which Brilliant Diamond people it holds (called once, with every key of the catalog): a row with a `bd` key held here is drawn by it.
pub fn hold_bd_models<'a>(keys: impl IntoIterator<Item = &'a String>) {
    let _ = BD_HELD.set(keys.into_iter().filter(|k| k.starts_with(BD_PREFIX)).cloned().collect());
}
fn bd_held(key: &str) -> bool {
    BD_HELD.get().is_some_and(|set| set.contains(key))
}
pub struct Table {
    pub player_pack: String,
    aliases: HashMap<String, String>,
    pub kinds: BTreeMap<String, Row>,
    pub pics: BTreeMap<String, Row>,
    /// Species constant (`SPECIES_AERODACTYL`) a script names to the exhibit a close look shows.
    pub exhibits: BTreeMap<String, ExhibitRow>,
}
/// How a placed object is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// By this catalog key's model.
    Model(&'static str),
    /// With its room or area (PM-7): counted as known.
    WithPlace,
    /// A flat picture of this name lying where the thing is (a TOWN MAP: `map`).
    Flat(&'static str),
    /// A cut gem of this colour, built by the game (the RUBY, the SAPPHIRE).
    Gem([u8; 3]),
    /// Through a variable a script sets at play time (PM-8), this variable's id.
    Variable(u16),
    /// No row: the stand-in (PM-1).
    StandIn,
}

const PREFIX: &str = "OBJ_EVENT_GFX_";
/// Joins a picture and the trainer picture of its class in a person's graphics (`Table::own_class_graphics`).
pub const CLASS_MARK: char = '~';
/// What follows the mark on a worker who stands behind a counter: he is drawn as the Mart's clerk.
pub const BEHIND_COUNTER: &str = "COUNTER";
/// FireRed's VAR_OBJ_GFX_ID_0 (include/constants/vars.h); _1.._F follow it.
const VAR_OBJ_GFX_ID_0: u16 = 0x4010;

pub fn parse(text: &str) -> Result<Table, String> {
    let file: File = serde_json::from_str(text).map_err(|e| format!("people-models.json: {e}"))?;
    let mut kinds = file.kinds;
    let mut pics = file.pics;
    for (name, row) in kinds.iter_mut().chain(pics.iter_mut()) {
        let sources = [row.pack.is_some(), row.kit.is_some(), row.object.is_some(), row.pokemon.is_some(), row.with.is_some(), row.variable.is_some(), row.flat.is_some(), row.gem.is_some()];
        // What the row says it is must fit its source: a Pokemon's model is a Pokemon's row and only that; a script's variable
        // picture is a person's; a flat picture, a kit piece, a field object and a "with" row are things.
        let fits = match row.kind {
            Kind::Pokemon => row.pokemon.is_some(),
            Kind::Person => row.pack.is_some() || row.variable.is_some(),
            Kind::Thing => row.variable.is_none() && row.pokemon.is_none(),
        };
        if !fits || (row.pokemon.is_some() && row.kind != Kind::Pokemon) {
            return Err(format!("{name}: the row says {:?}, which its source does not make it", row.kind));
        }
        if sources.iter().filter(|s| **s).count() != 1 {
            return Err(format!("{name}: a row names exactly one of pack, kit, object, pokemon, with, variable, flat, gem"));
        }
        row.key = if let Some(pack) = &row.pack {
            let key = match &row.clip {
                Some(clip) => format!("{pack}-{clip}"),
                None if *pack == file.player.pack => file.player.key.clone(),
                None => pack.clone(),
            };
            // A size (PM-9) is a model of its own, as the kit's: the pack's model at that factor of its own size.
            Some(match row.size {
                Some(size) => format!("{key}@{size}"),
                None => key,
            })
        } else if let Some(object) = &row.object {
            Some(format!("thing_{object}"))
        } else if let Some(kit) = &row.kit {
            Some(match row.size {
                Some(size) => format!("kit_{kit}@{size}"),
                None => format!("kit_{kit}"),
            })
        } else {
            row.pokemon.as_ref().map(|s| crate::fr_forms::world_key(s))
        };
        if let Some(v) = &row.variable {
            variable_id(v).ok_or_else(|| format!("{name}: unknown variable {v}"))?;
        }
    }
    Ok(Table { player_pack: file.player.pack, aliases: file.aliases, kinds, pics, exhibits: file.exhibits })
}
fn variable_id(name: &str) -> Option<u16> {
    let n = name.strip_prefix("VAR_OBJ_GFX_ID_")?;
    (n.len() == 1).then(|| u16::from_str_radix(n, 16).ok()).flatten().map(|n| VAR_OBJ_GFX_ID_0 + n)
}
pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(include_str!("../people-models.json")).expect("people-models.json"))
}
impl Table {
    /// The table's name for a picture: `OBJ_EVENT_GFX_MOM` is MOM; the map data's bare number 0 is RED_NORMAL.
    pub fn kind<'a>(&'a self, graphics: &'a str) -> &'a str {
        let name = graphics.strip_prefix(PREFIX).unwrap_or(graphics);
        self.aliases.get(name).map_or(name, String::as_str)
    }
    pub fn row(&self, graphics: &str) -> Option<&Row> {
        // A trainer of a class with a model of its own (`own_class_graphics`): "<picture>~<TRAINER_PIC_...>" is drawn by the class's row.
        if let Some((_, pic)) = graphics.split_once(CLASS_MARK) {
            if pic == BEHIND_COUNTER {
                return self.kinds.get("CLERK");
            }
            return self.pics.get(pic).filter(|r| r.is_own());
        }
        self.kinds.get(self.kind(graphics))
    }
    /// The picture a placed trainer of class picture `pic` is drawn by on the map: its own walking picture `graphics` marked with the class when the
    /// class's row has a model of its own, else `graphics` as it is.
    pub fn own_class_graphics(&self, graphics: &str, pic: &str) -> String {
        if self.pics.get(pic).is_some_and(|r| r.is_own() && r.key().is_some()) { format!("{graphics}{CLASS_MARK}{pic}") } else { graphics.to_string() }
    }
    /// Whether the class picture `pic` is drawn by a model of its own (its row's `own`): its battle takes the class's model before the person's.
    pub fn is_own_class(&self, pic: &str) -> bool {
        self.pics.get(pic).is_some_and(|r| r.is_own() && r.key().is_some())
    }
    pub fn drawn(&'static self, graphics: &str) -> Drawn {
        match self.row(graphics) {
            None => Drawn::StandIn,
            Some(r) if r.with.is_some() => Drawn::WithPlace,
            Some(r) if r.flat.is_some() => Drawn::Flat(r.flat.as_deref().unwrap_or_default()),
            Some(r) if r.gem.is_some() => Drawn::Gem(r.gem.unwrap_or_default()),
            Some(r) => match (&r.variable, r.key()) {
                (Some(v), _) => Drawn::Variable(variable_id(v).expect("checked in parse")),
                (None, Some(key)) => Drawn::Model(key),
                (None, None) => Drawn::StandIn,
            },
        }
    }
    /// Whether the picture is a person, by its row's kind (the one place the game asks). Everything else (a ball, a tree, a rock, a
    /// fossil, a map, a Pokemon, a graphic with no row) is not, and is never drawn as one (BL-3184).
    pub fn is_person(&self, graphics: &str) -> bool {
        self.row(graphics).is_some_and(|r| r.kind == Kind::Person)
    }
    /// The footprint of the Pokemon the catalog key `key` draws (`Row::foot`), if the table has one.
    pub fn foot_of_key(&self, key: &str) -> Option<[f32; 3]> {
        self.kinds.values().find(|r| r.kind == Kind::Pokemon && r.key() == Some(key)).and_then(|r| r.foot)
    }
    /// How far a doll of the Pokemon `key` draws, at `size` of its model, is set down so that it sits on its piece: 0 for all
    /// but a flyer. A doll that is set down is held still at that frame.
    pub fn doll_drop(&self, key: &str, size: f32) -> f32 {
        self.kinds.values().find(|r| r.kind == Kind::Pokemon && r.key() == Some(key)).and_then(|r| r.hover).map_or(0., |h| h * size)
    }
    /// The exhibit model's key for a species constant (`SPECIES_AERODACTYL`), if the table has one.
    pub fn exhibit_key(&self, species: &str) -> Option<String> {
        self.exhibits.get(species).map(|e| format!("thing_{}", e.name))
    }
    /// The kind of a picture, None for a graphic with no row (drawn as a post).
    /// Whether what is drawn keeps one side towards the north, whatever its facing: every thing but the boat, which points the way it
    /// sails (`boat_heading`).
    pub fn keeps_side(&self, graphics: &str) -> bool {
        self.row(graphics).is_some_and(|r| r.kind == Kind::Thing && r.object.as_deref() != Some("ferry"))
    }
    pub fn kind_of(&self, graphics: &str) -> Option<Kind> {
        self.row(graphics).map(|r| r.kind)
    }
    /// The furniture kind of a built room that is already this thing (`town map`), if the table says one.
    pub fn room_has(&self, graphics: &str) -> Option<&str> {
        self.row(graphics).and_then(|r| r.room_has.as_deref())
    }
    /// The picture with FireRed's number `id`, as the maps write it (`OBJ_EVENT_GFX_OLD_MAN_1`), if the table has it.
    pub fn picture(&self, id: u16) -> Option<String> {
        self.kinds.iter().find(|(_, r)| r.id == Some(id)).map(|(k, _)| format!("{PREFIX}{k}"))
    }
    /// FireRed's number of the picture `graphics` names (what a script's VAR_OBJ_GFX_ID_n holds), if the table has it.
    pub fn number(&self, graphics: &str) -> Option<u16> {
        self.row(graphics).and_then(|r| r.id)
    }
    /// The picture to draw at play time (PM-8): a variable picture becomes the one its variable holds; any
    /// other comes back as it is. A value the table has no row for stays the variable picture (the stand-in).
    pub fn resolve(&self, graphics: &str, var: impl Fn(u16) -> Option<u16>) -> String {
        if let Some(Some(id)) = self.row(graphics).map(|r| r.variable.as_deref().and_then(variable_id)) {
            // A variable still 0 was set by no script yet (0 is RED's own number): the map's first choice stands (`on_map`).
            if let Some(picture) = var(id).filter(|v| *v != 0).and_then(|v| self.picture(v)) {
                return picture;
            }
        }
        graphics.to_owned()
    }
    /// BUG-48770138: a variable picture nothing has resolved (free play runs no map script; a story game before the script ran) is
    /// drawn as the first picture the map's own script sets, never as the stand-in; any other picture comes back as it is.
    pub fn on_map(&self, map: &str, graphics: &str) -> String {
        if self.row(graphics).is_some_and(|r| r.variable.is_some()) {
            return format!("{PREFIX}{}", first_choice(map));
        }
        graphics.to_owned()
    }
}
/// The first `setvar VAR_OBJ_GFX_ID_n` of the map's scripts (data/maps/<map>/scripts.inc). The Trainer Tower's and the Seven Island
/// house's pictures are set by FireRed's C code (trainer_tower.c), so their scripts have none: a youngster.
fn first_choice(map: &str) -> &'static str {
    match map {
        "viridian" => "OLD_MAN_1",
        "fuchsia" => "OMANYTE",
        "birth_island_exterior" => "DEOXYS_N",
        _ => "YOUNGSTER",
    }
}
/// How far a Pokemon may be nudged off the middle of its cell, in cells: it stays inside the cell it stands on.
const NUDGE: f32 = 0.45;
/// Where a field Pokemon stands and which way it turns so that its model does not reach into a solid cell (SLOWBRO's tail in
/// Cerulean's house): `facing` is the way it is turned (one of the four ways), `shift` how far it is nudged from the middle of its
/// cell in x and z (cells), `clip` how far it still reaches into solid cells in cells (0 when it is clear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settled {
    pub facing: (i32, i32),
    pub shift: (f32, f32),
    pub clip: f32,
}
/// The rule for every Pokemon FireRed places in the world and every map (BL: the SLOWBRO that put its tail into a house): the model
/// keeps Let's Go's size and the cell it stands on. It first stays as it faces, nudged within its cell away from the solid cells
/// it reaches into; if it still reaches into one, it is turned a quarter or a half turn so its long side runs along free cells
/// (the way that reaches least wins; a tie keeps the way it faces, then the smaller nudge). `foot` is `Row::foot`; `facing` the
/// way it is turned now (a step in x or z); `solid(dx, dz)` whether the cell that far from its own is solid.
pub fn settle(foot: [f32; 3], facing: (i32, i32), solid: impl Fn(i32, i32) -> bool) -> Settled {
    let [wide, back, front] = foot;
    // The ways, the one it faces first, then the others.
    let mut ways = vec![facing];
    for w in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        if !ways.contains(&w) {
            ways.push(w);
        }
    }
    // How far it reaches from the middle of its cell towards +x, -x, +z, -z when turned `way` (the model faces +z when it is (0, 1)).
    let reach = |way: (i32, i32)| -> [f32; 4] {
        let towards = |d: (i32, i32)| match (d.0 * way.0 + d.1 * way.1, d.0 * way.1 - d.1 * way.0) {
            (1, _) => front,
            (-1, _) => back,
            _ => wide,
        };
        [towards((1, 0)), towards((-1, 0)), towards((0, 1)), towards((0, -1))]
    };
    let mut best: Option<Settled> = None;
    let mut best_key = (f32::MAX, 1u8, f32::MAX);
    for (turned, way) in ways.iter().enumerate() {
        let r = reach(*way);
        for ix in -9..=9 {
            for iz in -9..=9 {
                let (sx, sz) = (ix as f32 * NUDGE / 9., iz as f32 * NUDGE / 9.);
                // the model's box in cells from its cell's middle: x from -r[1]+sx to r[0]+sx, z from -r[3]+sz to r[2]+sz
                let (x1, x0, z1, z0) = (r[0] + sx, r[1] - sx, r[2] + sz, r[3] - sz);
                let over = |e: f32| (e - 0.5).max(0.);
                let mut clip = 0.;
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if (dx, dz) == (0, 0) || !solid(dx, dz) {
                            continue;
                        }
                        let ox = match dx { 1 => over(x1), -1 => over(x0), _ => f32::MAX };
                        let oz = match dz { 1 => over(z1), -1 => over(z0), _ => f32::MAX };
                        clip += ox.min(oz);
                    }
                }
                let key = ((clip * 100.).round() / 100., u8::from(turned > 0), (sx * sx + sz * sz).sqrt());
                if key < best_key {
                    best_key = key;
                    best = Some(Settled { facing: *way, shift: (sx, sz), clip });
                }
            }
        }
    }
    best.expect("at least one way")
}
/// `settle` on a map: a cell is solid where the map's own terrain stops a walker and it is not water a swimmer can use (the cells off
/// the map are open: a neighbouring map joins there). `cell` is where the Pokemon stands, `facing` the way it faces now.
pub fn settle_in(map: &crate::Map, foot: [f32; 3], cell: crate::Cell, facing: crate::Cell) -> Settled {
    let solid = |dx: i32, dz: i32| {
        let c = crate::Cell(cell.0 + dx, cell.1 + dz);
        map.in_bounds(c) && !map.terrain_walkable(c) && !crate::surfable_behavior(map.behavior(c))
    };
    settle(foot, (facing.0, facing.1), solid)
}
/// D-1122: a doll's largest measure, in metres: a toy on a table or a shelf, a little more than an item ball's 0.35 m.
pub const DOLL_SIZE: f32 = 0.4;
/// D-1122: the scale a Pokemon's model is drawn at as a doll (`Npc::is_doll`), from its footprint at its drawn size (`Row::foot`: half its
/// width, its reach behind and in front) and its height: its largest measure brought to DOLL_SIZE, never larger than the model.
pub fn doll_scale(foot: Option<[f32; 3]>, height: f32) -> f32 {
    let [half, behind, ahead] = foot.unwrap_or([0., 0., 0.]);
    let largest = (2. * half).max(behind + ahead).max(height);
    if largest > DOLL_SIZE { DOLL_SIZE / largest } else { 1. }
}
/// seel-in-armchair: how large a Pokemon on a seat is drawn: its largest measure on the floor fits SEAT_SHARE of the seat piece's
/// width, between its arms. The Fan Club's SEEL stood through the chair at its full size.
pub const SEAT_SHARE: f32 = 0.8;
pub fn seat_scale(foot: Option<[f32; 3]>, width: f32) -> f32 {
    let [half, behind, ahead] = foot.unwrap_or([0., 0., 0.]);
    let largest = (2. * half).max(behind + ahead);
    if largest > SEAT_SHARE * width { SEAT_SHARE * width / largest } else { 1. }
}
#[cfg(test)]
#[path = "doll_hover_test.rs"]
mod doll_hover_test;

#[cfg(test)]
mod seat_tests {
    #[test]
    fn a_big_pokemon_is_drawn_between_the_seats_arms_and_a_small_one_as_it_is() {
        let t = super::table();
        let seel = t.row("OBJ_EVENT_GFX_SEEL").and_then(|r| r.foot);
        let s = super::seat_scale(seel, 0.871);
        assert!(s < 1. && (seel.map_or(0., |[h, b, a]| (2. * h).max(b + a)) * s - super::SEAT_SHARE * 0.871).abs() < 1e-4, "{s}");
        assert_eq!(super::seat_scale(Some([0.2, 0.2, 0.2]), 0.871), 1.);
    }
}

/// The catalog key of the SEAGALLOP (people-models.json's `ferry` object).
pub const BOAT_KEY: &str = "thing_ferry";

/// Which way the SEAGALLOP's bow points: the way it sails; standing, or facing up or down (FireRed's picture is a side view), west, so
/// that its long side lies east to west beside the pier.
pub fn boat_heading(facing: (i32, i32)) -> (i32, i32) {
    if facing.0 == 0 { (-1, 0) } else { facing }
}

/// How a thing or a Pokemon placed as an object is drawn: the decision, apart from the drawing (presentation.rs carries it out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// Not drawn: part of its room or area, or its built room already has it where it lies.
    Nothing,
    /// This model (a Pokemon's also gets the post, shown while the POKEMON models setting is off).
    Model { key: &'static str, pokemon: bool },
    /// A plain slab of this name lying where the thing is (the TOWN MAP).
    Flat(&'static str),
    /// A cut gem of this colour lying where the thing is.
    Gem([u8; 3]),
    /// A small neutral post: a graphic with no row, or a model the player does not have.
    Post,
}
/// What to draw for `graphics`: `room_has_it` when a built room already has this furniture where the thing lies; `has` whether the
/// player's models hold a key. Never a person.
pub fn plan(graphics: &str, room_has_it: bool, has: impl Fn(&str) -> bool) -> Plan {
    let t = table();
    let Some(row) = t.row(graphics) else { return Plan::Post };
    match t.drawn(graphics) {
        Drawn::WithPlace => Plan::Nothing,
        _ if room_has_it => Plan::Nothing,
        Drawn::Flat(name) => Plan::Flat(name),
        Drawn::Gem(colour) => Plan::Gem(colour),
        Drawn::Model(_) => match model_key_in(graphics, &has).filter(|k| has(k)) {
            Some(key) => Plan::Model { key, pokemon: row.kind == Kind::Pokemon },
            None => Plan::Post,
        },
        Drawn::Variable(_) | Drawn::StandIn => Plan::Post,
    }
}
/// The catalog key that draws a trainer's own picture (`TRAINER_PIC_BUG_CATCHER`), if the table has a pack for it.
pub fn pic_key(pic: &str) -> Option<&'static str> {
    table().pics.get(pic).and_then(Row::key)
}
/// What a placed thing's model is drawn at, of its own size, where it lies (`rest` high over the floor, `indoor`: in a room).
pub fn resting_scale(graphics: &str, indoor: bool, rest: f32) -> f32 {
    if graphics == "OBJ_EVENT_GFX_ITEM_BALL" && indoor && rest > ON_FURNITURE { BALL_ON_FURNITURE } else { 1. }
}
/// Higher than this over the floor, a thing lies on furniture.
const ON_FURNITURE: f32 = 0.2;
/// A ball lying on furniture, of the ball lying on the floor. Let's Go's own balls in Oak's lab (models/t001r0301.glb, material
/// ball01_t001r03) are 0.191 across, on stands 0.268 across; ours on the floor is 0.351.
const BALL_ON_FURNITURE: f32 = 0.191 / 0.351;
/// The catalog key that draws a picture.
pub fn model_key(graphics: &str) -> Option<&'static str> {
    match table().drawn(graphics) {
        Drawn::Model(key) => Some(key),
        _ => None,
    }
}
/// A Pokemon FireRed places asleep (the SNORLAX of Route 12 and 16, lying until the POKe FLUTE wakes it): the field draws it in its sleeping
/// pose, held, eyes shut, and it never turns to the player. The one rule every such object goes through.
pub fn lies_asleep(key: &str) -> bool {
    key == "snorlax"
}
/// The catalog key the field draws a picture with, given the keys the player's models hold (`has`): the table's model,
/// else the older import's model of that kind (`was`), else the table's key (not held: the stand-in).
pub fn model_key_in(graphics: &str, has: impl Fn(&str) -> bool) -> Option<&'static str> {
    let key = model_key(graphics)?;
    if has(key) {
        return Some(key);
    }
    let was = table().row(graphics).and_then(|r| r.was.as_deref()).filter(|w| has(w));
    Some(was.unwrap_or(key))
}

/// Why the field draws a person of `graphics` as the stand-in block, or None when it does not (`Table::drawn`): a picture with no row, or a
/// row with no model, is the stand-in (PM-1); a model row is the stand-in when its model is not imported (`has`: Catalog::has) or failed
/// to load (`failed`: Character::failed), with the key `model_key_in` gives, the one the field draws with. A row drawn with its place, flat
/// or through a variable is no stand-in. (With the people's models switched off every person is the stand-in: the caller says so.)
pub fn stand_in_reason(graphics: &str, has: impl Fn(&str) -> bool, failed: impl Fn(&str) -> bool) -> Option<String> {
    match table().drawn(graphics) {
        Drawn::StandIn if table().row(graphics).is_none() => Some("no row in people-models.json".to_string()),
        Drawn::StandIn => Some("its row names no model".to_string()),
        Drawn::Model(_) => {
            let key = model_key_in(graphics, &has)?;
            if !has(key) {
                Some(format!("{key} not imported"))
            } else {
                failed(key).then(|| format!("{key} failed to load"))
            }
        }
        Drawn::WithPlace | Drawn::Flat(_) | Drawn::Gem(_) | Drawn::Variable(_) => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The map tour's stand-in reasons (stills-13), through this table: a swimmer on the water has a row (SWIMMER_M_WATER), so it is drawn
    /// by its model when the catalog holds the key, is "not imported" when it does not, and "failed to load" when its model failed; a picture
    /// with no row is named so.
    /// The classes drawn by a model of their own (`own` rows): exactly the twelve pictures of the eleven classes Let's Go models itself (a BIRD KEEPER is
    /// not a Rocker), each a person pack; the classes FireRed lends a stand-in (RANGER, BREEDER, the couples) stay as they were.
    #[test]
    fn the_own_class_rows_are_the_twelve_pictures_of_the_eleven_classes() {
        let own: Vec<&str> = table().pics.iter().filter(|(_, r)| r.own).map(|(p, _)| p.as_str()).collect();
        let want = ["BIRD_KEEPER", "BURGLAR", "CUE_BALL", "ENGINEER", "GAMER", "JUGGLER", "PAINTER", "PSYCHIC_F", "PSYCHIC_M", "SCIENTIST", "SUPER_NERD", "TAMER"].map(|c| format!("TRAINER_PIC_{c}"));
        assert_eq!(own, want.iter().map(String::as_str).collect::<Vec<_>>());
        for p in &own {
            let row = &table().pics[*p];
            assert!(row.kind == Kind::Person && row.key().is_some(), "{p}");
        }
        assert_eq!(pic_key("TRAINER_PIC_SCIENTIST"), Some("tr0044_00_researcher"), "Let's Go's own researcher, not the lab townsman");
        assert!(!table().is_own_class("TRAINER_PIC_RANGER_M") && !table().is_own_class("TRAINER_PIC_BUG_CATCHER"));
    }
    /// scientist-own-model (receipts 12-21): #1394 gave the Scientist trainer picture Let's Go's own researcher, but the object picture a scientist is placed with
    /// (OBJ_EVENT_GFX_SCIENTIST) still drew the lab townsman (tr0086_00_nresearcher). Every scientist on a map is the researcher; CELIO, whom Let's Go does not model, keeps
    /// the lab townsman.
    #[test]
    fn a_scientist_placed_on_a_map_is_lets_gos_own_researcher() {
        assert_eq!(model_key("OBJ_EVENT_GFX_SCIENTIST"), Some("tr0044_00_researcher"), "not the lab townsman");
        assert_eq!(pic_key("TRAINER_PIC_SCIENTIST"), model_key("OBJ_EVENT_GFX_SCIENTIST"), "the class picture and the placed picture are one model");
    }
    /// A person's picture marked with its class is drawn by the class's row; an unmarked class keeps the picture.
    #[test]
    fn a_picture_marked_with_an_own_class_is_that_class_s_model() {
        let t = table();
        let g = t.own_class_graphics("OBJ_EVENT_GFX_ROCKER", "TRAINER_PIC_BIRD_KEEPER");
        assert_ne!(g, "OBJ_EVENT_GFX_ROCKER");
        assert_eq!(model_key(&g), Some("tr0043_00_birdkeeper"));
        assert!(t.is_person(&g));
        assert_eq!(model_key("OBJ_EVENT_GFX_ROCKER"), Some("tr0041_00_denkigroup"), "a Rocker who is no bird keeper");
        assert_eq!(t.own_class_graphics("OBJ_EVENT_GFX_CAMPER", "TRAINER_PIC_RANGER_M"), "OBJ_EVENT_GFX_CAMPER");
    }
    #[test]
    fn a_stand_in_is_named_with_why() {
        let key = model_key("OBJ_EVENT_GFX_SWIMMER_M_WATER").expect("the swimmer has a row");
        assert_eq!(stand_in_reason("OBJ_EVENT_GFX_SWIMMER_M_WATER", |_| true, |_| false), None);
        assert_eq!(stand_in_reason("OBJ_EVENT_GFX_SWIMMER_M_WATER", |_| false, |_| false), Some(format!("{key} not imported")));
        assert_eq!(stand_in_reason("OBJ_EVENT_GFX_SWIMMER_M_WATER", |_| true, |k| k == key), Some(format!("{key} failed to load")));
        assert_eq!(stand_in_reason("OBJ_EVENT_GFX_NO_SUCH_PERSON", |_| true, |_| false), Some("no row in people-models.json".to_string()));
        // The TOWN MAP lies flat (no model, no stand-in), whatever the catalog holds.
        assert!(matches!(table().drawn("OBJ_EVENT_GFX_TOWN_MAP"), Drawn::Flat(_)));
        assert_eq!(stand_in_reason("OBJ_EVENT_GFX_TOWN_MAP", |_| false, |_| true), None);
    }
    use crate::actors::Data as Actors;
    use crate::field::Data as Scripts;
    use crate::Cell;
    use std::collections::BTreeSet;

    /// The 7 Let's Go person packs that hold only animations (research/people-facts.md): never chosen (test 2).
    const ANIMATION_ONLY: [&str; 7] = [
        "tr0003_01_rival", "tr0028_04_miniskirt", "tr0036_01_swimmerm", "tr0037_01_swimmerf", "tr0057_04_childm",
        "tr0059_04_youngm", "tr0084_04_juveniles",
    ];

    /// The values the scripts of the game's maps set each picture variable to: every `setvar` (0x16, FireRed's
    /// asm/macros/event.inc) of VAR_OBJ_GFX_ID_n inside a script whose label belongs to one of the maps.
    fn variable_values(actors: &Actors, scripts: &Scripts) -> BTreeSet<(u16, u16, String)> {
        let prefixes: Vec<String> = actors.maps.values().map(|m| m.script.trim_end_matches("MapScripts").to_owned()).collect();
        let mut starts: Vec<(u32, &str)> = scripts.labels.iter().map(|(k, v)| (*v, k.as_str())).collect();
        starts.sort();
        let mut out = BTreeSet::new();
        for (i, (start, label)) in starts.iter().enumerate() {
            if !prefixes.iter().any(|p| label.starts_with(p.as_str())) {
                continue;
            }
            let end = starts.get(i + 1).map_or(scripts.bytes.len(), |s| s.0 as usize).min(scripts.bytes.len());
            let b = &scripts.bytes[*start as usize..end];
            for w in b.windows(5) {
                let var = u16::from_le_bytes([w[1], w[2]]);
                if w[0] == 0x16 && (VAR_OBJ_GFX_ID_0..VAR_OBJ_GFX_ID_0 + 16).contains(&var) {
                    out.insert((var, u16::from_le_bytes([w[3], w[4]]), label.to_string()));
                }
            }
        }
        out
    }

    /// BUG-48770138: the BLOCK PERSON stood in Fuchsia's pond for the fossil Pokemon. On every map, every variable picture that
    /// nothing has set is a picture with a row of its own, one of those the map's scripts set where they set any.
    #[test]
    fn an_unset_variable_picture_is_the_maps_own_first_choice() {
        let t = table();
        let (actors, scripts) = (Actors::source(), Scripts::source());
        let set = variable_values(&actors, &scripts);
        let mut seen = 0;
        for (id, m) in &actors.maps {
            let prefix = m.script.trim_end_matches("MapScripts");
            for o in &m.objects {
                if !t.row(&o.graphics).is_some_and(|r| r.variable.is_some()) {
                    continue;
                }
                seen += 1;
                for unset in [None, Some(0)] {
                    let drawn = t.on_map(id, &t.resolve(&o.graphics, |_| unset));
                    assert!(t.row(&drawn).is_some_and(|r| r.variable.is_none()), "{id}: {drawn}");
                    let own: Vec<u16> = set.iter().filter(|(_, _, label)| label.starts_with(prefix)).map(|(_, value, _)| *value).collect();
                    assert!(own.is_empty() || own.contains(&t.number(&drawn).unwrap_or(0)), "{id}: {drawn} is none of {own:?}");
                }
            }
        }
        assert!(seen >= 36, "{seen}");
        assert_eq!(t.on_map("fuchsia", "OBJ_EVENT_GFX_VAR_0"), "OBJ_EVENT_GFX_OMANYTE");
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        for m in &world.maps {
            assert!(m.npcs.iter().all(|n| !n.graphics.starts_with("OBJ_EVENT_GFX_VAR_")), "{}", m.id);
        }
    }

    /// Test 1 (PM-1): no placed object on the game's maps is drawn as the stand-in, given every model the table
    /// names. The count per map is printed (cargo test -- --nocapture); it is zero for all of them, so it can
    /// only stay there.
    /// The boats of the made world: the SEAGALLOP's object is drawn by the ferry's model (Let's Go's ship, import_letsgo_things.py), and every row
    /// that leaves its drawing to the place is one something else in the game draws.
    #[test]
    fn the_seagallop_is_drawn_and_only_what_something_draws_is_left_to_its_place() {
        assert!(matches!(table().drawn("OBJ_EVENT_GFX_SEAGALLOP"), Drawn::Model(key) if key == BOAT_KEY));
        let file: serde_json::Value = serde_json::from_str(include_str!("../people-models.json")).unwrap();
        let mut left: Vec<&str> = file["kinds"].as_object().unwrap().iter().filter(|(_, r)| r.get("with").is_some()).map(|(k, _)| k.as_str()).collect();
        left.sort_unstable();
        // (ss_anne_screen.rs, truck_draw.rs, desk_egg.rs, legend_look.rs)
        assert_eq!(left, ["METEORITE", "MEW_GATE", "MEW_SWITCH", "MEW_TRUCK", "MEW_TRUCK_TAIL", "REMAKER_DESK", "SS_ANNE"]);
    }

    #[test]
    fn a_boat_keeps_its_long_side_east_to_west_and_turns_with_its_sailing() {
        assert_eq!(boat_heading((0, 1)), (-1, 0), "a harbour's boat faces down in FireRed's map");
        assert_eq!(boat_heading((-1, 0)), (-1, 0));
        assert_eq!(boat_heading((1, 0)), (1, 0), "leaving east, bow first");
    }

    #[test]
    fn no_placed_object_is_the_stand_in() {
        let t = table();
        let actors = Actors::source();
        let mut maps: Vec<_> = actors.maps.iter().collect();
        maps.sort_by_key(|(id, _)| id.as_str());
        let (mut total, mut placed) = (0, 0);
        for (id, m) in maps {
            let stand_ins: Vec<&str> = m.objects.iter().map(|o| o.graphics.as_str()).filter(|g| t.drawn(g) == Drawn::StandIn).collect();
            placed += m.objects.len();
            total += stand_ins.len();
            println!("PM-1 stand-ins {id}: {} {stand_ins:?}", stand_ins.len());
        }
        println!("PM-1 stand-ins, all maps: {total} of {placed}");
        assert!(placed > 700, "{placed}");
        assert_eq!(total, 0);
    }
    /// Every object that stands on a map (not FireRed's invisible trigger objects) is drawn as something a player sees: a model, a flat
    /// picture or its room's own piece, never the small post, so nothing blocks the way unseen (player's models all held).
    #[test]
    fn every_object_that_stands_on_a_map_has_a_model_that_is_drawn() {
        let actors = Actors::source();
        let mut unseen = Vec::new();
        for (id, m) in &actors.maps {
            for o in m.objects.iter().filter(|o| o.movement != 0x4c) {
                if plan(&o.graphics, false, |_| true) == Plan::Post && !matches!(table().drawn(&o.graphics), Drawn::Variable(_)) {
                    unseen.push(format!("{id} {} {}", o.local_id, o.graphics));
                }
            }
        }
        assert!(unseen.is_empty(), "{unseen:?}");
    }
    /// The sleeping SNORLAX of FireRed's maps: every placed object of that picture lies asleep, drawn by the snorlax model, and is not a person.
    #[test]
    fn every_placed_snorlax_lies_asleep() {
        let actors = Actors::source();
        let placed: Vec<&str> = actors.maps.values().flat_map(|m| m.objects.iter()).map(|o| o.graphics.as_str()).filter(|g| model_key(g).is_some_and(lies_asleep)).collect();
        assert_eq!(placed.len(), 2, "Route 12's and Route 16's");
        assert!(placed.iter().all(|g| *g == "OBJ_EVENT_GFX_SNORLAX" && !table().is_person(g)));
    }
    /// BL-3184 (THINGS-not-people): the pictures FireRed places that are not people, on all of the game's maps: how many objects and
    /// maps each has (printed for the record), that none is a person, and what draws each. A graphic with no row is not a person
    /// either (a small neutral post draws it) and the PM-1 test above fails the build for one on a shipped map.
    #[test]
    fn a_thing_is_never_a_person() {
        let t = table();
        let actors = Actors::source();
        // The pictures of things (balls, trees, rocks, a boulder, the POKeDEX and the clipboards, a fossil, the amber, the town
        // map, the ship): the table's own words for them.
        let things = ["ITEM_BALL", "CUT_TREE", "PUSHABLE_BOULDER", "ROCK_SMASH_ROCK", "POKEDEX", "CLIPBOARD", "FOSSIL", "OLD_AMBER", "TOWN_MAP", "SS_ANNE"];
        let mut total = 0;
        for name in things {
            let graphics = format!("{PREFIX}{name}");
            let (objects, maps) = actors.maps.values().fold((0, 0), |(o, m), map| {
                let n = map.objects.iter().filter(|x| x.graphics == graphics).count();
                (o + n, m + usize::from(n > 0))
            });
            println!("THING {name}: {objects} objects on {maps} maps, drawn {:?}", t.drawn(&graphics));
            assert!(objects > 0, "{name} is placed on a shipped map");
            assert!(!t.is_person(&graphics), "{name} is not a person");
            assert!(!matches!(t.drawn(&graphics), Drawn::StandIn | Drawn::Variable(_)), "{name} has a drawing of its own");
            total += objects;
        }
        println!("THINGS: {total} objects");
        // The Sevii maps brought the rest: FireRed's map.json files place 178 balls (the game's own scenes add two), 58 boulders and 97 rocks.
        assert_eq!(total, 396, "the things on the maps: 181 balls, 49 cut trees, 58 boulders, 97 rocks, 2 + 3 + 2 + 1 + 1 + 1 of the rest, and the Mew truck's plaque");
        // A Pokemon placed in the world is not a person; a graphic with no row is not one; people are.
        for pokemon in ["SNORLAX", "CLEFAIRY", "PIKACHU"] {
            assert!(!t.is_person(&format!("{PREFIX}{pokemon}")), "{pokemon}");
        }
        assert!(!t.is_person("OBJ_EVENT_GFX_NOT_A_KIND"));
        for person in ["MOM", "PROF_OAK", "YOUNGSTER", "NURSE", "BLUE", "VAR_0"] {
            assert!(t.is_person(&format!("{PREFIX}{person}")), "{person}");
        }
        assert!(t.is_person("0"), "the bare number 0 is RED_NORMAL, the player's own picture");
        // Where the table says the room already has it.
        assert_eq!(t.room_has("OBJ_EVENT_GFX_TOWN_MAP"), Some("town map"));
        assert_eq!(t.room_has("OBJ_EVENT_GFX_ITEM_BALL"), None);
        assert_eq!(t.drawn("OBJ_EVENT_GFX_TOWN_MAP"), Drawn::Flat("map"));
        // Every object of the maps is exactly one of: a person, or a thing the table draws (a model, a flat picture, its room's or
        // area's own, a Pokemon's model): no graphic is both, none is neither.
        for m in actors.maps.values() {
            for o in &m.objects {
                let person = t.is_person(&o.graphics);
                let thing = matches!(t.drawn(&o.graphics), Drawn::Model(_) | Drawn::Flat(_) | Drawn::Gem(_) | Drawn::WithPlace);
                assert!(person || thing, "{}: drawn as neither a person nor a thing", o.graphics);
            }
        }
    }
    /// BL-3184: every row says its kind (person, Pokemon or thing); a row without one, or with one its source cannot make, fails the
    /// table; and the kind decides: a person is a Let's Go trainer or a script's picture, a Pokemon's row names a species.
    /// bd-trainer-classes: a class row that names a Brilliant Diamond person is that person (and the class's own model, on the map and in a battle) only where the
    /// catalog holds it; where it does not, the row is the Let's Go stand-in it was, and not the class's own.
    #[test]
    fn a_row_with_a_brilliant_diamond_person_is_that_person_only_where_it_is_held() {
        let json = r#"{"player":{"key":"red","pack":"tr0022_00_red"},"aliases":{},"kinds":{},"pics":{"TRAINER_PIC_AROMA_LADY":{"kind":"person","pack":"tr0063_00_adultf","bd":"bd_trainer_aroma_lady"},"TRAINER_PIC_BEAUTY":{"kind":"person","pack":"tr0033_00_woman"}}}"#;
        let t = parse(json).expect("the table");
        let row = &t.pics["TRAINER_PIC_AROMA_LADY"];
        assert_eq!(row.key_in(|_| false), Some("tr0063_00_adultf"), "no Brilliant Diamond files: the Let's Go stand-in");
        assert!(!row.is_own_in(|_| false), "and not the class's own model");
        assert_eq!(row.key_in(|k| k == "bd_trainer_aroma_lady"), Some("bd_trainer_aroma_lady"));
        assert!(row.is_own_in(|k| k == "bd_trainer_aroma_lady"), "with them the person is the class's own model");
        assert_eq!(row.key_in(|k| k == "bd_trainer_somebody_else"), Some("tr0063_00_adultf"), "another person held is not this row's");
        let plain = &t.pics["TRAINER_PIC_BEAUTY"];
        assert_eq!(plain.key_in(|_| true), Some("tr0033_00_woman"), "a row with no Brilliant Diamond person never changes");
        assert!(!plain.is_own_in(|_| true));
    }
    #[test]
    fn every_row_says_what_it_is() {
        let ok = r#"{"player":{"key":"red","pack":"tr0022_00_red"},"aliases":{},"kinds":{"X":{"kind":"thing","pack":"ob0204_00_monsterball"}}}"#;
        assert!(parse(ok).is_ok());
        assert!(parse(&ok.replace(r#""kind":"thing","#, "")).is_err(), "a row without a kind fails the table");
        assert!(parse(&ok.replace(r#""kind":"thing""#, r#""kind":"person""#)).is_ok(), "a pack may be a person's or a thing's: the row says");
        assert!(parse(&ok.replace(r#""kind":"thing""#, r#""kind":"pokemon""#)).is_err(), "a Pokemon's row names a species");
        assert!(parse(&ok.replace(r#"{"kind":"thing","pack":"ob0204_00_monsterball"}"#, r#"{"kind":"person","pokemon":"SPECIES_PIDGEY"}"#)).is_err());
        let t = table();
        for (name, row) in t.kinds.iter().chain(t.pics.iter()) {
            assert_eq!(row.kind == Kind::Pokemon, row.pokemon.is_some(), "{name}");
        }
    }
    /// The things importer (tools/letsgo/import_letsgo_things.py, run with the people's) makes exactly the {"object": name} rows of the
    /// table, under the key the game looks up (thing_<name>). The importer's source is read as text: no Let's Go file is needed.
    #[test]
    fn the_things_importer_makes_what_the_table_names() {
        let source = std::fs::read_to_string("tools/letsgo/import_letsgo_things.py").unwrap();
        // THINGS, and SHIPS: the ferry is a row of the table, the liner is the ship the S.S. Anne's screen sails.
        let mut made: Vec<&str> = ["THINGS = [", "SHIPS = ["].iter().flat_map(|head| {
            let listed = source.split(head).nth(1).and_then(|r| r.split(']').next()).unwrap();
            listed.split('(').skip(1).filter_map(|r| r.split('\'').nth(1))
        }).filter(|name| *name != "liner").collect();
        made.sort();
        let mut named: Vec<&str> = table().kinds.values().filter_map(|r| r.object.as_deref()).collect();
        named.sort();
        assert_eq!(made, named);
        assert!(!named.is_empty() && source.contains("return 'thing_' + name"), "the importer's key is thing_<name>");
        // The Museum's exhibits (the close look, exhibit.rs) are rows of the table the importer reads: no list of its own.
        assert!(source.contains("def exhibits()") && !source.contains("EXHIBITS = ["), "the importer reads the exhibits from the table");
        for (species, row) in &table().exhibits {
            assert!(species.starts_with("SPECIES_") && !row.room.is_empty() && !row.part.is_empty(), "{species}");
            assert_eq!(table().exhibit_key(species), Some(format!("thing_{}", row.name)));
        }
        assert!(table().exhibit_key("SPECIES_AERODACTYL").is_some() && table().exhibit_key("SPECIES_KABUTOPS").is_some() && table().exhibit_key("SPECIES_MEW").is_none());
        for name in named {
            let row = table().kinds.values().find(|r| r.object.as_deref() == Some(name)).unwrap();
            assert_eq!(row.key(), Some(format!("thing_{name}").as_str()));
            assert_eq!(row.kind, Kind::Thing);
        }
    }

    /// BUG-5e1a7ba9: the RUBY and the SAPPHIRE lay on their rocks as Poke Balls.
    #[test]
    fn the_ruby_and_the_sapphire_ask_for_no_ball() {
        assert_eq!(plan("OBJ_EVENT_GFX_SAPPHIRE", false, |_| true), Plan::Gem([40, 90, 230]), "a blue gem");
        assert_eq!(plan("OBJ_EVENT_GFX_RUBY", false, |_| true), Plan::Gem([225, 35, 55]), "a red gem");
        let ball = model_key("OBJ_EVENT_GFX_ITEM_BALL");
        assert!(ball.is_some());
        for gem in ["OBJ_EVENT_GFX_RUBY", "OBJ_EVENT_GFX_SAPPHIRE"] {
            assert_ne!(model_key(gem), ball, "{gem} is drawn as the ball");
        }
    }

    /// BL-3184, through the real parts with no window (presence, the world, `Game::interact`, the spawner's own decision): a map with an
    /// item ball spawns a model thing, not a person; a graphic with no row spawns the post; the ball does not walk and does not turn
    /// to the player when it is talked to, as a person does; A on its cell runs its script and the cell blocks; with its flag set the
    /// ball is no longer there, and the cell is free.
    #[test]
    fn a_ball_on_a_map_spawns_as_a_thing_and_stays_one() {
        use crate::actors::Actors as Placed;
        let (core, actor_data) = (crate::core::Data::source(), Actors::source());
        let mut world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let ball = actor_data.maps["route2"].objects.iter().find(|o| o.script == "Route2_EventScript_ItemEther").unwrap().clone();
        assert!(ball.flag != 0, "the ball hides behind a flag");
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut placed = Placed::default();
        placed.load(&actor_data, "route2", &state, &[]).unwrap();
        placed.sync(&mut world, &state);
        let npc = world.map("route2").npcs.iter().find(|n| n.script == ball.script).expect("the ball is on the map").clone();
        // What the spawner draws: the ball's Let's Go model where the player has it, the post where not; never a person.
        let key = model_key("OBJ_EVENT_GFX_ITEM_BALL").unwrap();
        assert_eq!(plan(&npc.graphics, false, |k| k == key), Plan::Model { key, pokemon: false });
        assert_eq!(plan(&npc.graphics, false, |_| false), Plan::Post);
        assert_eq!(plan("OBJ_EVENT_GFX_NOT_A_KIND", false, |_| true), Plan::Post, "a graphic with no row is the post");
        assert!(!table().is_person(&npc.graphics));
        // It does not walk and does not turn: talked to from the south, it keeps its facing; a person in the same place turns.
        assert!(matches!(crate::actors::kind(ball.movement), crate::actors::Kind::Stand));
        let mut game = crate::Game::new(&world, "route2");
        game.field_scripts = true;
        game.position = Cell(npc.at.0, npc.at.1 + 1);
        game.facing = crate::NORTH;
        let facing = |p: &Placed| p.actors.iter().find(|a| a.object.local_id == ball.local_id).unwrap().facing;
        let before = facing(&placed);
        placed.face_talker(&game, false);
        assert_eq!(facing(&placed), before, "a ball never turns to the player");
        let mut town = Placed::default();
        town.load(&actor_data, "pallet", &state, &[]).unwrap();
        let person = town.actors.iter().find(|a| a.present && table().is_person(&a.object.graphics)).expect("a person in Pallet Town").object.clone();
        game.position = Cell(person.at.0, person.at.1 + 1);
        town.face_talker(&game, false);
        assert_eq!(town.actors.iter().find(|a| a.object.local_id == person.local_id).unwrap().facing, crate::SOUTH, "a person does");
        // A on the ball's cell runs its script, and the cell blocks.
        game.position = Cell(npc.at.0, npc.at.1 + 1);
        game.facing = crate::NORTH;
        game.interact(&world);
        assert_eq!(game.pending_script.as_ref().map(|s| s.0.as_str()), Some(ball.script.as_str()));
        assert!(!world.map("route2").walkable(npc.at) && world.map("route2").terrain_walkable(npc.at));
        // The flag flips: the ball is gone from the map and its cell is free.
        state.events.flag_set(ball.flag);
        placed.load(&actor_data, "route2", &state, &[]).unwrap();
        placed.sync(&mut world, &state);
        assert!(!world.map("route2").npcs.iter().any(|n| n.script == ball.script), "hidden by its flag");
        assert!(world.map("route2").walkable(npc.at));
    }
    /// Test 4 (PM-8): every picture the maps' scripts set a picture variable to has a row that a model draws, so a
    /// scripted person cannot fall through to the stand-in.
    #[test]
    fn every_picture_a_script_sets_has_a_model() {
        let t = table();
        let values = variable_values(&Actors::source(), &Scripts::source());
        let set: BTreeSet<u16> = values.iter().map(|v| v.1).collect();
        // Viridian's old man (standing, lying), Fuchsia's fossil display (FireRed's own scripts).
        assert!(set.is_superset(&[32, 34, 118, 147].into()), "{values:?}");
        for (var, value, label) in &values {
            let picture = t.picture(*value).unwrap_or_else(|| panic!("{label} sets {var:#x} to picture {value}, which has no row"));
            assert!(matches!(t.drawn(&picture), Drawn::Model(_)), "{label}: {picture}");
            assert_eq!(t.resolve("OBJ_EVENT_GFX_VAR_0", |v| (v == *var).then_some(*value)), picture);
        }
        // Not yet set (or a value with no row): the variable picture stays, drawn as the stand-in.
        assert_eq!(t.resolve("OBJ_EVENT_GFX_VAR_0", |_| Some(9999)), "OBJ_EVENT_GFX_VAR_0");
        assert_eq!(t.resolve("OBJ_EVENT_GFX_MOM", |_| Some(32)), "OBJ_EVENT_GFX_MOM");
        assert_eq!(t.drawn("OBJ_EVENT_GFX_VAR_0"), Drawn::Variable(0x4010));
    }
    /// Test 2 (PM-2): every row names a FireRed kind the maps place or a script sets (or a named person whose map
    /// is to come), and a Let's Go pack by its file name; none of the animation-only packs.
    #[test]
    fn every_row_names_a_real_kind_and_pack() {
        let t = table();
        let actors = Actors::source();
        let placed: BTreeSet<&str> = actors.maps.values().flat_map(|m| m.objects.iter().map(|o| t.kind(&o.graphics))).collect();
        let mut scripted: BTreeSet<String> = variable_values(&actors, &Scripts::source()).iter().filter_map(|v| t.picture(v.1)).collect();
        // The Trainer Tower's floors set their trainers' pictures from the Tower's own sets, not from a map script (trainer_tower.c 559
        // SetTrainerTowerNPCGraphics, the class tables at 105-201, and its YOUNGSTER fallback at 576 and 594): SIS_AND_BRO's TUBER_M_LAND is drawn there.
        let sets = crate::trainer_tower::sets();
        scripted.insert(crate::tower_sets::FALLBACK_OBJ_GFX.to_string());
        for look in sets.looks.values() {
            scripted.extend(look.single.iter().map(|l| l.obj_gfx.clone()));
            scripted.extend(look.double.iter().flat_map(|d| d.obj_gfx.iter().cloned()));
        }
        // Section 3: the Gym Leaders and the Elite Four whose maps are not imported yet keep their rows.
        let to_come = ["SABRINA", "BLAINE", "LORELEI", "BRUNO", "AGATHA", "LANCE", "REMAKER_DESK", "MEW_TRUCK", "MEW_SWITCH", "MEW_TRUCK_TAIL", "MEW_GATE"]; // REMAKER_DESK: placed by own-scenes.json (D-570(2)); MEW_TRUCK and MEW_SWITCH: own people of the empty dock (D-570(1)); none is on a FireRed map
        for (name, row) in &t.kinds {
            assert!(placed.contains(name.as_str()) || scripted.contains(&format!("{PREFIX}{name}")) || to_come.contains(&name.as_str()), "{name}: no such kind on the maps");
            if let Some(pack) = &row.pack {
                let ok = pack.len() > 10 && (pack.starts_with("tr0") || pack.starts_with("ob0")) && pack.as_bytes()[6] == b'_' && pack.as_bytes()[9] == b'_';
                assert!(ok, "{name}: {pack}");
                assert!(!ANIMATION_ONLY.contains(&pack.as_str()), "{name}: {pack} holds only animations");
            }
        }
        for kind in &placed {
            assert!(t.kinds.contains_key(*kind), "{kind} is placed and has no row");
        }
    }
    /// Oak's lab, beside the owner's photo of Let's Go: the three balls on the table were 1.7 times its size. A ball on furniture in a room
    /// is drawn at that; one on the floor, out of doors, or any other thing keeps its size.
    #[test]
    fn a_ball_on_furniture_in_a_room_is_the_size_lets_go_shows_it() {
        let ball = "OBJ_EVENT_GFX_ITEM_BALL";
        let on_the_table = resting_scale(ball, true, 0.49);
        // Let's Go's lab model holds its own balls: 0.191 across. The item ball's file is 8.5 cm, drawn 4.13 times that on the floor.
        assert!((on_the_table * 0.085 * 4.13 - 0.191).abs() < 0.002, "{on_the_table}");
        assert_eq!(resting_scale(ball, true, 0.), 1., "on the floor");
        assert_eq!(resting_scale(ball, false, 0.49), 1., "a rock out of doors");
        assert_eq!(resting_scale("OBJ_EVENT_GFX_CLIPBOARD", true, 0.49), 1.);
    }
    /// The keys follow the rule at the top of this file (the importer's model_key is the same rule).
    #[test]
    fn model_keys() {
        assert_eq!(model_key("OBJ_EVENT_GFX_MOM"), Some("tr0005_00_mother"));
        assert_eq!(model_key("0"), Some("red"));
        assert_eq!(model_key("OBJ_EVENT_GFX_RED_NORMAL"), Some("red"));
        assert_eq!(model_key("OBJ_EVENT_GFX_OLD_MAN_LYING_DOWN"), Some("tr0064_00_oldm-ev9999_sleep01_loop"));
        assert_eq!(model_key("OBJ_EVENT_GFX_CUT_TREE"), Some("kit_cut_tree"));
        assert_eq!(model_key("OBJ_EVENT_GFX_ROCK_SMASH_ROCK"), Some("kit_boulder@0.7"));
        assert_eq!(model_key("OBJ_EVENT_GFX_NIDORAN_F"), Some("nidoran_f"));
        assert_eq!(model_key("OBJ_EVENT_GFX_ITEM_BALL"), Some("ob0204_00_monsterball@4.13"));
        assert_eq!(model_key("OBJ_EVENT_GFX_CLIPBOARD"), Some("ob0009_00_tablet"));
        assert_eq!(model_key("OBJ_EVENT_GFX_TOWN_MAP"), None);
        assert!(matches!(table().drawn("OBJ_EVENT_GFX_TOWN_MAP"), Drawn::Flat(_)));
        assert_eq!(model_key("OBJ_EVENT_GFX_FOSSIL"), Some("thing_fossil"));
        assert_eq!(model_key("OBJ_EVENT_GFX_OLD_AMBER"), Some("thing_amber"));
        assert_eq!(table().drawn("OBJ_EVENT_GFX_SS_ANNE"), Drawn::WithPlace);
        assert_eq!(model_key("OBJ_EVENT_GFX_NOT_A_KIND"), None);
        assert_eq!(table().drawn("OBJ_EVENT_GFX_NOT_A_KIND"), Drawn::StandIn);
    }
    /// Review N1: an install whose models are still the older import's (keys blue, youngster, ...) keeps drawing
    /// those people after the update, until Setup adds the files again; then the table's models are drawn.
    #[test]
    fn an_older_import_keeps_its_people_until_added_again() {
        let old = ["red", "blue", "brock", "youngster", "camper", "woman", "fat_man", "scientist", "clerk", "girl", "old_man"];
        let older = |k: &str| old.contains(&k);
        assert_eq!(model_key_in("OBJ_EVENT_GFX_BLUE", older), Some("blue"));
        assert_eq!(model_key_in("OBJ_EVENT_GFX_BOY", older), Some("youngster"));
        assert_eq!(model_key_in("OBJ_EVENT_GFX_WOMAN_3", older), Some("woman"));
        assert_eq!(model_key_in("OBJ_EVENT_GFX_LASS", older), Some("girl"));
        assert_eq!(model_key_in("OBJ_EVENT_GFX_OLD_MAN_2", older), Some("old_man"));
        // Every kind the older import drew is still drawn by it.
        let drawn_before = ["BLUE", "BROCK", "YOUNGSTER", "BOY", "CAMPER", "WOMAN_1", "WOMAN_2", "WOMAN_3", "FAT_MAN", "SCIENTIST", "CLERK", "LASS", "OLD_MAN_1", "OLD_MAN_2"];
        for k in drawn_before {
            let key = model_key_in(&format!("{PREFIX}{k}"), older).unwrap();
            assert!(older(key), "{k}: {key}");
        }
        // A kind it never drew stays the stand-in (its table key, not held).
        assert_eq!(model_key_in("OBJ_EVENT_GFX_MOM", older), Some("tr0005_00_mother"));
        // Added again: the table's model wins.
        let new = |k: &str| k.starts_with("tr0") || older(k);
        assert_eq!(model_key_in("OBJ_EVENT_GFX_BLUE", new), Some("tr0023_00_green"));
    }
    /// Every pic row names a real TRAINER_PIC of FireRed's trainers and a Let's Go pack by its file name; the trainers'
    /// own pictures reach a model through it.
    #[test]
    fn every_pic_row_names_a_real_pic_and_pack() {
        let core = crate::core::Data::source();
        let used: BTreeSet<&str> = core.trainers.values().map(|t| t.pic.as_str()).collect();
        for (pic, row) in &table().pics {
            assert!(used.contains(pic.as_str()), "{pic}: no trainer has it");
            let pack = row.pack.as_deref().expect("a pic names a pack");
            assert!(pack.starts_with("tr0") && !ANIMATION_ONLY.contains(&pack), "{pic}: {pack}");
        }
        assert_eq!(pic_key("TRAINER_PIC_BUG_CATCHER"), Some("tr0026_00_bugcatcher"));
        assert_eq!(pic_key("TRAINER_PIC_RIVAL_EARLY"), Some("tr0023_00_green"));
        assert_eq!(pic_key("TRAINER_PIC_TWINS"), Some("tr0058_00_childf"));
        // (a) Every picture a trainer uses has a row: nobody is left without a model.
        let unmapped: Vec<&&str> = used.iter().filter(|p| !table().pics.contains_key(**p)).collect();
        assert!(unmapped.is_empty(), "trainer pictures with no row: {unmapped:?}");
    }
    /// (b) A trainer's picture and the object kind of the same person (found by name) give the same pack: BROCK
    /// is LEADER_BROCK, the rival is BLUE, a fisherman is FISHER, and each class that has both.
    #[test]
    fn a_picture_and_an_object_kind_of_the_same_person_give_the_same_pack() {
        let t = table();
        let kind_of = |pic: &str| -> Option<String> {
            let name = pic.strip_prefix("TRAINER_PIC_")?;
            let name = match name {
                "RIVAL_EARLY" | "RIVAL_LATE" | "CHAMPION_RIVAL" => "BLUE",
                "FISHERMAN" => "FISHER",
                "POKEMANIAC" => "POKE_MANIAC",
                "SWIMMER_M" => "SWIMMER_M_WATER",
                "ENGINEER" => "WORKER_M",
                "ROCKET_GRUNT_M" => "ROCKET_M",
                n => n.strip_prefix("LEADER_").or_else(|| n.strip_prefix("ELITE_FOUR_")).unwrap_or(n),
            };
            t.kinds.contains_key(name).then(|| name.to_owned())
        };
        let mut pairs = 0;
        for (pic, row) in &t.pics {
            // A row marked `own` is the CLASS's own model, which differs from the shared walking picture of the object kind by design
            // (a class row's pack may differ from the walking picture's): every other pair is still checked.
            if row.own {
                continue;
            }
            if let Some(kind) = kind_of(pic) {
                pairs += 1;
                assert_eq!(row.pack, t.kinds[&kind].pack, "{pic} and {kind}");
            }
        }
        assert!(pairs > 30, "{pairs}");
    }
    #[test]
    fn a_row_names_one_source() {
        let bad = r#"{"player": {"key": "red", "pack": "tr0022_00_red"}, "aliases": {}, "kinds": {"X": {"pack": "tr0001_00_a", "kit": "b"}}}"#;
        assert!(parse(bad).is_err());
        let var = r#"{"player": {"key": "red", "pack": "tr0022_00_red"}, "aliases": {}, "kinds": {"X": {"variable": "VAR_OBJ_GFX_ID_G"}}}"#;
        assert!(parse(var).is_err());
    }

    /// The photo of 2026-12-05 (SLOWBRO's tail in the house beside it), by the game's own map and table: the SLOWBRO FireRed puts on
    /// Cerulean's (32, 29) faces down, and its tail (1.36 m behind it) reaches north into the house's cells. `settle`, which the
    /// field draws it by, turns it so it reaches into no solid cell, at the size it has.
    #[test]
    fn cerulean_s_slowbro_does_not_reach_into_the_house() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let map = world.map("cerulean");
        let foot = table().foot_of_key(table().row("OBJ_EVENT_GFX_SLOWBRO").and_then(Row::key).unwrap()).expect("SLOWBRO's footprint");
        assert!(foot[1] > 1.0, "its tail is longer than a cell: {foot:?}");
        let north_solid = !map.terrain_walkable(Cell(32, 28));
        assert!(north_solid, "the cell north of it is the house");
        let r = settle_in(map, foot, Cell(32, 29), Cell(0, 1));
        assert!(r.clip < 0.05, "still reaches {} cells into the house: {r:?}", r.clip);
        assert_ne!(r.facing, (0, 1), "facing the camera its tail is in the house, so it turns");
    }

    /// Every Pokemon FireRed places on a map (the table's rows with a footprint), whichever way it faces: the model, at its own size,
    /// can be turned and nudged within its cell so it reaches into no solid cell (the cells a walker cannot enter and a swimmer
    /// cannot use). The list of those that cannot is only the ones whose pen is narrower than the model itself (Fuchsia's KANGASKHAN,
    /// 2.9 m across in a pen two cells high): the model keeps Let's Go's size, so nothing can be turned or nudged to clear them.
    #[test]
    fn no_placed_pokemon_reaches_into_a_solid_cell() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let t = table();
        const TOO_NARROW: [(&str, &str); 1] = [("fuchsia", "OBJ_EVENT_GFX_KANGASKHAN")];
        let mut bad = Vec::new();
        let mut checked = 0;
        let mut tight = std::collections::BTreeSet::new();
        for map in &world.maps {
            for n in &map.npcs {
                let Some(foot) = t.row(&n.graphics).filter(|r| r.kind == Kind::Pokemon).and_then(|r| r.foot) else { continue };
                checked += 1;
                for facing in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                    let r = settle_in(map, foot, n.at, facing);
                    if r.clip > 0.05 && TOO_NARROW.contains(&(map.id.as_str(), n.graphics.as_str())) {
                        tight.insert((map.id.clone(), n.graphics.clone()));
                    } else if r.clip > 0.05 {
                        bad.push(format!("{} {} at {:?} facing {facing:?}: still reaches {:.2} cells", map.id, n.graphics, n.at, r.clip));
                    }
                }
            }
        }
        assert!(checked > 20, "{checked} placed Pokemon checked");
        assert_eq!(tight.len(), TOO_NARROW.len(), "an entry of the narrow-pen list no longer reaches into a wall (or one that does is not listed): {tight:?}");
        bad.sort();
        bad.dedup();
        assert!(bad.is_empty(), "{} reach into solid cells:\n{}", bad.len(), bad.join("\n"));
    }
}
