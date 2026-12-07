//! The Trainer Tower's four shipped sets (0.22.0 TT-2): FireRed's floors, trainers and Pokemon from `src/trainer_tower_sets.c`,
//! read by `tools/import_trainer_tower.py` into data/trainer_tower.json. Nothing here is typed in by hand. FireRed ships all the
//! data; its e-Reader path (a second source it tries first) is not part of the game (F-64), so only these four sets apply.
//!
//! A set is the eight floors of one mode, floor 1 first (`gTrainerTowerFloors`). MIXED reuses four floors of the DOUBLE and KNOCKOUT
//! sets, so a floor's own `challenge_type` says how it is fought, not the mode it is reached in (F-55, Q-11). A floor holds three
//! trainer slots; a slot FireRed fills with `DUMMY_TOWER_TEAM` is `None`. Names stay names (SPECIES_, ITEM_, MOVE_, EC_WORD_,
//! FACILITY_CLASS_): the rules read each id from core.json, easy_chat.rs turns the speeches into text.
//!
//! HOOK (TT-1, 0.24.0 Seven Island): the Tower's maps pick their floor from `Sets::floor` by their layout; trainer_tower.rs does it.
use serde::Deserialize;
use std::collections::BTreeMap;

/// A word of a speech: an Easy Chat word's name (`EC_WORD_YOU_RE`, or a macro as written: `EC_MOVE2(THIEF)`), or the number
/// FireRed writes for none (0xFFFF).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Word {
    Number(u32),
    Name(String),
}
impl Word {
    /// EC_EMPTY_WORD (0xFFFF): no word here.
    pub fn is_empty(&self) -> bool {
        matches!(self, Word::Number(0xFFFF))
    }
}

/// One of a trainer's six Pokemon (struct BattleTowerPokemon, without its level: the Tower sets the level at the battle, F-57).
/// EVs and IVs are in FireRed's order: HP, ATTACK, DEFENSE, SPEED, SP. ATK, SP. DEF.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TowerMon {
    pub species: String,
    pub held_item: String,
    pub moves: [String; 4],
    pub evs: [u8; 6],
    pub ivs: [u8; 6],
    pub ability_num: u8,
    pub personality: u32,
    pub ot_id: u32,
    pub nickname: String,
    pub friendship: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TowerTrainer {
    pub name: String,
    pub facility_class: String,
    pub text_color: u8,
    pub speech_before: Vec<Word>,
    pub speech_win: Vec<Word>,
    pub speech_lose: Vec<Word>,
    pub speech_after: Vec<Word>,
    /// The six Pokemon of the trainer's pool; which fight is decided by the floor (Picks).
    pub mons: Vec<TowerMon>,
}

/// struct TrainerTowerFloor: how it is fought (`challenge_type`: 0 single, 1 double, 2 knockout), the prize (the mode's first floor
/// decides it: index into `Prizes::items`) and three trainer slots.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Floor {
    pub id: u8,
    pub floor_idx: u8,
    pub challenge_type: u8,
    pub prize: u8,
    pub trainers: Vec<Option<TowerTrainer>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Prizes {
    pub names: Vec<String>,
    pub items: Vec<String>,
}

/// Which of a trainer's six Pokemon fight, by floor 0 to 7 (sSingleBattleChallengeMonIdxs, sDoubleBattleChallengeMonIdxs,
/// sKnockoutChallengeMonIdxs): two of one trainer's, one of each of two trainers', one of each of three trainers'.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Picks {
    pub single: Vec<Vec<u8>>,
    pub double: Vec<Vec<u8>>,
    pub knockout: Vec<Vec<u8>>,
}

/// A single-trainer map sprite: its picture name (`OBJ_EVENT_GFX_...`) and gender (0 male, 1 female: the speech's text colour).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SingleLook {
    pub obj_gfx: String,
    pub gender: u8,
}

/// A pair of trainers' map sprites (doubles floors: one facility class draws both).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DoubleLook {
    pub obj_gfx: [String; 2],
    pub gender: [u8; 2],
}

