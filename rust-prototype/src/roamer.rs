//! FireRed's legendary roamers (0.22.0 part C, rules RM-1 to RM-8; facts F-68 to F-82 of FACTS-0.22.0-breeding-tower-roamers.md).
//! Rules only, no Bevy: which kind roams, where it is, how it moves when the player changes maps, what a battle leaves of it.
//! The field (field_screen.rs, roaming.rs) meets it; the POKeDEX shows its area (pokedex_screen.rs).
//!
//! - RM-1 `init` (the special `InitRoamer`, src/roamer.c InitRoamer): BULBASAUR's player gets ENTEI, CHARMANDER's SUICUNE, any other
//!   RAIKOU; level 50, full HP, random IVs and personality, on the first map of a random location set.
//! - RM-2: one after the other. When the roamer is beaten or caught the next of FireRed's pair order (ENTEI, SUICUNE, RAIKOU, wrapping)
//!   starts on the next map change, until all three are done.
//! - RM-3 `Roamers::step`: on every map change (UpdateLocationHistoryForRoamer, then RoamerMove) 1 in 16 a jump to the first map of
//!   another set, else a neighbour from the set that starts with its map, never the map the player was in two moves ago.
//! - RM-4: the record and its place are saved (`State::roamers`, serde defaults), so a loaded game does not reshuffle it.
//! - RM-7: all six IVs are kept, and only a win or a catch retires it (a Roar, a run, a white-out or its own flight do not).
//!
//! The roamer's own rolls use the game's saved RNG (FireRed's Random()), never the private one of roam.rs.
//!
//! 0.24.0 (POKEDEX-every-kind-in-one-game.md section 5, all Modern): LATIAS and LATIOS roam the Sevii Islands the way the three do Kanto, by
//! the same record and the same rules on a table of their own (`SEVII_SETS`), once Hoenn is linked (FLAG_SYS_CAN_LINK_WITH_RS), LATIAS
//! first and LATIOS after her (`lati_map_changed`, `State::lati`), at level 40 as the later games roam them, not FireRed's 50.
use crate::core::{Data, OtId, Pokemon, Rng, State};
use serde::{Deserialize, Serialize};

/// CreateInitialRoamerMon: the level, fixed at creation.
pub const LEVEL: u8 = 50;
/// The three in FireRed's pair order (wild_pokemon_area.c sRoamerPairs: ENTEI/BULBASAUR, SUICUNE/CHARMANDER, RAIKOU/SQUIRTLE):
/// the first is the player's own, the next two follow in this order, wrapping.
pub const ORDER: [&str; 3] = ["ENTEI", "SUICUNE", "RAIKOU"];

/// sRoamerLocations (src/roamer.c 36-63): each set starts with its own route, then the neighbours it can move to. The maps are the
/// game's ids (Q-15: FireRed's ROUTE21_NORTH is `route21_north`). Only outdoor routes: no towns, no caves, no Sevii.
pub const SETS: [&[&str]; 25] = [
    &["route1", "route2", "route21_north", "route22"],
    &["route2", "route1", "route3", "route22"],
    &["route3", "route2", "route4"],
    &["route4", "route3", "route5", "route9", "route24"],
    &["route5", "route4", "route6", "route7", "route8", "route9", "route24"],
    &["route6", "route5", "route7", "route8", "route11"],
    &["route7", "route5", "route6", "route8", "route16"],
    &["route8", "route5", "route6", "route7", "route10", "route12"],
    &["route9", "route4", "route5", "route10", "route24"],
    &["route10", "route8", "route9", "route12"],
    &["route11", "route6", "route12"],
    &["route12", "route10", "route11", "route13"],
    &["route13", "route12", "route14"],
    &["route14", "route13", "route15"],
    &["route15", "route14", "route18", "route19"],
    &["route16", "route7", "route17"],
    &["route17", "route16", "route18"],
    &["route18", "route15", "route17", "route19"],
    &["route19", "route15", "route18", "route20"],
    &["route20", "route19", "route21_north"],
    &["route21_north", "route1", "route20"],
    &["route22", "route1", "route2", "route23"],
    &["route23", "route22", "route2"],
    &["route24", "route4", "route5", "route9"],
    &["route25", "route24", "route9"],
];

/// `struct Roamer` (global.h 417-432) as the save keeps it: the kind, level, HP, status, the six IVs, the personality and whether it
/// roams, plus (RM-4) where it is. The contest stats are not kept (the game has no contests).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roamer {
    /// The kind's name without the prefix ("RAIKOU").
    pub species: String,
    pub level: u8,
    pub hp: u16,
    pub status: u32,
    pub ivs: [u8; 6],
    pub personality: u32,
    pub active: bool,
    /// The map it is on, by the game's id (a set's first map).
    pub location: String,
}

/// What a roamer battle came to (gBattleOutcome as the roamer reads it, battle_main.c ReturnFromBattleToOverworld).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The player beat it: gone for good.
    Won,
    /// The player caught it: gone for good.
    Caught,
    /// Anything else (the player ran or was beaten, a ROAR or WHIRLWIND ended it, it fled): RM-7, it stays and keeps HP and status.
    Left,
}

