//! Held items: GIVE and TAKE (0.16.0; party_menu.c 1620-1665 GiveItemToMon, TryTakeMonItem, BufferBagFullCantTakeItemMessage; 3415-3470
//! CursorCB_Give, CB2_GiveHoldItem, Task_GiveHoldItem; 3503-3560 the switch prompt; 3589-3612 CursorCB_TakeItem; 5455-5600
//! TryGiveItemOrMailToSelectedMon and the bag's own GIVE; item_menu.c 1596-1640 Task_ItemMenuAction_Give). The rules of what moves
//! between the BAG and a Pokemon, and FireRed's own lines (strings.c 180, 270-278, 177-178); the screens that ask (bag_screen.rs,
//! team_screen.rs, item_flow.rs) only carry the choices to these.
//!
//! What FireRed does and this keeps: a Pokemon holds one item; GIVE on a holder asks to switch the two (the item given is taken from
//! the BAG first, the old one put back; a BAG with no room for the old one keeps everything as it was); TAKE puts the item back in
//! the BAG (its own pocket full: "The BAG is full. The POKéMON's item could not be removed."); a key item cannot be held (item_menu.c
//! 1624: ItemId_GetImportance != 0). Not built: MAIL, which is written on the easy-chat screen, that FireRed's GIVE opens (a MAIL
//! is refused with FireRed's "You can't write MAIL here." until it is).
use crate::core::{Data, State};

/// What the BAG's GIVE (or choosing an item for a Pokemon) does with an item before any Pokemon is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// A Pokemon may be given it.
    Hold,
    /// A key item: "The X can't be held." (gText_ItemCantBeHeld)
    CantBeHeld,
    /// A MAIL: its message is written first, which is not built (gText_CantWriteMailHere stands in).
    Mail,
}

/// gText_ItemCantBeHeld (strings.c 180) with the item's name.
pub fn cant_be_held_line(item: &str) -> String {
    format!("The {item} can't be held.")
}
/// gText_CantWriteMailHere (strings.c 177).
pub const MAIL_LINE: &str = "You can't write\nMAIL here.";
/// gText_ThereIsNoPokemon (strings.c 178).
pub const NO_POKEMON_LINE: &str = "There is no\nPOK\u{e9}MON.";
/// gText_GiveToWhichPokemon (strings.c 313), the party menu's line while an item is chosen for a Pokemon.
pub const GIVE_TO_WHICH: &str = "Give to which POK\u{e9}MON?";
/// gText_PkmnWasGivenItem (strings.c 270).
pub fn gave_line(mon: &str, item: &str) -> String {
    format!("{mon} was given the\n{item} to hold.")
}
/// gText_PkmnAlreadyHoldingItemSwitch (strings.c 271), its two pages: what it holds, then the question.
pub fn already_pages(mon: &str, held: &str) -> [String; 2] {
    [format!("{mon} is already holding\none {held}."), "Would you like to switch the\ntwo items?".to_string()]
}
/// gText_SwitchedPkmnItem (strings.c 275): STR_VAR_2 is the old item, STR_VAR_1 the new one.
pub fn switched_line(new: &str, old: &str) -> String {
    format!("The {old} was taken and\nreplaced with the {new}.")
}
/// gText_PkmnNotHolding (strings.c 272).
pub fn not_holding_line(mon: &str) -> String {
    format!("{mon} isn't holding\nanything.")
}
/// gText_ReceivedItemFromPkmn (strings.c 273).
pub fn took_line(mon: &str, item: &str) -> String {
    format!("Received the {item}\nfrom {mon}.")
}
/// gText_BagFullCouldNotRemoveItem (strings.c 278) for the pocket's own word (`pocket_word`).
pub fn bag_full_line(pocket: &str) -> String {
    format!("The {pocket} is full. The POK\u{e9}MON's\nitem could not be removed.")
}

/// An item's name as FireRed writes it.
pub fn item_name(data: &Data, id: u16) -> String {
    data.items.get(&id).and_then(|i| i.fields.get("english")).and_then(serde_json::Value::as_str).unwrap_or("?").to_string()
}

/// Whether an item is a MAIL (ItemIsMail: its type, item.c).
pub fn is_mail(data: &Data, item: u16) -> bool {
    data.items.get(&item).and_then(|i| i.fields.get("type")).and_then(serde_json::Value::as_str) == Some("ITEM_TYPE_MAIL")
}

/// What the party menu's card shows beside a Pokemon's picture (party_menu.c UpdatePartyMonHeldItemSprite: no icon for no item, the
/// mail's icon for a MAIL, the item icon for any other).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Item,
    Mail,
}

/// The icon a held `item` gets on its party card.
pub fn mark(data: &Data, item: u16) -> Mark {
    if item == 0 {
        Mark::None
    } else if is_mail(data, item) {
        Mark::Mail
    } else {
        Mark::Item
    }
}

