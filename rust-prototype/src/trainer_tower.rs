//! The Trainer Tower's rules (0.22.0 TT-5, TT-6, TT-7): FireRed's `src/trainer_tower.c`, built ahead of the Seven Island maps (TT-1) and
//! tested against a small party, not the Tower's rooms.
//!
//! What it is. Four modes (SINGLE, DOUBLE, KNOCKOUT, MIXED), each with its own saved record; the party healed at the start (the lobby's
//! script does it: `special HealPlayerParty`); every foe's level the player's highest party level; no EXP and no money (`Encounter`);
//! two usable Pokemon to enter a double floor; which of a trainer's six Pokemon fight is FireRed's pick by floor; losing ends the run;
//! the Owner on the roof, and the prize once per mode (`give_prize`); the timer (F-51) and the results board (F-61).
//!
//! The floors' scripts are FireRed's, already in data/field.json: each `ttower_*` macro sets VAR_0x8004 to a `TRAINER_TOWER_FUNC_*`
//! and runs `special CallTrainerTowerFunc`; `call` is that special, with its inputs and outputs spelled out so the field can set the
//! variables, the strings, the layout and the battle (nothing here touches the screen).
//!
//! Hooks the Seven Island maps and the field must make (each marked `HOOK` below and listed by the build report). 0.24.0 line: the specials,
//! the layout, the music, the timer, gStringVar4, the battle start, the results board and the eggs are hooked (field_screen.rs "CallTrainerTowerFunc",
//! `start_tower_battle`, start_menu.rs):
//! - HOOK(TT-1 specials) DONE: field_screen.rs's special match gets an arm for "CallTrainerTowerFunc" that builds a `Call` from VAR_0x8004,
//!   0x8005, 0x8006, VAR_TEMP_1, VAR_TEMP_3 and the map's layout, runs `call`, and writes the `Out` back (`Out::result` to VAR_RESULT,
//!   `strings` to the three string variables, `text` to the message buffer, `text_color` to VAR_TEXT_COLOR, `gfx` to the named variables).
//! - HOOK(TT-1 layout) DONE (`Map::set_layout_named`): `Out::layout` is a layout name to swap the map to (SetCurrentMapLayout); the maps are the other builder's.
//! - HOOK(battle start) DONE (`start_tower_battle`: a trainer battle of mode 200, `Battle::no_exp`, a row of money 0): `Out::battle` is an `Encounter` the field turns into a trainer battle (`Battle::from_matchup`, or `from_double`
//!   when `double`) with `no_exp` and `no_money` honoured: no experience is given, no prize money is paid.
//! - HOOK(timer) DONE: `Tower::tick` is called with the real seconds passed, once a frame, next to the play-time chip (start_menu.rs).
//! - HOOK(board) DONE (a box of `board_text`): `Out::board` is the results board's rows; `close_board` takes it down.
//! - HOOK(music) DONE: `Out::song` is the encounter song to play (PlayNewMapMusic).
//! - HOOK(eggs) DONE (`Pokemon::is_egg`, as SPECIES_OR_EGG != SPECIES_EGG): `usable` and `party_max_level` count every Pokemon that has a species; when eggs are in the party (0.22.0 breeding) an
//!   egg must not count in either (FireRed: SPECIES_OR_EGG).
use crate::core::{Data, OtId, Pokemon, Rng, State};
use crate::easy_chat::EasyChat;
use crate::tower_sets::{Floor, Sets, TowerMon};
use serde::{Deserialize, Serialize};

/// The longest time the Tower keeps, in frames: 215999 (59 minutes 59.98 seconds).
pub const MAX_TIME: u32 = 215_999;
/// FireRed's timer counts frames of its 60 Hz screen; this game counts the same units of real time (Q-12).
pub const FRAMES_PER_SECOND: f64 = 60.0;
/// The four modes, each with a record.
pub const MODES: usize = 4;

/// `struct TrainerTower`: one mode's record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// This run's time so far, in frames.
    pub timer: u32,
    /// The best finished run. MAX_TIME when there is none. (FireRed XORs it with the save's key; here it is kept plain.)
    pub best_time: u32,
    /// Floors of this run cleared (0 to 8); it also picks which of a trainer's Pokemon fight.
    pub floors_cleared: u8,
    /// The set the record is of (`gTrainerTowerLocalHeader.id`); a record of another set is reset.
    pub set_id: u8,
    pub received_prize: bool,
    pub checked_final_time: bool,
    pub spoke_to_owner: bool,
    pub has_lost: bool,
    /// The timer is counting (FireRed: the vblank counter points at it).
    pub running: bool,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            timer: 0,
            best_time: MAX_TIME,
            floors_cleared: 0,
            set_id: 0,
            received_prize: false,
            checked_final_time: false,
            spoke_to_owner: false,
            has_lost: false,
            running: false,
        }
    }
}

/// The player's Tower save: the mode in play (`towerChallengeId`) and the four records. A new game has nothing in it, and a save made
/// before the Tower loads with this default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tower {
    pub mode: u8,
    pub records: [Record; MODES],
    /// Part of a frame the timer has not counted yet (not saved).
    #[serde(skip)]
    spare: f64,
}

/// What `GetMonsStateToDoubles` answers (the macro `ttower_checkdoubles` sets VAR_RESULT to it).
pub const TWO_USABLE: u16 = 0;
pub const ONE_MON: u16 = 1;
pub const ONE_USABLE: u16 = 2;

/// `CHALLENGE_STATUS_*`.
pub const STATUS_LOST: u16 = 0;
pub const STATUS_NORMAL: u16 = 2;

impl Tower {
    /// A save with nothing in it is left out of the file (the field has no Tower yet in most saves).
    pub fn is_new(&self) -> bool {
        *self == Tower::default()
    }

    fn index(&self) -> usize {
        usize::from(self.mode).min(MODES - 1)
    }
    /// The record of the mode in play (`TRAINER_TOWER`).
    pub fn record(&self) -> &Record {
        &self.records[self.index()]
    }
    /// A state made to stand on floor `floor` of a run (a scene's start): the floors under it cleared, a DOUBLE's where its box is one.
    pub fn stand_on(&mut self, floor: u8, double: bool) {
        self.mode = u8::from(double);
        self.record_mut().floors_cleared = floor.saturating_sub(1);
    }

    fn record_mut(&mut self) -> &mut Record {
        let i = self.index();
        &mut self.records[i]
    }

