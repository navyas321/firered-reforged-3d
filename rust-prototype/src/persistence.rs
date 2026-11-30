//! Saving (BL-2862 first half, step T1 of design BL-2861-catching-team-saving.md section 7).
//!
//! - Starting the game continues from your save; no setting, no restart.
//! - You choose when to save (SAVE in the start menu, or F5). Nothing is written every frame.
//! - A recovery point (`native-state.recovery.json`) is written after each battle, each heal, each map
//!   change and on a normal exit, never during a battle, a script or a dialogue (an exit then keeps the
//!   last one). It is OPTION's AUTOSAVE (BL-2960), off by default: off, nothing is written, and an
//!   autosave already there is offered once and then kept aside as `native-state.autosave-<time>.bak`. If it is newer than your save
//!   when the game starts, you are asked which one to continue from.
//! - `save_format`: missing means 1 (v0.2.0); this version writes 2 (nicknames, saved_at). Older
//!   formats are upgraded on load. A file that cannot be read is kept untouched and reported.
//! - One bag: the Route 1 Potion of the scripts-off game goes straight into the real bag.
//! - The first save over a file an older version wrote (format 1: v0.2.0, v0.3.0) first keeps a copy
//!   of it as `native-state.format1.bak`, made once and never overwritten: an update must never cost a
//!   player their save. Setup keeps it with the save (it is a `native-state*.bak` file).
//! - A save that cannot be read (damaged, or made by a newer version) is kept as it was; the first save
//!   after it sets it aside as `native-state.unreadable-<time>.bak`, a name never reused, instead of
//!   writing over it. Its recovery point, if readable, is still offered at start.
use super::{Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::{
    Cell, Game, World,
    core::{Data, State},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The one-time copy of a save written by an older version, beside it (see the module notes).
pub(super) const OLDER_SAVE_COPY: &str = "native-state.format1.bak";

/// Before the first write over a save an older version made: keeps one copy of it, never replaced.
/// Returns whether a copy was made now. A file that is not a save is left to the reader's report.
pub(super) fn keep_older_save(path: &Path) -> Result<bool, String> {
    let Ok(bytes) = std::fs::read(path) else { return Ok(false) };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return Ok(false) };
    let format = value.get("save_format").and_then(serde_json::Value::as_u64).unwrap_or(1);
    let copy = path.with_file_name(OLDER_SAVE_COPY);
    if format >= u64::from(SAVE_FORMAT) || copy.exists() {
        return Ok(false);
    }
    std::fs::write(&copy, &bytes).map_err(|e| format!("could not keep a copy of the older save: {e}"))?;
    Ok(true)
}

/// Before the first write over a save that could not be read: moves it aside under a name that is never
/// reused (`<name>.unreadable-<time>.bak`), so no later save can write over it. Returns where it went.
pub(super) fn set_aside_unreadable(path: &Path) -> Result<PathBuf, String> {
    let stem = path.file_stem().map_or_else(|| "native-state".to_string(), |s| s.to_string_lossy().into_owned());
    let base = format!("{stem}.unreadable-{}", now_secs());
    let aside = (0..)
        .map(|n| path.with_file_name(if n == 0 { format!("{base}.bak") } else { format!("{base}-{n}.bak") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| path.with_extension("unreadable.bak"));
    std::fs::rename(path, &aside).map_err(|e| format!("could not set the unreadable save aside: {e}"))?;
    Ok(aside)
}

/// The save format this version writes.
pub(super) const SAVE_FORMAT: u32 = 2;
fn format_one() -> u32 {
    1
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Position {
    map: String,
    cell: Cell,
    facing: Cell,
    running_shoes: bool,
}
impl Position {
    fn capture(game: &Game) -> Self {
        Self {
            map: game.map.clone(),
            cell: game.position,
            facing: game.facing,
            running_shoes: game.running_shoes,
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
    /// The manual save the game was last saved to (1 to 3), so a game loaded from the AUTOSAVE saves back to
    /// its own (the launcher design, H-9). Missing in saves made before 0.7.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manual: Option<u8>,
}

#[derive(Resource)]
pub(super) struct Session {
    pub(super) data: Data,
    pub(super) state: State,
    pub(super) actors:
        std::collections::HashMap<String, Vec<firered_native_prototype::actors::Template>>,
    pub(super) actor_initialized: bool,
    path: PathBuf,
    pub(super) active: bool,
    /// The save file could not be read at start: the first save sets it aside instead of writing over it.
    unreadable: bool,
    /// Which file the unreadable one is (SAVE moves between saves, H-6).
    unreadable_at: Option<PathBuf>,
    /// The save this game came from or was last saved to: SAVE over any other save keeps that one in
    /// the SAVE RECYCLE BIN first (H-8). None for a new game.
    loaded_from: Option<PathBuf>,
    pub error: String,
    /// One line for the text box and the seconds it still shows ("Saved at 18:42.").
    pub notice: Option<(String, f32)>,
    /// OPTION's AUTOSAVE (BL-2960, D-79): off by default; off, no autosave is written at all.
    pub autosave: bool,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The one-time line when a save from before 0.6.0 moves to the Modern rules.
pub(super) const RULES_LINE: &str = "This game now uses the Modern rules. OPTION, RULES changes them.";
/// The one-time line when a save from 0.6.0 gets AUTOSAVE from its preset and it is on (H-16).
pub(super) const AUTOSAVE_LINE: &str = "AUTOSAVE is on. OPTION, RULES changes it.";
/// ES-6's line, once, for a save on the old Modern set.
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
    State::new(data, seed, (seed.rotate_left(13) & 0xffff) as u16)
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
    })
}

fn read_save(path: &Path, data: &Data, world: &World) -> Result<Save, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut saved: Save = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if saved.save_format > SAVE_FORMAT {
        return Err(format!("it was made by a newer version (format {})", saved.save_format));
    }
    // Upgrade: format 1 (v0.2.0) only lacks fields that have defaults (nicknames, saved_at).
    saved.save_format = SAVE_FORMAT;
    saved.state.validate(data)?;
    // A save from before this version: its Pokemon are owed the moves they passed in 0.4.0 (once).
    firered_native_prototype::learn::catch_up(data, &mut saved.state);
    let actor_data = firered_native_prototype::actors::Data::source();
    for (map_id, templates) in &saved.actors {
        let definitions = actor_data.maps.get(map_id).ok_or("Unsupported saved actor map")?;
        let map = world.maps.iter().find(|m| &m.id == map_id).ok_or("Unsupported saved actor map")?;
        let mut ids = std::collections::HashSet::new();
        for t in templates {
            if !ids.insert(t.local_id)
                || !definitions.objects.iter().any(|o| o.local_id == t.local_id)
                || t.at.0 < 0
                || t.at.1 < 0
                || t.at.0 >= map.width() as i32
                || t.at.1 >= map.height() as i32
                || t.movement >= 0x51
            {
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
    fn recovery_path(&self) -> PathBuf {
        recovery_path(&self.path)
    }
    /// Start a new game (Settings), keeping the old save as a backup.
    pub fn reset(&mut self, game: &mut Game, enabled: bool) -> Result<(), String> {
        let backup = self.path.with_extension(format!("reset-{}.bak", now_secs()));
        let had_save = self.path.exists();
        if had_save {
            std::fs::rename(&self.path, &backup).map_err(|e| e.to_string())?;
        }
        // The old game's autosave goes to the SAVE RECYCLE BIN too (the launcher design, H-5: nothing deleted).
        if self.recovery_path().exists() {
            let _ = std::fs::rename(self.recovery_path(), self.path.with_extension(format!("autosave-{}.bak", now_secs())));
        }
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
            if had_save {
                std::fs::rename(&backup, &self.path).map_err(|restore| format!("{e}; restore failed: {restore}"))?;
            }
            return Err(e);
        }
        *game = fresh;
        self.active = enabled;
        // The old file, readable or not, is now the reset backup.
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
            autosave: false,
        };
        // A new game is Modern: AUTOSAVE on (H-16). A loaded save sets it from its own rules.
        session.autosave = session.state.rules().autosave();
        if !enabled {
            return session;
        }
        let save = if session.path.exists() {
            match read_save(&session.path, &session.data, world) {
                Ok(saved) => Some(saved),
                Err(e) => {
                    session.error = format!("Your save could not be read ({e}). The file is kept as it was, and set aside when you next save.");
                    session.unreadable = true;
                    session.unreadable_at = Some(session.path.clone());
                    None
                }
            }
        } else {
            None
        };
        if let Some(saved) = save {
            session.apply(saved, game, world);
            session.loaded_from = Some(session.path.clone());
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
                session.apply(saved, game, world);
                session.loaded_from = Some(session.path.clone());
            }
            Err(e) => session.error = format!("The autosave could not be read ({e})."),
        }
        session
    }
    /// NEW GAME (H-7): a new game that saves to `save` when the player chooses SAVE; nothing is read or written now.
    pub fn new_game(save: PathBuf, game: &mut Game, world: &World) -> Self {
        let mut session = Self::open_with_seed(save, false, game, world, new_game_seed(&[]));
        session.active = true;
        session
    }
    fn apply(&mut self, saved: Save, game: &mut Game, world: &World) {
        game.map = saved.exploration_fixture.map;
        game.position = saved.exploration_fixture.cell;
        game.facing = saved.exploration_fixture.facing;
        game.running_shoes = saved.exploration_fixture.running_shoes;
        game.elevation = world.map(&game.map).elevation(game.position);
        // The scripts-off Route 1 Potion is in the real bag; only its "picked up" mark goes to the field.
        if saved.state.events.flag_get(0x230) {
            game.flags.insert("FLAG_GOT_POTION_ON_ROUTE_1".into());
        }
        self.state = saved.state;
        // A save from before 0.6.0 has no rules: it moves to Modern, and says so once (RULES 2a).
        if self.state.rules.is_none() {
            self.state.rules = Some(firered_native_prototype::core::Rules::modern());
            self.notice = Some((RULES_LINE.into(), 8.));
        } else if let Some(rules) = self.state.rules.as_mut() {
            // A save from 0.6.0 has no AUTOSAVE row: it takes its preset's value, and says so once if on.
            let autosave = rules.fill_missing() && rules.autosave();
            // A save from before 0.8.0 has no EXP. SHARE row: ON for the old Modern set, said once (ES-6).
            let exp_share = rules.fill_exp_share();
            let lines: Vec<&str> = [(autosave, AUTOSAVE_LINE), (exp_share, EXP_SHARE_LINE)].iter().filter(|(on, _)| *on).map(|(_, l)| *l).collect();
            if !lines.is_empty() {
                self.notice = Some((lines.join(" "), 8.));
            }
        }
        self.autosave = self.state.rules().autosave();
        self.actors = saved.actors;
        self.actor_initialized = saved.actor_initialized;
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
        self.absorb_fixture_items(game);
        let position = Position::capture(game);
        self.state.map = position.map.clone();
        self.state.position = [position.cell.0, position.cell.1];
        self.state.validate(&self.data)?;
        let saved = Save {
            save_format: SAVE_FORMAT,
            saved_at: now_secs(),
            state: self.state.clone(),
            exploration_fixture: position,
            actors: self.actors.clone(),
            actor_initialized: self.actor_initialized,
            manual: super::files::manual_of(&self.path).map(|n| n as u8),
        };
        let bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
        // Write a temporary file, keep the previous save as .bak, then move the new one in.
        let pending = path.with_extension("pending");
        std::fs::write(&pending, bytes).map_err(|e| e.to_string())?;
        if path.exists() && path == self.path {
            if self.unreadable {
                // A save that could not be read is never written over: it goes aside first.
                set_aside_unreadable(path)?;
                self.unreadable = false;
                self.unreadable_at = None;
            } else {
                // Never write over an older version's save without its one-time copy.
                keep_older_save(path)?;
                let _ = std::fs::copy(path, path.with_extension("bak"));
            }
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
    /// SAVE's Left and Right (H-6): the manual save the next SAVE writes.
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
        let position = Position::capture(game);
        let mut state = self.state.clone();
        state.map = position.map.clone();
        state.position = [position.cell.0, position.cell.1];
        let saved = Save {
            save_format: SAVE_FORMAT,
            saved_at: now_secs(),
            state,
            exploration_fixture: position,
            actors: self.actors.clone(),
            actor_initialized: self.actor_initialized,
            manual: None,
        };
        serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())
    }
    /// Save now (SAVE or F5). Returns FireRed's line for the text box (save.inc gText_PlayerSavedTheGame).
    pub fn save_now(&mut self, game: &Game) -> Result<String, String> {
        if !self.active {
            return Err("Saving is off for this run".into());
        }
        // Another game's save is kept in the SAVE RECYCLE BIN before this game takes its place (H-8).
        if self.path.is_file() && !self.unreadable && self.loaded_from.as_ref() != Some(&self.path) {
            let mut t = now_secs();
            let copy = loop {
                let c = self.path.with_extension(format!("overwritten-{t}.bak"));
                if !c.exists() {
                    break c;
                }
                t += 1;
            };
            std::fs::rename(&self.path, copy).map_err(|e| e.to_string())?;
        }
        self.store(&self.path.clone(), game)?;
        self.loaded_from = Some(self.path.clone());
        // The one autosave is left as it is: it may be another game's (H-3), and CONTINUE takes the newer.
        Ok("RED saved the game.".into())
    }
    /// The quiet recovery point (never asked for; see the module notes).
    pub fn save_recovery(&mut self, game: &Game) -> Result<(), String> {
        if !self.active || !self.autosave {
            return Ok(());
        }
        self.store(&self.recovery_path(), game)
    }
}

/// A quiet moment for a recovery point: no battle, no script, no dialogue, no step under way (BL-2948).
/// A recovery point written at any other time would bring the player back into the middle of it.
pub(super) fn quiet(in_battle: bool, game: &Game) -> bool {
    !in_battle && !game.busy() && game.dialogue.is_none()
}

/// The autosave beside a save. SAVE 1 to SAVE 3 share one AUTOSAVE, today's `native-state.recovery.json`
/// (the launcher design v2, H-3); any other file (the tests' and the packaged check's) has its own.
pub(super) fn recovery_path(save: &Path) -> PathBuf {
    match super::files::manual_of(save) {
        Some(_) => super::files::path(save.parent().unwrap_or(Path::new("")), super::files::Slot::Autosave),
        None => save.with_extension("recovery.json"),
    }
}

/// Recovery moments: after a battle, a heal or a map change (never during a battle or a dialogue), and
/// the one-bag sync. Also counts down the text box notice.
pub(super) fn update(
    mut session: ResMut<Session>,
    simulation: Res<Simulation>,
    battle: Res<super::battle_screen::Screen>,
    time: Res<Time>,
    mut last: Local<Option<(String, bool, u32)>>,
    mut due: Local<bool>,
) {
    if let Some((_, left)) = &mut session.notice {
        *left -= time.delta_secs();
        if *left <= 0. {
            session.notice = None;
        }
    }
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
    if *due && quiet(battle.active, game) {
        *due = false;
        if let Err(e) = session.save_recovery(game) {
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
) {
    if exits.read().next().is_some() && !prefs.menu && quiet(battle.active, &simulation.game) {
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
        // A file that cannot be read is kept as it was and reported.
        let bytes = b"invalid native save";
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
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
mod older_save_tests {
    /// The first 0.4.0 save keeps a byte-identical copy of a format-1 save,
    /// once; a later save never replaces it; a current save makes none.
    #[test]
    fn an_older_save_is_copied_once_before_it_is_rewritten() {
        let dir = std::env::temp_dir().join(format!("fr3d-older-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let save = dir.join("native-state.json");
        let copy = dir.join(super::OLDER_SAVE_COPY);
        // Format 1 has no save_format field.
        let old = br#"{"state":{"money":3000},"exploration_fixture":{}}"#;
        std::fs::write(&save, old).unwrap();
        assert!(super::keep_older_save(&save).unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), old);
        // Rewritten in format 2, saved again: the copy stays the original.
        std::fs::write(&save, br#"{"save_format":2,"state":{"money":10}}"#).unwrap();
        assert!(!super::keep_older_save(&save).unwrap());
        std::fs::write(&save, br#"{"state":{"money":1}}"#).unwrap();
        assert!(!super::keep_older_save(&save).unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), old);
        // A current save, or no save at all, makes no copy.
        std::fs::remove_file(&copy).unwrap();
        std::fs::write(&save, br#"{"save_format":2}"#).unwrap();
        assert!(!super::keep_older_save(&save).unwrap());
        assert!(!copy.exists());
        std::fs::remove_file(&save).unwrap();
        assert!(!super::keep_older_save(&save).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(Path::new("data/world.json")).unwrap()
    }

    // Test 11: real v0.2.0 saves (format 1) still load: team, bag, Pokédex, money, position.
    #[test]
    fn v020_saves_load() {
        let world = world();
        for name in ["v0.2.0-save-a.json", "v0.2.0-save-b.json"] {
            let fixture = Path::new("tests/fixtures").join(name);
            let copy = std::env::temp_dir().join(format!("fr3d-{}-{name}", std::process::id()));
            std::fs::copy(&fixture, &copy).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut game = Game::new(&world, "pallet");
            let session = Session::open_with_seed(copy.clone(), true, &mut game, &world, 1);
            assert!(session.error.is_empty(), "{name}: {}", session.error);
            assert!(!session.state.party.is_empty(), "{name}: the team");
            assert!(world.maps.iter().any(|m| m.id == game.map), "{name}: the position");
            let _ = std::fs::remove_file(copy);
        }
    }

    // Fable's release review: a save that cannot be read is set aside at the first save, byte-identical,
    // under its own name, and never written over; its recovery point is offered at start.
    #[test]
    fn an_unreadable_save_is_set_aside_and_its_recovery_point_offered() {
        let world = world();
        let dir = std::env::temp_dir().join(format!("fr3d-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("native-state.json");
        // A recovery point from an earlier session, then a save file that cannot be read.
        let mut game = Game::new(&world, "pallet");
        let mut earlier = Session::open_with_seed(path.clone(), true, &mut game, &world, 3);
        earlier.autosave = true;
        game.facing = Cell(1, 0);
        earlier.save_recovery(&game).unwrap();
        let bad = b"not a save".to_vec();
        std::fs::write(&path, &bad).unwrap();
        let mut game = Game::new(&world, "pallet");
        let session = Session::open_with_seed(path.clone(), true, &mut game, &world, 3);
        assert!(!session.error.is_empty());
        // The autosave can still be loaded (the launcher's LOAD GAME); saving then sets the bad file aside.
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_from_autosave(&path, &mut game, &world);
        assert_eq!(game.facing, Cell(1, 0));
        let aside = |dir: &Path| {
            let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("native-state.unreadable-"))
                .collect();
            v.sort();
            v
        };
        // The first save sets the unreadable file aside, byte-identical; the save is readable again.
        session.save_now(&game).unwrap();
        let first = aside(&dir);
        assert_eq!(first.len(), 1);
        assert_eq!(std::fs::read(&first[0]).unwrap(), bad);
        let mut reload = Game::new(&world, "pallet");
        assert!(Session::open_with_seed(path.clone(), true, &mut reload, &world, 3).error.is_empty());
        // Later saves never touch it and make no second one.
        session.save_now(&game).unwrap();
        session.save_now(&game).unwrap();
        assert_eq!(aside(&dir), first);
        assert_eq!(std::fs::read(&first[0]).unwrap(), bad);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Test 13: two new games differ; --seed repeats.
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

    /// H-16: AUTOSAVE is a rule. A new game (Modern) autosaves; FireRed original writes nothing; a save from
    /// 0.6.0 takes its preset's value and says so once when it is on.
    #[test]
    fn autosave_follows_the_rules_and_a_0_6_0_save_takes_its_preset() {
        use firered_native_prototype::core::Rules;
        let world = world();
        let dir = std::env::temp_dir().join(format!("fr3d-autosave-{}", std::process::id()));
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
        let base = std::env::temp_dir().join(format!("fr3d-autosave-one-{}", std::process::id()));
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

    /// H-6, H-8: SAVE writes the save chosen with Left and Right; writing over another game's save keeps that
    /// one in the SAVE RECYCLE BIN first; saving again over its own does not.
    #[test]
    fn save_moves_between_saves_and_keeps_another_game_s() {
        use super::super::files::{Slot, earlier_copies, path};
        let world = world();
        let base = std::env::temp_dir().join(format!("fr3d-save-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // Game A in SAVE 1.
        let mut a = Game::new(&world, "pallet");
        let mut first = Session::open_with_seed(path(&base, Slot::Manual(1)), true, &mut a, &world, 1);
        first.save_now(&a).unwrap();
        let game_a = std::fs::read(path(&base, Slot::Manual(1))).unwrap();
        // Game B, a new game, proposed the first empty save: SAVE 2. Right moves it to SAVE 3, Left back to 1.
        let mut b = Game::new(&world, "pallet");
        let mut second = Session::new_game(path(&base, Slot::Manual(2)), &mut b, &world);
        assert_eq!(second.manual(), Some(2));
        second.choose_manual(3);
        assert_eq!(second.manual(), Some(3));
        second.choose_manual(1);
        assert!(second.has_save(), "SAVE 1 holds game A: FireRed's overwrite question follows");
        b.facing = Cell(1, 0);
        second.save_now(&b).unwrap();
        let copies = earlier_copies(&base, Slot::Manual(1));
        assert_eq!(copies.len(), 1, "game A kept: {copies:?}");
        assert_eq!(copies[0].why, "Replaced by another game");
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), game_a);
        // Saving game B again over its own save keeps no copy.
        second.save_now(&b).unwrap();
        assert_eq!(earlier_copies(&base, Slot::Manual(1)).len(), 1);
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
}
