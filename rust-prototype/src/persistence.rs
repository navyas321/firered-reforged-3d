//! Saving (BL-2862 first half, step T1 of design BL-2861-catching-team-saving.md section 7).
//!
//! - Starting the game continues from your save; no setting, no restart.
//! - You choose when to save (SAVE in the start menu, or F5). Nothing is written every frame.
//! - A recovery point (`native-state.recovery.json`) is written after each battle, each heal, each map
//!   change and on a normal exit, never during a battle, a script or a dialogue (an exit then keeps the
//!   last one). It is OPTION's AUTOSAVE (BL-2960): off, nothing is written.
//! - THE RULE (0.18.2): a save must load in every later version. A field of a save (of `Save` or of anything it holds,
//!   `State` and below) is only ever added with a default (`#[serde(default)]`, with `skip_serializing_if` when it is
//!   usually empty), so an older file reads as it was. A release that cannot keep this (a field that changes meaning,
//!   is renamed, split or removed) bumps `SAVE_FORMAT` and converts the old file in `read_save`. The fixtures
//!   `tests/fixtures/v*-save.json` (one per released format, written by that release's own save code) must keep
//!   loading at the tip: the test `a_save_from_every_released_format_loads_at_the_tip_and_saves_again` is the check;
//!   a failing fixture is a loader bug to fix with a default or a conversion, never a reason to touch the fixture.
//! - `save_format`: missing means 1 (v0.2.0); 2 added nicknames and saved_at; this version writes 3 (the game's time of
//!   day, `State::day_time`, 0.20.0). Older
//!   formats are upgraded on load. A file that cannot be read is kept untouched and reported.
//! - An old save made in the removed Free play mode (it says Free, or has no mark) is turned into a story save when it
//!   is loaded (`to_story`, in `Session::apply`), keeping the team, Bag, PC boxes, money and POKeDEX; no copy of it is made.
//! - One bag: the Route 1 Potion of the scripts-off game goes straight into the real bag.
//! - The guard against a failed write (V3-5 of the launcher design, D-281): a save is written beside the old
//!   one and swapped in when whole, and SAVE 1 to SAVE 3 keep the one previous file (`<save>.bak`) until the
//!   next save succeeds. It is never shown and is deleted with its save. A save that cannot be read is loaded
//!   from that file, with a line saying so. No other copy of a save is ever made (no SAVE RECYCLE BIN).
use super::{Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::{
    Cell, Game, World,
    core::{Data, Play, State},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How long the line of a save's success stays after it has been printed: SetSaveDialogDelayTo60Frames (start_menu.c 668, called at 813 by SaveDialogCB_PrintSaveResult)
/// and SaveDialog_Wait60FramesOrAButtonHeld (671-687) count 60 game frames. Not counted here: the jingle (SE_SAVE, 829) and the A button that ends it early.
pub const SAVE_LINE_FRAMES: f32 = 60.;
/// The hook of a save's result line: `SE_SAVE` when it is saved, `SE_BOO` when it could not be.
pub fn save_hook(saved: bool) -> &'static str {
    if saved { "save" } else { "save.fail" }
}
/// A note that is no save's success (a save's error, which FireRed holds for 60 frames and then for A: SaveDialog_Wait60FramesThenCheckAButtonHeld, 849; a
/// rules change; a notice): 240 game frames, as long as the 4 seconds it was.
pub const NOTE_FRAMES: f32 = 240.;

/// V3-5: the line when a save could not be read and its previous file was loaded instead.
/// FREE PLAY has left the game (D-1178, D-1183): what a player sees when an old save is turned into a story save. It promises no copy of
/// the old file (D-1184).
pub(super) const CONVERTED_LINE: &str = "FREE PLAY has left the game, so this save is now a story game. Your team, your BAG, your PC boxes, your money and your POK\u{e9}DEX are all here, and you are at home in PALLET TOWN.";
const CONVERTED_GO_ON: &str = "The story goes on from PROF. OAK's POK\u{e9}DEX: head north.";
const CONVERTED_START: &str = "The story starts here: head north.";
pub(super) const DAMAGED_LINE: &str = "This save was damaged. The last good one was loaded.";

/// The save format this version writes.
pub(super) const SAVE_FORMAT: u32 = 3;
fn format_one() -> u32 {
    1
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Position {
    map: String,
    cell: Cell,
    facing: Cell,
    running_shoes: bool,
    /// The Pokemon he rides (the avatar's state: on the bike), with its own identity; missing in saves made on foot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mount: Option<firered_native_prototype::riding::Mount>,
}
impl Position {
    fn capture(game: &Game) -> Self {
        // A save made in the sky is made where he rose from, on the flyer (FL-13: nothing strands him; he lands on loading).
        let (map, cell) = game.sky.as_ref().map_or((game.map.clone(), game.position), |s| (s.home_map.clone(), s.home));
        Self {
            map,
            cell,
            facing: game.facing,
            running_shoes: game.running_shoes,
            mount: game.mount,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Save {
    #[serde(default = "format_one")]
    save_format: u32,
    /// Seconds since 1970 when it was written; 0 in format 1.
    #[serde(default)]
    saved_at: u64,
    state: State,
    exploration_fixture: Position,
    #[serde(default)]
    actors: std::collections::HashMap<String, Vec<firered_native_prototype::actors::Template>>,
    #[serde(default)]
    actor_initialized: bool,
    /// The people of the map saved in, where they stood and faced. Empty in older saves and then not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    standing: Vec<firered_native_prototype::actors::Standing>,
    /// The manual save the game was last saved to (1 to 3), so a game loaded from the AUTOSAVE saves back to
    /// its own (the launcher design, H-9). Missing in saves made before 0.7.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manual: Option<u8>,
    /// This load moved the player to where he last healed (`rehome`); never in the file.
    #[serde(skip)]
    rehomed: bool,
}

#[derive(Resource)]
pub(super) struct Session {
    pub(super) data: Data,
    pub(super) state: State,
    pub(super) actors:
        std::collections::HashMap<String, Vec<firered_native_prototype::actors::Template>>,
    pub(super) actor_initialized: bool,
    /// The people of the map as they stand (the map's id, them): what a save writes.
    pub(super) standing: (String, Vec<firered_native_prototype::actors::Standing>),
    /// A loaded save's people, until the field has made that map's and laid them over.
    pub(super) loaded_standing: Option<(String, Vec<firered_native_prototype::actors::Standing>)>,
    path: PathBuf,
    pub(super) active: bool,
    /// The game was an old save turned into a story save at load (`to_story`): the card is up once, in the field.
    pub(super) converted: bool,
    /// The loaded save came from before the made world: one line says where the player is and why (`rehome`).
    rehomed: bool,
    /// The game plays the made world with FireRed's layer: its saves are of `NEW_WORLD_FORMAT`.
    new_world: bool,
    /// The autosave beside the save is of the new world and this game is on the old maps: nothing is autosaved over it.
    autosave_kept: bool,
    /// The save file could not be read at start: its previous file is not replaced by it at the next save.
    unreadable: bool,
    /// Which file the unreadable one is (SAVE's menu moves between saves, V3-7).
    unreadable_at: Option<PathBuf>,
    /// The save this game came from or was last saved to: any other save is another game's, saved over only
    /// after V3-3's question, and then nothing of it is left. None for a new game.
    loaded_from: Option<PathBuf>,
    pub error: String,
    /// One line for the text box and the game frames it still shows ("RED saved the game."): counted by `count_notice_down` in the game's own frames
    /// (59.7 a second at game speed 1), not in the seconds of the clock on the wall.
    pub notice: Option<(String, f32)>,
    /// The sounds a save asked for since the sound system last took them (`say_saved`): hooks of sound_hooks.rs.
    pub sounds: Vec<&'static str>,
    /// OPTION's AUTOSAVE (BL-2960, D-79): off by default; off, no autosave is written at all.
    pub autosave: bool,
    /// What the last good save held (a mark of the game's content, see `content_mark`) and when it was written: quitting
    /// asks FireRed's save question only when the game has changed since, and the save is older than `QUIT_QUIET`.
    saved: Option<(u64, std::time::Instant)>,
    /// The last save failed: quitting asks, whatever else is true, until one succeeds.
    save_failed: bool,
    /// The party is lent to a screen (the boxes' Summary of a boxed Pokémon shows it in the party's place): nothing is written
    /// while it is, so a save never holds the lent party. `boxes_screen` sets it and clears it with the party back.
    pub(super) party_lent: bool,
    /// The quest log's recording hook (quest_log_hook.rs): fed each game tick, cut by every save.
    pub(super) quest: firered_native_prototype::quest_log_hook::Hook,
    /// VAR_QL_ENTRANCE and FLAG_SYS_QL_DEPARTED, and the map the last frame ended in (empty before the first).
    pub(super) departure: firered_native_prototype::quest_log_uses::Departure,
    pub(super) last_map: String,
    /// The wild battles of the open quest-log record (RecordEvent_DefeatedWildMon's counts): closed by any other event told.
    pub(super) wild_run: firered_native_prototype::quest_log_events::WildRun,
    /// The quest log's recap on Continue (recap.rs): on while the saved scenes play before the field.
    pub(super) recap: crate::recap::Recap,
    /// ChangeBoxPokemonNickname (field_specials.c 1629): the party kept aside (and the box and place) while the naming screen has the boxed
    /// Pokemon in the party's place; `team_screen::end_box_naming` puts it back and the name on the boxed one.
    pub(super) box_naming: Option<(Vec<firered_native_prototype::core::Pokemon>, usize, usize)>,
}

/// Quitting does not ask FireRed's save question when the game was saved this recently.
const QUIT_QUIET: std::time::Duration = std::time::Duration::from_secs(60);

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The one-time line when a save from before 0.6.0 moves to the Modern rules.
pub(super) const RULES_LINE: &str = "This game now uses the Modern rules. OPTION, RULES changes them.";
/// The one-time line when a save from 0.6.0 gets AUTOSAVE from its preset and it is on (H-16).
pub(super) const AUTOSAVE_LINE: &str = "AUTOSAVE is on. OPTION, RULES changes it.";
/// ES-6's line, once, for a save on the old Modern set.
pub(super) const CATCH_FORMULA_LINE: &str = "CATCH FORMULA is MODERN now under Modern. OPTION, RULES turns it off.";
/// BL-3217's line, once, for a save on the old Modern set.
pub(super) const POISON_FIELD_LINE: &str = "POISON IN THE FIELD is OFF under Modern now: walking no longer hurts. OPTION, RULES turns it on.";
pub(super) const EXP_SHARE_LINE: &str = "EXP. SHARE is ON under Modern now. OPTION, RULES turns it off.";

/// When something happened, as the start question says it (BL-2950): "today at 03:40", "yesterday at
/// 21:10", "on 27 Nov at 09:00", or with the year when it is not this year ("on 27 Nov 2025 at 09:00"), in
/// the PC's local time.
pub(super) fn when(secs: u64) -> String {
    when_at(secs, now_secs(), local_offset_secs())
}
fn when_at(secs: u64, now: u64, offset: i64) -> String {
    let (local, today) = (secs as i64 + offset, now as i64 + offset);
    let (day, now_day) = (local.div_euclid(86_400), today.div_euclid(86_400));
    let minutes = local.rem_euclid(86_400) / 60;
    let time = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    match now_day - day {
        0 => format!("today at {time}"),
        1 => format!("yesterday at {time}"),
        _ => {
            let (y, m, d) = civil(day);
            let (this_year, _, _) = civil(now_day);
            const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            let year = if y == this_year { String::new() } else { format!(" {y}") };
            format!("on {d} {}{year} at {time}", MONTHS[(m - 1) as usize])
        }
    }
}
/// The calendar date of a day counted from 1970-01-01 (H. Hinnant's days-to-civil).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The local date and time as a report's folder is named: "2026-11-29 14.03.22" (RP-3).
pub fn local_stamp() -> String {
    let t = now_secs() as i64 + local_offset_secs();
    let (y, m, d) = civil(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02} {:02}.{:02}.{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The PC's local time of day in seconds since midnight (PC CLOCK, TD-3).
pub(super) fn pc_clock_secs() -> u32 {
    (now_secs() as i64 + local_offset_secs()).rem_euclid(86_400) as u32
}

#[cfg(windows)]
fn local_offset_secs() -> i64 {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        ms: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(t: *mut SystemTime);
        fn GetSystemTime(t: *mut SystemTime);
    }
    let blank = || SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
    let (mut l, mut u) = (blank(), blank());
    // SAFETY: both fill a caller-owned SYSTEMTIME.
    unsafe {
        GetLocalTime(&mut l);
        GetSystemTime(&mut u);
    }
    let minutes = |t: &SystemTime| i64::from(t.hour) * 60 + i64::from(t.minute);
    let mut diff = minutes(&l) - minutes(&u);
    if l.day != u.day {
        // Across midnight: the local date is a day ahead or behind.
        diff += if (l.day > u.day && !(u.day == 1 && l.day > 27)) || (l.day == 1 && u.day > 27) { 1440 } else { -1440 };
    }
    diff * 60
}
#[cfg(not(windows))]
fn local_offset_secs() -> i64 {
    0
}

/// A new game's random seed: from the clock (every new game differs), or `--seed <n>` for tests.
pub(super) fn new_game_seed(args: &[String]) -> u32 {
    args.iter()
        .position(|a| a == "--seed")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            (t ^ (t >> 32)) as u32
        })
}

/// FireRed draws the trainer ID's low half at the start of a new game; take it from the seed.
fn new_state(data: &Data, seed: u32) -> State {
    let mut state = State::new(data, seed, (seed.rotate_left(13) & 0xffff) as u16);
    // Every game this version makes is a story game: it is never taken for an old save when it is loaded again.
    state.play = Some(Play::Story);
    state
}

/// What a launcher card shows for a save that reads (BL-3014 T1).
pub(super) fn read_summary(path: &Path, data: &Data, world: &World) -> Result<super::files::Summary, String> {
    let saved = read_save(path, data, world)?;
    let st = &saved.state;
    Ok(super::files::Summary {
        place: world.map(&saved.exploration_fixture.map).name.clone(),
        saved_at: saved.saved_at,
        play_seconds: st.play_seconds,
        badges: (0..8u16).filter(|i| st.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + i)).count(),
        pokedex: usize::from(st.pokedex.count(true, st.national_pokedex_enabled())),
        team: st.party.iter().map(|m| m.species).collect(),
        trainer_id: st.trainer_id,
        player: st.player_name().into(),
    })
}

/// starter::settle on a copy of the save's state (BL-3113, the release review of PR 70): the copy replaces the state only
/// when it settled, so a failure changes nothing; then the line for the game's log says why.
fn settle_starter(data: &Data, actors: &firered_native_prototype::actors::Data, state: &mut firered_native_prototype::core::State) -> Option<String> {
    let mut settled = state.clone();
    match firered_native_prototype::starter::settle(data, actors, &mut settled) {
        Ok(()) => {
            *state = settled;
            None
        }
        Err(e) => Some(format!("[saves] the starter record could not be settled ({e}); the save loads as it was")),
    }
}

/// FREE PLAY has left the game (D-1178, D-1183): a save whose `play` is not "Story" (it says "Free", or has no mark: every save
/// from before 0.10.0) is turned into a story save when it is loaded. Kept as saved: the team, boxes, Bag, money, Pokedex, play
/// time, rules, trainer ID, time of day, the Hall of Fame, the saved people, every flag and var the save has, and the names.
/// Nothing is given. Returns whether it converted. The story stands after the Pokedex (every line only raises what FireRed has set
/// by then, so a save with real story progress is not changed by it), and the player wakes at home in Pallet Town.
fn to_story(saved: &mut Save, data: &Data, world: &World) -> Result<bool, String> {
    if saved.state.play == Some(Play::Story) {
        return Ok(false);
    }
    // FireRed's names (include/constants/flags.h, vars.h; SYS_FLAGS is 0x800).
    const FLAG_HIDE_OAK_IN_HIS_LAB: u16 = 0x02B;
    const FLAG_HIDE_OAK_IN_PALLET_TOWN: u16 = 0x02C;
    const FLAG_HIDE_RIVAL_IN_LAB: u16 = 0x02D;
    const FLAG_HIDE_PEWTER_CITY_GYM_GUIDE: u16 = 0x02E;
    const FLAG_HIDE_POKEDEX: u16 = 0x03A;
    const FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY: u16 = 0x092;
    const FLAG_BEAT_RIVAL_IN_OAKS_LAB: u16 = 0x258;
    const FLAG_PALLET_LADY_NOT_BLOCKING_SIGN: u16 = 0x291;
    const FLAG_VISITED_OAKS_LAB: u16 = 0x2CF;
    const FLAG_BADGE01_GET: u16 = 0x820;
    const FLAG_SYS_POKEMON_GET: u16 = 0x828;
    const FLAG_SYS_POKEDEX_GET: u16 = 0x829;
    const VAR_MAP_SCENE_PALLET_TOWN_OAK: u16 = 0x4050;
    const VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN: u16 = 0x4051;
    const VAR_MAP_SCENE_ROUTE22: u16 = 0x4054;
    const VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB: u16 = 0x4055;
    const VAR_MAP_SCENE_VIRIDIAN_CITY_MART: u16 = 0x4057;
    const VAR_MAP_SCENE_PALLET_TOWN_RIVALS_HOUSE: u16 = 0x4058;
    const VAR_MAP_SCENE_PEWTER_CITY: u16 = 0x406C;
    const VAR_MAP_SCENE_POKEMON_CENTER_TEALA: u16 = 0x407C;
    let raise = |state: &mut State, var: u16, at_least: u16| -> Result<(), String> {
        if state.events.var_get(var)? < at_least {
            state.events.var_set(var, at_least)?;
        }
        Ok(())
    };
    let state = &mut saved.state;
    // 1. Never initialised: FireRed's first field frame, here and not at the first frame of the loaded game, which would run it
    // after step 3 and hide Oak again. An initialised save is not reset: its hide flags are its own.
    if !saved.actor_initialized {
        let field = firered_native_prototype::field::Data::source();
        let mut reset = firered_native_prototype::field::Vm::start(&field, "EventScript_ResetAllMapFlags")?;
        let had_brock = state.events.flag_get(FLAG_BADGE01_GET);
        if reset.run(&field, data, state, 1024)? != firered_native_prototype::field::Step::End {
            return Err("Map initialization did not finish".into());
        }
        if had_brock {
            // PewterCity_Gym DefeatedBrock: the reset would hide the aide for good.
            raise(state, VAR_MAP_SCENE_PEWTER_CITY, 1)?;
            state.events.flag_set(FLAG_HIDE_PEWTER_CITY_GYM_GUIDE);
            state.events.flag_clear(FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY);
        }
        saved.actor_initialized = true;
    }
    if state.party.is_empty() {
        // 2. The story's own start: Oak stops him at Pallet's north edge and the lab gives the first Pokemon.
        state.events.var_set(VAR_MAP_SCENE_PALLET_TOWN_OAK, 0)?;
        state.events.var_set(VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB, 0)?;
        state.events.flag_set(FLAG_HIDE_OAK_IN_HIS_LAB);
    } else {
        // 3. After the Pokedex.
        for flag in [FLAG_SYS_POKEMON_GET, FLAG_SYS_POKEDEX_GET, FLAG_HIDE_OAK_IN_PALLET_TOWN, FLAG_HIDE_RIVAL_IN_LAB, FLAG_HIDE_POKEDEX, FLAG_BEAT_RIVAL_IN_OAKS_LAB, FLAG_PALLET_LADY_NOT_BLOCKING_SIGN, FLAG_VISITED_OAKS_LAB] {
            state.events.flag_set(flag);
        }
        state.events.flag_clear(FLAG_HIDE_OAK_IN_HIS_LAB);
        for (var, at_least) in [
            (VAR_MAP_SCENE_PALLET_TOWN_OAK, 1),
            (VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB, 6),
            (VAR_MAP_SCENE_VIRIDIAN_CITY_MART, 2),
            (VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN, 1),
            (VAR_MAP_SCENE_PALLET_TOWN_RIVALS_HOUSE, 1),
            (VAR_MAP_SCENE_ROUTE22, 1),
            (VAR_MAP_SCENE_POKEMON_CENTER_TEALA, 1),
        ] {
            raise(state, var, at_least)?;
        }
        // The starter record, after FLAG_SYS_POKEMON_GET (it returns at once without it).
        firered_native_prototype::starter::settle(data, &firered_native_prototype::actors::Data::source(), state)?;
        // OAK'S PARCEL is delivered (the lab removes it).
        if let Some(parcel) = data.ids.get("ITEM_OAKS_PARCEL").copied() {
            while state.bag.has(data, parcel, 1) && state.bag.remove(data, parcel, 1) {}
        }
        if let Some(fame) = state.fame_checker.as_mut() {
            fame.catch_up(&data.fame, &state.events);
        }
    }
    // 4 and 5. His house, on foot, facing Mom; the wake-up place is home, and no warp of the old place stays.
    let (map, cell) = world.respawn(1)?;
    state.respawn = 1;
    state.escape_warp = None;
    state.dynamic_warp = None;
    state.map = map.clone();
    state.position = [cell.0, cell.1];
    saved.exploration_fixture = Position { map, cell, facing: firered_native_prototype::NORTH, running_shoes: saved.exploration_fixture.running_shoes, mount: None };
    // 6. Marked.
    state.play = Some(Play::Story);
    Ok(true)
}

/// The format a game on the made world with FireRed's layer writes; a game on world.json goes on writing `SAVE_FORMAT`.
pub(super) const NEW_WORLD_FORMAT: u32 = 4;
pub(super) const REHOMED_LINE: &str = "The world is new. You are at the place where you last healed.";

/// What a game on the old maps says of a save of the new world (the made world is gone or switched off).
pub(super) const NEEDS_NEW_MAPS: &str = "This save needs the new maps. Run Setup again. The save is not changed.";

const AUTOSAVE_KEPT: &str = "The AUTOSAVE needs the new maps: it is kept, and nothing is autosaved.";

/// The save in `bytes` is of the new world and `world` is the old maps: it is never loaded there, nor written over by itself.
pub(super) fn needs_new_maps(bytes: &[u8], world: &World) -> bool {
    let format = serde_json::from_slice::<serde_json::Value>(bytes).ok().and_then(|v| v.get("save_format")?.as_u64());
    world.laid.is_none() && format == Some(u64::from(NEW_WORLD_FORMAT))
}

/// The format a game played on `world` writes and reads up to.
fn format_of(new_world: bool) -> u32 {
    if new_world { NEW_WORLD_FORMAT } else { SAVE_FORMAT }
}

/// 2.0.0 (the owner: "for any save pre 2.0.0 when loading 2.0.0 just teleport them to last heal (new location)"). Runs once, on a save of
/// an older format loaded on the made world, before the saved people and the saved place are checked. `actor_initialized` is not touched:
/// false would run FireRed's reset of every map's flags again.
fn rehome(saved: &mut Save, world: &World) -> Result<(), String> {
    // A save that never healed, or names a place past the list, wakes at home.
    let n = match saved.state.respawn {
        n if n >= 1 && usize::from(n) <= world.respawns.len() => n,
        _ => 1,
    };
    let (map, cell) = world.respawn(n)?;
    // The way one stands at a nurse's counter, and at home.
    let facing = firered_native_prototype::NORTH;
    saved.state.respawn = n;
    saved.state.map = map.clone();
    saved.state.position = [cell.0, cell.1];
    saved.state.escape_warp = None;
    saved.state.dynamic_warp = None;
    saved.state.events.flag_clear(firered_native_prototype::safari::SAFARI_MODE_FLAG);
    (saved.state.safari_balls, saved.state.safari_steps) = (0, 0);
    saved.actors.clear();
    saved.standing.clear();
    saved.exploration_fixture = Position { map, cell, facing, running_shoes: saved.exploration_fixture.running_shoes, mount: None };
    saved.rehomed = true;
    Ok(())
}

/// Whether the saved cell of the Rocket Hideout's bottom floor has no way out but the lift, and the LIFT KEY is not held: the made floor of
/// 2.1.3 and before let one walk into the lift's hall from the stairs, which a wall shuts now.
fn boxed_in(saved: &Save, data: &Data, world: &World) -> bool {
    let at = &saved.exploration_fixture;
    let Some(map) = world.maps.iter().find(|m| m.id == at.map && m.id == "rocket_hideout_b4f") else { return false };
    if data.ids.get("ITEM_LIFT_KEY").is_some_and(|&key| saved.state.bag.has(data, key, 1)) {
        return false;
    }
    let mut seen = std::collections::HashSet::from([at.cell]);
    let mut todo = vec![at.cell];
    while let Some(c) = todo.pop() {
        for n in [Cell(c.0 + 1, c.1), Cell(c.0 - 1, c.1), Cell(c.0, c.1 + 1), Cell(c.0, c.1 - 1)] {
            if map.warps.iter().any(|w| w.at == n && w.map != "rocket_hideout_elevator") {
                return false;
            }
            if map.terrain_walkable(n) && seen.insert(n) {
                todo.push(n);
            }
        }
    }
    true
}

fn read_save(path: &Path, data: &Data, world: &World) -> Result<Save, String> {
    finish_writing(path)?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if needs_new_maps(&bytes, world) {
        return Err(NEEDS_NEW_MAPS.into());
    }
    let mut saved: Save = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let new_world = world.laid.is_some();
    if saved.save_format > format_of(new_world) {
        return Err(format!("it was made by a newer version (format {})", saved.save_format));
    }
    // Upgrade: format 1 (v0.2.0) only lacks fields that have defaults (nicknames, saved_at).
    // Format 3 (0.20.0) added the game's time of day (TD-4): a save from before it comes back at ten in the morning.
    if saved.save_format < 3 {
        saved.state.day_time = firered_native_prototype::daynight::NEW_GAME_AT;
    }
    let from_the_old_world = new_world && saved.save_format < NEW_WORLD_FORMAT;
    saved.save_format = format_of(new_world);
    saved.state.restore_duel_team();
    saved.state.validate(data)?;
    // A box never renamed is FireRed's BOX1 to BOX14 (a save from before holds the old "Box n").
    saved.state.storage.firered_box_names();
    // A save from before this version: its Pokemon are owed the moves they passed in 0.4.0 (once).
    firered_native_prototype::learn::catch_up(data, &mut saved.state);
    // A save from before the FAME CHECKER: what its story flags say it holds (fame_checker.rs, once).
    firered_native_prototype::fame_checker::catch_up_save(data, &mut saved.state);
    // An update makes the made world again: a place it no longer has, or no longer lets one stand on, is left the same way.
    let lost = new_world && !world.maps.iter().any(|m| m.id == saved.exploration_fixture.map && m.terrain_walkable(saved.exploration_fixture.cell));
    if from_the_old_world || lost || (new_world && boxed_in(&saved, data, world)) {
        rehome(&mut saved, world)?;
    }
    let mut actor_data = firered_native_prototype::actors::Data::source();
    // A place of the game's own has an actor map only on the laid world.
    if let Some(laid) = &world.laid {
        laid.lay_actors(&mut actor_data);
    }
    // A save from before 0.7.4: the starter choice it never recorded is worked out, and its lab put right (BL-3113).
    // It can never refuse the save: on any failure the save loads as it was read, with one line in the log.
    if let Some(line) = settle_starter(data, &actor_data, &mut saved.state) {
        eprintln!("{line}");
    }
    for (map_id, templates) in &mut saved.actors {
        let definitions = actor_data.maps.get(map_id).ok_or("Unsupported saved actor map")?;
        if !world.maps.iter().any(|m| &m.id == map_id) {
            return Err("Unsupported saved actor map".into());
        }
        // A person a later version moved to another map or took out (the two Alolan traders left the Cerulean Center for the badge house
        // in 0.17.5) is a saved template for an object the map no longer has: `Actors::load` gives a template to the object it names and
        // to no other, so it holds nothing the game can use. It is left out; every template that remains is still checked.
        templates.retain(|t| {
            let known = definitions.objects.iter().any(|o| o.local_id == t.local_id);
            if !known {
                eprintln!("[saves] the saved person {} of {map_id} is not in that map any more (a later version moved or removed it): left out", t.local_id);
            }
            known
        });
        // BUG-54fe0ad6: a template's cell is any FireRed's scripts can give it, and that is not only a cell of the map. An object template's x and y are
        // s16 (ObjectEventTemplate), and `setobjectxyperm` writes what its script names (SetObjEventTemplateCoords; Actors::command reads the two
        // halfwords as i16 the same way); FireRed's own scripts park people off the map on purpose: CinnabarIsland_OnTransition, while BILL's scene
        // waits (VAR_MAP_SCENE_CINNABAR_ISLAND 1), moves the ferry to (30, 8) or (30, 12) of the 24 x 20 island. So a cell outside the map is kept as
        // it was saved (moved onto the map, the ferry would stand on the island); only a cell no s16 holds is one no FireRed script made.
        let fits = |v: i32| i16::try_from(v).is_ok();
        let mut ids = std::collections::HashSet::new();
        for t in templates.iter() {
            if !ids.insert(t.local_id) || !fits(t.at.0) || !fits(t.at.1) || t.movement >= 0x51 {
                return Err("Invalid saved actor template".into());
            }
        }
    }
    let pos = &saved.exploration_fixture;
    let map = world.maps.iter().find(|m| m.id == pos.map).ok_or("Unsupported saved map")?;
    if !map.terrain_walkable(pos.cell)
        || ![Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0), Cell(1, 1), Cell(-1, 1), Cell(1, -1), Cell(-1, -1)].contains(&pos.facing)
    {
        return Err("Invalid saved location".into());
    }
    Ok(saved)
}

impl Session {
    /// E-2 and E-2b (D-308 point 2, D-360): the game's numbers follow its rules (its MODERN BATTLES row). When the two
    /// differ (a save loaded, a new game, the row or the preset changed), the data takes the rules' numbers
    /// (core::Data::use_modern_numbers), every team Pokemon's stats are worked out again from the rules' base stats, as
    /// FireRed's CalculateMonStats does (its HP keeps the damage it had taken). A Pokemon in a box has no stats until
    /// it is taken out, and is worked out then (BoxPokemon::into_pokemon). MP-1: a move's PP is the rules' too; the PP
    /// each Pokemon holds (team and boxes) were counted under `pp_modern`'s numbers, and when those are not the rules'
    /// each Pokemon keeps the PP it has spent (State::keep_pp_spent).
    pub(super) fn follow_rules(&mut self) {
        let modern = self.state.rules().split;
        let numbers_change = modern != self.data.modern_numbers;
        if self.state.pp_modern != modern {
            self.data.use_modern_numbers(self.state.pp_modern);
            let spent = self.state.pp_spent(&self.data);
            self.data.use_modern_numbers(modern);
            self.state.keep_pp_spent(&self.data, &spent);
            self.state.pp_modern = modern;
        }
        if !numbers_change && self.state.stats_modern == Some(modern) {
            return;
        }
        self.data.use_modern_numbers(modern);
        let Session { data, state, .. } = self;
        let shedinja = match data.id("SPECIES_SHEDINJA") {
            Ok(id) => id,
            Err(e) => {
                eprintln!("[rules] the team's stats could not be worked out again: {e}");
                return;
            }
        };
        let mut worked_out = true;
        for p in &mut state.party {
            // The hit points keep what they were by the change of the most HP, never below 1 for one that stood and never above the new most
            // (FireRed's own CalculateMonStats formula wraps a 16-bit number when a preset's base HP is lower, which a change of rules must not do).
            let (hp, old_max) = (i32::from(p.hp), i32::from(p.stats[0]));
            if let Err(e) = p.recalculate(data) {
                eprintln!("[rules] a team Pokemon's stats could not be worked out again: {e}");
                worked_out = false;
            } else if hp != 0 && p.species != shedinja {
                p.hp = (hp + i32::from(p.stats[0]) - old_max).clamp(1, i32::from(p.stats[0])) as u16;
            }
        }
        // Only when every Pokemon's stats were worked out: otherwise the flag stays and the next frame tries again.
        if worked_out {
            state.stats_modern = Some(modern);
        }
    }
    /// The RUNNING SHOES, split by preset (the owner's choice, 2026-12-04). ONE rule, run every frame and when a save is loaded:
    /// the shoes are the player's while FireRed's flag (FLAG_SYS_B_DASH) is set, and the flag is set while the rules are not FireRed
    /// original's (`Rules::shoes_from_start`), with the aide's Pewter scene done without playing (`State::give_running_shoes`). So a new
    /// game under Modern runs from the first step, FireRed original from the aide, Original to Modern gives them, and Modern to
    /// Original keeps them: nothing here ever takes the shoes away. A save written before this change has `running_shoes` on
    /// whatever its rules: it ran, and keeps running (the gate is only ever raised). True when the shoes were given just now.
    pub fn follow_shoes(&mut self, game: &mut Game) -> bool {
        let given = self.state.follow_running_shoes();
        if self.state.has_running_shoes() {
            game.running_shoes = true;
        }
        given
    }
    /// The player's own change of the rules (the PRESET row): Modern to FireRed original before the aide's scene point takes the shoes
    /// back (State::take_back_rules_shoes), so FireRed's scene gives them; every other change keeps what he has. A load never comes here.
    pub fn switch_rules(&mut self, game: &mut Game, rules: firered_native_prototype::core::Rules) {
        use firered_native_prototype::core::Preset;
        let before = self.state.rules().preset();
        self.state.rules = Some(rules);
        if before != Preset::FireRed && rules.preset() == Preset::FireRed && self.state.take_back_rules_shoes() {
            game.running_shoes = false;
        }
    }
    /// Whether `follow_shoes` would change anything (the frame's check, so a quiet frame touches nothing).
    pub fn shoes_pending(&self, game: &Game) -> bool {
        let has = self.state.has_running_shoes();
        (self.state.rules().shoes_from_start() && !has) || (has && !game.running_shoes)
    }
    fn recovery_path(&self) -> PathBuf {
        recovery_path(&self.path)
    }
    /// Start a new game over this save (the packaged check's): written like any save, so the old one is replaced
    /// only once the new one is whole; the old game's autosave goes with it. No copy is kept (D-281).
    pub fn reset(&mut self, game: &mut Game, enabled: bool) -> Result<(), String> {
        let old_state = self.state.clone();
        let old_actors = std::mem::take(&mut self.actors);
        let old_initialized = self.actor_initialized;
        self.actor_initialized = false;
        let mut fresh = game.clone();
        fresh.flags.clear();
        fresh.inventory.clear();
        fresh.dialogue = None;
        fresh.pending_script = None;
        fresh.script_locked = false;
        self.state = new_state(&self.data, new_game_seed(&[]));
        if let Err(e) = self.store(&self.path.clone(), &fresh) {
            self.state = old_state;
            self.actors = old_actors;
            self.actor_initialized = old_initialized;
            return Err(e);
        }
        let _ = finish_writing(&self.recovery_path());
        let _ = std::fs::remove_file(self.recovery_path());
        *game = fresh;
        self.active = enabled;
        self.unreadable = false;
        self.error.clear();
        Ok(())
    }
    pub fn open(path: PathBuf, enabled: bool, game: &mut Game, world: &World) -> Self {
        Self::open_with_seed(path, enabled, game, world, new_game_seed(&[]))
    }
    pub fn open_with_seed(path: PathBuf, enabled: bool, game: &mut Game, world: &World, seed: u32) -> Self {
        let data = Data::source();
        let state = new_state(&data, seed);
        let mut session = Self {
            data,
            state,
            actors: Default::default(),
            actor_initialized: false,
            path,
            active: enabled,
            unreadable: false,
            unreadable_at: None,
            loaded_from: None,
            error: String::new(),
            notice: None,
            sounds: Vec::new(),
            autosave: false,
            saved: None,
            save_failed: false,
            party_lent: false,
            quest: firered_native_prototype::quest_log_hook::Hook::by_events(),
            departure: Default::default(),
            last_map: String::new(),
            wild_run: Default::default(),
            recap: Default::default(),
            box_naming: None,
            converted: false,
            rehomed: false,
            standing: Default::default(),
            loaded_standing: None,
            new_world: world.laid.is_some(),
            autosave_kept: false,
        };
        // An autosave of the new world is left as it is by a game on the old maps.
        session.autosave_kept = std::fs::read(session.recovery_path()).is_ok_and(|bytes| needs_new_maps(&bytes, world));
        // A new game is Modern: AUTOSAVE on (H-16). A loaded save sets it from its own rules.
        session.autosave = session.state.rules().autosave();
        if !enabled {
            return session;
        }
        let save = if session.path.exists() {
            match read_save(&session.path, &session.data, world) {
                Ok(saved) => Some(saved),
                // Not a damaged save: the one previous file is older and is not loaded in its place, and a SAVE over it keeps it as that file.
                Err(e) if e == NEEDS_NEW_MAPS => {
                    session.error = e;
                    None
                }
                Err(e) => {
                    session.unreadable = true;
                    session.unreadable_at = Some(session.path.clone());
                    // V3-5: tried from its one previous file; that file stays the guard until a save succeeds.
                    match previous_of(&session.path).and_then(|p| read_save(&p, &session.data, world).ok()) {
                        Some(saved) => {
                            session.notice = Some((DAMAGED_LINE.into(), 480.));
                            Some(saved)
                        }
                        None => {
                            session.error = format!("Your save could not be read ({e}).");
                            None
                        }
                    }
                }
            }
        } else {
            None
        };
        if let Some(saved) = save {
            match session.apply(saved, game, world) {
                Ok(()) => {
                    session.loaded_from = Some(session.path.clone());
                    if session.autosave_kept && session.autosave && session.notice.is_none() {
                        session.notice = Some((AUTOSAVE_KEPT.into(), 480.));
                    }
                }
                Err(e) => session.error = format!("Your save could not be turned into a story game ({e}). It was not changed."),
            }
        }
        // No question at start any more (the launcher design v2, H-17): CONTINUE loads the newest save and
        // LOAD GAME the others, the autosave among them.
        session
    }
    /// LOAD GAME on the AUTOSAVE (H-5, H-9): the autosave beside `save` and its game. For SAVE 1 to SAVE 3
    /// the game then saves to the manual save it last used (SAVE 1 when it never saved).
    pub fn open_from_autosave(save: &Path, game: &mut Game, world: &World) -> Self {
        use super::files::{MANUAL, Slot, manual_of, path};
        let autosave = recovery_path(save);
        let data = Data::source();
        let found = read_save(&autosave, &data, world);
        let target = match (manual_of(save), found.as_ref().ok().and_then(|s| s.manual)) {
            (Some(_), Some(m)) => path(save.parent().unwrap_or(Path::new("")), Slot::Manual(usize::from(m).clamp(1, MANUAL))),
            _ => save.to_path_buf(),
        };
        let mut session = Self::open(target, true, game, world);
        match found {
            // The autosave's game saves to its own manual save (H-9); one from before 0.7.0 is SAVE 1's.
            Ok(saved) => {
                // Review F1: that SAVE is this game's own only while it is empty or holds this same game (its
                // trainer ID); another game saved there since is asked about first (V3-3), not overwritten.
                let own = !session.path.exists()
                    || read_save(&session.path, &session.data, world).is_ok_and(|s| s.state.trainer_id == saved.state.trainer_id);
                match session.apply(saved, game, world) {
                    Ok(()) => session.loaded_from = own.then(|| session.path.clone()),
                    Err(e) => session.error = format!("The autosave could not be turned into a story game ({e}). It was not changed."),
                }
            }
            Err(e) => session.error = format!("The autosave could not be read ({e})."),
        }
        session
    }
    /// NEW GAME (H-7): a new game that saves to `save` when the player chooses SAVE; nothing is read or written now.
    /// It is always a Story game (Y-8): FREE PLAY has left the game.
    pub fn new_game(save: PathBuf, game: &mut Game, world: &World) -> Self {
        let mut session = Self::open_with_seed(save, false, game, world, new_game_seed(&[]));
        session.state.play = Some(Play::Story);
        session.active = true;
        session
    }
    /// The launcher's NEW GAME: the game placed where FireRed begins one (Game::new_game, by the intro import), then the
    /// session as `new_game` makes it.
    pub fn begin(save: PathBuf, game: &mut Game, world: &World, intro: &firered_native_prototype::intro::Intro) -> Self {
        *game = Game::new_game(world, intro);
        Self::new_game(save, game, world)
    }
    /// The state-maker's new Story game (state_maker.rs): as NEW GAME starts one, with the seed the recipe names, so the same recipe
    /// makes the same state. `game` is already the new game's (`Game::new_game`).
    pub(super) fn new_game_made(game: &mut Game, world: &World, seed: u32) -> Result<Self, String> {
        let mut session = Self::open_with_seed(PathBuf::new(), false, game, world, seed);
        session.state.play = Some(Play::Story);
        session.active = true;
        // FireRed's first field frame: EventScript_ResetAllMapFlags (field_screen.rs runs it when `actor_initialized` is false). It runs here,
        // BEFORE the recipe, and the state is saved as initialized: left to LOAD GAME it would run after the recipe and set again every hide
        // flag the recipe cleared (OAK, BILL and MR. FUJI would come back hidden).
        let field = firered_native_prototype::field::Data::source();
        let mut reset = firered_native_prototype::field::Vm::start(&field, "EventScript_ResetAllMapFlags")?;
        if reset.run(&field, &session.data, &mut session.state, 1024)? != firered_native_prototype::field::Step::End {
            return Err("Map initialization did not finish".into());
        }
        session.actor_initialized = true;
        Ok(session)
    }
    /// The state-maker's write (state_maker.rs): the game's own save of this state, to `out` only (written beside it, then moved in).
    /// It never touches the file this game was read from, makes no previous file, and is no save of the game's own.
    pub(super) fn write_made(&mut self, out: &Path, game: &Game) -> Result<(), String> {
        self.absorb_fixture_items(game);
        self.state.validate(&self.data)?;
        let bytes = serde_json::to_vec_pretty(&self.save_of(game, now_secs())).map_err(|e| e.to_string())?;
        let pending = out.with_extension("pending");
        std::fs::write(&pending, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(pending, out).map_err(|e| e.to_string())
    }
    /// Loads `saved` as the running game. A save FREE PLAY or an older version made (no `play` mark, or "Free") is first turned into a story
    /// save (`to_story`); where that fails nothing is loaded and the save file is untouched.
    fn apply(&mut self, mut saved: Save, game: &mut Game, world: &World) -> Result<(), String> {
        self.converted = to_story(&mut saved, &self.data, world)?;
        self.rehomed = saved.rehomed;
        // The avatar's state is in the save (0.13.0): he is on the Pokemon he rode while it is still in its slot and has not fainted\n        // (RD-8) and the map allows riding; else on foot. Whatever the running game was riding goes.\n        game.mount = None;
        // A running sky is over: a load puts him on the ground where the save was made (flight.rs FL-13).
        game.sky = None;
        game.map = saved.exploration_fixture.map;
        game.position = saved.exploration_fixture.cell;
        game.facing = saved.exploration_fixture.facing;
        game.running_shoes = saved.exploration_fixture.running_shoes;
        let party: Vec<(u16, u32, u16)> = saved.state.party.iter().map(|m| (m.species, m.personality, m.hp)).collect();
        game.mount = saved.exploration_fixture.mount.filter(|m| m.still_ridden(&party) && world.map(&game.map).allow_cycling);
        game.elevation = world.map(&game.map).elevation(game.position);
        game.previous = (game.map.clone(), game.position);   // a loaded player is set down: previous coords are the current ones (FireRed sets both)
        // The scripts-off Route 1 Potion is in the real bag; only its "picked up" mark goes to the field.
        if saved.state.events.flag_get(0x230) {
            game.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
        }
        game.escape_warp = saved.state.escape_warp.as_ref().map(|w| (w.map.clone(), Cell(w.cell[0], w.cell[1])));
        game.dynamic_warp = saved.state.dynamic_warp.as_ref().map(|w| (w.map.clone(), Cell(w.cell[0], w.cell[1])));
        self.state = saved.state;
        // A loaded save is a map loaded: FireRed's ClearTempFieldEventData, so a temporary flag a 0.10.0 save kept past its map
        // visit (OAK's SHOWED_OAK_COMPLETE_DEX, FLAG_TEMP_2) is repaired here.
        self.state.map_loaded();
        // A save from v0.17.0 to v0.20.6 holds a ticket the Hall of Fame gave without its ship's flag: Vermilion's sailor never offered the island.
        self.state.repair_event_ticket_flags(&self.data);
        // A save from before 0.6.0 has no rules: it moves to Modern, and says so once (RULES 2a).
        if self.state.rules.is_none() {
            self.state.rules = Some(firered_native_prototype::core::Rules::modern());
            self.notice = Some((RULES_LINE.into(), 480.));
        } else if let Some(rules) = self.state.rules.as_mut() {
            // A save from 0.6.0 has no AUTOSAVE row: it takes its preset's value, and says so once if on.
            let autosave = rules.fill_missing() && rules.autosave();
            // A save from before 0.8.0 has no EXP. SHARE row: ON for the old Modern set, said once (ES-6).
            let exp_share = rules.fill_exp_share();
            // A save from before 0.10.1 has no CATCH FORMULA row: MODERN for the old Modern set, said once (CT-6a).
            let catch_formula = rules.fill_catch_formula();
            // A save from before the row has no POISON IN THE FIELD: OFF for the old Modern set, said once (BL-3217).
            let poison_field = rules.fill_poison_field();
            let lines: Vec<&str> = [(autosave, AUTOSAVE_LINE), (exp_share, EXP_SHARE_LINE), (catch_formula, CATCH_FORMULA_LINE), (poison_field, POISON_FIELD_LINE)].iter().filter(|(on, _)| *on).map(|(_, l)| *l).collect();
            if !lines.is_empty() {
                self.notice = Some((lines.join(" "), 480.));
            }
        }
        self.autosave = self.state.rules().autosave();
        self.standing = Default::default();
        self.loaded_standing = (!saved.standing.is_empty()).then(|| (game.map.clone(), saved.standing));
        self.actors = saved.actors;
        self.actor_initialized = saved.actor_initialized;
        Ok(())
    }
    /// The card for a game just turned into a story game: the pages for the field's text box, `None` for any other game. It is up
    /// each time an old file is loaded; once the game has been saved the file is an ordinary story save.
    pub(super) fn converted_card(&self) -> Option<Vec<String>> {
        if !self.converted {
            return self.rehomed.then(|| vec![REHOMED_LINE.into()]);
        }
        let last = if self.state.party.is_empty() { CONVERTED_START } else { CONVERTED_GO_ON };
        Some(vec![CONVERTED_LINE.into(), last.into()])
    }
    /// One bag (T1): the scripts-off game's Route 1 Potion goes into the real bag when picked up.
    fn absorb_fixture_items(&mut self, game: &Game) {
        if game.flags.contains("FLAG_GOT_POTION_ON_ROUTE_1") && !self.state.events.flag_get(0x230) {
            let id = self.data.ids["ITEM_POTION"];
            if self.state.bag.add(&self.data, &mut self.state.events, id, 1) {
                self.state.events.flag_set(0x230);
            }
        }
    }
    fn store(&mut self, path: &Path, game: &Game) -> Result<(), String> {
        finish_writing(path)?;
        let bytes = self.save_bytes(game)?;
        self.write_save(path, bytes)
    }
    /// The save of the game as it is now.
    fn save_bytes(&mut self, game: &Game) -> Result<Vec<u8>, String> {
        encode(&self.save_record(game)?)
    }
    /// The people a save made in `map` keeps: the loaded save's while the field has not made them yet, else as they stand.
    fn standing_in(&self, map: &str) -> Vec<firered_native_prototype::actors::Standing> {
        let (of, people) = self.loaded_standing.as_ref().unwrap_or(&self.standing);
        if of == map { people.clone() } else { Vec::new() }
    }
    /// What `save_bytes` writes down, not yet written down.
    fn save_record(&mut self, game: &Game) -> Result<Save, String> {
        // QuestLog_CutRecording: the scene under way is kept as it stands, with the save (quest_log.c SaveQuestLogData).
        self.quest.cut(&mut self.state.quest_log);
        self.absorb_fixture_items(game);
        let position = Position::capture(game);
        self.state.play = Some(Play::Story);
        self.state.map = position.map.clone();
        self.state.position = [position.cell.0, position.cell.1];
        self.state.escape_warp = game.escape_warp.as_ref().map(|(map, c)| firered_native_prototype::core::EscapeWarp { map: map.clone(), cell: [c.0, c.1] });
        self.state.dynamic_warp = game.dynamic_warp.as_ref().map(|(map, c)| firered_native_prototype::core::EscapeWarp { map: map.clone(), cell: [c.0, c.1] });
        self.state.validate(&self.data)?;
        let saved = Save {
            save_format: format_of(self.new_world),
            saved_at: now_secs(),
            state: self.state.clone(),
            exploration_fixture: position,
            actors: self.actors.clone(),
            actor_initialized: self.actor_initialized,
            standing: self.standing_in(&game.map),
            manual: super::files::manual_of(&self.path).map(|n| n as u8),
            rehomed: false,
        };
        Ok(saved)
    }
    fn write_save(&mut self, path: &Path, bytes: Vec<u8>) -> Result<(), String> {
        // V3-5: write a temporary file, keep the save it replaces as the one previous file, then move the new one
        // in. A save that could not be read does not replace its previous file (the last good one). The AUTOSAVE
        // keeps none (V3-13).
        let pending = path.with_extension("pending");
        std::fs::write(&pending, bytes).map_err(|e| e.to_string())?;
        if path == self.path {
            if path.exists() && !self.unreadable {
                if let Some(previous) = previous_of(path) {
                    std::fs::copy(path, previous).map_err(|e| format!("could not keep the previous save: {e}"))?;
                }
            }
            self.unreadable = false;
            self.unreadable_at = None;
        }
        std::fs::rename(pending, path).map_err(|e| e.to_string())?;
        Ok(())
    }
    /// What the save holds, for the update test (`--save-report`): the team, the bag, money, place and
    /// wake-up place.
    pub fn report(&self, game: &Game) -> serde_json::Value {
        let party: Vec<serde_json::Value> = self
            .state
            .party
            .iter()
            .map(|m| {
                serde_json::json!({
                    "species": m.species, "level": m.level, "experience": m.experience,
                    "hp": m.hp, "max_hp": m.stats[0], "nickname": m.nickname,
                })
            })
            .collect();
        let bag: Vec<serde_json::Value> = self
            .state
            .bag
            .pockets
            .iter()
            .flatten()
            .filter(|s| s.item != 0)
            .map(|s| serde_json::json!([s.item, s.quantity]))
            .collect();
        let in_pc = self.state.storage.boxes.iter().flatten().filter(|s| s.is_some()).count();
        serde_json::json!({
            "party": party, "bag": bag, "money": self.state.money, "in_pc": in_pc,
            "map": game.map, "position": [game.position.0, game.position.1], "respawn": self.state.respawn,
            "error": self.error,
        })
    }
    /// Test runs only: saving on, to a file of the run's own, so the Team smoke can show the overwrite
    /// question and the saved line (`None` turns saving off again).
    pub fn save_for_test(&mut self, path: Option<PathBuf>) {
        self.active = path.is_some();
        if let Some(p) = path {
            self.path = p;
        }
    }
    /// A saved file exists (SAVE then asks FireRed's overwrite question, BL-2862).
    pub fn has_save(&self) -> bool {
        self.active && self.path.is_file()
    }
    /// The manual save SAVE writes (1 to 3), or None for a file that is not one (tests).
    pub fn manual(&self) -> Option<usize> {
        super::files::manual_of(&self.path).filter(|_| self.active)
    }
    /// The folder the saves are in.
    pub fn folder(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }
    /// SAVE's menu (V3-7): the manual save the next save writes.
    pub fn choose_manual(&mut self, n: usize) {
        if self.manual().is_none() || !(1..=super::files::MANUAL).contains(&n) {
            return;
        }
        self.path = super::files::path(&self.folder(), super::files::Slot::Manual(n));
        self.unreadable = self.unreadable_at.as_ref() == Some(&self.path);
    }
    /// The game's state at this instant in the save's own format, written nowhere and changing nothing (a
    /// report's state.json, RP-5: a developer can start the game from it).
    pub fn snapshot(&self, game: &Game) -> Result<Vec<u8>, String> {
        serde_json::to_vec_pretty(&self.save_of(game, now_secs())).map_err(|e| e.to_string())
    }
    /// What a save written now would hold, with this time on it.
    fn save_of(&self, game: &Game, saved_at: u64) -> Save {
        let position = Position::capture(game);
        let mut state = self.state.clone();
        state.play = Some(Play::Story);
        state.map = position.map.clone();
        state.position = [position.cell.0, position.cell.1];
        state.escape_warp = game.escape_warp.as_ref().map(|(map, c)| firered_native_prototype::core::EscapeWarp { map: map.clone(), cell: [c.0, c.1] });
        state.dynamic_warp = game.dynamic_warp.as_ref().map(|(map, c)| firered_native_prototype::core::EscapeWarp { map: map.clone(), cell: [c.0, c.1] });
        Save {
            save_format: format_of(self.new_world),
            saved_at,
            state,
            exploration_fixture: position,
            actors: self.actors.clone(),
            actor_initialized: self.actor_initialized,
            standing: self.standing_in(&game.map),
            manual: None,
            rehomed: false,
        }
    }
    /// A mark of everything a save holds, but the time it was written and the play time counting up: two marks are equal
    /// when nothing the save holds has changed (a step, an item, a flag, a Pokemon, a save's place). One function reads the
    /// whole content, so no change can reach the save without reaching the mark.
    fn content_mark(&self, game: &Game) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let mut save = self.save_of(game, 0);
        // People walk and turn by themselves: that is no change the player made.
        save.standing.clear();
        save.state.play_seconds = 0;
        // The game's clock counts up like the play time: it is not a change the player made.
        save.state.day_time = 0;
        let bytes = serde_json::to_vec(&save).ok()?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hasher);
        Some(hasher.finish())
    }
    /// QUIT THE GAME asks FireRed's save question unless the game was saved in the last minute, or nothing a save holds has
    /// changed since it was saved. Never skipped after a save that failed, nor in a game that has not been saved (or cannot be).
    pub fn quit_question_needed(&self, game: &Game) -> bool {
        if !self.active || self.save_failed {
            return true;
        }
        let Some((mark, at)) = self.saved else { return true };
        at.elapsed() >= QUIT_QUIET && self.content_mark(game) != Some(mark)
    }
    /// Whether SAVE `n` holds this game's own save (the one it came from or last saved to): saving there asks
    /// FireRed's question; any other filled save is another game's (V3-3) or cannot be read (V3-10).
    pub fn is_own(&self, n: usize) -> bool {
        self.loaded_from.as_deref() == Some(super::files::path(&self.folder(), super::files::Slot::Manual(n)).as_path())
    }
    /// Save now (SAVE or F5). Returns FireRed's line for the text box (save.inc gText_PlayerSavedTheGame).
    /// Over another game's save (asked first, V3-3 / V3-10) nothing of that game is left: once this save is
    /// whole, the previous file holding it is deleted too.
    /// The line a save the player asked for leaves in the text box, and its sound: "saved the game" plays `SE_SAVE` and a failure `SE_BOO` as the line is
    /// printed (start_menu.c 821 and 841). An autosave is the game's own and is silent: it does not come through here.
    pub fn say_saved(&mut self, saved: &Result<String, String>) {
        let ok = saved.is_ok();
        let line = saved.clone().unwrap_or_else(|e| format!("Could not save: {e}"));
        self.notice = Some((line, if ok { SAVE_LINE_FRAMES } else { NOTE_FRAMES }));
        self.sounds.push(save_hook(ok));
    }
    pub fn save_now(&mut self, game: &Game) -> Result<String, String> {
        if !self.active {
            return Err("Saving is off for this run".into());
        }
        if self.party_lent {
            return Err("Close the summary first".into());
        }
        // Another game's save (by its trainer ID; review N1: an older save of this same game is not one, and keeps
        // its previous file, which holds nothing of another game).
        let same_game = std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v["state"]["trainer_id"].as_u64())
            .is_some_and(|id| id == u64::from(self.state.trainer_id));
        let another = self.path.is_file() && self.loaded_from.as_ref() != Some(&self.path) && !same_game;
        if let Err(e) = self.store(&self.path.clone(), game) {
            self.save_failed = true;
            return Err(e);
        }
        self.save_failed = false;
        self.saved = self.content_mark(game).map(|mark| (mark, std::time::Instant::now()));
        if another {
            if let Some(previous) = previous_of(&self.path) {
                let _ = std::fs::remove_file(previous);
            }
        }
        self.loaded_from = Some(self.path.clone());
        // The one autosave is left as it is: it may be another game's (H-3), and CONTINUE takes the newer.
        Ok(format!("{} saved the game.", self.state.player_name()))
    }
    /// The same, its file work on a thread of its own (BUG-24511ded: a map change makes one due, and the write held that frame). The record is taken here, from the
    /// game as it is now; it is turned into bytes and written on that thread.
    pub fn save_recovery_behind(&mut self, game: &Game) -> Result<(), String> {
        if !self.active || !self.autosave || self.autosave_kept {
            return Ok(());
        }
        let (path, record) = (self.recovery_path(), self.save_record(game)?);
        finish_writing(&path)?;
        let file = path.clone();
        let write = std::thread::spawn(move || {
            let bytes = encode(&record)?;
            #[cfg(test)]
            ENCODED_ON.lock().unwrap_or_else(|e| e.into_inner()).push((path.clone(), std::thread::current().id()));
            let pending = path.with_extension("pending");
            std::fs::write(&pending, bytes).and_then(|()| std::fs::rename(&pending, &path)).map_err(|e| e.to_string())
        });
        WRITING.lock().unwrap_or_else(|e| e.into_inner()).push((file, write));
        Ok(())
    }
    /// The quiet recovery point (never asked for; see the module notes).
    pub fn save_recovery(&mut self, game: &Game) -> Result<(), String> {
        if !self.active || !self.autosave || self.autosave_kept {
            return Ok(());
        }
        self.store(&self.recovery_path(), game)
    }
}

