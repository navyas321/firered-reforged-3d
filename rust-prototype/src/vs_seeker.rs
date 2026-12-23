//! The VS SEEKER and rematches (design VS-SEEKER-and-rematches.md, VS-1 to VS-14), the rules only: the table of rematch teams, which
//! team a trainer fights next, who answers a use of the device and how, and the two step counters. The game's side (the scene that
//! plays the use, the marks, the waves) is vs_seeker_scene.rs; the scripts' side is field.rs.
//!
//! Source (pokefirered at the pin): src/vs_seeker.c throughout (sRematches 122-563; the use 775-935; the counters 664-699; the team
//! choice 973-1011 and 1235-1260; the range 1217-1233; the pair rule 1285-1303), src/item_use.c FieldUseFunc_VsSeeker (712-730),
//! data/text/trainers.inc 1-14, data/event_scripts.s 1228-1233. Both presets do FireRed's exactly (VS-1, VS-2).
use crate::actors::{Actors, Data as ActorData};
use crate::core::{Data as CoreData, State};
use crate::field::{Data as Scripts, Vm};
use crate::Cell;
use serde::{Deserialize, Serialize};

/// A slot FireRed's table skips (no new team at that point of the story): vs_seeker.c SKIP.
pub const SKIP: u16 = 0xFFFF;
/// MAX_REMATCH_PARTIES: a row holds the first team and five later ones.
pub const SLOTS: usize = 6;
/// A row of sRematches (tools/import_core.py): trainer numbers, SKIP, or 0 for an empty slot.
pub type Row = [u16; SLOTS];

/// The battery is usable at exactly 100 steps (CanUseVsSeeker) and an offer ends at 100 (UpdateVsSeekerStepCounter).
pub const FULL: u8 = 100;
/// Where a trainer's own flag begins (TRAINER_FLAGS_START): one per trainer number, set when that team is beaten.
pub const TRAINER_FLAGS_START: u16 = 0x500;
/// FLAG_GOT_VS_SEEKER, FLAG_SYS_VS_SEEKER_CHARGING (an offer is running), and the four flags that open slots 2 to 5.
pub const FLAG_GOT_VS_SEEKER: u16 = 0x292;
pub const FLAG_SYS_VS_SEEKER_CHARGING: u16 = 0x801;
pub const FLAG_SYS_GAME_CLEAR: u16 = 0x82C;
pub const FLAG_SYS_CAN_LINK_WITH_RS: u16 = 0x844;
pub const FLAG_WORLD_MAP_CELADON_CITY: u16 = 0x896;
pub const FLAG_WORLD_MAP_FUCHSIA_CITY: u16 = 0x897;
/// A trainer within 7 tiles left or right and 5 up or down of the player answers (IsTrainerVisibleOnScreen).
pub const RANGE_X: i32 = 7;
pub const RANGE_Y: i32 = 5;
/// A trainer who could rematch says no when the draw (0 to 99) is under 30: 70 in 100 say yes.
pub const NO_BELOW: u16 = 30;
/// TRAINER_TYPE_NORMAL and TRAINER_TYPE_BURIED: the objects the device asks.
pub const TRAINER_NORMAL: u8 = 1;
pub const TRAINER_BURIED: u8 = 3;
/// The frames of the use (item_use / vs_seeker.c Task_VsSeeker_1 and _2, field_effect.c, object_event_anims.h sAnim_VSSeeker): 15 before
/// the effect, its two beeps 16 and 11 frames on, the effect's 2 setup frames and 84 of animation, then the 48-frame wait (Wait48).
pub const START_FRAMES: u32 = 15;
pub const FIRST_BEEP_FRAMES: u32 = 16;
pub const SECOND_BEEP_FRAMES: u32 = 11;
pub const EFFECT_FRAMES: u32 = 2 + 84;
pub const WAIT_FRAMES: u32 = 48;

