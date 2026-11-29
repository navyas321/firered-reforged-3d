//! New moves on level-up (BL-2967; team design C5, decision D-57). The rules only: what each new level
//! teaches, the player's answer to "Forget which move?", and the moves owed for later. The battle screen
//! asks the question and shows the lines.
//!
//! - At each new level the kind's level-up moves for that level are offered, in learnset order. With a
//!   free slot the move is learned; with four moves the player is asked which one to forget, or not to
//!   learn it (the question is asked by the caller; see [`answer`]).
//! - A move the battles can't run yet is not learned. It is remembered on the Pokémon (move and level
//!   due, the save's optional `owed_moves`) and said once: "X can't learn Y in this version yet. It will
//!   be offered later." Once a version runs it, it is offered at the next level-up, before that level's
//!   own moves, in the order the owed moves were due.
use crate::core::{Data, Pokemon};

/// What one move does at a level-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Learned into a free slot: "X learned Y!".
    Learned { move_id: u16, slot: usize },
    /// Four moves already: ask "Forget which move?" (with "Do not learn"); see [`answer`].
    Ask { move_id: u16 },
    /// The battles can't run it yet: remembered for later. `first` is the first time this Pokémon is
    /// owed this move (the line is shown only then).
    Owed { move_id: u16, first: bool },
}

/// The moves the kind learns at levels after `from` up to its level now, as `(level, move)` in learnset
/// order, without those it already knows.
pub fn new_moves(data: &Data, mon: &Pokemon, from: u8) -> Vec<(u16, u16)> {
    let Some(info) = data.species.get(&mon.species) else { return Vec::new() };
    info.learnset
        .iter()
        .filter(|&&[level, m]| level > u16::from(from) && level <= u16::from(mon.level) && m != 0 && !mon.moves.contains(&m))
        .map(|&[level, m]| (level, m))
        .collect()
}

/// The level-up moves a Pokemon passed while a version that taught none (0.4.0) levelled it: those of its
/// kind learned above the highest learn level among the level-up moves it knows, at or below `level`, that
/// it neither knows nor is already owed, as `[move, level]` in learnset order. That version could not
/// teach a move after a Pokemon was made, so this is exact. Nothing for one that knows none of them.
pub fn missed_moves(data: &Data, species: u16, level: u8, moves: &[u16; 4], owed: &[[u16; 2]]) -> Vec<[u16; 2]> {
    let Some(info) = data.species.get(&species) else { return Vec::new() };
    let Some(highest) = info.learnset.iter().filter(|&&[_, m]| m != 0 && moves.contains(&m)).map(|&[l, _]| l).max() else {
        return Vec::new();
    };
    info.learnset
        .iter()
        .filter(|&&[l, m]| m != 0 && l > highest && l <= u16::from(level) && !moves.contains(&m) && !owed.iter().any(|&[o, _]| o == m))
        .map(|&[l, m]| [m, l])
        .collect()
}

/// Once per save from before this version: every team and PC Pokemon is owed the moves it passed
/// (`missed_moves`), offered at its next level-up like any owed move. Never runs twice, and never for a
/// game started in this version.
pub fn catch_up(data: &Data, state: &mut crate::core::State) {
    if state.moves_caught_up {
        return;
    }
    for mon in &mut state.party {
        let missed = missed_moves(data, mon.species, mon.level, &mon.moves, &mon.owed_moves);
        mon.owed_moves.extend(missed);
    }
    for mon in state.storage.boxes.iter_mut().flatten().flatten() {
        let Some(info) = data.species.get(&mon.species) else { continue };
        let table = &data.experience[info.growth];
        let level = (1..=100).take_while(|&n| table[n] <= mon.experience).last().unwrap_or(0) as u8;
        let missed = missed_moves(data, mon.species, level, &mon.moves, &mon.owed_moves);
        mon.owed_moves.extend(missed);
    }
    state.moves_caught_up = true;
}