    /// `ValidateOrResetCurTrainerTowerRecord`: a record of another set starts again (no best time, the prize to be had again).
    pub fn validate(&mut self, set_id: u8) {
        let r = self.record_mut();
        if r.set_id != set_id {
            r.set_id = set_id;
            r.best_time = MAX_TIME;
            r.received_prize = false;
        }
    }

    /// `StartTrainerTowerChallenge` (ttower_startchallenge): a mode of 4 or more is SINGLE; the run starts clean and the timer runs.
    pub fn start(&mut self, sets: &Sets, mode: u16) {
        self.mode = if usize::from(mode) >= MODES { 0 } else { mode as u8 };
        self.validate(sets.set_id);
        let r = self.record_mut();
        r.floors_cleared = 0;
        r.timer = 0;
        r.spoke_to_owner = false;
        r.checked_final_time = false;
        r.running = true;
        self.spare = 0.;
    }

    /// The timer counts real time in FireRed's units, from the lobby's start to the Owner's first word, and holds at MAX_TIME.
    pub fn tick(&mut self, seconds: f64) {
        if !self.record().running {
            self.spare = 0.;
            return;
        }
        self.spare += seconds.max(0.) * FRAMES_PER_SECOND;
        let whole = self.spare.floor();
        self.spare -= whole;
        let r = self.record_mut();
        r.timer = r.timer.saturating_add(whole as u32);
        if r.timer >= MAX_TIME {
            r.timer = MAX_TIME;
            r.running = false;
        }
    }

    /// `TrainerTowerAddFloorCleared`.
    pub fn floor_cleared(&mut self) {
        let r = self.record_mut();
        r.floors_cleared = r.floors_cleared.saturating_add(1);
    }

    /// `GetOwnerState`: stops the timer; 0 first word, 1 spoken to before, 2 spoken to with the prize and the time dealt with.
    pub fn owner_state(&mut self) -> u16 {
        let r = self.record_mut();
        r.running = false;
        let mut state = 0;
        if r.spoke_to_owner {
            state += 1;
        }
        if r.received_prize && r.checked_final_time {
            state += 1;
        }
        r.spoke_to_owner = true;
        state
    }

    /// `CheckFinalTime`: 0 a new best (kept), 1 not one, 2 the time was already checked.
    pub fn check_final_time(&mut self) -> u16 {
        let r = self.record_mut();
        let answer = if r.checked_final_time {
            2
        } else if r.best_time > r.timer {
            r.best_time = r.timer;
            0
        } else {
            1
        };
        r.checked_final_time = true;
        answer
    }

    /// `TrainerTowerResumeTimer` (after a battle, a faint, a load): counts again unless the Owner was spoken to; a timer at the limit stays there.
    pub fn resume_timer(&mut self) {
        let r = self.record_mut();
        if !r.spoke_to_owner {
            if r.timer >= MAX_TIME {
                r.timer = MAX_TIME;
            } else {
                r.running = true;
            }
        }
    }

    /// `TrainerTowerSetPlayerLost`: the run is over.
    pub fn set_lost(&mut self) {
        self.record_mut().has_lost = true;
    }

    /// `GetTrainerTowerChallengeStatus`: LOST once (the receptionist says so), then NORMAL.
    pub fn challenge_status(&mut self) -> u16 {
        let r = self.record_mut();
        if r.has_lost {
            r.has_lost = false;
            STATUS_LOST
        } else {
            STATUS_NORMAL
        }
    }

    /// `GetCurrentTime`: the timer, held at the limit.
    pub fn current_time(&mut self) -> u32 {
        let r = self.record_mut();
        if r.timer >= MAX_TIME {
            r.running = false;
            r.timer = MAX_TIME;
        }
        r.timer
    }

    /// `GiveChallengePrize`: 2 already had, 0 given (the item's name comes back), 1 no room in the bag (the prize stays to be had).
    pub fn give_prize(&mut self, data: &Data, sets: &Sets, bag: &mut crate::core::Bag, events: &mut crate::core::Events) -> Result<(u16, String), String> {
        let item = sets.prize_item(self.mode).ok_or("The Tower has no prize for this mode")?.to_string();
        if self.record().received_prize {
            return Ok((2, String::new()));
        }
        let id = data.id(&item)?;
        if bag.add(data, events, id, 1) {
            self.record_mut().received_prize = true;
            Ok((0, crate::shops::item_name(data, id)))
        } else {
            Ok((1, String::new()))
        }
    }

    /// The results board (`ShowResultsBoard`): a row for each mode, with that mode's own best time. (FireRed's loop reads the mode in
    /// play four times, so its four rows show one time; this fixes it, F-61.)
    pub fn board(&mut self, sets: &Sets) -> Vec<(String, String)> {
        self.validate(sets.set_id);
        (0..MODES)
            .map(|i| (sets.modes.get(i).cloned().unwrap_or_default(), time_text(self.records[i].best_time)))
            .collect()
    }
}

/// The minutes, seconds and hundredths of a time in frames, as FireRed's `PRINT_TOWER_TIME` makes them (the hundredths are
/// `frames * 168 / 100` of the last second's frames, as written).
pub fn time_parts(frames: u32) -> (u32, u32, u32) {
    let minutes = frames / 3600;
    let rest = frames % 3600;
    (minutes, rest / 60, rest % 60 * 168 / 100)
}

/// A time as the board writes it (`gText_XMinYZSec`: "{minutes}MIN. {seconds}.{hundredths}SEC."; the minutes and seconds right-aligned
/// to two places, the hundredths with a leading zero).
pub fn time_text(frames: u32) -> String {
    let (m, s, c) = time_parts(frames);
    format!("{m:>2}MIN. {s:>2}.{c:02}SEC.")
}

/// `GetMonsStateToDoubles`: ONE_MON for a party of one (an egg counts here, as CalculatePlayerPartyCount counts it), else TWO_USABLE when two
/// or more can fight (an egg never can), else ONE_USABLE.
pub fn doubles_state(party: &[Pokemon]) -> u16 {
    let count = party.iter().filter(|p| p.species != 0).count();
    if count == 1 {
        return ONE_MON;
    }
    if party.iter().filter(|p| p.species != 0 && p.hp != 0 && !p.is_egg).count() > 1 {
        TWO_USABLE
    } else {
        ONE_USABLE
    }
}

/// `GetPartyMaxLevel`: every foe is made at this level (F-57).
pub fn party_max_level(party: &[Pokemon]) -> u8 {
    party.iter().filter(|p| p.species != 0 && !p.is_egg).map(|p| p.level).max().unwrap_or(0)
}

