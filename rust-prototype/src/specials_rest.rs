//! The last single-player specials FireRed's scripts call that the game named nowhere (field_specials.c, overworld.c, field_tasks.c): the
//! money line of a whiteout script, the mart clerk's object, the sticker man's boasts, LORELEI's dolls and the Icefall Cave's ice. Each is
//! a rule on the game's own state; field_screen.rs only reads and writes the script's variables around it.
use crate::core::State;
use crate::Cell;

/// OverworldWhiteOutGetMoneyLoss (overworld.c 271): the money the whiteout takes, as the digits STR_VAR_1 holds (Text_WhitedOutLostMoney).
pub fn whiteout_money_text(state: &State) -> String {
    state.whiteout_money_loss().to_string()
}

/// GetMartClerkObjectId (field_specials.c 1794): the local id of the clerk in each Mart (Pewter's is the third person there, every other
/// the first); any other map answers 1.
pub fn mart_clerk_object(map_source: &str) -> u16 {
    if map_source == "PewterCity_Mart" {
        3
    } else {
        1
    }
}

/// StickerManGetBragFlags (field_specials.c 1733): VAR_0x8004 the times the HALL OF FAME was entered, VAR_0x8005 the eggs hatched (at most 0xFFFF),
/// VAR_0x8006 the link battles won (this game has no link: none), and the result's bits 0 to 2 for each of the three that is not zero.
pub fn sticker_man_brags(state: &State) -> (u16, [u16; 3]) {
    let clears = state.hall_of_fame_entries().min(u32::from(u16::MAX)) as u16;
    let eggs = state.hatched_eggs.min(u32::from(u16::MAX)) as u16;
    let wins = 0u16;
    let result = u16::from(clears != 0) | (u16::from(eggs != 0) << 1) | (u16::from(wins != 0) << 2);
    (result, [clears, eggs, wins])
}

/// UpdateLoreleiDollCollection (field_specials.c 2512): the doll flags (FLAG_HIDE_LORELEI*_DOLL) to clear after `clears` entries of the HALL OF FAME:
/// the first from 25 and one more at every further 25 up to 200. Nothing below 25.
pub fn lorelei_dolls_shown(clears: u32) -> Vec<u16> {
    const DOLLS: [u16; 8] = [0x0A5, 0x0A6, 0x0A7, 0x0A8, 0x0A9, 0x0AA, 0x0AB, 0x0AC];
    DOLLS.iter().enumerate().filter(|(i, _)| clears >= 25 * (*i as u32 + 1)).map(|(_, f)| *f).collect()
}

/// The map the ice is in (STEP_CB_ICE is set by its OnResume), the cells of its crackable ice (field_tasks.c 51), and the metatiles an ice cell
/// becomes: cracked, then a hole (metatile_labels.h METATILE_SeafoamIslands_CrackedIce and _IceHole).
pub const ICEFALL_1F: &str = "FourIsland_IcefallCave_1F";
pub const ICE_COORDS: [(i32, i32); 9] = [(8, 3), (10, 5), (15, 5), (8, 9), (9, 9), (16, 9), (8, 10), (9, 10), (8, 14)];
pub const CRACKED_ICE: u16 = 0x35A;
pub const ICE_HOLE: u16 = 0x35B;
/// VAR_TEMP_1 is set 1 when the ice breaks: the map's OnFrame table (FallDownHole) drops the player to the floor below.
pub const VAR_TEMP_1: u16 = 0x4001;

/// The flag that says ice cell `i` has been walked on once (`MarkIcePuzzleCoordVisited` sets FLAG `i + 1`).
fn ice_flag(i: usize) -> u16 {
    i as u16 + 1
}

/// SetIcefallCaveCrackedIceMetatiles (field_tasks.c 152): every ice cell walked on before is cracked again when the map loads.
pub fn cracked_ice(state: &State) -> Vec<Cell> {
    ICE_COORDS.iter().enumerate().filter(|(i, _)| state.events.flag_get(ice_flag(*i))).map(|(_, (x, z))| Cell(*x, *z)).collect()
}