fn full_pp(data: &Data, move_id: u16) -> Result<u8, String> {
    data.moves.get(&move_id).map(|m| m.pp).ok_or_else(|| format!("Missing move {move_id}"))
}

/// Puts `move_id` in `slot` with full PP and that slot's PP Ups cleared (pokemon.c:SetMonMoveSlot).
fn set_slot(data: &Data, mon: &mut Pokemon, slot: usize, move_id: u16) -> Result<(), String> {
    mon.pp[slot] = full_pp(data, move_id)?;
    mon.moves[slot] = move_id;
    mon.pp_bonuses &= !(3 << (2 * slot));
    Ok(())
}

/// A level-up from `from` to the Pokémon's level now: first the owed moves the battles now run, in the
/// order they were due, then the new moves of each level. Learned and owed moves are applied to `mon`;
/// `Ask` steps are left for the caller to put to the player, in order, through [`answer`]. Once a move
/// has to be asked, every later one is asked too (the free slots are gone).
pub fn level_up(data: &Data, mon: &mut Pokemon, from: u8, runnable: impl Fn(u16) -> bool) -> Result<Vec<Step>, String> {
    if mon.level <= from {
        return Ok(Vec::new());
    }
    let mut offer: Vec<(u16, u16)> = Vec::new();
    // Owed moves the battles can now run leave the list and are offered first.
    let mut still_owed = Vec::new();
    for [m, level] in std::mem::take(&mut mon.owed_moves) {
        if runnable(m) {
            offer.push((level, m));
        } else {
            still_owed.push([m, level]);
        }
    }
    mon.owed_moves = still_owed;
    offer.extend(new_moves(data, mon, from));
    let mut steps = Vec::new();
    let mut asking = false;
    for (level, m) in offer {
        if mon.moves.contains(&m) || steps.iter().any(|s| matches!(s, Step::Ask { move_id } if *move_id == m)) {
            continue;
        }
        if !runnable(m) {
            let first = !mon.owed_moves.iter().any(|&[o, _]| o == m);
            if first {
                mon.owed_moves.push([m, level]);
            }
            steps.push(Step::Owed { move_id: m, first });
            continue;
        }
        match mon.moves.iter().position(|&x| x == 0).filter(|_| !asking) {
            Some(slot) => {
                set_slot(data, mon, slot, m)?;
                steps.push(Step::Learned { move_id: m, slot });
            }
            None => {
                asking = true;
                steps.push(Step::Ask { move_id: m });
            }
        }
    }
    Ok(steps)
}

/// The player's answer to "Forget which move?" for `move_id`: `Some(slot)` forgets that slot's move and
/// learns `move_id` in its place (returns the forgotten move); `None` is "Do not learn".
pub fn answer(data: &Data, mon: &mut Pokemon, move_id: u16, forget: Option<usize>) -> Result<Option<u16>, String> {
    let Some(slot) = forget else { return Ok(None) };
    let old = *mon.moves.get(slot).ok_or("No such move slot")?;
    if old == 0 {
        return Err("That move slot is empty".into());
    }
    set_slot(data, mon, slot, move_id)?;
    Ok(Some(old))
}