/// What the save keeps (gSaveBlock1Ptr->trainerRematchStepCounter and trainerRematches): the battery (low byte), the steps since an
/// offer was made (high byte) and who wants a rematch, by the local id of the object on the current map and the slot he is ready for.
/// Absent in an older save: empty, FireRed's new-game state (design section 5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub battery: u8,
    pub wait: u8,
    pub ready: Vec<(u16, u8)>,
}
impl Saved {
    /// IsThisTrainerRematchable: the object has a mark.
    pub fn is_ready(&self, local: u16) -> bool {
        self.ready.iter().any(|(id, _)| *id == local)
    }
    pub fn mark(&mut self, local: u16, slot: u8) {
        self.ready.retain(|(id, _)| *id != local);
        self.ready.push((local, slot));
    }
    pub fn clear(&mut self, local: u16) {
        self.ready.retain(|(id, _)| *id != local);
    }
}

/// UpdateVsSeekerStepCounter: one step on the field. With the VS SEEKER in the Bag the battery gains one (up to 100); while an offer
/// runs its count gains one, and at 100 the offer ends (the flag, the count and every mark cleared). True when it just ended: the
/// caller then runs EventScript_VsSeekerChargingDone and counts no poison for this step. Not for a forced-move tile (the caller's).
pub fn count_step(state: &mut State, has_item: bool) -> bool {
    let saved = &mut state.vs_seeker;
    if has_item && saved.battery < FULL {
        saved.battery += 1;
    }
    if state.events.flag_get(FLAG_SYS_VS_SEEKER_CHARGING) {
        if saved.wait < FULL {
            saved.wait += 1;
        }
        if saved.wait == FULL {
            state.events.flag_clear(FLAG_SYS_VS_SEEKER_CHARGING);
            saved.wait = 0;
            saved.ready.clear();
            return true;
        }
    }
    false
}

/// MapResetTrainerRematches (vs_seeker.c 693-699; overworld.c 765 and 800): any map load ends an offer. The flag, the count and every
/// mark are cleared (the people's waves end with their marks: the field reads them).
pub fn map_loaded(state: &mut State) {
    state.events.flag_clear(FLAG_SYS_VS_SEEKER_CHARGING);
    state.vs_seeker.wait = 0;
    state.vs_seeker.ready.clear();
}

/// LookupVsSeekerOpponentInArray: the row that holds the trainer number in any of its slots (the first team, a later team, a repeat).
pub fn row_of(rows: &[Row], trainer: u16) -> Option<usize> {
    rows.iter().position(|row| {
        row.iter().take_while(|&&t| t != 0).any(|&t| t != SKIP && t == trainer)
    })
}

/// GetRematchIdx: the row whose FIRST team is the trainer.
pub fn first_of(rows: &[Row], trainer: u16) -> Option<usize> {
    rows.iter().position(|row| row[0] == trainer)
}

/// GetNextAvailableRematchTrainer for a trainer's row: the slot to fight next (0: none). Slots 1 to 5 are walked: an empty slot ends
/// the walk at the one before it, SKIP and a team already beaten are passed, any other is taken; if every slot is passed the last
/// one is taken again (a row {A, A} repeats the first team for ever).
pub fn next_slot(rows: &[Row], trainer: u16, fought: &dyn Fn(u16) -> bool) -> (usize, u8) {
    let Some(i) = first_of(rows, trainer) else { return (0, 0) };
    let row = &rows[i];
    for j in 1..SLOTS {
        if row[j] == 0 {
            return (i, j as u8 - 1);
        }
        if row[j] == SKIP || fought(row[j]) {
            continue;
        }
        return (i, j as u8);
    }
    (i, SLOTS as u8 - 1)
}

/// TryGetRematchTrainerIdGivenGameState: the slot taken must be open: 1 needs the VS SEEKER's flag, 2 Celadon visited, 3 Fuchsia
/// visited, 4 the Hall of Fame (FLAG_SYS_GAME_CLEAR), 5 the RUBY and SAPPHIRE delivered. A closed slot falls to the nearest lower one
/// that is not SKIP, else to the first team (0). Only the slot taken has its gate checked.
pub fn gated(row: &Row, slot: u8, flag: &dyn Fn(u16) -> bool) -> u8 {
    let open = match slot {
        1 => flag(FLAG_GOT_VS_SEEKER),
        2 => flag(FLAG_WORLD_MAP_CELADON_CITY),
        3 => flag(FLAG_WORLD_MAP_FUCHSIA_CITY),
        4 => flag(FLAG_SYS_GAME_CLEAR),
        5 => flag(FLAG_SYS_CAN_LINK_WITH_RS),
        _ => true,
    };
    if open {
        return slot;
    }
    // GetRematchTrainerIdGivenGameState: while (--slot != 0) if the slot is not SKIP, it is the one.
    let mut slot = slot;
    loop {
        slot -= 1;
        if slot == 0 {
            return 0;
        }
        if row[usize::from(slot)] != SKIP {
            return slot;
        }
    }
}

