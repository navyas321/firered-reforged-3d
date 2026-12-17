//! MAIL (BUG-48118820): the mail a Pokemon holds and the MAILBOX of the player's PC, as FireRed keeps them (src/mail_data.c, global.h
//! struct Mail, party_menu.c, player_pc.c, mail.c).
//!
//! The save keeps FireRed's table of sixteen mails (`State::mails`, gSaveBlock1Ptr->mail): slots 0 to 5 are the mails the party holds (a
//! Pokemon's `mail` is the slot of its own, 0xFF for none = `None`), slots 6 to 15 are the PC's MAILBOX (PC_MAIL_NUM). A slot whose
//! `item_id` is 0 is free. `State::mails` is empty until the first mail is written (skipped in the save then, so a save with no mail is the
//! save it always was, and a save from before MAIL reads as one with no mail); the first write makes all sixteen.
//!
//! The moves between them are mail_data.c's, by name: `give_mail_to_mon` (GiveMailToMon), `give_mail_to_mon2` (GiveMailToMon2),
//! `take_mail_from_mon` (TakeMailFromMon: the message is lost, the item goes back to the caller), `take_mail_from_mon2` (TakeMailFromMon2:
//! the mail goes to the MAILBOX), `pc_mail_compaction` (PCMailCompaction) and `count_pc_mail` (CountPCMail). The card's text is mail.c's
//! (`card_lines`, `from_line`).
use crate::core::{Data, State};
use crate::easy_chat::{EasyChat, EMPTY};
use serde::{Deserialize, Serialize};

/// MAIL_WORDS_COUNT, PARTY_SIZE and MAIL_COUNT (global.h, constants/global.h).
pub const WORDS: usize = 9;
pub const PARTY_SIZE: usize = 6;
pub const COUNT: usize = 16;
/// A Pokemon with no mail (the 0xFF MON_DATA_MAIL holds).
pub const NO_MAIL: u8 = 0xFF;
/// mail_data.c UNOWN_OFFSET: an Unown's mail species is 30000 plus its letter.
pub const UNOWN_OFFSET: u16 = 30000;

/// struct Mail (global.h 524): nine Easy Chat words, the writer's name and trainer id, the Pokemon's species and the item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mail {
    pub words: [u16; WORDS],
    pub player_name: String,
    pub trainer_id: u32,
    pub species: u16,
    pub item_id: u16,
}

impl Default for Mail {
    /// ClearMailStruct (mail_data.c 18): no words, no name, species BULBASAUR (1), no item.
    fn default() -> Self {
        Self { words: [EMPTY; WORDS], player_name: String::new(), trainer_id: 0, species: 1, item_id: 0 }
    }
}

/// The table, made in full (sixteen slots) before a write.
fn table(state: &mut State) -> &mut Vec<Mail> {
    if state.mails.len() < COUNT {
        state.mails.resize(COUNT, Mail::default());
    }
    &mut state.mails
}

/// The mail in a slot (the cleared one for a slot the save has none of).
pub fn at(state: &State, slot: usize) -> Mail {
    state.mails.get(slot).cloned().unwrap_or_default()
}

/// SpeciesToMailSpecies: an Unown's letter shows as 30000 plus the letter.
pub fn mail_species(data: &Data, species: u16, personality: u32) -> u16 {
    if crate::fr_forms::unown::is_unown(data, species) {
        UNOWN_OFFSET + u16::from(crate::fr_forms::unown::letter(personality))
    } else {
        species
    }
}

/// MonHasMail: the Pokemon holds a mail and has a slot for it.
pub fn mon_has_mail(data: &Data, state: &State, slot: usize) -> bool {
    state.party.get(slot).is_some_and(|m| crate::held_items::is_mail(data, m.held_item) && m.mail.is_some())
}

