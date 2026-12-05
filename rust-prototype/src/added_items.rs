//! The items this game adds to FireRed's table (0.16.0): the LINKING CORD, a key item that makes the kinds that evolve by trade
//! evolve (design POKEDEX-every-kind-in-one-game.md PX-3a, A-78; item_use::trade_evolution is the rule). FireRed has no such
//! item, so it has no row in the imported tables: this module gives it one in the game's own tables, numbered from FireRed's
//! item count (ITEMS_COUNT, include/constants/items.h: 375, the first number after ITEM_SAPPHIRE) up, a number nothing else
//! holds, so a save's bag keeps its meaning between versions. Its words are written for this game.
use crate::core::{Data, Item};
use std::collections::HashMap;

/// The LINKING CORD's name as the game's constants write it.
pub const LINKING_CORD: &str = "ITEM_LINKING_CORD";
/// FireRed's ITEMS_COUNT: the LINKING CORD is the first number above FireRed's last item.
pub const LINKING_CORD_ID: u16 = 375;

/// The DESTINY KNOT (BR-6): a held item of the later games, the one Modern's EGG IVS row reads (breeding.rs: a parent holding it passes five
/// IVs instead of three). It has FireRed's number after the LINKING CORD's; no FireRed hold effect (the rule reads the item itself). It is
/// in no shop and no place in the world yet: 0.23.0's design puts it (a Modern-only reward) where it decides.
pub const DESTINY_KNOT: &str = "ITEM_DESTINY_KNOT";
pub const DESTINY_KNOT_ID: u16 = 376;

/// The PRISM SCALE (PX-3): the later games' item that makes FEEBAS MILOTIC where FireRed's way (beauty, the contests) has no road here. It is used on
/// the Pokemon as a stone is (the evolution table's EVO_ITEM row for FEEBAS is added with it) and is used up. Celio hands one over at the Hoenn link.
pub const PRISM_SCALE: &str = "ITEM_PRISM_SCALE";
pub const PRISM_SCALE_ID: u16 = 377;

/// PX-4: the number of the Game Corner's Pokemon prize list that holds both versions' prizes (script_menu.c sMultichoiceList_GameCornerPokemonPrizes
/// has FireRed's five and LeafGreen's five): it follows FireRed's set (14) with PINSIR, LeafGreen's, between DRATINI and SCYTHER, and is asked by
/// the clerk's own script (own-scenes.json OwnScene_Prize_Choose) under Modern and Custom; FireRed original asks set 14 as ever.
pub const PRIZES_BOTH_SET: u8 = 65;

/// Adds that set to the game's multichoice lists (called by `Data::source`).
pub fn add_prize_list(data: &mut Data) -> Result<(), String> {
    let firered = data.choice_lists.set(14).ok_or("no multichoice set 14")?.clone();
    if usize::from(PRIZES_BOTH_SET) != data.choice_lists.multichoice.len() || firered.rows.len() != 6 {
        return Err(format!("the prize list: {} sets, set 14 has {} rows", data.choice_lists.multichoice.len(), firered.rows.len()));
    }
    let mut rows = firered.rows;
    // LeafGreen's price (gText_Pinsir_2500Coins) beside FireRed's own rows: DRATINI 2,800, SCYTHER 5,500.
    rows.insert(3, crate::choice_list::Row { left: "PINSIR".into(), right: "2,500 COINS".into() });
    data.choice_lists.multichoice.push(crate::choice_list::Set { id: PRIZES_BOTH_SET, name: "GameCornerPokemonPrizesBoth".into(), rows });
    Ok(())
}

/// One added item's row of the table, in the shape of FireRed's own rows (the fields `Data::items` readers look at).
fn key_item(name: &str, id: &str, description: &str) -> Item {
    let mut fields: HashMap<String, serde_json::Value> = HashMap::new();
    let text = |s: &str| serde_json::Value::String(s.to_string());
    fields.insert("english".into(), text(name));
    fields.insert("itemId".into(), text(id));
    fields.insert("price".into(), 0.into());
    fields.insert("holdEffect".into(), text("HOLD_EFFECT_NONE"));
    fields.insert("holdEffectParam".into(), 0.into());
    fields.insert("description_english".into(), text(description));
    // importance 1 is FireRed's own "a key item": it cannot be held or thrown away.
    fields.insert("importance".into(), 1.into());
    fields.insert("registrability".into(), 0.into());
    fields.insert("type".into(), text("ITEM_TYPE_BAG_MENU"));
    // The stones' own use function: the BAG's USE opens the Pokemon chooser (item_use::field_use).
    fields.insert("fieldUseFunc".into(), text("FieldUseFunc_EvoItem"));
    fields.insert("battleUsage".into(), 0.into());
    fields.insert("battleUseFunc".into(), text("NULL"));
    fields.insert("secondaryId".into(), 0.into());
    Item { pocket: "POCKET_KEY_ITEMS".into(), fields }
}