/// A save record as the file's bytes.
fn encode(saved: &Save) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())
}

/// The thread each autosave was turned into bytes on, by file.
#[cfg(test)]
static ENCODED_ON: std::sync::Mutex<Vec<(PathBuf, std::thread::ThreadId)>> = std::sync::Mutex::new(Vec::new());

/// The autosaves on their way to the disk, by file: every other write, read or removal of that file waits for its own (`finish_writing`).
static WRITING: std::sync::Mutex<Vec<(PathBuf, std::thread::JoinHandle<Result<(), String>>)>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
fn writing(path: &Path) -> bool {
    WRITING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(p, _)| p == path)
}

pub(super) fn finish_writing(path: &Path) -> Result<(), String> {
    let mut all = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = all.iter().position(|(p, _)| p == path) else { return Ok(()) };
    let (_, write) = all.remove(i);
    drop(all);
    write.join().unwrap_or_else(|_| Err("the write did not finish".to_string()))
}

/// A quiet moment for a recovery point: no battle, no script, no dialogue, no step under way (BL-2948).
/// A recovery point written at any other time would bring the player back into the middle of it.
pub(super) fn quiet(in_battle: bool, game: &Game) -> bool {
    !in_battle && !game.busy() && game.dialogue.is_none()
}

/// The one previous file of a save (V3-5): `<save>.bak`; none for an autosave (V3-13).
pub(super) fn previous_of(save: &Path) -> Option<PathBuf> {
    let name = save.file_name()?.to_string_lossy();
    (!name.ends_with(".recovery.json")).then(|| save.with_extension("bak"))
}