/// GiveMailToMon: the first free slot of the party's six takes a blank mail with the player's name, trainer id and the Pokemon's species;
/// the Pokemon holds `item` and the slot. The slot, or None when the six are all in use.
pub fn give_mail_to_mon(data: &Data, state: &mut State, slot: usize, item: u16) -> Option<u8> {
    let (species, personality) = state.party.get(slot).map(|m| (m.species, m.personality))?;
    let name = state.player_name().to_string();
    let trainer_id = state.trainer_id;
    let species = mail_species(data, species, personality);
    let id = (0..PARTY_SIZE).find(|i| at(state, *i).item_id == 0)?;
    table(state)[id] = Mail { words: [EMPTY; WORDS], player_name: name, trainer_id, species, item_id: item };
    let mon = &mut state.party[slot];
    mon.mail = Some(id as u8);
    mon.held_item = item;
    Some(id as u8)
}

/// GiveMailToMon2: a whole mail (from the MAILBOX) goes to the Pokemon: a slot of the party's six is taken for it, with the mail's own
/// words, name and species.
pub fn give_mail_to_mon2(data: &Data, state: &mut State, slot: usize, mail: &Mail) -> Option<u8> {
    let id = give_mail_to_mon(data, state, slot, mail.item_id)?;
    table(state)[id as usize] = mail.clone();
    Some(id)
}

/// TakeMailFromMon: the Pokemon's mail is gone (its slot is free again), and it holds nothing. The caller has the item to give back.
pub fn take_mail_from_mon(data: &Data, state: &mut State, slot: usize) {
    if !mon_has_mail(data, state, slot) {
        return;
    }
    let id = state.party[slot].mail.unwrap_or(NO_MAIL) as usize;
    if let Some(m) = state.mails.get_mut(id) {
        m.item_id = 0;
    }
    state.party[slot].mail = None;
    state.party[slot].held_item = 0;
}

/// TakeMailFromMon2: the Pokemon's mail moves to the first free slot of the MAILBOX (6 to 15), the Pokemon holds nothing. The slot, or
/// None when the MAILBOX is full (nothing changes).
pub fn take_mail_from_mon2(state: &mut State, slot: usize) -> Option<u8> {
    let from = state.party.get(slot)?.mail? as usize;
    let to = (PARTY_SIZE..COUNT).find(|i| at(state, *i).item_id == 0)?;
    let mail = at(state, from);
    let t = table(state);
    t[to] = mail;
    t[from].item_id = 0;
    state.party[slot].mail = None;
    state.party[slot].held_item = 0;
    Some(to as u8)
}

/// CountPCMail: the mails in the MAILBOX.
pub fn count_pc_mail(state: &State) -> usize {
    (PARTY_SIZE..COUNT).filter(|i| at(state, *i).item_id != 0).count()
}

/// PCMailCompaction: the mails of the MAILBOX are moved up to fill the free slots, in FireRed's order (a free slot is swapped with each later
/// slot in turn).
pub fn pc_mail_compaction(state: &mut State) {
    if state.mails.len() < COUNT {
        return;
    }
    for i in PARTY_SIZE..COUNT - 1 {
        for j in i + 1..COUNT {
            if state.mails[i].item_id == 0 {
                state.mails.swap(i, j);
            }
        }
    }
}

/// ClearMailStruct on a slot.
pub fn clear(state: &mut State, slot: usize) {
    if slot < COUNT && state.mails.len() > slot {
        state.mails[slot] = Mail::default();
    }
}

/// A Pokemon of the party that holds a MAIL item with no slot for it (it came out of a box, which keeps none, or from a save of before MAIL)
/// is given one, as GiveMailToMon makes it: a blank mail with the player's name and the Pokemon's species, the item it holds. With the
/// party's six slots all in use it stays as it is.
pub fn settle(data: &Data, state: &mut State) {
    for slot in 0..state.party.len() {
        let mon = &state.party[slot];
        if mon.mail.is_none() && crate::held_items::is_mail(data, mon.held_item) {
            let item = mon.held_item;
            let _ = give_mail_to_mon(data, state, slot, item);
        }
    }
}

