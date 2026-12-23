//! Using an item from the BAG on a Pokemon, out of battle (0.10.0 S-7; design BL-2964 E2). The rules are
//! `item_use` (FireRed's item effect table); this is the flow of party_menu.c around them, on the POKéMON screen
//! (team_screen.rs) opened as the chooser: "Use on which POKéMON?", a move for the PP items ("Restore which move?",
//! "Boost PP of which?"), the effect, the item used up, FireRed's line, and then back to the BAG.
//!
//! The pieces, from party_menu.c: ItemUseCB_Medicine and its step (4427-4540), ItemUseCB_TryRestorePP and
//! TryUsePPItemOutsideBattle (4591-4690), ItemUseCB_PPUp (4709), ItemUseCB_RareCandy (5018-5080), ItemUseCB_SacredAsh
//! (5208-5290), ItemUseCB_EvolutionStone (5293). Not here: the level-up window (the two pages of stat gains a RARE
//! CANDY shows), which this game says in one line.
use super::team_screen::{Mode, Press, Team};
use firered_native_prototype::core::{Data, Pokemon, State};
use firered_native_prototype::held_items as hi;
use firered_native_prototype::item_use as iu;
use firered_native_prototype::learn;
use firered_native_prototype::list_move::answer;
use firered_native_prototype::mail as ml;
use firered_native_prototype::tm_case;
use std::collections::HashSet;

/// What the screen's keys mean while an item is being used; how to tell the caller what happened.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Then {
    Stay,
    /// The screen closed: the BAG is shown again.
    Left,
    /// The screen closed and an evolution scene starts: (party slot, the kind it evolves into).
    Evolve(usize, u16),
}

/// The moves a battle can run (battle_screen::runnable_moves): a level-up move not in it is owed, not learned.
pub(super) type Runnable = HashSet<u16>;

/// The Pokemon's name as the screens say it.
fn name_of(data: &Data, m: &Pokemon) -> String {
    super::battle_screen::party_name_of(data, m)
}

/// Opens the chooser for `item`, or, for a SACRED ASH, uses it on the whole team at once (it asks no one).
pub(super) fn begin(team: &mut Team, state: &mut State, data: &Data, item: u16) {
    team.open_for_item(item);
    if iu::row(data, item).is_some_and(|r| iu::kind(r) == iu::Kind::SacredAsh) {
        sacred_ash(team, state, data, item);
    } else if let Some(first) = state.party.iter().position(|m| m.species != 0) {
        team.cursor = first;
    }
}

/// GIVE from the BAG (item_menu.c Task_ItemMenuAction_Give): the chooser opens, "Give to which POKéMON?" (`hi::GIVE_TO_WHICH`).
pub(super) fn begin_give(team: &mut Team, state: &mut State, data: &Data, item: u16) {
    team.open_for_item(item);
    team.give = true;
    if let Some(first) = state.party.iter().position(|m| m.species != 0) {
        team.cursor = first;
    }
    let _ = data;
}

/// GIVE from a card's ITEM menu (party_menu.c CursorCB_Give -> the BAG picks -> CB2_GiveHoldItem): the item is chosen and the card is
/// `slot`, so it is given at once; when it is done the party list is back (`finish`).
pub(super) fn give_chosen(team: &mut Team, state: &mut State, data: &Data, item: u16, slot: usize) {
    team.open_for_item(item);
    team.give = true;
    team.from_party = true;
    team.cursor = slot;
    let told = state.quest_events.len();
    give_begin(team, state, data, slot);
    // FireRed tells a give by where it began: this one is the party menu's (party_menu.c 1578), not the BAG's.
    use firered_native_prototype::quest_log::ev::{GAVE_HELD_ITEM, GAVE_HELD_ITEM_BAG};
    for event in state.quest_events.iter_mut().skip(told).filter(|e| e.0 == GAVE_HELD_ITEM_BAG) {
        event.0 = GAVE_HELD_ITEM;
    }
}

/// Task_GiveHoldItem (party_menu.c 3459): a Pokemon holding nothing is given it; one that holds something is asked whether to switch.
fn give_begin(team: &mut Team, state: &mut State, data: &Data, slot: usize) {
    let Some(item) = team.item else { return };
    let Some(mon) = state.party.get(slot) else { return };
    let name = name_of(data, mon);
    // TryGiveMailToSelectedMon (party_menu.c 5604): a mail of the MAILBOX goes to a Pokemon holding nothing, and the slot of the MAILBOX is free.
    if let Some(from) = team.pc_mail {
        if mon.held_item != 0 {
            say(team, vec![ml::HOLDING_ITEM_LINE.to_string()]);
        } else {
            let mail = ml::at(state, from);
            ml::give_mail_to_mon2(data, state, slot, &mail);
            ml::clear(state, from);
            say(team, vec![ml::TRANSFERRED_LINE.to_string()]);
        }
        return;
    }
    // TryGiveItemOrMailToSelectedMon: a Pokemon holding a MAIL is told to have it removed first.
    if hi::is_mail(data, mon.held_item) {
        say(team, vec![ml::REMOVE_MAIL_FIRST_LINE.to_string()]);
        return;
    }
    match hi::held(state, slot) {
        None if hi::is_mail(data, item) => start_mail_write(team, state, data, slot),
        None => {
            if hi::give(data, state, slot, item) {
                say(team, vec![hi::gave_line(&name, &hi::item_name(data, item))]);
            } else {
                say(team, vec![iu::wont_have_effect(data)]);
            }
        }
        Some(old) => {
            let [first, _] = hi::already_pages(&name, &hi::item_name(data, old));
            team.after_note = Some(Mode::SwitchAsk(true));
            say(team, vec![first]);
        }
    }
}

/// A MAIL is given (CB2_WriteMailToGiveMonFromBag, CB2_WriteMailToGiveMon): the MAIL is in the Pokemon's hand and a mail has a slot, and the
/// Easy Chat screen opens on it (the screen that hosts the team drives it: `Team::mail_job`).
fn start_mail_write(team: &mut Team, state: &mut State, data: &Data, slot: usize) {
    let Some(item) = team.item else { return };
    let name = state.party.get(slot).map_or_else(String::new, |m| name_of(data, m));
    let _ = name;
    match ml::begin_give(data, state, slot, item) {
        ml::Begin::Writing { slot: id, old } => {
            let flow = firered_native_prototype::easy_chat_flow::Flow::new_mail(data, state, usize::from(id));
            team.mail_job = Some(super::team_screen::MailJob { mon: slot, item, old, flow });
            (team.mail_pad, team.mail_time, team.mail_taps) = (Default::default(), 0., 0);
            team.mode = Mode::MailWriting;
        }
        ml::Begin::HoldsMail => say(team, vec![ml::REMOVE_MAIL_FIRST_LINE.to_string()]),
        ml::Begin::BagFull(old) => say(team, vec![hi::bag_full_line(&hi::pocket_word(data, old))]),
        ml::Begin::Refused => say(team, vec![iu::wont_have_effect(data)]),
    }
}

/// The Easy Chat screen was left (CB2_ReturnToPartyMenuFromWritingMail, CB2_ReturnToPartyOrBagMenuFromWritingMail): CANCEL (VAR_RESULT FALSE)
/// takes the mail back, gives the Pokemon its old item and the MAIL goes back into the BAG; a written mail is said ("X was given the MAIL to
/// hold." or the switch line).
pub(super) fn mail_written(team: &mut Team, state: &mut State, data: &Data, wrote: bool) -> Then {
    let Some(job) = team.mail_job.take() else { return Then::Stay };
    team.mode = Mode::UseItem;
    if !wrote {
        ml::cancel_give(data, state, job.mon, job.item, job.old);
        return finish(team);
    }
    let name = state.party.get(job.mon).map_or_else(String::new, |m| name_of(data, m));
    say(team, vec![ml::gave_line(data, &name, job.item, job.old)]);
    Then::Stay
}

/// CursorCB_TakeMail (party_menu.c 3646): "Send the removed MAIL to your PC?"; the screen is the item flow's, so its lines and questions are said
/// here as the others are, and the card's list is back when it is over (`from_party`).
pub(super) fn mail_take_begin(team: &mut Team, state: &mut State, data: &Data, slot: usize) {
    let Some(item) = state.party.get(slot).map(|m| m.held_item).filter(|i| hi::is_mail(data, *i)) else { return };
    team.open_for_item(item);
    team.from_party = true;
    team.give = false;
    team.mail_take = true;
    team.cursor = slot;
    team.after_note = Some(Mode::MailSend(true));
    say(team, vec![ml::SEND_TO_PC_LINE.to_string()]);
}

/// YES or NO to "Send the removed MAIL to your PC?" (Task_HandleSendMailToPCYesNoInput) and to "...the message will be lost. Okay?"
/// (Task_HandleLoseMailMessageYesNoInput).
fn mail_answer(team: &mut Team, state: &mut State, data: &Data, send: bool, yes: bool) -> Then {
    let slot = team.cursor;
    team.mode = Mode::UseItem;
    if send && yes {
        match ml::take_mail_from_mon2(state, slot) {
            Some(_) => say(team, vec![ml::SENT_TO_PC_LINE.to_string()]),
            None => say(team, vec![ml::MAILBOX_FULL_LINE.to_string()]),
        }
    } else if send {
        team.after_note = Some(Mode::MailLose(true));
        say(team, vec![ml::MESSAGE_LOST_LINE.to_string()]);
    } else if yes {
        let Some(item) = state.party.get(slot).map(|m| m.held_item) else { return finish(team) };
        let added = {
            let State { bag, events, .. } = &mut *state;
            bag.add(data, events, item, 1)
        };
        if added {
            ml::take_mail_from_mon(data, state, slot);
            say(team, vec![ml::TAKEN_LINE.to_string()]);
        } else {
            say(team, vec![hi::bag_full_line(&hi::pocket_word(data, item))]);
        }
    } else {
        return finish(team);
    }
    Then::Stay
}

/// YES to "Would you like to switch the two items?" (Task_HandleSwitchItemsYesNoInput).
fn switch_items(team: &mut Team, state: &mut State, data: &Data) {
    let (Some(item), slot) = (team.item, team.cursor) else { return };
    team.mode = Mode::UseItem;
    // Task_HandleSwitchItemsYesNoInput: a MAIL over a held item is written once the old item is in the BAG.
    if hi::is_mail(data, item) {
        return start_mail_write(team, state, data, slot);
    }
    match hi::switch(data, state, slot, item) {
        Some(hi::Switch::Switched(old)) => say(team, vec![hi::switched_line(&hi::item_name(data, item), &hi::item_name(data, old))]),
        Some(hi::Switch::BagFull(old)) => say(team, vec![hi::bag_full_line(&hi::pocket_word(data, old))]),
        None => say(team, vec![iu::wont_have_effect(data)]),
    }
}