/// A move as battle text shows it: MOVE_THUNDER_WAVE -> "THUNDER WAVE".
pub fn move_label(data: &Data, move_id: u16) -> String {
    data.ids
        .iter()
        .find(|(k, v)| **v == move_id && k.starts_with("MOVE_"))
        .map_or_else(|| format!("#{move_id}"), |(k, _)| k.trim_start_matches("MOVE_").replace('_', " "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{OtId, Rng};

    fn data() -> Data {
        Data::source()
    }

    fn mv(d: &Data, name: &str) -> u16 {
        d.ids[name]
    }

    /// A Pokémon of `kind` at `level`, as the wild ones are made.
    fn mon(d: &Data, kind: &str, level: u8) -> Pokemon {
        let mut rng = Rng { state: 7, calls: 0 };
        Pokemon::create(d, &mut rng, d.ids[kind], level, 0, Some(0), OtId::Player, 1).expect("mon")
    }

    #[test]
    fn a_pokemon_that_grew_in_0_4_0_is_owed_the_moves_it_passed_once() {
        let d = data();
        let (ember, claw) = (mv(&d, "MOVE_EMBER"), mv(&d, "MOVE_METAL_CLAW"));
        // A 0.4.0 save: a level 14 Charmander that still knows only SCRATCH and GROWL.
        let mut state = crate::core::State::new(&d, 1, 1);
        assert!(state.moves_caught_up, "a new game needs no catch-up");
        state.moves_caught_up = false;
        let mut grown = mon(&d, "SPECIES_CHARMANDER", 14);
        grown.moves = [mv(&d, "MOVE_SCRATCH"), mv(&d, "MOVE_GROWL"), 0, 0];
        // A wild one made at 14 knows its moves up to 14: nothing missed.
        let wild = mon(&d, "SPECIES_CHARMANDER", 14);
        assert!(wild.moves.contains(&ember) && wild.moves.contains(&claw));
        state.party = vec![grown, wild];
        catch_up(&d, &mut state);
        assert_eq!(state.party[0].owed_moves, vec![[ember, 7], [claw, 13]], "in learnset order");
        assert!(state.party[1].owed_moves.is_empty());
        assert!(state.moves_caught_up);
        // A second load adds nothing.
        catch_up(&d, &mut state);
        assert_eq!(state.party[0].owed_moves.len(), 2);
        // The next level-up offers them, then the new level's move.
        let m = &mut state.party[0];
        m.level = 15;
        let steps = level_up(&d, m, 14, |_| true).unwrap();
        assert_eq!(&steps[..2], &[Step::Learned { move_id: ember, slot: 2 }, Step::Learned { move_id: claw, slot: 3 }]);
        assert!(m.owed_moves.is_empty());
        // One that knows none of its kind's level-up moves is left alone.
        let mut odd = mon(&d, "SPECIES_CHARMANDER", 14);
        odd.moves = [mv(&d, "MOVE_TACKLE"), 0, 0, 0];
        assert!(missed_moves(&d, odd.species, odd.level, &odd.moves, &odd.owed_moves).is_empty());
    }

    #[test]
    fn a_new_level_teaches_its_move_into_a_free_slot_with_full_pp() {
        let d = data();
        // Bulbasaur: TACKLE, GROWL at 1, LEECH SEED at 7.
        let mut b = mon(&d, "SPECIES_BULBASAUR", 6);
        assert_eq!(b.moves[2], 0);
        b.level = 7;
        let steps = level_up(&d, &mut b, 6, |_| true).unwrap();
        let seed = mv(&d, "MOVE_LEECH_SEED");
        assert_eq!(steps, vec![Step::Learned { move_id: seed, slot: 2 }]);
        assert_eq!(b.moves[2], seed);
        assert_eq!(b.pp[2], d.moves[&seed].pp);
        // No level gained, nothing offered; a level with no move teaches nothing.
        assert!(level_up(&d, &mut b, 7, |_| true).unwrap().is_empty());
        b.level = 8;
        assert!(level_up(&d, &mut b, 7, |_| true).unwrap().is_empty());
    }

    #[test]
    fn with_four_moves_the_player_is_asked_and_the_answer_forgets_or_keeps() {
        let d = data();
        let mut b = mon(&d, "SPECIES_BULBASAUR", 10);
        b.moves = [mv(&d, "MOVE_TACKLE"), mv(&d, "MOVE_GROWL"), mv(&d, "MOVE_LEECH_SEED"), mv(&d, "MOVE_VINE_WHIP")];
        b.pp_bonuses = 0b11_11_11_11;
        let before = b.clone();
        // Bulbasaur learns POISON POWDER and SLEEP POWDER at 15.
        b.level = 15;
        let steps = level_up(&d, &mut b, 14, |_| true).unwrap();
        let (pp, sp) = (mv(&d, "MOVE_POISON_POWDER"), mv(&d, "MOVE_SLEEP_POWDER"));
        assert_eq!(steps, vec![Step::Ask { move_id: pp }, Step::Ask { move_id: sp }]);
        assert_eq!(b.moves, before.moves, "asking changes nothing by itself");
        // "Do not learn": nothing changes.
        assert_eq!(answer(&d, &mut b, pp, None).unwrap(), None);
        assert_eq!(b.moves, before.moves);
        // Forget GROWL (slot 1) for SLEEP POWDER: full PP, that slot's PP Ups cleared, the others kept.
        assert_eq!(answer(&d, &mut b, sp, Some(1)).unwrap(), Some(mv(&d, "MOVE_GROWL")));
        assert_eq!(b.moves[1], sp);
        assert_eq!(b.pp[1], d.moves[&sp].pp);
        assert_eq!(b.pp_bonuses, 0b11_11_00_11);
        assert!(answer(&d, &mut b, sp, Some(4)).is_err());
    }

    #[test]
    fn a_move_the_battles_cant_run_is_owed_once_and_offered_when_they_can() {
        let d = data();
        let mut b = mon(&d, "SPECIES_BULBASAUR", 6);
        let seed = mv(&d, "MOVE_LEECH_SEED");
        let not_seed = |m: u16| m != seed;
        b.level = 7;
        assert_eq!(level_up(&d, &mut b, 6, not_seed).unwrap(), vec![Step::Owed { move_id: seed, first: true }]);
        assert_eq!(b.owed_moves, vec![[seed, 7]]);
        assert_eq!(b.moves[2], 0, "an owed move is not stored");
        // The next level-up in the same version: still owed, no second line, no second entry.
        b.level = 8;
        assert!(level_up(&d, &mut b, 7, not_seed).unwrap().is_empty());
        assert_eq!(b.owed_moves, vec![[seed, 7]]);
        // A version that runs it: offered at the next level-up, before that level's own moves.
        b.level = 9;
        let steps = level_up(&d, &mut b, 8, |_| true).unwrap();
        assert_eq!(steps, vec![Step::Learned { move_id: seed, slot: 2 }]);
        assert!(b.owed_moves.is_empty());
    }

    #[test]
    fn several_owed_moves_are_offered_in_the_order_they_were_due() {
        let d = data();
        let mut b = mon(&d, "SPECIES_BULBASAUR", 20);
        b.moves = [mv(&d, "MOVE_TACKLE"), mv(&d, "MOVE_GROWL"), mv(&d, "MOVE_LEECH_SEED"), mv(&d, "MOVE_VINE_WHIP")];
        let (pp, sp) = (mv(&d, "MOVE_POISON_POWDER"), mv(&d, "MOVE_SLEEP_POWDER"));
        b.owed_moves = vec![[sp, 15], [pp, 15]];
        b.level = 21;
        // Both asked, in the owed order, before anything level 21 teaches.
        let steps = level_up(&d, &mut b, 20, |_| true).unwrap();
        assert_eq!(&steps[..2], &[Step::Ask { move_id: sp }, Step::Ask { move_id: pp }]);
        assert!(b.owed_moves.is_empty());
    }

    #[test]
    fn owed_moves_are_an_optional_save_field() {
        let d = data();
        let mut b = mon(&d, "SPECIES_BULBASAUR", 6);
        // None owed: the saved Pokémon has no new field at all (older versions read it unchanged).
        let plain = serde_json::to_string(&b).unwrap();
        assert!(!plain.contains("owed_moves"));
        // A Pokémon saved before the field existed loads with none owed.
        let back: Pokemon = serde_json::from_str(&plain).unwrap();
        assert!(back.owed_moves.is_empty());
        // Owed moves round-trip.
        b.owed_moves = vec![[mv(&d, "MOVE_LEECH_SEED"), 7]];
        let back: Pokemon = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back.owed_moves, b.owed_moves);
    }

    #[test]
    fn move_labels_read_as_battle_text() {
        let d = data();
        assert_eq!(move_label(&d, mv(&d, "MOVE_THUNDER_WAVE")), "THUNDER WAVE");
    }
}
