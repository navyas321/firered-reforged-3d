//! The TM CASE and the BERRY POUCH, and teaching a TM or HM (0.10.0 S-7, BL-2964 E7). From FireRed's item.c (how the two
//! pouches come into the BAG: the first TM or berry puts the case or the pouch among the key items, `Bag::add`),
//! tm_case.c (the list, its lines and its order: HMs first, then TMs, each by number; GetTMNumberAndMoveString,
//! SortPocketAndPlaceHMsFirst), berry_pouch.c (its list is sorted by number, SortAndCompactBagPocket), and party_menu.c
//! (ItemUseCB_TMHM, CanMonLearnTMTutor, Task_LearnedMove, Task_ReplaceMoveWithTMHM; 4762-5017, 1867).
//!
//! The rules here are plain functions on the save's data; the screens (item_flow.rs, bag_screen.rs) say FireRed's words.
use crate::core::{Data, Pokemon, State};
use crate::shops::Shops;

/// The pocket numbers the BAG's list holds the two pouches at (core::Data::pocket).
pub const TM_POCKET: usize = 3;
pub const BERRY_POCKET: usize = 4;
/// NUM_TECHNICAL_MACHINES: the first HM is machine 50 (tm_hm_move's index).
const TECHNICAL_MACHINES: usize = 50;
/// NUM_HIDDEN_MACHINES - 1: IsMoveHm does not count the eighth, DIVE (party_menu.c 4724).
const HMS_COUNTED: usize = 7;

/// An item is an HM (ITEM_HM01 and after).
pub fn is_hm_item(data: &Data, item: u16) -> bool {
    data.ids.get("ITEM_HM01").is_some_and(|&hm| item >= hm) && data.tm_hm_move(item).is_some()
}

/// IsMoveHm (party_menu.c 4724): the seven HM moves that cannot be forgotten.
pub fn is_hm_move(data: &Data, move_id: u16) -> bool {
    data.tm_moves.iter().skip(TECHNICAL_MACHINES).take(HMS_COUNTED).any(|&m| m == move_id)
}

/// What teaching a machine to a Pokemon comes to (CanMonLearnTMTutor, party_menu.c 1867).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teach {
    /// Not compatible: "X and Y are not compatible. Y can't be learned."
    Cannot,
    /// Knows it already.
    Knows,
    /// Can learn it: the move.
    Can(u16),
}

/// CanMonLearnTMTutor for a TM or HM item: by the kind's table, then whether it knows the move.
pub fn check(data: &Data, mon: &Pokemon, item: u16) -> Option<(Teach, u16)> {
    let first = *data.ids.get("ITEM_TM01")?;
    let move_id = data.tm_hm_move(item)?;
    let machine = usize::from(item.checked_sub(first)?);
    if !data.can_learn_tmhm(mon.species, machine) {
        return Some((Teach::Cannot, move_id));
    }
    if mon.moves.contains(&move_id) {
        return Some((Teach::Knows, move_id));
    }
    Some((Teach::Can(move_id), move_id))
}

/// GiveMoveToMon into a free slot (pokemon.c GiveMoveToBoxMon): its full PP; false when the four slots are taken
/// (MON_HAS_MAX_MOVES).
pub fn give_move(data: &Data, mon: &mut Pokemon, move_id: u16) -> bool {
    let Some(slot) = mon.moves.iter().position(|&m| m == 0) else { return false };
    mon.moves[slot] = move_id;
    mon.pp[slot] = data.moves.get(&move_id).map_or(0, |m| m.pp);
    true
}

/// AdjustFriendship(FRIENDSHIP_EVENT_LEARN_TMHM) (pokemon.c 5440-5506; delta 1, 1, 0 by band): half again with a SOOTHE
/// BELL, one more for a LUXURY BALL. (The one more for the place it was met is not kept: item_use.rs lists it.)
pub fn adjust_friendship(data: &Data, mon: &mut Pokemon) {
    let band = if mon.friendship >= 200 { 2 } else if mon.friendship >= 100 { 1 } else { 0 };
    let mut delta = [1i16, 1, 0][band];
    if delta > 0 && data.items.get(&mon.held_item).and_then(|i| i.fields.get("holdEffect")).and_then(serde_json::Value::as_str) == Some("HOLD_EFFECT_FRIENDSHIP_UP") {
        delta = 150 * delta / 100;
    }
    let mut friendship = i16::from(mon.friendship) + delta;
    if delta > 0 && data.ids.get("ITEM_LUXURY_BALL") == Some(&mon.poke_ball) {
        friendship += 1;
    }
    mon.friendship = friendship.clamp(0, 255) as u8;
}

