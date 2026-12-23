//! The events the game tells the quest log (slice 6c, part 1: item use, battles and shops), as pret's `quest_log_events.c` and `shop.c` record them: what the
//! game's own code hands to `SetQuestLogEvent` is turned into the event's payload words (the words `quest_log_sentences` and `quest_log_more` read back), and the
//! rules that decide whether an event is recorded at all are here, each from the C: wild battles with a one-off Pokemon (Snorlax, the legendary birds, Mewtwo, Lugia,
//! Ho-Oh, Deoxys) are not told (IsSpeciesFromSpecialEncounter); before the game is cleared a normal trainer's battle is not told, nor a wild battle, nor a party
//! reorder (ShouldRegisterEvent_HandlePartyActions), and before the link with the other games opens item events are not told; a Pokemon Center visit and a field move
//! are told only as the scene's own ending (they return TRUE there, so they never start a scene themselves). A wild battle is one record in the script that
//! grows with every Pokemon of the run (RecordEvent_DefeatedWildMon, `WildRun`). A shop visit is two records at most, one for what was bought and one for what was
//! sold, each added up over the visit (RecordItemTransaction, `ShopVisit`). Nothing here touches a script: the caller records what these hand back.
use crate::quest_log::ev;

pub const SPECIES_SNORLAX: u16 = 143;
pub const SPECIES_ARTICUNO: u16 = 144;
pub const SPECIES_ZAPDOS: u16 = 145;
pub const SPECIES_MOLTRES: u16 = 146;
pub const SPECIES_MEWTWO: u16 = 150;
pub const SPECIES_LUGIA: u16 = 249;
pub const SPECIES_HO_OH: u16 = 250;
pub const SPECIES_DEOXYS: u16 = 410;

/// IsSpeciesFromSpecialEncounter.
pub fn is_special_encounter(species: u16) -> bool {
    [SPECIES_SNORLAX, SPECIES_ARTICUNO, SPECIES_ZAPDOS, SPECIES_MOLTRES, SPECIES_MEWTWO, SPECIES_LUGIA, SPECIES_HO_OH, SPECIES_DEOXYS].contains(&species)
}

/// The story the game has reached, as far as deciding what is told needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// FLAG_SYS_GAME_CLEAR.
    pub game_clear: bool,
    /// FLAG_SYS_CAN_LINK_WITH_RS.
    pub can_link_with_rs: bool,
}

/// What a scene already being recorded takes (SetQuestLogEvent where the playback state is not stopped): every event but a story item and a special Pokemon's battle.
/// `is_told`'s story gates only say what may begin a scene.
pub fn is_told_in_scene(id: u16, wild_species: Option<u16>) -> bool {
    crate::quest_log::is_valid_event(id) && id != ev::OBTAINED_STORY_ITEM && !(id == ev::DEFEATED_WILD_MON && wild_species.is_some_and(is_special_encounter))
}

/// Whether an event is told at all (SetQuestLogEvent's gates after the repeat rules): `story_trainer` is a rival, the Champion or a boss, whose battles are told
/// whatever the story; `wild_species` is the species the wild battle defeated (None for a catch alone).
pub fn is_told(id: u16, progress: Progress, story_trainer: bool, wild_species: Option<u16>) -> bool {
    if !crate::quest_log::is_valid_event(id) {
        return false;
    }
    if id == ev::DEFEATED_WILD_MON && wild_species.is_some_and(is_special_encounter) {
        return false;
    }
    // ShouldRegisterEvent_HandlePartyActions: a TRUE there means "not told".
    if id == ev::USED_FIELD_MOVE || id == ev::USED_PKMN_CENTER {
        return false;
    }
    if !progress.game_clear && (id == ev::SWITCHED_PARTY_ORDER || id == ev::DEFEATED_WILD_MON || (id == ev::DEFEATED_TRAINER && !story_trainer)) {
        return false;
    }
    if !progress.can_link_with_rs
        && [
            ev::USED_ITEM,
            ev::GAVE_HELD_ITEM,
            ev::GAVE_HELD_ITEM_BAG,
            ev::GAVE_HELD_ITEM_PC,
            ev::TOOK_HELD_ITEM,
            ev::SWAPPED_HELD_ITEM,
            ev::SWAPPED_HELD_ITEM_PC,
            ev::SWITCHED_PARTY_MON_FOR_PC_MON,
            ev::WITHDREW_MON_PC,
            ev::DEPOSITED_MON_PC,
        ]
        .contains(&id)
    {
        return false;
    }
    true
}

