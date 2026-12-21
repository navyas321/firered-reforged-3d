//! The forms FireRed itself has (ROAD 0.23.0): UNOWN's 28 letters, CASTFORM's four weather looks and DEOXYS's one form (the ATTACK Forme),
//! each as FireRed's code does it. They are not `forms::Row`s (those are Let's Go's Alolan kinds): a letter is the Pokemon's
//! personality's, a Castform's look is the battle's, and Deoxys has only the one.
//!
//! The model and picture a look is drawn with is found by a key (`unown_b`, `castform_sunny`, `deoxys_attack`). The art is ROAD
//! 0.21.0's: a key with no model falls back to its base kind's (`base_key`; `models::Catalog::entry` follows it).
use crate::core::{Data, Pokemon};

/// A form's key reduced to its kind's: `unown_b` -> `unown`, `castform_rainy[_shiny]` -> `castform`, `deoxys_attack` -> `deoxys`. None for a key
/// that is not one of these.
pub fn base_key(key: &str) -> Option<&'static str> {
    if key == "unown" || key.starts_with("unown_") {
        return (key != "unown").then_some("unown");
    }
    if key.starts_with("castform_") {
        return Some("castform");
    }
    (key == "deoxys_attack").then_some("deoxys")
}

pub mod unown {
    use super::*;

    /// NUM_UNOWN_FORMS: A to Z, then "!" and "?".
    pub const FORMS: u8 = 28;
    pub const SPECIES: &str = "SPECIES_UNOWN";

    /// GET_UNOWN_LETTER / GetUnownLetterByPersonality: the two low bits of each of the personality's bytes, joined, modulo 28. 0 is A.
    pub fn letter(personality: u32) -> u8 {
        let n = ((personality & 0x0300_0000) >> 18) | ((personality & 0x0003_0000) >> 12) | ((personality & 0x0000_0300) >> 6) | (personality & 0x0000_0003);
        (n % u32::from(FORMS)) as u8
    }

    /// The letter as written: A to Z, 26 is "!" and 27 is "?".
    pub fn glyph(letter: u8) -> char {
        match letter {
            0..=25 => (b'A' + letter) as char,
            26 => '!',
            _ => '?',
        }
    }

    /// The model and picture key of a letter: A is the kind's own (`unown`), the rest `unown_b` ... `unown_z`, `unown_exclamation`, `unown_question`.
    pub fn key(letter: u8) -> String {
        match letter {
            0 => "unown".into(),
            1..=25 => format!("unown_{}", glyph(letter).to_ascii_lowercase()),
            26 => "unown_exclamation".into(),
            _ => "unown_question".into(),
        }
    }

    /// Whether a Pokemon is an UNOWN.
    pub fn is_unown(data: &Data, species: u16) -> bool {
        data.ids.get(SPECIES).is_some_and(|&id| id == species)
    }

    /// A Pokemon's letter: Some for an UNOWN only.
    pub fn letter_of(data: &Data, m: &Pokemon) -> Option<u8> {
        is_unown(data, m.species).then(|| letter(m.personality))
    }

    /// The chambers of the Tanoby Ruins in the order of their maps (the wild code counts from MONEAN), by the wild tables' key.
    pub const CHAMBERS: [&str; 7] = [
        "seven_island_tanoby_ruins_monean_chamber",
        "seven_island_tanoby_ruins_liptoo_chamber",
        "seven_island_tanoby_ruins_weepth_chamber",
        "seven_island_tanoby_ruins_dilford_chamber",
        "seven_island_tanoby_ruins_scufib_chamber",
        "seven_island_tanoby_ruins_rixy_chamber",
        "seven_island_tanoby_ruins_viapois_chamber",
    ];