/// The LINKING CORD on a Pokemon (item_use.c FieldUseFunc_EvoItem; pokemon.c GetEvolutionTargetSpecies EVO_MODE_TRADE): a kind that
/// evolves by a trade evolves, one that needs a held item only while it holds it (the item goes); a kind past the first 151 waits for the
/// National POKéDEX; else "It won't have any effect." The cord is a key item and is never used up.
fn cord_begin(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, slot: usize) -> Then {
    match iu::trade_evolution(data, &state.party[slot]) {
        Some((into, uses_item)) if !iu::evolution_gated(data, into, state.national_pokedex_enabled()) => {
            if uses_item {
                state.party[slot].held_item = 0;
            }
            team.evolve = Some((slot, into));
            team.note = None;
            finish_note(team, state, data, runnable)
        }
        _ => {
            say(team, vec![iu::wont_have_effect(data)]);
            Then::Stay
        }
    }
}

/// Task_TryUseSoftboiledOnPartyMon (fldeff_softboiled.c 44-64): a Pokemon that has fainted, is the user itself or is at full HP cannot be
/// used on ("This can't be used on that POKeMON."); else the user gives up a fifth of its maximum HP and the chosen one gains it (up to
/// its maximum) -- the card's bar runs up at FireRed's pace as it does for a POTION -- and "{name}'s HP was restored by {n} point(s)."
/// (the HP actually gained, as FireRed says it); the party menu is back with the cursor on the one healed (Task_FinishSoftboiled); a refusal keeps the chooser (Task_ChooseNewMonForSoftboiled).
fn softboiled(team: &mut Team, state: &mut State, data: &Data, user: usize, slot: usize) {
    let Some(target) = state.party.get(slot) else { return };
    if target.hp == 0 || slot == user || target.hp == target.stats[0] {
        let line = iu::expand(iu::word(data, "gText_CantBeUsedOnPkmn"), "", "");
        team.after_note = Some(Mode::UseItem);
        say(team, vec![line]);
        return;
    }
    // the quest log: whichever of the two the user knows (party_menu.c tells it as the move is carried out)
    let knows = |name: &str| data.ids.get(name).is_some_and(|id| state.party[user].moves.contains(id));
    let k = if knows("MOVE_SOFT_BOILED") { firered_native_prototype::field_move::SOFT_BOILED } else { firered_native_prototype::field_move::MILK_DRINK };
    state.quest_events.push(firered_native_prototype::quest_log_uses::field_move(state.party[user].species, k, None));
    let amount = state.party[user].stats[0] / 5;
    let (user_before, target_before) = (state.party[user].hp, state.party[slot].hp);
    team.soft_run = Some((team.soft_run.map_or(1, |r| r.0 + 1), user, slot, user_before, target_before));
    state.party[user].hp = state.party[user].hp.saturating_sub(amount);
    let max = state.party[slot].stats[0];
    let before = state.party[slot].hp;
    state.party[slot].hp = (before + amount).min(max);
    // Task_DisplayHPRestoredMessage (party_menu.c 1686): the HP actually gained (tHP - tStartHP), not the fifth asked for.
    let gained = state.party[slot].hp - before;
    let name = name_of(data, &state.party[slot]);
    // Task_FinishSoftboiled (fldeff_softboiled.c 78-91): once the line is read FireRed is back at the ordinary party menu, the cursor on the
    // one healed (gPartyMenu.slotId = slotId2); to use SOFTBOILED again he chooses it again on the card.
    team.after_note = None;
    team.cursor = slot;
    say(team, vec![iu::hp_line(data, &name, gained)]);
}

/// What the screen does when the item is done: the BAG comes back, or, for a GIVE begun on a card's ITEM menu, the party list does.
fn finish(team: &mut Team) -> Then {
    if team.from_party {
        team.item = None;
        team.softboiled = None;
        team.give = false;
        team.mail_take = false;
        team.mail_job = None;
        team.pc_mail = None;
        team.from_party = false;
        team.mode = Mode::List;
        team.note = None;
        team.pages.clear();
        team.after_note = None;
        return Then::Stay;
    }
    leave(team);
    Then::Left
}

/// The screen shuts and the BAG comes back (Task_ClosePartyMenu with the bag as its exit callback).
fn leave(team: &mut Team) {
    team.softboiled = None;
    team.give = false;
    team.mail_take = false;
    team.mail_job = None;
    team.pc_mail = None;
    team.from_party = false;
    team.open = false;
    team.just_closed = true;
    team.item = None;
    team.tutor = None;
    team.mode = Mode::List;
    team.note = None;
    team.pages.clear();
    team.waiting.clear();
    team.teaching = None;
    team.after_note = None;
}

/// One line is said and waits for A or B; the lines after it follow one by one.
/// YES / NO side by side: left and right (the arrows) answer between them; LB and RB (Prev, Next) turn it over too.
fn row_toggle(yes: bool, press: Press) -> bool {
    press.dir().map_or(!yes, |d| answer(yes, d))
}

fn say(team: &mut Team, lines: Vec<String>) {
    let mut lines: std::collections::VecDeque<String> = lines.into();
    team.note = lines.pop_front();
    team.pages = lines;
}

fn finish_note(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable) -> Then {
    let _ = (state, data, runnable);
    if let Some(line) = team.pages.pop_front() {
        team.note = Some(line);
        return Then::Stay;
    }
    team.note = None;
    if let Some(mode) = team.after_note.take() {
        team.mode = mode;
        return Then::Stay;
    }
    if let Some((_, mv)) = team.waiting.front().copied() {
        team.mode = Mode::Teach(mv, 0);
        return Then::Stay;
    }
    if let Some((slot, into)) = team.evolve.take() {
        leave(team);
        return Then::Evolve(slot, into);
    }
    finish(team)
}

/// The use is told to the quest log (RecordEvent_UsedItem): the item and the kind of Pokemon it was used on.
fn queue_use(state: &mut State, item: u16, species: u16) {
    state.quest_events.push((firered_native_prototype::quest_log::ev::USED_ITEM, firered_native_prototype::quest_log_events::used_item(item, Some(species), None).to_vec()));
}

/// Item used up (RemoveBagItem), except a flute, which is used again (party_menu.c 4505-4513).
fn use_up(state: &mut State, data: &Data, item: u16) {
    if !iu::is_flute(data, item) {
        state.bag.remove(data, item, 1);
    }
}

/// ItemUseCB_Medicine for the items that need no move: FireRed's checks first (a HP-raising item on a SHEDINJA), then the
/// effect, the item used up and the line for what it did.
fn use_plain(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, item: u16, slot: usize, mv: usize) -> Then {
    let Some(row) = iu::row(data, item) else { return Then::Stay };
    let kind = iu::kind(row);
    let wont = || vec![iu::wont_have_effect(data)];
    let Some(mon) = state.party.get(slot) else { return Then::Stay };
    let shedinja = data.ids.get("SPECIES_SHEDINJA") == Some(&mon.species);
    if (kind == iu::Kind::HpEv && shedinja) || (kind == iu::Kind::RaiseLevel && mon.level >= 100) || iu::would_do_nothing(data, item, mon, mv, None) {
        say(team, wont());
        return Then::Stay;
    }
    let name = name_of(data, mon);
    let (before_level, hp_full) = (mon.level, mon.hp == mon.stats[0]);
    let species = mon.species;
    let mon = &mut state.party[slot];
    let out = iu::apply(data, item, mon, mv, None);
    // An evolution stone: the item is used up when the scene starts (CB2_UseEvolutionStone), the scene follows the screen.
    if let Some(into) = out.evolve_into {
        // The kinds past the first 151 wait for the National POKéDEX (MonCanEvolve, party_menu.c 5318).
        if iu::evolution_gated(data, into, state.national_pokedex_enabled()) {
            say(team, wont());
            return Then::Stay;
        }
        use_up(state, data, item);
        queue_use(state, item, species);
        team.evolve = Some((slot, into));
        team.note = None;
        return finish_note(team, state, data, runnable);
    }
    use_up(state, data, item);
    queue_use(state, item, species);
    let mon = &state.party[slot];
    let mut lines = Vec::new();
    if kind == iu::Kind::RaiseLevel {
        // ItemUseCB_RareCandyStep (party_menu.c 5055): PlayFanfareByFanfareNum(FANFARE_LEVEL_UP) as the level is gained.
        super::sound_device::ask("level.up");
        lines.push(iu::level_line(data, &name, mon.level));
        let from = before_level;
        let mut mon = state.party[slot].clone();
        match learn::level_up(data, &mut mon, from, |id| runnable.contains(&id)) {
            Ok(steps) => {
                let mut asks = std::collections::VecDeque::new();
                lines.extend(super::battle_screen::learn_lines(data, slot, &name, &steps, &mut asks).into_iter().map(|(text, _)| text));
                for ask in asks {
                    let mv = learn::move_label(data, ask.move_id);
                    lines.extend(super::battle_screen::learn_intro(&name, &mv).map(|(text, _)| text));
                    team.waiting.push_back((slot, ask.move_id));
                }
                state.party[slot] = mon;
            }
            Err(e) => lines.push(e),
        }
    } else if iu::heals_hp(row) && !hp_full && mon.hp != out.hp_before {
        lines.push(iu::hp_line(data, &name, mon.hp - out.hp_before));
    } else {
        // The PP items name the move (gStringVar1); the others the Pokemon.
        let who = if matches!(kind, iu::Kind::HealPp | iu::Kind::PpUp | iu::Kind::PpMax) { super::pokemon_screen::move_name(data, mon.moves[mv]) } else { name.clone() };
        lines.push(iu::medicine_line(data, kind, &who));
    }
    say(team, lines);
    Then::Stay
}

/// ItemUseCB_SacredAsh: every Pokemon in the team in turn, each line said; none healed says "no effect" and keeps the item.
fn sacred_ash(team: &mut Team, state: &mut State, data: &Data, item: u16) {
    let mut lines = Vec::new();
    for slot in 0..state.party.len() {
        let mon = &mut state.party[slot];
        if mon.species == 0 {
            continue;
        }
        let hp = mon.hp;
        let name = name_of(data, mon);
        let out = iu::apply(data, item, mon, 0, None);
        if !out.no_effect {
            lines.push(iu::hp_line(data, &name, mon.hp - hp));
        }
    }
    if lines.is_empty() {
        lines.push(iu::wont_have_effect(data));
    } else {
        use_up(state, data, item);
    }
    say(team, lines);
}

/// A on a card.
fn choose_mon(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, slot: usize) -> Then {
    let Some(item) = team.item else { return Then::Stay };
    if state.party.get(slot).is_none_or(|m| m.species == 0) {
        return Then::Stay;
    }
    // SOFTBOILED and MILK DRINK (fldeff_softboiled.c): a fifth of the user's maximum HP to the Pokemon chosen.
    if let Some(user) = team.softboiled {
        softboiled(team, state, data, user, slot);
        return Then::Stay;
    }
    // GIVE: a held item, not a use.
    if team.give {
        give_begin(team, state, data, slot);
        return Then::Stay;
    }
    // The LINKING CORD (key item): trade evolutions, now.
    if data.ids.get("ITEM_LINKING_CORD") == Some(&item) {
        return cord_begin(team, state, data, runnable, slot);
    }
    // D-540: the METAL COAT is USED on MELTAN as a stone is (MELMETAL); on any other kind it would have no effect.
    if iu::used_for_evolution(data, item) {
        return use_for_evolution(team, state, data, runnable, item, slot);
    }
    // A move tutor's lesson (TryTutorSelectedMon): the tutor's move, taught as a TM's is.
    if let Some(tutor) = team.tutor {
        tutor_begin(team, state, data, runnable, tutor, slot);
        return Then::Stay;
    }
    // A TM or HM is taught (ItemUseCB_TMHM), not worked out by the effect table.
    if data.tm_hm_move(item).is_some() {
        teach_begin(team, state, data, runnable, item, slot);
        return Then::Stay;
    }
    let Some(row) = iu::row(data, item) else { return Then::Stay };
    if iu::asks_move(row) {
        // FireRed asks which move for the items that restore or boost one move's PP; an ELIXIR (all moves) asks none.
        team.mode = Mode::UseMove(0);
        return Then::Stay;
    }
    use_plain(team, state, data, runnable, item, slot, 0)
}

