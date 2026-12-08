//! MELTAN and MELMETAL (0.25.0, D-540; design RESEARCH-meltan-in-rom-hacks.md): the two kinds Let's Go and HOME have past the 386.
//! FireRed has no row for them, so they get rows in the game's own tables, numbered from FireRed's last species number (439, the
//! UNOWN ?) up, numbers nothing else holds, so a save keeps their meaning between versions (as the LINKING CORD's 375 does,
//! added_items.rs). A row is read from Modern's shipped table (data/modern.json `added_species`, made by tools/import_modern.py from
//! the pinned Showdown data): the National number, base stats, type, the one ability, height, weight and Let's Go's level-up list.
//!
//! The ROM hacks' way (D-540): MELTAN is a one-time gift (a POKe BALL in the POWER PLANT, after the Hall of Fame: own-scenes.json POWER_PLANT_MELTAN), and
//! MELMETAL comes from USING a METAL COAT on it, as a stone is used (`EVO_ITEM`, item_use::stone_target), in place of the 400 candies of
//! the games that have candies. Both are past the first 151, so the National POKeDEX gates the evolution as it gates every later kind's
//! (item_use::evolution_gated).
//!
//! What the pinned source does not hold (D-540, the coordinator's rule "never guess"): Showdown's pokedex has no catch rate, base experience,
//! EV yield, growth curve or base friendship, and Let's Go's personal table (the romfs) is not read by the build. Those six are left as the
//! decomp's own default, the all-zero row of SPECIES_NONE (species_info.h `{0}`): 0 each, growth curve 0 (MEDIUM FAST), friendship 0. The
//! gender rate is the source's: its `gender: "N"` is MON_GENDERLESS (255). Neither kind is caught wild or fought as a foe, so the zeros are
//! never read for a catch or an experience award; a later piece that has the personal table sets them in this one place (`UNSOURCED`).
use crate::core::{Data, Species};
use std::collections::HashMap;

/// SPECIES_MELTAN: the first number past FireRed's SPECIES_UNOWN_QMARK (439).
pub const MELTAN: u16 = 440;
/// SPECIES_MELMETAL.
pub const MELMETAL: u16 = 441;
/// The values neither pinned source holds, as the decomp's default row (SPECIES_NONE = {0}) has them: growth curve, base friendship, catch
/// rate, base experience and the six EV yields.
const UNSOURCED: (usize, u8, u8, u16, [u8; 6]) = (0, 0, 0, 0, [0; 6]);

/// FireRed's gender rate (MON_GENDERLESS 255, all male 0, all female 254) of the source's `gender` letter.
fn gender_rate(letter: &str) -> Option<u8> {
    match letter {
        "N" => Some(255),
        "M" => Some(0),
        "F" => Some(254),
        _ => None,
    }
}

const KINDS: [(&str, u16); 2] = [("SPECIES_MELTAN", MELTAN), ("SPECIES_MELMETAL", MELMETAL)];