/// RecordEvent_UsedItem's three words: the item, the Pokemon it was used on (0xFFFF when none), and what it carried (the map section of an escape rope's exit, the
/// move a TM or HM replaced, 0xFFFF when none).
pub fn used_item(item: u16, species: Option<u16>, param: Option<u16>) -> [u16; 3] {
    [item, species.unwrap_or(0xFFFF), param.unwrap_or(0xFFFF)]
}

/// RecordEvent_DefeatedTrainer's four words, for a normal trainer, a gym leader, an Elite Four member (the Champion's has three words and is made by `champion`).
pub fn defeated_trainer(opponent_species: u16, player_species: u16, trainer_id: u16, map_sec: u8, hp_fraction: u8) -> [u16; 4] {
    [opponent_species, player_species, trainer_id, u16::from(map_sec) | (u16::from(hp_fraction) << 8)]
}

/// The Champion's record keeps the three words the battle names; the map and the fraction are not kept.
pub fn champion(opponent_species: u16, player_species: u16, hp_fraction: u8) -> [u16; 3] {
    [opponent_species, player_species, u16::from(hp_fraction)]
}

/// A wild battle's record of the run so far (RecordEvent_DefeatedWildMon): the last species defeated, the last species caught, how many of each (0xFF at most) and
/// the map section the last was in. The same record is rewritten in place for every Pokemon until another event ends the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WildRun {
    defeated: u16,
    caught: u16,
    n_defeated: u8,
    n_caught: u8,
    map_sec: u8,
}

impl WildRun {
    /// One more battle ended: `defeated` and `caught` are the species (0 for none).
    pub fn add(&mut self, defeated: u16, caught: u16, map_sec: u8) {
        if defeated != 0 {
            self.defeated = defeated;
            self.n_defeated = self.n_defeated.saturating_add(1);
        }
        if caught != 0 {
            self.caught = caught;
            self.n_caught = self.n_caught.saturating_add(1);
        }
        self.map_sec = map_sec;
    }

    /// The four payload words: the two species, the counts (defeated low byte, caught high), the map section.
    pub fn words(&self) -> [u16; 4] {
        [self.defeated, self.caught, u16::from(self.n_defeated) | (u16::from(self.n_caught) << 8), u16::from(self.map_sec)]
    }
}

/// shop.c's `struct QuestLogEvent_Shop` for one kind of transaction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    kind: u8,
    last_item: u16,
    quantity: u16,
    money: u32,
    multiple: bool,
}

/// One visit to a Pokemon Mart (RecordItemTransaction, RecordTransactionForQuestLog): buying is kind 1, selling kind 2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopVisit {
    slots: [Tally; 2],
}

pub const BOUGHT: u8 = 1;
pub const SOLD: u8 = 2;

impl ShopVisit {
    /// A purchase or a sale of `quantity` of `item`, whose shop price is `price` (selling earns half, as `price >> (kind - 1)`).
    pub fn record(&mut self, item: u16, quantity: u16, kind: u8, price: u32) {
        let at = if self.slots[0].kind == kind {
            0
        } else if self.slots[1].kind == kind {
            1
        } else if self.slots[0].kind == 0 {
            self.slots[0].kind = kind;
            0
        } else {
            self.slots[1].kind = kind;
            1
        };
        let t = &mut self.slots[at];
        if t.last_item != 0 {
            t.multiple = true;
        }
        t.last_item = item;
        if t.quantity < 999 {
            t.quantity = (t.quantity + quantity).min(999);
        }
        if t.money < 999_999 {
            t.money = (t.money + (price >> (kind - 1)) * u32::from(quantity)).min(999_999);
        }
    }

