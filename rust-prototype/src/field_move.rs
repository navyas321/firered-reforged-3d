//! Field moves as FireRed's party menu lists and runs them, and the one scene part every field move shares (0.12.0, T-3).
//!
//! The list (party_menu.c SetPartyMonFieldSelectionActions, data/party_menu.h sFieldMoves): for each of the Pokemon's four
//! moves in turn, the entry of that move when it is a field move, after SUMMARY and before SWITCH. Choosing one
//! (CursorCB_FieldMove): every field move up to WATERFALL needs the badge of the same number (`FLAG_BADGE01_GET + the
//! move's number`, "This can't be used until a new BADGE is obtained."), then the move's own check says whether it can be used
//! here (CUT: a tree in front of the player, else "There's nothing to CUT."), and a move with nothing to answer yet says so
//! in one line of ours.
//!
//! The scene (field_effect.c, fldeff_cut.c; the order is Let's Go's): the Pokemon that knows the move comes out beside RED,
//! plays its attack towards the target, the effect ends (`SE_M_CUT` and the script goes on) and the Pokemon goes back. The
//! frames here are sixtieths of a second; the drawing is models.rs (`Role::FieldMove`), the script's wait is field_screen.rs.
use crate::core::{Data, Pokemon, State};

/// The field moves in FireRed's own order (sFieldMoves): the move and the word its entry shows.
pub const FIELD_MOVES: [(&str, &str); 12] = [
    ("MOVE_FLASH", "FLASH"),
    ("MOVE_CUT", "CUT"),
    ("MOVE_FLY", "FLY"),
    ("MOVE_STRENGTH", "STRENGTH"),
    ("MOVE_SURF", "SURF"),
    ("MOVE_ROCK_SMASH", "ROCK SMASH"),
    ("MOVE_WATERFALL", "WATERFALL"),
    ("MOVE_TELEPORT", "TELEPORT"),
    ("MOVE_DIG", "DIG"),
    ("MOVE_MILK_DRINK", "MILK DRINK"),
    ("MOVE_SOFT_BOILED", "SOFTBOILED"),
    ("MOVE_SWEET_SCENT", "SWEET SCENT"),
];
pub const FLASH: usize = 0;
pub const CUT: usize = 1;
pub const FLY: usize = 2;
pub const DIG: usize = 8;
/// The last field move that is an HM: those need a badge (`fieldMove <= FIELD_MOVE_WATERFALL`).
const LAST_HM: usize = 6;
/// FLAG_BADGE01_GET (include/constants/flags.h); the badge of field move `k` is this plus `k`.
const FLAG_BADGE01_GET: u16 = 0x820;

/// gText_CantUseUntilNewBadge, gText_NothingToCut and gText_CantUseHere (strings.c 262, 315, 318).
pub const CANT_USE_UNTIL_NEW_BADGE: &str = "This can't be used until a new\nBADGE is obtained.";
pub const NOTHING_TO_CUT: &str = "There's nothing to CUT.";
pub const CANT_USE_HERE: &str = "Can't use that here.";
/// The one honest line of ours for a field move whose effect is not built yet.
pub const NOT_BUILT: &str = "That can't be used in this version yet.";

/// The field moves the Pokemon's card lists, in FireRed's order: for each of its four moves in turn, that move's entry when it
/// is a field move (a move known twice is listed once for each slot, as FireRed's loop does).
pub fn listed(data: &Data, mon: &Pokemon) -> Vec<usize> {
    let mut out = Vec::new();
    for mv in mon.moves {
        if let Some(k) = FIELD_MOVES.iter().position(|(name, _)| mv != 0 && data.ids.get(*name) == Some(&mv)) {
            out.push(k);
        }
    }
    out
}

/// The move's number in the game's data.
pub fn move_id(data: &Data, k: usize) -> u16 {
    data.ids.get(FIELD_MOVES[k].0).copied().unwrap_or(0)
}

/// Whether the badge the field move needs is missing (CursorCB_FieldMove: every move up to WATERFALL).
pub fn badge_missing(state: &State, k: usize) -> bool {
    k <= LAST_HM && !state.events.flag_get(FLAG_BADGE01_GET + k as u16)
}