/// GetRematchTrainerId (vs_seeker.c 1022-1030): the trainer number of the team `trainer` fights next, 0 when he has none.
pub fn team(rows: &[Row], trainer: u16, fought: &dyn Fn(u16) -> bool, flag: &dyn Fn(u16) -> bool) -> u16 {
    let (i, slot) = next_slot(rows, trainer, fought);
    if slot == 0 {
        return 0;
    }
    rows[i][usize::from(gated(&rows[i], slot, flag))]
}

/// ShouldTryRematchBattle (vs_seeker.c 1013-1045) for the trainer of the command just run: TRUE when he is in the table and the
/// object talked to has a mark, or when his first team has been fought (so a beaten table trainer always takes the rematch script's
/// way; `IsTrainerReadyForRematch` then says whether a battle follows).
pub fn should_try(rows: &[Row], trainer: u16, marked: bool, fought: &dyn Fn(u16) -> bool) -> bool {
    let Some(i) = first_of(rows, trainer) else { return false };
    marked || fought(rows[i][0])
}

/// IsTrainerReadyForRematch (vs_seeker.c 1086-1102), asked with the rematch's trainer number: in the table, and the object talked to
/// has a mark.
pub fn ready_for_rematch(rows: &[Row], trainer: u16, marked: bool) -> bool {
    row_of(rows, trainer).is_some() && marked
}

/// IsTrainerVisibleOnScreen without the object's presence: the cell is within the device's reach of the player's.
pub fn in_range(player: Cell, at: Cell) -> bool {
    (at.0 - player.0).abs() <= RANGE_X && (at.1 - player.1).abs() <= RANGE_Y
}

/// The trainers of `seen` that stand on the player's ground: two grids of one place that stand apart are not one screen.
pub fn on_ground(mut seen: Vec<Seen>, world: &crate::World, map: &str, player: Cell) -> Vec<Seen> {
    if let Some(laid) = world.laid.as_deref() {
        seen.retain(|s| laid.one_ground(map, player, s.at));
    }
    seen
}

/// One trainer object of the current map (GatherNearbyTrainerInfo): its local id, its trainer number (its script's first command), where
/// it stands, and whether it is on the map now (its hide flag clear).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub local_id: u16,
    pub trainer: u16,
    pub at: Cell,
    pub active: bool,
    /// The kind of wave it makes when it wants a rematch (GetRunningBehaviorFromGraphicsId).
    pub wave: Wave,
}

/// How a person who wants a rematch waves (vs_seeker.c 1132-1166): raise a hand and hop, raise a hand and sway (in water), or raise a
/// hand only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Hop,
    Sway,
    Hand,
}
/// GetRunningBehaviorFromGraphicsId, by the picture's name.
pub fn wave_of(graphics: &str) -> Wave {
    match graphics.strip_prefix("OBJ_EVENT_GFX_").unwrap_or(graphics) {
        "LITTLE_GIRL" | "YOUNGSTER" | "BOY" | "BUG_CATCHER" | "LASS" | "WOMAN_1" | "CRUSH_GIRL" | "MAN" | "ROCKER" | "WOMAN_2" | "BEAUTY"
        | "BALDING_MAN" | "TUBER_F" | "CAMPER" | "PICNICKER" | "COOLTRAINER_M" | "COOLTRAINER_F" | "SWIMMER_M_LAND" | "SWIMMER_F_LAND"
        | "BLACK_BELT" | "HIKER" | "SAILOR" => Wave::Hop,
        "TUBER_M_WATER" | "SWIMMER_M_WATER" | "SWIMMER_F_WATER" => Wave::Sway,
        _ => Wave::Hand,
    }
}