impl Outcome {
    /// RM-7: the end of a battle by its `winner` (0 the player's, 1 the foe's, 2 the player ran, a ROAR or its own flight ended it) and
    /// whether the player caught it. The decomp's own test (`gBattleOutcome & B_OUTCOME_WON`) also retired it on a ROAR (outcome 5): the
    /// Switch release's fix, kept under both presets, is that only a win or a catch does.
    pub fn of(winner: usize, caught: bool) -> Self {
        match winner {
            0 if caught => Self::Caught,
            0 => Self::Won,
            _ => Self::Left,
        }
    }
}

/// How a step of `Roamers::step` went, for the tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// Nothing moved (inactive, or the table has no way on).
    Stayed,
    /// 1 in 16: to the first map of another set.
    Jumped,
    /// To a neighbour of its set.
    Walked,
}

/// Everything the save holds of the roamers (gSaveBlock1.roamer, and the RAM variables FireRed loses: RM-4 keeps the place, and the
/// player's last three maps the move reads).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roamers {
    /// The one roaming now, or the one just beaten or caught (inactive) until the next starts. None before InitRoamer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<Roamer>,
    /// How many of the three have started (0 to 3); with `first` it says which comes next (RM-2).
    #[serde(default)]
    pub started: u8,
    /// The kind the first one was (the player's own, RM-1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
    /// sLocationHistory: the maps the player was in, the latest first.
    #[serde(default)]
    pub history: [String; 3],
}

/// RM-1: the kind by the player's starter (VAR_STARTER_MON: 0 BULBASAUR, 1 SQUIRTLE, 2 CHARMANDER; field_specials.c 1519-1535: a value
/// past the table is taken as 0, so BULBASAUR), then roamer.c GetRoamerSpecies: BULBASAUR ENTEI, CHARMANDER SUICUNE, any other RAIKOU.
pub fn species_for_starter(var: u16) -> &'static str {
    match if var > 2 { 0 } else { var } {
        0 => ORDER[0],
        2 => ORDER[1],
        _ => ORDER[2],
    }
}

/// RM-2: the kind that starts as number `n` (0 the first), after `first`, in the pair order.
pub fn kind_after(first: &str, n: u8) -> &'static str {
    let at = ORDER.iter().position(|k| k.eq_ignore_ascii_case(first)).unwrap_or(0);
    ORDER[(at + usize::from(n)) % ORDER.len()]
}

impl Roamers {
    /// IsRoamerAt: the active roamer is on `map`.
    pub fn here(&self, map: &str) -> Option<&Roamer> {
        self.current.as_ref().filter(|r| r.active && r.location == map)
    }

    /// RM-8 (GetRoamerLocationMapSectionId, wild_pokemon_area.c 235-256): where the roamer of this kind is now, only while it roams.
    pub fn area_of(&self, species: &str) -> Option<&str> {
        self.current.as_ref().filter(|r| r.active && r.species.eq_ignore_ascii_case(species)).map(|r| r.location.as_str())
    }

    /// UpdateLocationHistoryForRoamer: the player's new map goes in front.
    pub fn note_player_map(&mut self, map: &str) {
        self.history[2] = std::mem::take(&mut self.history[1]);
        self.history[1] = std::mem::take(&mut self.history[0]);
        self.history[0] = map.to_string();
    }

    /// RoamerMoveToOtherLocationSet: the first map of a set other than the one it stands at. Only an active roamer.
    fn jump(&mut self, rng: &mut Rng) {
        self.jump_in(&SETS, rng);
    }

    /// `jump` on a table of the caller's.
    fn jump_in(&mut self, sets: &[&[&str]], rng: &mut Rng) {
        let Some(r) = self.current.as_mut().filter(|r| r.active) else { return };
        let others: Vec<&str> = sets.iter().map(|s| s[0]).filter(|m| *m != r.location).collect();
        if others.is_empty() {
            return;
        }
        r.location = others[usize::from(rng.next16()) % others.len()].to_string();
    }

    /// RoamerMove (RM-3), after `note_player_map`: 1 in 16 a jump to another set; else a neighbour from the set that starts with its
    /// map, never the map the player was in two moves ago (`history[2]`, the player's, not the roamer's). FireRed re-rolls empty
    /// and excluded slots; drawing from the slots that are left is the same odds, and a set with none left stays put.
    pub fn step(&mut self, rng: &mut Rng) -> Moved {
        self.step_in(&SETS, rng)
    }

