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
    // MA-W (MM-13): the rules' list (Let's Go's for kinds 1 to 151 under MODERN BATTLES, else FireRed's).
    data.level_up_moves_of(mon.species, mon.form)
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

/// GiveMoveToMon (pokemon.c GiveMoveToBoxMon): the move into the first free slot with its full PP; None when the four slots
/// are taken (MON_HAS_MAX_MOVES). The one place a move is given: a level-up (`level_up`) and a TM or HM (the TM CASE) both
/// come here.
pub fn give_move(data: &Data, mon: &mut Pokemon, move_id: u16) -> Result<Option<usize>, String> {
    let Some(slot) = mon.moves.iter().position(|&x| x == 0) else { return Ok(None) };
    set_slot(data, mon, slot, move_id)?;
    Ok(Some(slot))
}

/// DeleteFirstMoveAndGiveMoveToMon (pokemon.c 2320): with four moves, the first goes, the other three move up one place with their
/// PP, the PP Ups shift down with them (`ppBonuses >>= 2`), and `move_id` takes the last place at its own PP. The move that went is
/// remembered as forgotten (REMEMBER MOVES). The Day Care teaches this way (daycare.c ApplyDaycareExperience): it never asks.
pub fn give_move_replacing_first(data: &Data, mon: &mut Pokemon, move_id: u16) -> Result<(), String> {
    let pp = full_pp(data, move_id)?;
    let old = mon.moves[0];
    for i in 0..3 {
        mon.moves[i] = mon.moves[i + 1];
        mon.pp[i] = mon.pp[i + 1];
    }
    mon.pp_bonuses >>= 2;
    mon.moves[3] = move_id;
    mon.pp[3] = pp;
    if old != 0 && !mon.forgotten.contains(&old) {
        mon.forgotten.push(old);
    }
    mon.forgotten.retain(|&m| m != move_id);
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
        match if asking { None } else { give_move(data, mon, m)? } {
            Some(slot) => steps.push(Step::Learned { move_id: m, slot }),
            None => {
                asking = true;
                steps.push(Step::Ask { move_id: m });
            }
        }
    }
    Ok(steps)
}

/// gText_PokeSum_HmMovesCantBeForgotten: what every "Forget which move?" says when the move picked is an HM's. Only the
/// MOVE DELETER (`forget`) takes an HM move away.
pub const HM_MOVE_CANT_BE_FORGOTTEN: &str = "HM moves can't be
forgotten now.";

/// The one check every "Forget which move?" shares (level-up in a battle, after an evolution, a TM or HM from the BAG, the
/// MOVE REMINDER): the line to say when the move in `slot` is an HM's, else None.
pub fn forget_refusal(data: &Data, mon: &Pokemon, slot: usize) -> Option<&'static str> {
    let old = mon.moves.get(slot).copied().filter(|&m| m != 0)?;
    crate::tm_case::is_hm_move(data, old).then_some(HM_MOVE_CANT_BE_FORGOTTEN)
}

/// The player's answer to "Forget which move?" for `move_id`: `Some(slot)` forgets that slot's move and
/// learns `move_id` in its place (returns the forgotten move); `None` is "Do not learn".
pub fn answer(data: &Data, mon: &mut Pokemon, move_id: u16, forget: Option<usize>) -> Result<Option<u16>, String> {
    let Some(slot) = forget else { return Ok(None) };
    let old = *mon.moves.get(slot).ok_or("No such move slot")?;
    if old == 0 {
        return Err("That move slot is empty".into());
    }
    if let Some(line) = forget_refusal(data, mon, slot) {
        return Err(line.into());
    }
    set_slot(data, mon, slot, move_id)?;
    // Remembered for REMEMBER MOVES (BL-3012).
    if !mon.forgotten.contains(&old) {
        mon.forgotten.push(old);
    }
    mon.forgotten.retain(|&m| m != move_id);
    Ok(Some(old))
}