/// How a facility class looks (TT-4): `gFacilityClassToTrainerClass`, `gFacilityClassToPicIndex`, the map sprites and genders of
/// `sSingleBattleTrainerInfo` / `sDoubleBattleTrainerInfo`, and the encounter music FireRed picks for it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Look {
    pub trainer_class: String,
    /// The class as a battle says it (`gTrainerClassNames`: "HIKER"; "{PKMN} TRAINER" is written with its placeholder).
    pub class_name: String,
    /// FireRed's picture for the class (`TRAINER_PIC_...`), which a Ruby/Sapphire-only class has no model for.
    pub pic: String,
    /// The picture whose model draws the class: `pic`, or for an `RS_*` class the FireRed class's own (Q-10); None when it has none.
    pub model_pic: Option<String>,
    pub single: Option<SingleLook>,
    pub double: Option<DoubleLook>,
    /// The encounter song (`MUS_ENCOUNTER_BOY`, `_GIRL`, `_ROCKET`).
    pub music: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sets {
    pub num_floors: u8,
    pub set_id: u8,
    pub trainers_per_floor: u8,
    /// TRAINER_TOWER_MAX_TIME: 215999 frames (59 minutes 59.98 seconds).
    pub max_time: u32,
    pub modes: Vec<String>,
    pub prizes: Prizes,
    pub picks: Picks,
    /// The floors of each mode (0 SINGLE, 1 DOUBLE, 2 KNOCKOUT, 3 MIXED), floor 1 first, by name.
    pub sets: Vec<Vec<String>>,
    pub floors: BTreeMap<String, Floor>,
    /// Every facility class's looks, by `FACILITY_CLASS_...` name.
    pub looks: BTreeMap<String, Look>,
    /// The layout floor 0 to 7 swaps to by how it is fought (single, double, knockout): `sFloorLayouts`.
    pub floor_layouts: Vec<[String; 3]>,
    /// The Tower's other layouts by name: lobby, roof, elevator.
    pub layouts: BTreeMap<String, String>,
}

/// The map sprite FireRed gives a floor's trainer when its class has none in the table (`SetTrainerTowerNPCGraphics`).
pub const FALLBACK_OBJ_GFX: &str = "OBJ_EVENT_GFX_YOUNGSTER";

impl Sets {
    /// The map sprite of trainer slot `slot` (0 to 2) of a floor (SetTrainerTowerNPCGraphics): a double floor draws trainer 0's class as
    /// a pair (slot 0 and 1 are its two people), any other floor draws each slot's own class as a single trainer; a class FireRed has
    /// no sprite for gets the youngster's.
    pub fn sprite(&self, floor: &Floor, slot: usize) -> &str {
        let class = |i: usize| floor.trainers.get(i).and_then(Option::as_ref).and_then(|t| self.looks.get(&t.facility_class));
        if floor.challenge_type == 1 {
            class(0).and_then(|l| l.double.as_ref()).and_then(|d| d.obj_gfx.get(slot)).map_or(FALLBACK_OBJ_GFX, String::as_str)
        } else {
            class(slot).and_then(|l| l.single.as_ref()).map_or(FALLBACK_OBJ_GFX, |l| l.obj_gfx.as_str())
        }
    }