    /// `step` on a table of the caller's (the Sevii Islands': `SEVII_SETS`).
    pub fn step_in(&mut self, sets: &[&[&str]], rng: &mut Rng) -> Moved {
        if rng.next16() % 16 == 0 {
            let before = self.current.as_ref().map(|r| r.location.clone());
            self.jump_in(sets, rng);
            return if self.current.as_ref().map(|r| r.location.clone()) == before { Moved::Stayed } else { Moved::Jumped };
        }
        let avoid = self.history[2].clone();
        let Some(r) = self.current.as_mut().filter(|r| r.active) else { return Moved::Stayed };
        let Some(set) = sets.iter().find(|s| s[0] == r.location) else { return Moved::Stayed };
        let ways: Vec<&str> = set[1..].iter().copied().filter(|m| *m != avoid).collect();
        if ways.is_empty() {
            return Moved::Stayed;
        }
        r.location = ways[usize::from(rng.next16()) % ways.len()].to_string();
        Moved::Walked
    }

    /// CreateRoamerMonInstance (RM-6, RM-7): the Pokemon of the battle, from the record: its personality and all six IVs (F-76's byte
    /// bug is not kept), the HP and status the record holds. Draws nothing from the game's RNG.
    pub fn battle_mon(&self, data: &Data, trainer_id: u32) -> Result<Pokemon, String> {
        let r = self.current.as_ref().ok_or("No roamer has started")?;
        let id = data.id(&format!("SPECIES_{}", r.species))?;
        // A fixed IV of 0 and a given personality draw nothing: the throwaway generator below is never read.
        let mut unused = Rng { state: 0, calls: 0 };
        let mut mon = Pokemon::create(data, &mut unused, id, r.level, 0, Some(r.personality), OtId::Player, trainer_id)?;
        mon.ivs = r.ivs;
        mon.recalculate(data)?;
        mon.hp = r.hp.clamp(1, mon.stats[0].max(1));
        mon.status = r.status;
        Ok(mon)
    }

    /// The end of a roamer battle (battle_main.c ReturnFromBattleToOverworld): UpdateRoamerHPStatus keeps the HP and status and moves
    /// it to another set at once (F-78); then a win or a catch retires it (RM-7: the other ends do not).
    pub fn after_battle(&mut self, rng: &mut Rng, outcome: Outcome, hp: u16, status: u32) {
        self.after_battle_in(&SETS, rng, outcome, hp, status);
    }

    /// `after_battle` on a table of the caller's.
    pub fn after_battle_in(&mut self, sets: &[&[&str]], rng: &mut Rng, outcome: Outcome, hp: u16, status: u32) {
        if let Some(r) = self.current.as_mut() {
            r.hp = hp;
            r.status = status;
        }
        self.jump_in(sets, rng);
        if matches!(outcome, Outcome::Won | Outcome::Caught) {
            if let Some(r) = self.current.as_mut() {
                r.active = false;
            }
        }
    }

    /// RM-2: the next one is due: the last is retired and fewer than three have started.
    fn next_due(&self) -> Option<&'static str> {
        let done = self.current.as_ref().is_some_and(|r| !r.active);
        (done && self.started > 0 && self.started < 3).then(|| kind_after(self.first.as_deref().unwrap_or(""), self.started))
    }

    /// The same for the pair of the Sevii Islands: the second starts once the first is beaten or caught.
    fn lati_next_due(&self) -> Option<&'static str> {
        let done = self.current.as_ref().is_some_and(|r| !r.active);
        (done && self.started > 0 && usize::from(self.started) < LATI_ORDER.len()).then(|| LATI_ORDER[usize::from(self.started)])
    }
}

/// CreateInitialRoamerMon: a roamer of `species` at level 50, full HP, random IVs and personality, on the first map of a random set.
fn start(data: &Data, state: &mut State, species: &str) -> Result<(), String> {
    let made = create(data, state, species, LEVEL, &SETS)?;
    state.roamers.current = Some(made);
    state.roamers.started += 1;
    if state.roamers.first.is_none() {
        state.roamers.first = Some(species.to_string());
    }
    Ok(())
}

/// CreateInitialRoamerMon's record: `species` at `level`, full HP, random IVs and personality, on the first map of a random set of `sets`.
fn create(data: &Data, state: &mut State, species: &str, level: u8, sets: &[&[&str]]) -> Result<Roamer, String> {
    let id = data.id(&format!("SPECIES_{species}"))?;
    let mon = Pokemon::create(data, &mut state.rng, id, level, 32, None, OtId::Player, state.trainer_id)?;
    let set = usize::from(state.rng.next16()) % sets.len();
    Ok(Roamer {
        species: species.to_string(),
        level,
        hp: mon.stats[0],
        status: 0,
        ivs: mon.ivs,
        personality: mon.personality,
        active: true,
        location: sets[set][0].to_string(),
    })
}