/// REMEMBER MOVES (BL-3012; design 0.6.0-growing-team section 5): the moves a Pokémon can learn again, in
/// this order, each once and none it knows now: its kind's level-up moves at or below its level, the moves
/// it has forgotten, and its owed moves (D-57).
pub fn rememberable(data: &Data, mon: &Pokemon) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    // MA-W (section 4): the rules' list, so a Modern move due at a level already passed is offered here.
    let learnset = data.level_up_moves_of(mon.species, mon.form);
    let candidates = learnset
        .iter()
        .filter(|[level, _]| *level <= u16::from(mon.level))
        .map(|[_, m]| *m)
        .chain(mon.forgotten.iter().copied())
        .chain(mon.owed_moves.iter().map(|[m, _]| *m));
    for m in candidates {
        if m != 0 && !mon.moves.contains(&m) && !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// The Move Reminder's list (FireRed's TwoIsland_House Move Maniac, move_relearner.c GetRelearnableMoves): the kind's level-up moves at or
/// below its level that it does not know now, each once, in learnset order. Not the moves it forgot or is owed: those are MOVE MEMORY's.
pub fn relearnable(data: &Data, mon: &Pokemon) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for [level, m] in data.level_up_moves_of(mon.species, mon.form).iter() {
        if *level <= u16::from(mon.level) && *m != 0 && !mon.moves.contains(m) && !out.contains(m) {
            out.push(*m);
        }
    }
    out
}

/// Remembers `move_id`: into a free slot (`forget` None), or in place of the move in slot `forget`
/// (that one is then remembered as forgotten). An owed move learned this way is no longer owed.
pub fn remember(data: &Data, mon: &mut Pokemon, move_id: u16, forget: Option<usize>) -> Result<Option<u16>, String> {
    let old = match forget {
        None => {
            let slot = mon.moves.iter().position(|&m| m == 0).ok_or("No free move slot")?;
            set_slot(data, mon, slot, move_id)?;
            None
        }
        Some(_) => answer(data, mon, move_id, forget)?,
    };
    mon.owed_moves.retain(|&[m, _]| m != move_id);
    mon.forgotten.retain(|&m| m != move_id);
    Ok(old)
}

/// Why FireRed's Move Deleter will not take a move away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The slot holds no move.
    NoMove,
    /// "{mon} seems to know only one move..." (FuchsiaCity_House3_Text_MonOnlyKnowsOneMove): never the last move.
    OnlyMove,
}

/// FORGET A MOVE (the Move Deleter: party_menu_specials.c MoveDeleterForgetMove, FuchsiaCity_House3 scripts): the move in
/// `slot` goes, that slot's PP Ups are cleared and the later moves shift up one slot with their PP and PP Ups. A move that
/// is the Pokémon's only one stays (the script's own refusal). Any move may go, an HM move too. The move is remembered on
/// the Pokémon as forgotten, so REMEMBER A MOVE ([`remember`]) can bring it back. Returns the move that went.
pub fn forget(mon: &mut Pokemon, slot: usize) -> Result<u16, Refusal> {
    let old = mon.moves.get(slot).copied().filter(|&m| m != 0).ok_or(Refusal::NoMove)?;
    if mon.moves.iter().filter(|&&m| m != 0).count() <= 1 {
        return Err(Refusal::OnlyMove);
    }
    let (mut moves, mut pp, mut bonuses) = ([0u16; 4], [0u8; 4], 0u8);
    for (to, from) in (0..4).filter(|&s| s != slot).enumerate() {
        moves[to] = mon.moves[from];
        pp[to] = mon.pp[from];
        bonuses |= ((mon.pp_bonuses >> (2 * from)) & 3) << (2 * to);
    }
    (mon.moves, mon.pp, mon.pp_bonuses) = (moves, pp, bonuses);
    if !mon.forgotten.contains(&old) {
        mon.forgotten.push(old);
    }
    Ok(old)
}

/// `move_label` under the script runner's name for the data (gMoveNames: the imported name, else the symbol's words).
pub fn move_label_of(data: &Data, move_id: u16) -> String {
    data.text.move_name(move_id).map(str::to_string).unwrap_or_else(|| move_label(data, move_id))
}