/// sInGameTradeMailMessages (trade_scene.c, src/data/ingame_trades.h): the one message FireRed's trades carry, "THAT'S A HEALTHY JYNX! BE KIND
/// TO IT", its pokemon word the row's own kind (EC_POKEMON: group 0x15, the species).
const TRADE_MESSAGES: [[&str; WORDS]; 1] = [["EC_WORD_THAT_S", "EC_WORD_A", "EC_WORD_HEALTHY", "", "EC_WORD_EXCL", "EC_WORD_BE", "EC_WORD_KIND", "EC_WORD_TO", "EC_WORD_IT"]];
/// EC_GROUP_POKEMON (constants/easy_chat.h).
const EC_GROUP_POKEMON: u16 = 0x15;

/// GetInGameTradeMail (trade_scene.c 2500): the mail an in-game trade's Pokemon holds, the row's message, its trainer's name and id, its kind
/// and the item; None for a row that holds no MAIL (mailNum 0xFF).
pub fn in_game_trade_mail(data: &Data, row: &crate::core::InGameTrade) -> Option<Mail> {
    let message = TRADE_MESSAGES.get(usize::from(row.mail_num))?;
    if !crate::held_items::is_mail(data, row.held_item) {
        return None;
    }
    let table = EasyChat::source();
    let mut words = [EMPTY; WORDS];
    for (word, name) in words.iter_mut().zip(message) {
        *word = if name.is_empty() { (EC_GROUP_POKEMON << 9) | row.species } else { table.value(name) };
    }
    Some(Mail { words, player_name: row.ot_name.clone(), trainer_id: row.ot_id, species: row.species, item_id: row.held_item })
}

/// TradeMons (trade_scene.c 1054) for the party: the mail of the Pokemon sent no longer exists, the Pokemon that came takes its place, and the
/// mail it brings (GiveMailToMon2) takes a slot of its own.
pub fn trade_into_party(data: &Data, state: &mut State, slot: usize, mut got: crate::core::Pokemon, mail: Option<&Mail>) {
    let Some(sent) = state.party.get(slot) else { return };
    if let Some(id) = sent.mail {
        clear(state, usize::from(id));
    }
    got.mail = None;
    state.party[slot] = got;
    match mail {
        Some(mail) => {
            let _ = give_mail_to_mon2(data, state, slot, mail);
        }
        None => settle(data, state),
    }
}

/// An in-game trade of a boxed Pokemon: a box keeps no mail, so the mail the Pokemon brings goes to the MAILBOX (the Pokemon comes holding
/// nothing); with the MAILBOX full it holds the MAIL item, and gets its slot when it leaves the box (`settle`).
pub fn trade_into_box(state: &mut State, place: (usize, usize), got: crate::core::Pokemon, mail: Option<&Mail>) {
    let mut got = crate::core::BoxPokemon::from(got);
    if let Some(mail) = mail {
        if let Some(to) = (PARTY_SIZE..COUNT).find(|i| at(state, *i).item_id == 0) {
            table(state)[to] = mail.clone();
            got.held_item = 0;
        }
    }
    if let Some(spot) = state.storage.boxes.get_mut(place.0).and_then(|b| b.get_mut(place.1)) {
        *spot = Some(got);
    }
}

/// What GIVE of a MAIL from the BAG did before the Easy Chat screen opens (party_menu.c GiveItemOrMailToSelectedMon, CB2_GiveHoldItem,
/// Task_HandleSwitchItemsFromBagYesNoInput).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// The mail is in the Pokemon's hand and the BAG has lost it; the screen opens on the mail's slot. `old` is the item it held before
    /// (now in the BAG), for the cancel.
    Writing { slot: u8, old: Option<u16> },
    /// The Pokemon already holds a MAIL ("MAIL must be removed before holding an item."): nothing changed.
    HoldsMail,
    /// The BAG has no room for the item the Pokemon held (BufferBagFullCantTakeItemMessage): nothing changed.
    BagFull(u16),
    /// The BAG has no such mail, the Pokemon is an EGG or the party's six slots are all in use: nothing changed.
    Refused,
}