/// The sets the Sevii Islands' pair roams, one to a map with a wild table (the towns have none, as FireRed's own sets hold no town):
/// each starts with its own map, then the maps it can move to, by land or by the ferries' and the sea's way between the islands (ONE
/// ISLAND's pair, TWO and THREE ISLAND's routes, FIVE ISLAND's strip, SIX ISLAND's water, SEVEN ISLAND's canyon). Every neighbour is a
/// set's first map and every set holds three maps at least, as FireRed's own table does (`the_sevii_table_has_firereds_shape`).
pub const SEVII_SETS: [&[&str]; 15] = [
    &["kindle_road", "treasure_beach", "cape_brink"],
    &["treasure_beach", "kindle_road", "cape_brink"],
    &["cape_brink", "treasure_beach", "bond_bridge"],
    &["bond_bridge", "cape_brink", "water_labyrinth"],
    &["water_labyrinth", "bond_bridge", "resort_gorgeous", "five_isle_meadow"],
    &["resort_gorgeous", "water_labyrinth", "five_isle_meadow"],
    &["five_isle_meadow", "water_labyrinth", "resort_gorgeous", "memorial_pillar"],
    &["memorial_pillar", "five_isle_meadow", "water_path"],
    &["water_path", "green_path", "ruin_valley", "memorial_pillar"],
    &["green_path", "water_path", "outcast_island"],
    &["outcast_island", "green_path", "water_path"],
    &["ruin_valley", "water_path", "sevault_canyon_entrance"],
    &["sevault_canyon_entrance", "ruin_valley", "sevault_canyon"],
    &["sevault_canyon", "sevault_canyon_entrance", "pattern_bush"],
    &["pattern_bush", "sevault_canyon", "ruin_valley"],
];
/// The pair in the order they start (the first at once, the second after the first is beaten or caught).
pub const LATI_ORDER: [&str; 2] = ["LATIAS", "LATIOS"];
/// The level the later games roam them at (Emerald's LATIAS and LATIOS: 40), where FireRed's three roam at 50.
pub const LATI_LEVEL: u8 = 40;
/// FLAG_SYS_CAN_LINK_WITH_RS (flags.h: SYS_FLAGS + 0x44): Hoenn is linked, set after the SAPPHIRE's delivery.
pub const FLAG_HOENN_LINKED: u16 = 0x844;

/// The player changed maps, for the Sevii Islands' pair (Modern, once Hoenn is linked): the history, then the first of them where it
/// roams, the second when the first is done, else the same move as the three's (`Roamers::step_in` on `SEVII_SETS`). Before Hoenn is
/// linked nothing starts. A save made before this reads as none started.
pub fn lati_map_changed(data: &Data, state: &mut State, map: &str) -> Result<(), String> {
    state.lati.note_player_map(map);
    if !state.events.flag_get(FLAG_HOENN_LINKED) {
        return Ok(());
    }
    let next = if state.lati.current.is_none() { Some(LATI_ORDER[0]) } else { state.lati.lati_next_due() };
    if let Some(kind) = next {
        let made = create(data, state, kind, LATI_LEVEL, &SEVII_SETS)?;
        state.lati.current = Some(made);
        state.lati.started += 1;
        state.lati.first.get_or_insert_with(|| kind.to_string());
        return Ok(());
    }
    state.lati.step_in(&SEVII_SETS, &mut state.rng);
    Ok(())
}

/// Which record has the roamer on `map`: the three's of Kanto or the pair's of the Sevii Islands (`true`). The two roam different maps.
pub fn on_map<'a>(state: &'a State, map: &str) -> Option<(&'a Roamer, bool)> {
    state.roamers.here(map).map(|r| (r, false)).or_else(|| state.lati.here(map).map(|r| (r, true)))
}

/// RM-1, InitRoamer (ClearRoamerData, CreateInitialRoamerMon): forgets any roamer and starts the player's own.
pub fn init(data: &Data, state: &mut State) -> Result<(), String> {
    let first = species_for_starter(state.events.var_get(crate::starter::VAR_STARTER_MON)?);
    state.roamers = Roamers::default();
    start(data, state, first)
}

/// The player changed maps (F-73): the history, then RM-2's next roamer when the last is done (it starts where its set says and
/// moves from the next change), else RoamerMove. A save loaded on its map is not a change (RM-4).
pub fn map_changed(data: &Data, state: &mut State, map: &str) -> Result<(), String> {
    state.roamers.note_player_map(map);
    if let Some(next) = state.roamers.next_due() {
        return start(data, state, next);
    }
    state.roamers.step(&mut state.rng);
    Ok(())
}

/// TryStartRoamerEncounter's draw (F-75): 1 in 4, from the game's RNG.
pub fn roll(state: &mut State) -> bool {
    state.rng.next16() % 4 == 0
}