/// What may be done with an item that is offered to a Pokemon: item_menu.c 1612-1626 (Task_ItemMenuAction_Give): a MAIL cannot be written
/// here, a key item (importance not 0) cannot be held, any other can.
pub fn offer(data: &Data, item: u16) -> Offer {
    if is_mail(data, item) {
        return Offer::Mail;
    }
    // tm_case.c Action_Give: an HM cannot be held (PrintError_ItemCantBeHeld).
    if crate::tm_case::is_hm_item(data, item) {
        return Offer::CantBeHeld;
    }
    let importance = data.items.get(&item).and_then(|i| i.fields.get("importance")).and_then(serde_json::Value::as_u64).unwrap_or(0);
    if importance != 0 || data.pocket(item) == Some(1) { Offer::CantBeHeld } else { Offer::Hold }
}

/// The word BufferBagFullCantTakeItemMessage puts in the line for the pocket an item belongs to: the BAG, or the TM CASE or the BERRY
/// POUCH for what they keep.
pub fn pocket_word(data: &Data, item: u16) -> String {
    match data.pocket(item) {
        Some(3) => item_name(data, data.ids.get("ITEM_TM_CASE").copied().unwrap_or(0)),
        Some(4) => item_name(data, data.ids.get("ITEM_BERRY_POUCH").copied().unwrap_or(0)),
        _ => "BAG".to_string(),
    }
}

/// The item the Pokemon in `slot` holds, if any.
pub fn held(state: &State, slot: usize) -> Option<u16> {
    state.party.get(slot).map(|m| m.held_item).filter(|i| *i != 0)
}

/// What TAKE did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    NotHolding,
    /// The BAG has no room for it: it stays held.
    BagFull(u16),
    Took(u16),
}

/// TryTakeMonItem (party_menu.c 1630): the held item goes back into the BAG.
pub fn take(data: &Data, state: &mut State, slot: usize) -> Take {
    let Some(item) = held(state, slot) else { return Take::NotHolding };
    let State { bag, events, party, .. } = state;
    if !bag.add(data, events, item, 1) {
        return Take::BagFull(item);
    }
    party[slot].held_item = 0;
    Take::Took(item)
}

/// Task_GiveHoldItem (party_menu.c 3459): the item goes from the BAG to a Pokemon that holds nothing. False (nothing changed) when the
/// BAG has none or the Pokemon holds something already.
pub fn give(data: &Data, state: &mut State, slot: usize, item: u16) -> bool {
    // BR-9: an egg holds nothing.
    if state.party.get(slot).is_none_or(|m| m.is_egg) || held(state, slot).is_some() || !state.bag.has(data, item, 1) {
        return false;
    }
    state.bag.remove(data, item, 1);
    state.party[slot].held_item = item;
    true
}

/// What switching two items did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// The old item is in the BAG, the new one held.
    Switched(u16),
    /// The BAG has no room for the old item: nothing changed.
    BagFull(u16),
}

/// Task_HandleSwitchItemsYesNoInput, case YES (party_menu.c 3503-3515): the item given leaves the BAG, the old one goes in; with no
/// room for it the given one goes back and the old one is kept. None when there is nothing to switch.
pub fn switch(data: &Data, state: &mut State, slot: usize, item: u16) -> Option<Switch> {
    let old = held(state, slot)?;
    if !state.bag.has(data, item, 1) {
        return None;
    }
    let State { bag, events, party, .. } = state;
    bag.remove(data, item, 1);
    if !bag.add(data, events, old, 1) {
        bag.add(data, events, item, 1);
        return Some(Switch::BagFull(old));
    }
    party[slot].held_item = item;
    Some(Switch::Switched(old))
}

/// 0.18.1 (the boxes' ITEM, FireRed's PC item menu): a Pokemon that holds an item, in the party or in a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Party(usize),
    Box(usize, usize),
}

/// The item the Pokemon at `at` holds (0 for none), and whether it is an egg; None for an empty place.
fn holding(state: &State, at: Holder) -> Option<(u16, bool)> {
    match at {
        Holder::Party(i) => state.party.get(i).map(|m| (m.held_item, m.is_egg)),
        Holder::Box(b, k) => state.storage.boxes.get(b)?.get(k)?.as_ref().map(|m| (m.held_item, m.is_egg)),
    }
}

/// Whether there is a Pokemon at `at` that can hold an item (not an empty place, not an egg).
pub fn holding_mon(state: &State, at: Holder) -> bool {
    holding(state, at).is_some_and(|h| !h.1)
}

/// The item held at `at`, if any.
pub fn held_at(state: &State, at: Holder) -> Option<u16> {
    holding(state, at).map(|h| h.0).filter(|i| *i != 0)
}