/// An item used for the evolution a kind has by it (`iu::stone_target`), refused before the National POKéDEX for a kind past the first 151, as a stone is
/// (MonCanEvolve); the item is used up when the scene starts.
fn use_for_evolution(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, item: u16, slot: usize) -> Then {
    let Some(into) = state.party.get(slot).and_then(|m| iu::stone_target(data, m.species, item)) else {
        say(team, vec![iu::wont_have_effect(data)]);
        return Then::Stay;
    };
    if iu::evolution_gated(data, into, state.national_pokedex_enabled()) {
        say(team, vec![iu::wont_have_effect(data)]);
        return Then::Stay;
    }
    use_up(state, data, item);
    team.evolve = Some((slot, into));
    team.note = None;
    finish_note(team, state, data, runnable)
}

/// A on a move for a PP item.
fn choose_move(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, mv: usize) -> Then {
    let Some(item) = team.item else { return Then::Stay };
    let slot = team.cursor;
    let Some(mon) = state.party.get(slot) else { return Then::Stay };
    if mon.moves.get(mv).is_none_or(|m| *m == 0) {
        return Then::Stay;
    }
    team.mode = Mode::UseItem;
    use_plain(team, state, data, runnable, item, slot, mv)
}

/// "Forget which move?" for the move that waits: the answer teaches it in a slot, or not at all.
fn forget(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, choice: Option<usize>) {
    // An HM's move stays (the one shared check, learn::forget_refusal): the line, and the question is still open.
    if let (Some(c), Some(&(slot, mv))) = (choice, team.waiting.front()) {
        if state.party.get(slot).is_some_and(|mon| learn::forget_refusal(data, mon, c).is_some()) {
            team.after_note = Some(Mode::Teach(mv, c));
            say(team, vec![learn::HM_MOVE_CANT_BE_FORGOTTEN.to_string()]);
            return;
        }
    }
    let Some((slot, mv)) = team.waiting.pop_front() else { return };
    let Some(mon) = state.party.get_mut(slot) else { return };
    let name = name_of(data, mon);
    let new = learn::move_label(data, mv);
    let mut lines = Vec::new();
    match learn::answer(data, mon, mv, choice) {
        Ok(Some(old)) => {
            let old = learn::move_label(data, old);
            lines.extend([format!("1, 2, and... ... ... Poof!"), format!("{name} forgot {old}."), "And...".to_string(), format!("{name} learned {new}!")]);
            // Task_DoLearnedMoveFanfareAfterText (party_menu.c 4827): MUS_LEVEL_UP once the learned line is up (ui_cries::learned_fanfare).
            team.fanfare_pending = true;
        }
        Ok(None) => lines.push(format!("{name} did not learn {new}.")),
        Err(e) => lines.push(e),
    }
    if let Some((_, next)) = team.waiting.front().copied() {
        lines.extend(super::battle_screen::learn_intro(&name, &learn::move_label(data, next)).map(|(text, _)| text));
    }
    let _ = runnable;
    team.mode = Mode::UseItem;
    say(team, lines);
}

/// A word of FireRed's as pages, the Pokemon's name and the move's put in.
fn words(data: &Data, label: &str, name: &str, mv: &str) -> Vec<String> {
    iu::pages(iu::word(data, label), name, mv)
}

/// ItemUseCB_TMHM (party_menu.c 4762): not compatible, knows it already, learns it at once into a free slot, or asks.
fn teach_begin(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, item: u16, slot: usize) {
    let Some((verdict, mv)) = tm_case::check(data, &state.party[slot], item) else { return };
    let name = name_of(data, &state.party[slot]);
    let move_name = super::pokemon_screen::move_name(data, mv);
    match verdict {
        tm_case::Teach::Cannot => say(team, words(data, "gText_PkmnCantLearnMove", &name, &move_name)),
        tm_case::Teach::Knows => say(team, words(data, "gText_PkmnAlreadyKnows", &name, &move_name)),
        tm_case::Teach::Can(_) if !runnable.contains(&mv) => {
            // A move the battles cannot run yet is not learned (learn.rs): said, and the TM kept.
            say(team, vec![format!("{name} can't learn {move_name} in this version yet.")]);
        }
        tm_case::Teach::Can(_) => {
            team.teaching = Some((slot, item, mv));
            if state.party[slot].moves.contains(&0) {
                finish_teach(team, state, data, None);
            } else {
                // "{1} wants to learn the move {2}. However, {1} already knows four moves." and then the question.
                let mut pages = replace_pages(team, state, data);
                pages.pop();
                team.after_note = Some(Mode::TeachAsk(true));
                say(team, pages);
            }
        }
    }
}

/// TryTutorSelectedMon (party_menu.c 5391): not compatible (CanLearnTutorMove), knows it already, learns it at once into a free slot, or
/// asks. The screen closes after the first two lines, as after a TM's.
fn tutor_begin(team: &mut Team, state: &mut State, data: &Data, runnable: &Runnable, tutor: usize, slot: usize) {
    use firered_native_prototype::core::{cape_brink_flag, MOVETUTOR_FRENZY_PLANT, MOVETUTOR_HYDRO_CANNON};
    let finals = state.rules().ultimate_finals();
    let mut tutor = tutor;
    // The Cape Brink tutor under Modern (SV-17): the player chose the Pokemon, so the move is its line's (FRENZY PLANT for a grass final ...);
    // the script's number follows it (0x8005 and the copy 0x8009), for the flag HasLearnedAllMovesFromCapeBrinkTutor sets.
    let brink = (MOVETUTOR_FRENZY_PLANT..=MOVETUTOR_HYDRO_CANNON).contains(&tutor);
    if brink && finals {
        if let Some(own) = data.cape_brink_tutor_of(state.party[slot].species, true) {
            tutor = own;
            team.tutor = Some(own);
        }
    }
    let Some(mv) = data.tutor_move(tutor) else { return };
    let mon = &state.party[slot];
    let name = name_of(data, mon);
    let move_name = super::pokemon_screen::move_name(data, mv);
    // One lesson of each (FLAG_TUTOR_*), and only at friendship 255 (field_specials.c 2237): FireRed's script made sure for the lead, Modern's choice here.
    let spent = brink && (state.script_flag(cape_brink_flag(tutor)) || mon.friendship != 255);
    if !data.can_learn_tutor_as(mon.species, tutor, finals) || spent {
        say(team, words(data, "gText_PkmnCantLearnMove", &name, &move_name));
    } else if mon.moves.contains(&mv) {
        say(team, words(data, "gText_PkmnAlreadyKnows", &name, &move_name));
    } else if !runnable.contains(&mv) {
        // A move the battles cannot run yet is not learned (learn.rs): said, and the lesson is not taken.
        say(team, vec![format!("{name} can't learn {move_name} in this version yet.")]);
    } else {
        team.teaching = Some((slot, super::team_screen::TUTOR_ITEM, mv));
        if mon.moves.contains(&0) {
            finish_teach(team, state, data, None);
        } else {
            // "{1} wants to learn the move {2}. However, {1} already knows four moves." and then the question.
            let mut pages = replace_pages(team, state, data);
            pages.pop();
            team.after_note = Some(Mode::TeachAsk(true));
            say(team, pages);
        }
    }
}

/// The three pages of gText_PkmnNeedsToReplaceMove: the first two are said, the last is the question, asked on YES / NO.
fn replace_pages(team: &Team, state: &State, data: &Data) -> Vec<String> {
    let Some((slot, _, mv)) = team.teaching else { return Vec::new() };
    let name = state.party.get(slot).map_or_else(String::new, |m| name_of(data, m));
    words(data, "gText_PkmnNeedsToReplaceMove", &name, &super::pokemon_screen::move_name(data, mv))
}

/// Task_LearnedMove (party_menu.c 4807): the move is learned into the free slot, or in place of the one the player chose
/// (Task_ReplaceMoveWithTMHM: its PP Ups go, the new move has full PP), friendship rises, a TM is used up and an HM is not.
fn finish_teach(team: &mut Team, state: &mut State, data: &Data, replace: Option<usize>) {
    let Some((slot, item, mv)) = team.teaching.take() else { return };
    let Some(mon) = state.party.get_mut(slot) else { return };
    let name = name_of(data, mon);
    let move_name = super::pokemon_screen::move_name(data, mv);
    let mut lines = Vec::new();
    match replace {
        None => {
            let _ = learn::give_move(data, mon, mv);
        }
        Some(c) => {
            let old = super::pokemon_screen::move_name(data, mon.moves[c]);
            let _ = learn::answer(data, mon, mv, Some(c));
            lines.extend(words(data, "gText_12PoofForgotMove", &name, &old).into_iter().map(|p| p.replace("{STR_VAR_1}", &name)));
        }
    }
    if item == super::team_screen::TUTOR_ITEM {
        // A tutor's lesson (Task_LearnNextMoveOrClosePartyMenu, LEARN_VIA_TUTOR): no friendship, no item, and the script's answer is TRUE.
        let _ = state.events.var_set(0x800d, 1);
        // The Cape Brink tutor's number is the script's (0x8005, copied to 0x8009): the chosen kind's own under Modern.
        if let Some(tutor) = team.tutor.filter(|t| (firered_native_prototype::core::MOVETUTOR_FRENZY_PLANT..=firered_native_prototype::core::MOVETUTOR_HYDRO_CANNON).contains(t)) {
            let _ = state.events.var_set(0x8005, tutor as u16);
            let _ = state.events.var_set(0x8009, tutor as u16);
        }
    } else {
        mon.adjust_friendship(data, firered_native_prototype::core::FriendshipEvent::LearnTmhm);
        // TMS KEPT (the Modern rows): a TM is not used up under today's rule.
        if !tm_case::is_hm_item(data, item) && !state.rules().tms_kept() {
            state.bag.remove(data, item, 1);
        }
    }
    lines.push(iu::expand(iu::word(data, "gText_PkmnLearnedMove3"), &name, &move_name));
    team.mode = Mode::UseItem;
    say(team, lines);
    // Task_DoLearnedMoveFanfareAfterText (party_menu.c 4827): MUS_LEVEL_UP once the learned line is up (ui_cries::learned_fanfare).
    team.fanfare_pending = true;
}

fn step(c: usize, n: usize, back: bool) -> usize {
    if n == 0 {
        0
    } else if back {
        (c + n - 1) % n
    } else {
        (c + 1) % n
    }
}

