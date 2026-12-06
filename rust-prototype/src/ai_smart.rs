//! 0.19.0 trainer AI, steps T2 and T3 of design/AI-trainers-and-wild-pokemon.md (TA-1 to TA-14), as pure rules: how clever a trainer is by
//! its class (TA-5), which of FireRed's own decision scripts it is given, when it chooses worse on purpose (TA-5 MISTAKES), how the two-hit
//! knock-out and a tie are settled, and which moves a wild Pokemon may choose under SENSIBLE (TA-8). The engine (`battle::choose_smart`,
//! `battle::choose_sensible`) scores moves with FireRed's scripts and its own damage functions and asks these for the rest, so the choice
//! never disagrees with what a move really does (TA-3, TA-14). Every draw is the battle's own, so a battle can be replayed (TA-7).

/// TA-5: how a trainer thinks under SMART.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Level {
    /// BAD MOVE and TRY TO FAINT only, and one choice in four is the second best on purpose.
    Beginner,
    /// Adds VIABILITY and the two-hit knock-out.
    #[default]
    Seasoned,
    /// Adds HP AWARE (and, in the engine, SMART SWITCHING, ACE LAST and USE ITEMS WELL).
    Expert,
}

/// One choice in this many a beginner takes the second best move (TA-5).
pub const MISTAKE_ONE_IN: u16 = 4;
/// The score a move that knocks out over two turns (and no move over one) earns on top of FireRed's scripts.
pub const TWO_HIT_BONUS: i16 = 3;
/// FireRed gives every move 100 to start with and the BAD MOVE script takes from it: under 100 a move cannot work now.
pub const WORKS_FROM: i16 = 100;

/// The level of a trainer class as `trainers.h` names it with spaces (TrainerData's `cls`): the Gym Leaders, the Elite Four, the Champion
/// and the late rival are experts; the classes that fight like veterans are seasoned; everyone else, the many youngsters, lasses and bug
/// catchers (657 of FireRed's 742 trainers think only with BAD MOVE), is a beginner (TA-5).
pub fn level_of_class(class: &str) -> Level {
    match class {
        "LEADER" | "ELITE FOUR" | "CHAMPION" | "RIVAL LATE" | "BOSS" => Level::Expert,
        "COOLTRAINER" | "TEAM ROCKET" | "BLACK BELT" | "RIVAL EARLY" | "TAMER" | "PSYCHIC" | "SCIENTIST" | "EXPERT" | "PKMN TRAINER" | "DRAGON TAMER" | "PKMN RANGER" | "CHANNELER" | "GENTLEMAN" | "RICH BOY" | "COOL COUPLE" | "SIS AND BRO" | "YOUNG COUPLE" | "OLD COUPLE" => Level::Seasoned,
        _ => Level::Beginner,
    }
}

/// FireRed's own scripts (data/battle_ai_scripts.s) a level is given, in the order they run (TA-4, section 4 of the design).
pub fn roots(level: Level) -> &'static [&'static str] {
    match level {
        Level::Beginner => &["AI_CheckBadMove", "AI_TryToFaint"],
        Level::Seasoned => &["AI_CheckBadMove", "AI_CheckViability", "AI_TryToFaint"],
        Level::Expert => &["AI_CheckBadMove", "AI_CheckViability", "AI_TryToFaint", "AI_HPAware"],
    }
}

/// The two-hit knock-out (section 4: 2-HIT KO): `Some(bonus)` for a damaging move that knocks the foe out in two turns when no move knocks it out
/// in one (a surer way to win than a stronger move that leaves it standing at the end of both); `damage` is the move's low-roll damage.
pub fn two_hit_bonus(level: Level, damage: u32, foe_hp: u32, any_one_hit_ko: bool) -> i16 {
    if level == Level::Beginner || any_one_hit_ko || damage == 0 || foe_hp == 0 {
        return 0;
    }
    if damage < foe_hp && damage.saturating_mul(2) >= foe_hp { TWO_HIT_BONUS } else { 0 }
}

/// The slot a SMART trainer chooses: the best of `scores` plus `bonus` among the moves that can be used (`scores` over 0), ties by the draw
/// `tie`; a beginner whose draw `mistake` falls on one in `MISTAKE_ONE_IN` takes the best of the moves that still work (100 or more) below
/// the best one instead, if there is one (TA-5, TA-7). `n` is how many moves the Pokemon has.
pub fn refine(scores: &[i16; 4], bonus: &[i16; 4], level: Level, n: usize, mistake: u16, tie: u16) -> usize {
    let adjusted: Vec<i16> = (0..n.min(4)).map(|i| if scores[i] > 0 { scores[i] + bonus[i] } else { 0 }).collect();
    let best = adjusted.iter().copied().max().unwrap_or(0);
    let top: Vec<usize> = (0..adjusted.len()).filter(|&i| adjusted[i] == best).collect();
    let chosen = top[tie as usize % top.len().max(1)];
    if level == Level::Beginner && mistake % MISTAKE_ONE_IN == 0 {
        let next = (0..adjusted.len()).filter(|&i| adjusted[i] < best && adjusted[i] >= WORKS_FROM).max_by_key(|&i| (adjusted[i], std::cmp::Reverse(i)));
        if let Some(i) = next {
            return i;
        }
    }
    chosen
}

