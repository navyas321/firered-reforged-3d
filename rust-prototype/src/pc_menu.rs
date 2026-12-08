//! The PC in the field (0.12.0, B-17): FireRed's `EventScript_PC` (data/scripts/pc.inc) runs on the runner and asks its menu with
//! `special CreatePCMenu` (script_menu.c 977-1040): the rows the flags decide, each answering its place in the list, which
//! the script's own `switch` turns into the storage, the player's PC, PROF. OAK's PC (the POKeDEX rated), the HALL OF FAME or
//! LOG OFF. This file is the rows and the PC screen's flicker; the lists and the specials are the field's.
//!
//! The rows (CreatePCMenuWindow): SOMEONE'S PC, or BILL'S PC once FLAG_SYS_NOT_SOMEONES_PC is set (the S.S. TICKET's gift sets it);
//! "{PLAYER}'s PC"; PROF. OAK's PC with the POKeDEX (FLAG_SYS_POKEDEX_GET) or once the game is cleared; HALL OF FAME once the game is cleared
//! (FLAG_SYS_GAME_CLEAR); LOG OFF last. A row answers its index; the script's cases 0 to 4 do the rest, so a list without
//! OAK's row answers 2 for LOG OFF and the script lands on the same end (`EventScript_AccessProfOaksPC` turns the PC off when
//! the POKeDEX is not had).
use crate::choice_list::{ChoiceList, Row};
use crate::core::State;

/// FLAG_SYS_POKEDEX_GET, FLAG_SYS_GAME_CLEAR, FLAG_SYS_NOT_SOMEONES_PC (include/constants/flags.h, SYS_FLAGS 0x800 + 0x29, 0x2c, 0x34).
pub const FLAG_SYS_POKEDEX_GET: u16 = 0x829;
pub const FLAG_SYS_GAME_CLEAR: u16 = 0x82c;
pub const FLAG_SYS_NOT_SOMEONES_PC: u16 = 0x834;
/// The list's window: CreateWindowFromRect(0, 0, ...) and a multichoice's one tile of border.
pub const MENU_AT: (u8, u8) = (1, 1);

/// The PC's rows for the flags `state` holds (strings.c 473-478). CreatePCMenuWindow (script_menu.c 986-1032): once the game is cleared
/// the list is always five rows, PROF. OAK's included whatever FLAG_SYS_POKEDEX_GET says; before that OAK's row needs the POKeDEX.
pub fn rows(state: &State) -> Vec<Row> {
    let row = |s: String| Row { left: s, right: String::new() };
    let flag = |f: u16| state.events.flag_get(f);
    let mut rows = vec![row(if flag(FLAG_SYS_NOT_SOMEONES_PC) { "BILL'S PC" } else { "SOMEONE'S PC" }.into()), row(format!("{}'s PC", state.player_name()))];
    if flag(FLAG_SYS_POKEDEX_GET) || flag(FLAG_SYS_GAME_CLEAR) {
        rows.push(row("PROF. OAK's PC".into()));
    }
    if flag(FLAG_SYS_GAME_CLEAR) {
        rows.push(row("HALL OF FAME".into()));
    }
    rows.push(row("LOG OFF".into()));
    rows
}

/// `special CreatePCMenu`: the PC's list, open.
pub fn menu(state: &State) -> ChoiceList {
    ChoiceList::from_rows(rows(state), 0, Some(crate::choice_list::SCR_MENU_CANCEL), MENU_AT)
}

/// The PC's screen as FireRed flickers it on (Task_AnimatePcTurnOn): the picture changes every 7 frames, on, off, on, off, on,
/// and stays on; AnimatePcTurnOff puts it off.
pub const FLICKER_EVERY: u32 = 7;
pub const FLICKERS: u32 = 5;