/// `CreateBattleTowerMon` (TT-7): the Pokemon of a Tower trainer's pool at `level`: its stored personality (so its nature), original trainer
/// number, moves (with full PP), held item, nickname, friendship, EVs, IVs and ability number, whatever the rules; the same for every
/// trainer under Modern (Q-13). Its level is the one asked for, never the data's.
pub fn tower_mon(data: &Data, m: &TowerMon, level: u8, player_id: u32) -> Result<Pokemon, String> {
    fn id(data: &Data, name: &str) -> Result<u16, String> {
        if name.ends_with("_NONE") { Ok(0) } else { data.id(name) }
    }
    let species = data.id(&m.species)?;
    let mut rng = Rng { state: 0, calls: 0 };
    let mut mon = Pokemon::create(data, &mut rng, species, level, 0, Some(m.personality), OtId::Preset(m.ot_id), player_id)?;
    for (slot, name) in m.moves.iter().enumerate() {
        mon.moves[slot] = id(data, name)?;
    }
    mon.pp = [0; 4];
    mon.pp_bonuses = 0;
    mon.owed_moves.clear();
    mon.forgotten.clear();
    mon.held_item = id(data, &m.held_item)?;
    mon.nickname = Some(m.nickname.clone());
    mon.set_friendship(m.friendship);
    mon.evs = m.evs;
    mon.ivs = m.ivs;
    mon.ability_num = m.ability_num;
    mon.recalculate(data)?;
    mon.restore_pp(data)?;
    mon.hp = mon.stats[0];
    Ok(mon)
}

/// What the floor, the sets and the words need to say.
pub struct Env<'a> {
    pub data: &'a Data,
    pub sets: &'a Sets,
    pub ec: &'a EasyChat,
}

/// One foe trainer's two speeches (shown in the battle: `GetTrainerTowerOpponentWinText` and `...LoseText`) and the colour of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Speeches {
    /// Said when the player loses (the trainer's `speechWin`).
    pub win: String,
    /// Said when the player wins (the trainer's `speechLose`).
    pub lose: String,
    /// 0 male, 1 female: the text colour.
    pub gender: u8,
}

/// A Tower battle to start (`DoTrainerTowerBattle` after `BuildEnemyParty`).
#[derive(Clone, Debug)]
pub struct Encounter {
    /// The foes' party in order: two Pokemon for a single floor, one from each of two trainers for a double floor, one for a knockout round.
    pub foes: Vec<Pokemon>,
    pub double: bool,
    /// BATTLE_TYPE_TRAINER_TOWER: the battle gives no experience and no prize money (F-52).
    pub no_exp: bool,
    pub no_money: bool,
    /// The opponent's name and class as the battle says them ("MARK", "HIKER").
    pub name: String,
    pub class_name: String,
    /// The model's picture (`TRAINER_PIC_...`) when the class has one.
    pub pic: Option<String>,
    /// One for each trainer the foes come from (two on a double floor).
    pub speeches: Vec<Speeches>,
}

/// `BuildEnemyParty` and `InitTrainerTowerBattleStruct`: the battle with trainer `trainer` (0 to 2) of `floor`, the picks decided by the
/// floors cleared so far and the level by the player's party.
pub fn encounter(env: &Env, state: &State, floor: &Floor, trainer: usize) -> Result<Encounter, String> {
    let r = state.tower.record();
    let fc = usize::from(r.floors_cleared).min(env.sets.num_floors as usize - 1);
    let level = party_max_level(&state.party);
    if level == 0 {
        return Err("The Tower needs a Pokemon on the team".into());
    }
    let named = |i: usize| floor.trainers.get(i).and_then(Option::as_ref).ok_or_else(|| format!("The floor has no trainer {i}"));
    let mon = |t: usize, pool: u8| -> Result<Pokemon, String> {
        let m = named(t)?.mons.get(usize::from(pool)).ok_or("The pool has no such Pokemon")?;
        tower_mon(env.data, m, level, state.trainer_id)
    };
    let picks = &env.sets.picks;
    let (foes, from): (Vec<Pokemon>, Vec<usize>) = match floor.challenge_type {
        1 => (vec![mon(0, picks.double[fc][0])?, mon(1, picks.double[fc][1])?], vec![0, 1]),
        2 => (vec![mon(trainer, picks.knockout[fc][trainer])?], vec![trainer]),
        _ => (vec![mon(trainer, picks.single[fc][0])?, mon(trainer, picks.single[fc][1])?], vec![trainer]),
    };
    let t = named(trainer)?;
    let look = env.sets.looks.get(&t.facility_class).ok_or("The class has no look")?;
    let speeches = from
        .iter()
        .map(|&i| {
            let t = named(i)?;
            // A double floor asks the first trainer's class for each person (TrainerTowerGetOpponentTextColor); `gender` does.
            Ok(Speeches { win: env.ec.speech(&t.speech_win), lose: env.ec.speech(&t.speech_lose), gender: env.sets.gender(floor, i) })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Encounter {
        foes,
        double: floor.challenge_type == 1,
        no_exp: true,
        no_money: true,
        name: t.name.clone(),
        class_name: look.class_name.clone(),
        pic: look.model_pic.clone(),
        speeches,
    })
}

/// A call of `special CallTrainerTowerFunc`: the variables it reads. `layout_offset` is the map's layout minus the lobby's (0 lobby,
/// 1 to 8 the floors, 9 the roof): a map the Tower's script runs on says it (HOOK(TT-1 specials)).
#[derive(Clone, Copy, Debug, Default)]
pub struct Call {
    /// VAR_0x8004: a `TRAINER_TOWER_FUNC_*`.
    pub func: u16,
    /// VAR_0x8005 and VAR_0x8006: a function's arguments.
    pub arg5: u16,
    pub arg6: u16,
    /// VAR_TEMP_1 (the trainer in front of the player) and VAR_TEMP_3 (which person of a pair speaks).
    pub temp1: u16,
    pub temp3: u16,
    pub layout_offset: u16,
}

/// What `call` gives back for the field to set.
#[derive(Debug, Default)]
pub struct Out {
    /// VAR_RESULT.
    pub result: Option<u16>,
    /// gStringVar1 to 3.
    pub strings: [Option<String>; 3],
    /// gStringVar4: a speech, in the field text's form (`\n`, `\l`).
    pub text: Option<String>,
    /// VAR_TEXT_COLOR: the speaker's gender.
    pub text_color: Option<u8>,
    /// The people's pictures to set: the variable's name and the `OBJ_EVENT_GFX_...` it takes.
    pub gfx: Vec<(&'static str, String)>,
    /// The layout to swap the map to.
    pub layout: Option<String>,
    pub battle: Option<Encounter>,
    pub song: Option<String>,
    pub board: Option<Vec<(String, String)>>,
    pub close_board: bool,
}

/// The `TRAINER_TOWER_FUNC_*` numbers.
pub mod func {
    pub const INIT_FLOOR: u16 = 0;
    pub const GET_SPEECH: u16 = 1;
    pub const DO_BATTLE: u16 = 2;
    pub const GET_CHALLENGE_TYPE: u16 = 3;
    pub const CLEARED_FLOOR: u16 = 4;
    pub const GET_FLOOR_CLEARED: u16 = 5;
    pub const START_CHALLENGE: u16 = 6;
    pub const GET_OWNER_STATE: u16 = 7;
    pub const GIVE_PRIZE: u16 = 8;
    pub const CHECK_FINAL_TIME: u16 = 9;
    pub const RESUME_TIMER: u16 = 10;
    pub const SET_LOST: u16 = 11;
    pub const GET_CHALLENGE_STATUS: u16 = 12;
    pub const GET_TIME: u16 = 13;
    pub const SHOW_RESULTS: u16 = 14;
    pub const CLOSE_RESULTS: u16 = 15;
    pub const CHECK_DOUBLES: u16 = 16;
    pub const GET_NUM_FLOORS: u16 = 17;
    pub const SHOULD_WARP_TO_COUNTER: u16 = 18;
    pub const ENCOUNTER_MUSIC: u16 = 19;
    pub const GET_BEAT_CHALLENGE: u16 = 20;
}

/// The Tower's sets and the Easy Chat words, read once (data/trainer_tower.json, data/easy_chat.json).
pub fn sets() -> &'static Sets {
    static SETS: std::sync::OnceLock<Sets> = std::sync::OnceLock::new();
    SETS.get_or_init(Sets::source)
}
pub fn easy_chat() -> &'static EasyChat {
    static WORDS: std::sync::OnceLock<EasyChat> = std::sync::OnceLock::new();
    WORDS.get_or_init(EasyChat::source)
}

