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
use firered_native_prototype::item_use as iu;
use firered_native_prototype::learn;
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

/// The screen shuts and the BAG comes back (Task_ClosePartyMenu with the bag as its exit callback).
fn leave(team: &mut Team) {
    team.open = false;
    team.just_closed = true;
    team.item = None;
    team.mode = Mode::List;
    team.note = None;
    team.pages.clear();
    team.waiting.clear();
}

/// One line is said and waits for A or B; the lines after it follow one by one.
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
    if let Some((_, mv)) = team.waiting.front().copied() {
        team.mode = Mode::Teach(mv, 0);
        return Then::Stay;
    }
    if let Some((slot, into)) = team.evolve.take() {
        leave(team);
        return Then::Evolve(slot, into);
    }
    leave(team);
    Then::Left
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
    let mon = &mut state.party[slot];
    let out = iu::apply(data, item, mon, mv, None);
    // An evolution stone: the item is used up when the scene starts (CB2_UseEvolutionStone), the scene follows the screen.
    if let Some(into) = out.evolve_into {
        // The kinds past the first 151 wait for the National POKéDEX (MonCanEvolve, party_menu.c 5318).
        let national = data.species.get(&into).map_or(0, |s| s.dex);
        if national > iu::KANTO_DEX_COUNT && !state.national_pokedex_enabled() {
            say(team, wont());
            return Then::Stay;
        }
        use_up(state, data, item);
        team.evolve = Some((slot, into));
        team.note = None;
        return finish_note(team, state, data, runnable);
    }
    use_up(state, data, item);
    let mon = &state.party[slot];
    let mut lines = Vec::new();
    if kind == iu::Kind::RaiseLevel {
        lines.push(firered_native_prototype::battle::grew_line(&name.to_uppercase(), u16::from(mon.level)));
        let from = before_level;
        let mut mon = state.party[slot].clone();
        match learn::level_up(data, &mut mon, from, |id| runnable.contains(&id)) {
            Ok(steps) => {
                let mut asks = std::collections::VecDeque::new();
                lines.extend(super::battle_screen::learn_lines(data, slot, &name, &steps, &mut asks));
                for ask in asks {
                    let mv = learn::move_label(data, ask.move_id);
                    lines.extend(super::battle_screen::learn_intro(&name, &mv));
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
    let Some(row) = iu::row(data, item) else { return Then::Stay };
    if state.party.get(slot).is_none_or(|m| m.species == 0) {
        return Then::Stay;
    }
    if iu::asks_move(row) {
        // FireRed asks which move for the items that restore or boost one move's PP; an ELIXIR (all moves) asks none.
        team.mode = Mode::UseMove(0);
        return Then::Stay;
    }
    use_plain(team, state, data, runnable, item, slot, 0)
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
    let Some((slot, mv)) = team.waiting.pop_front() else { return };
    let Some(mon) = state.party.get_mut(slot) else { return };
    let name = name_of(data, mon);
    let new = learn::move_label(data, mv);
    let mut lines = Vec::new();
    match learn::answer(data, mon, mv, choice) {
        Ok(Some(old)) => {
            let old = learn::move_label(data, old);
            lines.extend([format!("1, 2, and... ... ... Poof!"), format!("{name} forgot {old}."), "And...".to_string(), format!("{name} learned {new}!")]);
        }
        Ok(None) => lines.push(format!("{name} did not learn {new}.")),
        Err(e) => lines.push(e),
    }
    if let Some((_, next)) = team.waiting.front().copied() {
        lines.extend(super::battle_screen::learn_intro(&name, &learn::move_label(data, next)));
    }
    let _ = runnable;
    team.mode = Mode::UseItem;
    say(team, lines);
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
        (Mode::UseItem, Press::Back | Press::Close) | (Mode::UseMove(_), Press::Close) => {
            leave(team);
            return Then::Left;
        }
        (Mode::UseMove(c), Press::Up) => team.mode = Mode::UseMove(step(c, moves, true)),
        (Mode::UseMove(c), Press::Down) => team.mode = Mode::UseMove(step(c, moves, false)),
        (Mode::UseMove(c), Press::Confirm) => return choose_move(team, state, data, runnable, c),
        (Mode::UseMove(_), Press::Back) => team.mode = Mode::UseItem,
        (Mode::Teach(mv, c), Press::Up) => team.mode = Mode::Teach(mv, step(c, 4, true)),
        (Mode::Teach(mv, c), Press::Down) => team.mode = Mode::Teach(mv, step(c, 4, false)),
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
mod tests {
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
        assert_eq!(lines(&team)[0], "CHARMANDER grew to
LV. 9!");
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
}
