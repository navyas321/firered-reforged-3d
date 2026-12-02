//! Held items: GIVE and TAKE as FireRed's party menu and BAG do them (0.10.5, design BL-2964-money-shops-items.md E-7, decision D-61;
//! party_menu.c CursorCB_Give / CursorCB_TakeItem / TryTakeMonItem / GiveItemToMon, Task_GiveHoldItem, Task_HandleSwitchItems*YesNoInput,
//! item_menu.c Task_ItemMenuAction_Give / Task_ItemContext_FieldGive). The rules and FireRed's lines are here; the screens
//! (bag_screen.rs, team_screen.rs, item_flow.rs) ask for them.
//!
//! The counts move exactly, as FireRed moves them: GIVE takes one out of the BAG and puts it in the Pokemon's hand; TAKE puts the one
//! back (and when the pocket has no room for it, refuses and changes nothing); a swap puts the old one back and takes the new one out,
//! or, when the old one has no room, changes nothing. An item is never lost and never doubled.
//!
//! MAIL: the game has no mail to write (FireRed opens the easy chat screen to write it), so GIVE on a MAIL item says FireRed's own line for
//! a place where MAIL can't be written and gives nothing; no Pokemon can hold MAIL, so nothing here handles it held.
use crate::core::{Data, State};
use crate::item_use::{expand, pages, word};

/// An item's name as FireRed writes it.
pub fn name(data: &Data, item: u16) -> String {
    data.items.get(&item).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("?").to_string()
}

/// Whether the item is MAIL (item.c ItemIsMail: the twelve MAIL items).
pub fn is_mail(data: &Data, item: u16) -> bool {
    name(data, item).ends_with(" MAIL")
}

/// Whether the BAG lets the item be given (item_menu.c Task_ItemMenuAction_Give: ItemId_GetImportance == 0; key items and HMs have
/// importance, the TM CASE's TMs and the BERRY POUCH's berries have none). MAIL is not given here (`is_mail`).
pub fn can_hold(data: &Data, item: u16) -> bool {
    data.items.get(&item).and_then(|i| i.fields.get("importance")).and_then(|v| v.as_u64()) == Some(0) && item != 0
}

/// What GIVE says for an item the BAG will not give, or None when the BAG goes on to the party: MAIL (no writing here), an item that
/// can't be held, or no Pokemon on the team (gText_ThereIsNoPokemon).
pub fn give_refusal(data: &Data, item: u16, team: usize) -> Option<String> {
    if is_mail(data, item) {
        return Some(expand(word(data, "gText_CantWriteMailHere"), "", ""));
    }
    if !can_hold(data, item) {
        return Some(expand(word(data, "gText_ItemCantBeHeld"), &name(data, item), ""));
    }
    (team == 0).then(|| expand(word(data, "gText_ThereIsNoPokemon"), "", ""))
}

/// The pocket's own word where the BAG is full for a Pokemon's item (BufferBagFullCantTakeItemMessage): BAG, TM CASE or BERRY POUCH.
fn pocket_word(data: &Data, item: u16) -> String {
    match data.pocket(item) {
        Some(3) => name(data, data.ids["ITEM_TM_CASE"]),
        Some(4) => name(data, data.ids["ITEM_BERRY_POUCH"]),
        _ => expand(word(data, "gText_MenuBag"), "", ""),
    }
}
/// "The BAG is full. The POKéMON's item could not be removed." for the item `old`.
fn bag_full(data: &Data, old: u16) -> Vec<String> {
    pages(word(data, "gText_BagFullCouldNotRemoveItem"), &pocket_word(data, old), "")
}

/// What a Pokemon holds as the screens say it: the item's name, or NONE (gText_PokeSum_Item_None).
pub fn held_name(data: &Data, item: u16) -> String {
    if item == 0 { word(data, "gText_PokeSum_Item_None").to_string() } else { name(data, item) }
}

/// What the Pokemon in `slot` holds (0 for nothing).
pub fn held(state: &State, slot: usize) -> u16 {
    state.party.get(slot).map_or(0, |m| m.held_item)
}

/// The question FireRed asks when the Pokemon already holds something (gText_PkmnAlreadyHoldingItemSwitch): its pages, the last one the
/// question answered YES or NO.
pub fn switch_question(data: &Data, mon_name: &str, holding: u16) -> Vec<String> {
    pages(word(data, "gText_PkmnAlreadyHoldingItemSwitch"), mon_name, &name(data, holding))
}