/// Puts the two kinds into the tables (called by `Data::source`, after FireRed's own are read and the moves and items they name).
pub fn add_to(data: &mut Data) -> Result<(), String> {
    if let Some(other) = data.ids.iter().find(|(k, v)| (**v == MELTAN || **v == MELMETAL) && k.starts_with("SPECIES_")) {
        return Err(format!("number {} is {}'s", other.1, other.0));
    }
    let table = crate::battle::modern_table()["added_species"].as_object().ok_or("no added species in Modern's table")?;
    let metal_coat = data.id("ITEM_METAL_COAT")?;
    let (growth, friendship, catch_rate, exp, ev) = UNSOURCED;
    for (constant, id) in KINDS {
        let row = table.get(constant).ok_or_else(|| format!("{constant}: not in Modern's table"))?;
        let stat = |i: usize| row["base_stats"][i].as_u64().map(|v| v as u16).ok_or_else(|| format!("{constant}: base stat {i}"));
        let base = [stat(0)?, stat(1)?, stat(2)?, stat(3)?, stat(4)?, stat(5)?];
        let types = [row["types"][0].as_u64().ok_or_else(|| format!("{constant}: type"))? as u8, row["types"][1].as_u64().ok_or_else(|| format!("{constant}: type"))? as u8];
        let name = row["abilities"][0].as_str().ok_or_else(|| format!("{constant}: no ability"))?;
        let ability = crate::forms::ability_number(data, name).ok_or_else(|| format!("{constant}: no ability number for {name}"))?;
        let mut learnset = Vec::new();
        for entry in row["letsgo_level_up"].as_array().ok_or_else(|| format!("{constant}: no level-up list"))? {
            let level = entry[0].as_u64().ok_or_else(|| format!("{constant}: a level-up row with no level"))? as u16;
            let mv = entry[1].as_str().ok_or_else(|| format!("{constant}: a level-up row with no move"))?;
            learnset.push([level, *data.ids.get(mv).ok_or_else(|| format!("{constant}: {mv} has no number"))?]);
        }
        let mut fields: HashMap<String, String> = HashMap::new();
        for (key, value) in ["baseHP", "baseAttack", "baseDefense", "baseSpeed", "baseSpAttack", "baseSpDefense"].iter().zip(base) {
            fields.insert((*key).to_string(), value.to_string());
        }
        for (key, value) in ["evYield_HP", "evYield_Attack", "evYield_Defense", "evYield_Speed", "evYield_SpAttack", "evYield_SpDefense"].iter().zip(ev) {
            fields.insert((*key).to_string(), value.to_string());
        }
        fields.insert("types".into(), format!("{{{}, {}}}", types[0], types[1]));
        fields.insert("abilities".into(), format!("{{{ability}, 0}}"));
        fields.insert("expYield".into(), exp.to_string());
        fields.insert("catchRate".into(), catch_rate.to_string());
        fields.insert("friendship".into(), friendship.to_string());
        fields.insert("growthRate".into(), growth.to_string());
        let letter = row["gender"].as_str().ok_or_else(|| format!("{constant}: no gender"))?;
        fields.insert("genderRatio".into(), gender_rate(letter).ok_or_else(|| format!("{constant}: gender {letter}"))?.to_string());
        let evolutions = if id == MELTAN { vec![("EVO_ITEM".to_string(), metal_coat, MELMETAL)] } else { Vec::new() };
        data.species.insert(
            id,
            Species {
                base,
                growth,
                friendship,
                abilities: [ability, 0],
                learnset,
                fields,
                dex: row["num"].as_u64().ok_or_else(|| format!("{constant}: no number"))? as u16,
                height_dm: row["height_dm"].as_u64().unwrap_or(0) as u16,
                weight_hg: row["weight_hg"].as_u64().unwrap_or(0) as u16,
                evolutions,
            },
        );
        data.ids.insert(constant.to_string(), id);
        data.species_labels.insert(id, row["name"].as_str().unwrap_or(&constant[8..]).to_string());
    }
    Ok(())
}