/// Whether the PC's screen shows lit `frame` frames after AnimatePcTurnOn: lit at 0 (state 0 draws the lit picture at the first
/// tick of the task, after its first 6 frames), dark in the next step and so on, lit for good from the last.
pub fn lit_after_turn_on(frame: u32) -> bool {
    // The task draws at tTimer == 6, i.e. every 7th frame, starting with frame 6: state 0 lit, 1 dark, 2 lit, 3 dark, 4 lit.
    if frame < FLICKER_EVERY - 1 {
        return false;
    }
    let state = (frame - (FLICKER_EVERY - 1)) / FLICKER_EVERY;
    state >= FLICKERS || state % 2 == 0
}

/// The PC screen the player is at: which cell it is (PcTurnOnUpdateMetatileId: straight ahead facing north, one up and to the side
/// facing west or east), whether it is lit, and the flicker under way. teleporter_screen.rs-style: the field draws it.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    /// The cell of the screen and the way the player stands from it (for drawing the glow on the player's side).
    pub cell: Option<(crate::Cell, crate::Cell)>,
    frame: Option<u32>,
    on: bool,
}

impl Screen {
    /// `special AnimatePcTurnOn` for a player on `player` facing `facing`.
    pub fn turn_on(&mut self, player: crate::Cell, facing: crate::Cell) {
        let delta = match (facing.0, facing.1) {
            (0, -1) => (0, -1),
            (-1, 0) => (-1, -1),
            (1, 0) => (1, -1),
            _ => (0, 0),
        };
        self.cell = Some((crate::Cell(player.0 + delta.0, player.1 + delta.1), player));
        self.frame = Some(0);
    }
    /// `special AnimatePcTurnOff`: the screen goes dark.
    pub fn turn_off(&mut self) {
        self.frame = None;
        self.on = false;
    }
    /// One frame (60 a second).
    pub fn tick(&mut self) {
        if let Some(f) = self.frame {
            self.frame = Some(f + 1);
            if f + 1 >= FLICKER_EVERY * FLICKERS + FLICKER_EVERY {
                self.frame = None;
                self.on = true;
            }
        }
    }
    /// The screen shows lit now.
    pub fn lit(&self) -> bool {
        self.frame.map_or(self.on, lit_after_turn_on)
    }
    /// The player left the map.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Data as CoreData, State};
    use crate::field::{Data as Field, Host, Step, Vm};