/// The specials of this file, for the field and the tests: `InitRoamer`. None: another special.
pub fn special(name: &str, data: &Data, state: &mut State) -> Option<Result<(), String>> {
    match name {
        "InitRoamer" => Some(init(data, state)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roamer_at(location: &str) -> Roamers {
        Roamers {
            current: Some(Roamer { species: "RAIKOU".into(), level: LEVEL, hp: 120, status: 0, ivs: [31, 1, 2, 3, 4, 5], personality: 7, active: true, location: location.into() }),
            started: 1,
            first: Some("RAIKOU".into()),
            history: Default::default(),
        }
    }

    /// RM-3: the table is FireRed's: 25 sets with their own first maps, every neighbour a set's first map, at least two neighbours.
    #[test]
    fn the_location_table_is_firereds() {
        assert_eq!(SETS.len(), 25);
        let firsts: Vec<&str> = SETS.iter().map(|s| s[0]).collect();
        let mut unique = firsts.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), SETS.len(), "two sets start with the same map");
        for set in SETS {
            assert!(set.len() >= 3, "{}: FireRed's softlock note wants three maps in a set", set[0]);
            for way in &set[1..] {
                assert!(firsts.contains(way), "{} leads to {way}, which starts no set", set[0]);
                assert_ne!(*way, set[0]);
            }
        }
        assert_eq!(species_for_starter(0), "ENTEI");
        assert_eq!(species_for_starter(2), "SUICUNE");
        assert_eq!(species_for_starter(1), "RAIKOU");
        assert_eq!([kind_after("SUICUNE", 0), kind_after("SUICUNE", 1), kind_after("SUICUNE", 2)], ["SUICUNE", "RAIKOU", "ENTEI"]);
    }

    /// RM-10: over 100 map changes it only walks to its set's neighbours and never to the map the player was in two moves back; here
    /// the player always stands where the roamer is, so the roamer's own last place is what is barred.
    #[test]
    fn a_seeded_roamer_never_goes_where_the_player_was_two_moves_back() {
        let mut rng = Rng { state: 20_261_205, calls: 0 };
        let mut roamers = roamer_at("route5");
        let (mut walked, mut jumped) = (0, 0);
        for n in 0..100 {
            let before = roamers.current.as_ref().unwrap().location.clone();
            roamers.note_player_map(&before);
            let barred = roamers.history[2].clone();
            let moved = roamers.step(&mut rng);
            let now = roamers.current.as_ref().unwrap().location.clone();
            let set = SETS.iter().find(|s| s[0] == before).expect("it always stands on a set's first map");
            match moved {
                Moved::Walked => {
                    walked += 1;
                    assert!(set[1..].contains(&now.as_str()), "move {n}: {before} to {now}, not a neighbour");
                    assert_ne!(now, barred, "move {n}: back to the map the player was in two moves ago");
                }
                Moved::Jumped => {
                    jumped += 1;
                    assert_ne!(now, before, "move {n}: a jump stays where it was");
                    assert!(SETS.iter().any(|s| s[0] == now));
                }
                Moved::Stayed => panic!("move {n}: an active roamer with ways on stayed"),
            }
        }
        assert!(walked > 50, "{walked} walked, {jumped} jumped");
        // An inactive roamer does not move.
        roamers.current.as_mut().unwrap().active = false;
        let at = roamers.current.as_ref().unwrap().location.clone();
        for _ in 0..50 {
            assert_eq!(roamers.step(&mut rng), Moved::Stayed);
        }
        assert_eq!(roamers.current.as_ref().unwrap().location, at);
    }

    /// The Sevii table has the shape of FireRed's (each set starts with its own map, holds three maps at least, every neighbour starts a
    /// set), and every map of it is one of the game's with a wild table of its own to meet the pair on.
    #[test]
    fn the_sevii_table_has_firereds_shape() {
        let firsts: Vec<&str> = SEVII_SETS.iter().map(|s| s[0]).collect();
        let mut unique = firsts.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), SEVII_SETS.len(), "two sets start with the same map");
        for set in SEVII_SETS {
            assert!(set.len() >= 3, "{}: a set holds three maps at least", set[0]);
            for way in &set[1..] {
                assert!(firsts.contains(way), "{} leads to {way}, which starts no set", set[0]);
                assert_ne!(*way, set[0]);
            }
        }
        assert!(SETS.iter().all(|s| !firsts.contains(&s[0])), "the pair never walks Kanto's maps, the three never the islands'");
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let wild = crate::encounter::Data::source();
        for map in &firsts {
            assert!(world.maps.iter().any(|m| m.id == *map), "{map} is not a map of the game");
            let key = crate::fishing::table_key(&world, map);
            let tables = wild.encounters.get(&key).unwrap_or_else(|| panic!("{map} ({key}) has no wild table"));
            assert!(tables.land.is_some() || tables.water.is_some(), "{map} has no land or water table to meet them on");
        }
    }

    /// LATIAS and LATIOS: nothing starts before Hoenn is linked; then LATIAS roams at level 40 on the islands' first maps and moves only
    /// among the islands' sets; LATIOS follows when she is beaten or caught; after both nothing starts again.
    #[test]
    fn latias_then_latios_roam_the_sevii_islands_once_hoenn_is_linked() {
        let core = Data::source();
        let mut state = State::new(&core, 5, 6);
        for n in 0..10 {
            lati_map_changed(&core, &mut state, &format!("somewhere{n}")).unwrap();
        }
        assert!(state.lati.current.is_none() && state.lati.started == 0, "Hoenn is not linked: none starts");
        state.events.flag_set(FLAG_HOENN_LINKED);
        lati_map_changed(&core, &mut state, "kindle_road").unwrap();
        let first = state.lati.current.clone().unwrap();
        assert_eq!((first.species.as_str(), first.level, first.active, state.lati.started), ("LATIAS", 40, true, 1));
        assert!(SEVII_SETS.iter().any(|s| s[0] == first.location), "it starts on a set's first map");
        assert!(state.roamers.current.is_none(), "the three of Kanto are the Celio scene's own and not started by this");
        for n in 0..60 {
            lati_map_changed(&core, &mut state, &format!("kindle_road{n}")).unwrap();
            let at = state.lati.current.as_ref().unwrap().location.clone();
            assert!(SEVII_SETS.iter().any(|s| s[0] == at), "move {n}: {at} is not an island map");
        }
        assert_eq!((state.lati.started, state.lati.current.as_ref().unwrap().species.as_str()), (1, "LATIAS"), "no second one while the first roams");
        // A battle: the record keeps its HP and status, a catch ends it, the next map change starts LATIOS.
        let mon = state.lati.battle_mon(&core, state.trainer_id).unwrap();
        assert_eq!((mon.level, mon.species), (40, core.ids["SPECIES_LATIAS"]));
        state.lati.after_battle_in(&SEVII_SETS, &mut state.rng, Outcome::Caught, 20, 0);
        assert!(!state.lati.current.as_ref().unwrap().active);
        lati_map_changed(&core, &mut state, "one_island").unwrap();
        let second = state.lati.current.clone().unwrap();
        assert_eq!((second.species.as_str(), second.level, second.active, state.lati.started), ("LATIOS", 40, true, 2));
        assert_eq!(state.lati.area_of("LATIOS"), Some(second.location.as_str()));
        assert!(state.roamers.area_of("LATIOS").is_none());
        state.lati.after_battle_in(&SEVII_SETS, &mut state.rng, Outcome::Won, 0, 0);
        for n in 0..30 {
            lati_map_changed(&core, &mut state, &format!("elsewhere{n}")).unwrap();
        }
        assert_eq!(state.lati.started, 2);
        assert!(!state.lati.current.as_ref().unwrap().active, "both are done");
        // The save keeps it; an older save reads as none.
        let back: Roamers = serde_json::from_str(&serde_json::to_string(&state.lati).unwrap()).unwrap();
        assert_eq!(back, state.lati);
        // A map where the pair is, found beside the three's.
        let mut state = State::new(&core, 5, 6);
        state.lati = roamer_at("water_path");
        assert_eq!(on_map(&state, "water_path").map(|(r, sevii)| (r.level, sevii)), Some((LEVEL, true)));
        state.roamers = roamer_at("route5");
        assert_eq!(on_map(&state, "route5").map(|(_, sevii)| sevii), Some(false));
        assert!(on_map(&state, "route12").is_none());
    }

    /// RM-4: the record, its place and the history are saved and read back; a save without them reads as no roamer.
    #[test]
    fn the_record_and_its_place_are_saved() {
        let mut roamers = roamer_at("route12");
        roamers.note_player_map("route11");
        let text = serde_json::to_string(&roamers).unwrap();
        let back: Roamers = serde_json::from_str(&text).unwrap();
        assert_eq!(back, roamers);
        assert_eq!(back.here("route12").map(|r| r.hp), Some(120));
        assert!(back.here("route11").is_none());
        let none: Roamers = serde_json::from_str("{}").unwrap();
        assert_eq!(none, Roamers::default());
        assert!(none.current.is_none() && none.area_of("RAIKOU").is_none());
    }

    /// RM-7: only a win or a catch ends the roamer; a ROAR or WHIRLWIND end (winner 2), a run, a white-out or its own flight keep it, with
    /// the HP and status it ended with.
    #[test]
    fn only_a_win_or_a_catch_retires_it() {
        assert_eq!((Outcome::of(0, true), Outcome::of(0, false)), (Outcome::Caught, Outcome::Won));
        assert_eq!((Outcome::of(2, false), Outcome::of(1, false), Outcome::of(2, true)), (Outcome::Left, Outcome::Left, Outcome::Left));
        let mut rng = Rng { state: 3, calls: 0 };
        for (winner, caught, stays) in [(0, false, false), (0, true, false), (2, false, true), (1, false, true)] {
            let mut roamers = roamer_at("route5");
            roamers.after_battle(&mut rng, Outcome::of(winner, caught), 33, 0x8);
            let r = roamers.current.as_ref().unwrap();
            assert_eq!((r.active, r.hp, r.status), (stays, 33, 0x8), "winner {winner}, caught {caught}");
        }
    }

    /// C08 as one chain (the playtest's check), from the game's own InitRoamer (the Celio scene's special; init_roamer_by_the_script...
    /// runs it through the scene's script) on a new game's State: the roamer is met, the battle ends with the player running (winner 2)
    /// and the HP and status it ended with handed over (the test picks them: what keeps them is after_battle), it stays with them while
    /// it moves to another set; met again it is the same Pokemon with the same HP and status; and its area shows for the kind that roams
    /// (RM-5 to RM-8). Then a catch retires it and its area is gone.
    #[test]
    fn a_roamer_is_met_fled_from_and_met_again_with_its_hp_and_status_and_its_area() {
        let core = Data::source();
        let mut state = State::new(&core, 5, 6);
        // A SQUIRTLE player: RAIKOU (GetRoamerSpecies).
        state.events.var_set(crate::starter::VAR_STARTER_MON, 1).unwrap();
        init(&core, &mut state).unwrap();
        let r = state.roamers.current.clone().expect("InitRoamer started the roamer");
        assert_eq!((r.species.as_str(), r.active, r.status), ("RAIKOU", true, 0));
        assert_eq!(state.roamers.area_of("RAIKOU"), Some(r.location.as_str()));
        // Met: the Pokemon of the battle is the record's (full HP, no status yet).
        let met = state.roamers.battle_mon(&core, state.trainer_id).unwrap();
        assert_eq!((met.level, met.hp, met.status, met.personality, met.ivs), (r.level, met.stats[0], 0, r.personality, r.ivs));
        let (hurt, poisoned) = (met.hp / 3, 0x8u32);
        // Fled from (winner 2): it stays, with the HP and status it ended with, in another set.
        state.roamers.after_battle(&mut state.rng, Outcome::of(2, false), hurt, poisoned);
        let kept = state.roamers.current.clone().unwrap();
        assert!(kept.active && (kept.hp, kept.status) == (hurt, poisoned));
        let area = state.roamers.area_of("RAIKOU").expect("the area shows while it roams").to_string();
        assert_eq!(area, kept.location);
        assert_ne!(area, r.location, "it moved to another set at once");
        // Met again where it went: the same Pokemon (personality and IVs), the HP and status kept.
        let again = state.roamers.battle_mon(&core, state.trainer_id).unwrap();
        assert_eq!((again.personality, again.ivs, again.hp, again.status), (met.personality, met.ivs, hurt, poisoned));
        // Caught at last: gone for good, and the area with it.
        state.roamers.after_battle(&mut state.rng, Outcome::of(0, true), 1, 0);
        assert!(!state.roamers.current.as_ref().unwrap().active && state.roamers.area_of("RAIKOU").is_none());
    }

    /// roamer.c GetRoamerSpecies over GetStarterSpecies (field_specials.c 1519-1535): the player's starter picks the kind: BULBASAUR (0) ENTEI,
    /// SQUIRTLE (1) RAIKOU, CHARMANDER (2) SUICUNE; a value past the table reads as 0, so ENTEI; the pair order the others follow in is
    /// wild_pokemon_area.c sRoamerPairs (ENTEI, SUICUNE, RAIKOU), wrapping.
    #[test]
    fn the_starter_picks_the_kind_and_the_pair_order_follows_firered_s() {
        assert_eq!([0u16, 1, 2, 3, 99, u16::MAX].map(species_for_starter), ["ENTEI", "RAIKOU", "SUICUNE", "ENTEI", "ENTEI", "ENTEI"]);
        assert_eq!([0u8, 1, 2].map(|n| kind_after("SUICUNE", n)), ["SUICUNE", "RAIKOU", "ENTEI"]);
        assert_eq!([0u8, 1, 2].map(|n| kind_after("RAIKOU", n)), ["RAIKOU", "ENTEI", "SUICUNE"]);
        assert_eq!([0u8, 1, 2].map(|n| kind_after("ENTEI", n)), ["ENTEI", "SUICUNE", "RAIKOU"]);
    }

    /// TryStartRoamerEncounter (1 in 4 of the encounters that would have happened) and RoamerMove (1 in 16 a jump to another set, else a
    /// neighbour) are draws of the game's own RNG: over many draws the shares are FireRed's, within a margin the draw's own spread allows.
    #[test]
    fn the_meeting_is_one_in_four_and_the_jump_one_in_sixteen() {
        let core = Data::source();
        let mut state = State::new(&core, 5, 6);
        let met = (0..8000).filter(|_| roll(&mut state)).count();
        assert!((1800..2200).contains(&met), "{met} of 8000 draws is not about 1 in 4");
        let mut rng = Rng { state: 11, calls: 0 };
        let (mut jumps, mut walks) = (0, 0);
        for _ in 0..8000 {
            let mut roamers = roamer_at("route5");
            roamers.history = Default::default();
            match roamers.step(&mut rng) {
                Moved::Jumped => jumps += 1,
                Moved::Walked => walks += 1,
                Moved::Stayed => {}
            }
        }
        assert!((350..650).contains(&jumps), "{jumps} of 8000 moves jumped; FireRed's is 1 in 16 (500)");
        assert_eq!(jumps + walks, 8000, "every move goes somewhere");
    }

    /// RM-8: the area shows only while it roams, and only for the kind that roams.
    #[test]
    fn the_area_is_shown_for_the_roaming_kind_only() {
        let mut roamers = roamer_at("route12");
        assert_eq!(roamers.area_of("RAIKOU"), Some("route12"));
        assert_eq!(roamers.area_of("ENTEI"), None);
        roamers.current.as_mut().unwrap().active = false;
        assert_eq!(roamers.area_of("RAIKOU"), None);
    }

    /// RM-1, RM-2, RM-5 to RM-7 on the game's own data: InitRoamer run by the Celio scene's script through the script runner, then
    /// the battle's keeping, a ROAR end, a catch that starts the next, the whole line of three.
    #[test]
    fn init_roamer_by_the_script_then_one_after_the_other() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), Data::source());
        for (starter, kind) in [(0u16, "ENTEI"), (2, "SUICUNE"), (1, "RAIKOU")] {
            let mut state = State::new(&core, 5, 6);
            state.events.var_set(crate::starter::VAR_STARTER_MON, starter).unwrap();
            // The scene's script as the field runs it: the specials answered, the rest let by.
            let mut vm = Vm::start(&field, "OneIsland_PokemonCenter_1F_EventScript_GiveCelioSapphire").unwrap();
            let mut ended = false;
            let mut inits = 0;
            for _ in 0..4096 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => {
                        ended = true;
                        break;
                    }
                    Step::Host(Host::Special { name, destination: _ }) => {
                        if name == "InitRoamer" {
                            inits += 1;
                        }
                        if let Some(done) = special(&name, &core, &mut state) {
                            done.unwrap();
                        }
                    }
                    _ => {}
                }
            }
            assert!(ended && inits == 1, "{kind}: the scene ends having run InitRoamer once ({ended}, {inits})");
            let r = state.roamers.current.clone().expect("the roamer started");
            assert_eq!((r.species.as_str(), r.level, r.active, r.status), (kind, 50, true, 0));
            assert!(SETS.iter().any(|s| s[0] == r.location), "it starts on a set's first map");
            let mon = state.roamers.battle_mon(&core, state.trainer_id).unwrap();
            assert_eq!(mon.hp, mon.stats[0], "full HP");
            assert_eq!(r.hp, mon.stats[0]);
        }

        // The line: a CHARMANDER player, SUICUNE, then RAIKOU, then ENTEI.
        let mut state = State::new(&core, 5, 6);
        state.events.var_set(crate::starter::VAR_STARTER_MON, 2).unwrap();
        init(&core, &mut state).unwrap();
        let moves_and_retires = |state: &mut State, how: Outcome| {
            // It is met on its map: a battle that takes HP and a status away and then ends `how`.
            let r = state.roamers.current.clone().unwrap();
            let before = r.location.clone();
            let mon = state.roamers.battle_mon(&core, state.trainer_id).unwrap();
            assert_eq!((mon.ivs, mon.personality), (r.ivs, r.personality), "all six IVs and the personality are kept");
            assert_eq!((mon.hp, mon.status), (r.hp, r.status));
            let (hp, status) = (r.hp / 2, 0x40);
            state.roamers.after_battle(&mut state.rng, how, hp, status);
            let now = state.roamers.current.clone().unwrap();
            assert_eq!((now.hp, now.status), (hp, status), "a battle keeps HP and status");
            assert_ne!(now.location, before, "it moves to another set at once");
            // The next battle begins from what was kept.
            if how == Outcome::Left {
                let again = state.roamers.battle_mon(&core, state.trainer_id).unwrap();
                assert_eq!((again.hp, again.status), (hp, status));
            }
        };
        // A ROAR end keeps it: still active, same kind, no next one starts however many maps are crossed.
        moves_and_retires(&mut state, Outcome::Left);
        assert!(state.roamers.current.as_ref().unwrap().active);
        for n in 0..20 {
            map_changed(&core, &mut state, &format!("somewhere{n}")).unwrap();
        }
        assert_eq!((state.roamers.started, state.roamers.current.as_ref().unwrap().species.as_str()), (1, "SUICUNE"));
        // A catch retires it; nothing starts until the next map change; then the next kind does.
        moves_and_retires(&mut state, Outcome::Caught);
        assert!(!state.roamers.current.as_ref().unwrap().active);
        assert_eq!(state.roamers.started, 1);
        map_changed(&core, &mut state, "route1").unwrap();
        assert_eq!((state.roamers.started, state.roamers.current.as_ref().unwrap().species.as_str(), state.roamers.current.as_ref().unwrap().active), (2, "RAIKOU", true));
        // A win retires the second; the third follows; after the third nothing starts again.
        moves_and_retires(&mut state, Outcome::Won);
        map_changed(&core, &mut state, "route2").unwrap();
        assert_eq!((state.roamers.started, state.roamers.current.as_ref().unwrap().species.as_str()), (3, "ENTEI"));
        moves_and_retires(&mut state, Outcome::Caught);
        for n in 0..30 {
            map_changed(&core, &mut state, &format!("elsewhere{n}")).unwrap();
        }
        assert_eq!(state.roamers.started, 3);
        assert!(!state.roamers.current.as_ref().unwrap().active, "all three are done");
        assert!(state.roamers.here(&state.roamers.current.as_ref().unwrap().location).is_none());
    }
}