/// How a person who waves is posed (the game has no raise-hand clip, so the wave is the lift and the lean of the whole person): how far
/// he is lifted and how far he leans to the side, in metres and radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub lift: f32,
    pub roll: f32,
}
/// The pose of a wave `seconds` into its loop: a hop (a person who hops while his hand is up), a sway (a swimmer in the water bobs and
/// leans), or a lean alone (a hand raised and nothing else, vs_seeker.c 1132-1166).
pub fn pose(wave: Wave, seconds: f32) -> Pose {
    use std::f32::consts::TAU;
    match wave {
        Wave::Hop => Pose { lift: (seconds * TAU / 1.2).sin().max(0.) * 0.2, roll: (seconds * TAU / 2.4).sin() * 0.06 },
        Wave::Sway => Pose { lift: (seconds * TAU / 1.6).sin() * 0.04, roll: (seconds * TAU / 1.6).sin() * 0.14 },
        Wave::Hand => Pose { lift: 0., roll: (seconds * TAU / 1.4).sin() * 0.07 },
    }
}

/// Every trainer object of the map the actors hold (GatherNearbyTrainerInfo: objects of trainer type NORMAL or BURIED), in the map's
/// order, with the trainer number read from the first command of its script. An object whose script does not start with a trainer's
/// battle is left out.
pub fn gather(actors: &Actors, scripts: &Scripts) -> Vec<Seen> {
    actors
        .actors
        .iter()
        .filter(|a| matches!(a.object.trainer_type, TRAINER_NORMAL | TRAINER_BURIED))
        .filter_map(|a| {
            let trainer = Vm::start(scripts, &a.object.script).ok()?.peek_trainer(scripts)?;
            Some(Seen { local_id: a.object.local_id, trainer, at: a.at, active: a.present, wave: wave_of(&a.object.graphics) })
        })
        .collect()
}

/// What the player has to be told or shown before the use begins (Task_VsSeeker_0 / CanUseVsSeeker).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// "The battery isn't charged enough" with the steps still needed (100 minus the battery).
    NotCharged { steps: u8 },
    /// "There are no TRAINERS within range who can battle": nobody in reach is unfought or in the table. The battery stays full.
    NoOneInRange,
    Go,
}
/// Task_VsSeeker_0 up to the decision.
pub fn begin(rows: &[Row], saved: &Saved, seen: &[Seen], player: Cell, fought: &dyn Fn(u16) -> bool) -> Start {
    if saved.battery != FULL {
        return Start::NotCharged { steps: FULL.saturating_sub(saved.battery) };
    }
    let someone = seen.iter().any(|s| s.active && in_range(player, s.at) && (!fought(s.trainer) || next_slot(rows, s.trainer, fought).1 != 0));
    if someone { Start::Go } else { Start::NoOneInRange }
}

/// A trainer's answer: "!" (not fought yet), "X" (no rematch now) or "!!" (wants one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Unfought,
    No,
    Rematch,
}
/// What the device found overall (VsSeekerResponseCode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Nobody answered with anything but "X": "The other TRAINERS don't appear to be ready for battle."
    Nothing,
    /// Somebody is unfought, nobody wants a rematch: no line, control comes back.
    Unfought,
    /// Somebody wants a rematch: SE_PIN, an offer begins.
    Rematches,
}
/// The answers, in the order the objects were asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub marks: Vec<(u16, Mark)>,
    pub found: Found,
}