/// A move as battle text shows it: MOVE_THUNDER_WAVE -> "THUNDER WAVE"; an added move by its own name ("U-TURN").
pub fn move_label(data: &Data, move_id: u16) -> String {
    if move_id > crate::added_moves::FIRERED_LAST {
        if let Some(name) = data.text.move_name(move_id) {
            return name.to_string();
        }
    }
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

    /// An HM's move is never forgotten to learn another (IsHMMove2 in every forget flow): the one shared check says FireRed's line for
    /// each of the seven HM moves in each slot, `answer` and `remember` (every "Forget which move?" ends in one of them) refuse and
    /// leave the moves as they were; the same slot with an ordinary move forgets as before. Only the MOVE DELETER (`forget`) may.
    #[test]
    fn an_hm_move_cannot_be_forgotten_to_learn_another() {
        let d = data();
        let mut rng = Rng { state: 1, calls: 0 };
        let id = |n: &str| d.ids[n];
        let hms = ["MOVE_CUT", "MOVE_FLY", "MOVE_SURF", "MOVE_STRENGTH", "MOVE_FLASH", "MOVE_ROCK_SMASH", "MOVE_WATERFALL"];
        for hm in hms {
            for slot in 0..4 {
                let mut b = Pokemon::create(&d, &mut rng, id("SPECIES_BULBASAUR"), 15, 31, Some(0), OtId::Player, 1).unwrap();
                b.moves = [id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_LEECH_SEED"), id("MOVE_VINE_WHIP")];
                b.moves[slot] = id(hm);
                let before = b.moves;
                assert_eq!(forget_refusal(&d, &b, slot), Some(HM_MOVE_CANT_BE_FORGOTTEN), "{hm} in slot {slot}");
                assert_eq!(answer(&d, &mut b, id("MOVE_SLEEP_POWDER"), Some(slot)), Err(HM_MOVE_CANT_BE_FORGOTTEN.to_string()), "{hm} in slot {slot}");
                assert_eq!(remember(&d, &mut b, id("MOVE_SLEEP_POWDER"), Some(slot)), Err(HM_MOVE_CANT_BE_FORGOTTEN.to_string()));
                assert_eq!(b.moves, before, "{hm} stays");
                let other = (slot + 1) % 4;
                assert_eq!(forget_refusal(&d, &b, other), None);
                // An explicit DELETE MOVE (the party's move menu, the Move Deleter) may take an HM's move.
                let mut c = b.clone();
                assert!(forget(&mut c, slot).is_ok() && !c.moves.contains(&id(hm)), "{hm} deleted from slot {slot}");
                assert!(answer(&d, &mut b, id("MOVE_SLEEP_POWDER"), Some(other)).is_ok());
            }
        }
    }

    /// REMEMBER MOVES (BL-3012): the kind's moves up to its level, a forgotten one, an owed one; learning
    /// one into a free slot, and in place of another (which is then remembered).
    #[test]
    fn remember_moves_lists_and_learns() {
        let d = data();
        let mut rng = Rng { state: 1, calls: 0 };
        let id = |n: &str| d.ids[n];
        let mut b = Pokemon::create(&d, &mut rng, id("SPECIES_BULBASAUR"), 15, 31, Some(0), OtId::Player, 1).unwrap();
        b.moves = [id("MOVE_TACKLE"), id("MOVE_GROWL"), 0, 0];
        // Bulbasaur's moves to level 15 it does not know now: LEECH SEED (7), VINE WHIP (10), POISON POWDER and
        // SLEEP POWDER (15).
        assert_eq!(rememberable(&d, &b), [id("MOVE_LEECH_SEED"), id("MOVE_VINE_WHIP"), id("MOVE_POISON_POWDER"), id("MOVE_SLEEP_POWDER")]);
        // At level 5 none of those.
        let mut young = b.clone();
        young.level = 5;
        assert!(rememberable(&d, &young).is_empty());
        // A free slot; then a full set: forgetting GROWL remembers it.
        remember(&d, &mut b, id("MOVE_VINE_WHIP"), None).unwrap();
        remember(&d, &mut b, id("MOVE_LEECH_SEED"), None).unwrap();
        assert!(remember(&d, &mut b, id("MOVE_SLEEP_POWDER"), None).is_err());
        assert_eq!(remember(&d, &mut b, id("MOVE_SLEEP_POWDER"), Some(1)).unwrap(), Some(id("MOVE_GROWL")));
        assert!(b.forgotten.contains(&id("MOVE_GROWL")) && rememberable(&d, &b).contains(&id("MOVE_GROWL")));
        // An owed move is listed, and no longer owed once remembered.
        b.owed_moves = vec![[id("MOVE_SWEET_SCENT"), 25]];
        assert!(rememberable(&d, &b).contains(&id("MOVE_SWEET_SCENT")));
        remember(&d, &mut b, id("MOVE_SWEET_SCENT"), Some(0)).unwrap();
        assert!(b.owed_moves.is_empty());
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

    /// FORGET A MOVE (SU-4, FireRed's Move Deleter): the move goes and the later ones shift up with their PP and PP Ups;
    /// the last move stays; an HM move may go; the move is on the forgotten list and REMEMBER A MOVE brings it back.
    #[test]
    fn forgetting_a_move_shifts_the_rest_keeps_the_last_and_can_be_remembered() {
        let d = data();
        let mut b = mon(&d, "SPECIES_BULBASAUR", 20);
        let (tackle, growl, cut, vine) = (mv(&d, "MOVE_TACKLE"), mv(&d, "MOVE_GROWL"), mv(&d, "MOVE_CUT"), mv(&d, "MOVE_VINE_WHIP"));
        b.moves = [tackle, growl, cut, vine];
        b.pp = [11, 12, 13, 14];
        b.pp_bonuses = 0b11_10_01_00;
        // Forgetting GROWL (slot 1): TACKLE stays, CUT and VINE WHIP move up with their PP and PP Ups.
        assert_eq!(forget(&mut b, 1), Ok(growl));
        assert_eq!((b.moves, b.pp), ([tackle, cut, vine, 0], [11, 13, 14, 0]));
        assert_eq!(b.pp_bonuses, 0b00_11_10_00, "GROWL's PP Ups went, the others moved up with their moves");
        assert_eq!(b.forgotten, vec![growl]);
        // An HM move may go (CUT, now slot 1).
        assert_eq!(forget(&mut b, 1), Ok(cut));
        // An empty slot is no move.
        assert_eq!(forget(&mut b, 3), Err(Refusal::NoMove));
        // Down to one move: it stays, and nothing changed.
        assert_eq!(forget(&mut b, 1), Ok(vine));
        let one = b.clone();
        assert_eq!(forget(&mut b, 0), Err(Refusal::OnlyMove));
        assert_eq!(b.moves, one.moves);
        // The forgotten ones are offered again, and remembering one takes it off the list.
        assert!(rememberable(&d, &b).contains(&growl) && rememberable(&d, &b).contains(&cut));
        remember(&d, &mut b, growl, None).unwrap();
        assert!(b.moves.contains(&growl) && !b.forgotten.contains(&growl) && b.forgotten.contains(&cut));
    }

    #[test]
    fn move_labels_read_as_battle_text() {
        let d = data();
        assert_eq!(move_label(&d, mv(&d, "MOVE_THUNDER_WAVE")), "THUNDER WAVE");
    }
}

#[cfg(test)]
mod give_move_tests {
    use super::*;

    /// SetMonMoveSlot after RemoveMonPPBonus (party_menu.c 4304, 4929, 4953; pokemon.c 2248-2252, 3904-3909): a taught or
    /// learned move takes the slot's full PP and that slot's PP Ups are cleared; the other slots keep theirs and their PP.
    #[test]
    fn a_replaced_slot_s_pp_ups_are_cleared_and_the_others_kept() {
        let d = Data::source();
        let mut rng = crate::core::Rng { state: 5, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 20, 15, Some(7), crate::core::OtId::Player, 1).unwrap();
        m.moves = [d.ids["MOVE_TACKLE"], d.ids["MOVE_GROWL"], d.ids["MOVE_VINE_WHIP"], 0];
        m.pp = [1, 2, 3, 0];
        m.pp_bonuses = 0xFF;
        let toxic = d.ids["MOVE_TOXIC"];
        assert_eq!(answer(&d, &mut m, toxic, Some(1)).unwrap(), Some(d.ids["MOVE_GROWL"]));
        assert_eq!((m.moves[1], m.pp[1]), (toxic, d.moves[&toxic].pp));
        assert_eq!(m.pp_bonuses, 0xFF & !(3 << 2), "slot 1's PP Ups cleared, the others kept");
        assert_eq!((m.pp[0], m.pp[2]), (1, 3), "the other slots' PP untouched");
        let cut = d.ids["MOVE_CUT"];
        assert_eq!(give_move(&d, &mut m, cut).unwrap(), Some(3));
        assert_eq!((m.pp[3], m.pp_bonuses), (d.moves[&cut].pp, 0xFF & !(3 << 2) & !(3 << 6)));
    }

    /// GiveMoveToMon: the one place a move is given. A free slot takes it with full PP; four known moves refuse it.
    #[test]
    fn a_move_goes_into_a_free_slot_with_its_pp_and_a_full_set_refuses() {
        let d = Data::source();
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_GEODUDE"], 20, 15, Some(7), crate::core::OtId::Player, 1).unwrap();
        m.moves = [d.ids["MOVE_TACKLE"], 0, 0, 0];
        let rock = d.ids["MOVE_ROCK_TOMB"];
        assert_eq!(give_move(&d, &mut m, rock).unwrap(), Some(1));
        assert_eq!((m.moves[1], m.pp[1]), (rock, d.moves[&rock].pp));
        m.moves = [1, 2, 3, 4];
        assert_eq!(give_move(&d, &mut m, rock).unwrap(), None);
    }
}
