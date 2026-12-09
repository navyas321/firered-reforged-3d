//! The rule rows of the two presets, one list for the census (battle-rules-preset-parity; design/RULES-modern-mechanics.md sections 2a, 4 and 6).
//! Every row the Rules struct has (a field of it) or a preset has with no field of its own (a rule that follows the preset, as NO HMs does), and the
//! parts of MODERN BATTLES that the battle's one switch turns together, each with the crate whose tests hold its witness. The census tests
//! (rules_parity.rs in the library, rules_parity_bin.rs in the game) check that every field of `Rules` that differs between the presets is a row
//! here, that every row here has a witness in the crate it names, and run the witnesses. A row with no witness is listed and fails the census.
use crate::core::Rules;

/// Where a row's witnesses live: the library's tests, the game's (the bin crate's), or one in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    Lib,
    Bin,
    Both,
}

/// One row of the census.
pub struct Row {
    /// The row's name, as the witnesses are listed under it.
    pub id: &'static str,
    /// The field of `Rules` it is (the name its serialised form gives it), or None for a rule that follows the preset or a part of MODERN BATTLES.
    pub field: Option<&'static str>,
    /// For a rule with no field: what the preset gives it, as text, so the census can check the presets differ.
    pub observe: Option<fn(Rules) -> String>,
    pub home: Home,
}

/// The fields of `Rules` that FireRed original and Modern give the same value (and so have no difference to witness).
pub const SAME_IN_BOTH: &[&str] = &["battle_camera"];

fn field(id: &'static str, home: Home) -> Row {
    Row { id, field: Some(id), observe: None, home }
}
fn part(id: &'static str, home: Home) -> Row {
    Row { id, field: None, observe: None, home }
}
fn follows(id: &'static str, observe: fn(Rules) -> String, home: Home) -> Row {
    Row { id, field: None, observe: Some(observe), home }
}

/// Every row. A new field of `Rules` that differs between the presets, or a new rule that follows the preset, is added here with its witness.
pub fn rows() -> Vec<Row> {
    use Home::{Both, Bin, Lib};
    vec![
        field("boxes_from_menu", Bin),
        field("remember_moves", Bin),
        field("split", Lib),
        part("split in the engine's turn", Lib),
        part("modern formula", Lib),
        part("critical hits", Lib),
        part("recoil and drain", Lib),
        part("paralysis and burn", Lib),
        part("sleep", Lib),
        part("fairy type", Lib),
        part("modern details", Lib),
        field("autosave", Bin),
        field("exp_share", Both),
        field("abilities", Lib),
        field("catch_formula", Bin),
        field("poison_field", Lib),
        field("nickname_catch", Bin),
        field("premier_bonus", Lib),
        field("tms_kept", Bin),
        field("bag_unlimited", Lib),
        field("repel_again", Lib),
        field("mega", Bin),
        field("badge_boost", Both),
        field("regional_forms", Bin),
        field("wild_size", Lib),
        field("smart_trainers", Lib),
        field("sensible_wild", Lib),
        field("egg_nature", Lib),
        field("egg_ivs", Lib),
        field("egg_mother_moves", Lib),
        field("egg_ball", Lib),
        field("egg_ability", Lib),
        field("egg_cycles", Lib),
        field("master_trainers", Lib),
        field("day_night", Lib),
        field("battle_scenes", Lib),
        follows("no_hms", |r| r.no_hms().to_string(), Lib),
        follows("shoes_from_start", |r| r.shoes_from_start().to_string(), Bin),
        follows("shiny_odds", |r| r.shiny_odds().to_string(), Lib),
        follows("modern_extras", |r| r.modern_extras().to_string(), Lib),
        follows("following_pokemon", |r| r.following_pokemon().to_string(), Lib),
        follows("beyond_kanto", |r| r.beyond_kanto().to_string(), Lib),
        follows("extra_legends", |r| r.extra_legends().to_string(), Lib),
        follows("ultimate_finals", |r| r.ultimate_finals().to_string(), Lib),
        follows("tutors_again", |r| r.tutors_again().to_string(), Lib),
    ]
}