/// GetVsSeekerResponseInArea and the end of Task_VsSeeker_2, with `rand` as Random(): the battery goes to 0; each visible trainer is
/// asked in order (not fought: "!"; fought and no team left: "X"; otherwise one draw 0 to 99, under 30 "X", else "!!", a second object
/// of a trainer already asked copying his answer and still using up its draw); when somebody wants a rematch the offer begins (the
/// flag, the wait at 0) and every object of those trainers, in range or not, gets a mark for the slot he fights next
/// (StartAllRespondantIdleMovements).
pub fn answer(
    rows: &[Row],
    state: &mut State,
    seen: &[Seen],
    player: Cell,
    fought: &dyn Fn(u16) -> bool,
    rand: &mut dyn FnMut() -> u16,
) -> Reply {
    state.vs_seeker.battery = 0;
    let mut marks = Vec::new();
    let (mut unfought, mut wants) = (false, false);
    // trainerIdxArray: one entry per object that said yes.
    let mut yes: Vec<u16> = Vec::new();
    for (index, s) in seen.iter().enumerate() {
        if !(s.active && in_range(player, s.at)) {
            continue;
        }
        if !fought(s.trainer) {
            marks.push((s.local_id, Mark::Unfought));
            unfought = true;
            continue;
        }
        if next_slot(rows, s.trainer, fought).1 == 0 {
            marks.push((s.local_id, Mark::No));
            continue;
        }
        let mut draw = rand() % 100;
        // GetCurVsSeekerResponse: an earlier visible object of the same trainer decides (yes if he is on the list, else no).
        if let Some(earlier) = seen[..index].iter().find(|e| e.active && in_range(player, e.at) && e.trainer == s.trainer) {
            let _ = earlier;
            draw = if yes.contains(&s.trainer) { 100 } else { 0 };
        }
        if draw < NO_BELOW {
            marks.push((s.local_id, Mark::No));
        } else {
            marks.push((s.local_id, Mark::Rematch));
            yes.push(s.trainer);
            wants = true;
        }
    }
    let found = if wants {
        state.events.flag_set(FLAG_SYS_VS_SEEKER_CHARGING);
        state.vs_seeker.wait = 0;
        // StartAllRespondantIdleMovements.
        for s in seen.iter().filter(|s| yes.contains(&s.trainer)) {
            let slot = next_slot(rows, s.trainer, fought).1;
            state.vs_seeker.mark(s.local_id, slot);
        }
        Found::Rematches
    } else if unfought {
        Found::Unfought
    } else {
        Found::Nothing
    };
    Reply { marks, found }
}

/// ClearRematchStateByTrainerId (vs_seeker.c 937-971): the end of any trainer battle clears the mark of every object of the row the
/// opponent belongs to, the trainer's pair too. `local_trainers` is each object's (local id, trainer number).
pub fn clear_after_battle(rows: &[Row], state: &mut State, opponent: u16, local_trainers: &[(u16, u16)]) {
    let Some(row) = row_of(rows, opponent) else { return };
    for (local, trainer) in local_trainers {
        if row_of(rows, *trainer) == Some(row) {
            state.vs_seeker.clear(*local);
        }
    }
}

/// The map's trainers, as the scripts and the field would read them without the actors (the tests'): each trainer object of the data's
/// map in its order.
pub fn seen_in_data(data: &ActorData, scripts: &Scripts, map: &str, flag: &dyn Fn(u16) -> bool) -> Vec<Seen> {
    let Some(m) = data.maps.get(map) else { return Vec::new() };
    m.objects
        .iter()
        .filter(|o| matches!(o.trainer_type, TRAINER_NORMAL | TRAINER_BURIED))
        .filter_map(|o| {
            let trainer = Vm::start(scripts, &o.script).ok()?.peek_trainer(scripts)?;
            Some(Seen { local_id: o.local_id, trainer, at: o.at, active: o.flag == 0 || !flag(o.flag), wave: wave_of(&o.graphics) })
        })
        .collect()
}

/// The three lines of the device by FireRed's labels (data/text/trainers.inc).
pub const TEXT_NOT_CHARGED: &str = "VSSeeker_Text_BatteryNotChargedNeedXSteps";
pub const TEXT_NO_ONE: &str = "VSSeeker_Text_NoTrainersWithinRange";
pub const TEXT_NOT_READY: &str = "VSSeeker_Text_TrainersNotReady";

/// FieldUseFunc_VsSeeker (item_use.c 712-730): the device works on a route, in a town or a city, and not in Viridian Forest, Mt. Ember's
/// outside, the Berry Forest or the Pattern Bush. `map_type` and `source` are the map's own (its FireRed name).
pub fn works_here(map_type: &str, source: &str) -> bool {
    matches!(map_type, "MAP_TYPE_ROUTE" | "MAP_TYPE_TOWN" | "MAP_TYPE_CITY")
        && !matches!(source, "ViridianForest" | "MtEmber_Exterior" | "ThreeIsland_BerryForest" | "SixIsland_PatternBush")
}