/// Puts the added items into the tables (called by `Data::source`, after FireRed's own are read).
pub fn add_to(data: &mut Data) -> Result<(), String> {
    if let Some(other) = data.ids.iter().find(|(k, v)| **v == LINKING_CORD_ID && k.starts_with("ITEM_")) {
        return Err(format!("{LINKING_CORD}: number {LINKING_CORD_ID} is {}'s", other.0));
    }
    if data.items.contains_key(&LINKING_CORD_ID) || data.ids.insert(LINKING_CORD.into(), LINKING_CORD_ID).is_some() {
        return Err(format!("{LINKING_CORD}: already in the tables"));
    }
    data.items.insert(
        LINKING_CORD_ID,
        key_item("LINKING CORD", LINKING_CORD, "A strange cord that makes a\nPOK\u{e9}MON that evolves by trade\nevolve when it is used on it."),
    );
    if data.items.contains_key(&DESTINY_KNOT_ID) || data.ids.insert(DESTINY_KNOT.into(), DESTINY_KNOT_ID).is_some() {
        return Err(format!("{DESTINY_KNOT}: already in the tables"));
    }
    let row = serde_json::json!({
        "pocket": "POCKET_ITEMS", "english": "DESTINY KNOT", "itemId": DESTINY_KNOT, "price": 0, "holdEffect": "HOLD_EFFECT_NONE", "holdEffectParam": 0,
        // The later games' words (the held item that binds a baby to its parents' stats), in FireRed's three lines of 36 characters.
        "description_english": "A long, thin, bright red string.
If the holder falls in love, so does
the foe. Passes five IVs to a baby.",
        "importance": 0, "registrability": 0, "type": "ITEM_TYPE_BAG_MENU", "fieldUseFunc": "FieldUseFunc_OakStopsYou", "battleUsage": 0,
        "battleUseFunc": "NULL", "secondaryId": 0,
    });
    data.items.insert(DESTINY_KNOT_ID, serde_json::from_value(row).map_err(|e| format!("{DESTINY_KNOT}: {e}"))?);
    if data.items.contains_key(&PRISM_SCALE_ID) || data.ids.insert(PRISM_SCALE.into(), PRISM_SCALE_ID).is_some() {
        return Err(format!("{PRISM_SCALE}: already in the tables"));
    }
    // An item of the ITEMS pocket the BAG's USE takes to the Pokemon chooser, as a stone (FieldUseFunc_EvoItem); it is used up by the evolution.
    let scale = serde_json::json!({
        "pocket": "POCKET_ITEMS", "english": "PRISM SCALE", "itemId": PRISM_SCALE, "price": 0, "holdEffect": "HOLD_EFFECT_NONE", "holdEffectParam": 0,
        "description_english": "A mysterious scale that makes a\nFEEBAS evolve into MILOTIC\nwhen it is used on it.",
        "importance": 0, "registrability": 0, "type": "ITEM_TYPE_BAG_MENU", "fieldUseFunc": "FieldUseFunc_EvoItem", "battleUsage": 0,
        "battleUseFunc": "NULL", "secondaryId": 0,
    });
    data.items.insert(PRISM_SCALE_ID, serde_json::from_value(scale).map_err(|e| format!("{PRISM_SCALE}: {e}"))?);
    // FireRed's FEEBAS evolves by beauty (EVO_BEAUTY, the contests' condition), which nothing here raises: the scale is its way.
    let (feebas, milotic) = (data.ids["SPECIES_FEEBAS"], data.ids["SPECIES_MILOTIC"]);
    data.species.get_mut(&feebas).ok_or("FEEBAS has no row")?.evolutions.push(("EVO_ITEM".to_string(), PRISM_SCALE_ID, milotic));
    // AL-4a, AL-4b: the two tickets of FireRed's table come with the Hall of Fame (`State::give_event_tickets`). FireRed gave them by MYSTERY
    // GIFT, which this game does not have; their lines (FireRed's three-line form) say so honestly.
    for (name, line) in [
        ("ITEM_MYSTIC_TICKET", "Boards the ship to NAVEL ROCK.\nThere is no MYSTERY GIFT in this\ngame; the HALL OF FAME gave it."),
        ("ITEM_AURORA_TICKET", "Boards the ship to BIRTH ISLAND.\nThere is no MYSTERY GIFT in this\ngame; the HALL OF FAME gave it."),
    ] {
        let id = *data.ids.get(name).ok_or_else(|| format!("{name}: not in FireRed's table"))?;
        data.items.get_mut(&id).ok_or_else(|| format!("{name}: no row"))?.fields.insert("description_english".into(), line.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AL-4a/AL-4b: the two tickets are key items of FireRed's table whose lines say where they come from, three lines of 36 characters at most.
    #[test]
    fn the_two_tickets_say_where_they_come_from() {
        let data = Data::source();
        for (name, place) in [("ITEM_MYSTIC_TICKET", "NAVEL ROCK"), ("ITEM_AURORA_TICKET", "BIRTH ISLAND")] {
            let id = data.ids[name];
            assert_eq!(data.pocket(id), Some(1), "{name}: KEY ITEMS");
            let line = data.items[&id].fields["description_english"].as_str().unwrap();
            let rows: Vec<&str> = line.split("\n").collect();
            assert!(line.contains(place) && line.contains("MYSTERY GIFT") && rows.len() == 3 && rows.iter().all(|r| r.chars().count() <= 36), "{name}: {line:?}");
        }
    }

    /// The cord is a key item (pocket 1, importance 1), used on a Pokemon from the BAG, with a name, a line and a number no
    /// FireRed item has.
    #[test]
    fn the_linking_cord_is_a_key_item_with_a_number_of_its_own() {
        let data = Data::source();
        let id = data.ids[LINKING_CORD];
        assert_eq!(id, LINKING_CORD_ID);
        assert_eq!(data.pocket(id), Some(1), "KEY ITEMS");
        assert_eq!(data.items[&id].fields["english"], "LINKING CORD");
        assert_eq!(data.items[&id].fields["importance"], 1);
        assert_eq!(crate::item_use::field_use(&data, id), crate::item_use::FieldUse::Party);
        let firered_ids = data.ids.iter().filter(|(k, v)| k.starts_with("ITEM_") && **v == id).count();
        assert_eq!(firered_ids, 1, "no other item has the number");
        // FireRed's items end below it (ITEMS_COUNT is its number); the items this game adds come after it (the DESTINY KNOT, 376), and the KEY STONE
        // and the Mega Stones (mega.rs) are numbered from 400.
        assert!(data.items.keys().filter(|k| **k != id && **k != DESTINY_KNOT_ID && **k != PRISM_SCALE_ID && **k < crate::mega::KEY_STONE_ITEM).all(|k| *k < id), "above every item FireRed has");
    }

    /// BR-6: the DESTINY KNOT is an item of the game's data, in the ITEMS pocket, under a number of its own, held by nobody and sold nowhere.
    #[test]
    fn the_destiny_knot_is_in_the_data_with_a_number_of_its_own() {
        let data = Data::source();
        assert_eq!(data.ids[DESTINY_KNOT], DESTINY_KNOT_ID);
        assert_eq!(data.items[&DESTINY_KNOT_ID].fields["english"], "DESTINY KNOT");
        assert_eq!(data.pocket(DESTINY_KNOT_ID), Some(0), "ITEMS");
        assert_eq!(data.ids.iter().filter(|(k, v)| k.starts_with("ITEM_") && **v == DESTINY_KNOT_ID).count(), 1);
        let line = data.items[&DESTINY_KNOT_ID].fields["description_english"].as_str().unwrap();
        assert!(line.lines().count() == 3 && line.lines().all(|l| l.chars().count() <= 36), "{line}");
    }
}