/// The autosave beside a save. SAVE 1 to SAVE 3 share one AUTOSAVE, today's `native-state.recovery.json`
/// (the launcher design v2, H-3); any other file (the tests' and the packaged check's) has its own.
pub(super) fn recovery_path(save: &Path) -> PathBuf {
    match super::files::manual_of(save) {
        Some(_) => super::files::path(save.parent().unwrap_or(Path::new("")), super::files::Slot::Autosave),
        None => save.with_extension("recovery.json"),
    }
}

/// The game time one update feeds the game's clock, as main.rs feeds its ticks (`s.accumulator`): a replay gives one frame (1 / TICK_HZ) whatever the game
/// speed, otherwise the wall clock's delta cut at a quarter of a second (a slow screen) and scaled by the game speed.
pub(super) fn game_time_of(replay: bool, delta: f64, speed: f64) -> f64 {
    if replay { 1. / super::TICK_HZ } else { delta.min(0.25) * speed }
}

/// The game frames in `game_time` seconds of the game's clock (a frame is 1 / TICK_HZ), with the part of a frame not yet over kept in `carry`.
pub(super) fn game_frames_in(carry: &mut f64, game_time: f64) -> u32 {
    let frame = 1. / super::TICK_HZ;
    *carry += game_time;
    let frames = (*carry / frame).floor();
    *carry -= frames * frame;
    frames as u32
}