/// Frames of the scene. The Pokemon comes out over `OUT`, stands, attacks from `ATTACK_AT`; at `RELEASE` the effect is over (the
/// sound, and the script goes on with the tree's own cut); at `BACK_AT` it goes back over `BACK`.
pub const OUT: u32 = 24;
pub const ATTACK_AT: u32 = 32;
pub const RELEASE: u32 = 62;
pub const BACK_AT: u32 = 96;
pub const BACK: u32 = 24;
pub const END: u32 = BACK_AT + BACK;
/// FLY (fldeff FLY_OUT: FlyOutFieldEffect_FieldMovePose, _ShowMon, _BirdLeaveBall, field_effect.c 3200-3290): the frame the Pokemon is out
/// and the bird sets off with RED (the scene of fly_scene.rs); the Pokemon stays out from here, it does not go back.
pub const FLY_OUT_FRAMES: u32 = 40;

/// How the Pokemon stands at a frame of the scene: how large it is (0 inside the ball) and whether its attack plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub scale: f32,
    pub attack: bool,
}

pub fn pose(frame: u32) -> Pose {
    let smooth = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let scale = if frame < BACK_AT { smooth(frame as f32 / OUT as f32) } else { 1. - smooth((frame - BACK_AT) as f32 / BACK as f32) };
    Pose { scale, attack: (ATTACK_AT..BACK_AT).contains(&frame) }
}

/// The effect is over for the script (`FieldMoveCallback_CutTree`: the sound, then ScriptContext_Enable).
pub fn released(frame: u32) -> bool {
    frame >= RELEASE
}

/// The scene is over: the Pokemon is back in its ball.
pub fn over(frame: u32) -> bool {
    frame >= END
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon_with(data: &Data, moves: [&str; 4]) -> Pokemon {
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(data, &mut rng, data.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        m.moves = moves.map(|n| data.ids.get(n).copied().unwrap_or(0));
        m
    }

    /// The card lists a Pokemon's field moves in the order of its moves (FireRed's loop), once for each slot; none for others.
    #[test]
    fn a_pokemon_s_field_moves_are_listed_in_the_order_of_its_moves() {
        let d = Data::source();
        assert_eq!(listed(&d, &mon_with(&d, ["MOVE_TACKLE", "MOVE_CUT", "MOVE_FLASH", "MOVE_DIG"])), vec![CUT, FLASH, DIG]);
        assert!(listed(&d, &mon_with(&d, ["MOVE_TACKLE", "MOVE_GROWL", "", ""])).is_empty());
        assert_eq!(FIELD_MOVES[CUT].1, "CUT");
    }

    /// The badge check is the move's number from BADGE 1 up to WATERFALL; TELEPORT and the rest need none.
    #[test]
    fn the_badge_of_a_field_move_is_the_one_of_its_number() {
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        assert!(badge_missing(&state, CUT) && badge_missing(&state, FLASH));
        state.events.flag_set(FLAG_BADGE01_GET + CUT as u16);
        assert!(!badge_missing(&state, CUT) && badge_missing(&state, FLASH), "CUT is BADGE 2, FLASH BADGE 1");
        assert!(!badge_missing(&state, 7) && !badge_missing(&state, 11), "TELEPORT and SWEET SCENT need no badge");
    }

    /// The scene: it comes out, attacks from its frame, the effect is released before it goes back, and it is over once back.
    #[test]
    fn the_scene_comes_out_attacks_is_released_and_goes_back() {
        assert_eq!(pose(0).scale, 0.);
        assert_eq!(pose(OUT).scale, 1.);
        assert!(!pose(ATTACK_AT - 1).attack && pose(ATTACK_AT).attack && !pose(BACK_AT).attack);
        assert!(released(RELEASE) && !released(RELEASE - 1) && RELEASE < BACK_AT);
        assert!(pose(END).scale < 0.001 && over(END) && !over(END - 1));
    }
}