/// TA-8: under SENSIBLE a wild Pokemon still chooses at random, but only among the moves FireRed's BAD MOVE script lets stand (100 or more) and
/// that have PP (`scores` over 0); with none left, any move it can use.
pub fn sensible_allowed(scores: &[i16; 4], n: usize) -> Vec<usize> {
    let usable: Vec<usize> = (0..n.min(4)).filter(|&i| scores[i] > 0).collect();
    let working: Vec<usize> = usable.iter().copied().filter(|&i| scores[i] >= WORKS_FROM).collect();
    if working.is_empty() { usable } else { working }
}

/// The rows of the Rules screen (TA-1, TA-2) as the battle takes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rules {
    /// TRAINERS: SMART (true) or ORIGINAL (false).
    pub smart_trainers: bool,
    /// WILD POKEMON: SENSIBLE (true) or ORIGINAL (false).
    pub sensible_wild: bool,
    /// How clever this battle's trainer is (by class).
    pub level: Level,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TA-5: the classes the design names sort into the three levels, and the scripts grow with the level.
    #[test]
    fn classes_sort_into_three_levels_and_the_scripts_grow_with_them() {
        assert_eq!(level_of_class("YOUNGSTER"), Level::Beginner);
        assert_eq!(level_of_class("BUG CATCHER"), Level::Beginner);
        assert_eq!(level_of_class("COOLTRAINER"), Level::Seasoned);
        assert_eq!(level_of_class("LEADER"), Level::Expert);
        assert_eq!(level_of_class("ELITE FOUR"), Level::Expert);
        assert_eq!(level_of_class("CHAMPION"), Level::Expert);
        assert_eq!(roots(Level::Beginner).len(), 2);
        assert_eq!(roots(Level::Seasoned).len(), 3);
        assert_eq!(*roots(Level::Expert).last().unwrap(), "AI_HPAware");
    }

    /// TA-5, TA-7: the best move wins; a tie is drawn; only a beginner errs, one draw in four, and only to a move that still works.
    #[test]
    fn the_best_move_wins_and_only_a_beginner_errs_to_a_move_that_works() {
        let scores = [102, 100, 90, 0];
        let none = [0; 4];
        assert_eq!(refine(&scores, &none, Level::Expert, 4, 0, 0), 0);
        assert_eq!(refine(&scores, &none, Level::Seasoned, 4, 0, 0), 0, "a seasoned trainer never errs");
        assert_eq!(refine(&scores, &none, Level::Beginner, 4, 1, 0), 0, "no mistake on this draw");
        assert_eq!(refine(&scores, &none, Level::Beginner, 4, 0, 0), 1, "the second best that works, never the bad move or the empty one");
        assert_eq!(refine(&[100, 90, 0, 0], &none, Level::Beginner, 2, 0, 0), 0, "nothing else works: the best");
        assert_eq!(refine(&[100, 100, 0, 0], &none, Level::Expert, 2, 0, 1), 1, "a tie is drawn");
    }

    /// Section 4, 2-HIT KO: a move that knocks out in two turns, with no knock-out in one anywhere, is lifted above its equals; never for a
    /// beginner, and never when a move knocks out at once.
    #[test]
    fn a_two_hit_knock_out_is_lifted_only_when_nothing_knocks_out_at_once() {
        assert_eq!(two_hit_bonus(Level::Seasoned, 30, 50, false), TWO_HIT_BONUS);
        assert_eq!(two_hit_bonus(Level::Seasoned, 20, 50, false), 0, "three hits");
        assert_eq!(two_hit_bonus(Level::Seasoned, 50, 50, false), 0, "one hit: TRY TO FAINT's");
        assert_eq!(two_hit_bonus(Level::Seasoned, 30, 50, true), 0);
        assert_eq!(two_hit_bonus(Level::Beginner, 30, 50, false), 0);
        assert_eq!(refine(&[100, 100, 0, 0], &[0, TWO_HIT_BONUS, 0, 0], Level::Seasoned, 2, 0, 0), 1);
    }

    /// TA-8: a wild Pokemon under SENSIBLE never picks a move BAD MOVE refused while another stands; with none left, any it can use.
    #[test]
    fn a_sensible_wild_pokemon_never_wastes_a_turn_while_it_has_a_move_that_works() {
        assert_eq!(sensible_allowed(&[90, 100, 100, 0], 4), vec![1, 2]);
        assert_eq!(sensible_allowed(&[90, 80, 0, 0], 3), vec![0, 1]);
        assert!(sensible_allowed(&[0; 4], 4).is_empty());
    }
}