    fn names(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.left.as_str()).collect()
    }

    /// CreatePCMenuWindow's rows by the flags: the first row names the PC, the player's PC, OAK's with the POKeDEX, the HALL OF
    /// FAME once the game is cleared, LOG OFF last; the list is round with more than 3 rows and B answers SCR_MENU_CANCEL.
    #[test]
    fn the_menu_has_the_rows_the_flags_give() {
        let core = CoreData::source();
        let mut state = State::new(&core, 42, 1234);
        let me = state.player_name().to_string();
        assert_eq!(names(&rows(&state)), ["SOMEONE'S PC".to_string(), format!("{me}'s PC"), "LOG OFF".to_string()]);
        // The game cleared without the POKeDEX's flag: still five rows, OAK's among them (script_menu.c 1006-1012).
        let mut cleared = State::new(&core, 42, 1234);
        cleared.events.flag_set(FLAG_SYS_GAME_CLEAR);
        assert_eq!(names(&rows(&cleared)), ["SOMEONE'S PC".to_string(), format!("{me}'s PC"), "PROF. OAK's PC".to_string(), "HALL OF FAME".to_string(), "LOG OFF".to_string()]);
        state.events.flag_set(FLAG_SYS_NOT_SOMEONES_PC);
        assert_eq!(rows(&state)[0].left, "BILL'S PC");
        state.events.flag_set(FLAG_SYS_POKEDEX_GET);
        assert_eq!(rows(&state).len(), 4);
        assert_eq!(rows(&state)[2].left, "PROF. OAK's PC");
        state.events.flag_set(FLAG_SYS_GAME_CLEAR);
        let all = rows(&state);
        assert_eq!((all.len(), all[3].left.as_str(), all[4].left.as_str()), (5, "HALL OF FAME", "LOG OFF"));
        assert!(menu(&state).wrap, "five rows go round");
    }

    #[test]
    fn the_screen_object_flickers_on_and_off_as_the_specials_say() {
        let mut s = Screen::default();
        assert!(!s.lit());
        s.turn_on(crate::Cell(11, 2), crate::NORTH);
        assert_eq!(s.cell.map(|c| c.0), Some(crate::Cell(11, 1)));
        let seen: Vec<bool> = (0..60).map(|_| { s.tick(); s.lit() }).collect();
        assert!(seen.iter().any(|l| *l) && seen.iter().any(|l| !*l) && seen.last() == Some(&true), "it flickers and stays lit");
        s.turn_off();
        assert!(!s.lit());
        s.turn_on(crate::Cell(11, 2), crate::WEST);
        assert_eq!(s.cell.map(|c| c.0), Some(crate::Cell(10, 1)), "facing west: one up and to the side");
    }

    #[test]
    fn the_screen_flickers_on_five_times_seven_frames_and_stays_lit() {
        let lit: Vec<bool> = [0, 5, 6, 12, 13, 19, 20, 26, 27, 33, 34, 60].iter().map(|f| lit_after_turn_on(*f)).collect();
        assert_eq!(lit, [false, false, true, true, false, false, true, true, false, false, true, true]);
    }

    /// What one run of `EventScript_PC` did: its sounds, specials and texts in order.
    fn play(field: &Field, core: &CoreData, state: &mut State, answers: &[u16], yes: bool) -> Vec<String> {
        let mut vm = Vm::start(field, "EventScript_PC").unwrap();
        let (mut log, mut answers) = (Vec::new(), answers.iter());
        for _ in 0..512 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return log,
                Step::Budget => {}
                Step::Host(Host::Sound(n, _)) => log.push(format!("se {n}")),
                Step::Host(Host::Message(a)) => log.push(field.texts[&a].clone()),
                Step::Host(Host::Special { name, destination }) => {
                    if ["AnimatePcTurnOn", "AnimatePcTurnOff", "CreatePCMenu", "ShowPokemonStorageSystemPC", "PlayerPC", "HallOfFamePCBeginFade"].contains(&name.as_str()) {
                        log.push(name.clone());
                    }
                    match name.as_str() {
                        "CreatePCMenu" => state.events.var_set(0x800d, *answers.next().expect("an answer")).map(drop).unwrap(),
                        // The HALL OF FAME's screen is the field's; the test stands for the list asked again after it and answers LOG OFF (4).
                        "HallOfFamePCBeginFade" => state.events.var_set(0x800d, 4).map(drop).unwrap(),
                        _ => {
                            if let Some(dest) = destination {
                                state.events.var_set(dest, 0).map(drop).unwrap();
                            }
                        }
                    }
                }
                Step::Host(Host::Choice(_)) => drop(state.events.var_set(0x800d, u16::from(yes))),
                _ => {}
            }
        }
        panic!("EventScript_PC did not end: {log:?}");
    }

    /// FireRed's script from A on a PC: the screen comes on (SE_PC_ON), the player's name boots it, the menu is asked; the first row
    /// logs in (SE_PC_LOGIN), says "Accessed Someone's PC" and "POKéMON Storage System opened" and opens the storage, then the menu
    /// is asked again; LOG OFF plays SE_PC_OFF and turns the screen off. Without the POKeDEX the list's LOG OFF is row 2, and the
    /// script's own case 2 (OAK's PC) turns the PC off all the same.
    #[test]
    fn the_script_asks_the_menu_and_opens_the_storage_and_logs_off() {
        let (field, core) = (Field::source(), CoreData::source());
        let mut state = State::new(&core, 42, 1234);
        let log = play(&field, &core, &mut state, &[0, 2], false);
        let said = |s: &str| log.iter().any(|l| l.to_lowercase().contains(&s.to_lowercase()));
        assert_eq!((log[0].as_str(), log[1].as_str()), ("AnimatePcTurnOn", "se 4"), "the screen comes on, then SE_PC_ON");
        assert!(log[2].contains("booted up the PC"), "{log:?}");
        assert!(said("Accessed Someone's PC.") && said("POKéMON Storage System opened."), "{log:?}");
        let at = |s: &str| log.iter().position(|l| l == s).unwrap_or_else(|| panic!("{s} in {log:?}"));
        assert!(at("ShowPokemonStorageSystemPC") > at("se 2"), "SE_PC_LOGIN before the storage");
        assert_eq!(log.iter().filter(|l| *l == "CreatePCMenu").count(), 2, "the menu is asked again after the storage");
        assert_eq!(log[log.len() - 2..], ["se 3".to_string(), "AnimatePcTurnOff".to_string()]);
        // With the POKeDEX the same LOG OFF is row 3; BILL'S PC says its own line once the ticket has been given.
        let mut state = State::new(&core, 42, 1234);
        state.events.flag_set(FLAG_SYS_POKEDEX_GET);
        state.events.flag_set(FLAG_SYS_NOT_SOMEONES_PC);
        let log = play(&field, &core, &mut state, &[0, 3], false);
        assert!(log.iter().any(|l| l.to_lowercase().contains("accessed bill's pc")), "{log:?}");
        assert_eq!(log[log.len() - 2..], ["se 3".to_string(), "AnimatePcTurnOff".to_string()]);
        // B (127) logs off too.
        let mut state = State::new(&core, 42, 1234);
        let log = play(&field, &core, &mut state, &[127], false);
        assert_eq!(log[log.len() - 2..], ["se 3".to_string(), "AnimatePcTurnOff".to_string()]);
    }

    /// The rows that are not built, and PROF. OAK's, go back the way FireRed's own branches do: the player's PC says its line and the
    /// menu is asked again; OAK's PC (the POKeDEX had) says it is accessed, asks to rate the POKeDEX (NO: it closes the link and
    /// the menu is asked again; YES: FireRed's own rating script runs on the runner, then the same); the HALL OF FAME's stand-in
    /// answers 4 and the PC turns off, sound and screen. Every end is LOG OFF's.
    #[test]
    fn the_other_rows_return_to_the_menu_or_log_off_as_firered_does() {
        let (field, core) = (Field::source(), CoreData::source());
        let off = |log: &[String]| log[log.len() - 2..] == ["se 3".to_string(), "AnimatePcTurnOff".to_string()];
        let menus = |log: &[String]| log.iter().filter(|l| *l == "CreatePCMenu").count();
        let mut state = State::new(&core, 42, 1234);
        state.events.flag_set(FLAG_SYS_POKEDEX_GET);
        state.events.flag_set(FLAG_SYS_GAME_CLEAR);
        // The player's PC (row 1), OAK's PC with NO (row 2), then the HALL OF FAME (row 3).
        let log = play(&field, &core, &mut state, &[1, 2, 3], false);
        assert!(log.contains(&"PlayerPC".to_string()) && log.contains(&"HallOfFamePCBeginFade".to_string()), "{log:?}");
        assert!(log.iter().any(|l| l.to_lowercase().contains("accessed prof. oak's pc")), "{log:?}");
        assert!(log.iter().any(|l| l.to_lowercase().contains("closed link to prof. oak's pc")), "{log:?}");
        assert_eq!(menus(&log), 3, "the menu is asked again after each row");
        assert!(off(&log), "{log:?}");
        // OAK's PC with YES: the rating script runs and the menu comes back; LOG OFF is row 4 of five.
        let mut state = State::new(&core, 42, 1234);
        state.events.flag_set(FLAG_SYS_POKEDEX_GET);
        state.events.flag_set(FLAG_SYS_GAME_CLEAR);
        let log = play(&field, &core, &mut state, &[2, 4], true);
        assert!(log.iter().any(|l| l.to_lowercase().contains("dex")), "{log:?}");
        assert_eq!(menus(&log), 2);
        assert!(off(&log), "{log:?}");
    }
}