/// GIVE to a Pokemon holding nothing (Task_GiveHoldItem, GiveItemToSelectedMon): one `item` leaves the BAG and is held; the lines are
/// "X was given the Y to hold." Changes nothing, and says nothing, when the BAG has none or the Pokemon holds something.
pub fn give(state: &mut State, data: &Data, slot: usize, item: u16, mon_name: &str) -> Vec<String> {
    if held(state, slot) != 0 || !state.bag.has(data, item, 1) {
        return Vec::new();
    }
    state.bag.remove(data, item, 1);
    state.party[slot].held_item = item;
    pages(word(data, "gText_PkmnWasGivenItem"), mon_name, &name(data, item))
}

/// YES to the switch question (Task_HandleSwitchItems*YesNoInput): the new `item` leaves the BAG, the old one goes back into it; the lines
/// are "The OLD was taken and replaced with the NEW." When the old one has no room in the BAG nothing changes and FireRed's full-BAG line
/// is said.
pub fn swap(state: &mut State, data: &Data, slot: usize, item: u16) -> Vec<String> {
    let old = held(state, slot);
    if old == 0 || !state.bag.has(data, item, 1) {
        return Vec::new();
    }
    let before = state.bag.clone();
    let State { bag, events, .. } = state;
    bag.remove(data, item, 1);
    if !bag.add(data, events, old, 1) {
        // No room: the BAG is as it was (AddBagItem may have started on a container), and the Pokemon keeps its item.
        state.bag = before;
        return bag_full(data, old);
    }
    state.party[slot].held_item = item;
    pages(word(data, "gText_SwitchedPkmnItem"), &name(data, item), &name(data, old))
}