/// What a step on the Icefall Cave's ice did (IcefallCaveIcePerStepCallback).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IceStep {
    /// Not ice, or not this cave.
    Nothing,
    /// Thin ice: it cracks.
    Cracks(Cell),
    /// Cracked ice: it breaks into a hole and the player falls (VAR_TEMP_1 is 1).
    Breaks(Cell),
}

/// The player arrived on `at` in map `source`: thin ice cracks (and is remembered), ice cracked before breaks.
pub fn ice_step(source: &str, at: Cell, state: &mut State) -> Result<IceStep, String> {
    if source != ICEFALL_1F {
        return Ok(IceStep::Nothing);
    }
    let Some(i) = ICE_COORDS.iter().position(|(x, z)| Cell(*x, *z) == at) else { return Ok(IceStep::Nothing) };
    if state.events.flag_get(ice_flag(i)) {
        state.events.var_set(VAR_TEMP_1, 1)?;
        Ok(IceStep::Breaks(at))
    } else {
        state.events.flag_set(ice_flag(i));
        Ok(IceStep::Cracks(at))
    }
}

/// BrailleCursorToggle (field_specials.c 2478-2492): the text cursor of a braille sign's window. VAR_0x8004 is the cursor's x less 27, 0x8005 its
/// y, and 0x8006 the action: 0 puts the cursor up (`CreateTextCursorSprite(0, x + 27, y, 0, 0)`), anything else takes it down. The place
/// it stands at (GBA screen pixels), or none once it is down. (The quest log's playback, which skips it, is not in this game.)
pub fn braille_cursor(x_less_27: u16, y: u16, action: u16) -> Option<(u16, u16)> {
    (action == 0).then_some((x_less_27 + 27, y))
}