/// A line of the TM CASE (tm_case.c GetTMNumberAndMoveString): the number as the shop writes it ("No.39", an HM "No.1")
/// and the move's name.
pub fn line(data: &Data, shops: &Shops, item: u16) -> String {
    let Some(first) = data.ids.get("ITEM_TM01").copied() else { return String::new() };
    let Some(move_id) = data.tm_hm_move(item) else { return String::new() };
    let name = data.text.move_names.get(&move_id.to_string()).cloned().unwrap_or_default();
    let number = if is_hm_item(data, item) {
        format!("{}", item - data.ids["ITEM_HM01"] + 1)
    } else {
        format!("{:02}", item - first + 1)
    };
    format!("{}{number} {name}", shops.say("gText_NumberClear01", &[]))
}

/// The items of a pouch in the order its screen shows them: the TM CASE with the HMs first and each by number
/// (SortPocketAndPlaceHMsFirst), the BERRY POUCH by number (SortAndCompactBagPocket); as (item, how many).
pub fn listed(data: &Data, state: &State, pocket: usize) -> Vec<(u16, u16)> {
    let mut items: Vec<(u16, u16)> = state.bag.pockets.get(pocket).map(|slots| slots.iter().filter(|s| s.item != 0 && s.quantity > 0).map(|s| (s.item, s.quantity)).collect()).unwrap_or_default();
    items.sort_by_key(|&(item, _)| (pocket == TM_POCKET && !is_hm_item(data, item), item));
    items
}