/// The weight (in hectograms) Showdown's pokedex gives one of the two kinds past the 386, by its kind key ("meltan"): MELTAN 8.0 kg, MELMETAL 800 kg.
/// None for any other kind.
pub fn weight_hg(kind_key: &str) -> Option<u64> {
    let table = crate::battle::modern_table()["added_species"].as_object()?;
    table.get(&format!("SPECIES_{}", kind_key.to_uppercase()))?["weight_hg"].as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-540: both kinds are in the game's tables with Let's Go's numbers from the pinned data, past FireRed's 439, with their National
    /// numbers, a level-up list whose every move the game has, and MELTAN evolving into MELMETAL by the METAL COAT.
    #[test]
    fn meltan_and_melmetal_are_kinds_of_the_game_with_letsgo_s_numbers() {
        let d = Data::source();
        let (meltan, melmetal) = (&d.species[&MELTAN], &d.species[&MELMETAL]);
        assert_eq!((d.ids["SPECIES_MELTAN"], d.ids["SPECIES_MELMETAL"]), (440, 441));
        assert_eq!((meltan.base, melmetal.base), ([46, 65, 65, 34, 55, 35], [135, 143, 143, 34, 80, 65]));
        assert_eq!((meltan.dex, melmetal.dex), (808, 809));
        assert_eq!((d.species_label(MELTAN), d.species_label(MELMETAL)), ("MELTAN".to_string(), "MELMETAL".to_string()));
        // STEEL alone (FireRed's number 8, twice).
        assert_eq!((meltan.fields["types"].as_str(), melmetal.fields["types"].as_str()), ("{8, 8}", "{8, 8}"));
        // MAGNET PULL is FireRed's own (42); IRON FIST is an added ability, above FireRed's 77.
        assert_eq!(meltan.abilities[0], 42);
        // Genderless by the source's own letter; the six values neither source holds are the decomp's zero row.
        assert_eq!((meltan.fields["genderRatio"].as_str(), melmetal.fields["genderRatio"].as_str()), ("255", "255"));
        for kind in [meltan, melmetal] {
            assert_eq!((kind.growth, kind.friendship), (0, 0));
            assert!(["catchRate", "expYield", "evYield_HP", "evYield_Attack", "evYield_Defense", "evYield_Speed", "evYield_SpAttack", "evYield_SpDefense"].iter().all(|k| kind.fields[*k] == "0"));
        }
        assert!(melmetal.abilities[0] > 77, "{}", melmetal.abilities[0]);
        assert_eq!(d.text.ability_names[usize::from(melmetal.abilities[0])], "IRON FIST");
        assert_eq!((meltan.height_dm, meltan.weight_hg, melmetal.height_dm, melmetal.weight_hg), (2, 80, 25, 8000));
        for kind in [meltan, melmetal] {
            assert!(!kind.learnset.is_empty() && kind.learnset.iter().all(|[_, m]| d.moves.contains_key(m)));
            assert!(kind.learnset.windows(2).all(|w| w[0][0] <= w[1][0]), "by level");
        }
        let has = |kind: &Species, name: &str| kind.learnset.iter().any(|[_, m]| *m == d.ids[name]);
        assert!(has(meltan, "MOVE_THUNDER_SHOCK") && has(meltan, "MOVE_FLASH_CANNON") && has(melmetal, "MOVE_HYPER_BEAM") && has(melmetal, "MOVE_SUPERPOWER"));
        assert_eq!(meltan.evolutions, vec![("EVO_ITEM".to_string(), d.ids["ITEM_METAL_COAT"], MELMETAL)]);
        assert!(melmetal.evolutions.is_empty());
        // The METAL COAT is what makes MELMETAL, as a stone: nothing else, and no other kind evolves by it.
        assert_eq!(crate::item_use::stone_target(&d, MELTAN, d.ids["ITEM_METAL_COAT"]), Some(MELMETAL));
        assert_eq!(crate::item_use::stone_target(&d, MELTAN, d.ids["ITEM_FIRE_STONE"]), None);
        assert_eq!(crate::item_use::stone_target(&d, d.ids["SPECIES_ONIX"], d.ids["ITEM_METAL_COAT"]), None);
        // Past the first 151: the National POKeDEX gates it (D-540 with PX-5a).
        assert!(crate::item_use::evolution_gated(&d, MELMETAL, false) && !crate::item_use::evolution_gated(&d, MELMETAL, true));
    }

    /// A MELTAN a player is given is a real Pokemon: made at level 50 from these rows, genderless, with the moves of its list at that
    /// level (learn::level_up by the game's own rule), and the POKeDEX keeps it past the 386 without a count.
    #[test]
    fn a_given_meltan_is_a_pokemon_with_its_own_moves() {
        let d = Data::source();
        let mut rng = crate::core::Rng { state: 5, calls: 0 };
        let mon = crate::core::Pokemon::create(&d, &mut rng, MELTAN, 50, 15, None, crate::core::OtId::Player, 1).unwrap();
        assert_eq!(mon.species, MELTAN);
        assert!(mon.stats[0] > 0 && mon.moves[0] != 0, "{:?} {:?}", mon.stats, mon.moves);
        let known: Vec<u16> = mon.moves.iter().copied().filter(|m| *m != 0).collect();
        assert!(known.iter().all(|m| d.species[&MELTAN].learnset.iter().any(|[_, x]| x == m)), "only moves of its list");
        let mut dex = crate::core::Pokedex::default();
        dex.set_caught(MELTAN, mon.personality).unwrap();
        assert!(dex.caught(MELTAN) && !dex.caught(MELMETAL));
    }
}