    /// The visit ends at the shop's door in `map_sec`: the events to tell, first what happened first, each as (event id, payload words). A bought record always says
    /// "multiple" (the C ignores the flag and assumes it); a sold record says what it counted.
    pub fn events(&self, map_sec: u8) -> Vec<(u16, Vec<u16>)> {
        self.slots
            .iter()
            .filter(|t| t.kind != 0)
            .map(|t| {
                let multiple = if t.kind == BOUGHT { true } else { t.multiple };
                let id = t.kind as u16 + ev::BOUGHT_ITEM - 1;
                (id, vec![t.last_item, t.quantity, (t.money >> 16) as u16, t.money as u16, u16::from(map_sec) | (u16::from(multiple) << 8)])
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log::cmd_size;
    use crate::quest_log_more::{sentence_more, NamesMore, Pocket};
    use crate::quest_log_sentences::{sentence, Names};

    struct N;
    impl Names for N {
        fn species(&self, id: u16) -> String {
            format!("MON{id}")
        }
        fn item(&self, id: u16) -> String {
            format!("ITEM{id}")
        }
        fn map_section(&self, _: u8) -> String {
            "PEWTER CITY".into()
        }
        fn trainer(&self, id: u16) -> String {
            format!("TRAINER{id}")
        }
        fn trainer_is_rival(&self, _: u16) -> bool {
            false
        }
        fn player(&self) -> String {
            "RED".into()
        }
        fn rival(&self) -> String {
            "GARY".into()
        }
    }
    impl NamesMore for N {
        fn box_name(&self, id: u8) -> String {
            crate::core::PokemonStorage::default().name(id as usize).to_string()
        }
        fn pocket(&self, item: u16) -> Pocket {
            if item == 99 {
                Pocket::KeyItems
            } else {
                Pocket::Items
            }
        }
        fn is_escape_rope(&self, item: u16) -> bool {
            item == 2
        }
        fn is_hm(&self, _: u16) -> bool {
            false
        }
        fn tm_move(&self, _: u16) -> String {
            String::new()
        }
        fn move_name(&self, _: u16) -> String {
            String::new()
        }
        fn gym_badge_of(&self, _: u8) -> Option<usize> {
            None
        }
        fn has_badge(&self, _: usize) -> bool {
            false
        }
        fn is_pallet_town(&self, _: u8) -> bool {
            false
        }
    }

    #[test]
    fn a_scene_being_recorded_takes_field_moves_and_ungated_events() {
        for id in [ev::USED_FIELD_MOVE, ev::USED_PKMN_CENTER, ev::SWITCHED_PARTY_ORDER, ev::USED_ITEM, ev::ARRIVED] {
            assert!(is_told_in_scene(id, None), "{id}");
        }
        assert!(!is_told_in_scene(ev::OBTAINED_STORY_ITEM, None), "a story item begins a scene of its own or is not told");
        assert!(!is_told_in_scene(0, None), "no event");
    }

    #[test]
    fn a_one_off_pokemon_is_never_told_and_the_story_gates_what_else_is() {
        for s in [143, 144, 145, 146, 150, 249, 250, 410] {
            assert!(!is_told(ev::DEFEATED_WILD_MON, Progress { game_clear: true, can_link_with_rs: true }, false, Some(s)), "{s}");
        }
        let early = Progress::default();
        let late = Progress { game_clear: true, can_link_with_rs: true };
        assert!(!is_told(ev::DEFEATED_WILD_MON, early, false, Some(19)), "before the game is cleared no wild battle is told");
        assert!(is_told(ev::DEFEATED_WILD_MON, late, false, Some(19)));
        assert!(!is_told(ev::DEFEATED_TRAINER, early, false, None), "a normal trainer, before the game is cleared");
        assert!(is_told(ev::DEFEATED_TRAINER, early, true, None), "a rival, the Champion or a boss is told");
        assert!(is_told(ev::DEFEATED_GYM_LEADER, early, false, None));
        assert!(!is_told(ev::USED_ITEM, early, false, None), "no item events before the link with the other games opens");
        assert!(is_told(ev::USED_ITEM, Progress { game_clear: false, can_link_with_rs: true }, false, None));
        assert!(is_told(ev::BOUGHT_ITEM, early, false, None) && is_told(ev::SOLD_ITEM, early, false, None), "shops are told at any point");
        assert!(!is_told(ev::USED_FIELD_MOVE, late, false, None) && !is_told(ev::USED_PKMN_CENTER, late, false, None), "they never start a scene");
        assert!(!is_told(ev::INPUT, late, false, None) && !is_told(99, late, false, None));
    }

    #[test]
    fn every_payload_is_as_long_as_its_command_says() {
        assert_eq!(used_item(1, None, None).len() * 2, cmd_size(ev::USED_ITEM).unwrap() - 4);
        assert_eq!(defeated_trainer(1, 2, 3, 4, 5).len() * 2, cmd_size(ev::DEFEATED_TRAINER).unwrap() - 4);
        assert_eq!(defeated_trainer(1, 2, 3, 4, 5).len() * 2, cmd_size(ev::DEFEATED_GYM_LEADER).unwrap() - 4);
        assert_eq!(champion(1, 2, 0).len() * 2, cmd_size(ev::DEFEATED_CHAMPION).unwrap() - 4);
        assert_eq!(WildRun::default().words().len() * 2, cmd_size(ev::DEFEATED_WILD_MON).unwrap() - 4);
        let mut v = ShopVisit::default();
        v.record(1, 1, BOUGHT, 200);
        for (id, w) in v.events(1) {
            assert_eq!(w.len() * 2, cmd_size(id).unwrap() - 4);
        }
    }

    #[test]
    fn a_used_item_reads_back_as_the_game_tells_it() {
        let w = used_item(1, None, None);
        assert_eq!(sentence_more(ev::USED_ITEM, &w, &N).unwrap(), "RED used the\nITEM1.");
        let w = used_item(1, Some(2), None);
        assert_eq!(sentence_more(ev::USED_ITEM, &w, &N).unwrap(), "Used the item ITEM1 on MON2\nat this location.");
        let w = used_item(2, None, Some(1));
        assert_eq!(sentence_more(ev::USED_ITEM, &w, &N).unwrap(), "RED used an ESCAPE ROPE to get\nout from PEWTER CITY.");
    }

    #[test]
    fn a_trainer_battle_reads_back_with_its_map_and_how_it_went() {
        let w = defeated_trainer(4, 1, 2, 2, 1);
        let s = sentence(ev::DEFEATED_TRAINER, &w, 0, &N).unwrap();
        assert!(s.contains("TRAINER2") && s.contains("MON4") && s.contains("MON1") && s.contains("tenaciously"), "{s}");
        let g = sentence(ev::DEFEATED_GYM_LEADER, &defeated_trainer(3, 2, 0, 1, 0), 0, &N).unwrap();
        assert!(g.contains("handily"), "{g}");
        let c = champion(3, 2, 0);
        assert!(sentence(ev::DEFEATED_CHAMPION, &c, 2, &N).unwrap().contains("coolly"));
    }

    #[test]
    fn a_wild_run_grows_in_one_record_and_reads_back_as_told() {
        let mut run = WildRun::default();
        run.add(4, 0, 2);
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &run.words(), 0, &N).unwrap(), "RED managed to defeat the POK\u{e9}MON\nMON4 in PEWTER CITY.");
        run.add(4, 0, 2);
        run.add(0, 3, 2);
        assert_eq!(run.words(), [4, 3, 2 | (1 << 8), 2]);
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &run.words(), 0, &N).unwrap(), "RED defeated 2 POK\u{e9}MON including\nMON4 and caught one MON3\nin PEWTER CITY.");
        for _ in 0..300 {
            run.add(4, 0, 2);
        }
        assert_eq!(run.words()[2] & 0xFF, 0xFF, "the count stops at 255");
    }

    #[test]
    fn a_shop_visit_adds_up_what_was_bought_and_what_was_sold_and_reads_back() {
        let mut v = ShopVisit::default();
        v.record(1, 1, BOUGHT, 300);
        let one = v.events(1);
        assert_eq!(one.len(), 1);
        assert_eq!(sentence_more(one[0].0, &one[0].1, &N).unwrap(), "Went to the POK\u{e9}MON MART in\nPEWTER CITY and bought one \nITEM1.");
        v.record(7, 4, BOUGHT, 200);
        v.record(9, 2, SOLD, 500);
        let all = v.events(1);
        assert_eq!(all.len(), 2, "one record for the buying and one for the selling");
        assert_eq!((all[0].0, all[1].0), (ev::BOUGHT_ITEM, ev::SOLD_ITEM));
        assert_eq!(all[0].1[..4], [7, 5, 0, 1100], "the last item, the total bought, the money spent in two words");
        assert_eq!(all[1].1[..4], [9, 2, 0, 500], "selling earns half the price");
        assert_eq!(all[1].1[4], 1, "one sale: not marked multiple, the map section in the low byte");
        assert!(sentence_more(all[0].0, &all[0].1, &N).unwrap().contains("spent \u{a5}1100"));
        assert!(sentence_more(all[1].0, &all[1].1, &N).unwrap().contains("sold 2 of"));
        v.record(8, 1, SOLD, 100);
        assert_eq!(v.events(1)[1].1[4] >> 8, 1, "a second sale says so");
    }

    #[test]
    fn a_shop_visit_stops_counting_at_999_items_and_999999_money() {
        let mut v = ShopVisit::default();
        for _ in 0..30 {
            v.record(1, 99, BOUGHT, 50_000);
        }
        let e = v.events(0);
        assert_eq!(e[0].1[1], 999);
        assert_eq!((u32::from(e[0].1[2]) << 16) + u32::from(e[0].1[3]), 999_999);
    }
}