/// The text box note's life, counted in game frames: it goes when its frames are used up, whatever the wall clock did meanwhile. While the box is still
/// printing the line (`printing`), its frames are not counted: FireRed waits after the print (start_menu.c 818-829), not during it. At game speed 4 the
/// frames pass four times as fast, as the game's do.
pub(super) fn count_notice_down(notice: &mut Option<(String, f32)>, carry: &mut f64, game_time: f64, printing: bool) {
    let frames = game_frames_in(carry, game_time);
    if printing {
        return;
    }
    if let Some((_, left)) = notice {
        *left -= frames as f32;
        if *left <= 0. {
            *notice = None;
        }
    }
}

/// Recovery moments: after a battle, a heal or a map change (never during a battle or a dialogue), and
/// the one-bag sync. Also counts down the text box notice.
pub(super) fn update(
    mut session: ResMut<Session>,
    simulation: Res<Simulation>,
    battle: Res<super::battle_screen::Screen>,
    (field, director): (Res<super::field_screen::Field>, Res<super::battle_director::Director>),
    time: Res<Time>,
    mut last: Local<Option<(String, bool, u32)>>,
    mut due: Local<bool>,
    prefs: Res<Preferences>,
    replay: Res<super::smoke::Replay>,
    printer: Res<super::field_hud::BoxPrinter>,
    mut clock: Local<f64>,
) {
    let game_time = game_time_of(replay.enabled, time.delta_secs_f64(), f64::from(prefs.game_speed));
    count_notice_down(&mut session.notice, &mut clock, game_time, printer.printing());
    let game = &simulation.game;
    let hp: u32 = session.state.party.iter().map(|m| u32::from(m.hp)).sum();
    let now = (game.map.clone(), battle.active, hp);
    if let Some((map, in_battle, old_hp)) = last.as_ref() {
        let battle_ended = *in_battle && !battle.active;
        let healed = !battle.active && !*in_battle && hp > *old_hp;
        if *map != game.map || battle_ended || healed {
            *due = true;
        }
    }
    *last = Some(now);
    if *due && !session.party_lent && super::field_screen::may_save(&field, game, battle.active, director.returning()) {
        *due = false;
        if let Err(e) = session.save_recovery_behind(game) {
            session.error = format!("The autosave could not be written: {e}");
        }
    }
}

/// On a normal exit, a last recovery point, only at a quiet moment (BL-2948): leaving mid-battle or while a
/// script runs keeps the one written at the last quiet moment.
pub(super) fn on_exit(
    mut exits: MessageReader<AppExit>,
    mut session: ResMut<Session>,
    simulation: Res<Simulation>,
    battle: Res<super::battle_screen::Screen>,
    prefs: Res<Preferences>,
    (field, director): (Res<super::field_screen::Field>, Res<super::battle_director::Director>),
) {
    if exits.read().next().is_some() && !prefs.menu && !session.party_lent && super::field_screen::may_save(&field, &simulation.game, battle.active, director.returning()) {
        let _ = session.save_recovery(&simulation.game);
    }
}