    /// sUnownLetterSlots (wild_encounter.c): the letter each of a chamber's twelve land slots gives. MONEAN's is A and a "?"; the last
    /// chamber's is Z and a "!".
    pub const LETTER_SLOTS: [[u8; 12]; 7] = [
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 27],
        [2, 2, 2, 3, 3, 3, 7, 7, 7, 20, 20, 14],
        [13, 13, 13, 13, 18, 18, 18, 18, 8, 8, 4, 4],
        [15, 15, 11, 11, 9, 9, 17, 17, 17, 16, 16, 16],
        [24, 24, 19, 19, 6, 6, 6, 5, 5, 5, 10, 10],
        [21, 21, 21, 22, 22, 22, 23, 23, 12, 12, 1, 1],
        [25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 26],
    ];

    /// The chamber a wild table key is, if it is one.
    pub fn chamber_of(table_key: &str) -> Option<usize> {
        CHAMBERS.iter().position(|c| *c == table_key)
    }

    /// GenerateUnownPersonalityByLetter: draws `(Random() << 16) | Random()` (the high half first) until the personality's letter is
    /// the wanted one. `draw` is Random().
    pub fn personality_for(letter: u8, mut draw: impl FnMut() -> u16) -> u32 {
        loop {
            let high = u32::from(draw());
            let p = (high << 16) | u32::from(draw());
            if self::letter(p) == letter {
                return p;
            }
        }
    }

    /// GenerateWildMon for UNOWN in a chamber: the personality of the slot's letter, the IVs random (USE_RANDOM_IVS), the trainer the player.
    pub fn wild(data: &Data, state: &mut crate::core::State, chamber: usize, slot: usize, level: u8) -> Result<Pokemon, String> {
        let wanted = *LETTER_SLOTS.get(chamber).and_then(|c| c.get(slot)).ok_or("No such chamber slot")?;
        let species = data.id(SPECIES)?;
        let personality = personality_for(wanted, || state.rng.next16());
        let mut mon = Pokemon::create(data, &mut state.rng, species, level, 32, Some(personality), crate::core::OtId::Player, state.trainer_id)?;
        crate::encounter::owe_unclaimed_moves(data, &mut mon, state.rules().split);
        Ok(mon)
    }

    /// What the Summary and the POKeDEX write beside UNOWN's name: its letter.
    pub fn chip(letter: u8) -> String {
        glyph(letter).to_string()
    }
}

pub mod castform {
    use super::*;

    pub const ABILITY_FORECAST: u8 = 59;
    const TYPE_NORMAL: u8 = 0;
    const TYPE_FIRE: u8 = 10;
    const TYPE_WATER: u8 = 11;
    const TYPE_ICE: u8 = 15;

    /// CASTFORM's looks, in FireRed's order (CASTFORM_TO_NORMAL - 1 ...).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Look {
        Normal = 0,
        Sunny = 1,
        Rainy = 2,
        Snowy = 3,
    }

    impl Look {
        pub fn from_number(n: u8) -> Self {
            match n {
                1 => Look::Sunny,
                2 => Look::Rainy,
                3 => Look::Snowy,
                _ => Look::Normal,
            }
        }
        /// The type CastformDataTypeChange gives the look.
        pub fn type_id(self) -> u8 {
            match self {
                Look::Normal => TYPE_NORMAL,
                Look::Sunny => TYPE_FIRE,
                Look::Rainy => TYPE_WATER,
                Look::Snowy => TYPE_ICE,
            }
        }
        /// The model and picture key; the normal look is the kind's own (`castform`).
        pub fn key(self) -> &'static str {
            match self {
                Look::Normal => "castform",
                Look::Sunny => "castform_sunny",
                Look::Rainy => "castform_rainy",
                Look::Snowy => "castform_snowy",
            }
        }
    }

    /// CastformDataTypeChange (battle_util.c 1611-1644) for one battler: the look it changes to, or None for no change. `weather` is the
    /// battle's weather bits (`engine::WEATHER_*`), `has_effect` WEATHER_HAS_EFFECT (no CLOUD NINE or AIR LOCK on the field). Each test is
    /// FireRed's, in its order: a later one overrides an earlier (HAIL over RAIN over SUN).
    pub fn change(species: &str, ability: u8, hp: u16, battler_types: [u8; 2], weather: u16, has_effect: bool) -> Option<Look> {
        if !species.eq_ignore_ascii_case("castform") || ability != ABILITY_FORECAST || hp == 0 {
            return None;
        }
        let mut types = battler_types;
        let is = |types: &[u8; 2], t: u8| types[0] == t || types[1] == t;
        if !has_effect {
            // No weather has effect: normal, if it is not already.
            return (!is(&types, TYPE_NORMAL)).then_some(Look::Normal);
        }
        let mut change = None;
        if weather & (crate::engine::WEATHER_RAIN | crate::engine::WEATHER_SUN | crate::engine::WEATHER_HAIL | crate::engine::WEATHER_SNOW) == 0 && !is(&types, TYPE_NORMAL) {
            types = [TYPE_NORMAL; 2];
            change = Some(Look::Normal);
        }
        for (bits, look) in [(crate::engine::WEATHER_SUN, Look::Sunny), (crate::engine::WEATHER_RAIN, Look::Rainy), (crate::engine::WEATHER_HAIL, Look::Snowy), (crate::engine::WEATHER_SNOW, Look::Snowy)] {
            if weather & bits != 0 && !is(&types, look.type_id()) {
                types = [look.type_id(); 2];
                change = Some(look);
            }
        }
        change
    }

    /// Makes the change: the battler's types are the look's (SET_BATTLER_TYPE) and the look is kept for the picture.
    pub fn apply(types: &mut [u8; 2], shown: &mut u8, look: Look) {
        *types = [look.type_id(); 2];
        *shown = look as u8;
    }

    /// A Pokemon that leaves the field or the battle is its own again: loaded from the party, its types are the kind's (NORMAL).
    pub fn reset(types: &mut [u8; 2], shown: &mut u8) {
        if *shown != 0 {
            *types = [TYPE_NORMAL; 2];
            *shown = 0;
        }
    }
}