fn set_held(state: &mut State, at: Holder, item: u16) {
    match at {
        Holder::Party(i) => state.party[i].held_item = item,
        Holder::Box(b, k) => {
            if let Some(m) = state.storage.boxes[b][k].as_mut() {
                m.held_item = item;
            }
        }
    }
}

/// TAKE on a Pokemon of the party or a box: the held item goes back into the BAG (as `take`, party_menu.c TryTakeMonItem).
pub fn take_at(data: &Data, state: &mut State, at: Holder) -> Take {
    let Some(item) = held_at(state, at) else { return Take::NotHolding };
    let State { bag, events, .. } = state;
    if !bag.add(data, events, item, 1) {
        return Take::BagFull(item);
    }
    set_held(state, at, 0);
    Take::Took(item)
}

/// What GIVE did on a Pokemon of the party or a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gave {
    /// An empty place, an egg, or an item the BAG does not have: nothing changed.
    Nothing,
    /// It held nothing: it holds the item now.
    Held,
    /// It held an item: the old one is in the BAG, the new one held (the PC's item mode switches the two without asking).
    Switched(u16),
    /// The BAG has no room for the old item: nothing changed.
    BagFull(u16),
}

/// GIVE on a Pokemon of the party or a box: the item leaves the BAG for the Pokemon; one that holds something swaps with it.
pub fn give_at(data: &Data, state: &mut State, at: Holder, item: u16) -> Gave {
    match holding(state, at) {
        None | Some((_, true)) => return Gave::Nothing,
        _ => {}
    }
    if !state.bag.has(data, item, 1) {
        return Gave::Nothing;
    }
    let Some(old) = held_at(state, at) else {
        state.bag.remove(data, item, 1);
        set_held(state, at, item);
        return Gave::Held;
    };
    let State { bag, events, .. } = state;
    bag.remove(data, item, 1);
    if !bag.add(data, events, old, 1) {
        bag.add(data, events, item, 1);
        return Gave::BagFull(old);
    }
    set_held(state, at, item);
    Gave::Switched(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An HM cannot be given (tm_case.c Action_Give); a TM can.
    #[test]
    fn an_hm_cannot_be_given_but_a_tm_can() {
        let (data, _) = game();
        assert_eq!(offer(&data, data.ids["ITEM_HM01"]), Offer::CantBeHeld);
        assert_eq!(offer(&data, data.ids["ITEM_HM08"]), Offer::CantBeHeld);
        assert_eq!(offer(&data, data.ids["ITEM_TM39"]), Offer::Hold);
    }

    fn game() -> (Data, State) {
        let data = Data::source();
        let mut state = State::new(&data, 5, 1);
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        let mon = crate::core::Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMANDER"], 8, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap();
        state.party = vec![mon];
        (data, state)
    }
    fn stock(data: &Data, state: &mut State, name: &str, n: u16) -> u16 {
        let id = data.ids[name];
        let State { bag, events, .. } = state;
        assert!(bag.add(data, events, id, n));
        id
    }

    /// UpdatePartyMonHeldItemSprite: a card has no icon without an item, the MAIL icon for a MAIL, the item icon for anything else; a Pokemon
    /// the game puts an item on (GIVE) shows its icon, and TAKE clears it.
    #[test]
    fn a_party_card_shows_the_held_items_icon() {
        let (data, mut state) = game();
        assert_eq!(mark(&data, 0), Mark::None);
        assert_eq!(mark(&data, data.ids["ITEM_RETRO_MAIL"]), Mark::Mail);
        assert_eq!(mark(&data, data.ids["ITEM_KINGS_ROCK"]), Mark::Item);
        let rock = stock(&data, &mut state, "ITEM_KINGS_ROCK", 1);
        assert_eq!(mark(&data, state.party[0].held_item), Mark::None);
        assert!(give(&data, &mut state, 0, rock));
        assert_eq!(mark(&data, state.party[0].held_item), Mark::Item);
        take(&data, &mut state, 0);
        assert_eq!(mark(&data, state.party[0].held_item), Mark::None);
    }

    /// FireRed's rules: a key item and a MAIL are not given; GIVE moves one from the BAG, TAKE puts it back; a holder is switched,
    /// and with no room for the old item nothing changes.
    #[test]
    fn give_take_and_switch_move_one_item_between_the_bag_and_a_pokemon() {
        let (data, mut state) = game();
        assert_eq!(offer(&data, data.ids["ITEM_SS_TICKET"]), Offer::CantBeHeld);
        assert_eq!(offer(&data, data.ids["ITEM_LINKING_CORD"]), Offer::CantBeHeld);
        assert_eq!(offer(&data, data.ids["ITEM_RETRO_MAIL"]), Offer::Mail);
        assert_eq!(offer(&data, data.ids["ITEM_KINGS_ROCK"]), Offer::Hold);
        assert_eq!(offer(&data, data.ids["ITEM_TM39"]), Offer::Hold, "a TM can be held");
        let rock = stock(&data, &mut state, "ITEM_KINGS_ROCK", 2);
        let coat = stock(&data, &mut state, "ITEM_METAL_COAT", 1);
        assert_eq!(take(&data, &mut state, 0), Take::NotHolding);
        assert!(give(&data, &mut state, 0, rock));
        assert_eq!((state.party[0].held_item, state.bag.has(&data, rock, 1), state.bag.has(&data, rock, 2)), (rock, true, false));
        assert!(!give(&data, &mut state, 0, coat), "it holds one already");
        assert_eq!(switch(&data, &mut state, 0, coat), Some(Switch::Switched(rock)));
        assert_eq!((state.party[0].held_item, state.bag.has(&data, rock, 2), state.bag.has(&data, coat, 1)), (coat, true, false));
        assert_eq!(take(&data, &mut state, 0), Take::Took(coat));
        assert_eq!((state.party[0].held_item, state.bag.has(&data, coat, 1)), (0, true));
        // A BAG with no room for the old item: the switch changes nothing (a pocket of 42 slots is full of other items).
        assert!(give(&data, &mut state, 0, coat));
        let fillers: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && data.pocket(i) == Some(0) && i != coat && i != rock).collect();
        for f in fillers {
            let State { bag, events, .. } = &mut state;
            if !bag.add(&data, events, f, 1) {
                break;
            }
        }
        assert_eq!(switch(&data, &mut state, 0, rock), Some(Switch::BagFull(coat)));
        assert_eq!((state.party[0].held_item, state.bag.has(&data, rock, 2)), (coat, true));
        assert_eq!(take(&data, &mut state, 0), Take::BagFull(coat));
        assert_eq!(state.party[0].held_item, coat);
    }

    /// The boxes' ITEM: GIVE and TAKE reach a boxed Pokemon the way they reach a party one, an egg and an empty place take nothing, and
    /// a holder swaps its item with the BAG (or changes nothing when the BAG has no room for the old one).
    #[test]
    fn give_and_take_reach_a_boxed_pokemon() {
        let (data, mut state) = game();
        state.storage.boxes[0][0] = Some(state.party[0].clone().into());
        let at = Holder::Box(0, 0);
        let rock = stock(&data, &mut state, "ITEM_KINGS_ROCK", 1);
        let coat = stock(&data, &mut state, "ITEM_METAL_COAT", 1);
        assert_eq!(take_at(&data, &mut state, at), Take::NotHolding);
        assert_eq!(give_at(&data, &mut state, Holder::Box(0, 5), rock), Gave::Nothing, "an empty place");
        assert_eq!(give_at(&data, &mut state, at, rock), Gave::Held);
        assert_eq!((held_at(&state, at), state.bag.has(&data, rock, 1)), (Some(rock), false));
        assert_eq!(give_at(&data, &mut state, at, coat), Gave::Switched(rock));
        assert_eq!((held_at(&state, at), state.bag.has(&data, rock, 1), state.bag.has(&data, coat, 1)), (Some(coat), true, false));
        assert_eq!(take_at(&data, &mut state, at), Take::Took(coat));
        assert_eq!((held_at(&state, at), state.bag.has(&data, coat, 1)), (None, true));
        state.storage.boxes[0][0].as_mut().unwrap().is_egg = true;
        assert_eq!(give_at(&data, &mut state, at, rock), Gave::Nothing, "an egg holds nothing");
    }

    /// FireRed's words (strings.c).
    #[test]
    fn the_lines_are_firered_s() {
        assert_eq!(gave_line("CHARMANDER", "KING'S ROCK"), "CHARMANDER was given the\nKING'S ROCK to hold.");
        assert_eq!(already_pages("CHARMANDER", "KING'S ROCK")[0], "CHARMANDER is already holding\none KING'S ROCK.");
        assert_eq!(switched_line("METAL COAT", "KING'S ROCK"), "The KING'S ROCK was taken and\nreplaced with the METAL COAT.");
        assert_eq!(took_line("CHARMANDER", "METAL COAT"), "Received the METAL COAT\nfrom CHARMANDER.");
        assert_eq!(not_holding_line("CHARMANDER"), "CHARMANDER isn't holding\nanything.");
        assert_eq!(bag_full_line("BAG"), "The BAG is full. The POK\u{e9}MON's\nitem could not be removed.");
        let (data, _) = game();
        assert_eq!(pocket_word(&data, data.ids["ITEM_TM39"]), "TM CASE");
        assert_eq!(pocket_word(&data, data.ids["ITEM_ORAN_BERRY"]), "BERRY POUCH");
        assert_eq!(pocket_word(&data, data.ids["ITEM_POTION"]), "BAG");
    }
}