/// The rows of the game's core data: a convenience for the callers.
pub fn rows(core: &CoreData) -> &[Row] {
    &core.rematches
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Data as Core;
    use std::collections::HashSet;

    fn core() -> Core {
        Core::source()
    }
    /// A trainer's number by FireRed's name (TRAINER_YOUNGSTER_BEN).
    fn trainer(core: &Core, key: &str) -> u16 {
        core.trainers.iter().find(|(_, t)| t.key == key).map(|(n, _)| n.parse().unwrap()).unwrap_or_else(|| panic!("{key} is not a trainer"))
    }

    /// T-1: the table is FireRed's: 221 rows, 130 stronger teams in 85 rows, BEN's row as vs_seeker.c 123 has it.
    #[test]
    fn the_table_is_firereds() {
        let core = core();
        let rows = rows(&core);
        assert_eq!(rows.len(), 221);
        let stronger: Vec<usize> = rows.iter().map(|r| r[1..].iter().filter(|&&t| t != 0 && t != SKIP && t != r[0]).count()).collect();
        assert_eq!(stronger.iter().sum::<usize>(), 130);
        assert_eq!(stronger.iter().filter(|&&n| n > 0).count(), 85);
        let ben = |suffix: &str| trainer(&core, &format!("TRAINER_YOUNGSTER_BEN{suffix}"));
        assert_eq!(rows[0], [ben(""), ben("_2"), SKIP, ben("_3"), ben("_4"), 0]);
        // Every trainer the table names is a trainer of the game.
        let named: HashSet<u16> = rows.iter().flatten().copied().filter(|&t| t != 0 && t != SKIP).collect();
        assert!(named.iter().all(|t| core.trainer(*t).is_some()));
    }

    /// T-2: the team choice and its gates, on the real table.
    #[test]
    fn the_team_choice_and_its_gates() {
        let core = core();
        let rows = rows(&core);
        let t = |k: &str| trainer(&core, k);
        let ben = [t("TRAINER_YOUNGSTER_BEN"), t("TRAINER_YOUNGSTER_BEN_2"), t("TRAINER_YOUNGSTER_BEN_3"), t("TRAINER_YOUNGSTER_BEN_4")];
        let mut beaten: HashSet<u16> = HashSet::from([ben[0]]);
        let mut flags: HashSet<u16> = HashSet::from([FLAG_GOT_VS_SEEKER]);
        // BEN before Fuchsia: BEN_2.
        let pick = |beaten: &HashSet<u16>, flags: &HashSet<u16>, who: u16| team(rows, who, &|x| beaten.contains(&x), &|f| flags.contains(&f));
        assert_eq!(pick(&beaten, &flags, ben[0]), ben[1]);
        // BEN_2 beaten, Fuchsia not visited: BEN_3 is next but its gate is shut, so the nearest lower slot (2 is SKIP, so 1): BEN_2 again.
        beaten.insert(ben[1]);
        assert_eq!(pick(&beaten, &flags, ben[0]), ben[1]);
        // Fuchsia visited: BEN_3.
        flags.insert(FLAG_WORLD_MAP_FUCHSIA_CITY);
        assert_eq!(pick(&beaten, &flags, ben[0]), ben[2]);
        // Without the VS SEEKER's flag the first slot's gate is shut: the nearest lower slot, the first team (only the taken slot's gate counts).
        assert_eq!(pick(&HashSet::from([ben[0]]), &HashSet::from([FLAG_WORLD_MAP_FUCHSIA_CITY]), ben[0]), ben[0]);
        // FRANKLIN (first slot SKIP, then FRANKLIN_2): before Celadon the first team.
        let (franklin, franklin2) = (t("TRAINER_HIKER_FRANKLIN"), t("TRAINER_HIKER_FRANKLIN_2"));
        let beaten = HashSet::from([franklin]);
        assert_eq!(pick(&beaten, &HashSet::from([FLAG_GOT_VS_SEEKER]), franklin), franklin);
        assert_eq!(pick(&beaten, &HashSet::from([FLAG_GOT_VS_SEEKER, FLAG_WORLD_MAP_CELADON_CITY]), franklin), franklin2);
        // CALVIN's row repeats his first team: always CALVIN.
        let calvin = t("TRAINER_YOUNGSTER_CALVIN");
        assert_eq!(pick(&HashSet::from([calvin]), &flags, calvin), calvin);
        assert_eq!(pick(&HashSet::from([calvin]), &HashSet::new(), calvin), calvin);
        // A trainer with no row has no team; the last team is fought again once all are beaten.
        assert_eq!(pick(&beaten, &flags, 1), 0);
        let all: HashSet<u16> = ben.iter().copied().collect();
        let open: HashSet<u16> = [FLAG_GOT_VS_SEEKER, FLAG_WORLD_MAP_CELADON_CITY, FLAG_WORLD_MAP_FUCHSIA_CITY, FLAG_SYS_GAME_CLEAR].into();
        assert_eq!(pick(&all, &open, ben[0]), ben[3]);
    }

    /// The counters (T-7's rule part): 100 steps with the item fill the battery; an offer ends at its 100th step; a map load ends it.
    #[test]
    fn the_counters_fill_and_end() {
        let core = core();
        let mut state = State::new(&core, 7, 7);
        for _ in 0..99 {
            assert!(!count_step(&mut state, true));
        }
        assert_eq!(state.vs_seeker.battery, 99);
        count_step(&mut state, true);
        assert_eq!(state.vs_seeker.battery, 100);
        count_step(&mut state, true);
        assert_eq!(state.vs_seeker.battery, 100, "the battery stops at 100");
        // Without the item nothing is counted; an offer counts either way.
        state.vs_seeker.battery = 0;
        state.events.flag_set(FLAG_SYS_VS_SEEKER_CHARGING);
        state.vs_seeker.mark(4, 1);
        for step in 1..=100 {
            let over = count_step(&mut state, false);
            assert_eq!(over, step == 100, "step {step}");
        }
        assert!(!state.events.flag_get(FLAG_SYS_VS_SEEKER_CHARGING) && state.vs_seeker.wait == 0 && state.vs_seeker.ready.is_empty());
        assert_eq!(state.vs_seeker.battery, 0);
        // A map change.
        state.events.flag_set(FLAG_SYS_VS_SEEKER_CHARGING);
        state.vs_seeker.wait = 40;
        state.vs_seeker.mark(2, 3);
        map_loaded(&mut state);
        assert!(!state.events.flag_get(FLAG_SYS_VS_SEEKER_CHARGING) && state.vs_seeker.wait == 0 && state.vs_seeker.ready.is_empty());
    }

    /// The pictures of the people: FireRed's list by graphics.
    #[test]
    fn the_wave_follows_the_picture() {
        assert_eq!(wave_of("OBJ_EVENT_GFX_YOUNGSTER"), Wave::Hop);
        assert_eq!(wave_of("OBJ_EVENT_GFX_SWIMMER_M_WATER"), Wave::Sway);
        assert_eq!(wave_of("OBJ_EVENT_GFX_BIKER"), Wave::Hand);
    }

    #[test]
    fn it_works_on_routes_towns_and_cities_but_not_in_the_four_places() {
        assert!(works_here("MAP_TYPE_ROUTE", "Route3") && works_here("MAP_TYPE_TOWN", "PalletTown") && works_here("MAP_TYPE_CITY", "PewterCity"));
        assert!(!works_here("MAP_TYPE_INDOOR", "PewterCity_Museum_1F") && !works_here("MAP_TYPE_ROUTE", "ViridianForest"));
        assert!(!works_here("MAP_TYPE_ROUTE", "MtEmber_Exterior") && !works_here("MAP_TYPE_UNDERGROUND", "MtMoon_1F"));
    }

    /// T-8: the battery, the wait and the marks are saved with the game; a save from before the device has none of them and loads empty.
    #[test]
    fn the_saved_state_round_trips_and_an_old_save_loads_empty() {
        let saved = Saved { battery: 42, wait: 7, ready: vec![(9, 1)] };
        let back: Saved = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(back, saved);
        let old: Saved = serde_json::from_str("{}").unwrap();
        assert_eq!(old, Saved::default());
    }
}