/// The BAG's MAIL goes into the Pokemon's hand, the item it held (a switch the player said YES to) into the BAG, and a blank mail takes a
/// slot; the Easy Chat screen then writes it. A Pokemon holding a MAIL is refused first (TryGiveItemOrMailToSelectedMon).
pub fn begin_give(data: &Data, state: &mut State, slot: usize, item: u16) -> Begin {
    let Some(mon) = state.party.get(slot) else { return Begin::Refused };
    if mon.is_egg || !crate::held_items::is_mail(data, item) || !state.bag.has(data, item, 1) {
        return Begin::Refused;
    }
    if crate::held_items::is_mail(data, mon.held_item) {
        return Begin::HoldsMail;
    }
    let old = (mon.held_item != 0).then_some(mon.held_item);
    let State { bag, events, .. } = &mut *state;
    bag.remove(data, item, 1);
    if let Some(old) = old {
        if !bag.add(data, events, old, 1) {
            bag.add(data, events, item, 1);
            return Begin::BagFull(old);
        }
    }
    // the item the Pokemon held is in the BAG now (GiveItemToMon replaces it)
    state.party[slot].held_item = 0;
    match give_mail_to_mon(data, state, slot, item) {
        Some(id) => Begin::Writing { slot: id, old },
        None => {
            // no slot: everything as it was
            let State { bag, events, party, .. } = &mut *state;
            bag.add(data, events, item, 1);
            if let Some(old) = old {
                bag.remove(data, old, 1);
                party[slot].held_item = old;
            }
            Begin::Refused
        }
    }
}

/// CB2_ReturnToPartyMenuFromWritingMail / CB2_ReturnToPartyOrBagMenuFromWritingMail, the screen left with CANCEL (VAR_RESULT FALSE): the
/// mail is gone, the Pokemon holds what it held and the MAIL goes back into the BAG.
pub fn cancel_give(data: &Data, state: &mut State, slot: usize, item: u16, old: Option<u16>) {
    take_mail_from_mon(data, state, slot);
    let State { bag, events, party, .. } = &mut *state;
    if let Some(old) = old {
        party[slot].held_item = old;
        bag.remove(data, old, 1);
    }
    bag.add(data, events, item, 1);
}

/// The line the party menu says after the mail was written (Task_DisplayGaveMailFromBagMessage / FromPartyMessage): "X was given the
/// MAIL to hold." or, over another item, "The OLD was taken and replaced with the MAIL."
pub fn gave_line(data: &Data, mon: &str, item: u16, old: Option<u16>) -> String {
    match old {
        None => crate::held_items::gave_line(mon, &crate::held_items::item_name(data, item)),
        Some(old) => crate::held_items::switched_line(&crate::held_items::item_name(data, item), &crate::held_items::item_name(data, old)),
    }
}

/// The rows of words a mail's card prints (mail.c sLayout_5x2: four lines of two words and one of one), as BufferMailMessage joins them
/// (ConvertEasyChatWordsToString: a space between the words of a line). A line that is empty or starts with a space is not printed
/// (AddMailMessagePrinters), so the lines after it move up.
pub fn card_lines(table: &EasyChat, words: &[u16; WORDS]) -> Vec<String> {
    let layout = [2usize, 2, 2, 2, 1];
    let mut at = 0;
    let mut out = Vec::new();
    for n in layout {
        let line = table.phrase(&words[at..at + n], n, 1);
        at += n;
        if !line.is_empty() && !line.starts_with(' ') {
            out.push(line);
        }
    }
    out
}

/// The "From" line (mail.c BufferMailMessage, gText_From: "From "): the writer's name.
pub fn from_line(mail: &Mail) -> String {
    format!("From {}", mail.player_name)
}