/// One press while an item is being used.
pub(super) fn press(team: &mut Team, press: Press, state: &mut State, data: &Data, runnable: &Runnable) -> Then {
    // A line waits: A or B goes on (DisplayPartyMenuMessage with "press A" held).
    if team.note.is_some() {
        if matches!(press, Press::Confirm | Press::Back | Press::Close) {
            return finish_note(team, state, data, runnable);
        }
        return Then::Stay;
    }
    let len = state.party.len();
    let moves = state.party.get(team.cursor).map_or(0, |m| m.moves.iter().filter(|x| **x != 0).count());
    match (team.mode.clone(), press) {
        (Mode::UseItem, Press::Up | Press::Prev) => team.cursor = step(team.cursor, len, true),
        (Mode::UseItem, Press::Down | Press::Next) => team.cursor = step(team.cursor, len, false),
        (Mode::UseItem, Press::Confirm) => {
            let slot = team.cursor;
            return choose_mon(team, state, data, runnable, slot);
        }
        // B at a move tutor's chooser: HandleChooseMonCancel (party_menu.c 1229) puts SLOT_CANCEL in VAR_0x8004 too; VAR_RESULT stays FALSE.
        (Mode::UseItem, Press::Back | Press::Close) if team.item == Some(super::team_screen::TUTOR_ITEM) => {
            let _ = state.events.var_set(0x8004, super::team_screen::CHOOSE_CANCEL);
            return finish(team);
        }
        (Mode::UseItem, Press::Back | Press::Close) | (Mode::UseMove(_), Press::Close) => return finish(team),
        // "Would you like to switch the two items?": YES and NO side by side; NO or B keeps both as they were.
        (Mode::SwitchAsk(_), Press::Up | Press::Down) => {}
        (Mode::SwitchAsk(y), Press::Left | Press::Right | Press::Prev | Press::Next) => team.mode = Mode::SwitchAsk(row_toggle(y, press)),
        (Mode::SwitchAsk(true), Press::Confirm) => switch_items(team, state, data),
        (Mode::SwitchAsk(_), Press::Confirm | Press::Back | Press::Close) => return finish(team),
        // TAKE on a MAIL's menu: "Send the removed MAIL to your PC?" and, on NO, "... the message will be lost. Okay?"; YES or NO side by side.
        (Mode::MailSend(_) | Mode::MailLose(_), Press::Up | Press::Down) => {}
        (Mode::MailSend(y), Press::Left | Press::Right | Press::Prev | Press::Next) => team.mode = Mode::MailSend(row_toggle(y, press)),
        (Mode::MailLose(y), Press::Left | Press::Right | Press::Prev | Press::Next) => team.mode = Mode::MailLose(row_toggle(y, press)),
        (Mode::MailSend(y), Press::Confirm) => return mail_answer(team, state, data, true, y),
        (Mode::MailSend(_), Press::Back | Press::Close) => return mail_answer(team, state, data, true, false),
        (Mode::MailLose(y), Press::Confirm) => return mail_answer(team, state, data, false, y),
        (Mode::MailLose(_), Press::Back | Press::Close) => return mail_answer(team, state, data, false, false),
        // The Easy Chat screen writes the mail: the screen's keys are its own.
        (Mode::MailWriting, _) => {}
        (Mode::UseMove(c), Press::Up) => team.mode = Mode::UseMove(step(c, moves, true)),
        (Mode::UseMove(c), Press::Down) => team.mode = Mode::UseMove(step(c, moves, false)),
        (Mode::UseMove(c), Press::Confirm) => return choose_move(team, state, data, runnable, c),
        (Mode::UseMove(_), Press::Back) => team.mode = Mode::UseItem,
        // A TM or HM with four moves known: YES / NO, which move to forget (never an HM's), "Stop trying to teach?".
        // YES and NO are side by side: left and right (and LB / RB) answer between them, up and down do nothing (BL-3244).
        (Mode::TeachAsk(_) | Mode::TeachStop(_), Press::Up | Press::Down) => {}
        (Mode::TeachAsk(y), Press::Left | Press::Right | Press::Prev | Press::Next) => team.mode = Mode::TeachAsk(row_toggle(y, press)),
        (Mode::TeachAsk(true), Press::Confirm) => {
            let Some((slot, _, mv)) = team.teaching else { return Then::Stay };
            let name = state.party.get(slot).map_or_else(String::new, |m| name_of(data, m));
            team.after_note = Some(Mode::Teach(mv, 0));
            say(team, words(data, "gText_WhichMoveToForget", &name, ""));
        }
        (Mode::TeachAsk(_), _) => team.mode = Mode::TeachStop(true),
        (Mode::TeachStop(y), Press::Left | Press::Right | Press::Prev | Press::Next) => team.mode = Mode::TeachStop(row_toggle(y, press)),
        (Mode::TeachStop(true), Press::Confirm) => {
            let Some((slot, _, mv)) = team.teaching.take() else { return Then::Stay };
            let name = state.party.get(slot).map_or_else(String::new, |m| name_of(data, m));
            team.mode = Mode::UseItem;
            say(team, words(data, "gText_MoveNotLearned", &name, &super::pokemon_screen::move_name(data, mv)));
        }
        (Mode::TeachStop(_), _) => {
            // No: the question comes back (party_menu.c 5001-5008).
            let mut pages = replace_pages(team, state, data);
            pages.pop();
            team.mode = Mode::TeachAsk(true);
            if !pages.is_empty() {
                team.after_note = Some(Mode::TeachAsk(true));
                say(team, pages);
            }
        }
        (Mode::Teach(mv, c), Press::Up) if team.teaching.is_some() => team.mode = Mode::Teach(mv, step(c, 5, true)),
        (Mode::Teach(mv, c), Press::Down) if team.teaching.is_some() => team.mode = Mode::Teach(mv, step(c, 5, false)),
        // The NEW card (the fifth) is "do not learn": A on it is B.
        (Mode::Teach(_, 4), Press::Confirm) if team.teaching.is_some() => team.mode = Mode::TeachStop(true),
        (Mode::Teach(_, c), Press::Confirm) if team.teaching.is_some() => {
            let Some((slot, _, _)) = team.teaching else { return Then::Stay };
            if state.party.get(slot).map_or(true, |m| m.moves[c] == 0) {
                return Then::Stay;
            }
            if state.party.get(slot).is_some_and(|m| learn::forget_refusal(data, m, c).is_some()) {
                // The summary's move choice refuses an HM's move (gText_PokeSum_HmMovesCantBeForgotten).
                if let Mode::Teach(mv, _) = team.mode {
                    team.after_note = Some(Mode::Teach(mv, c));
                }
                say(team, words(data, "gText_PokeSum_HmMovesCantBeForgotten", "", ""));
            } else {
                finish_teach(team, state, data, Some(c));
            }
        }
        (Mode::Teach(..), Press::Back | Press::Close) if team.teaching.is_some() => team.mode = Mode::TeachStop(true),
        (Mode::Teach(mv, c), Press::Up) => team.mode = Mode::Teach(mv, step(c, 5, true)),
        (Mode::Teach(mv, c), Press::Down) => team.mode = Mode::Teach(mv, step(c, 5, false)),
        (Mode::Teach(_, 4), Press::Confirm) => forget(team, state, data, runnable, None),
        (Mode::Teach(..), Press::Confirm) => {
            let Mode::Teach(_, c) = team.mode else { return Then::Stay };
            forget(team, state, data, runnable, Some(c));
        }
        // B at the question: FireRed asks "Stop learning?"; here it is the answer "do not learn".
        (Mode::Teach(..), Press::Back | Press::Close) => forget(team, state, data, runnable, None),
        _ => {}
    }
    Then::Stay
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn setup() -> (Data, State, Runnable) {
        let data = Data::source();
        let mut state = State::new(&data, 5, 1);
        let mut rng = firered_native_prototype::core::Rng { state: 9, calls: 0 };
        let mut mon = |name: &str, level: u8| {
            let mut m = Pokemon::create(&data, &mut rng, data.ids[name], level, 15, Some(0x2222), firered_native_prototype::core::OtId::Player, 1).unwrap();
            m.hp = m.stats[0];
            m
        };
        state.party = vec![mon("SPECIES_CHARMANDER", 8), mon("SPECIES_PIDGEY", 5)];
        let runnable: Runnable = data.ids.iter().filter(|(k, _)| k.starts_with("MOVE_")).map(|(_, v)| *v).collect();
        (data, state, runnable)
    }
    fn give(state: &mut State, data: &Data, name: &str, n: u16) -> u16 {
        let id = data.ids[name];
        let State { bag, events, .. } = state;
        assert!(bag.add(data, events, id, n));
        id
    }
    fn lines(team: &Team) -> Vec<String> {
        std::iter::once(team.note.clone()).flatten().chain(team.pages.iter().cloned()).collect()
    }

    /// An item used on a Pokemon is queued for the quest log (RecordEvent_UsedItem: the item, the Pokemon's kind, no parameter).
    #[test]
    fn a_potion_used_is_queued_for_the_quest_log() {
        let (data, mut state, run) = setup();
        let potion = give(&mut state, &data, "ITEM_POTION", 2);
        state.party[1].hp = 3;
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, potion);
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(state.quest_events, vec![(firered_native_prototype::quest_log::ev::USED_ITEM, vec![potion, state.party[1].species, 0xFFFF])]);
    }

    /// SOFTBOILED / MILK DRINK (fldeff_softboiled.c): a fifth of the user's maximum HP goes to the Pokemon chosen, FireRed's line says the
    /// points, the ordinary party menu is back on the one healed; the user itself, a fainted one and one at full HP are refused with FireRed's
    /// line and nothing moves, and the chooser stays; B puts the party list back.
    #[test]
    fn softboiled_moves_a_fifth_of_the_users_hp_and_refuses_the_user_the_fainted_and_the_full() {
        let (data, mut state, runnable) = setup();
        state.party.push(mon_of(&data, "SPECIES_RATTATA", 5));
        // The user: MAX 50, HP 50 (a fifth is 10); the second at 12 of 30; the third full.
        state.party[0].stats[0] = 50;
        state.party[0].hp = 50;
        state.party[1].stats[0] = 30;
        state.party[1].hp = 12;
        let mut team = Team::default();
        team.open_at(false);
        team.begin_softboiled(0);
        assert_eq!((team.mode.clone(), team.softboiled, team.item), (Mode::UseItem, Some(0), Some(crate::team_screen::SOFTBOILED_ITEM)));
        // The user itself: refused.
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(team.note.as_deref(), Some("This can't be used on that POK\u{e9}MON."));
        assert_eq!((state.party[0].hp, state.party[1].hp), (50, 12));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(team.mode, Mode::UseItem, "the chooser is back");
        // The one at 12 of 30: 10 points move.
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((state.party[0].hp, state.party[1].hp), (40, 22));
        let name = name_of(&data, &state.party[1]);
        assert_eq!(team.note.clone(), Some(iu::hp_line(&data, &name, 10)));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        // The line read, FireRed is at the ordinary party menu with the cursor on the one healed (fldeff_softboiled.c 78-91).
        assert_eq!((team.mode.clone(), team.softboiled, team.item, team.cursor), (Mode::List, None, None, 1));
        // One more time, chosen again on the card: 22 + 10 passes the maximum 30 and stops there, the user pays its fifth again.
        team.begin_softboiled(0);
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((state.party[0].hp, state.party[1].hp), (30, 30));
        // FireRed says the HP actually gained: 8 of the fifth's 10 (22 to 30).
        assert_eq!(team.note.clone(), Some(iu::hp_line(&data, &name, 8)));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        // Full now: refused, nothing moves.
        team.begin_softboiled(0);
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((state.party[0].hp, state.party[1].hp), (30, 30));
        assert!(team.note.as_deref().is_some_and(|l| l.starts_with("This can't be used")));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        // A fainted one: refused.
        state.party[2].hp = 0;
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(state.party[2].hp, 0);
        assert!(team.note.as_deref().is_some_and(|l| l.starts_with("This can't be used")));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        // B: the party list, the chooser gone.
        press(&mut team, Press::Back, &mut state, &data, &runnable);
        assert_eq!((team.mode.clone(), team.softboiled, team.item), (Mode::List, None, None));
    }

    /// GIVE from a card's ITEM menu is told as the party menu's (party_menu.c 1578: not from the BAG's menu).
    #[test]
    fn a_give_from_the_card_is_told_as_the_party_menus() {
        let (data, mut state, _) = setup();
        let potion = give(&mut state, &data, "ITEM_POTION", 1);
        let mut team = Team::default();
        give_chosen(&mut team, &mut state, &data, potion, 1);
        let species = state.party[1].species;
        assert_eq!(state.quest_events, vec![(firered_native_prototype::quest_log::ev::GAVE_HELD_ITEM, vec![potion, species])]);
    }

    fn mon_of(data: &Data, name: &str, level: u8) -> Pokemon {
        let mut rng = firered_native_prototype::core::Rng { state: 9, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids[name], level, 15, Some(0x2222), firered_native_prototype::core::OtId::Player, 1).unwrap();
        m.hp = m.stats[0];
        m
    }

    /// 0.16.0 held items, through the real path: GIVE from the BAG takes one from the bag and FireRed says so; a second GIVE asks to
    /// switch and YES brings the first back to the bag; TAKE puts the held one back, and says FireRed's lines.
    #[test]
    fn give_takes_from_the_bag_and_take_puts_it_back() {
        let (data, mut state, run) = setup();
        let potion = give(&mut state, &data, "ITEM_POTION", 2);
        let antidote = give(&mut state, &data, "ITEM_ANTIDOTE", 1);
        let count = |state: &State, id: u16| (0..=9).rev().find(|n| state.bag.has(&data, id, *n)).unwrap_or(0);
        let mut team = Team::default();
        begin_give(&mut team, &mut state, &data, potion);
        assert!(team.give && team.mode == Mode::UseItem);
        // PIDGEY (the second): "was given the POTION to hold"; the bag has one less.
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec!["PIDGEY was given the\nPOTION to hold.".to_string()]);
        assert_eq!((state.party[1].held_item, count(&state, potion)), (potion, 1));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        assert!(!team.open && !team.give);
        // A second item for the same Pokemon: "already holding", then the question; NO keeps both as they were.
        begin_give(&mut team, &mut state, &data, antidote);
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["PIDGEY is already holding\none POTION.".to_string()]);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::SwitchAsk(true));
        press(&mut team, Press::Right, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::SwitchAsk(false));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        assert_eq!((state.party[1].held_item, count(&state, antidote)), (potion, 1));
        // YES: the ANTIDOTE is held and the POTION is back in the bag.
        begin_give(&mut team, &mut state, &data, antidote);
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["The POTION was taken and\nreplaced with the ANTIDOTE.".to_string()]);
        assert_eq!((state.party[1].held_item, count(&state, antidote), count(&state, potion)), (antidote, 0, 2));
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        // TAKE: the ANTIDOTE is back in the bag and FireRed says so; the Pokemon holds nothing, and says so the next time.
        assert_eq!(hi::take(&data, &mut state, 1), hi::Take::Took(antidote));
        assert_eq!((state.party[1].held_item, count(&state, antidote)), (0, 1));
        assert_eq!(hi::took_line("PIDGEY", "ANTIDOTE"), "Received the ANTIDOTE\nfrom PIDGEY.");
        assert_eq!(hi::take(&data, &mut state, 1), hi::Take::NotHolding);
        assert_eq!(hi::not_holding_line("PIDGEY"), "PIDGEY isn't holding\nanything.");
        // A key item can't be held; a mail is refused for the easy-chat screen.
        assert_eq!(hi::offer(&data, data.ids["ITEM_LINKING_CORD"]), hi::Offer::CantBeHeld);
    }

    /// 0.16.0 the LINKING CORD, through the real path: it evolves KADABRA at once and is not used up.
    #[test]
    fn the_linking_cord_evolves_kadabra_and_is_kept() {
        let (data, mut state, run) = setup();
        let cord = give(&mut state, &data, "ITEM_LINKING_CORD", 1);
        state.party = vec![mon_of(&data, "SPECIES_CHARMANDER", 8), mon_of(&data, "SPECIES_KADABRA", 30)];
        let mut team = Team::default();
        // CHARMANDER does not evolve by a trade: "It won't have any effect."
        begin(&mut team, &mut state, &data, cord);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec![iu::wont_have_effect(&data)]);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        // KADABRA: the evolution scene starts into ALAKAZAM.
        begin(&mut team, &mut state, &data, cord);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(1, data.ids["SPECIES_ALAKAZAM"]));
        assert!(state.bag.has(&data, cord, 1), "a key item is never used up");
    }

    /// 0.16.0 the LINKING CORD and the National POKéDEX: a kind past the first 151 (ONIX holding a METAL COAT, into STEELIX) is refused
    /// before the National POKéDEX is on, with its item kept; after it, it evolves and the item goes. An EVERSTONE holds an evolution back.
    #[test]
    fn the_linking_cord_refuses_a_kind_past_151_before_the_national_pokedex() {
        let (data, mut state, run) = setup();
        let cord = give(&mut state, &data, "ITEM_LINKING_CORD", 1);
        let (coat, stone) = (data.ids["ITEM_METAL_COAT"], data.ids["ITEM_EVERSTONE"]);
        let mut onix = mon_of(&data, "SPECIES_ONIX", 30);
        // Without its item ONIX does not evolve at all.
        state.party = vec![onix.clone()];
        assert_eq!(iu::trade_evolution(&data, &state.party[0]), None);
        onix.held_item = coat;
        state.party = vec![onix];
        let steelix = data.ids["SPECIES_STEELIX"];
        assert_eq!(iu::trade_evolution(&data, &state.party[0]), Some((steelix, true)));
        assert!(iu::evolution_gated(&data, steelix, false) && !iu::evolution_gated(&data, steelix, true));
        assert!(!state.national_pokedex_enabled());
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, cord);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec![iu::wont_have_effect(&data)]);
        assert_eq!((state.party[0].held_item, state.party[0].species), (coat, data.ids["SPECIES_ONIX"]), "refused: the item is kept");
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        // An EVERSTONE: no evolution even with the National POKéDEX on.
        state.enable_national_pokedex().unwrap();
        state.party[0].held_item = stone;
        assert_eq!(iu::trade_evolution(&data, &state.party[0]), None);
        state.party[0].held_item = coat;
        begin(&mut team, &mut state, &data, cord);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(0, steelix));
        assert_eq!(state.party[0].held_item, 0, "the METAL COAT goes with the evolution");
        assert!(state.bag.has(&data, cord, 1));
    }

    /// 0.25.0 (D-540) through the real path: a METAL COAT used on MELTAN makes MELMETAL as a stone does, once the National POKéDEX is on (before it
    /// the evolution is refused and the COAT kept); used on any other kind it would have no effect, and is kept.
    #[test]
    fn a_metal_coat_used_on_meltan_makes_melmetal() {
        let (data, mut state, run) = setup();
        let coat = give(&mut state, &data, "ITEM_METAL_COAT", 2);
        assert_eq!(iu::field_use(&data, coat), iu::FieldUse::Party);
        let (meltan, melmetal) = (data.ids["SPECIES_MELTAN"], data.ids["SPECIES_MELMETAL"]);
        state.party = vec![mon_of(&data, "SPECIES_ONIX", 30), mon_of(&data, "SPECIES_MELTAN", 50)];
        let mut team = Team::default();
        // ONIX: nothing happens, the COAT is kept.
        begin(&mut team, &mut state, &data, coat);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec![iu::wont_have_effect(&data)]);
        assert!(state.bag.has(&data, coat, 2));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        // MELTAN before the National POKéDEX: refused, kept.
        begin(&mut team, &mut state, &data, coat);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!((lines(&team), state.party[1].species), (vec![iu::wont_have_effect(&data)], meltan));
        assert!(state.bag.has(&data, coat, 2));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        // With it: the scene follows and one COAT is used up.
        state.enable_national_pokedex().unwrap();
        begin(&mut team, &mut state, &data, coat);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(1, melmetal));
        assert!(state.bag.has(&data, coat, 1) && !state.bag.has(&data, coat, 2));
    }

    /// PX-3 through the real path: a PRISM SCALE used on FEEBAS makes MILOTIC as a stone does, once the National POKéDEX is on (before it: refused,
    /// the scale kept); used on any other kind it would have no effect.
    #[test]
    fn a_prism_scale_used_on_feebas_makes_milotic() {
        let (data, mut state, run) = setup();
        let scale = give(&mut state, &data, "ITEM_PRISM_SCALE", 2);
        assert_eq!(iu::field_use(&data, scale), iu::FieldUse::Party);
        let (feebas, milotic) = (data.ids["SPECIES_FEEBAS"], data.ids["SPECIES_MILOTIC"]);
        state.party = vec![mon_of(&data, "SPECIES_ONIX", 30), mon_of(&data, "SPECIES_FEEBAS", 30)];
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, scale);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec![iu::wont_have_effect(&data)]);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        begin(&mut team, &mut state, &data, scale);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!((lines(&team), state.party[1].species), (vec![iu::wont_have_effect(&data)], feebas));
        assert!(state.bag.has(&data, scale, 2));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        state.enable_national_pokedex().unwrap();
        begin(&mut team, &mut state, &data, scale);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(1, milotic));
        assert!(state.bag.has(&data, scale, 1) && !state.bag.has(&data, scale, 2));
    }

    #[test]
    fn a_potion_asks_who_heals_uses_itself_up_and_says_firered_s_line() {
        let (data, mut state, run) = setup();
        let potion = give(&mut state, &data, "ITEM_POTION", 2);
        state.party[1].hp = 3;
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, potion);
        assert_eq!((team.open, team.mode.clone(), team.item), (true, Mode::UseItem, Some(potion)));
        // Down to the second, A: 20 HP of the missing; the item is used up; the line is FireRed's.
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        let max = state.party[1].stats[0];
        assert_eq!(state.party[1].hp, (3 + 20).min(max));
        assert!(state.bag.has(&data, potion, 1) && !state.bag.has(&data, potion, 2));
        assert_eq!(lines(&team), vec![format!("PIDGEY's HP was restored by {} point(s).", state.party[1].hp - 3)]);
        // A closes the screen: back to the BAG.
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Left);
        assert!(!team.open && team.item.is_none());
    }

    /// The owner's report: an ANTIDOTE used outside battle may have put a poisoned POKeMON to sleep. Through the real path (BAG, USE, the
    /// Pokemon), a poisoned one (as the battle leaves it and as the field's poison steps keep it) and a badly poisoned one (the toxic
    /// counter in the high bits) are cured and the card's word is none: never SLP, whatever bits were beside the poison.
    #[test]
    fn an_antidote_cures_poison_and_never_puts_the_pokemon_to_sleep() {
        for (status, who) in [(1u32 << 3, "poisoned"), ((1 << 7) | (3 << 8), "badly poisoned"), ((1 << 3) | (5 << 8), "poisoned with a counter left over")] {
            let (data, mut state, run) = setup();
            let antidote = give(&mut state, &data, "ITEM_ANTIDOTE", 1);
            state.party[1].status = status;
            state.party[1].hp = 7;
            assert_eq!(firered_native_prototype::pokerus::ailment(7, status, 0), Some("PSN"), "{who}");
            let mut team = Team::default();
            begin(&mut team, &mut state, &data, antidote);
            press(&mut team, Press::Down, &mut state, &data, &run);
            assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
            let mon = &state.party[1];
            assert_eq!(mon.status, 0, "{who}: the status after the ANTIDOTE");
            assert_eq!(firered_native_prototype::pokerus::ailment(mon.hp, mon.status, mon.pokerus), None, "{who}: the card's word");
            assert_eq!(state.party[0].status, 0, "the other Pokemon is not touched");
            assert!(!state.bag.has(&data, antidote, 1), "{who}: used up");
        }
    }

    #[test]
    fn an_item_that_would_do_nothing_says_so_and_is_kept() {
        let (data, mut state, run) = setup();
        let potion = give(&mut state, &data, "ITEM_POTION", 1);
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, potion);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["It won't have any effect.".to_string()]);
        assert!(state.bag.has(&data, potion, 1));
        assert_eq!(press(&mut team, Press::Back, &mut state, &data, &run), Then::Left);
        // A second time: the cursor moves with Down and Up.
        begin(&mut team, &mut state, &data, potion);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(team.cursor, 1);
        press(&mut team, Press::Up, &mut state, &data, &run);
        assert_eq!(team.cursor, 0);
        press(&mut team, Press::Back, &mut state, &data, &run);
        // B at the chooser leaves with nothing used.
        begin(&mut team, &mut state, &data, potion);
        assert_eq!(press(&mut team, Press::Back, &mut state, &data, &run), Then::Left);
        assert!(state.bag.has(&data, potion, 1));
    }

    #[test]
    fn an_ether_asks_which_move_and_names_it() {
        let (data, mut state, run) = setup();
        let ether = give(&mut state, &data, "ITEM_ETHER", 1);
        state.party[0].pp[1] = 1;
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, ether);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::UseMove(0));
        // B goes back to the chooser; the second move is restored by 10.
        press(&mut team, Press::Back, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::UseItem);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(state.party[0].pp[1], 11);
        assert_eq!(lines(&team), vec!["PP was restored.".to_string()]);
        assert!(!state.bag.has(&data, ether, 1));
    }

    #[test]
    fn a_rare_candy_raises_a_level_and_asks_to_forget_when_the_moves_are_full() {
        let (data, mut state, run) = setup();
        let candy = give(&mut state, &data, "ITEM_RARE_CANDY", 3);
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, candy);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(state.party[0].level, 9);
        assert_eq!(lines(&team)[0], "CHARMANDER was elevated to Lv. 9.");
        // Fill the moves, then a level that teaches a move asks which to forget.
        state.party[0].moves = [data.ids["MOVE_SCRATCH"], data.ids["MOVE_GROWL"], data.ids["MOVE_TACKLE"], data.ids["MOVE_LEER"]];
        state.party[0].level = 12;
        state.party[0].experience = data.experience[data.species[&state.party[0].species].growth][12];
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, candy);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(state.party[0].level, 13);
        let said = lines(&team);
        assert!(said.iter().any(|l| l.contains("is trying to learn")), "{said:?}");
        // The lines go by with A, then the question; A on a slot forgets it.
        while team.note.is_some() {
            press(&mut team, Press::Confirm, &mut state, &data, &run);
        }
        assert!(matches!(team.mode, Mode::Teach(..)), "{:?}", team.mode);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert!(lines(&team).iter().any(|l| l.contains("learned")));
    }

    /// Out of battle too: a RARE CANDY's "Forget which move?" refuses an HM's move and keeps the question; the next slot forgets.
    #[test]
    fn a_rare_candy_s_question_never_forgets_an_hm_move() {
        let (data, mut state, run) = setup();
        let candy = give(&mut state, &data, "ITEM_RARE_CANDY", 3);
        state.party[0].moves = [data.ids["MOVE_CUT"], data.ids["MOVE_GROWL"], data.ids["MOVE_TACKLE"], data.ids["MOVE_LEER"]];
        state.party[0].level = 12;
        state.party[0].experience = data.experience[data.species[&state.party[0].species].growth][12];
        let before = state.party[0].moves;
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, candy);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        while team.note.is_some() {
            press(&mut team, Press::Confirm, &mut state, &data, &run);
        }
        assert!(matches!(team.mode, Mode::Teach(_, 0)), "{:?}", team.mode);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["HM moves can't be
forgotten now.".to_string()]);
        dismiss(&mut team, &mut state, &data, &run);
        assert!(matches!(team.mode, Mode::Teach(_, 0)), "the question is still open: {:?}", team.mode);
        assert_eq!(state.party[0].moves, before, "CUT stays");
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert!(lines(&team).iter().any(|l| l.contains("learned")));
        assert_eq!(state.party[0].moves[0], data.ids["MOVE_CUT"]);
    }

    #[test]
    fn a_sacred_ash_asks_no_one_and_revives_all() {
        let (data, mut state, run) = setup();
        let ash = give(&mut state, &data, "ITEM_SACRED_ASH", 1);
        state.party[0].hp = 0;
        state.party[1].hp = 0;
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, ash);
        assert!(state.party.iter().all(|m| m.hp == m.stats[0]));
        assert_eq!(lines(&team).len(), 2);
        assert!(!state.bag.has(&data, ash, 1));
        while team.open {
            press(&mut team, Press::Confirm, &mut state, &data, &run);
        }
    }

    #[test]
    fn a_stone_evolves_who_it_evolves_and_is_kept_for_who_it_does_not() {
        let (data, mut state, run) = setup();
        let stone = give(&mut state, &data, "ITEM_FIRE_STONE", 1);
        let mut rng = firered_native_prototype::core::Rng { state: 3, calls: 0 };
        let vul = Pokemon::create(&data, &mut rng, data.ids["SPECIES_VULPIX"], 20, 15, Some(1), firered_native_prototype::core::OtId::Player, 1).unwrap();
        state.party.push(vul);
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, stone);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["It won't have any effect.".to_string()]);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        begin(&mut team, &mut state, &data, stone);
        team.cursor = 2;
        let then = press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(then, Then::Evolve(2, data.ids["SPECIES_NINETALES"]));
        assert!(!state.bag.has(&data, stone, 1));
    }

    fn geodude(data: &Data, state: &mut State) -> usize {
        let mut rng = firered_native_prototype::core::Rng { state: 5, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids["SPECIES_GEODUDE"], 20, 15, Some(9), firered_native_prototype::core::OtId::Player, 1).unwrap();
        m.moves = [data.ids["MOVE_TACKLE"], 0, 0, 0];
        m.friendship = 70;
        state.party.push(m);
        state.party.len() - 1
    }
    fn teach(team: &mut Team, state: &mut State, data: &Data, run: &Runnable, item: u16, slot: usize) {
        begin(team, state, data, item);
        team.cursor = slot;
        press(team, Press::Confirm, state, data, run);
    }
    fn dismiss(team: &mut Team, state: &mut State, data: &Data, run: &Runnable) {
        while team.note.is_some() {
            press(team, Press::Confirm, state, data, run);
        }
    }

    /// TM39 (Brock's) taught to a GEODUDE with a free slot: the move is learned with its PP, friendship rises, the TM is
    /// used up, and FireRed's line is said.
    #[test]
    fn a_tm_is_learned_into_a_free_slot_and_used_up() {
        let (data, mut state, run) = setup();
        state.rules = Some(firered_native_prototype::core::Rules::firered());
        let tm = give(&mut state, &data, "ITEM_TM39", 2);
        let slot = geodude(&data, &mut state);
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, slot);
        assert_eq!(lines(&team), vec!["GEODUDE learned ROCK TOMB!".to_string()]);
        let m = &state.party[slot];
        assert_eq!((m.moves[1], m.friendship), (data.ids["MOVE_ROCK_TOMB"], 71));
        assert!(state.bag.has(&data, tm, 1) && !state.bag.has(&data, tm, 2), "one TM39 left");
        dismiss(&mut team, &mut state, &data, &run);
        assert!(!team.open);
    }

    /// AUDIO-CENSUS must-fix 15: from the Bag, a RARE CANDY's level plays the level-up fanfare as the item is used (party_menu.c 5055, PlayFanfareByFanfareNum(FANFARE_LEVEL_UP)),
    /// and a move learned (a TM into a free slot, or in place of another) plays it when the line is up (Task_DoLearnedMoveFanfareAfterText, 4827). A refusal plays nothing.
    #[test]
    fn a_level_and_a_learned_move_from_the_bag_play_the_level_up_fanfare() {
        use super::super::sound_device::take_asked_here;
        let (data, mut state, run) = setup();
        state.rules = Some(firered_native_prototype::core::Rules::firered());
        let candy = give(&mut state, &data, "ITEM_RARE_CANDY", 3);
        let mut team = Team::default();
        let _ = take_asked_here();
        begin(&mut team, &mut state, &data, candy);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(state.party[0].level, 9);
        assert!(take_asked_here().contains(&"level.up"), "the candy's level: the fanfare");
        let tm = give(&mut state, &data, "ITEM_TM39", 2);
        let slot = geodude(&data, &mut state);
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, slot);
        assert!(lines(&team)[0].contains("learned"));
        // The fanfare is for after the line is up (ui_cries::learned_fanfare): the flow only marks it pending, and plays nothing itself.
        assert!(team.fanfare_pending && !take_asked_here().contains(&"level.up"), "a TM learned: the fanfare waits for its line");
        // A pokemon that cannot learn it: the refusal, no fanfare.
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, 0);
        let said = lines(&team);
        if !said.iter().any(|l| l.contains("learned")) {
            assert!(!take_asked_here().contains(&"level.up"), "a refusal plays no fanfare: {said:?}");
        }
    }

    /// TMS NOT USED UP (the Modern rows): under Modern's rule the same lesson leaves both TM39 in the bag; the row OFF alone uses it up; an HM
    /// is kept either way.
    #[test]
    pub(crate) fn a_tm_stays_in_the_bag_under_the_modern_rule() {
        let (data, mut state, run) = setup();
        let tm = give(&mut state, &data, "ITEM_TM39", 2);
        assert!(state.rules().tms_kept());
        let slot = geodude(&data, &mut state);
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, slot);
        assert_eq!(lines(&team), vec!["GEODUDE learned ROCK TOMB!".to_string()]);
        assert!(state.bag.has(&data, tm, 2), "both TM39 kept");
        // The row OFF on its own: used up.
        state.rules = Some(firered_native_prototype::core::Rules { tms_kept: Some(false), ..firered_native_prototype::core::Rules::modern() });
        let slot = {
            state.party[slot].moves[1] = 0;
            slot
        };
        dismiss(&mut team, &mut state, &data, &run);
        teach(&mut team, &mut state, &data, &run, tm, slot);
        assert!(state.bag.has(&data, tm, 1) && !state.bag.has(&data, tm, 2), "one used up with the row OFF");
    }

    /// Not compatible, and already known: FireRed's words, the TM kept.
    #[test]
    fn a_tm_a_kind_cannot_learn_or_knows_says_so_and_is_kept() {
        let (data, mut state, run) = setup();
        let tm = give(&mut state, &data, "ITEM_TM39", 1);
        // PIDGEY (slot 1) cannot learn ROCK TOMB.
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, 1);
        assert_eq!(lines(&team), vec!["PIDGEY and ROCK TOMB are not compatible.".to_string(), "ROCK TOMB can't be learned.".to_string()]);
        assert!(state.bag.has(&data, tm, 1));
        dismiss(&mut team, &mut state, &data, &run);
        let slot = geodude(&data, &mut state);
        state.party[slot].moves[1] = data.ids["MOVE_ROCK_TOMB"];
        teach(&mut team, &mut state, &data, &run, tm, slot);
        assert_eq!(lines(&team), vec!["GEODUDE already knows ROCK TOMB.".to_string()]);
        assert!(state.bag.has(&data, tm, 1));
    }

    /// Four moves: the question, YES, which move, never an HM's, then "forgot" and "learned"; a TM is gone and the old
    /// move can be remembered (learn::answer).
    #[test]
    fn with_four_moves_it_asks_which_to_forget_and_an_hm_move_is_never_forgotten() {
        let (data, mut state, run) = setup();
        state.rules = Some(firered_native_prototype::core::Rules::firered());
        let tm = give(&mut state, &data, "ITEM_TM39", 1);
        let slot = geodude(&data, &mut state);
        state.party[slot].moves = [data.ids["MOVE_TACKLE"], data.ids["MOVE_CUT"], data.ids["MOVE_DEFENSE_CURL"], data.ids["MOVE_ROCK_THROW"]];
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, tm, slot);
        let said = lines(&team);
        assert_eq!(said[0], "GEODUDE wants to learn the move ROCK TOMB.");
        dismiss(&mut team, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachAsk(true));
        // YES: "Which move should be forgotten?", then the four moves.
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["Which move should be forgotten?".to_string()]);
        dismiss(&mut team, &mut state, &data, &run);
        assert!(matches!(team.mode, Mode::Teach(_, 0)));
        // The second is CUT, an HM's: refused, and the picker is back.
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["HM moves can't be forgotten now.".to_string()]);
        dismiss(&mut team, &mut state, &data, &run);
        assert!(matches!(team.mode, Mode::Teach(_, 1)));
        // The third: forgotten, with FireRed's lines.
        press(&mut team, Press::Down, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        let said = lines(&team);
        assert!(said.iter().any(|l| l == "GEODUDE forgot how to use DEFENSE CURL."), "{said:?}");
        assert_eq!(said.last().unwrap(), "GEODUDE learned ROCK TOMB!");
        assert_eq!(state.party[slot].moves[2], data.ids["MOVE_ROCK_TOMB"]);
        assert!(!state.bag.has(&data, tm, 1), "the TM is used up");
    }

    /// An HM is not used up; "Stop trying to teach?" and NO asks again, YES says it was not learned.
    #[test]
    fn an_hm_is_kept_and_stopping_says_the_move_was_not_learned() {
        let (data, mut state, run) = setup();
        let hm = give(&mut state, &data, "ITEM_HM04", 1);
        let slot = geodude(&data, &mut state);
        let mut team = Team::default();
        teach(&mut team, &mut state, &data, &run, hm, slot);
        assert_eq!(lines(&team), vec!["GEODUDE learned STRENGTH!".to_string()]);
        assert!(state.bag.has(&data, hm, 1), "an HM is not used up");
        dismiss(&mut team, &mut state, &data, &run);
        // Four moves, then NO and "Stop trying to teach?": NO asks again; YES: not learned.
        let tm = give(&mut state, &data, "ITEM_TM39", 1);
        state.party[slot].moves = [data.ids["MOVE_TACKLE"], data.ids["MOVE_DEFENSE_CURL"], data.ids["MOVE_ROCK_THROW"], data.ids["MOVE_MUD_SPORT"]];
        teach(&mut team, &mut state, &data, &run, tm, slot);
        dismiss(&mut team, &mut state, &data, &run);
        press(&mut team, Press::Down, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachAsk(true), "side by side: down does nothing");
        press(&mut team, Press::Right, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachAsk(false));
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachStop(true));
        press(&mut team, Press::Right, &mut state, &data, &run);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachAsk(true), "NO: the question again");
        dismiss(&mut team, &mut state, &data, &run);
        press(&mut team, Press::Back, &mut state, &data, &run);
        assert_eq!(team.mode, Mode::TeachStop(true));
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["GEODUDE did not learn the move ROCK TOMB.".to_string()]);
        assert!(state.bag.has(&data, tm, 1) && state.party[slot].moves[0] == data.ids["MOVE_TACKLE"]);
    }
    /// A move tutor's lesson (the Celadon SOFTBOILED tutor: tutor number 9), through the chooser the script opens: a kind that is not
    /// on the tutor's list (PIDGEY) and one that knows the move are told so and the screen closes with the script's answer FALSE; a CHANSEY
    /// learns it into a free slot with no friendship change and no item used, the answer is TRUE and the screen closes. A four-move
    /// Pokemon takes the TM's question (shared code); a cancel leaves FALSE.
    #[test]
    fn a_move_tutor_teaches_his_move_to_a_kind_on_his_list_and_answers_true() {
        let (data, mut state, run) = setup();
        let soft_boiled = data.ids["MOVE_SOFT_BOILED"];
        assert_eq!(data.tutor_move(9), Some(soft_boiled));
        let mut rng = firered_native_prototype::core::Rng { state: 5, calls: 0 };
        let mut chansey = Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHANSEY"], 5, 15, Some(9), firered_native_prototype::core::OtId::Player, 1).unwrap();
        chansey.moves = [data.ids["MOVE_POUND"], 0, 0, 0];
        chansey.friendship = 70;
        state.party.push(chansey);
        let slot = state.party.len() - 1;
        assert!(data.can_learn_tutor(data.ids["SPECIES_CHANSEY"], 9) && !data.can_learn_tutor(data.ids["SPECIES_PIDGEY"], 9));
        let open = |team: &mut Team, state: &mut State, cursor: usize| {
            state.events.var_set(0x800d, 0).unwrap();
            team.open_for_tutor(9);
            team.cursor = cursor;
        };
        // PIDGEY (slot 1) is not on his list: FireRed's words, the screen closes, FALSE.
        let mut team = Team::default();
        open(&mut team, &mut state, 1);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Stay);
        assert_eq!(lines(&team), vec!["PIDGEY and SOFTBOILED are not compatible.".to_string(), "SOFTBOILED can't be learned.".to_string()]);
        let mut left = Then::Stay;
        while team.open {
            left = press(&mut team, Press::Confirm, &mut state, &data, &run);
        }
        assert_eq!((left, state.events.var_get(0x800d).unwrap(), team.tutor), (Then::Left, 0, None));
        // B at the chooser: nothing taught, FALSE, and SLOT_CANCEL in VAR_0x8004 (HandleChooseMonCancel).
        open(&mut team, &mut state, slot);
        state.events.var_set(0x8004, 0).unwrap();
        assert_eq!(press(&mut team, Press::Back, &mut state, &data, &run), Then::Left);
        assert_eq!(state.events.var_get(0x800d).unwrap(), 0);
        assert_eq!(state.events.var_get(0x8004).unwrap(), crate::team_screen::CHOOSE_CANCEL);
        // CHANSEY learns it: no friendship change, the answer TRUE, the screen closes after the line.
        open(&mut team, &mut state, slot);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["CHANSEY learned SOFTBOILED!".to_string()]);
        assert_eq!((state.party[slot].moves[1], state.party[slot].friendship, state.events.var_get(0x800d).unwrap()), (soft_boiled, 70, 1));
        dismiss(&mut team, &mut state, &data, &run);
        assert!(!team.open && team.tutor.is_none() && team.item.is_none());
        // Knowing it already: FireRed's line, FALSE.
        open(&mut team, &mut state, slot);
        press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(lines(&team), vec!["CHANSEY already knows SOFTBOILED.".to_string()]);
        assert_eq!(state.events.var_get(0x800d).unwrap(), 0);
    }

    /// A Pokemon of `kind` in `form`, as a trade or an egg-less gift makes it (FV-1), at `level`.
    fn form_mon(data: &Data, kind: &str, form: u8, level: u8) -> Pokemon {
        let mut rng = firered_native_prototype::core::Rng { state: 11, calls: 0 };
        let mut m = Pokemon::create_form(data, &mut rng, data.ids[kind], form, level, 15, Some(0x2222), firered_native_prototype::core::OtId::Player, 1).unwrap();
        m.hp = m.stats[0];
        m
    }
    /// What the evolution scene does when it ends (evolution_screen.rs): the Pokemon evolves in the party and the POKeDEX sees it.
    fn evolve_as_the_scene_does(data: &Data, state: &mut State, slot: usize, into: u16) {
        let mut mon = state.party[slot].clone();
        mon.evolve(data, into, &mut state.pokedex, |k| format!("K{k}")).unwrap();
        state.party[slot] = mon;
    }

    /// FV-7, V2 (real paths: the level rule the game checks after a level, a stone and the LINKING CORD through the BAG): a form
    /// is kept by each evolution. An Alolan RATTATA at level 20 becomes an Alolan RATICATE; an Alolan VULPIX with a FIRE STONE (FireRed has
    /// no ICE STONE: the Kanto form's method) an Alolan NINETALES; a Kanto PIKACHU with a THUNDER STONE a Kanto RAICHU (never an Alolan
    /// one); an Alolan GEODUDE at 25 an Alolan GRAVELER and, with the LINKING CORD, an Alolan GOLEM.
    #[test]
    fn an_evolution_keeps_the_form_and_a_kanto_kind_never_becomes_alolan() {
        use firered_native_prototype::forms::{ALOLAN, KANTO};
        let (data, mut state, run) = setup();
        let id = |n: &str| data.ids[n];
        // The level rule: RATTATA at 20.
        state.party = vec![form_mon(&data, "SPECIES_RATTATA", ALOLAN, 20)];
        assert_eq!(data.evolution_target(&state.party[0]), Some(id("SPECIES_RATICATE")));
        evolve_as_the_scene_does(&data, &mut state, 0, id("SPECIES_RATICATE"));
        assert_eq!((state.party[0].species, state.party[0].form), (id("SPECIES_RATICATE"), ALOLAN));
        assert_eq!(state.pokedex.forms_seen(id("SPECIES_RATICATE")), vec![ALOLAN]);
        assert!(state.party[0].stats[1] > 0 && data.kind_row(state.party[0].species, state.party[0].form).is_some());
        // A stone: VULPIX.
        let stone = give(&mut state, &data, "ITEM_FIRE_STONE", 1);
        state.party = vec![form_mon(&data, "SPECIES_VULPIX", ALOLAN, 20)];
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, stone);
        let then = press(&mut team, Press::Confirm, &mut state, &data, &run);
        assert_eq!(then, Then::Evolve(0, id("SPECIES_NINETALES")));
        evolve_as_the_scene_does(&data, &mut state, 0, id("SPECIES_NINETALES"));
        assert_eq!((state.party[0].species, state.party[0].form), (id("SPECIES_NINETALES"), ALOLAN));
        // A Kanto PIKACHU: RAICHU, Kanto.
        let thunder = give(&mut state, &data, "ITEM_THUNDER_STONE", 1);
        state.party = vec![form_mon(&data, "SPECIES_PIKACHU", KANTO, 20)];
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, thunder);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(0, id("SPECIES_RAICHU")));
        evolve_as_the_scene_does(&data, &mut state, 0, id("SPECIES_RAICHU"));
        assert_eq!((state.party[0].species, state.party[0].form), (id("SPECIES_RAICHU"), KANTO));
        assert!(state.pokedex.forms_seen(id("SPECIES_RAICHU")).is_empty(), "no Alolan form seen");
        // GEODUDE at 25, then the LINKING CORD.
        state.party = vec![form_mon(&data, "SPECIES_GEODUDE", ALOLAN, 25)];
        assert_eq!(data.evolution_target(&state.party[0]), Some(id("SPECIES_GRAVELER")));
        evolve_as_the_scene_does(&data, &mut state, 0, id("SPECIES_GRAVELER"));
        assert_eq!((state.party[0].species, state.party[0].form), (id("SPECIES_GRAVELER"), ALOLAN));
        let cord = give(&mut state, &data, "ITEM_LINKING_CORD", 1);
        let mut team = Team::default();
        begin(&mut team, &mut state, &data, cord);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &run), Then::Evolve(0, id("SPECIES_GOLEM")));
        evolve_as_the_scene_does(&data, &mut state, 0, id("SPECIES_GOLEM"));
        assert_eq!((state.party[0].species, state.party[0].form), (id("SPECIES_GOLEM"), ALOLAN));
        assert_eq!(state.pokedex.forms_seen(id("SPECIES_GOLEM")), vec![ALOLAN]);
    }

    /// MAIL, given from the BAG (party_menu.c TryGiveItemOrMailToSelectedMon, CB2_WriteMailToGiveMonFromBag): the Pokemon is chosen, the MAIL
    /// leaves the BAG and the Easy Chat screen opens for its slot; CANCEL puts everything back and the BAG returns; OK says "X was given the
    /// MAIL to hold."; a Pokemon holding a MAIL is told to have it removed first; over an item the two are switched on YES.
    #[test]
    fn a_mail_is_given_from_the_bag_written_and_kept_or_cancelled() {
        let (data, mut state, runnable) = setup();
        let mail = give(&mut state, &data, "ITEM_RETRO_MAIL", 1);
        let mut team = Team::default();
        begin_give(&mut team, &mut state, &data, mail);
        assert_eq!((team.mode.clone(), team.give, team.item), (Mode::UseItem, true, Some(mail)));
        // A on the first card: the mail is in its hand, the BAG has lost it, the screen is up for slot 0.
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((team.mode.clone(), state.bag.has(&data, mail, 1), state.party[0].held_item, state.party[0].mail), (Mode::MailWriting, false, mail, Some(0)));
        let job = team.mail_job.as_ref().expect("the screen is up");
        assert_eq!((job.flow.kind, job.flow.mail_slot, job.old), (firered_native_prototype::easy_chat_flow::TYPE_MAIL, Some(0), None));
        // CANCEL: everything as it was, and the BAG is back (the item flow's way out).
        assert_eq!(mail_written(&mut team, &mut state, &data, false), Then::Left);
        assert_eq!((state.bag.has(&data, mail, 1), state.party[0].held_item, state.party[0].mail, team.open), (true, 0, None, false));
        // OK: the line, and then the BAG is back with the mail gone from it.
        let mut team = Team::default();
        begin_give(&mut team, &mut state, &data, mail);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(mail_written(&mut team, &mut state, &data, true), Then::Stay);
        assert_eq!(lines(&team), vec![ml::gave_line(&data, &name_of(&data, &state.party[0]), mail, None)]);
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &runnable), Then::Left);
        assert_eq!((state.bag.has(&data, mail, 1), state.party[0].held_item, state.party[0].mail), (false, mail, Some(0)));
        // The Pokemon holds a MAIL now: another is refused with FireRed's line and nothing changes.
        let other = give(&mut state, &data, "ITEM_ORANGE_MAIL", 1);
        let mut team = Team::default();
        begin_give(&mut team, &mut state, &data, other);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(lines(&team), vec![ml::REMOVE_MAIL_FIRST_LINE.to_string()]);
        assert_eq!((state.bag.has(&data, other, 1), state.party[0].held_item), (true, mail));
        // Over an item (the second Pokemon holds a POTION): YES to the switch writes, the old item is in the BAG; CANCEL returns both.
        let potion = give(&mut state, &data, "ITEM_POTION", 1);
        state.bag.remove(&data, potion, 1);
        state.party[1].held_item = potion;
        let mut team = Team::default();
        begin_give(&mut team, &mut state, &data, other);
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(team.mode, Mode::SwitchAsk(true));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((team.mode.clone(), state.bag.has(&data, potion, 1), state.bag.has(&data, other, 1), state.party[1].held_item), (Mode::MailWriting, true, false, other));
        assert_eq!(mail_written(&mut team, &mut state, &data, false), Then::Left);
        assert_eq!((state.party[1].held_item, state.party[1].mail, state.bag.has(&data, potion, 1), state.bag.has(&data, other, 1)), (potion, None, false, true));
    }

    /// MAIL's TAKE (party_menu.c CursorCB_TakeMail, 3646-3722): "Send the removed MAIL to your PC?" YES sends it to the MAILBOX ("The MAIL was sent
    /// to your PC."), with that full "Your PC's MAILBOX is full."; NO asks "If the MAIL is removed, the message will be lost. Okay?": YES puts the
    /// item in the BAG ("MAIL was taken from the POKéMON."), NO leaves it. The card's list is back after each.
    #[test]
    fn mail_is_taken_to_the_pc_or_back_to_the_bag() {
        let (data, mut state, runnable) = setup();
        let item = give(&mut state, &data, "ITEM_RETRO_MAIL", 3);
        for slot in 0..2 {
            state.bag.remove(&data, item, 1);
            ml::give_mail_to_mon(&data, &mut state, slot, item).unwrap();
            state.mails[slot].words[0] = 5 + slot as u16;
        }
        let mut team = Team::default();
        mail_take_begin(&mut team, &mut state, &data, 0);
        assert_eq!((lines(&team), team.after_note.clone()), (vec![ml::SEND_TO_PC_LINE.to_string()], Some(Mode::MailSend(true))));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(team.mode, Mode::MailSend(true));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(lines(&team), vec![ml::SENT_TO_PC_LINE.to_string()]);
        assert_eq!((state.party[0].held_item, state.party[0].mail, ml::at(&state, 6).words[0]), (0, None, 5));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &runnable), Then::Stay);
        assert_eq!((team.mode.clone(), team.item, team.mail_take), (Mode::List, None, false), "the card's list is back");
        // The MAILBOX full: the line says so and the mail stays.
        for i in 7..ml::COUNT {
            state.mails[i].item_id = item;
        }
        mail_take_begin(&mut team, &mut state, &data, 1);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((lines(&team), state.party[1].held_item), (vec![ml::MAILBOX_FULL_LINE.to_string()], item));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        // NO (B), then NO: nothing changes; NO, then YES: the item is in the BAG and the message is gone.
        mail_take_begin(&mut team, &mut state, &data, 1);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Back, &mut state, &data, &runnable);
        assert_eq!((lines(&team), team.after_note.clone()), (vec![ml::MESSAGE_LOST_LINE.to_string()], Some(Mode::MailLose(true))));
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Right, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((state.party[1].held_item, state.party[1].mail.is_some(), team.mode.clone()), (item, true, Mode::List));
        mail_take_begin(&mut team, &mut state, &data, 1);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Back, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((lines(&team), state.party[1].held_item, state.party[1].mail, state.bag.has(&data, item, 2)), (vec![ml::TAKEN_LINE.to_string()], 0, None, true));
        assert_eq!(ml::at(&state, 1).item_id, 0, "the message is gone");
    }

    /// The MAILBOX's GIVE (party_menu.c TryGiveMailToSelectedMon 5604-5627): a Pokemon holding nothing is given the mail with its words and
    /// the MAILBOX's slot is free; one holding an item is told it cannot hold MAIL; the chooser ends with the list back.
    #[test]
    fn a_mailbox_mail_is_given_to_a_pokemon_holding_nothing() {
        let (data, mut state, runnable) = setup();
        let item = data.ids["ITEM_RETRO_MAIL"];
        state.mails = vec![ml::Mail::default(); ml::COUNT];
        state.mails[6] = ml::Mail { words: [3; ml::WORDS], player_name: "BLUE".into(), trainer_id: 1, species: 4, item_id: item };
        state.party[0].held_item = data.ids["ITEM_POTION"];
        let mut team = Team::default();
        team.open_for_item(item);
        team.give = true;
        team.pc_mail = Some(6);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!((lines(&team), state.mails[6].item_id), (vec![ml::HOLDING_ITEM_LINE.to_string()], item));
        // the line read, the screen closes (Task_UpdateHeldItemSpriteAndClosePartyMenu) and the MAILBOX's list is back; it is asked again
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &runnable), Then::Left);
        team.open_for_item(item);
        team.give = true;
        team.pc_mail = Some(6);
        press(&mut team, Press::Down, &mut state, &data, &runnable);
        press(&mut team, Press::Confirm, &mut state, &data, &runnable);
        assert_eq!(lines(&team), vec![ml::TRANSFERRED_LINE.to_string()]);
        assert_eq!((state.party[1].held_item, state.party[1].mail), (item, Some(0)));
        assert_eq!((ml::at(&state, 0).words[0], ml::at(&state, 0).player_name.as_str(), state.mails[6].item_id), (3, "BLUE", 0));
        assert_eq!(press(&mut team, Press::Confirm, &mut state, &data, &runnable), Then::Left);
        assert!(team.pc_mail.is_none() && !team.open);
    }
}