/// The text cursor's bob (text.c 1283-1310 SpriteCB_TextCursor, CURSOR_DELAY 8 at text.c 11, sDelay starting at CURSOR_DELAY at 1321): its
/// lift in pixels (y2) after its callback has run `frames` times. Each run counts the delay down; at 0 the delay is 8 again and the next of
/// 0, 1, 2, 1 is taken, so a step lasts 9 runs and the first is taken on the ninth; before it y2 is the sprite's own 0.
pub fn text_cursor_lift(frames: u32) -> u16 {
    const CURSOR_DELAY: u32 = 8;
    match frames.checked_sub(CURSOR_DELAY + 1) {
        None => 0,
        Some(after) => [0, 1, 2, 1][((after / (CURSOR_DELAY + 1)) % 4) as usize],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SpriteCB_TextCursor run by run: the delay 8, 7 .. 1 counts down for eight runs, the ninth takes y2 = 0, then every ninth 1, 2, 1, 0 ...
    #[test]
    fn the_text_cursor_bobs_as_its_sprite_callback_does() {
        let (mut delay, mut state, mut y2) = (8u32, 0u32, 0u16);
        for frames in 1..=200u32 {
            if delay > 0 {
                delay -= 1;
            } else {
                delay = 8;
                y2 = [0, 1, 2, 1][state as usize];
                state = if state == 3 { 0 } else { state + 1 };
            }
            assert_eq!(text_cursor_lift(frames), y2, "after {frames} runs");
        }
    }

    /// The sign's two calls (EventScript_BrailleCursorWaitButton): up at the place the variables name, then down when 0x8006 is 1.
    #[test]
    fn the_braille_cursor_goes_up_where_the_variables_say_and_down_on_one() {
        assert_eq!(braille_cursor(10, 149, 0), Some((37, 149)));
        assert_eq!(braille_cursor(10, 149, 1), None);
        assert_eq!(braille_cursor(0, 0, 0), Some((27, 0)));
    }

    fn fresh() -> State {
        State::new(&crate::core::Data::source(), 42, 1234)
    }

    fn world() -> crate::World {
        crate::World::load(std::path::Path::new("data/world.json")).unwrap()
    }

    /// The Mart table through the game's own maps: every Mart the game has answers its clerk (Pewter's third person, the rest the first).
    #[test]
    fn a_mart_names_its_clerk() {
        let w = world();
        let marts: Vec<&crate::Map> = w.maps.iter().filter(|m| m.source.ends_with("_Mart") && !m.source.contains("Celadon")).collect();
        assert!(marts.len() >= 11, "{} marts", marts.len());
        for m in marts {
            assert_eq!(mart_clerk_object(&m.source), if m.source == "PewterCity_Mart" { 3 } else { 1 }, "{}", m.source);
        }
        assert_eq!(mart_clerk_object("PalletTown"), 1, "any other map answers 1");
    }

    /// LORELEI's dolls: none before 25 entries, the first at 25, one more every 25, all eight from 200 (the doll flags as flags.h numbers them).
    #[test]
    fn the_dolls_grow_with_the_hall_of_fame() {
        assert!(lorelei_dolls_shown(0).is_empty() && lorelei_dolls_shown(24).is_empty());
        assert_eq!(lorelei_dolls_shown(25), [0x0A5]);
        assert_eq!(lorelei_dolls_shown(74), [0x0A5, 0x0A6]);
        assert_eq!(lorelei_dolls_shown(100).len(), 4);
        assert_eq!(lorelei_dolls_shown(200), [0x0A5, 0x0A6, 0x0A7, 0x0A8, 0x0A9, 0x0AA, 0x0AB, 0x0AC]);
        assert_eq!(lorelei_dolls_shown(9999).len(), 8);
    }

    /// The sticker man's boasts and the whiteout line from a game's own state; and the HALL OF FAME's count keeps counting past the records it keeps.
    #[test]
    fn the_sticker_man_and_the_whiteout_line_read_the_state() {
        let mut s = fresh();
        assert_eq!(sticker_man_brags(&s), (0, [0, 0, 0]));
        s.hatched_eggs = 70_000;
        s.enter_hall_of_fame();
        assert_eq!(sticker_man_brags(&s), (0b011, [1, 0xFFFF, 0]));
        for _ in 0..60 {
            s.enter_hall_of_fame();
        }
        assert!(s.hall_of_fame.len() <= crate::core::HOF_RECORDS && s.hall_of_fame_entries() == 61, "{}", s.hall_of_fame_entries());
        s.money = 100;
        assert_eq!(whiteout_money_text(&s), s.whiteout_money_loss().to_string());
    }

    /// The Icefall Cave's ice, through the game's own map data: every cell of the table is thin ice in the cave (behaviour 0x26), the first step
    /// cracks it and remembers it, the second breaks it and the player falls (VAR_TEMP_1), a cell that is not ice and any other cave do nothing, and a
    /// reload cracks again what was cracked.
    #[test]
    fn the_icefall_ice_cracks_and_then_breaks() {
        let w = world();
        let cave = w.maps.iter().find(|m| m.source == ICEFALL_1F).expect("the cave");
        for (x, z) in ICE_COORDS {
            assert_eq!(cave.behavior(Cell(x, z)), 0x26, "({x}, {z}) is thin ice");
        }
        let mut s = fresh();
        let at = Cell(8, 3);
        assert_eq!(ice_step(ICEFALL_1F, Cell(1, 1), &mut s).unwrap(), IceStep::Nothing);
        assert_eq!(ice_step("FourIsland_IcefallCave_B1F", at, &mut s).unwrap(), IceStep::Nothing);
        assert!(cracked_ice(&s).is_empty());
        assert_eq!(ice_step(ICEFALL_1F, at, &mut s).unwrap(), IceStep::Cracks(at));
        assert_eq!(cracked_ice(&s), [at], "remembered for the next load");
        assert_eq!(s.events.var_get(VAR_TEMP_1).unwrap(), 0);
        assert_eq!(ice_step(ICEFALL_1F, at, &mut s).unwrap(), IceStep::Breaks(at));
        assert_eq!(s.events.var_get(VAR_TEMP_1).unwrap(), 1, "the player falls");
    }
}