/// gText_WhatWouldYouLikeToDoWithPlayersMail (strings.c 389).
pub fn what_to_do_line(name: &str) -> String {
    format!("What would you like to do with\n{name}'s MAIL?")
}
pub const SEND_TO_PC_LINE: &str = "Send the removed MAIL to\nyour PC?";
pub const SENT_TO_PC_LINE: &str = "The MAIL was sent to your PC.";
pub const MAILBOX_FULL_LINE: &str = "Your PC's MAILBOX is full.";
pub const MESSAGE_LOST_LINE: &str = "If the MAIL is removed, the\nmessage will be lost. Okay?";
pub const REMOVE_MAIL_FIRST_LINE: &str = "MAIL must be removed before\nholding an item.";
pub const TAKEN_LINE: &str = "MAIL was taken from the\nPOK\u{e9}MON.";
pub const HOLDING_ITEM_LINE: &str = "This POK\u{e9}MON is holding an\nitem. It cannot hold MAIL.";
pub const TRANSFERRED_LINE: &str = "MAIL was transferred from\nthe MAILBOX.";
pub const DO_WHAT_WITH_MAIL_LINE: &str = "Do what with the MAIL?";
pub const NO_MAIL_LINE: &str = "There's no MAIL here.";
pub const RETURNED_TO_BAG_LINE: &str = "The MAIL was returned to the BAG\nwith its message erased.";
pub const MESSAGE_WILL_BE_LOST_LINE: &str = "The message will be lost.\nIs that okay?";
pub const BAG_FULL_LINE: &str = "The BAG is full.";
/// gText_StopGivingPkmnMail (strings.c 720): the Easy Chat screen's question when the mail is left unwritten.
pub const STOP_GIVING_LINE: &str = "Stop giving the POK\u{e9}MON MAIL?";
/// gText_PleaseRemoveTheMail and gText_MailCantBeStored (strings.c 626, 633): the boxes' lines.
pub const PLEASE_REMOVE_LINE: &str = "Please remove the MAIL.";
pub const CANT_BE_STORED_LINE: &str = "MAIL can't be stored!";

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Data, State) {
        let data = Data::source();
        let mut state = State::new(&data, 5, 1);
        state.player_name = Some("RED".into());
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        let mut party = Vec::new();
        for name in ["SPECIES_CHARMANDER", "SPECIES_PIDGEY", "SPECIES_RATTATA"] {
            party.push(crate::core::Pokemon::create(&data, &mut rng, data.ids[name], 8, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap());
        }
        state.party = party;
        (data, state)
    }

    fn retro(data: &Data) -> u16 {
        data.ids["ITEM_RETRO_MAIL"]
    }

    /// GiveMailToMon (mail_data.c 48): the first free slot of six takes a blank mail with the player's name, trainer id and the species;
    /// the Pokemon holds the item and the slot; the seventh has no slot.
    #[test]
    fn giving_mail_takes_the_first_free_party_slot() {
        let (data, mut state) = world();
        let item = retro(&data);
        assert_eq!(give_mail_to_mon(&data, &mut state, 1, item), Some(0));
        assert_eq!(give_mail_to_mon(&data, &mut state, 0, item), Some(1));
        let m = at(&state, 0);
        assert_eq!((m.item_id, m.player_name.as_str(), m.trainer_id, m.species, m.words), (item, "RED", state.trainer_id, state.party[1].species, [EMPTY; WORDS]));
        assert_eq!((state.party[1].mail, state.party[1].held_item), (Some(0), item));
        assert_eq!((state.party[0].mail, mon_has_mail(&data, &state, 0), mon_has_mail(&data, &state, 2)), (Some(1), true, false));
        // six slots, all in use: the seventh mail has none
        for i in 2..PARTY_SIZE {
            table(&mut state)[i].item_id = item;
        }
        assert_eq!(give_mail_to_mon(&data, &mut state, 2, item), None);
        assert_eq!(state.party[2].mail, None);
    }

    /// TakeMailFromMon (mail_data.c 126): the slot is free again and the Pokemon holds nothing. TakeMailFromMon2 (151): the mail moves to the
    /// MAILBOX's first free slot (6 to 15) with its words, and a full MAILBOX leaves everything as it was.
    #[test]
    fn taking_mail_frees_the_slot_or_sends_it_to_the_mailbox() {
        let (data, mut state) = world();
        let item = retro(&data);
        give_mail_to_mon(&data, &mut state, 0, item).unwrap();
        table(&mut state)[0].words[0] = 7;
        take_mail_from_mon(&data, &mut state, 0);
        assert_eq!((state.party[0].mail, state.party[0].held_item, at(&state, 0).item_id), (None, 0, 0));
        give_mail_to_mon(&data, &mut state, 0, item).unwrap();
        table(&mut state)[0].words[0] = 7;
        assert_eq!(take_mail_from_mon2(&mut state, 0), Some(6));
        assert_eq!((state.party[0].mail, state.party[0].held_item, at(&state, 0).item_id), (None, 0, 0));
        assert_eq!((at(&state, 6).item_id, at(&state, 6).words[0], count_pc_mail(&state)), (item, 7, 1));
        // a full MAILBOX
        for i in 7..COUNT {
            table(&mut state)[i].item_id = item;
        }
        give_mail_to_mon(&data, &mut state, 1, item).unwrap();
        assert_eq!(take_mail_from_mon2(&mut state, 1), None);
        assert_eq!((state.party[1].held_item, state.party[1].mail.is_some(), count_pc_mail(&state)), (item, true, 10));
    }

    /// PCMailCompaction (player_pc.c 435) fills the free slots of the MAILBOX; GiveMailToMon2 (mail_data.c 114) hands a MAILBOX mail, words
    /// and writer's name and all, to a Pokemon; a mail already in the six is not in the MAILBOX's count.
    #[test]
    fn the_mailbox_is_compacted_and_a_mailbox_mail_can_be_given() {
        let (data, mut state) = world();
        let item = retro(&data);
        for (i, w) in [(8usize, 1u16), (11, 2), (15, 3)] {
            let t = table(&mut state);
            t[i] = Mail { words: [w; WORDS], player_name: "BLUE".into(), trainer_id: 9, species: 25, item_id: item };
        }
        assert_eq!(count_pc_mail(&state), 3);
        pc_mail_compaction(&mut state);
        assert_eq!([6, 7, 8].map(|i| at(&state, i).words[0]), [1, 2, 3]);
        assert!((9..COUNT).all(|i| at(&state, i).item_id == 0));
        let mail = at(&state, 7);
        assert_eq!(give_mail_to_mon2(&data, &mut state, 2, &mail), Some(0));
        clear(&mut state, 7);
        assert_eq!((at(&state, 0).words[0], at(&state, 0).player_name.as_str(), state.party[2].mail, state.party[2].held_item), (2, "BLUE", Some(0), item));
        assert_eq!(count_pc_mail(&state), 2);
    }

    /// mail.c's card: the nine words in rows of two, two, two, two and one; a row with no words is not printed and the rows after it move up.
    #[test]
    fn the_card_prints_the_words_in_rows_of_two() {
        let table = EasyChat::source();
        let w = |n: &str| table.value(n);
        let mut words = [EMPTY; WORDS];
        words[0] = w("EC_WORD_I_AM");
        words[1] = w("EC_WORD_A");
        words[4] = w("EC_WORD_FRIEND");
        words[8] = w("EC_WORD_POKEMON");
        let lines = card_lines(&table, &words);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], format!("{} {}", table.text_of(words[0]), table.text_of(words[1])));
        // a word is followed by a space unless it is the last of its row or the place is empty (ConvertEasyChatWordsToString)
        assert_eq!(lines[1], format!("{} ", table.text_of(words[4])));
        assert_eq!(lines[2], table.text_of(words[8]));
        let mail = Mail { player_name: "RED".into(), ..Mail::default() };
        assert_eq!(from_line(&mail), "From RED");
    }

    /// BAG GIVE of a MAIL (party_menu.c 5470-5580): the MAIL leaves the BAG and a blank one takes a slot; CANCEL on the Easy Chat screen puts
    /// everything back, the held item over which it was given included; a Pokemon holding a MAIL, a full BAG or an EGG refuses first.
    #[test]
    fn giving_mail_from_the_bag_and_cancelling_it_puts_everything_back() {
        let (data, mut state) = world();
        let (item, rock) = (retro(&data), data.ids["ITEM_KINGS_ROCK"]);
        for id in [item, rock] {
            let State { bag, events, .. } = &mut state;
            assert!(bag.add(&data, events, id, 1));
        }
        // an empty-handed Pokemon: written, then cancelled
        let Begin::Writing { slot, old } = begin_give(&data, &mut state, 0, item) else { panic!("refused") };
        assert_eq!((slot, old, state.bag.has(&data, item, 1), state.party[0].held_item), (0, None, false, item));
        cancel_give(&data, &mut state, 0, item, old);
        assert_eq!((state.party[0].mail, state.party[0].held_item, at(&state, 0).item_id, state.bag.has(&data, item, 1)), (None, 0, 0, true));
        // over a held item: the item goes into the BAG, the mail into the hand; a cancel gives them back
        state.party[0].held_item = rock;
        state.bag.remove(&data, rock, 1);
        let Begin::Writing { old, .. } = begin_give(&data, &mut state, 0, item) else { panic!("refused") };
        assert_eq!((old, state.bag.has(&data, rock, 1), state.bag.has(&data, item, 1)), (Some(rock), true, false));
        assert_eq!(gave_line(&data, "CHARMANDER", item, old), "The KING'S ROCK was taken and\nreplaced with the RETRO MAIL.");
        cancel_give(&data, &mut state, 0, item, old);
        assert_eq!((state.party[0].held_item, state.party[0].mail, state.bag.has(&data, rock, 1), state.bag.has(&data, item, 1)), (rock, None, false, true));
        // a Pokemon holding a mail, and an EGG
        let Begin::Writing { .. } = begin_give(&data, &mut state, 1, item) else { panic!("refused") };
        state.bag.remove(&data, rock, 1);
        {
            let State { bag, events, .. } = &mut state;
            bag.add(&data, events, item, 1);
        }
        assert_eq!(begin_give(&data, &mut state, 1, item), Begin::HoldsMail);
        state.party[2].is_egg = true;
        assert_eq!(begin_give(&data, &mut state, 2, item), Begin::Refused);
    }

    /// The Day Care (daycare.c 425-438, 508-530): a Pokemon holding a MAIL leaves it there (the message copied, the Pokemon holds nothing and the
    /// mail's slot is free) and gets it back, words and writer and all, when it is taken out.
    #[test]
    fn the_day_care_keeps_a_mail_and_gives_it_back() {
        let (data, mut state) = world();
        let item = retro(&data);
        give_mail_to_mon(&data, &mut state, 0, item).unwrap();
        table(&mut state)[0].words[0] = 7;
        crate::day_care::put(&data, &mut state, 0).unwrap();
        let kept = state.route5_day_care.as_ref().unwrap();
        assert_eq!((kept.mail.as_ref().map(|m| m.words[0]), kept.mon.held_item, at(&state, 0).item_id, state.party.len()), (Some(7), 0, 0, 2));
        // the save keeps it too
        let saved: State = serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(saved.route5_day_care.unwrap().mail.map(|m| m.words[0]), Some(7));
        crate::day_care::take(&data, &mut state, &|_| true).unwrap();
        let last = state.party.len() - 1;
        assert_eq!((state.party[last].mail, state.party[last].held_item, at(&state, 0).words[0], at(&state, 0).item_id), (Some(0), item, 7, item));
        // a Pokemon with no mail goes in and out with none
        crate::day_care::put(&data, &mut state, 1).unwrap();
        assert!(state.route5_day_care.as_ref().unwrap().mail.is_none());
    }

    /// Saves: a save with no mail is the save it always was (no `mails`, no Pokemon `mail`), a save from before MAIL reads as one with none,
    /// and a save with mail reads back whole.
    #[test]
    fn a_save_with_no_mail_is_unchanged_and_one_with_mail_round_trips() {
        let (data, mut state) = world();
        let plain = serde_json::to_string(&state).unwrap();
        assert!(!plain.contains("\"mails\"") && !plain.contains("\"mail\""), "no mail field in a save without mail");
        let back: State = serde_json::from_str(&plain).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), plain, "a no-mail save round-trips byte for byte");
        give_mail_to_mon(&data, &mut state, 0, retro(&data)).unwrap();
        table(&mut state)[0].words[3] = 0x0123;
        let with = serde_json::to_string(&state).unwrap();
        assert!(with.contains("\"mails\"") && with.contains("\"mail\":0"));
        let back: State = serde_json::from_str(&with).unwrap();
        assert_eq!((back.party[0].mail, back.mails.len(), back.mails[0].words[3], back.mails[0].player_name.as_str()), (Some(0), COUNT, 0x0123, "RED"));
        assert_eq!(serde_json::to_string(&back).unwrap(), with);
    }

    /// BoxPokemon keeps no mail slot (FireRed's PSS: "MAIL can't be stored!"): a Pokemon holding a MAIL is refused by DEPOSIT and by a MOVE into
    /// a box and stays where it is; one that comes out of a box holding a MAIL item gets a slot for it, and so does one in a save of before MAIL.
    #[test]
    fn boxes_refuse_a_mail_holder_and_a_slotless_mail_item_gets_its_slot() {
        let (data, mut state) = world();
        let item = retro(&data);
        give_mail_to_mon(&data, &mut state, 1, item).unwrap();
        assert_eq!(state.deposit(&data, 1, 0, false).unwrap(), Err(crate::core::BoxRefusal::MailStore));
        assert_eq!(state.swap_party_box(&data, 1, 0, 3, false).unwrap(), Err(crate::core::BoxRefusal::MailStore));
        assert_eq!((state.party.len(), state.party[1].mail, state.storage.boxes[0][3].is_none()), (3, Some(0), true));
        // a holder with no slot (a box's or a legacy save's): out of the box it has one
        let mut legacy = state.party[2].clone();
        legacy.held_item = item;
        state.storage.boxes[0][4] = Some(legacy.into());
        let slot = state.withdraw(&data, 0, 4, false).unwrap().unwrap();
        assert_eq!((state.party[slot].mail, at(&state, 1).item_id, at(&state, 1).species), (Some(1), item, state.party[slot].species));
        // a save of before MAIL: the loaded party holds a mail item with no slot
        let mut old = state.clone();
        old.party[0].held_item = item;
        old.party[0].mail = None;
        settle(&data, &mut old);
        assert_eq!((old.party[0].mail, mon_has_mail(&data, &old, 0)), (Some(2), true));
    }

    /// GetInGameTradeMail / TradeMons: the Jynx trade's Pokemon comes holding its mail (the row's message, its trainer, kind and item) in a slot
    /// of its own, and the mail of the Pokemon sent is gone; a row with no mail brings none.
    #[test]
    fn an_in_game_trades_pokemon_brings_its_mail_and_the_one_sent_loses_its() {
        let (data, mut state) = world();
        let jynx = data.in_game_trades.iter().position(|t| t.key == "INGAME_TRADE_JYNX").unwrap();
        let row = &data.in_game_trades[jynx];
        let mail = in_game_trade_mail(&data, row).expect("the Jynx trade holds a mail");
        let table = EasyChat::source();
        let said: Vec<String> = mail.words.iter().map(|w| table.text_of(*w)).collect();
        assert_eq!((said[3].as_str(), mail.words[0], mail.words[3], mail.words[8]), ("JYNX", table.value("EC_WORD_THAT_S"), (EC_GROUP_POKEMON << 9) | 124, table.value("EC_WORD_IT")), "{said:?}");
        assert_eq!((mail.player_name.as_str(), mail.trainer_id, mail.species, mail.item_id), ("DONTAE", 36728, 124, row.held_item));
        assert!(in_game_trade_mail(&data, &data.in_game_trades[0]).is_none());
        // the Pokemon sent holds a mail of its own: it is gone with it
        give_mail_to_mon(&data, &mut state, 1, retro(&data)).unwrap();
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        let got = crate::core::Pokemon::from_in_game_trade(&data, &mut rng, jynx, 8, 1).unwrap();
        trade_into_party(&data, &mut state, 1, got.clone(), Some(&mail));
        assert_eq!((state.party[1].species, state.party[1].held_item, state.party[1].mail), (124, row.held_item, Some(0)));
        assert_eq!((at(&state, 0).words, at(&state, 0).player_name.as_str()), (mail.words, "DONTAE"));
        // a boxed Pokemon traded: the mail goes to the MAILBOX
        trade_into_box(&mut state, (0, 5), got, Some(&mail));
        assert_eq!((state.storage.boxes[0][5].as_ref().unwrap().held_item, at(&state, PARTY_SIZE).player_name.as_str(), count_pc_mail(&state)), (0, "DONTAE", 1));
    }
}