pub mod deoxys {
    /// FireRed's DEOXYS is the ATTACK Forme: its stats are the build's own (pokemon.c sDeoxysBaseStats, imported by import_core.py), its
    /// picture and model are this key. A missing model falls back to the kind's (`base_key`).
    pub const KEY: &str = "deoxys_attack";
    pub const SPECIES: &str = "SPECIES_DEOXYS";
}

/// The model key a species NAME draws with where it is placed in the world (people-models.json's `pokemon` rows): the key the battle draws that
/// kind with (`pokemon_key`), so the field and the battle never differ: FireRed's DEOXYS is its ATTACK Forme, any other kind is its own key.
pub fn world_key(species: &str) -> String {
    if species == deoxys::SPECIES { deoxys::KEY.into() } else { crate::battle::kind_key_of(species.trim_start_matches("SPECIES_")) }
}

/// The model and picture key of a Pokemon beyond its kind's own: an UNOWN's letter, DEOXYS's ATTACK Forme; else its regional form's.
pub fn pokemon_key(data: &Data, m: &Pokemon, kind_key: String) -> String {
    if let Some(letter) = unown::letter_of(data, m) {
        return unown::key(letter);
    }
    if data.ids.get(deoxys::SPECIES).is_some_and(|&id| id == m.species) {
        return deoxys::KEY.into();
    }
    kind_key
}