/// The results board as a box's text: a line for each mode, its name and its best time.
pub fn board_text(rows: &[(String, String)]) -> String {
    rows.iter().map(|(mode, time)| format!("{mode}  {time}")).collect::<Vec<_>>().join("\n")
}

/// `Call::layout_offset` of the roof: LAYOUT_TRAINER_TOWER_ROOF follows the eight floors' layouts (data/layouts/layouts.json).
pub const ROOF: u16 = 9;
/// `Call::layout_offset` of the elevator: no floor's and not the roof's, one past it.
const ELEVATOR: u16 = 10;

/// `Call::layout_offset` of a map (HOOK(TT-1 specials)): 0 the lobby, 1 to 8 the floors, 9 the roof, 10 the elevator; None for any other map.
pub fn layout_offset(map: &str) -> Option<u16> {
    match map {
        "trainer_tower_lobby" => Some(0),
        "trainer_tower_roof" => Some(ROOF),
        "trainer_tower_elevator" => Some(ELEVATOR),
        _ => map.strip_prefix("trainer_tower_").and_then(|f| f.strip_suffix('f')).and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=8).contains(n)),
    }
}

/// The name of the second layout (`Map::alt_layouts`) a layout of `Out::layout` is: `LAYOUT_TRAINER_TOWER_3F_DOUBLES` is "doubles", the
/// knockout one "knockout", any other (the floor's own, the roof's) None, the map's first layout (HOOK(TT-1 layout)).
pub fn alt_layout_name(layout: &str) -> Option<&'static str> {
    if layout.ends_with("_DOUBLES") {
        Some("doubles")
    } else if layout.ends_with("_KNOCKOUT") {
        Some("knockout")
    } else {
        None
    }
}