/// The pocket a key item opens as its own list: the TM CASE and the BERRY POUCH.
pub fn pouch_of(data: &Data, item: u16) -> Option<usize> {
    match crate::item_use::field_use(data, item) {
        crate::item_use::FieldUse::Pouch(p) => Some(p),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data::source()
    }
    fn shops() -> Shops {
        Shops::load(std::path::Path::new("data/shops.json")).expect("shops.json")
    }
    fn mon(data: &Data, name: &str) -> Pokemon {
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        Pokemon::create(data, &mut rng, data.ids[name], 20, 15, Some(7), crate::core::OtId::Player, 1).unwrap()
    }

    /// Every TM and HM has its move and its learners: 58 machines, each with a move FireRed names, a line, and (taken
    /// over every kind) someone who can learn it; the table is read back kind by kind from FireRed's own bits.
    #[test]
    fn every_tm_and_hm_has_its_move_and_its_learners() {
        let d = data();
        let s = shops();
        let first = d.ids["ITEM_TM01"];
        assert_eq!(d.tm_moves.len(), 58);
        assert_eq!(d.ids["ITEM_HM08"] - first, 57);
        let mut kinds: Vec<u16> = d.species.keys().copied().collect();
        kinds.sort_unstable();
        for machine in 0..58usize {
            let item = first + machine as u16;
            let mv = d.tm_hm_move(item).unwrap_or_else(|| panic!("machine {machine} has no move"));
            assert!(d.text.move_names.contains_key(&mv.to_string()) || d.moves.contains_key(&mv), "machine {machine}: move {mv} unnamed");
            assert!(!line(&d, &s, item).is_empty());
            // HM numbers are an HM's own: HM01 is "No.1".
            if machine >= 50 {
                assert!(line(&d, &s, item).starts_with(&format!("No.{} ", machine - 49)), "{}", line(&d, &s, item));
                assert!(is_hm_item(&d, item));
            } else {
                assert!(!is_hm_item(&d, item));
            }
            // Someone can learn it (every machine in FireRed has a learner), counted over the table.
            let learners = kinds.iter().filter(|k| d.can_learn_tmhm(**k, machine)).count();
            assert!(learners > 0, "machine {machine} ({mv}) has no learner");
        }
        // The seven HMs that cannot be forgotten (DIVE is not counted): CUT, FLY, SURF, STRENGTH, FLASH, ROCK SMASH, WATERFALL.
        let hms: Vec<bool> = (50..58).map(|i| is_hm_move(&d, d.tm_moves[i])).collect();
        assert_eq!(hms, [true, true, true, true, true, true, true, false]);
    }

    #[test]
    fn brock_s_tm39_is_for_a_kind_that_learns_it_and_not_for_one_that_does_not() {
        let d = data();
        let tm39 = d.ids["ITEM_TM39"];
        assert_eq!(d.tm_hm_move(tm39), Some(d.ids["MOVE_ROCK_TOMB"]));
        let mut geodude = mon(&d, "SPECIES_GEODUDE");
        let (ok, mv) = check(&d, &geodude, tm39).unwrap();
        assert_eq!((ok, mv), (Teach::Can(mv), d.ids["MOVE_ROCK_TOMB"]));
        let (no, _) = check(&d, &mon(&d, "SPECIES_CATERPIE"), tm39).unwrap();
        assert_eq!(no, Teach::Cannot);
        geodude.moves[1] = mv;
        assert_eq!(check(&d, &geodude, tm39).unwrap().0, Teach::Knows);
    }

    #[test]
    fn a_move_goes_into_a_free_slot_with_its_pp_and_a_full_set_refuses() {
        let d = data();
        let mut m = mon(&d, "SPECIES_GEODUDE");
        m.moves = [d.ids["MOVE_TACKLE"], 0, 0, 0];
        assert!(give_move(&d, &mut m, d.ids["MOVE_ROCK_TOMB"]));
        assert_eq!((m.moves[1], m.pp[1]), (d.ids["MOVE_ROCK_TOMB"], d.moves[&d.ids["MOVE_ROCK_TOMB"]].pp));
        m.moves = [1, 2, 3, 4];
        assert!(!give_move(&d, &mut m, 5));
    }

    #[test]
    fn friendship_grows_by_the_band_for_a_machine() {
        let d = data();
        let mut m = mon(&d, "SPECIES_GEODUDE");
        for (start, end) in [(50u8, 51u8), (150, 151), (250, 250)] {
            m.friendship = start;
            adjust_friendship(&d, &mut m);
            assert_eq!(m.friendship, end);
        }
    }

    #[test]
    fn the_case_lists_hms_first_and_each_by_number_and_the_pouch_by_number() {
        let d = data();
        let s = shops();
        let mut st = State::new(&d, 1, 1);
        for name in ["ITEM_TM39", "ITEM_HM01", "ITEM_TM03", "ITEM_HM04"] {
            let State { bag, events, .. } = &mut st;
            assert!(bag.add(&d, events, d.ids[name], 1));
        }
        // The first TM brought the TM CASE among the key items (item.c AddBagItem).
        assert!(st.bag.has(&d, d.ids["ITEM_TM_CASE"], 1));
        let order: Vec<String> = listed(&d, &st, TM_POCKET).iter().map(|&(i, _)| line(&d, &s, i)).collect();
        assert_eq!(order, ["No.1 CUT", "No.4 STRENGTH", "No.03 WATER PULSE", "No.39 ROCK TOMB"]);
        assert_eq!(pouch_of(&d, d.ids["ITEM_TM_CASE"]), Some(TM_POCKET));
        assert_eq!(pouch_of(&d, d.ids["ITEM_BERRY_POUCH"]), Some(BERRY_POCKET));
        {
            let State { bag, events, .. } = &mut st;
            bag.add(&d, events, d.ids["ITEM_ORAN_BERRY"], 2);
            bag.add(&d, events, d.ids["ITEM_CHERI_BERRY"], 1);
        }
        assert!(st.bag.has(&d, d.ids["ITEM_BERRY_POUCH"], 1));
        let berries: Vec<u16> = listed(&d, &st, BERRY_POCKET).iter().map(|x| x.0).collect();
        assert_eq!(berries, [d.ids["ITEM_CHERI_BERRY"], d.ids["ITEM_ORAN_BERRY"]]);
    }
}