/// TAKE (CursorCB_TakeItem, TryTakeMonItem): the Pokemon's item goes into the BAG ("Received the Y from X."); nothing held says "X isn't
/// holding anything."; no room says the BAG is full and changes nothing.
pub fn take(state: &mut State, data: &Data, slot: usize, mon_name: &str) -> Vec<String> {
    let old = held(state, slot);
    if old == 0 {
        return pages(word(data, "gText_PkmnNotHolding"), mon_name, "");
    }
    let before = state.bag.clone();
    let State { bag, events, .. } = state;
    if !bag.add(data, events, old, 1) {
        state.bag = before;
        return bag_full(data, old);
    }
    state.party[slot].held_item = 0;
    pages(word(data, "gText_ReceivedItemFromPkmn"), mon_name, &name(data, old))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Data, State) {
        let data = Data::source();
        let mut state = State::new(&data, 5, 1);
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        for kind in ["SPECIES_CHARMANDER", "SPECIES_PIDGEY"] {
            let mut m = crate::core::Pokemon::create(&data, &mut rng, data.ids[kind], 8, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap();
            m.hp = m.stats[0];
            state.party.push(m);
        }
        (data, state)
    }
    fn stock(state: &mut State, data: &Data, item: &str, n: u16) -> u16 {
        let id = data.ids[item];
        let State { bag, events, .. } = state;
        assert!(bag.add(data, events, id, n));
        id
    }
    fn count(state: &State, data: &Data, item: u16) -> u16 {
        data.pocket(item).and_then(|p| state.bag.pockets[p].iter().find(|s| s.item == item)).map_or(0, |s| s.quantity)
    }
    /// Everything of the item in the BAG and in the party's hands, boxes included: the number that must never change.
    fn total(state: &State, data: &Data, item: u16) -> usize {
        usize::from(count(state, data, item))
            + state.party.iter().filter(|m| m.held_item == item).count()
            + state.storage.boxes.iter().flatten().flatten().filter(|m| m.held_item == item).count()
    }

    #[test]
    fn firered_s_lines_and_rules_for_what_can_be_given() {
        let (data, _) = setup();
        let id = |n: &str| data.ids[n];
        assert!(can_hold(&data, id("ITEM_POTION")) && can_hold(&data, id("ITEM_TM01")) && can_hold(&data, id("ITEM_ORAN_BERRY")));
        assert!(!can_hold(&data, id("ITEM_HM01")) && !can_hold(&data, id("ITEM_BICYCLE")) && !can_hold(&data, id("ITEM_TM_CASE")));
        assert!(is_mail(&data, id("ITEM_ORANGE_MAIL")) && !is_mail(&data, id("ITEM_POTION")));
        assert_eq!(give_refusal(&data, id("ITEM_ORANGE_MAIL"), 2).as_deref(), Some("You can't write MAIL here."));
        assert_eq!(give_refusal(&data, id("ITEM_BICYCLE"), 2).as_deref(), Some("The BICYCLE can't be held."));
        assert_eq!(give_refusal(&data, id("ITEM_POTION"), 0).as_deref(), Some("There is no POK\u{e9}MON."));
        assert_eq!(give_refusal(&data, id("ITEM_POTION"), 2), None);
    }

    #[test]
    fn give_swap_and_take_move_exactly_one_and_say_firered_s_lines() {
        let (data, mut state) = setup();
        let potion = stock(&mut state, &data, "ITEM_POTION", 2);
        let berry = stock(&mut state, &data, "ITEM_ORAN_BERRY", 1);
        // GIVE to an empty hand.
        assert_eq!(give(&mut state, &data, 0, potion, "CHARMANDER"), vec!["CHARMANDER was given the POTION to hold."]);
        assert_eq!((held(&state, 0), count(&state, &data, potion)), (potion, 1));
        // Nothing is given twice: a holding Pokemon takes no GIVE, only the switch.
        assert!(give(&mut state, &data, 0, potion, "CHARMANDER").is_empty());
        assert_eq!(switch_question(&data, "CHARMANDER", potion), vec!["CHARMANDER is already holding one POTION.", "Would you like to switch the two items?"]);
        // YES: the new one out of the BAG, the old one back in.
        assert_eq!(swap(&mut state, &data, 0, berry), vec!["The POTION was taken and replaced with the ORAN BERRY."]);
        assert_eq!((held(&state, 0), count(&state, &data, potion), count(&state, &data, berry)), (berry, 2, 0));
        // TAKE: back into the BAG.
        assert_eq!(take(&mut state, &data, 0, "CHARMANDER"), vec!["Received the ORAN BERRY from CHARMANDER."]);
        assert_eq!((held(&state, 0), count(&state, &data, berry)), (0, 1));
        assert_eq!(take(&mut state, &data, 1, "PIDGEY"), vec!["PIDGEY isn't holding anything."]);
        for item in [potion, berry] {
            assert_eq!(total(&state, &data, item), if item == potion { 2 } else { 1 }, "never lost, never doubled");
        }
    }

    #[test]
    fn a_full_pocket_refuses_take_and_swap_and_changes_nothing() {
        let (data, mut state) = setup();
        let potion = stock(&mut state, &data, "ITEM_POTION", 1);
        let berry = stock(&mut state, &data, "ITEM_ORAN_BERRY", 1);
        give(&mut state, &data, 0, potion, "CHARMANDER");
        // The ITEMS pocket full of other things: no room for the POTION.
        let fillers: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && i != potion && data.pocket(i) == Some(0)).collect();
        let pocket = &mut state.bag.pockets[0];
        let mut fillers = fillers.into_iter();
        for slot in pocket.iter_mut() {
            if slot.item == 0 {
                (slot.item, slot.quantity) = (fillers.next().unwrap(), 1);
            }
        }
        let bag = state.bag.clone();
        assert_eq!(take(&mut state, &data, 0, "CHARMANDER"), vec!["The BAG is full. The POK\u{e9}MON's item could not be removed."]);
        assert_eq!((held(&state, 0), serde_json::to_string(&state.bag).unwrap()), (potion, serde_json::to_string(&bag).unwrap()));
        // A swap whose old item has no room: the same, and the new item stays in the BAG.
        assert_eq!(swap(&mut state, &data, 0, berry), vec!["The BAG is full. The POK\u{e9}MON's item could not be removed."]);
        assert_eq!(held(&state, 0), potion);
        assert!(state.bag.has(&data, berry, 1));
        assert_eq!(serde_json::to_string(&state.bag).unwrap(), serde_json::to_string(&bag).unwrap());
        // A TM taken with the TM CASE full of others says the TM CASE.
        assert_eq!(pocket_word(&data, data.ids["ITEM_TM01"]), "TM CASE");
        assert_eq!(pocket_word(&data, data.ids["ITEM_ORAN_BERRY"]), "BERRY POUCH");
    }

    #[test]
    fn what_a_pokemon_holds_is_saved_loaded_and_kept_in_a_box() {
        let (data, mut state) = setup();
        let potion = stock(&mut state, &data, "ITEM_POTION", 1);
        give(&mut state, &data, 1, potion, "PIDGEY");
        let saved = serde_json::to_string(&state).unwrap();
        let loaded: State = serde_json::from_str(&saved).unwrap();
        assert_eq!((held(&loaded, 1), count(&loaded, &data, potion)), (potion, 0));
        // Into a box and back out: it holds the item still.
        let mut state = loaded;
        let mon = state.party.remove(1);
        let boxed = crate::core::BoxPokemon::from(mon);
        assert_eq!(boxed.held_item, potion);
        let back = boxed.into_pokemon(&data).unwrap();
        assert_eq!(back.held_item, potion);
    }
}