    /// The sets as the importer made them (data/trainer_tower.json).
    pub fn source() -> Self {
        serde_json::from_str(&crate::made(include_str!(concat!(env!("FR3D_DATA_DIR"), "/trainer_tower.json")))).expect("Original Trainer Tower sets")
    }
    /// Floor `floor` (0 for the first floor, 0 to 7) of mode `mode` (0 to 3).
    pub fn floor(&self, mode: u8, floor: u8) -> Option<&Floor> {
        self.floors.get(self.sets.get(usize::from(mode))?.get(usize::from(floor))?)
    }
    /// The text colour of a trainer's speech, which is its gender (0 male, 1 female; `TrainerTowerGetOpponentTextColor`): a double floor
    /// asks trainer 0's class for the person at `slot`, any other floor each slot's own class; a class with no entry is male.
    pub fn gender(&self, floor: &Floor, slot: usize) -> u8 {
        let class = |i: usize| floor.trainers.get(i).and_then(Option::as_ref).and_then(|t| self.looks.get(&t.facility_class));
        if floor.challenge_type == 1 {
            class(0).and_then(|l| l.double.as_ref()).and_then(|d| d.gender.get(slot).copied()).unwrap_or(0)
        } else {
            class(slot).and_then(|l| l.single.as_ref()).map_or(0, |l| l.gender)
        }
    }
    /// The item the mode's prize is (the first floor decides it, GiveChallengePrize: sPrizeList[floors->prize]).
    pub fn prize_item(&self, mode: u8) -> Option<&str> {
        let first = self.floor(mode, 0)?;
        self.prizes.items.get(usize::from(first.prize)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped data is FireRed's: 32 floors of which 28 are in the four sets, 60 named trainers of six Pokemon (F-63).
    #[test]
    fn the_four_sets_are_firered_s() {
        let sets = Sets::source();
        assert_eq!((sets.num_floors, sets.set_id, sets.trainers_per_floor, sets.max_time), (8, 1, 3, 215_999));
        assert_eq!(sets.floors.len(), 32);
        let named: Vec<&TowerTrainer> = sets.floors.values().flat_map(|f| f.trainers.iter().flatten()).collect();
        assert_eq!((named.len(), named.iter().map(|t| t.mons.len()).sum::<usize>()), (60, 360));
        assert_eq!(sets.sets.iter().map(Vec::len).collect::<Vec<_>>(), [8, 8, 8, 8]);
        for set in &sets.sets {
            for name in set {
                assert!(sets.floors.contains_key(name), "{name}");
            }
        }
        assert_eq!(sets.floor(0, 0).map(|f| f.trainers.iter().flatten().count()), Some(1));
        assert_eq!(sets.floor(1, 0).map(|f| f.trainers.iter().flatten().count()), Some(2));
        assert_eq!(sets.floor(2, 0).map(|f| f.trainers.iter().flatten().count()), Some(3));
        assert!(sets.floor(4, 0).is_none() && sets.floor(0, 8).is_none());
    }

    /// MIXED's floors are read for how they are fought: its 4th is a DOUBLE floor, its 6th a KNOCKOUT one (Q-11).
    #[test]
    fn a_mixed_floor_says_how_it_is_fought() {
        let sets = Sets::source();
        let types: Vec<u8> = (0..8).map(|f| sets.floor(3, f).unwrap().challenge_type).collect();
        assert_eq!((types[3], types[5]), (1, 2));
        assert!(types.contains(&0) && types.iter().all(|t| *t <= 2), "{types:?}");
        for mode in 0..3u8 {
            assert!((0..8).all(|f| sets.floor(mode, f).unwrap().challenge_type == mode), "mode {mode} is fought as it is named");
        }
    }

    /// The prize of each mode (F-58): UP-GRADE, DRAGON SCALE, METAL COAT, KING'S ROCK.
    #[test]
    fn each_mode_has_its_own_prize() {
        let sets = Sets::source();
        let prizes: Vec<_> = (0..4).map(|m| sets.prize_item(m).unwrap()).collect();
        assert_eq!(prizes, ["ITEM_UP_GRADE", "ITEM_DRAGON_SCALE", "ITEM_METAL_COAT", "ITEM_KINGS_ROCK"]);
        assert_eq!(sets.prizes.items.len(), 15);
    }

    /// A speech is six words, the empty ones written 0xFFFF; a Pokemon's pool picks index into six.
    #[test]
    fn the_speeches_and_the_picks_are_whole() {
        let sets = Sets::source();
        for t in sets.floors.values().flat_map(|f| f.trainers.iter().flatten()) {
            for speech in [&t.speech_before, &t.speech_win, &t.speech_lose, &t.speech_after] {
                assert_eq!(speech.len(), 6, "{}", t.name);
                assert!(speech[0] != Word::Number(0xFFFF), "{}: a speech starts with a word", t.name);
            }
        }
        for (rows, width) in [(&sets.picks.single, 2), (&sets.picks.double, 2), (&sets.picks.knockout, 3)] {
            assert_eq!(rows.len(), 8);
            assert!(rows.iter().all(|r| r.len() == width && r.iter().all(|i| *i < 6)));
        }
    }

    /// Every floor of the four sets draws a sprite its class has (not the youngster's fallback), a gender, and a class with a model;
    /// a double floor draws one class as two people (TT-4).
    #[test]
    fn every_floor_draws_its_trainers() {
        let sets = Sets::source();
        for (name, floor) in sets.floors.iter().filter(|(n, _)| !n.contains("_Unused")) {
            let named = floor.trainers.iter().flatten().count();
            let slots = if floor.challenge_type == 1 { 2 } else { named };
            for slot in 0..slots {
                // The fallback picture is also a real class's own (the YOUNGSTER's), so the check is that the slot's class has the entry its floor
                // draws from, not that the picture differs from the fallback.
                let class = floor.trainers.get(if floor.challenge_type == 1 { 0 } else { slot }).and_then(Option::as_ref).map(|t| &sets.looks[&t.facility_class]);
                let drawn = class.is_some_and(|l| if floor.challenge_type == 1 { l.double.as_ref().is_some_and(|d| d.obj_gfx.len() > slot) } else { l.single.is_some() });
                assert!(drawn, "{name} slot {slot} has no picture of its own");
                assert!(!sets.sprite(floor, slot).is_empty(), "{name} slot {slot}");
                assert!(sets.gender(floor, slot) <= 1);
            }
            for t in floor.trainers.iter().flatten() {
                let look = &sets.looks[&t.facility_class];
                assert_eq!(look.model_pic.as_deref(), Some(look.pic.as_str()), "{}", t.facility_class);
            }
        }
        let aroma = &sets.looks["FACILITY_CLASS_RS_AROMA_LADY"];
        assert_eq!(aroma.model_pic.as_deref(), Some("TRAINER_PIC_AROMA_LADY"));
    }
}