/// Startup integration only (packaged --check): save, load, recovery, reset, and a bad file kept.
pub(super) fn check_world(world: &World, directory: &std::path::Path) -> Result<(), String> {
    let path = directory.join(format!("native-integration-{}.json", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut game = Game::new(world, "pallet");
        let mut session = Session::open_with_seed(path.clone(), true, &mut game, world, 7);
        game.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
        session.actors.insert(
            "pallet".into(),
            vec![firered_native_prototype::actors::Template { local_id: 1, at: Cell(6, 15), movement: 7 }],
        );
        session.actor_initialized = true;
        session.save_now(&game)?;
        let potion = session.data.ids["ITEM_POTION"];
        let in_bag = |s: &Session| s.state.bag.pockets[0].iter().find(|x| x.item == potion).map_or(0, |x| x.quantity);
        if in_bag(&session) == 0 {
            return Err("One bag: the Route 1 Potion did not reach the real bag".into());
        }
        game.facing = Cell(1, 0);
        session.save_now(&game)?;
        let mut restored = Game::new(world, "pallet");
        let mut loaded = Session::open(path.clone(), true, &mut restored, world);
        loaded.autosave = true;
        if !loaded.error.is_empty()
            || Position::capture(&game) != Position::capture(&restored)
            || !restored.flags.contains("FLAG_GOT_POTION_ON_ROUTE_1")
            || in_bag(&loaded) != in_bag(&session)
            || loaded.actors != session.actors
            || !loaded.actor_initialized
        {
            return Err("Save and load did not round-trip".into());
        }
        // An autosave, then loading it (the launcher's LOAD GAME on the AUTOSAVE).
        loaded.autosave = true;
        restored.facing = Cell(0, 1);
        loaded.save_recovery(&restored)?;
        let mut again = Game::new(world, "pallet");
        let mut from_autosave = Session::open_from_autosave(&path, &mut again, world);
        if again.facing != Cell(0, 1) || !from_autosave.error.is_empty() {
            return Err("Loading the autosave did not restore it".into());
        }
        from_autosave.save_now(&again)?;
        // Starting over keeps a backup and clears progress.
        loaded.reset(&mut restored, true)?;
        let mut reset_game = Game::new(world, "pallet");
        let reset = Session::open(path.clone(), true, &mut reset_game, world);
        if !reset.error.is_empty() || !reset_game.flags.is_empty() || reset.state.events.flag_get(0x230) || !reset.actors.is_empty() {
            return Err("Starting a new game did not clear progress".into());
        }
        // A file that cannot be read is kept as it was. With its previous file there (V3-5), that one is loaded and
        // the damaged line said; without one, the error is reported.
        let bytes = b"invalid native save";
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        if let Some(previous) = previous_of(&path).filter(|p| p.exists()) {
            let damaged = Session::open(path.clone(), true, &mut restored, world);
            if !damaged.error.is_empty()
                || damaged.notice.as_ref().map(|n| n.0.as_str()) != Some(DAMAGED_LINE)
                || std::fs::read(&path).map_err(|e| e.to_string())? != bytes
            {
                return Err("A damaged save was not loaded from its previous file".into());
            }
            std::fs::remove_file(previous).map_err(|e| e.to_string())?;
        }
        let rejected = Session::open(path.clone(), true, &mut restored, world);
        if rejected.error.is_empty() || std::fs::read(&path).map_err(|e| e.to_string())? != bytes {
            return Err("An unreadable save was not kept".into());
        }
        Ok(())
    })();
    for f in [path.clone(), path.with_extension("pending"), path.with_extension("bak"), recovery_path(&path), recovery_path(&path).with_extension("pending")] {
        let _ = std::fs::remove_file(f);
    }
    if let Ok(entries) = std::fs::read_dir(directory) {
        // Every copy this check's save left (a reset's, an autosave kept aside): nothing of it may stay in the
        // game folder, or uninstall cannot remove the folder.
        let prefix = format!("native-integration-{}.", std::process::id());
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && name.ends_with(".bak") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    /// The line a save leaves ("RED saved the game.") stays 60 game frames, as FireRed's dialog waits them (start_menu.c SetSaveDialogDelayTo60Frames 668,
    /// SaveDialog_Wait60FramesOrAButtonHeld 671-687): after 59 frames of the game's clock it is there, after the 60th it is gone.
    #[test]
    fn the_save_line_lasts_sixty_game_frames() {
        assert_eq!(SAVE_LINE_FRAMES, 60.);
        let frame = 1. / firered_native_prototype::TICK_HZ;
        let (mut notice, mut carry) = (Some(("RED saved the game.".to_string(), SAVE_LINE_FRAMES)), 0.);
        // While the box is still printing it nothing is counted: FireRed waits its 60 frames after the print.
        for _ in 0..100 {
            count_notice_down(&mut notice, &mut carry, game_time_of(false, frame, 1.), true);
        }
        assert_eq!(notice.as_ref().map(|n| n.1), Some(SAVE_LINE_FRAMES), "nothing counted while printing");
        for n in 1..=59 {
            count_notice_down(&mut notice, &mut carry, game_time_of(false, frame, 1.), false);
            assert!(notice.is_some(), "still shown after {n} frames");
        }
        count_notice_down(&mut notice, &mut carry, game_time_of(false, frame, 1.), false);
        assert!(notice.is_none(), "gone after the 60th frame");
    }

    /// A slow screen (a frame of five seconds) does not use the line up: the game's clock cuts a frame's time at a quarter of a second as its ticks do, so a
    /// frame like that is 14 game frames, and the line is still there after four of them (about 59 game frames) and gone after the fifth. The 4 s of the wall
    /// clock that the line used to last had run out after one.
    #[test]
    fn a_slow_screen_does_not_use_the_save_line_up() {
        let (mut notice, mut carry) = (Some(("RED saved the game.".to_string(), SAVE_LINE_FRAMES)), 0.);
        for n in 1..=4 {
            count_notice_down(&mut notice, &mut carry, game_time_of(false, 5., 1.), false);
            assert!(notice.is_some(), "after {n} slow frames");
        }
        count_notice_down(&mut notice, &mut carry, game_time_of(false, 5., 1.), false);
        assert!(notice.is_none(), "after the fifth");
        // At game speed 2 the game's frames come twice as fast.
        let (mut fast, mut carry) = (Some(("x".to_string(), SAVE_LINE_FRAMES)), 0.);
        for _ in 0..30 {
            count_notice_down(&mut fast, &mut carry, game_time_of(false, 1. / firered_native_prototype::TICK_HZ, 2.), false);
        }
        assert!(fast.is_none(), "30 frames at speed 2 are 60 game frames");
        // A replay feeds one frame per update whatever the game speed (main.rs gives its ticks the same): 59 updates at speed 2 leave the line, the 60th takes it.
        let (mut replayed, mut carry) = (Some(("x".to_string(), SAVE_LINE_FRAMES)), 0.);
        for n in 1..=59 {
            count_notice_down(&mut replayed, &mut carry, game_time_of(true, 0.5, 2.), false);
            assert!(replayed.is_some(), "after {n} replay updates at speed 2");
        }
        count_notice_down(&mut replayed, &mut carry, game_time_of(true, 0.5, 2.), false);
        assert!(replayed.is_none(), "after the 60th replay update");
    }

    /// AUDIO-CENSUS must-fix 10: a save the player asked for plays SE_SAVE with its line, a failed one SE_BOO and its reason; the line is the same.
    #[test]
    fn a_save_the_player_asked_for_has_its_sound_and_a_failed_one_its_own() {
        use firered_native_prototype::sound_hooks::{Sound, lookup};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-savesound-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&base).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(base.join("s.json"), true, &mut game, &world, 5);
        let saved = session.save_now(&game);
        session.say_saved(&saved);
        assert_eq!(session.sounds, ["save"]);
        assert_eq!(session.notice.as_ref().map(|n| n.1), Some(SAVE_LINE_FRAMES));
        session.sounds.clear();
        session.say_saved(&Err("disk full".into()));
        assert_eq!(session.sounds, ["save.fail"]);
        assert_eq!(session.notice, Some(("Could not save: disk full".to_string(), NOTE_FRAMES)));
        assert_eq!(lookup("save"), Some(Sound::Effect("SE_SAVE")));
        assert_eq!(lookup("save.fail"), Some(Sound::Effect("SE_BOO")));
    }

    /// The owner (2026-12-04): QUIT THE GAME does not ask "Would you like to save the game?" when the game was saved within the last
    /// minute, or when nothing a save holds has changed since it was saved; it asks after a failed save and in a game never saved.
    /// Played through the EXIT menu's own call (`Launcher::quit` with `Session::quit_question_needed`) and the game's own save.
    #[test]
    fn quitting_asks_only_when_the_save_is_old_and_the_game_has_changed() {
        use super::super::launcher::{Act, Launcher};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-quit-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&base).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(base.join("quit.json"), true, &mut game, &world, 5);
        let exit = |session: &Session, game: &Game| {
            let mut title = Launcher::default();
            title.quit(session.quit_question_needed(game));
            // Some(true): the game closes with no question; Some(false): the question is up; None: neither (a fault).
            match (title.asking(), &title.pending) {
                (false, Some(Act::Leave { save: false })) => Some(true),
                (true, None) => Some(false),
                _ => None,
            }
        };
        assert_eq!(exit(&session, &game), Some(false), "a game never saved asks");
        session.save_now(&game).unwrap();
        assert_eq!(exit(&session, &game), Some(true), "saved a moment ago: no question");
        // A step that changes the save, still within the minute: no question; past the minute: asked.
        game.facing = Cell(1, 0);
        assert_eq!(exit(&session, &game), Some(true), "within the minute, whatever changed");
        session.saved.as_mut().unwrap().1 -= std::time::Duration::from_secs(61);
        assert_eq!(exit(&session, &game), Some(false), "changed since a save over a minute old: asked");
        // Saved again and long ago, with only the play time counting up: nothing the save holds has changed.
        session.save_now(&game).unwrap();
        session.saved.as_mut().unwrap().1 -= std::time::Duration::from_secs(61);
        session.state.play_seconds += 90;
        assert_eq!(exit(&session, &game), Some(true), "nothing changed but the clock: no question");
        // A save that failed asks, within the minute too.
        session.path = base.join("no-such-folder").join("quit.json");
        assert!(session.save_now(&game).is_err());
        assert_eq!(exit(&session, &game), Some(false), "after a failed save: asked");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 0.20.0 (TD-4): the game's time of day is part of the save (format 3); a new game starts at ten in the morning, and a save from
    /// before the cycle (format 2, no time in it) comes back at ten.
    #[test]
    fn the_games_time_of_day_is_saved_and_an_older_save_comes_back_at_ten() {
        let world = world();
        let save = firered_native_prototype::TestPath::new(format!("fr3d-daytime-{}.json", firered_native_prototype::test_run_id()));
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(save.clone(), true, &mut game, &world, 5);
        assert_eq!(session.state.day_time, 10 * 3600, "a new game starts at ten in the morning");
        session.state.day_time = 21 * 3600 + 30;
        session.save_now(&game).unwrap();
        let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
        assert_eq!(json["save_format"], 3);
        assert_eq!(json["state"]["day_time"], 21 * 3600 + 30);
        let mut running = Game::new(&world, "pallet");
        let loaded = Session::open(save.clone(), true, &mut running, &world);
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        assert_eq!(loaded.state.day_time, 21 * 3600 + 30, "the time is what was saved");
        // The same save as format 2 made it: no time in it.
        json["save_format"] = 2.into();
        json["state"].as_object_mut().unwrap().remove("day_time");
        std::fs::write(&save, serde_json::to_vec(&json).unwrap()).unwrap();
        let mut running = Game::new(&world, "pallet");
        let older = Session::open(save.clone(), true, &mut running, &world);
        assert!(older.error.is_empty(), "{}", older.error);
        assert_eq!(older.state.day_time, 10 * 3600, "an older save comes back at ten");
        // The clock is no change the player made: the quit question does not ask for it.
        let before = older.content_mark(&running);
        let mut later = older;
        later.state.day_time += 3600;
        assert_eq!(before, later.content_mark(&running));
        let _ = std::fs::remove_file(save.to_path_buf());
    }
    /// R6 (0.13.0, the owner's ruling): the avatar's state is in the save. A save taken while riding loads on the same Pokemon when it is
    /// still in its slot (its kind and personality) and has not fainted; a save in which it fainted or left the party loads on foot (RD-8),
    /// and so does a map that does not allow riding. The running game's own mount never carries over.
    #[test]
    fn a_save_taken_while_riding_loads_on_the_same_pokemon_or_on_foot() {
        use firered_native_prototype::riding::Mount;
        let world = world();
        let save = firered_native_prototype::TestPath::new(format!("fr3d-ride-{}.json", firered_native_prototype::test_run_id()));
        let mut game = Game::new(&world, "route1");
        let mut session = Session::open_with_seed(save.clone(), true, &mut game, &world, 5);
        let data = &session.data;
        let mut rng = firered_native_prototype::core::Rng { state: 3, calls: 0 };
        let mon = firered_native_prototype::core::Pokemon::create(data, &mut rng, data.ids["SPECIES_ARCANINE"], 30, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap();
        let (species, pid) = (mon.species, mon.personality);
        session.state.party = vec![mon];
        game.mount = Some(Mount::new(species, 8.0, 0, pid));
        session.save_now(&game).unwrap();
        // Another game is running, riding something else; the save is loaded into it: on the saved Pokemon.
        let mut running = Game::new(&world, "route1");
        running.mount = Some(Mount::new(78, 8.4, 2, 99));
        let loaded = Session::open(save.clone(), true, &mut running, &world);
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        assert_eq!(running.mount.map(|m| (m.species, m.slot, m.pid)), Some((species, 0, pid)), "he rides the Pokemon the save had him on");
        // The same save with that Pokemon fainted: on foot.
        let mut fainted = session.state.clone();
        fainted.party[0].hp = 0;
        session.state = fainted;
        session.save_now(&game).unwrap();
        let mut running = Game::new(&world, "route1");
        let _ = Session::open(save.clone(), true, &mut running, &world);
        assert!(running.mount.is_none(), "a fainted Pokemon is not ridden after a load");
        // And with it gone from the party: on foot.
        session.state.party.clear();
        session.save_now(&game).unwrap();
        let mut running = Game::new(&world, "route1");
        let _ = Session::open(save.clone(), true, &mut running, &world);
        assert!(running.mount.is_none(), "a Pokemon that left the party is not ridden after a load");
        let _ = std::fs::remove_file(save.to_path_buf());
    }
    /// BL-3113 (D-296 RB-4, RB-5): a save made before 0.7.4 by the quick start (the choice never recorded, the rival's
    /// ball wrong for CHARMANDER and SQUIRTLE) loads with VAR_STARTER_MON set and the lab right; a new quick start
    /// records both itself.
    #[test]
    fn an_older_quick_start_save_loads_with_its_starter_recorded() {
        use firered_native_prototype::starter::{VAR_STARTER_MON, ball_flag};
        let world = world();
        let actors = firered_native_prototype::actors::Data::source();
        for (choice, var, old_rival_ball) in [(0, 0, 0x2A), (1, 2, 0x28), (2, 1, 0x29)] {
            let save = firered_native_prototype::TestPath::new(format!("fr3d-starter-{}-{choice}.json", firered_native_prototype::test_run_id()));
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::open_with_seed(save.clone(), true, &mut game, &world, 5);
            super::super::slice_start::give(&mut session, choice).unwrap();
            assert_eq!(session.state.events.var_get(VAR_STARTER_MON).unwrap(), var, "give() records it");
            // As 0.7.3's quick start left it.
            session.state.events.var_set(VAR_STARTER_MON, 0).unwrap();
            for kind in firered_native_prototype::starter::BY_VAR {
                session.state.events.flag_clear(ball_flag(&actors, kind).unwrap());
            }
            let mine = firered_native_prototype::starter::BY_VAR[usize::from(var)];
            session.state.events.flag_set(ball_flag(&actors, mine).unwrap());
            session.state.events.flag_set(old_rival_ball);
            session.save_now(&game).unwrap();
            let mut again = Game::new(&world, "pallet");
            let loaded = Session::open(save.clone(), true, &mut again, &world);
            assert!(loaded.error.is_empty(), "{}", loaded.error);
            assert_eq!(loaded.state.events.var_get(VAR_STARTER_MON).unwrap(), var, "choice {choice}");
            let rival = firered_native_prototype::starter::RIVAL_BY_VAR[usize::from(var)];
            for kind in firered_native_prototype::starter::BY_VAR {
                assert_eq!(loaded.state.events.flag_get(ball_flag(&actors, kind).unwrap()), kind == mine || kind == rival, "choice {choice}: {kind}");
            }
            let _ = std::fs::remove_file(save.to_path_buf());
        }
    }

    /// BL-3113 (release review of PR 70): settling the starter record can never refuse a save. With lab data that has
    /// no ball objects, an older save of each starter settles to nothing: its state byte for byte as read, and the line
    /// for the log; with the real data it settles (the test above).
    #[test]
    fn a_save_loads_as_it_was_when_its_starter_cannot_be_settled() {
        use firered_native_prototype::starter::{BY_VAR, VAR_STARTER_MON, FLAG_SYS_POKEMON_GET};
        let world = world();
        let mut no_balls = firered_native_prototype::actors::Data::source();
        for m in no_balls.maps.values_mut() {
            m.objects.retain(|o| !o.script.ends_with("Ball"));
        }
        for choice in 0..3 {
            let save = firered_native_prototype::TestPath::new(format!("fr3d-unsettled-{}-{choice}.json", firered_native_prototype::test_run_id()));
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::open_with_seed(save.to_path_buf(), true, &mut game, &world, 5);
            super::super::slice_start::give(&mut session, choice).unwrap();
            // As 0.7.3 left it: the choice not recorded.
            session.state.events.var_set(VAR_STARTER_MON, 0).unwrap();
            assert!(session.state.events.flag_get(FLAG_SYS_POKEMON_GET));
            let before = serde_json::to_string(&session.state).unwrap();
            let mut state = session.state.clone();
            let line = settle_starter(&session.data, &no_balls, &mut state);
            assert!(line.as_deref().is_some_and(|l| l.contains("could not be settled")), "{line:?} ({})", BY_VAR[0]);
            assert_eq!(serde_json::to_string(&state).unwrap(), before, "choice {choice}: unchanged");
            // The real data settles it.
            let mut real = session.state.clone();
            assert_eq!(settle_starter(&session.data, &firered_native_prototype::actors::Data::source(), &mut real), None);
        }
    }

    // Test 11: real v0.2.0 saves (format 1) still load: team, bag, Pokédex, money, position.
    #[test]
    fn v020_saves_load() {
        let world = world();
        for name in ["v0.2.0-save-a.json", "v0.2.0-save-b.json"] {
            let fixture = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures").join(name);
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-{}-{name}", firered_native_prototype::test_run_id()));
            std::fs::copy(&fixture, &copy).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            assert!(session.error.is_empty(), "{name}: {}", session.error);
            assert!(!session.state.party.is_empty(), "{name}: the team");
            assert!(world.maps.iter().any(|m| m.id == game.map), "{name}: the position");
            let _ = std::fs::remove_file(copy.to_path_buf());
        }
    }

    /// The saves on the owner's PC written before 0.17.5 (D-922, D-923): then the two Alolan traders stood in the Cerulean Center, so the
    /// saves hold a template for each (ids 210 and 211 in `cerulean_center`), and from 0.17.5 they stand in the badge house
    /// (`cerulean_house1`, 469a72a97). A saved person the map no longer has is left out at load; v0.19.2 refused the whole save for it
    /// ("Invalid saved actor template"): SAVE 2, SAVE 3 and the AUTOSAVE showed CAN'T BE READ. Each: its card (place, badges, time).
    const OWNER_SAVES: [(&str, &str, usize, u64); 4] = [
        ("pre-0.18.0-owner-save-1-format-2.json", "Pallet Town", 0, 0),
        ("pre-0.18.0-owner-save-2.json", "Vermilion City", 3, 40671),
        ("pre-0.18.0-owner-save-3.json", "S.S. Anne 1F Corridor", 2, 35063),
        ("pre-0.18.0-owner-autosave.json", "Vermilion City", 3, 41011),
    ];

    #[test]
    fn the_owners_saves_from_before_0_18_0_load_and_give_their_cards() {
        let (world, data) = (world(), Data::source());
        for (name, place, badges, seconds) in OWNER_SAVES {
            let file = std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures").join(name);
            let card = read_summary(&file, &data, &world).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((card.place.as_str(), card.badges, card.play_seconds), (place, badges, seconds), "{name}: its card");
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-owner-{}-{name}", firered_native_prototype::test_run_id()));
            std::fs::copy(&file, &copy).unwrap();
            let mut game = Game::new(&world, "pallet");
            let session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            assert!(session.error.is_empty(), "{name}: {}", session.error);
            let _ = std::fs::remove_file(previous_of(&copy).unwrap_or_default());
            let _ = std::fs::remove_file(copy.to_path_buf());
        }
    }

    /// Only the two traders' templates are left out of save 3 (and only because their objects are not in the Cerulean Center); every
    /// other saved person stays, with the cell and movement it was saved with.
    #[test]
    fn a_saved_person_the_map_no_longer_has_is_left_out_and_nothing_else_is() {
        let (world, data) = (world(), Data::source());
        let file = &std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/pre-0.18.0-owner-save-3.json");
        let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let loaded = read_save(file, &data, &world).unwrap();
        for (map, templates) in raw["actors"].as_object().unwrap() {
            let kept: Vec<u64> = loaded.actors[map].iter().map(|t| u64::from(t.local_id)).collect();
            let was: Vec<u64> = templates.as_array().unwrap().iter().map(|t| t["local_id"].as_u64().unwrap()).collect();
            let gone: Vec<u64> = was.iter().copied().filter(|id| !kept.contains(id)).collect();
            if map == "cerulean_center" {
                assert_eq!(gone, [210, 211], "the two Alolan traders, now in the badge house");
            } else {
                assert!(gone.is_empty(), "{map}: nothing else is left out, not {gone:?}");
            }
            for t in &loaded.actors[map] {
                let saved = templates.as_array().unwrap().iter().find(|s| s["local_id"] == t.local_id).unwrap();
                assert_eq!((saved["at"][0].as_i64().unwrap(), saved["at"][1].as_i64().unwrap(), saved["movement"].as_u64().unwrap()), (i64::from(t.at.0), i64::from(t.at.1), u64::from(t.movement)), "{map} {}", t.local_id);
            }
        }
    }

    /// The check stays for a saved person whose object the map has: a cell no FireRed script can give a template (past an s16 either way), a wrong
    /// movement, or the same person twice refuses the save.
    #[test]
    fn a_wrong_template_for_an_object_the_map_has_still_refuses_the_save() {
        let (world, data) = (world(), Data::source());
        let file = &std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/pre-0.18.0-owner-save-3.json");
        let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let cases: [(&str, fn(&mut Vec<serde_json::Value>)); 4] = [
            ("a cell below an s16", |t| t[0]["at"] = serde_json::json!([-32769, 0])),
            ("a movement no one has", |t| t[0]["movement"] = serde_json::json!(0x51)),
            ("the same person twice", |t| t.push(t[0].clone())),
            ("a cell past an s16's top, far beyond the map", |t| t[0]["at"] = serde_json::json!([0, 32768])),
        ];
        for (what, change) in cases {
            let mut json = raw.clone();
            change(json["actors"]["cerulean_center"].as_array_mut().unwrap());
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-wrong-{}-{}.json", firered_native_prototype::test_run_id(), what.len()));
            std::fs::write(&copy, serde_json::to_vec(&json).unwrap()).unwrap();
            let refused = read_summary(&copy, &data, &world);
            let _ = std::fs::remove_file(&copy);
            assert_eq!(refused.err().as_deref(), Some("Invalid saved actor template"), "{what}");
        }
    }

    /// BUG-54fe0ad6: a save made on Cinnabar Island while BILL's scene waits holds the ferry where CinnabarIsland_OnTransition parked it
    /// (`setobjectxyperm LOCALID_CINNABAR_SEAGALLOP, 30, 8`, or 30, 12), off the 24 x 20 map. It loads, with the ferry's template where it was
    /// saved (not moved onto the island, not left out), and the island's people made from it put the ferry there, off the map, as the scene
    /// left it. Any cell an s16 holds is kept so: one left of the map and the s16's two ends too.
    #[test]
    fn a_person_firered_parks_off_the_map_loads_where_it_was_parked() {
        const SEAGALLOP: u16 = 4;
        let (world, data) = (world(), Data::source());
        let file = &std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/pre-0.18.0-owner-save-3.json");
        let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let island = world.map("cinnabar_island");
        assert_eq!((island.width(), island.height()), (24, 20));
        for (n, parked) in [Cell(30, 8), Cell(30, 12), Cell(-1, 0), Cell(i32::from(i16::MAX), i32::from(i16::MIN))].into_iter().enumerate() {
            // Where the play test's K17 save stood: on the island, facing down, with the island's people as the scene left them.
            let mut json = raw.clone();
            json["exploration_fixture"]["map"] = serde_json::json!("cinnabar_island");
            json["exploration_fixture"]["cell"] = serde_json::json!([20, 5]);
            json["exploration_fixture"]["facing"] = serde_json::json!([0, 1]);
            json["actors"]["cinnabar_island"] = serde_json::json!([
                {"local_id": 1, "at": [14, 6], "movement": 5},
                {"local_id": 2, "at": [11, 11], "movement": 1},
                {"local_id": 3, "at": [20, 7], "movement": 10},
                {"local_id": SEAGALLOP, "at": [parked.0, parked.1], "movement": 9},
            ]);
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-parked-{}-{n}.json", firered_native_prototype::test_run_id()));
            std::fs::write(&copy, serde_json::to_vec(&json).unwrap()).unwrap();
            let card = read_summary(&copy, &data, &world);
            assert!(card.is_ok(), "{parked:?}: {:?}", card.err());
            let mut game = Game::new(&world, "pallet");
            let session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            let _ = std::fs::remove_file(previous_of(&copy).unwrap_or_default());
            let _ = std::fs::remove_file(&copy);
            assert!(session.error.is_empty(), "{parked:?}: {}", session.error);
            assert_eq!((game.map.as_str(), game.position), ("cinnabar_island", Cell(20, 5)), "{parked:?}");
            let templates = &session.actors["cinnabar_island"];
            assert_eq!(templates.len(), 4, "{parked:?}: nobody left out");
            let ferry = templates.iter().find(|t| t.local_id == SEAGALLOP).unwrap();
            assert_eq!((ferry.at, ferry.movement), (parked, 9), "the ferry's template as it was saved");
            // The island's people made from the saved templates: the ferry stands where it was parked, off the map.
            let mut actors = firered_native_prototype::actors::Actors::default();
            actors.load(&firered_native_prototype::actors::Data::source(), "cinnabar_island", &session.state, templates).unwrap();
            let at = actors.object(SEAGALLOP).unwrap().at;
            assert_eq!(at, parked);
            assert!(!island.in_bounds(at), "{parked:?} is off the map");
            let mut drawn = world.clone();
            actors.sync(&mut drawn, &session.state);
        }
    }

    // ---- FREE PLAY removal, step 4: the conversion (D-1178, D-1183) ----

    fn standing_person() -> firered_native_prototype::actors::Standing {
        firered_native_prototype::actors::Standing { local_id: 1, at: Cell(7, 15), facing: Cell(1, 0), home: Cell(6, 15) }
    }

    /// A game of pallet saved with one person standing out of his place: the file's text and the folder.
    fn saved_with_a_person(people: Vec<firered_native_prototype::actors::Standing>) -> (serde_json::Value, std::path::PathBuf, firered_native_prototype::TestPath) {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-standing-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let world = world();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &world);
        session.standing = ("pallet".into(), people);
        session.save_now(&game).unwrap();
        (serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap(), save, dir)
    }

    fn loaded(save: std::path::PathBuf) -> Session {
        let world = world();
        let mut game = Game::new(&world, "pallet");
        let session = Session::open(save, true, &mut game, &world);
        assert_eq!(session.error, "");
        session
    }

    #[test]
    fn a_save_keeps_where_each_person_stands_and_faces() {
        let (_, save, _dir) = saved_with_a_person(vec![standing_person()]);
        assert_eq!(loaded(save).loaded_standing, Some(("pallet".into(), vec![standing_person()])));
    }

    /// A save of 1.4.1 has no such field: nobody is laid anywhere, and a save with nobody to keep writes no field.
    #[test]
    fn a_save_with_no_standing_loads_as_before() {
        let (written, save, _dir) = saved_with_a_person(Vec::new());
        assert!(written.get("standing").is_none(), "nothing kept is not written");
        assert_eq!(loaded(save).loaded_standing, None);
    }

    /// A build without the field reads a save that has it: it ignores a field it does not know (the save's format number is the same),
    /// and the save with the field stripped is the older one.
    #[test]
    fn an_older_build_reads_a_save_with_standing() {
        let (mut written, _, _dir) = saved_with_a_person(vec![standing_person()]);
        assert_eq!(written["save_format"], SAVE_FORMAT, "not raised: an older build refuses a newer format");
        written["a_field_of_a_later_build"] = written["standing"].clone();
        serde_json::from_value::<Save>(written.clone()).expect("an unknown field is ignored");
        written.as_object_mut().unwrap().remove("standing");
        assert!(serde_json::from_value::<Save>(written).unwrap().standing.is_empty());
    }

    #[test]
    fn a_re_homed_save_keeps_no_one_s_old_place() {
        let (mut written, _, _dir) = saved_with_a_person(Vec::new());
        written["standing"] = serde_json::to_value(vec![standing_person()]).unwrap();
        let mut saved: Save = serde_json::from_value(written).unwrap();
        rehome(&mut saved, &world()).unwrap();
        assert!(saved.standing.is_empty());
    }

    fn fixture(name: &str) -> Save {
        read_save(&std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures").join(name), &Data::source(), &world()).unwrap()
    }
    /// Step 3 of the conversion: where FireRed stands after the Pokedex (flags and vars by FireRed's names).
    fn assert_after_the_pokedex(state: &State, what: &str) {
        for (flag, name) in [
            (0x828, "POKEMON_GET"), (0x829, "POKEDEX_GET"), (0x02C, "HIDE_OAK_IN_PALLET_TOWN"), (0x02D, "HIDE_RIVAL_IN_LAB"), (0x03A, "HIDE_POKEDEX"),
            (0x258, "BEAT_RIVAL_IN_OAKS_LAB"), (0x291, "PALLET_LADY_NOT_BLOCKING_SIGN"), (0x2CF, "VISITED_OAKS_LAB"),
        ] {
            assert!(state.events.flag_get(flag), "{what}: FLAG_{name}");
        }
        assert!(!state.events.flag_get(0x02B), "{what}: Oak is in his lab");
        for (var, at_least, name) in [
            (0x4050, 1, "PALLET_TOWN_OAK"), (0x4055, 6, "PALLET_TOWN_PROFESSOR_OAKS_LAB"), (0x4057, 2, "VIRIDIAN_CITY_MART"), (0x4051, 1, "VIRIDIAN_CITY_OLD_MAN"),
            (0x4058, 1, "PALLET_TOWN_RIVALS_HOUSE"), (0x4054, 1, "ROUTE22"), (0x407C, 1, "POKEMON_CENTER_TEALA"),
        ] {
            assert!(state.events.var_get(var).unwrap() >= at_least, "{what}: VAR_MAP_SCENE_{name}");
        }
    }
    fn assert_at_home(saved: &Save, world: &World, what: &str) {
        let (map, cell) = world.respawn(1).unwrap();
        assert_eq!((saved.exploration_fixture.map.as_str(), saved.exploration_fixture.cell, saved.exploration_fixture.facing), (map.as_str(), cell, firered_native_prototype::NORTH), "{what}: home, facing Mom");
        assert_eq!((map.as_str(), cell), ("home", Cell(8, 5)), "{what}: FireRed's heal location 1");
        assert!(saved.exploration_fixture.mount.is_none(), "{what}: on foot");
        assert_eq!((saved.state.respawn, saved.state.escape_warp.is_none(), saved.state.dynamic_warp.is_none()), (1, true, true), "{what}: wakes at home");
        assert_eq!(saved.state.play, Some(Play::Story), "{what}: marked");
    }

    #[test]
    fn an_unmarked_0_2_0_save_becomes_a_story_save() {
        let (world, data) = (world(), Data::source());
        for name in ["v0.2.0-save-a.json", "v0.2.0-save-b.json"] {
            let mut saved = fixture(name);
            assert_eq!(saved.state.play, None, "{name}: no mark");
            assert!(!saved.actor_initialized, "{name}: never initialised");
            let (team, bag_before) = (saved.state.party.len(), serde_json::to_value(&saved.state.bag).unwrap());
            assert!(to_story(&mut saved, &data, &world).unwrap(), "{name}: converted");
            assert!(saved.actor_initialized, "{name}");
            if team > 0 {
                assert_after_the_pokedex(&saved.state, name);
            }
            assert_eq!((saved.state.party.len(), serde_json::to_value(&saved.state.bag).unwrap()), (team, bag_before), "{name}: team and Bag kept");
            assert_at_home(&saved, &world, name);
            assert!(!to_story(&mut saved, &data, &world).unwrap(), "{name}: converted once");
        }
    }

    /// What 0.10.0 to 1.0.0's quick start made: `slice_start::give` on a new game (never initialised, Oak's lab flag never cleared).
    fn quick_start_save(play: Option<Play>) -> Save {
        let (world, mut game) = (world(), Game::new(&world(), "pallet"));
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        crate::slice_start::give(&mut session, 1).unwrap();
        let mut saved = session.save_of(&game, 0);
        saved.state.play = play;
        saved
    }

    #[test]
    fn a_quick_start_free_play_save_becomes_a_story_save() {
        let (world, data) = (world(), Data::source());
        let owner = fixture("pre-0.18.0-owner-save-2.json");
        for play in [Some(Play::Free), None] {
            let mut saved = quick_start_save(play);
            assert!(!saved.actor_initialized);
            assert!(to_story(&mut saved, &data, &world).unwrap());
            assert_after_the_pokedex(&saved.state, "quick start");
            // The values the owner's real story save holds for the same flags.
            for flag in [0x828, 0x829, 0x02C, 0x02D, 0x03A, 0x258, 0x291, 0x2CF, 0x02B] {
                assert_eq!(saved.state.events.flag_get(flag), owner.state.events.flag_get(flag), "flag {flag:#x} as the owner's story save has it");
            }
            assert_eq!(saved.state.party.len(), 1, "the starter stays");
            assert_at_home(&saved, &world, "quick start");
        }
    }

    #[test]
    fn a_free_play_save_played_with_map_scenes_keeps_its_progress() {
        let (world, data) = (world(), Data::source());
        let mut saved = fixture("pre-0.18.0-owner-save-2.json");
        assert!(saved.actor_initialized);
        saved.state.play = Some(Play::Free);
        let before = (serde_json::to_value(&saved.state.events).unwrap(), serde_json::to_value(&saved.actors).unwrap(), serde_json::to_value(&saved.state.party).unwrap());
        assert!(to_story(&mut saved, &data, &world).unwrap());
        let after = (serde_json::to_value(&saved.state.events).unwrap(), serde_json::to_value(&saved.actors).unwrap(), serde_json::to_value(&saved.state.party).unwrap());
        assert_eq!(before, after, "flags, vars, badges, saved people and team identical");
        assert_at_home(&saved, &world, "owner save 2");
    }

    #[test]
    fn a_free_play_save_inside_silph_co_wakes_at_home() {
        let (world, data) = (world(), Data::source());
        let mut saved = quick_start_save(Some(Play::Free));
        saved.exploration_fixture.map = "silph_co_7f".into();
        saved.state.map = "silph_co_7f".into();
        saved.state.respawn = 7;
        saved.state.escape_warp = Some(firered_native_prototype::core::EscapeWarp { map: "saffron_city".into(), cell: [10, 10] });
        saved.state.dynamic_warp = Some(firered_native_prototype::core::EscapeWarp { map: "saffron_city".into(), cell: [11, 10] });
        assert!(to_story(&mut saved, &data, &world).unwrap());
        assert_at_home(&saved, &world, "silph co");
    }

    #[test]
    fn a_free_play_save_with_no_pokemon_starts_the_story() {
        let (world, data) = (world(), Data::source());
        let (mut game, ) = (Game::new(&world, "pallet"),);
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        let mut saved = session.save_of(&game, 0);
        saved.state.play = None;
        saved.state.events.var_set(0x4050, 1).unwrap();
        assert!(saved.state.party.is_empty());
        assert!(to_story(&mut saved, &data, &world).unwrap());
        assert_eq!((saved.state.events.var_get(0x4050).unwrap(), saved.state.events.var_get(0x4055).unwrap(), saved.state.events.flag_get(0x02B)), (0, 0, true), "Oak stops him and the lab gives the first Pokemon");
        assert!(!saved.state.events.flag_get(0x828), "no Pokemon is given");
        assert_at_home(&saved, &world, "no pokemon");
    }

    /// A save with Brock's badge that was never initialised (the test-made fixtures): the reset must not hide the aide for good.
    #[test]
    fn a_never_initialised_save_with_brock_keeps_the_aide() {
        let (world, data) = (world(), Data::source());
        let mut saved = quick_start_save(None);
        saved.state.events.flag_set(0x820);
        assert!(to_story(&mut saved, &data, &world).unwrap());
        assert!(saved.state.events.var_get(0x406C).unwrap() >= 1 && saved.state.events.flag_get(0x02E) && !saved.state.events.flag_get(0x092));
    }

    /// The standing rule (D-923): every saved game kept in tests/fixtures (one per released minor version, and the owner's own) loads at
    /// the tip, whichever version wrote it. A release adds the save its own build writes (tests/fixtures/v<version>-save-*.json).
    #[test]
    fn every_saved_game_kept_in_the_fixtures_loads() {
        let world = world();
        let mut names: Vec<String> = std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures"))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.contains("save") && n.ends_with(".json"))
            .collect();
        names.sort();
        assert!(names.len() >= 11, "the kept saves: {names:?}");
        for name in names {
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-kept-{}-{name}", firered_native_prototype::test_run_id()));
            std::fs::copy(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures").join(&name), &copy).unwrap();
            let mut game = Game::new(&world, "pallet");
            let session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            assert!(session.error.is_empty(), "{name}: {}", session.error);
            let _ = std::fs::remove_file(previous_of(&copy).unwrap_or_default());
            let _ = std::fs::remove_file(copy.to_path_buf());
        }
    }

    /// What a save must keep whatever version wrote it: the team, the Bag, the flags and where he stands. The fixtures
    /// (tests/fixtures/v*-save.json) were each written by their release's own save code with these contents.
    fn kept(session: &Session, game: &Game) -> (Vec<u16>, [bool; 4], [bool; 2], String, Cell, Cell, bool) {
        let item = |name: &str| session.data.ids[name];
        let bag = |name: &str, n: u16| session.state.bag.has(&session.data, item(name), n);
        (
            session.state.party.iter().map(|m| m.species).collect(),
            [bag("ITEM_POTION", 3), bag("ITEM_POTION", 4), bag("ITEM_POKE_BALL", 5), bag("ITEM_POKE_BALL", 6)],
            [session.state.events.flag_get(0x820), session.state.events.flag_get(0x230)],
            game.map.clone(),
            game.position,
            game.facing,
            game.running_shoes,
        )
    }

    /// The expectation every fixture shares: two Pokemon, 3 Potions and 5 Poke Balls (no more), the first badge and the
    /// Route 1 Potion flag, standing in Pallet Town at (11, 10) facing up, running shoes on.
    fn expected() -> (Vec<u16>, [bool; 4], [bool; 2], String, Cell, Cell, bool) {
        (vec![1, 4], [true, false, true, false], [true, true], "pallet".into(), Cell(11, 10), Cell(0, -1), true)
    }

    /// What the four unmarked fixtures hold once FREE PLAY has left the game (D-1183): the same team, Bag and flags, at home facing Mom.
    fn expected_converted() -> (Vec<u16>, [bool; 4], [bool; 2], String, Cell, Cell, bool) {
        let (team, bag, flags, _, _, _, shoes) = expected();
        (team, bag, flags, "home".into(), Cell(8, 5), Cell(0, -1), shoes)
    }

    /// A save must load in every later version (0.18.2): a save written by each released format still loads at this tip with
    /// its team, Bag, flags and place, loads again after the tip saves it, and a save the tip itself wrote loads too.
    #[test]
    fn a_save_from_every_released_format_loads_at_the_tip_and_saves_again() {
        let world = world();
        let fixtures = ["v0.10.0-save.json", "v0.15.0-save.json", "v0.17.0-save.json", "v0.17.4-save.json"];
        for name in fixtures {
            let copy = firered_native_prototype::TestPath::new(format!("fr3d-carry-{}-{name}", firered_native_prototype::test_run_id()));
            std::fs::copy(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures").join(name), &copy).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            assert!(session.error.is_empty(), "{name}: {}", session.error);
            assert_eq!(kept(&session, &game), expected_converted(), "{name}: what the old save held, now a story save at home");
            assert!(session.converted, "{name}: the card is up");
            assert_after_the_pokedex(&session.state, name);
            // The tip saves it again (written in this version's format) and the new file loads to the same.
            session.save_now(&game).unwrap_or_else(|e| panic!("{name}: saving again: {e}"));
            let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&copy).unwrap()).unwrap();
            assert_eq!(written["save_format"], SAVE_FORMAT, "{name}: saved in this version's format");
            let mut game2 = Game::new(&world, "pallet");
            let again = Session::open_with_seed(copy.clone(), true, &mut game2, &world, 2);
            assert!(again.error.is_empty(), "{name} (saved again): {}", again.error);
            assert_eq!(kept(&again, &game2), expected_converted(), "{name}: after the tip saved it");
            assert!(!again.converted, "{name}: an ordinary story save now");
            let _ = std::fs::remove_file(previous_of(&copy).unwrap_or_default());
            let _ = std::fs::remove_file(copy.to_path_buf());
        }
        // A save the tip wrote itself, from a game that holds the same things.
        let own = firered_native_prototype::TestPath::new(format!("fr3d-carry-{}-tip.json", firered_native_prototype::test_run_id()));
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(own.clone(), true, &mut game, &world, 3);
        let from = firered_native_prototype::TestPath::new(format!("fr3d-carry-{}-from.json", firered_native_prototype::test_run_id()));
        std::fs::copy(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/v0.17.4-save.json"), &from).unwrap();
        let mut loaded_game = Game::new(&world, "pallet");
        let loaded = Session::open_with_seed(from.clone(), true, &mut loaded_game, &world, 1);
        session.state.party = loaded.state.party.clone();
        session.state.bag = loaded.state.bag.clone();
        session.state.events = loaded.state.events.clone();
        game.map = loaded_game.map.clone();
        game.position = loaded_game.position;
        game.facing = loaded_game.facing;
        game.running_shoes = loaded_game.running_shoes;
        session.save_now(&game).unwrap();
        let mut game3 = Game::new(&world, "pallet");
        let reread = Session::open_with_seed(own.clone(), true, &mut game3, &world, 4);
        assert!(reread.error.is_empty(), "the tip's own save: {}", reread.error);
        assert_eq!(kept(&reread, &game3), expected_converted(), "the tip's own save (of the converted game: the place is home)");
        for f in [own, from] {
            let _ = std::fs::remove_file(f);
        }
    }

    /// BUG-bad20c8a: a save of a release from v0.17.0 to v0.20.6 (the v0.17.4 fixture's format) that holds the MYSTICTICKET and the AURORATICKET without the
    /// ships' flags (the Hall of Fame gave them with none) has the flags once it is loaded; a fixture without the tickets gets none; loading again, or
    /// saving and loading, changes nothing.
    #[test]
    fn a_ticket_held_by_an_old_save_has_its_ship_flags_once_loaded() {
        let world = world();
        let flags = [0x84A, 0x84B, 0x2A7, 0x2A8];
        let copy = firered_native_prototype::TestPath::new(format!("fr3d-ticket-{}.json", firered_native_prototype::test_run_id()));
        std::fs::copy(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/v0.17.4-save.json"), &copy).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
        assert!(session.error.is_empty(), "{}", session.error);
        assert!(flags.iter().all(|f| !session.state.events.flag_get(*f)), "the fixture holds no ticket and no flag");
        // The old release's gift: both tickets in the Bag, none of the flags (a scratch copy of the events takes the add's own marks).
        let mut scratch = session.state.events.clone();
        for name in ["ITEM_MYSTIC_TICKET", "ITEM_AURORA_TICKET"] {
            let id = session.data.ids[name];
            assert!(session.state.bag.add(&session.data, &mut scratch, id, 1));
        }
        session.save_now(&game).unwrap();
        let mut game2 = Game::new(&world, "pallet");
        let loaded = Session::open_with_seed(copy.clone(), true, &mut game2, &world, 2);
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        assert!(flags.iter().all(|f| loaded.state.events.flag_get(*f)), "a held ticket has its ship's flag and received flag after the load");
        // A second load, after the tip saved it again, changes nothing.
        let before = serde_json::to_string(&loaded.state.events).unwrap();
        let mut loaded = loaded;
        loaded.save_now(&game2).unwrap();
        let mut game3 = Game::new(&world, "pallet");
        let again = Session::open_with_seed(copy.clone(), true, &mut game3, &world, 3);
        assert_eq!(serde_json::to_string(&again.state.events).unwrap(), before, "a second load changes nothing");
        let _ = std::fs::remove_file(previous_of(&copy).unwrap_or_default());
        let _ = std::fs::remove_file(copy.to_path_buf());
    }

    /// V3 test 3 (V3-5): a save damaged after it was written loads from its one previous file, with the line;
    /// its card says so; the next save replaces the damaged file and keeps the good one as the previous file. A
    /// write cut off before the swap leaves the old save whole.
    #[test]
    fn a_damaged_save_loads_from_its_previous_file() {
        use super::super::files::{Card, Slot, card, path, previous};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-damaged-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let save = path(&base, Slot::Manual(1));
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(save.clone(), true, &mut game, &world, 3);
        game.facing = Cell(1, 0);
        session.save_now(&game).unwrap();
        game.facing = Cell(0, 1);
        session.save_now(&game).unwrap();
        // Cut off before the swap: a temporary file is left, the save itself is whole.
        std::fs::write(save.with_extension("pending"), b"half a save").unwrap();
        let mut whole = Game::new(&world, "pallet");
        let s = Session::open(save.clone(), true, &mut whole, &world);
        assert!(s.error.is_empty() && s.notice.is_none() && whole.facing == Cell(0, 1));
        // Damaged: the previous file (facing east) loads, with the line.
        std::fs::write(&save, b"{ damaged").unwrap();
        assert!(matches!(card(&base, Slot::Manual(1), &world), Card::Damaged(_)));
        let mut got = Game::new(&world, "pallet");
        let mut loaded = Session::open(save.clone(), true, &mut got, &world);
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        assert_eq!(loaded.notice.as_ref().map(|n| n.0.as_str()), Some(DAMAGED_LINE));
        assert_eq!(got.facing, Cell(1, 0), "the last good one");
        let good = std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap();
        loaded.save_now(&got).unwrap();
        assert_eq!(std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap(), good, "the damaged file never became the previous one");
        assert!(matches!(card(&base, Slot::Manual(1), &world), Card::Game(_)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// V3-5, V3-10: a save that cannot be read and has no readable previous file says so; saving over it (after
    /// its question) leaves a readable save and no copy of the bad one anywhere; its autosave still loads.
    #[test]
    fn an_unreadable_save_is_written_over_with_no_copy() {
        use super::super::files::{Card, Slot, card, path};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-unreadable-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let save = path(&base, Slot::Manual(1));
        let mut game = Game::new(&world, "pallet");
        let mut earlier = Session::open_with_seed(save.clone(), true, &mut game, &world, 3);
        earlier.autosave = true;
        game.facing = Cell(1, 0);
        earlier.save_recovery(&game).unwrap();
        std::fs::write(&save, b"not a save").unwrap();
        assert_eq!(card(&base, Slot::Manual(1), &world), Card::Unreadable);
        let mut game = Game::new(&world, "pallet");
        assert!(!Session::open_with_seed(save.clone(), true, &mut game, &world, 3).error.is_empty());
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_from_autosave(&save, &mut game, &world);
        assert_eq!(game.facing, Cell(1, 0), "its autosave loads");
        session.save_now(&game).unwrap();
        let names: Vec<String> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(!names.iter().any(|n| n.ends_with(".bak")), "no copy of the bad save: {names:?}");
        assert!(matches!(card(&base, Slot::Manual(1), &world), Card::Game(_)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// V-8 and the planner's one-source ruling: a new game begins on the intro import's tile, facing the
    /// way FireRed does (new_game.c WarpToPlayersRoom); FireRed's is Red's room at (6, 6).
    #[test]
    fn a_new_game_begins_on_the_import_s_start() {
        let world = world();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let session = Session::begin(Default::default(), &mut game, &world, &intro);
        assert_eq!(session.state.play, Some(Play::Story));
        let begun = (world.map(&game.map).source.clone(), game.position, game.facing);
        let start = (intro.start.source.clone(), firered_native_prototype::Cell(intro.start.x, intro.start.y), firered_native_prototype::SOUTH);
        assert_eq!(begun, start, "the import's start");
        assert_eq!(start, ("PalletTown_PlayersHouse_2F".to_string(), firered_native_prototype::Cell(6, 6), firered_native_prototype::SOUTH), "FireRed's");
    }

    // Test 13: two new games differ; --seed repeats.
    /// D-1183: a save marked Free play, or with no mark (made before 0.10.0), is a story save once it is loaded, and stays one when saved
    /// again; NEW GAME is the story.
    #[test]
    fn a_free_play_or_unmarked_save_becomes_a_story_save_and_stays_one() {
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-play-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut game = Game::new(&world, "pallet");
        assert_eq!(Session::new_game(dir.join("plain.json"), &mut game, &world).state.play, Some(Play::Story), "NEW GAME is the story");
        for (what, mark) in [("unmarked", None), ("Free", Some("Free"))] {
            let save = dir.join(format!("{what}.json"));
            let mut session = Session::new_game(save.clone(), &mut game, &world);
            session.save_now(&game).unwrap();
            let text = std::fs::read_to_string(&save).unwrap();
            let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
            match mark {
                Some(m) => json["state"]["play"] = serde_json::json!(m),
                None => {
                    json["state"].as_object_mut().unwrap().remove("play");
                }
            }
            std::fs::write(&save, serde_json::to_string(&json).unwrap()).unwrap();
            let mut again = Game::new(&world, "pallet");
            let mut loaded = Session::open(save.clone(), true, &mut again, &world);
            assert!(loaded.error.is_empty(), "{}", loaded.error);
            assert_eq!((loaded.state.play, loaded.converted), (Some(Play::Story), true), "{what}: a story save at load");
            // Nothing is written at load: the file is still the old one.
            let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
            assert_eq!(raw["state"].get("play").and_then(|p| p.as_str()), mark, "{what}: the old file is untouched until a save");
            loaded.save_now(&again).unwrap();
            let mut third = Game::new(&world, "pallet");
            let reloaded = Session::open(save, true, &mut third, &world);
            assert_eq!((reloaded.state.play, reloaded.converted), (Some(Play::Story), false), "{what}: converted once");
        }
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The quest log's recording hook (slice 5b): a few ticks of play, a save cuts the scene under way and it is in the file, with its map; a load reads it back; a game
    /// that has not played a tick saves no quest log at all.
    #[test]
    fn a_save_keeps_the_scene_under_way_and_a_load_reads_it_back() {
        use firered_native_prototype::quest_log_hook::Observed;
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-quest-scene-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &world);
        session.save_now(&game).unwrap();
        assert!(session.state.quest_log.is_unused(), "no tick played: nothing recorded");
        let o = |x: i32, moving: bool| Observed { map: "pallet".into(), x, y: 12, facing: Some(firered_native_prototype::quest_log_tap::Dir::East), moving, ..Default::default() };
        {
            // FireRed begins a scene at an event told, never by itself (Hook::by_events).
            let Session { quest, state, .. } = &mut session;
            quest.tell(&mut state.quest_log, firered_native_prototype::quest_log::ev::DEPARTED, &[0], &o(10, false));
        }
        for (x, moving) in [(10, false), (10, true), (11, false)] {
            let Session { quest, state, .. } = &mut session;
            quest.observe(&mut state.quest_log, &o(x, moving));
        }
        session.save_now(&game).unwrap();
        let mut again = Game::new(&world, "pallet");
        let loaded = Session::open(save, true, &mut again, &world);
        assert_eq!(loaded.state.quest_log.count(), 1);
        assert_eq!(loaded.state.quest_log.maps(), ["pallet".to_string()]);
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The game's world as one with FireRed's layer on made zones: its places and heal places are those of world.json.
    fn new_world() -> World {
        let mut world = world();
        world.laid = Some(Default::default());
        world
    }

    /// A save made in a place of the game's own (the Safari's meadow) loads there, with the people's list it may hold of that place.
    #[test]
    fn a_save_made_in_the_meadow_loads_there() {
        let mut world = new_world();
        let mut meadow = world.map("pallet").clone();
        meadow.id = "safari_meadow".into();
        world.maps.push(meadow);
        let layer = serde_json::from_str(r#"{"zone": "mm", "firered": "safari_meadow"}"#).unwrap();
        world.laid = Some(std::sync::Arc::new(firered_native_prototype::world_layer::Laid::of(vec![layer])));
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-meadow-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let mut game = Game::new(&world, "safari_meadow");
        let mut session = Session::new_game(save.clone(), &mut game, &world);
        session.actor_initialized = true;
        session.actors.insert("safari_meadow".into(), Vec::new());
        game.position = Cell(10, 12);
        session.save_now(&game).unwrap();
        let mut again = Game::new(&world, "pallet");
        let loaded = Session::open(save.clone(), true, &mut again, &world);
        assert_eq!(loaded.error, "");
        assert_eq!((again.map.as_str(), again.position), ("safari_meadow", Cell(10, 12)));
    }

    #[test]
    fn a_save_from_before_the_new_world_wakes_at_the_last_heal() {
        let (old, new) = (world(), new_world());
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-rehome-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let mut game = Game::new(&old, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &old);
        session.state.respawn = 2;
        // A played save has had its first field frame, which is what sets this; a session just made has not.
        session.actor_initialized = true;
        session.state.events.flag_set(firered_native_prototype::safari::SAFARI_MODE_FLAG);
        (session.state.safari_balls, session.state.safari_steps) = (12, 34);
        session.actors.insert("pallet".into(), vec![firered_native_prototype::actors::Template { local_id: 1, at: Cell(6, 15), movement: 7 }]);
        game.position = Cell(10, 12);
        game.escape_warp = Some(("pallet".into(), Cell(1, 1)));
        game.dynamic_warp = Some(("pallet".into(), Cell(1, 1)));
        session.save_now(&game).unwrap();
        let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
        assert_eq!(written["save_format"], SAVE_FORMAT, "a game on world.json writes what it wrote before");
        let money = session.state.money;

        let (map, cell) = new.respawn(2).unwrap();
        let mut again = Game::new(&new, "pallet");
        let mut loaded = Session::open(save.clone(), true, &mut again, &new);
        assert_eq!(loaded.error, "");
        assert_eq!((again.map.clone(), again.position, again.facing), (map.clone(), cell, firered_native_prototype::NORTH));
        assert_eq!((again.escape_warp.clone(), again.dynamic_warp.clone()), (None, None));
        assert!(loaded.actors.is_empty(), "every place's moved people are cleared");
        assert!(!loaded.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG));
        assert_eq!((loaded.state.safari_balls, loaded.state.safari_steps, loaded.state.money), (0, 0, money));
        assert!(loaded.actor_initialized);
        assert_eq!(loaded.converted_card(), Some(vec![REHOMED_LINE.to_string()]));

        // Saved once, it is a save of the new world: it stands where it is, and world.json's game refuses it.
        again.position = cell.offset(firered_native_prototype::SOUTH);
        loaded.save_now(&again).unwrap();
        let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
        assert_eq!(written["save_format"], NEW_WORLD_FORMAT);
        let mut third = Game::new(&new, "pallet");
        let loaded = Session::open(save.clone(), true, &mut third, &new);
        assert_eq!((third.map.clone(), third.position, loaded.converted_card()), (map, again.position, None));
        // A game on the old maps says what the save needs, not that a newer version made it (it did not).
        assert_eq!(read_save(&save, &Data::source(), &old).err().unwrap(), NEEDS_NEW_MAPS);
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// A save of the new world met by a game on the old maps (the made world is gone or switched off): the save says what it needs, is
    /// never loaded, nothing older is loaded in its place, and no autosave is written over it. A game on the new world loads it.
    #[test]
    fn a_new_world_save_on_the_old_maps_says_it_needs_the_new_maps_and_is_kept() {
        use super::super::files::{Card, Slot, card};
        const NEEDS: &str = "This save needs the new maps. Run Setup again. The save is not changed.";
        let (old, new) = (world(), new_world());
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-needs-maps-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let (base, save) = (dir.to_path_buf(), dir.join("native-state.json"));
        // From before the new world, then played on it: the file kept beside it is the older one.
        let mut game = Game::new(&old, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &old);
        session.actor_initialized = true;
        session.save_now(&game).unwrap();
        let mut game = Game::new(&new, "pallet");
        let mut session = Session::open(save.clone(), true, &mut game, &new);
        session.save_now(&game).unwrap();
        session.active = true;
        session.autosave = true;
        session.save_recovery(&game).unwrap();
        assert!(matches!(card(&base, Slot::Manual(1), &new), Card::Game(_)), "{:?}", card(&base, Slot::Manual(1), &new));
        assert!(matches!(card(&base, Slot::Autosave, &new), Card::Game(_)));
        let auto = recovery_path(&save);
        let kept = (std::fs::read(&save).unwrap(), std::fs::read(&auto).unwrap());
        let line = super::super::launcher::card_line(&card(&base, Slot::Manual(1), &old)).unwrap_or_default();
        assert!(line.contains("new maps"), "{line}");
        let mut back = Game::new(&old, "pallet");
        let mut opened = Session::open(save.clone(), true, &mut back, &old);
        assert_eq!(opened.error, NEEDS);
        assert!(opened.loaded_from.is_none() && opened.notice.is_none());
        opened.active = true;
        opened.autosave = true;
        opened.save_recovery(&back).unwrap();
        opened.save_recovery_behind(&back).unwrap();
        finish_writing(&auto).unwrap();
        assert!((std::fs::read(&save).unwrap(), std::fs::read(&auto).unwrap()) == kept, "both saves as they were");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    #[test]
    fn with_no_heal_place_a_save_from_before_the_new_world_wakes_at_home() {
        let new = new_world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-rehome-home-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let (map, cell) = new.respawn(1).unwrap();
        for respawn in [0, 99] {
            let old = world();
            let save = dir.join(format!("native-state-{respawn}.json"));
            let mut game = Game::new(&old, "pallet");
            let mut session = Session::new_game(save.clone(), &mut game, &old);
            game.position = Cell(10, 12);
            session.save_now(&game).unwrap();
            let mut written: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
            written["state"]["respawn"] = respawn.into();
            std::fs::write(&save, serde_json::to_vec(&written).unwrap()).unwrap();
            let read = read_save(&save, &Data::source(), &new).unwrap();
            let at = &read.exploration_fixture;
            assert_eq!((at.map.clone(), at.cell, at.facing), (map.clone(), cell, firered_native_prototype::NORTH), "respawn {respawn}");
        }
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The made world is made again by an update: a save of it whose place is no longer walked (or no longer there) is not refused,
    /// its player wakes where he last healed.
    #[test]
    fn a_save_whose_place_the_new_world_no_longer_has_wakes_at_the_last_heal() {
        let new = new_world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-lost-place-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let (map, cell) = new.respawn(1).unwrap();
        for (name, at) in [("gone", ("no_such_place", [3, 3])), ("shut", ("pallet", [0, 0]))] {
            let save = dir.join(format!("native-state-{name}.json"));
            let mut game = Game::new(&new, "pallet");
            let mut session = Session::new_game(save.clone(), &mut game, &new);
            game.position = Cell(10, 12);
            session.save_now(&game).unwrap();
            let mut written: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
            written["exploration_fixture"]["map"] = at.0.into();
            written["exploration_fixture"]["cell"] = serde_json::json!(at.1);
            std::fs::write(&save, serde_json::to_vec(&written).unwrap()).unwrap();
            let read = read_save(&save, &Data::source(), &new).unwrap();
            let got = &read.exploration_fixture;
            assert_eq!((got.map.clone(), got.cell), (map.clone(), cell), "{name}");
            assert_eq!(read.state.map, map, "{name}");
        }
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The lift's hall of the Hideout's bottom floor has no other way out: without the LIFT KEY a save there wakes at the last heal.
    #[test]
    fn a_save_boxed_in_the_hideouts_lift_hall_wakes_at_the_last_heal() {
        let new = new_world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-boxed-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let (home, at_home) = new.respawn(1).unwrap();
        let data = Data::source();
        for key in [false, true] {
            let save = dir.join(format!("native-state-{key}.json"));
            let mut game = Game::new(&new, "pallet");
            let mut session = Session::new_game(save.clone(), &mut game, &new);
            game.position = Cell(10, 12);
            if key {
                assert!(session.state.bag.add(&data, &mut Default::default(), data.ids["ITEM_LIFT_KEY"], 1));
            }
            session.save_now(&game).unwrap();
            let mut written: serde_json::Value = serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap();
            written["exploration_fixture"]["map"] = "rocket_hideout_b4f".into();
            written["exploration_fixture"]["cell"] = serde_json::json!([20, 24]);
            std::fs::write(&save, serde_json::to_vec(&written).unwrap()).unwrap();
            let read = read_save(&save, &data, &new).unwrap();
            let got = (read.exploration_fixture.map.clone(), read.exploration_fixture.cell);
            let want = if key { ("rocket_hideout_b4f".to_string(), Cell(20, 24)) } else { (home.clone(), at_home) };
            assert_eq!(got, want, "key held: {key}");
        }
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// A save this version writes is never converted when it is loaded: it stands where it was saved, with no card.
    #[test]
    fn a_save_this_version_writes_is_never_converted() {
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-never-converted-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("native-state.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &world);
        game.position = Cell(10, 12);
        session.save_now(&game).unwrap();
        let mut again = Game::new(&world, "pallet");
        let loaded = Session::open(save, true, &mut again, &world);
        assert_eq!((again.map.as_str(), again.position, loaded.converted, loaded.converted_card()), ("pallet", Cell(10, 12), false, None));
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The card shows for a converted save only, says the story goes on from the Pokedex (or starts), and promises no copy of the old file (D-1184).
    #[test]
    fn the_card_shows_for_a_converted_save_only() {
        let world = world();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::new_game(Default::default(), &mut game, &world);
        assert!(session.converted_card().is_none(), "a new game has no card");
        let mut saved = quick_start_save(Some(Play::Free));
        session.apply(saved.clone(), &mut game, &world).unwrap();
        let card = session.converted_card().expect("an old save: the card").join(" ");
        assert!(card.contains("head north") && card.contains("POK\u{e9}DEX"), "{card}");
        for word in ["copy", "kept beside", "free-play-"] {
            assert!(!card.contains(word), "no promise of a copy: {card}");
        }
        saved.state.party.clear();
        saved.state.play = None;
        session.apply(saved, &mut game, &world).unwrap();
        assert!(session.converted_card().unwrap().join(" ").contains("The story starts here"));
        session.apply(quick_start_save(Some(Play::Story)), &mut game, &world).unwrap();
        assert!(session.converted_card().is_none(), "a story save has no card");
    }

    /// Y-6 (0.10.0 S-3): the save keeps the player's and the rival's names; a save without them says RED and BLUE; a
    /// save card names its player; the rival trainer is called by the rival's name.
    #[test]
    fn the_save_keeps_the_names() {
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-names-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::create_dir_all(&dir);
        let save = dir.join("named.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::new_game(save.clone(), &mut game, &world);
        assert_eq!((session.state.player_name(), session.state.rival_name()), ("RED", "BLUE"), "none chosen yet");
        (session.state.player_name, session.state.rival_name) = (Some("FIRE".into()), Some("GARY".into()));
        session.save_now(&game).unwrap();
        let mut again = Game::new(&world, "pallet");
        let loaded = Session::open(save.clone(), true, &mut again, &world);
        assert_eq!((loaded.state.player_name(), loaded.state.rival_name()), ("FIRE", "GARY"));
        assert_eq!(read_summary(&save, &loaded.data, &world).unwrap().player, "FIRE");
        assert_eq!(loaded.data.trainer(326).unwrap().label(loaded.state.rival_name()), "RIVAL GARY");
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    #[test]
    fn new_games_differ_and_seed_repeats() {
        let a = new_game_seed(&[]);
        std::thread::sleep(std::time::Duration::from_millis(2));
        let b = new_game_seed(&[]);
        assert_ne!(a, b);
        let args = ["game".to_string(), "--seed".into(), "77".into()];
        assert_eq!(new_game_seed(&args), 77);
        let data = Data::source();
        assert_eq!(new_state(&data, 77).trainer_id, new_state(&data, 77).trainer_id);
    }

    /// RULES-modern-mechanics section 6, test 4 (battle-rules-preset-parity): a save made under one preset loads under the other and changing the rules
    /// never changes what the game stores of a Pokemon (its kind, personality, experience, IVs, EVs, moves, friendship, ability, item and the rest of its
    /// box form), in the team or in the boxes, both ways. The save is compared as the whole party Pokemon and the boxes serialise, less two keys: the PP, which
    /// follows the rules' own numbers (MP-1: what it spent is kept), and the stats, which are worked out from the rules' base stats and so follow the preset by
    /// design; the stats are then checked on their own, each recomputed exactly from the save's level, IVs, EVs and nature with the loaded preset's base stats.
    /// The four Pokemon (PIDGEY, RATTATA, BULBASAUR, SPEAROW) have the same base HP under both presets, so their current HP is the same too (a kind whose base HP
    /// differs keeps its HP by the change of its most HP, as `follow_rules` does).
    pub(crate) fn a_save_made_under_one_preset_loads_under_the_other_with_every_pokemon_unchanged() {
        use firered_native_prototype::core::{BoxPokemon, OtId, Pokemon, Rules, State};
        let world = world();
        let path = firered_native_prototype::TestPath::new(format!("fr3d-preset-swap-{}.json", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_file(&path);
        // Every Pokemon of the team as the save writes it (level, HP, status, nature, moves, EVs, IVs and the rest) and the boxes' forms, without the PP
        // and the stats: both are worked out from the rules' numbers (a preset's base stats and PP, MP-1), so a Pokemon's numbers move with the preset by
        // design while what the save stores of it does not (CI run 48219938339: RATTATA's DEFENSE 15 under FireRed's numbers, 14 under Modern's).
        fn without_pp(v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Object(map) => {
                    map.remove("pp");
                    map.remove("stats");
                    map.values_mut().for_each(without_pp);
                }
                serde_json::Value::Array(items) => items.iter_mut().for_each(without_pp),
                _ => {}
            }
        }
        let stored = |state: &State| -> serde_json::Value {
            let party: Vec<serde_json::Value> = state.party.iter().map(|p| serde_json::to_value(p).unwrap()).collect();
            let mut v = serde_json::json!({ "party": party, "boxes": serde_json::to_value(&state.storage).unwrap() });
            without_pp(&mut v);
            v
        };
        for (made, loaded) in [(Rules::firered(), Rules::modern()), (Rules::modern(), Rules::firered())] {
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
            session.state.rules = Some(made);
            session.follow_rules();
            session.state.party.clear();
            for (n, kind) in ["PIDGEY", "RATTATA", "BULBASAUR", "SPEAROW"].into_iter().enumerate() {
                let species = session.data.ids[&format!("SPECIES_{kind}")];
                let mut mon = Pokemon::create(&session.data, &mut session.state.rng, species, 12 + n as u8, 31 - 5 * n as u8, Some(0x1234_0000 + n as u32), OtId::Player, session.state.trainer_id).unwrap();
                mon.evs = [1 + n as u8, 2, 3, 4, 5, 6];
                mon.friendship = 70 + n as u8;
                session.state.party.push(mon);
            }
            // The last one goes into a box, so the boxes hold a Pokemon too.
            let (data, state) = (&session.data, &mut session.state);
            state.deposit(data, 3, 0, true).unwrap().unwrap();
            assert_eq!(state.party.len(), 3);
            session.save_now(&game).unwrap();
            let before = stored(&session.state);
            let mut game = Game::new(&world, "pallet");
            let mut again = Session::open(path.clone(), true, &mut game, &world);
            assert_eq!(again.state.rules().preset(), made.preset(), "the save holds the rules it was made under");
            assert_eq!(stored(&again.state), before, "{made:?}: the save loads as it was made");
            again.state.rules = Some(loaded);
            again.follow_rules();
            assert_eq!(again.state.rules().preset(), loaded.preset());
            assert_eq!(again.data.modern_numbers, loaded.split, "the data's numbers are the loaded rules'");
            assert_eq!(again.state.stats_modern, Some(loaded.split), "the team's stats are marked as worked out under the loaded rules'");
            assert_eq!(stored(&again.state), before, "made under {:?}, played under {:?}: every Pokemon's stored values are the same", made.preset(), loaded.preset());
            // The numbers that follow the preset, worked out again from the save's own inputs (level from its experience, IVs, EVs, nature) with
            // the loaded preset's base stats (CalculateMonStats), each exactly: the fault, if any, shows every input.
            for (n, p) in again.state.party.iter().enumerate() {
                let info = again.data.kind_row(p.species, p.form).unwrap();
                let level = (1..=100).take_while(|&l| again.data.experience[info.growth][l] <= p.experience).last().expect("a level") as u32;
                let expected: Vec<u32> = (0..6)
                    .map(|i| {
                        let n0 = (2 * u32::from(info.base[i]) + u32::from(p.ivs[i]) + u32::from(p.evs[i]) / 4) * level / 100;
                        if i == 0 { n0 + level + 10 } else { ((n0 + 5) as i32 * (100 + 10 * i32::from(again.data.natures[(p.personality % 25) as usize][i - 1])) / 100) as u32 }
                    })
                    .collect();
                let held: Vec<u32> = p.stats.iter().map(|s| u32::from(*s)).collect();
                assert_eq!(
                    held, expected,
                    "made under {:?}, played under {:?}: party #{n} species {} form {} level {} (saved {}) personality {} ivs {:?} evs {:?} base {:?};                      data modern_numbers {}, rules split {}, pp_modern {}, nature row {:?}",
                    made.preset(), loaded.preset(), p.species, p.form, level, p.level, p.personality, p.ivs, p.evs, info.base,
                    again.data.modern_numbers, again.state.rules().split, again.state.pp_modern, again.data.natures[(p.personality % 25) as usize]
                );
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    /// The hit points follow a change of the most HP when the rules change (Session::follow_rules): a MAGCARGO's base HP is 50 under FireRed's numbers and 60 under
    /// Modern's, so at level 20 its most HP changes with the preset; its HP changes by the same amount, never below 1 for one that stood and never above the new
    /// most (full stays full, 1 stays 1), both ways. The most HP is worked out here from the preset's own base HP, the IVs, the EVs and the level, not read back.
    #[test]
    pub(crate) fn the_hit_points_keep_in_step_with_the_most_hp_when_the_rules_change() {
        use firered_native_prototype::core::{OtId, Pokemon, Rules};
        let world = world();
        let path = firered_native_prototype::TestPath::new(format!("fr3d-hp-swap-{}-{:?}.json", firered_native_prototype::test_run_id(), std::thread::current().id()));
        for (from, to) in [(Rules::modern(), Rules::firered()), (Rules::firered(), Rules::modern())] {
            for start in [Some(1u16), Some(20), None] {
                let _ = std::fs::remove_file(&path);
                let mut game = Game::new(&world, "pallet");
                let mut session = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
                session.state.rules = Some(from);
                session.follow_rules();
                session.state.party.clear();
                let species = session.data.ids["SPECIES_MAGCARGO"];
                let mut mon = Pokemon::create(&session.data, &mut session.state.rng, species, 20, 31, Some(0x1234_0000), OtId::Player, session.state.trainer_id).unwrap();
                let max_hp = |data: &firered_native_prototype::core::Data, mon: &Pokemon| {
                    let base = u32::from(data.kind_row(mon.species, mon.form).unwrap().base[0]);
                    ((2 * base + u32::from(mon.ivs[0]) + u32::from(mon.evs[0]) / 4) * u32::from(mon.level) / 100 + u32::from(mon.level) + 10) as i32
                };
                let (old_max, base_from) = (max_hp(&session.data, &mon), session.data.kind_row(mon.species, mon.form).unwrap().base[0]);
                assert_eq!(i32::from(mon.stats[0]), old_max, "its most HP under {:?}", from.preset());
                mon.hp = start.unwrap_or(mon.stats[0]);
                let hp = i32::from(mon.hp);
                session.state.party.push(mon);
                session.state.rules = Some(to);
                session.follow_rules();
                let held = &session.state.party[0];
                let new_max = max_hp(&session.data, held);
                assert_ne!(base_from, session.data.kind_row(held.species, held.form).unwrap().base[0], "the base HP differs between the presets");
                assert_eq!(i32::from(held.stats[0]), new_max, "its most HP under {:?}", to.preset());
                assert_eq!(i32::from(held.hp), (hp + new_max - old_max).clamp(1, new_max), "{:?} to {:?} from {hp} of {old_max}", from.preset(), to.preset());
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    /// BUG-24511ded: the autosave a crossing makes due is written off the game's thread; what lands is what a write on it would have written.
    #[test]
    fn the_autosave_on_the_way_is_written_off_the_games_thread() {
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-behind-{}-{:?}", firered_native_prototype::test_run_id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("native-state.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
        session.save_recovery_behind(&game).unwrap();
        assert!(writing(&recovery_path(&path)), "the write is another thread's");
        finish_writing(&recovery_path(&path)).unwrap();
        // the frame of the crossing does not turn the save into bytes either: the writing thread does
        let on: Vec<_> = ENCODED_ON.lock().unwrap().iter().filter(|(p, _)| *p == recovery_path(&path)).map(|(_, t)| *t).collect();
        assert!(on.len() == 1 && on[0] != std::thread::current().id(), "made into bytes on {on:?}");
        let written = read_save(&recovery_path(&path), &session.data, &world).unwrap();
        assert_eq!(written.exploration_fixture.map, "pallet");
        assert!(!recovery_path(&path).with_extension("pending").exists());
    }

    /// H-16: AUTOSAVE is a rule. A new game (Modern) autosaves; FireRed original writes nothing; a save from
    /// 0.6.0 takes its preset's value and says so once when it is on.
    #[test]
    pub(crate) fn autosave_follows_the_rules_and_a_0_6_0_save_takes_its_preset() {
        use firered_native_prototype::core::Rules;
        let world = world();
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-autosave-{}-{:?}", firered_native_prototype::test_run_id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("native-state.json");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
        assert!(session.autosave, "a new game is Modern: on");
        session.save_recovery(&game).unwrap();
        assert!(recovery_path(&path).exists(), "on writes it");
        let _ = std::fs::remove_file(recovery_path(&path));
        // FireRed original: off, nothing written.
        session.state.rules = Some(Rules::firered());
        session.save_now(&game).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut again = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
        assert!(!again.autosave && again.notice.is_none());
        again.save_recovery(&game).unwrap();
        assert!(!recovery_path(&path).exists(), "off writes nothing");
        // A 0.6.0 save: rules without the AUTOSAVE row.
        for (rules, on) in [(Rules::modern(), true), (Rules::firered(), false), (Rules { split: false, ..Rules::modern() }, true)] {
            let mut text: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            text["state"]["rules"] = serde_json::to_value(Rules { autosave: None, ..rules }).unwrap();
            assert!(text["state"]["rules"].get("autosave").is_none(), "no row in the file");
            std::fs::write(&path, serde_json::to_vec(&text).unwrap()).unwrap();
            let mut game = Game::new(&world, "pallet");
            let old = Session::open_with_seed(path.clone(), true, &mut game, &world, 5);
            assert_eq!(old.autosave, on, "{rules:?}");
            assert_eq!(old.notice.as_ref().map(|n| n.0.as_str()), on.then_some(AUTOSAVE_LINE), "{rules:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The launcher design v2 (H-3, H-9): SAVE 2's autosave is the one AUTOSAVE, and a game loaded from it
    /// saves back to SAVE 2.
    #[test]
    fn the_three_saves_share_one_autosave_that_remembers_its_save() {
        use super::super::files::{Slot, path};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-autosave-one-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        assert_eq!(recovery_path(&path(&base, Slot::Manual(2))), path(&base, Slot::Autosave));
        assert_eq!(recovery_path(&path(&base, Slot::Manual(1))), path(&base, Slot::Autosave));
        assert_eq!(recovery_path(Path::new("x/native-integration-1.json")), Path::new("x/native-integration-1.recovery.json"));
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(path(&base, Slot::Manual(2)), true, &mut game, &world, 4);
        session.autosave = true;
        session.save_now(&game).unwrap();
        game.facing = Cell(1, 0);
        session.save_recovery(&game).unwrap();
        assert!(path(&base, Slot::Autosave).exists());
        let mut game = Game::new(&world, "pallet");
        let mut loaded = Session::open_from_autosave(&path(&base, Slot::Manual(1)), &mut game, &world);
        assert_eq!(game.facing, Cell(1, 0), "the autosave's game");
        assert!(loaded.error.is_empty(), "{}", loaded.error);
        loaded.save_now(&game).unwrap();
        assert!(path(&base, Slot::Manual(2)).exists() && !path(&base, Slot::Manual(1)).exists(), "saves back to SAVE 2");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// V3 test 2 (V3-3, V3-7): SAVE's menu chooses the save written; writing over another game's save leaves no
    /// file of that game; saving again over its own keeps one previous file, of this game.
    #[test]
    fn saving_over_another_game_leaves_nothing_of_it() {
        use super::super::files::{Slot, path, previous};
        let world = world();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-save-choice-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // Game A in SAVE 1, saved twice (so it has a previous file).
        let mut a = Game::new(&world, "pallet");
        let mut first = Session::open_with_seed(path(&base, Slot::Manual(1)), true, &mut a, &world, 1);
        first.save_now(&a).unwrap();
        a.facing = Cell(-1, 0);
        first.save_now(&a).unwrap();
        let game_a = [std::fs::read(path(&base, Slot::Manual(1))).unwrap(), std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap()];
        // Game B, a new game: SAVE's menu picks SAVE 3, then SAVE 1, which holds game A.
        let mut b = Game::new(&world, "pallet");
        let mut second = Session::new_game(path(&base, Slot::Manual(2)), &mut b, &world);
        second.choose_manual(3);
        assert_eq!(second.manual(), Some(3));
        second.choose_manual(1);
        assert!(second.has_save() && !second.is_own(1), "SAVE 1 holds another game: V3-3's question");
        b.facing = Cell(1, 0);
        second.save_now(&b).unwrap();
        for f in std::fs::read_dir(&base).unwrap().flatten() {
            let bytes = std::fs::read(f.path()).unwrap();
            assert!(!game_a.contains(&bytes), "{:?} still holds game A", f.file_name());
        }
        assert!(second.is_own(1));
        // Saving game B again over its own save keeps its previous file, of game B.
        let before = std::fs::read(path(&base, Slot::Manual(1))).unwrap();
        second.save_now(&b).unwrap();
        assert_eq!(std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap(), before);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// BL-2948: a recovery point is written only at a quiet moment, never mid-battle or while a script runs.
    #[test]
    fn a_recovery_point_waits_for_a_quiet_moment() {
        let world = world();
        let mut game = Game::new(&world, "pallet");
        assert!(quiet(false, &game));
        assert!(!quiet(true, &game), "a battle");
        game.script_locked = true;
        assert!(!quiet(false, &game), "a script");
        game.script_locked = false;
        game.dialogue = Some(("MOM".into(), vec!["...".into()], 0));
        assert!(!quiet(false, &game), "a dialogue");
    }

    /// BL-2950: the start question says the day as well as the time.
    #[test]
    fn when_says_the_day() {
        // 2026-11-29 12:00 UTC.
        let now = 1_795_953_600;
        assert_eq!(when_at(now - 3600, now, 0), "today at 11:00");
        assert_eq!(when_at(now - 86_400, now, 0), "yesterday at 12:00");
        assert_eq!(when_at(now - 2 * 86_400, now, 0), "on 27 Nov at 12:00");
        assert_eq!(when_at(now - 365 * 86_400, now, 0), "on 29 Nov 2025 at 12:00");
        // Local time: one hour ahead moves 23:30 UTC on the 28th into the 29th.
        assert_eq!(when_at(now - 12 * 3600 - 1800, now, 3600), "today at 00:30");
        assert_eq!(civil(0), (1970, 1, 1));
    }

    /// RUNNING SHOES by preset (the owner's choice, 2026-12-04), from a new game through the player's own start: NEW GAME (Session::begin), the
    /// frame's rule (Session::follow_shoes), then B held while he walks out (the grid step's gate, lib.rs). Under Modern he runs from the
    /// first step (8 ticks a cell, FireRed's run) and FireRed's flag is his; under FireRed original he walks (16) until FireRed's own flag, which
    /// the aide sets, and then runs.
    #[test]
    fn a_new_game_runs_at_once_under_modern_and_from_the_aide_under_firered_original() {
        use firered_native_prototype::{core::Rules, EAST, Input};
        let world = world();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let ticks = |game: &Game| {
            let mut g = Game::new(&world, "pallet");
            g.running_shoes = game.running_shoes;
            g.facing = EAST;
            g.tick(&world, Input { direction: Some(EAST), run: true, interact: false });
            g.motion.unwrap().duration
        };
        for (rules, flag, want) in [(Rules::modern(), true, 8), (Rules::firered(), false, 16)] {
            let mut game = Game::new(&world, "pallet");
            let mut session = Session::begin(Default::default(), &mut game, &world, &intro);
            session.state.rules = Some(rules);
            session.follow_shoes(&mut game);
            assert_eq!((session.state.has_running_shoes(), ticks(&game)), (flag, want), "{rules:?}");
            // The aide's scene sets FireRed's flag (PewterCity/scripts.inc 722): the frame's rule lets him run, under either preset.
            session.state.events.flag_set(firered_native_prototype::core::FLAG_SYS_B_DASH);
            session.follow_shoes(&mut game);
            assert_eq!(ticks(&game), 8, "{rules:?}: with FireRed's flag he runs");
        }
    }

    /// D-557: a new game, the switch to FireRed original at once (before the aide's scene point) takes the shoes back: B held does not run; once
    /// BROCK is beaten the aide's trigger cell fires (FireRed's scene), its script sets FireRed's flag, and he runs. A switch after the scene
    /// point keeps them.
    #[test]
    fn switching_to_firered_original_at_the_start_leaves_the_shoes_to_the_aide() {
        use firered_native_prototype::{core::{Rules, FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY, FLAG_SYS_B_DASH, VAR_MAP_SCENE_PEWTER_CITY}, EAST, Input};
        let world = world();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let ticks = |game: &Game| {
            let mut g = Game::new(&world, "pallet");
            g.running_shoes = game.running_shoes;
            g.facing = EAST;
            g.tick(&world, Input { direction: Some(EAST), run: true, interact: false });
            g.motion.unwrap().duration
        };
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::begin(Default::default(), &mut game, &world, &intro);
        session.follow_shoes(&mut game);
        assert_eq!(ticks(&game), 8, "Modern: he runs");
        session.switch_rules(&mut game, Rules::firered());
        session.follow_shoes(&mut game);
        assert_eq!((ticks(&game), session.state.has_running_shoes()), (16, false), "switched at once: he walks");
        // BROCK's win (PewterCity_Gym/scripts.inc 16, 18), then the aide's trigger cell fires FireRed's scene, which sets the flag.
        session.state.events.var_set(VAR_MAP_SCENE_PEWTER_CITY, 1).unwrap();
        session.state.events.flag_clear(FLAG_HIDE_PEWTER_CITY_RUNNING_SHOES_GUY);
        session.state.events.flag_set(0x820);
        session.follow_shoes(&mut game);
        let data = firered_native_prototype::actors::Data::source();
        let fired = data.maps["pewter"].coord_at(firered_native_prototype::Cell(46, 22), 3, &session.state).unwrap().map(|c| c.script.clone());
        assert_eq!(fired.as_deref(), Some("PewterCity_EventScript_RunningShoesAideTriggerMid"), "the aide's scene plays");
        session.state.events.flag_set(FLAG_SYS_B_DASH);
        session.follow_shoes(&mut game);
        assert_eq!(ticks(&game), 8, "after the scene he runs");
        // After the scene point the switch keeps them.
        let mut kept = Game::new(&world, "pallet");
        let mut later = Session::begin(Default::default(), &mut kept, &world, &intro);
        later.follow_shoes(&mut kept);
        later.state.events.flag_set(0x820);
        later.switch_rules(&mut kept, Rules::firered());
        later.follow_shoes(&mut kept);
        assert_eq!((ticks(&kept), later.state.has_running_shoes()), (8, true), "switched after BROCK: kept");
    }

    /// The shoes are only ever given, never taken: Original to Modern gives them (and FireRed's flag, so the aide's scene never plays);
    /// Modern to Original keeps them; a save made before the split (`running_shoes` on, no flag) under FireRed original keeps running. A new
    /// FireRed original game's save (shoes off, no flag) loads still without them.
    #[test]
    pub(crate) fn the_shoes_are_given_by_the_switch_and_never_taken_with_it_or_from_an_old_save() {
        use firered_native_prototype::core::Rules;
        let world = world();
        let intro = firered_native_prototype::intro::Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::begin(Default::default(), &mut game, &world, &intro);
        session.state.rules = Some(Rules::firered());
        session.follow_shoes(&mut game);
        assert!(!game.running_shoes && !session.shoes_pending(&game), "FireRed original, new game: none, and nothing waits");
        session.state.rules = Some(Rules::modern());
        assert!(session.shoes_pending(&game), "the switch to Modern is noticed by the next frame");
        session.follow_shoes(&mut game);
        assert!(game.running_shoes && session.state.has_running_shoes(), "Original to Modern gives the shoes and the flag");
        session.state.rules = Some(Rules::firered());
        session.follow_shoes(&mut game);
        assert!(game.running_shoes && session.state.has_running_shoes() && !session.shoes_pending(&game), "Modern to Original keeps them");
        // An old save: it ran (`running_shoes` on in every save before the split) and has no flag.
        let save = firered_native_prototype::TestPath::new(format!("fr3d-shoes-{}-{:?}.json", firered_native_prototype::test_run_id(), std::thread::current().id()));
        for (shoes, kept) in [(true, true), (false, false)] {
            let mut game = Game::new(&world, "pallet");
            let mut old = Session::open_with_seed(save.clone(), true, &mut game, &world, 5);
            old.state.rules = Some(Rules::firered());
            game.running_shoes = shoes;
            old.save_now(&game).unwrap();
            let mut loaded_into = Game::new(&world, "pallet");
            let mut loaded = Session::open(save.clone(), true, &mut loaded_into, &world);
            loaded.follow_shoes(&mut loaded_into);
            assert_eq!((loaded_into.running_shoes, loaded.state.has_running_shoes()), (kept, false), "FireRed original save with the shoes {shoes}");
        }
        let _ = std::fs::remove_file(&save);
    }
}

/// Each frame: the RUNNING SHOES follow the rules and FireRed's flag (Session::follow_shoes); nothing is touched while they agree.
pub(super) fn follow_shoes(mut session: ResMut<Session>, mut simulation: ResMut<Simulation>) {
    if session.shoes_pending(&simulation.game) {
        session.follow_shoes(&mut simulation.game);
    }
}

/// Each frame: the session's base stats follow its rules (Session::follow_rules); nothing is touched while they agree.
pub(super) fn follow_rules(mut session: ResMut<Session>) {
    // NO BAG LIMIT: the bag takes the rule each frame (a plain flag; nothing is touched while they agree).
    if session.state.bag.unlimited != session.state.rules().bag_unlimited() {
        session.state.follow_bag_rule();
    }
    // SH-1: the shiny odds follow the rules (the one test, core::is_shiny, reads them).
    firered_native_prototype::core::set_shiny_odds(session.state.rules().shiny_odds());
    let modern = session.state.rules().split;
    if modern != session.data.modern_numbers || modern != session.state.pp_modern || session.state.stats_modern != Some(modern) {
        session.follow_rules();
    }
}