/// `pokemon_key` for a Pokemon in the PC (the same two forms: an UNOWN's letter, DEOXYS's ATTACK Forme; else the kind's key).
pub fn box_pokemon_key(data: &Data, b: &crate::core::BoxPokemon, kind_key: String) -> String {
    if unown::is_unown(data, b.species) {
        return unown::key(unown::letter(b.personality));
    }
    if data.ids.get(deoxys::SPECIES).is_some_and(|&id| id == b.species) {
        return deoxys::KEY.into();
    }
    kind_key
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GET_UNOWN_LETTER: the low two bits of each byte, joined, modulo 28.
    #[test]
    fn the_letter_comes_from_the_personality() {
        assert_eq!(unown::letter(0), 0);
        assert_eq!(unown::letter(0x0000_0001), 1);
        assert_eq!(unown::letter(0x0000_0100), 4);
        assert_eq!(unown::letter(0x0001_0000), 16);
        assert_eq!(unown::letter(0x0100_0000), 64 % 28);
        assert_eq!(unown::letter(0x0303_0303), 255 % 28);
        // Only those bits count.
        assert_eq!(unown::letter(0xFCFC_FCFC), 0);
        assert_eq!((unown::glyph(0), unown::glyph(25), unown::glyph(26), unown::glyph(27)), ('A', 'Z', '!', '?'));
        assert_eq!((unown::key(0).as_str(), unown::key(1).as_str(), unown::key(27).as_str()), ("unown", "unown_b", "unown_question"));
    }

    /// GenerateUnownPersonalityByLetter draws until the letter is the wanted one, the high half first.
    #[test]
    fn a_chamber_slot_gives_its_letter() {
        let mut calls = 0u32;
        let p = unown::personality_for(3, || {
            calls += 1;
            if calls % 2 == 0 { 3 } else { 0 }
        });
        assert_eq!(unown::letter(p), 3);
        // The draws are the halves, high first: the first the draw gives is the high half.
        let mut calls = vec![];
        let p = unown::personality_for(0, || {
            calls.push(0u16);
            if calls.len() % 2 == 1 { 0x0004 } else { 0x0000 }
        });
        assert_eq!(p, 0x0004_0000);
        assert_eq!(unown::letter(p), 0);
        for (c, row) in unown::LETTER_SLOTS.iter().enumerate() {
            assert!(row.iter().all(|l| *l < unown::FORMS), "chamber {c}");
        }
        assert_eq!(unown::chamber_of("seven_island_tanoby_ruins_dilford_chamber"), Some(3));
        assert_eq!(unown::chamber_of("route1"), None);
    }

    /// The real draw: every slot of every chamber makes an UNOWN of the slot's letter, stored in its personality.
    #[test]
    fn every_chamber_slot_makes_its_letter() {
        let data = Data::source();
        let mut state = crate::core::State::new(&data, 7, 99);
        for chamber in 0..7 {
            for slot in 0..12 {
                let mon = unown::wild(&data, &mut state, chamber, slot, 25).unwrap();
                assert_eq!(unown::letter_of(&data, &mon), Some(unown::LETTER_SLOTS[chamber][slot]));
                assert_eq!(mon.level, 25);
            }
        }
        assert!(unown::wild(&data, &mut state, 7, 0, 25).is_err());
    }

    /// CastformDataTypeChange: the type follows the weather; with no weather it is NORMAL; no effect under CLOUD NINE; HAIL beats RAIN beats SUN.
    #[test]
    fn castform_follows_the_weather() {
        use crate::engine::{WEATHER_HAIL, WEATHER_RAIN, WEATHER_SANDSTORM, WEATHER_SUN};
        use castform::Look;
        let ch = |ability: u8, types: [u8; 2], weather: u16, effect: bool| castform::change("Castform", ability, 10, types, weather, effect);
        assert_eq!(ch(59, [0, 0], WEATHER_SUN, true), Some(Look::Sunny));
        assert_eq!(ch(59, [0, 0], WEATHER_RAIN, true), Some(Look::Rainy));
        assert_eq!(ch(59, [0, 0], WEATHER_HAIL, true), Some(Look::Snowy));
        assert_eq!(ch(59, [0, 0], WEATHER_SUN | WEATHER_HAIL, true), Some(Look::Snowy));
        assert_eq!(ch(59, [0, 0], 0, true), None, "already normal");
        assert_eq!(ch(59, [0, 0], WEATHER_SANDSTORM, true), None, "a sandstorm is no look");
        let (mut types, mut shown) = ([0u8, 0], 0u8);
        castform::apply(&mut types, &mut shown, Look::Sunny);
        assert_eq!((types, shown), ([10, 10], 1));
        assert_eq!(ch(59, types, WEATHER_SUN, true), None, "already FIRE");
        assert_eq!(ch(59, types, 0, true), Some(Look::Normal), "the weather ended");
        assert_eq!(ch(59, types, WEATHER_SANDSTORM, true), Some(Look::Normal));
        assert_eq!(ch(59, types, WEATHER_SUN, false), Some(Look::Normal), "CLOUD NINE: no weather has effect");
        assert_eq!(ch(59, [0, 0], WEATHER_SUN, false), None);
        // Only a CASTFORM with FORECAST that is standing.
        assert_eq!(ch(0, [0, 0], WEATHER_SUN, true), None);
        assert_eq!(castform::change("Pidgey", 59, 10, [0, 2], WEATHER_SUN, true), None);
        assert_eq!(castform::change("Castform", 59, 0, [0, 0], WEATHER_SUN, true), None);
        // Leaving the field: its own looks again.
        castform::reset(&mut types, &mut shown);
        assert_eq!((types, shown), ([0, 0], 0));
    }

    /// A look's key: the base kind's own for a missing model, and a Pokemon's key by kind.
    #[test]
    fn the_keys_fall_back_to_the_kind() {
        assert_eq!(base_key("unown_b"), Some("unown"));
        assert_eq!(base_key("unown"), None);
        assert_eq!(base_key("castform_snowy_shiny"), Some("castform"));
        assert_eq!(base_key("deoxys_attack"), Some("deoxys"));
        assert_eq!(base_key("pidgey"), None);
        assert_eq!(castform::Look::from_number(2).key(), "castform_rainy");
        let data = Data::source();
        let mut state = crate::core::State::new(&data, 7, 99);
        let unown = unown::wild(&data, &mut state, 0, 11, 5).unwrap();
        assert_eq!(pokemon_key(&data, &unown, "unown".into()), "unown_question");
        let id = data.id(deoxys::SPECIES).unwrap();
        let mut deoxys = unown.clone();
        deoxys.species = id;
        assert_eq!(pokemon_key(&data, &deoxys, "deoxys".into()), "deoxys_attack");
        // BUG-e435feff (D-713): Birth Island's DEOXYS (picture 150) is drawn with the key the battle draws DEOXYS with, whatever the catalog holds.
        assert_eq!(crate::people_models::model_key("OBJ_EVENT_GFX_DEOXYS_N"), Some(pokemon_key(&data, &deoxys, "deoxys".into()).as_str()));
        assert_eq!(crate::people_models::model_key("OBJ_EVENT_GFX_PIKACHU"), Some("pikachu"));
        deoxys.species = data.id("SPECIES_PIDGEY").unwrap();
        assert_eq!(pokemon_key(&data, &deoxys, "pidgey".into()), "pidgey");
    }

    /// DEOXYS is FireRed's ATTACK Forme: its base stats are the build's (HP 50, ATTACK 180, DEFENSE 20, SPEED 150, SP. ATK 180, SP. DEF 20).
    #[test]
    fn deoxys_is_the_attack_forme() {
        let data = Data::source();
        let row = &data.species[&data.id(deoxys::SPECIES).unwrap()];
        assert_eq!(row.base, [50, 180, 20, 150, 180, 20]);
    }
}