/// `CallTrainerTowerFunc`: one function of the Tower's script special, on the player's game.
pub fn call(env: &Env, state: &mut State, c: Call) -> Result<Out, String> {
    // SetUpTrainerTowerDataStruct reads the set for the mode in play and validates its record before every function.
    state.tower.validate(env.sets.set_id);
    let mode = state.tower.mode;
    let sets = env.sets;
    // The floor the map is (CURR_FLOOR); the lobby and roof are none.
    let floor = c.layout_offset.checked_sub(1).and_then(|i| u8::try_from(i).ok()).and_then(|i| sets.floor(mode, i));
    let need_floor = || floor.ok_or_else(|| "This function is called on one of the Tower's floors".to_string());
    let mut out = Out::default();
    match c.func {
        func::INIT_FLOOR => {
            if c.layout_offset > u16::from(sets.num_floors) {
                // Past the floors: the roof (a result the script reads as "no more floors").
                out.result = Some(3);
                out.layout = sets.layouts.get("roof").cloned();
            } else {
                let f = need_floor()?;
                out.result = Some(u16::from(f.challenge_type));
                let row = sets.floor_layouts.get(usize::from(c.layout_offset) - 1).ok_or("No layout for this floor")?;
                out.layout = row.get(usize::from(f.challenge_type)).cloned();
                // SetTrainerTowerNPCGraphics: the variables the floor's people read their pictures from.
                match f.challenge_type {
                    0 => out.gfx.push(("VAR_OBJ_GFX_ID_1", sets.sprite(f, 0).to_string())),
                    1 => {
                        out.gfx.push(("VAR_OBJ_GFX_ID_0", sets.sprite(f, 0).to_string()));
                        out.gfx.push(("VAR_OBJ_GFX_ID_3", sets.sprite(f, 1).to_string()));
                    }
                    _ => {
                        for (slot, var) in ["VAR_OBJ_GFX_ID_2", "VAR_OBJ_GFX_ID_0", "VAR_OBJ_GFX_ID_1"].into_iter().enumerate() {
                            out.gfx.push((var, sets.sprite(f, slot).to_string()));
                        }
                    }
                }
            }
        }
        func::GET_SPEECH => {
            // VAR_0x8005: 2 before, 3 the player lost, 4 the player won, 5 after; VAR_0x8006: the trainer.
            let f = need_floor()?;
            let trainer = usize::from(c.arg6);
            // The words are the trainer's own; on a double floor the class (so the colour) is trainer 0's, for the person VAR_TEMP_3 names.
            let slot = if f.challenge_type == 1 { usize::from(c.temp3) } else { trainer };
            let t = f.trainers.get(trainer).and_then(Option::as_ref).ok_or("The floor has no such trainer")?;
            let words = match c.arg5 {
                2 => &t.speech_before,
                3 => &t.speech_win,
                4 => &t.speech_lose,
                5 => &t.speech_after,
                other => return Err(format!("The Tower has no speech {other}")),
            };
            out.text = Some(env.ec.speech(words));
            if c.arg5 != 5 {
                out.text_color = Some(sets.gender(f, slot));
            }
        }
        func::DO_BATTLE => {
            out.battle = Some(encounter(env, state, need_floor()?, usize::from(c.temp1))?);
        }
        func::GET_CHALLENGE_TYPE => {
            if c.arg5 == 0 {
                out.result = Some(u16::from(need_floor()?.challenge_type));
            }
        }
        func::CLEARED_FLOOR => state.tower.floor_cleared(),
        func::GET_FLOOR_CLEARED => {
            // GetFloorAlreadyCleared (src/trainer_tower.c 759-767), so the player can walk back down through cleared floors to the lobby's
            // nurse and mart. It asks for no floor: it reads CURR_FLOOR.floorIdx, floors[mapLayoutId - LAYOUT_TRAINER_TOWER_1F]. The roof
            // runs it too (TrainerTower_OnFrame's TrainerTower_EventScript_EnterFloor, data/scripts/trainer_tower.inc 74-87), where that
            // is floors[8], one past the state's MAX_TRAINER_TOWER_FLOORS: the byte lies just past the state's AllocZeroed block. In the
            // field's heap AllocInternal splits a free block with 32 bytes or more to spare (src/malloc.c 64-89), so the bytes there are
            // the next block's header (struct MemBlock, bool16 flag first), whose second byte is 0. So 9 <= 0 is false and the roof
            // answers TRUE. The elevator's ON_FRAME is the same script: its map's layout is no floor's either, and it answers TRUE.
            let floor_idx = match floor {
                Some(f) => f.floor_idx,
                None if c.layout_offset == ROOF || c.layout_offset == ELEVATOR => 0,
                None => return Err("This function is called on one of the Tower's floors or its roof".to_string()),
            };
            let r = state.tower.record();
            let open = u16::from(r.floors_cleared) + 1 == c.layout_offset && c.layout_offset <= u16::from(floor_idx);
            out.result = Some(u16::from(!open));
        }
        func::START_CHALLENGE => state.tower.start(sets, c.arg5),
        func::GET_OWNER_STATE => out.result = Some(state.tower.owner_state()),
        func::GIVE_PRIZE => {
            let State { tower, bag, events, .. } = state;
            let (result, name) = tower.give_prize(env.data, sets, bag, events)?;
            out.result = Some(result);
            out.strings[1] = (result == 0).then_some(name);
        }
        func::CHECK_FINAL_TIME => out.result = Some(state.tower.check_final_time()),
        func::RESUME_TIMER => state.tower.resume_timer(),
        func::SET_LOST => state.tower.set_lost(),
        func::GET_CHALLENGE_STATUS => out.result = Some(state.tower.challenge_status()),
        func::GET_TIME => {
            let (m, s, cs) = time_parts(state.tower.current_time());
            out.strings = [Some(format!("{m:>2}")), Some(format!("{s:>2}")), Some(format!("{cs:02}"))];
        }
        func::SHOW_RESULTS => out.board = Some(state.tower.board(sets)),
        func::CLOSE_RESULTS => out.close_board = true,
        func::CHECK_DOUBLES => out.result = Some(doubles_state(&state.party)),
        func::GET_NUM_FLOORS => {
            // True (with the number) only for a set shorter than the Tower's eight floors, which only an e-Reader set is: never here.
            let first = sets.floor(mode, 0).ok_or("The mode has no first floor")?;
            let short = sets.num_floors != first.floor_idx;
            out.result = Some(u16::from(short));
            if short {
                out.strings[0] = Some(sets.num_floors.to_string());
            }
        }
        func::SHOULD_WARP_TO_COUNTER => out.result = Some(0),
        func::ENCOUNTER_MUSIC => {
            let f = need_floor()?;
            let t = f.trainers.get(usize::from(c.temp1)).and_then(Option::as_ref).ok_or("The floor has no such trainer")?;
            out.song = sets.looks.get(&t.facility_class).map(|l| l.music.clone());
        }
        func::GET_BEAT_CHALLENGE => out.result = Some(u16::from(state.tower.record().spoke_to_owner)),
        other => return Err(format!("The Tower has no function {other}")),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        data: Data,
        sets: Sets,
        ec: EasyChat,
    }
    impl World {
        fn new() -> Self {
            Self { data: Data::source(), sets: Sets::source(), ec: EasyChat::source() }
        }
        fn env(&self) -> Env<'_> {
            Env { data: &self.data, sets: &self.sets, ec: &self.ec }
        }
        /// A game with a seeded party of the given levels.
        fn state(&self, levels: &[u8]) -> State {
            let mut state = State::new(&self.data, 42, 1234);
            let species = self.data.id("SPECIES_BULBASAUR").unwrap();
            for level in levels {
                let id = state.trainer_id;
                let mon = Pokemon::create(&self.data, &mut state.rng, species, *level, 31, None, OtId::Player, id).unwrap();
                state.party.push(mon);
            }
            state
        }
        fn call(&self, state: &mut State, func: u16, arg5: u16, layout_offset: u16) -> Out {
            call(&self.env(), state, Call { func, arg5, layout_offset, ..Call::default() }).unwrap()
        }
    }

    /// The elevator's own entry script (TrainerTower_OnFrame) asks what the floors' does, whether the floor is cleared; FireRed
    /// runs it there, so the game answers as on the roof instead of ending the script with an error.
    #[test]
    fn the_elevator_s_entry_script_is_answered() {
        let w = World::new();
        let mut state = w.state(&[30]);
        w.call(&mut state, func::START_CHALLENGE, 0, 0);
        let here = layout_offset("trainer_tower_elevator").expect("the elevator is one of the Tower's maps");
        assert_eq!(w.call(&mut state, func::GET_FLOOR_CLEARED, 0, here).result, Some(1));
        assert_eq!(w.call(&mut state, func::SHOULD_WARP_TO_COUNTER, 0, here).result, Some(0));
        w.call(&mut state, func::RESUME_TIMER, 0, here);
    }

    /// TT-8: a SINGLE run from the lobby to the roof through the specials the floors' scripts call: the levels are the party's highest,
    /// no EXP and no money, each floor clears, the Owner gives the prize once and the time is stored.
    #[test]
    fn a_single_run_from_the_lobby_to_the_roof() {
        let w = World::new();
        let mut state = w.state(&[30, 42, 18]);
        w.call(&mut state, func::START_CHALLENGE, 0, 0);
        assert_eq!(state.tower.mode, 0);
        for floor in 1..=8u16 {
            let init = w.call(&mut state, func::INIT_FLOOR, 0, floor);
            assert_eq!(init.result, Some(0), "floor {floor} is a single floor");
            assert!(init.layout.as_deref().is_some_and(|l| l.starts_with("LAYOUT_TRAINER_TOWER_")));
            assert_eq!(w.call(&mut state, func::GET_FLOOR_CLEARED, 0, floor).result, Some(0), "floor {floor} is the one to fight");
            let battle = call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: floor, temp1: 0, ..Call::default() }).unwrap().battle.unwrap();
            assert_eq!(battle.foes.len(), 2);
            assert!(battle.foes.iter().all(|m| m.level == 42 && m.hp == m.stats[0]), "the foes are the party's highest level");
            assert!(battle.no_exp && battle.no_money && !battle.double);
            w.call(&mut state, func::CLEARED_FLOOR, 0, floor);
            // The floor just cleared is open for walking back through, not for fighting again.
            assert_eq!(w.call(&mut state, func::GET_FLOOR_CLEARED, 0, floor).result, Some(1));
        }
        assert_eq!(state.tower.record().floors_cleared, 8);
        // The roof. Its ON_FRAME asks ttower_isfloorcleared too: TRUE there (floors[8] is read past the state: GET_FLOOR_CLEARED).
        assert_eq!(w.call(&mut state, func::INIT_FLOOR, 0, 9).result, Some(3));
        assert_eq!(w.call(&mut state, func::GET_FLOOR_CLEARED, 0, ROOF).result, Some(1));
        state.tower.tick(60.);
        assert_eq!(w.call(&mut state, func::GET_OWNER_STATE, 0, 9).result, Some(0));
        let prize = w.call(&mut state, func::GIVE_PRIZE, 0, 9);
        assert_eq!((prize.result, prize.strings[1].as_deref()), (Some(0), Some("UP-GRADE")));
        assert_eq!(w.call(&mut state, func::GIVE_PRIZE, 0, 9).result, Some(2), "the prize comes once");
        assert_eq!(w.call(&mut state, func::CHECK_FINAL_TIME, 0, 9).result, Some(0));
        assert_eq!(state.tower.records[0].best_time, 3600);
        assert_eq!(w.call(&mut state, func::CHECK_FINAL_TIME, 0, 9).result, Some(2));
        assert_eq!(w.call(&mut state, func::GET_OWNER_STATE, 0, 9).result, Some(2));
    }

    /// The timer counts real time at 60 a second, from the start to the Owner's first word, and holds at the limit.
    #[test]
    fn the_timer_counts_real_time_and_stops_at_the_owner() {
        let w = World::new();
        let mut state = w.state(&[10]);
        state.tower.tick(5.);
        assert_eq!(state.tower.record().timer, 0, "nothing counts before the start");
        w.call(&mut state, func::START_CHALLENGE, 1, 0);
        for _ in 0..10 {
            state.tower.tick(0.1);
        }
        assert_eq!(state.tower.record().timer, 60);
        state.tower.tick(2.5);
        assert_eq!(state.tower.record().timer, 210);
        let time = w.call(&mut state, func::GET_TIME, 0, 0);
        assert_eq!(time.strings, [Some(" 0".to_string()), Some(" 3".to_string()), Some("50".to_string())]);
        w.call(&mut state, func::GET_OWNER_STATE, 0, 9);
        state.tower.tick(100.);
        assert_eq!(state.tower.record().timer, 210, "the Owner stops the clock");
        // A run left running holds at the limit.
        w.call(&mut state, func::START_CHALLENGE, 1, 0);
        state.tower.tick(10_000.);
        assert_eq!(state.tower.record().timer, MAX_TIME);
        assert!(!state.tower.record().running);
    }

    /// TT-6: the results board shows each mode's own time (FireRed shows the one in play four times).
    #[test]
    fn the_board_shows_each_modes_own_time() {
        let w = World::new();
        let mut state = w.state(&[10]);
        for (i, frames) in [3600, 7200, 10_800, 14_400].into_iter().enumerate() {
            state.tower.records[i].best_time = frames;
            state.tower.records[i].set_id = w.sets.set_id;
        }
        let board = w.call(&mut state, func::SHOW_RESULTS, 0, 0).board.unwrap();
        let texts: Vec<&str> = board.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(texts, [" 1MIN.  0.00SEC.", " 2MIN.  0.00SEC.", " 3MIN.  0.00SEC.", " 4MIN.  0.00SEC."]);
        assert_eq!(board.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["SINGLE", "DOUBLE", "KNOCKOUT", "MIXED"]);
        // No best time yet reads as the limit.
        assert_eq!(time_text(MAX_TIME), "59MIN. 59.99SEC.");
    }

    /// HOOK(eggs): an egg is no one to fight with (FireRed's SPECIES_OR_EGG check): it counts toward a party of one, never as usable for a
    /// double floor, and never sets the level every foe is made at.
    #[test]
    fn an_egg_never_counts_as_usable_or_as_the_top_level() {
        let w = World::new();
        let mut state = w.state(&[50, 20, 10]);
        state.party[0].is_egg = true;
        assert_eq!(party_max_level(&state.party), 20, "the egg's level is not the party's top");
        assert_eq!(doubles_state(&state.party), TWO_USABLE, "two others can fight");
        let mut pair = w.state(&[40, 30]);
        pair.party[0].is_egg = true;
        assert_eq!(doubles_state(&pair.party), ONE_USABLE, "an egg and one Pokemon is one usable");
        assert_eq!(party_max_level(&pair.party), 30);
        let mut alone = w.state(&[40]);
        alone.party[0].is_egg = true;
        assert_eq!(doubles_state(&alone.party), ONE_MON, "a party of one is one, an egg too");
        assert_eq!(party_max_level(&alone.party), 0, "and no one to level the foes by");
    }

    /// A double floor needs two Pokemon that can fight.
    #[test]
    fn doubles_need_two_usable_pokemon() {
        let w = World::new();
        let mut state = w.state(&[10]);
        assert_eq!(doubles_state(&state.party), ONE_MON);
        let second = state.party[0].clone();
        state.party.push(second);
        assert_eq!(doubles_state(&state.party), TWO_USABLE);
        state.party[1].hp = 0;
        assert_eq!(doubles_state(&state.party), ONE_USABLE);
        assert_eq!(w.call(&mut state, func::CHECK_DOUBLES, 0, 0).result, Some(ONE_USABLE));
    }

    /// A loss ends the run: the receptionist hears it once, then the status is normal again.
    #[test]
    fn a_loss_is_told_once() {
        let w = World::new();
        let mut state = w.state(&[10]);
        w.call(&mut state, func::START_CHALLENGE, 2, 0);
        w.call(&mut state, func::SET_LOST, 0, 3);
        assert_eq!(w.call(&mut state, func::GET_CHALLENGE_STATUS, 0, 0).result, Some(STATUS_LOST));
        assert_eq!(w.call(&mut state, func::GET_CHALLENGE_STATUS, 0, 0).result, Some(STATUS_NORMAL));
    }

    /// Each mode's prize is its own, and a mode started again does not give it twice.
    #[test]
    fn each_mode_has_its_prize() {
        let w = World::new();
        let mut state = w.state(&[10]);
        let mut given = Vec::new();
        for mode in 0..4u16 {
            w.call(&mut state, func::START_CHALLENGE, mode, 0);
            given.push(w.call(&mut state, func::GIVE_PRIZE, 0, 9).strings[1].clone().unwrap());
            assert_eq!(w.call(&mut state, func::GIVE_PRIZE, 0, 9).result, Some(2));
        }
        assert_eq!(given, ["UP-GRADE", "DRAGON SCALE", "METAL COAT", "KING'S ROCK"]);
        // A mode 4 or more is SINGLE (StartTrainerTowerChallenge).
        w.call(&mut state, func::START_CHALLENGE, 9, 0);
        assert_eq!(state.tower.mode, 0);
    }

    /// MIXED reads each floor's own type: its 4th floor is a double one, its 6th a knockout round of three (Q-11).
    #[test]
    fn a_mixed_floor_is_fought_as_its_set_says() {
        let w = World::new();
        let mut state = w.state(&[20, 25]);
        w.call(&mut state, func::START_CHALLENGE, 3, 0);
        let types: Vec<u16> = (1..=8u16).map(|f| w.call(&mut state, func::GET_CHALLENGE_TYPE, 0, f).result.unwrap()).collect();
        assert_eq!((types[3], types[5]), (1, 2));
        // The 4th floor's battle is a double one: one Pokemon from each of the first two trainers.
        let battle = call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: 4, temp1: 0, ..Call::default() }).unwrap().battle.unwrap();
        assert!(battle.double && battle.foes.len() == 2 && battle.speeches.len() == 2);
        // The 6th floor's: one Pokemon of the trainer asked for, three rounds.
        for t in 0..3 {
            let b = call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: 6, temp1: t, ..Call::default() }).unwrap().battle.unwrap();
            assert!(!b.double && b.foes.len() == 1 && b.foes[0].level == 25);
        }
    }

    /// The DOUBLE run (and the double floors of the MIXED one): every battle has exactly two foes, one Pokemon from each of two trainers, so
    /// a double battle's foe side never has a third to send in (the board's `doubles-foe-replacements`: the counts are of the data).
    #[test]
    fn every_double_floor_has_two_foes_and_no_reserve() {
        let w = World::new();
        let mut state = w.state(&[20, 25]);
        w.call(&mut state, func::START_CHALLENGE, 1, 0);
        for floor in 1..=8u16 {
            let b = call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: floor, temp1: 0, ..Call::default() }).unwrap().battle.unwrap();
            assert!(b.double && b.foes.len() == 2 && b.speeches.len() == 2, "DOUBLE floor {floor}");
        }
        let mut mixed = w.state(&[20, 25]);
        w.call(&mut mixed, func::START_CHALLENGE, 3, 0);
        for floor in 1..=8u16 {
            if w.call(&mut mixed, func::GET_CHALLENGE_TYPE, 0, floor).result == Some(1) {
                let b = call(&w.env(), &mut mixed, Call { func: func::DO_BATTLE, layout_offset: floor, temp1: 0, ..Call::default() }).unwrap().battle.unwrap();
                assert!(b.double && b.foes.len() == 2, "MIXED floor {floor}");
            }
        }
    }

    /// trainer_tower.c 400-433 (sSingleBattleChallengeMonIdxs, sDoubleBattleChallengeMonIdxs, sKnockoutChallengeMonIdxs), written out from the
    /// decomp, not read from the data the game uses, so the data is checked against FireRed's own table.
    const DECOMP_SINGLE: [[usize; 2]; 8] = [[0, 2], [1, 3], [2, 4], [3, 5], [4, 1], [5, 2], [0, 3], [1, 4]];
    const DECOMP_DOUBLE: [[usize; 2]; 8] = [[0, 1], [1, 3], [2, 0], [3, 4], [4, 2], [5, 2], [0, 3], [1, 5]];
    const DECOMP_KNOCKOUT: [[usize; 3]; 8] = [[0, 2, 4], [1, 3, 5], [2, 3, 1], [3, 4, 0], [4, 1, 2], [5, 0, 3], [0, 5, 2], [1, 4, 5]];

    /// BuildEnemyParty (trainer_tower.c 988-1024) for every mode, every floor, every trainer a floor asks for, and three parties
    /// (highest level 5, 42 and 100) through the specials the floors call: a SINGLE floor's trainer has two Pokemon (its pool's picks
    /// for the floors cleared so far), a DOUBLE floor one from each of its first two trainers, a KNOCKOUT floor's three rounds one
    /// each (MIXED reads each floor's own kind); every foe is at the party's highest level, at full HP, and is the pool's own Pokemon
    /// the decomp's table picks; the battle gives no EXP and no money.
    #[test]
    fn every_floor_of_every_mode_starts_with_its_count_picks_and_the_party_s_level() {
        let w = World::new();
        for top in [5u8, 42, 100] {
            for mode in 0..4u16 {
                let mut state = w.state(&[3, top, 2]);
                w.call(&mut state, func::START_CHALLENGE, mode, 0);
                for floor in 1..=8u16 {
                    let kind = w.call(&mut state, func::GET_CHALLENGE_TYPE, 0, floor).result.unwrap();
                    let floor_data = w.sets.floor(mode as u8, floor as u8 - 1).unwrap();
                    assert_eq!(kind, u16::from(floor_data.challenge_type), "mode {mode} floor {floor}");
                    if mode < 3 {
                        assert_eq!(kind, mode, "a pure mode's floors are all its kind");
                    }
                    w.call(&mut state, func::INIT_FLOOR, 0, floor);
                    let fc = usize::from(floor) - 1;
                    assert_eq!(usize::from(state.tower.record().floors_cleared), fc, "the floors cleared so far are the floor's number less one");
                    let rounds = if kind == 2 { 3 } else { 1 };
                    for t in 0..rounds {
                        let name = format!("top {top} mode {mode} floor {floor} trainer {t}");
                        let b = call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: floor, temp1: t, ..Call::default() }).unwrap().battle.unwrap_or_else(|| panic!("{name}: no battle"));
                        assert!(b.no_exp && b.no_money, "{name}");
                        assert_eq!(b.double, kind == 1, "{name}");
                        let want: Vec<(usize, usize)> = match kind {
                            1 => vec![(0, DECOMP_DOUBLE[fc][0]), (1, DECOMP_DOUBLE[fc][1])],
                            2 => vec![(usize::from(t), DECOMP_KNOCKOUT[fc][usize::from(t)])],
                            _ => vec![(usize::from(t), DECOMP_SINGLE[fc][0]), (usize::from(t), DECOMP_SINGLE[fc][1])],
                        };
                        assert_eq!(b.foes.len(), want.len(), "{name}: the foes' count");
                        assert_eq!(b.speeches.len(), if kind == 1 { 2 } else { 1 }, "{name}: one speaker for each trainer the foes come from");
                        for (foe, (trainer, pick)) in b.foes.iter().zip(want) {
                            let row = &floor_data.trainers[trainer].as_ref().unwrap().mons[pick];
                            assert_eq!(foe.species, w.data.id(&row.species).unwrap(), "{name}: the pool's Pokemon {pick} of trainer {trainer}");
                            assert_eq!((foe.level, foe.hp), (top, foe.stats[0]), "{name}: the party's highest level, full HP");
                        }
                    }
                    w.call(&mut state, func::CLEARED_FLOOR, 0, floor);
                }
                assert_eq!(state.tower.record().floors_cleared, 8, "mode {mode}: eight floors cleared");
            }
        }
    }

    /// A party with no Pokemon has no highest level (GetPartyMaxLevel is 0): the floor's battle is refused with a reason, never started
    /// against level-0 foes.
    #[test]
    fn a_floor_battle_with_no_pokemon_on_the_team_is_refused_not_started() {
        let w = World::new();
        let mut state = w.state(&[]);
        w.call(&mut state, func::START_CHALLENGE, 0, 0);
        assert!(call(&w.env(), &mut state, Call { func: func::DO_BATTLE, layout_offset: 1, temp1: 0, ..Call::default() }).is_err(), "no Pokemon, no level: the Tower says so");
    }

    /// TT-7: the Pokemon keep their stored personality (nature), EVs, IVs, ability number and moves; the level is the party's.
    #[test]
    fn a_tower_pokemon_keeps_its_stored_fields() {
        let w = World::new();
        let floor = w.sets.floor(0, 0).unwrap();
        let t = floor.trainers[0].as_ref().unwrap();
        for m in &t.mons {
            let mon = tower_mon(&w.data, m, 50, 7).unwrap();
            assert_eq!((mon.personality, mon.ot_id, mon.evs, mon.ivs, mon.ability_num, mon.friendship), (m.personality, m.ot_id, m.evs, m.ivs, m.ability_num, m.friendship));
            assert_eq!(mon.level, 50);
            assert_eq!(mon.species, w.data.id(&m.species).unwrap());
            let moves: Vec<u16> = m.moves.iter().map(|n| if n.ends_with("_NONE") { 0 } else { w.data.id(n).unwrap() }).collect();
            assert_eq!(mon.moves.to_vec(), moves);
            for (mv, pp) in mon.moves.iter().zip(mon.pp) {
                assert_eq!(*mv != 0, pp > 0, "a move has its full PP, an empty slot none");
            }
            assert_eq!(mon.hp, mon.stats[0]);
            assert_eq!(mon.personality % 25, m.personality % 25, "its nature is its personality's");
        }
    }

    /// A speech reads through the table (TT-3) and the speaker's colour is the class's gender (TT-4).
    #[test]
    fn a_speech_is_said_in_the_speakers_colour() {
        let w = World::new();
        let mut state = w.state(&[10]);
        w.call(&mut state, func::START_CHALLENGE, 0, 0);
        let said = call(&w.env(), &mut state, Call { func: func::GET_SPEECH, arg5: 2, arg6: 0, layout_offset: 1, ..Call::default() }).unwrap();
        let text = said.text.unwrap();
        assert!(!text.is_empty() && text.contains("\\n"), "{text}");
        assert!(said.text_color.unwrap() <= 1);
        let after = call(&w.env(), &mut state, Call { func: func::GET_SPEECH, arg5: 5, arg6: 0, layout_offset: 1, ..Call::default() }).unwrap();
        assert!(after.text.is_some() && after.text_color.is_none());
    }

    /// Floor load: the layout swaps by the floor's type and the people take the class's sprites.
    #[test]
    fn a_floor_loads_with_its_layout_and_people() {
        let w = World::new();
        let mut state = w.state(&[10]);
        w.call(&mut state, func::START_CHALLENGE, 1, 0);
        let init = w.call(&mut state, func::INIT_FLOOR, 0, 1);
        assert_eq!(init.result, Some(1));
        assert_eq!(init.layout.as_deref(), Some("LAYOUT_TRAINER_TOWER_1F_DOUBLES"));
        let vars: Vec<&str> = init.gfx.iter().map(|(v, _)| *v).collect();
        assert_eq!(vars, ["VAR_OBJ_GFX_ID_0", "VAR_OBJ_GFX_ID_3"]);
        assert!(init.gfx.iter().all(|(_, g)| g.starts_with("OBJ_EVENT_GFX_")));
        let music = call(&w.env(), &mut state, Call { func: func::ENCOUNTER_MUSIC, layout_offset: 1, temp1: 0, ..Call::default() }).unwrap();
        assert!(music.song.is_some_and(|s| s.starts_with("MUS_ENCOUNTER_")));
    }

    /// A save made before the Tower, and one that has not entered it, carry nothing of it.
    #[test]
    fn an_untouched_tower_is_not_saved() {
        let t = Tower::default();
        assert!(t.is_new());
        let mut started = t.clone();
        started.records[1].timer = 5;
        assert!(!started.is_new());
        let json = serde_json::to_string(&started).unwrap();
        let back: Tower = serde_json::from_str(&json).unwrap();
        assert_eq!(back, started);
    }
}
