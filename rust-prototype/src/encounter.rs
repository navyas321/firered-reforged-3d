//! Imported wild tables and source-based encounter primitives.
//! Source: pokefirered/src/wild_encounter.c. Regular land walking only;
//! water, roamers, Unown and map-header overrides remain unsupported.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Deserialize)]
pub struct WildSlot {
    pub species: String,
    pub min_level: u8,
    pub max_level: u8,
    /// PX-1: LeafGreen's kind and levels for this slot where its entry differs from FireRed's (tools/import_encounters.py). A game that takes
    /// both versions' Pokemon (`Rules::beyond_kanto`) draws either with an even chance; FireRed original never reads it.
    #[serde(default)]
    pub lg: Option<LeafGreenSlot>,
}

/// LeafGreen's entry for a slot of the shared table (PX-1).
#[derive(Clone, Debug, Deserialize)]
pub struct LeafGreenSlot {
    pub species: String,
    pub min_level: u8,
    pub max_level: u8,
}

impl WildSlot {
    /// The kind and level one draw on this slot gives. With both versions' Pokemon (`both`) and a LeafGreen kind in the slot, one more draw
    /// (Random() % 2) picks FireRed's or LeafGreen's, which then take their own levels (PX-1); otherwise exactly ChooseWildMonLevel on this slot.
    pub fn draw<F: FnMut() -> u32>(&self, both: bool, rng: &mut F) -> (String, u8) {
        if let Some(lg) = self.lg.as_ref().filter(|_| both) {
            if rng() % 2 == 0 {
                let level = choose_level(&WildSlot { species: lg.species.clone(), min_level: lg.min_level, max_level: lg.max_level, lg: None }, rng);
                return (lg.species.clone(), level);
            }
        }
        (self.species.clone(), choose_level(self, rng))
    }

    /// Every kind this slot can give: FireRed's, and LeafGreen's when both versions' Pokemon are on.
    pub fn kinds(&self, both: bool) -> impl Iterator<Item = &str> {
        std::iter::once(self.species.as_str()).chain(self.lg.iter().filter(move |_| both).map(|l| l.species.as_str()))
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct WildGroup {
    pub rate: u8,
    pub slots: Vec<WildSlot>,
}

/// One rod's draw in a fishing table: the slots it draws among and each one's chance (wild_encounter.c
/// ChooseWildMonIndex_Fishing).
#[derive(Clone, Debug, Deserialize)]
pub struct Rod {
    pub slots: Vec<usize>,
    pub chances: Vec<u8>,
}

/// A map's fishing table: ten slots, and the old, good and super rods' draws among them. Kept in the data; no rod is in
/// the game yet, so nothing reads it (BL-3254).
#[derive(Clone, Debug, Deserialize)]
pub struct FishingGroup {
    pub rate: u8,
    pub slots: Vec<WildSlot>,
    pub rods: HashMap<String, Rod>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MapEncounters {
    pub land: Option<WildGroup>,
    pub water: Option<WildGroup>,
    /// ROCK SMASH's table and the fishing table: kept in the data, read by nothing yet (BL-3254).
    pub rock_smash: Option<WildGroup>,
    pub fishing: Option<FishingGroup>,
    /// The ALTERING CAVE's nine headers, one picked by the variable (wild_encounter.c 184-190); the map's own tables above
    /// are the first. `chosen` reads them (PX-9, Modern after the National Pokedex).
    pub variants: Option<Variants>,
    /// The flag that gives the map a header at all (the TANOBY chambers, UnlockedTanobyOrAreNotInTanoby): read by `Data::locked`.
    pub gated_by: Option<String>,
}

impl MapEncounters {
    /// The tables of the map for a variable's value (wild_encounter.c 189-196: a map with several headers, the ALTERING CAVE, takes the one
    /// the variable names, and the first when it is out of range). A map with one header is its own answer, whatever the value.
    pub fn chosen(&self, variant: u16) -> &MapEncounters {
        match &self.variants {
            Some(v) => v.tables.get(usize::from(variant)).unwrap_or(self),
            None => self,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Variants {
    pub picked_by: String,
    pub tables: Vec<MapEncounters>,
}

/// FLAG_SYS_NATIONAL_DEX (flags.h SYS_FLAGS + 0x40).
pub const FLAG_SYS_NATIONAL_DEX: u16 = 0x840;

/// PX-9 (POKEDEX-every-kind-in-one-game.md): which of the ALTERING CAVE's nine tables it holds now. FireRed's cave keeps its first (the variable is
/// never set outside a Japanese event); under Modern, once the National Pokedex is on, it holds the one the boat trips have stepped to
/// (VAR_GAME_ALTERING_CAVE, 0 to 8, stepped by the arrival at Six Island in own-scenes.json). The value is only ever read for that one map.
pub fn altering_variant(state: &crate::core::State) -> u16 {
    if state.rules().beyond_kanto() && state.events.flag_get(FLAG_SYS_NATIONAL_DEX) {
        state.events.var_get(crate::own_scenes::VAR_GAME_ALTERING_CAVE).unwrap_or(0)
    } else {
        0
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Data {
    pub revision: String,
    pub encounters: HashMap<String, MapEncounters>,
    /// The kinds FireRed's scripts hand out or fight outside the wild tables (givemon, giveegg, setwildbattle, a fossil), each with
    /// how (tools/import_encounters.py); PX-16's reach test (reach.rs) reads them.
    #[serde(default)]
    pub script_gives: HashMap<String, Vec<String>>,
}

/// DoWildEncounterRateTest / ApplyFluteEncounterRateMod in source order.
/// Ability values are GetAbilityEncounterRateModType: 1 Stench, 2 Illuminate.
/// Flute values are GetFluteEncounterRateModType: 1 white, 2 black.
#[derive(Clone, Copy, Debug, Default)]
pub struct RateModifiers {
    pub cycling: bool,
    pub rate_buff: u16,
    pub flute: u8,
    pub cleanse_tag: bool,
    pub ability: u8,
}

impl RateModifiers {
    /// GetAbilityEncounterRateModType uses party slot zero even if fainted.
    /// Native Pokemon currently cannot represent eggs; egg handling is deferred.
    pub fn from_party(data: &crate::core::Data, state: &crate::core::State) -> Self {
        let lead = state.party.first();
        let ability = lead
            .and_then(|p| {
                data.species
                    .get(&p.species)
                    .and_then(|s| s.abilities.get(usize::from(p.ability_num)))
            })
            .copied();
        Self {
            flute: if state.events.flag_get(0x803) {
                1
            } else if state.events.flag_get(0x804) {
                2
            } else {
                0
            },
            cleanse_tag: lead.is_some_and(|p| p.held_item == 190),
            ability: match ability {
                Some(1) => 1,
                Some(35) => 2,
                _ => 0,
            },
            // Cycling is the player's avatar state (Game::mount): the callers set it; running is not cycling.
            ..Self::default()
        }
    }

    pub fn threshold(self, base_rate: u8, ignore_ability: bool) -> u16 {
        let mut rate = u32::from(base_rate) * 16;
        if self.cycling {
            rate = rate * 80 / 100;
        }
        rate = rate.wrapping_add(u32::from(self.rate_buff) * 16 / 200);
        match self.flute {
            1 => rate = rate.wrapping_add(rate / 2),
            2 => rate /= 2,
            _ => {}
        }
        if self.cleanse_tag {
            rate = rate.wrapping_mul(2) / 3;
        }
        if !ignore_ability {
            match self.ability {
                1 => rate /= 2,
                2 => rate = rate.wrapping_mul(2),
                _ => {}
            }
        }
        rate.min(1600) as u16
    }
}

/// One line of an area's "what's here" list (BL-2910): a kind, its level range and its chance per
/// encounter in percent, from the land slot odds 20/20/10/10/10/10/5/5/4/4/1/1.
#[derive(Clone, Debug, PartialEq)]
pub struct Here {
    pub species: String,
    pub min_level: u8,
    pub max_level: u8,
    pub percent: u8,
}

/// The kinds in a land table, most common first (ties keep table order).
pub fn whats_here(land: &WildGroup) -> Vec<Here> {
    const ODDS: [u8; 12] = [20, 20, 10, 10, 10, 10, 5, 5, 4, 4, 1, 1];
    let mut out: Vec<Here> = Vec::new();
    for (slot, odds) in land.slots.iter().zip(ODDS) {
        let (lo, hi) = (slot.min_level.min(slot.max_level), slot.min_level.max(slot.max_level));
        match out.iter_mut().find(|h| h.species == slot.species) {
            Some(h) => {
                h.percent += odds;
                h.min_level = h.min_level.min(lo);
                h.max_level = h.max_level.max(hi);
            }
            None => out.push(Here { species: slot.species.clone(), min_level: lo, max_level: hi, percent: odds }),
        }
    }
    out.sort_by(|a, b| b.percent.cmp(&a.percent));
    out
}

/// ChooseWildMonLevel consumes Random() even when the bounds are equal.
pub fn choose_level<F: FnMut() -> u32>(slot: &WildSlot, rng: &mut F) -> u8 {
    let lo = slot.min_level.min(slot.max_level);
    let hi = slot.min_level.max(slot.max_level);
    lo + (rng() % (u32::from(hi) - u32::from(lo) + 1)) as u8
}

/// Transient separate RNG and counters from WildEncounterData (not save data).
#[derive(Clone, Copy, Debug, Default)]
pub struct EncounterState {
    pub rng_state: u32,
    pub rate_buff: u16,
    pub steps_since_encounter: u8,
    pub previous_behavior: u16,
    /// RM-5: the last step's encounter was the roamer's (TryStartRoamerEncounter): the caller starts its battle, not the wild
    /// Pokemon the step returned (an empty name). Set by each step; the caller reads it with `take`.
    pub roamer_hit: bool,
    /// The slot (0 to 11 land, 0 to 4 water) the last encounter drew: UNOWN's letter in a chamber is the slot's (`fr_forms::unown`).
    pub last_slot: usize,
}

/// Host supplies the first conscious non-egg party member's level for Repel.
#[derive(Clone, Copy, Debug, Default)]
pub struct LandStep {
    pub behavior: u16,
    pub eligible_terrain: bool,
    pub disabled: bool,
    pub repel_steps: u16,
    pub repel_lead_level: Option<u8>,
    pub modifiers: RateModifiers,
    /// RM-5: the level of the roamer that is on this map (FireRed's invisible roll: after the rate test passed, 1 in 4 the roamer takes
    /// the encounter, F-75). None: no roamer here, or its battles are the visible roaming's.
    pub roamer_level: Option<u8>,
    /// The map's Hoenn visitors for this way of meeting (visitors.rs, SV-11), `None` where the gate is shut: Modern only, once Hoenn is
    /// linked. With none, the draw is FireRed's exactly (no extra draw is made).
    pub visitors: Option<&'static [crate::visitors::Kind]>,
    /// PX-9: which of the map's headers it has now (`altering_variant`; only the ALTERING CAVE has more than one). 0 is FireRed's own.
    pub variant: u16,
    /// PX-1: both versions' Pokemon (FireRed's and LeafGreen's, half each where a slot differs): `Rules::beyond_kanto`. False is FireRed's own table.
    pub both: bool,
}

/// FLAG_SYS_UNLOCKED_TANOBY_RUINS (include/constants/flags.h: SYS_FLAGS 0x800 + 0x49).
pub const FLAG_SYS_UNLOCKED_TANOBY_RUINS: u16 = 0x849;

/// Which of a map's tables a step draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Land,
    Water,
}

impl Table {
    /// The cumulative chances of the slots out of 100 (ChooseWildMonIndex_Land: 20 20 10 10 10 10 5 5 4 4 1 1; ChooseWildMonIndex_WaterRock:
    /// 60 30 5 4 1).
    fn boundaries(self) -> &'static [u32] {
        match self {
            Table::Land => &[20, 40, 50, 60, 70, 80, 85, 90, 94, 98, 99, 100],
            Table::Water => &[60, 90, 95, 99, 100],
        }
    }
}

/// MetatileBehavior_IsForcedMovementTile excludes these steps from Repel use.
pub fn forced_movement(behavior: u16) -> bool {
    matches!(behavior, 0x40..=0x48 | 0x50..=0x57 | 0x13 | 0x23)
}

/// The wild foe of the kinds check (`--battle-looks-kind`): the Pokemon the game makes for the kind. UNOWN is made as the game makes it (a Tanoby
/// chamber's slot: `fr_forms::unown::wild`, here the second chamber's first slot, the letter C), every other kind by `create_land_mon`.
pub fn create_kind_proof_mon(data: &crate::core::Data, state: &mut crate::core::State, name: &str, level: u8) -> Result<crate::core::Pokemon, String> {
    if name.eq_ignore_ascii_case("unown") {
        return crate::fr_forms::unown::wild(data, state, 1, 0, level);
    }
    create_land_mon(data, state, name, level)
}

/// GenerateWildMon -> CreateMonWithNature. Unown requires its separate generator.
pub fn create_land_mon(
    data: &crate::core::Data,
    state: &mut crate::core::State,
    name: &str,
    level: u8,
) -> Result<crate::core::Pokemon, String> {
    let species = data.id(&format!("SPECIES_{}", name.to_ascii_uppercase()))?;
    // UNOWN is made by `fr_forms::unown::wild` (a Tanoby chamber's slot decides its letter); the old Unown kinds are not in the game.
    if species == 201 || (252..=276).contains(&species) {
        return Err("Unown generation is not ported".into());
    }
    let nature = u32::from(state.rng.next16() % 25);
    let personality = loop {
        let p = state.rng.next32();
        if p % 25 == nature {
            break p;
        }
    };
    let mut mon = crate::core::Pokemon::create(
        data,
        &mut state.rng,
        species,
        level,
        32,
        Some(personality),
        crate::core::OtId::Player,
        state.trainer_id,
    )?;
    owe_unclaimed_moves(data, &mut mon, state.rules().split);
    // SZ-1, SZ-6: under the rules' WILD POKeMON'S SIZE AND AURA a wild Pokemon rolls its height scalar as it is made (from its own
    // numbers, so the game's random sequence is not touched); without it every wild Pokemon is average.
    if state.rules().wild_size() {
        mon.size = crate::size::roll(mon.personality, mon.ot_id);
    }
    Ok(mon)
}

/// E-1c (D-362 point 2, D-364 point 6): a wild Pokemon has FireRed's own moves (GiveMonInitialMoveset); when one of them
/// is not open yet (the engine does not claim it under the rules, `split`: MODERN BATTLES) it knows the last four OPEN
/// moves of its level-up list instead, and the unopened one is owed (D-57), offered once it opens, so the Pokemon can
/// always battle and be caught. Without the engine's data, nothing changes.
pub fn owe_unclaimed_moves(data: &crate::core::Data, mon: &mut crate::core::Pokemon, split: bool) {
    let Some(all) = crate::engine::active() else { return };
    let open = |m: u16| data.ids.iter().find(|(k, v)| **v == m && k.starts_with("MOVE_")).is_some_and(|(k, _)| crate::engine::claims(all, k, split));
    if mon.moves.iter().all(|&m| m == 0 || open(m)) {
        return;
    }
    for m in mon.moves {
        if m != 0 && !open(m) && !mon.owed_moves.iter().any(|&[o, _]| o == m) {
            mon.owed_moves.push([m, u16::from(mon.level)]);
        }
    }
    mon.moves = data.initial_moves_where(mon.species, mon.level, open);
    for i in 0..4 {
        mon.pp[i] = data.moves.get(&mon.moves[i]).filter(|_| mon.moves[i] != 0).map_or(0, |mv| mv.pp);
    }
}

impl EncounterState {
    /// SeedWildEncounterRng resets modifiers as well as its private RNG.
    pub fn seeded(seed: u16) -> Self {
        Self {
            rng_state: u32::from(seed),
            ..Default::default()
        }
    }

    pub fn rate_roll(&mut self, threshold: u16) -> bool {
        // WildEncounterRandom uses ISO_RANDOMIZE2, unlike the main Random().
        self.rng_state = self.rng_state.wrapping_mul(1103515245).wrapping_add(12345);
        (self.rng_state >> 16) % 1600 < u32::from(threshold)
    }

    pub fn reset_modifiers(&mut self) {
        self.rate_buff = 0;
        self.steps_since_encounter = 0;
    }

    pub fn failed_rate(&mut self, base_rate: u8, repel_steps: u16) {
        // AddToWildEncounterRateBuff clears rather than accumulates under Repel.
        self.rate_buff = if repel_steps == 0 {
            self.rate_buff.wrapping_add(u16::from(base_rate))
        } else {
            0
        };
    }

    /// HandleWildEncounterCooldown. None means no encounter table/terrain.
    pub fn cooldown_allows<F: FnMut() -> u32>(
        &mut self,
        base_rate: Option<u8>,
        modifiers: RateModifiers,
        rng: &mut F,
    ) -> bool {
        let Some(rate) = base_rate else { return false };
        let base_steps = if rate >= 80 {
            0
        } else if rate < 10 {
            8
        } else {
            8 - rate / 10
        };
        let mut min_steps = u32::from(base_steps) * 256;
        let mut early_rate = 5 * 256;
        match modifiers.flute {
            1 => {
                min_steps -= min_steps / 2;
                early_rate += early_rate / 2;
            }
            2 => {
                min_steps *= 2;
                early_rate /= 2;
            }
            _ => {}
        }
        if modifiers.cleanse_tag {
            min_steps += min_steps / 3;
            early_rate -= early_rate / 3;
        }
        match modifiers.ability {
            1 => {
                min_steps *= 2;
                early_rate /= 2;
            }
            2 => {
                min_steps /= 2;
                early_rate *= 2;
            }
            _ => {}
        }
        if u32::from(self.steps_since_encounter) >= min_steps / 256 {
            return true;
        }
        self.steps_since_encounter = self.steps_since_encounter.wrapping_add(1);
        rng() % 100 < early_rate / 256
    }
}

/// BUG-11adf03a: FireRed's ambient cry (overworld.c UpdateAmbientCry, PlayAmbientCry, GetLocalWildMon): a wild kind of the map is
/// chosen as the map is entered and calls now and then, from one side or the other. Its own draws, so the game's are not moved.
#[derive(Debug, Default)]
pub struct AmbientCry {
    map: String,
    /// The kind (its name in the tables) and whether it is a water Pokemon; None where the map has no wild ones.
    mon: Option<(String, bool)>,
    left: f32,
    seed: u32,
}

/// One ambient cry to sound: `pan` -44 to 43, `volume` 50 to 79.
#[derive(Debug, PartialEq, Eq)]
pub struct Call {
    pub species: String,
    pub water: bool,
    pub pan: i32,
    pub volume: u32,
}

impl AmbientCry {
    fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(24_691);
        self.seed >> 16
    }

    /// `frames` frames pass on `map`; Some when the kind calls. A water Pokemon calls only to a player on the water (`surfing`).
    pub fn tick(&mut self, map: &str, tables: Option<&MapEncounters>, surfing: bool, frames: f32) -> Option<Call> {
        if self.map != map {
            self.map = map.to_string();
            self.mon = tables.and_then(|m| self.choose(m));
            self.left = (self.random() % 2400 + 1200) as f32;
        }
        self.mon.as_ref()?;
        self.left -= frames;
        if self.left > 0. {
            return None;
        }
        self.left = (self.random() % 1200 + 1200) as f32;
        let (species, water) = self.mon.clone()?;
        if water && !surfing {
            return None;
        }
        let pan = (self.random() % 88 + 212) as u8 as i8;
        Some(Call { species, water, pan: i32::from(pan), volume: self.random() % 30 + 50 })
    }

    fn choose(&mut self, m: &MapEncounters) -> Option<(String, bool)> {
        let water = match (m.land.is_some(), m.water.is_some()) {
            (false, false) => return None,
            (true, false) => false,
            (false, true) => true,
            (true, true) => self.random() % 100 >= 80,
        };
        let (group, table) = if water { (m.water.as_ref()?, Table::Water) } else { (m.land.as_ref()?, Table::Land) };
        let roll = self.random() % 100;
        let index = table.boundaries().iter().position(|&end| roll < end)?;
        group.slots.get(index).map(|s| (s.species.clone(), water))
    }
}

impl Data {
    pub fn source() -> Self {
        serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/encounters.json")))
            .expect("Imported encounter data")
    }

    /// The Safari meadow's own wild list (D-1507; reports/safari-tower-1223.md): no rare kind and none of the water's, the Center's
    /// levels, its rate; LeafGreen's M and F swapped as its Safari's.
    pub fn add_safari_meadow(&mut self) {
        let slot = |species: &str, level: u8| {
            let lg = match species {
                "Nidoran_M" => Some("Nidoran_F"),
                "Nidoran_F" => Some("Nidoran_M"),
                "Nidorino" => Some("Nidorina"),
                "Nidorina" => Some("Nidorino"),
                _ => None,
            };
            let mut slot = serde_json::json!({"species": species, "min_level": level, "max_level": level});
            if let Some(lg) = lg {
                slot["lg"] = serde_json::json!({"species": lg, "min_level": level, "max_level": level});
            }
            slot
        };
        let slots: Vec<_> = [("Nidoran_M", 22), ("Exeggcute", 24), ("Rhyhorn", 25), ("Doduo", 26), ("Venonat", 22), ("Paras", 22),
            ("Nidoran_F", 22), ("Exeggcute", 25), ("Nidorino", 31), ("Nidorina", 31), ("Venonat", 22), ("Paras", 23)]
            .into_iter().map(|(species, level)| slot(species, level)).collect();
        let list = serde_json::from_value(serde_json::json!({"land": {"rate": 21, "slots": slots}})).expect("the meadow's list");
        self.encounters.insert("safari_meadow".to_owned(), list);
    }

    /// Regular land branch of TryStandardWildEncounter/StandardWildEncounter.
    /// Main Random() and the private encounter RNG are intentionally separate.
    /// Roamers, Unown generation and map-header overrides remain unsupported.
    pub fn land_step<F: FnMut() -> u32>(&self, map: &str, state: &mut EncounterState, step: LandStep, random: F) -> Option<(String, u8)> {
        self.table_step(map, Table::Land, state, step, random)
    }

    /// SweetScentWildEncounter (wild_encounter.c 464-505): the map's land table (or its water table, when he stands on water) is drawn from at
    /// once: no rate test, no cooldown, no Repel, no walking test. None where the map has no such table (`EventScript_FailSweetScent`); a table of the wrong size is a broken import and panics.
    /// The slot is remembered for UNOWN's chambers as a step's is.
    pub fn sweet_scent<F: FnMut() -> u32>(&self, map: &str, water: bool, state: &mut EncounterState, variant: u16, both: bool, mut random: F) -> Option<(String, u8)> {
        let table = if water { Table::Water } else { Table::Land };
        let group = self.encounters.get(map).map(|m| m.chosen(variant)).and_then(|m| match table {
            Table::Land => m.land.as_ref(),
            Table::Water => m.water.as_ref(),
        })?;
        assert!(group.slots.len() == table.boundaries().len(), "{map}: the imported {table:?} table has {} slots, the game's has {}", group.slots.len(), table.boundaries().len());
        let roll = random() % 100;
        let index = table.boundaries().iter().position(|&end| roll < end).expect("the last boundary is 100 and the roll is under 100");
        let (species, level) = group.slots[index].draw(both, &mut random);
        state.last_slot = index;
        Some((species, level))
    }

    /// Whether the map's header is withheld (the Tanoby chambers: no header until FLAG_SYS_UNLOCKED_TANOBY_RUINS, wild_encounter.c
    /// UnlockedTanobyOrAreNotInTanoby), by the table key, given how the player's flags read.
    pub fn locked(&self, key: &str, flag_get: impl Fn(u16) -> bool) -> bool {
        self.encounters.get(key).and_then(|m| m.gated_by.as_deref()).is_some_and(|f| f == "FLAG_SYS_UNLOCKED_TANOBY_RUINS" && !flag_get(FLAG_SYS_UNLOCKED_TANOBY_RUINS))
    }

    /// The water branch of the same (StandardWildEncounter: the tile's encounter type is water; the player is surfing): the water table's
    /// five slots (ChooseWildMonIndex_WaterRock), everything else as the land's.
    pub fn water_step<F: FnMut() -> u32>(&self, map: &str, state: &mut EncounterState, step: LandStep, random: F) -> Option<(String, u8)> {
        self.table_step(map, Table::Water, state, step, random)
    }

    /// RockSmashWildEncounter (wild_encounter.c 446-462): after a rock is smashed, the map's rock smash table (no table, no encounter) is
    /// tried once: the rate test (DoWildEncounterRateTest with the ability ignored: the table's rate times 16 out of 1600, the buffer and
    /// the flute and the CLEANSE TAG as ever), then one of the five water slots (ChooseWildMonIndex_WaterRock), a level of its range, and the
    /// Repel's level check. No steps are counted, no cooldown is asked and nothing is reset or added to the buffer (those are the step's).
    pub fn rock_smash_step<F: FnMut() -> u32>(&self, map: &str, state: &mut EncounterState, step: LandStep, mut random: F) -> Option<(String, u8)> {
        if step.disabled {
            return None;
        }
        let group = self.encounters.get(map)?.rock_smash.as_ref()?;
        let boundaries = Table::Water.boundaries();
        if group.slots.len() != boundaries.len() {
            return None;
        }
        let modifiers = RateModifiers { rate_buff: state.rate_buff, ..step.modifiers };
        if !state.rate_roll(modifiers.threshold(group.rate, true)) {
            return None;
        }
        let roll = random() % 100;
        let slot = &group.slots[boundaries.iter().position(|&end| roll < end).unwrap()];
        let (species, level) = slot.draw(step.both, &mut random);
        if step.repel_steps != 0 && !step.repel_lead_level.is_some_and(|lead| level >= lead) {
            return None;
        }
        Some((species, level))
    }

    fn table_step<F: FnMut() -> u32>(
        &self,
        map: &str,
        table: Table,
        state: &mut EncounterState,
        step: LandStep,
        mut random: F,
    ) -> Option<(String, u8)> {
        let previous = state.previous_behavior;
        state.previous_behavior = step.behavior;
        state.roamer_hit = false;
        let land = self.encounters.get(map).map(|m| m.chosen(step.variant)).and_then(|m| match table {
            Table::Land => m.land.as_ref(),
            Table::Water => m.water.as_ref(),
        });
        let base_rate = land.filter(|_| step.eligible_terrain).map(|g| g.rate);
        if !state.cooldown_allows(base_rate, step.modifiers, &mut random) || step.disabled {
            return None;
        }
        let land = land?;
        // Original tables have exactly 12 (land) or 5 (water) slots; reject bad imports explicitly.
        if land.slots.len() != table.boundaries().len() {
            return None;
        }
        if previous != step.behavior && random() % 100 >= 60 {
            return None;
        }
        let modifiers = RateModifiers {
            rate_buff: state.rate_buff,
            ..step.modifiers
        };
        if !state.rate_roll(modifiers.threshold(land.rate, false)) {
            state.failed_rate(land.rate, step.repel_steps);
            return None;
        }
        // StandardWildEncounter: after the rate test, TryStartRoamerEncounter (1 in 4, Random() % 4) and then Repel at the roamer's level
        // (IsWildLevelAllowedByRepel): a Repel stronger than it stops the encounter whole, with no regular one drawn.
        if let Some(level) = step.roamer_level {
            if random() % 4 == 0 {
                if step.repel_steps != 0 && !step.repel_lead_level.is_some_and(|lead| level >= lead) {
                    return None;
                }
                state.reset_modifiers();
                state.roamer_hit = true;
                return Some((String::new(), level));
            }
        }
        let roll = random() % 100;
        let index = table.boundaries().iter().position(|&end| roll < end).unwrap();
        let slot = &land.slots[index];
        let (species, level) = slot.draw(step.both, &mut random);
        // PX-6: one draw in five is a visitor's (taken evenly from every slot), at this slot's own levels.
        let visit = step.visitors.filter(|kinds| !kinds.is_empty()).and_then(|kinds| {
            (random() % crate::visitors::one_in(kinds) == 0).then(|| crate::visitors::pick(kinds, &mut random))
        });
        if step.repel_steps != 0 && !step.repel_lead_level.is_some_and(|lead| level >= lead) {
            state.failed_rate(land.rate, step.repel_steps);
            return None;
        }
        state.reset_modifiers();
        state.last_slot = index;
        Some((visit.map_or(species, str::to_string), level))
    }

    /// Roll land encounter for given map.
    /// Returns Some((species_name, level)) if an encounter triggered.
    pub fn roll_land<F: FnMut() -> u32>(&self, map: &str, mut rng: F) -> Option<(String, u8)> {
        let map_data = self.encounters.get(map)?;
        let land = map_data.land.as_ref()?;
        if land.slots.is_empty() {
            return None;
        }

        // Compatibility adapter: the host currently supplies a shared RNG.
        // FireRed uses WildEncounterRandom for this test and Random for slots.
        let roll = rng() % 1600;
        if roll >= u32::from(RateModifiers::default().threshold(land.rate, false)) {
            return None;
        }

        // Slot roll (0..99)
        let slot_roll = (rng() % 100) as u8;
        let slot_idx = match slot_roll {
            0..=19 => 0,
            20..=39 => 1,
            40..=49 => 2,
            50..=59 => 3,
            60..=69 => 4,
            70..=79 => 5,
            80..=84 => 6,
            85..=89 => 7,
            90..=93 => 8,
            94..=97 => 9,
            98 => 10,
            _ => 11,
        };
        let slot = &land.slots[slot_idx.min(land.slots.len() - 1)];
        let level = choose_level(slot, &mut rng);

        Some((slot.species.clone(), level))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn a_wild_kind_of_the_map_calls_now_and_then() {
        let data = Data::source();
        let mut cry = AmbientCry::default();
        let route1 = data.encounters.get("route1").expect("route1");
        let mut heard = Vec::new();
        for frame in 0..20_000 {
            if let Some(c) = cry.tick("route1", Some(route1), false, 1.) {
                heard.push((frame, c));
            }
        }
        assert!(heard.len() >= 7 && heard[0].0 >= 1199, "{heard:?}");
        assert!(heard.windows(2).all(|w| (1200..2400).contains(&(w[1].0 - w[0].0))), "{heard:?}");
        assert!(heard.iter().all(|(_, c)| ["pidgey", "rattata"].iter().any(|n| c.species.eq_ignore_ascii_case(n)) && (-44..44).contains(&c.pan) && (50..80).contains(&c.volume)), "{heard:?}");
        assert!((0..20_000).all(|_| cry.tick("home", None, false, 1.).is_none()), "a map with no wild Pokemon is silent");
    }

    use super::*;

    /// SweetScentWildEncounter (wild_encounter.c 464-505): the land table answers at once with no rate test or Repel (every draw is a land
    /// slot of the map, level in its range), the water table for water, and a map with no such table gives nothing (the fail script).
    #[test]
    fn sweet_scent_draws_from_the_map_s_table_at_once_and_a_map_with_none_gives_nothing() {
        let data = Data::source();
        let mut state = EncounterState::default();
        let mut n = 0u32;
        let mut draw = || {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            n >> 8
        };
        let land = data.encounters.get("route1").and_then(|m| m.land.as_ref()).expect("Route 1 has a land table");
        for _ in 0..60 {
            let (species, level) = data.sweet_scent("route1", false, &mut state, 0, false, &mut draw).expect("a land table answers every time");
            let slot = &land.slots[state.last_slot];
            assert!(species.eq_ignore_ascii_case(&slot.species), "{species} comes from the slot it names");
            assert!((slot.min_level..=slot.max_level).contains(&level), "{level} is in the slot's range");
        }
        // Route 1 has no water table; a map with no header gives nothing at all.
        assert!(data.sweet_scent("route1", true, &mut state, 0, false, &mut draw).is_none());
        assert!(data.sweet_scent("pallet_house_that_has_no_header", false, &mut state, 0, false, &mut draw).is_none());
    }

    #[test]
    fn native_modifiers_use_slot_zero_and_white_flute_priority() {
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 42, 1234);
        let mut mon = crate::core::Pokemon::create(
            &core,
            &mut state.rng,
            core.ids["SPECIES_GRIMER"],
            10,
            31,
            Some(0),
            crate::core::OtId::Player,
            state.trainer_id,
        )
        .unwrap();
        mon.hp = 0;
        mon.held_item = core.ids["ITEM_CLEANSE_TAG"];
        state.party.push(mon);
        state.events.flag_set(0x803);
        state.events.flag_set(0x804);
        let modifiers = RateModifiers::from_party(&core, &state);
        assert_eq!(modifiers.ability, 1);
        assert_eq!(modifiers.flute, 1);
        assert!(modifiers.cleanse_tag);
        assert!(!modifiers.cycling);
    }

    #[test]
    fn the_kinds_check_makes_unown_as_the_game_does_and_every_other_kind_as_a_land_mon() {
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 42, 1234);
        assert!(create_land_mon(&core, &mut state, "UNOWN", 4).is_err());
        let unown = create_kind_proof_mon(&core, &mut state, "UNOWN", 4).unwrap();
        assert_eq!(unown.species, core.id("SPECIES_UNOWN").unwrap());
        assert_eq!(crate::fr_forms::unown::key(crate::fr_forms::unown::letter(unown.personality)), "unown_c");
        let deoxys = create_kind_proof_mon(&core, &mut state, "DEOXYS", 4).unwrap();
        assert_eq!(deoxys.species, core.id("SPECIES_DEOXYS").unwrap());
        assert!(create_kind_proof_mon(&core, &mut state, "MISSING", 4).is_err());
    }

    #[test]
    fn wild_creation_retains_nature_random_ivs_and_native_identity() {
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 42, 1234);
        let mut expected_rng = state.rng.clone();
        let nature = u32::from(expected_rng.next16() % 25);
        let personality = loop {
            let p = expected_rng.next32();
            if p % 25 == nature {
                break p;
            }
        };
        let expected = crate::core::Pokemon::create(
            &core,
            &mut expected_rng,
            16,
            4,
            32,
            Some(personality),
            crate::core::OtId::Player,
            state.trainer_id,
        )
        .unwrap();
        let wild = create_land_mon(&core, &mut state, "Pidgey", 4).unwrap();
        assert_eq!(wild.personality, personality);
        assert_eq!(wild.ivs, expected.ivs);
        assert_eq!(wild.moves, expected.moves);
        assert_eq!(wild.ot_id, state.trainer_id);
        assert_eq!(state.rng.calls, expected_rng.calls);
        let before = state.rng.calls;
        assert!(create_land_mon(&core, &mut state, "UNOWN", 4).is_err());
        assert!(create_land_mon(&core, &mut state, "MISSING", 4).is_err());
        assert_eq!(state.rng.calls, before);
    }

    /// SZ-1, SZ-6: a wild Pokemon rolls its height scalar as it is made under the rules' WILD SIZE AND AURA, mostly average with the ends
    /// rare, and is average without it; the rule changes nothing else about it and takes nothing from the game's random numbers.
    #[test]
    fn a_wild_pokemon_rolls_its_size_under_the_rule_and_is_average_without_it() {
        use crate::size::{AVERAGE, Class};
        let core = crate::core::Data::source();
        let make = |wild_size: bool| {
            let mut state = crate::core::State::new(&core, 42, 1234);
            state.rules = Some(crate::core::Rules { wild_size: Some(wild_size), ..crate::core::Rules::modern() });
            let mons: Vec<_> = (0..400).map(|_| create_land_mon(&core, &mut state, "Pidgey", 4).unwrap()).collect();
            (mons, state.rng.calls)
        };
        let ((on, on_calls), (off, off_calls)) = (make(true), make(false));
        assert_eq!(on_calls, off_calls, "the game's random numbers are used as before");
        assert!(off.iter().all(|m| m.size == AVERAGE), "without the rule every wild Pokemon is average");
        assert!(on.iter().zip(&off).all(|(a, b)| (a.personality, a.ivs, a.moves) == (b.personality, b.ivs, b.moves)), "nothing else changes");
        assert!(on.iter().any(|m| m.size != AVERAGE), "with it they differ");
        assert!(on.iter().filter(|m| Class::of(m.size) == Class::Av).count() * 10 > on.len() * 7, "most are AV");
    }

    #[test]
    fn repel_expiry_original_script_reaches_message_and_end() {
        use crate::field::{Host, Step, Vm};
        let core = crate::core::Data::source();
        let data = crate::field::Data::source();
        let mut state = crate::core::State::new(&core, 42, 1234);
        state.events.var_set(0x4020, 1).unwrap();
        assert!(state.events.update_repel_counter(false, false).unwrap());
        let mut vm = Vm::start(&data, "EventScript_RepelWoreOff").unwrap();
        let mut message = false;
        let mut ended = false;
        for _ in 0..32 {
            match vm.run(&data, &core, &mut state, 128).unwrap() {
                Step::Host(Host::Message(address)) => {
                    assert!(data.text(address).unwrap().contains("REPEL"));
                    message = true;
                }
                Step::End => {
                    ended = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(message && ended);
        assert!(!state.events.update_repel_counter(false, false).unwrap());
    }

    /// REPEL: USE ANOTHER (the Modern rows), through the real script path: a REPEL wearing off with another of the kind in the bag runs the
    /// own script, which asks; YES uses one more and sets the steps again, NO leaves it; off in FireRed original (and with none left) the
    /// script is FireRed's own, which only says it wore off.
    #[test]
    pub(crate) fn repel_use_another_is_asked_under_modern_and_not_under_firered() {
        use crate::field::{Host, Step, Vm};
        use crate::choice_list::Request;
        let core = crate::core::Data::source();
        let data = crate::field::Data::source();
        let run = |label: &str, state: &mut crate::core::State, answer: u16| {
            let mut vm = Vm::start(&data, label).unwrap();
            let (mut texts, mut asked) = (Vec::new(), false);
            for _ in 0..64 {
                match vm.run(&data, &core, state, 128).unwrap() {
                    Step::End => break,
                    Step::Host(Host::Message(a)) => texts.push(data.text(a).unwrap().to_string()),
                    Step::Host(Host::Choice(Request::YesNo { .. })) => {
                        asked = true;
                        state.events.var_set(0x800D, answer).unwrap();
                    }
                    _ => {}
                }
            }
            (texts, asked)
        };
        for (name, steps, label) in [("ITEM_REPEL", 100, "OwnScene_RepelAgain_Repel"), ("ITEM_SUPER_REPEL", 200, "OwnScene_RepelAgain_Super"), ("ITEM_MAX_REPEL", 250, "OwnScene_RepelAgain_Max")] {
            let item = core.ids[name];
            let mut state = crate::core::State::new(&core, 42, 1234);
            let crate::core::State { bag, events, .. } = &mut state;
            assert!(bag.add(&core, events, item, 3));
            assert_eq!(crate::item_use::use_repel(&core, &mut state, item), Some(crate::item_use::RepelUse::Used { steps }));
            state.events.var_set(0x4020, 1).unwrap();
            assert!(state.events.update_repel_counter(false, false).unwrap());
            assert_eq!(crate::item_use::repel_again_script(&core, &state), Some(label), "{name}: asked under Modern");
            // YES: one more is used up and the steps are set again.
            let (texts, asked) = run(label, &mut state, 1);
            assert!(asked && texts[0].contains("REPEL") && texts[1].contains("Use another"), "{name}: {texts:?}");
            assert_eq!((state.events.var_get(0x4020), state.bag.has(&core, item, 2), state.bag.has(&core, item, 1)), (Ok(steps), false, true), "{name}: 3 - 1 - 1 = 1 left");
            // NO: nothing is used.
            state.events.var_set(0x4020, 0).unwrap();
            let (_, asked) = run(label, &mut state, 0);
            assert!(asked);
            assert_eq!((state.events.var_get(0x4020), state.bag.has(&core, item, 1)), (Ok(0), true), "{name}: NO uses nothing");
            // None left: FireRed's own script. Rule off: the same.
            assert!(state.bag.remove(&core, item, 1));
            assert_eq!(crate::item_use::repel_again_script(&core, &state), None, "{name}: none left");
            let crate::core::State { bag, events, .. } = &mut state;
            assert!(bag.add(&core, events, item, 1));
            state.rules = Some(crate::core::Rules { repel_again: Some(false), ..crate::core::Rules::modern() });
            assert_eq!(crate::item_use::repel_again_script(&core, &state), None, "{name}: the row OFF");
            state.rules = Some(crate::core::Rules::firered());
            assert_eq!(crate::item_use::repel_again_script(&core, &state), None, "{name}: FireRed original");
        }
    }

    #[test]
    fn imported_encounter_attributes_cover_cave_land_without_grass_behavior() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let cave = world.map("rock_tunnel_1f");
        assert!(
            cave.encounter_types
                .iter()
                .zip(&cave.behaviors)
                .any(|(&kind, &behavior)| kind == 1 && behavior != 2)
        );
        let route = world.map("route1");
        assert!(route.encounter_types.contains(&1));
        assert_eq!(route.encounter_type(crate::Cell(-1, -1)), 0);
        let mut broken = world.clone();
        broken.maps[0].encounter_types.pop();
        assert!(broken.validate().is_err());
    }

    #[test]
    fn regular_land_step_preserves_gates_repel_and_rng_separation() {
        let data = Data::source();
        let mut state = EncounterState::seeded(0);
        state.steps_since_encounter = 6;
        let mut calls = 0;
        assert!(
            data.land_step(
                "route1",
                &mut state,
                LandStep {
                    behavior: 2,
                    eligible_terrain: true,
                    ..Default::default()
                },
                || {
                    calls += 1;
                    99
                }
            )
            .is_none()
        );
        assert_eq!(state.rng_state, 0); // terrain gate uses main RNG only
        assert_eq!(calls, 1);
        // With stable terrain and seed zero, first private rate roll is zero.
        let step = LandStep {
            behavior: 2,
            eligible_terrain: true,
            repel_steps: 5,
            repel_lead_level: Some(100),
            ..Default::default()
        };
        assert!(data.land_step("route1", &mut state, step, || 0).is_none());
        assert_eq!(state.rng_state, 12345);
        assert_eq!(state.rate_buff, 0);
        assert_eq!(state.steps_since_encounter, 6);
        state.rng_state = 0;
        let result = data.land_step(
            "route1",
            &mut state,
            LandStep {
                repel_steps: 0,
                ..step
            },
            || 0,
        );
        assert!(result.is_some());
        assert_eq!(state.steps_since_encounter, 0);
    }

    /// PX-1: one shared table. Through the field's own land step: a slot that holds another kind in LeafGreen gives FireRed's or LeafGreen's by
    /// one more draw (Random() % 2) at that kind's own levels under both versions' Pokemon, and FireRed's alone (no more draw) under FireRed original.
    #[test]
    fn a_slot_holds_both_versions_pokemon_half_each_under_modern_and_firereds_alone_under_firered_original() {
        let mut data = Data::source();
        let lg = LeafGreenSlot { species: "Vulpix".into(), min_level: 20, max_level: 20 };
        {
            let slot = &mut data.encounters.get_mut("route1").unwrap().land.as_mut().unwrap().slots[0];
            slot.lg = Some(lg);
        }
        let own = data.encounters["route1"].land.as_ref().unwrap().slots[0].species.clone();
        let step = LandStep { behavior: 2, eligible_terrain: true, ..Default::default() };
        let go = |both: bool, draw: u32| {
            let mut state = EncounterState::seeded(0);
            state.steps_since_encounter = 6;
            let mut calls = 0;
            let got = data.land_step("route1", &mut state, LandStep { both, ..step }, || {
                calls += 1;
                draw
            });
            (got, calls)
        };
        // Draw 0: the first slot of the table; the coin 0 is LeafGreen's, with its own level 20.
        let (got, shared_calls) = go(true, 0);
        assert_eq!(got, Some(("Vulpix".to_string(), 20)));
        // Draw 1 lands on the first slot too; the coin 1 is FireRed's.
        let (got, _) = go(true, 1);
        assert_eq!(got.map(|(s, _)| s), Some(own.clone()));
        // FireRed original: FireRed's kind, and one draw fewer (no coin).
        let (got, plain_calls) = go(false, 0);
        assert_eq!(got.map(|(s, _)| s), Some(own));
        assert_eq!(shared_calls, plain_calls + 1);
    }

    /// PX-1: the importer's data holds LeafGreen's kinds beside FireRed's (the design's own list: BELLSPROUT, SANDSHREW, VULPIX, STARYU, SLOWPOKE,
    /// MAGMAR), a slot's rates and count are FireRed's, and FireRed original's table is the same as before.
    #[test]
    fn the_imported_tables_hold_leafgreens_kinds_beside_firereds() {
        let data = Data::source();
        let mut lg = std::collections::BTreeSet::new();
        for map in data.encounters.values() {
            for group in [&map.land, &map.water, &map.rock_smash].into_iter().flatten() {
                lg.extend(group.slots.iter().filter_map(|s| s.lg.as_ref()).map(|l| l.species.to_ascii_uppercase()));
            }
            lg.extend(map.fishing.iter().flat_map(|g| g.slots.iter()).filter_map(|s| s.lg.as_ref()).map(|l| l.species.to_ascii_uppercase()));
        }
        for name in ["BELLSPROUT", "SANDSHREW", "VULPIX", "STARYU", "SLOWPOKE", "MAGMAR", "PINSIR"] {
            assert!(lg.contains(name), "{name} is in a LeafGreen slot");
        }
    }

    /// RM-5: FireRed's invisible roll. After the rate test passed, the roamer on the map takes the encounter 1 time in 4 (the draw 0 here);
    /// a Repel whose lead is above its level 50 stops it whole; with no roamer on the map nothing changes.
    #[test]
    fn the_roamer_takes_one_encounter_in_four_and_a_repel_stops_it() {
        let data = Data::source();
        let step = LandStep { behavior: 2, eligible_terrain: true, roamer_level: Some(50), ..Default::default() };
        let go = |step: LandStep| {
            let mut state = EncounterState::seeded(0);
            state.steps_since_encounter = 6;
            let got = data.land_step("route1", &mut state, step, || 0);
            (got, state.roamer_hit, state.steps_since_encounter)
        };
        assert_eq!(go(step), (Some((String::new(), 50)), true, 0), "the roamer's encounter, its level 50, the step counter reset");
        let (got, hit, _) = go(LandStep { roamer_level: None, ..step });
        assert!(got.is_some_and(|(species, _)| !species.is_empty()) && !hit, "no roamer here: the map's own Pokemon");
        let (got, hit, _) = go(LandStep { repel_steps: 5, repel_lead_level: Some(51), ..step });
        assert!(got.is_none() && !hit, "a Repel above level 50 stops the roamer");
        let (got, hit, _) = go(LandStep { repel_steps: 5, repel_lead_level: Some(50), ..step });
        assert!(got.is_some() && hit, "a Repel at its level does not");
    }

    #[test]
    fn cooldown_stops_consuming_random_after_required_steps() {
        let mut state = EncounterState::seeded(0);
        let mut calls = 0;
        let mut rng = || {
            calls += 1;
            99
        };
        assert!(!state.cooldown_allows(None, Default::default(), &mut rng));
        for _ in 0..6 {
            assert!(!state.cooldown_allows(Some(21), Default::default(), &mut rng));
        }
        assert!(state.cooldown_allows(Some(21), Default::default(), &mut rng));
        assert_eq!(calls, 6);
        state.failed_rate(21, 0);
        assert_eq!(state.rate_buff, 21);
        state.failed_rate(21, 1);
        assert_eq!(state.rate_buff, 0);
        state.reset_modifiers();
        assert_eq!(state.steps_since_encounter, 0);
    }

    #[test]
    fn encounter_rate_rng_is_private_and_advances_even_at_zero_threshold() {
        let mut state = EncounterState::seeded(0);
        assert!(!state.rate_roll(0));
        assert_eq!(state.rng_state, 12345);
        assert!(state.rate_roll(1600));
        assert_eq!(state.rng_state, 3554416254);
    }

    #[test]
    fn fixed_level_still_consumes_random_and_reversed_bounds_are_supported() {
        let mut calls = 0;
        let mut rng = || {
            calls += 1;
            7
        };
        let mut slot = WildSlot {
            species: "Pidgey".into(),
            min_level: 5,
            max_level: 5,
            lg: None,
        };
        assert_eq!(choose_level(&slot, &mut rng), 5);
        slot.min_level = 8;
        slot.max_level = 4;
        assert_eq!(choose_level(&slot, &mut rng), 6);
        assert_eq!(calls, 2);
    }

    #[test]
    fn rate_modifiers_preserve_source_integer_order_and_cap() {
        let modifiers = RateModifiers {
            cycling: true,
            rate_buff: 21,
            flute: 1,
            cleanse_tag: true,
            ability: 1,
        };
        // 336 -> 268 -> 269 -> 403 -> 268 -> 134.
        assert_eq!(modifiers.threshold(21, false), 134);
        assert_eq!(modifiers.threshold(21, true), 268);
        assert_eq!(
            RateModifiers {
                ability: 2,
                ..Default::default()
            }
            .threshold(80, false),
            1600
        );
    }

    #[test]
    fn whats_here_sums_the_slots_per_kind() {
        let data = Data::source();
        let route1 = whats_here(data.encounters["route1"].land.as_ref().unwrap());
        assert_eq!(route1.iter().map(|h| h.percent as u32).sum::<u32>(), 100);
        assert!(route1.iter().all(|h| h.min_level <= h.max_level));
        let names: Vec<&str> = route1.iter().map(|h| h.species.as_str()).collect();
        assert!(names.contains(&"Pidgey") && names.contains(&"Rattata"), "{names:?}");
        for map in ["route22", "viridian_forest", "mt_moon_1f"] {
            let here = whats_here(data.encounters[map].land.as_ref().unwrap());
            assert_eq!(here.iter().map(|h| h.percent as u32).sum::<u32>(), 100, "{map}");
            assert!(here.windows(2).all(|w| w[0].percent >= w[1].percent), "{map} sorted");
        }
    }

    #[test]
    fn encounter_tables_load_and_route1_has_land_encounters() {
        let data = Data::source();
        assert!(data.encounters.len() >= 100);
        let route1 = data.encounters.get("route1").expect("route1 encounters");
        let land = route1.land.as_ref().expect("route1 land mons");
        assert_eq!(land.rate, 21);
        assert_eq!(land.slots.len(), 12);
        for slot in &land.slots {
            assert!(["Pidgey", "Rattata"].contains(&slot.species.as_str()));
            assert!(slot.min_level >= 2 && slot.max_level <= 5);
        }
    }

    /// 0.23.0: the wild tables of the Sevii Islands (One to Seven Island's 58 maps with tables) are found by the maps' FireRed names
    /// (fishing::table_key, the one rule every wild lookup uses), the ALTERING CAVE keeps FireRed's first header (ZUBAT, the variable at
    /// 0), the Tanoby chambers stay locked until their flag, and every kind in them is in the game's own Pokemon data (the first kinds
    /// past number 151 in the wild: 28 of them, none has a Let's Go model or battle picture yet; nothing here invents one).
    #[test]
    fn the_sevii_tables_are_found_by_name_and_their_kinds_are_in_the_game() {
        let (data, core) = (Data::source(), crate::core::Data::source());
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let sevii = |k: &str| ["one_island", "two_island", "three_island", "four_island", "five_island", "six_island", "seven_island", "mt_ember"].iter().any(|p| k.starts_with(p));
        let keys: Vec<&String> = data.encounters.keys().filter(|k| sevii(k.as_str())).collect();
        assert_eq!(keys.len(), 58);
        let mut past_151 = std::collections::BTreeSet::new();
        for key in keys {
            assert!(world.maps.iter().any(|m| &crate::fishing::table_key(&world, &m.id) == key), "{key} has no map in the world");
            let e = &data.encounters[key];
            let mut slots: Vec<&WildSlot> = Vec::new();
            for table in std::iter::once(e).chain(e.variants.iter().flat_map(|v| v.tables.iter())) {
                for group in [table.land.as_ref(), table.water.as_ref(), table.rock_smash.as_ref()].into_iter().flatten() {
                    slots.extend(&group.slots);
                }
                if let Some(f) = &table.fishing {
                    slots.extend(&f.slots);
                }
            }
            for slot in slots {
                let id = core.ids.get(&format!("SPECIES_{}", slot.species.to_uppercase())).unwrap_or_else(|| panic!("{key}: {} is not in the game's data", slot.species));
                assert!(core.species.contains_key(id), "{key}: {} has no data", slot.species);
                if *id > 151 {
                    past_151.insert(slot.species.clone());
                }
            }
        }
        assert_eq!(past_151.len(), 28, "{past_151:?}");
        let altering = &data.encounters["six_island_altering_cave"];
        assert!(altering.land.as_ref().unwrap().slots.iter().all(|s| s.species == "Zubat"));
        assert_eq!(altering.variants.as_ref().unwrap().tables.len(), 9);
        let chamber = "seven_island_tanoby_ruins_dilford_chamber";
        assert!(data.locked(chamber, |_| false) && !data.locked(chamber, |f| f == FLAG_SYS_UNLOCKED_TANOBY_RUINS) && !data.locked("route1", |_| false));
    }

    /// RockSmashWildEncounter: a smashed rock tries the map's rock smash table once, at the table's own rate (a rate of 50 is 800 of
    /// 1600), choosing one of its five slots (60 30 5 4 1) and a level of the slot's range; a map with no table gives nothing, and the
    /// Repel keeps out a Pokemon below the lead's level.
    #[test]
    fn a_smashed_rock_rolls_the_maps_rock_smash_table_at_its_rate() {
        let data = Data::source();
        let table = data.encounters["cerulean_cave_1f"].rock_smash.as_ref().expect("Cerulean Cave has rocks to smash");
        assert_eq!(table.rate, 50);
        let mut state = EncounterState::seeded(1234);
        let mut main = 7u32;
        let mut draw = || {
            main = main.wrapping_mul(1664525).wrapping_add(1013904223);
            main >> 8
        };
        let step = LandStep::default();
        assert!(data.rock_smash_step("route1", &mut state, step, &mut draw).is_none(), "no table, no encounter");
        let (mut hits, mut counts) = (0u32, std::collections::BTreeMap::<String, u32>::new());
        for _ in 0..4000 {
            if let Some((species, level)) = data.rock_smash_step("cerulean_cave_1f", &mut state, step, &mut draw) {
                let slot = table.slots.iter().find(|s| s.species == species && (s.min_level..=s.max_level).contains(&level));
                assert!(slot.is_some(), "{species} at {level} is not in the table");
                hits += 1;
                *counts.entry(species).or_default() += 1;
            }
        }
        assert!((1800..2200).contains(&hits), "about half of the smashes meet something: {hits}");
        // The slots' odds: Geodude holds slots 0, 3 and 4 (60 + 4 + 1 percent), Graveler 1 and 2 (30 + 5).
        let (geodude, graveler) = (counts["Geodude"], counts["Graveler"]);
        assert!(geodude > graveler * 3 / 2 && graveler > 0, "{counts:?}");
        // Repel with a lead above the table's levels: nothing meets him.
        let repel = LandStep { repel_steps: 50, repel_lead_level: Some(100), ..step };
        assert!((0..500).all(|_| data.rock_smash_step("cerulean_cave_1f", &mut state, repel, &mut draw).is_none()));
    }

    #[test]
    fn roll_land_respects_encounter_chance() {
        let data = Data::source();
        // High roll (>= 21 * 16 = 336) should not trigger encounter
        let no_enc = data.roll_land("route1", || 500);
        assert!(no_enc.is_none());

        // Low roll (< 336) should trigger encounter with valid species and level
        let enc = data.roll_land("route1", || 10);
        assert!(enc.is_some());
        let (species, level) = enc.unwrap();
        assert!(["Pidgey", "Rattata"].contains(&species.as_str()));
        assert!(level >= 2 && level <= 5);
    }

    /// BL-3254: for every map and every kind of table, the game holds FireRed's own, read from the decomp's file as
    /// wild_encounter.c does: the file has an entry per version where they differ (base_label ends _FireRed or _LeafGreen,
    /// the template wraps each in #ifdef), a FireRed build has no _LeafGreen entry, and GetCurrentMapWildMonHeaderId takes the
    /// first header of the map. Kinds, levels, rates, and the fishing table's rods, map by map.
    #[test]
    fn every_map_holds_firered_s_own_wild_tables() {
        let text = std::fs::read_to_string("reference/pokefirered/src/data/wild_encounters.json").expect("the decomp's wild table file");
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let group = &file["wild_encounter_groups"][0];
        // The decomp's own species names, as the data spells them (NIDORAN_F -> Nidoran_F).
        let name = |s: &str| {
            let mut out = String::new();
            let mut start = true;
            for c in s.trim_start_matches("SPECIES_").chars() {
                out.extend(if start { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() });
                start = !c.is_alphabetic();
            }
            out
        };
        let slots = |g: &serde_json::Value| -> Vec<(String, u64, u64)> {
            g["mons"].as_array().unwrap().iter().map(|m| (name(m["species"].as_str().unwrap()), m["min_level"].as_u64().unwrap(), m["max_level"].as_u64().unwrap())).collect()
        };
        let have = |g: &WildGroup| -> Vec<(String, u64, u64)> { g.slots.iter().map(|s| (s.species.clone(), u64::from(s.min_level), u64::from(s.max_level))).collect() };
        let mut first: HashMap<String, &serde_json::Value> = HashMap::new();
        for e in group["encounters"].as_array().unwrap() {
            if e["base_label"].as_str().unwrap().contains("LeafGreen") {
                continue;
            }
            first.entry(e["map"].as_str().unwrap().trim_start_matches("MAP_").to_lowercase()).or_insert(e);
        }
        // The C's own numbers: 264 headers in the file, 132 for each version (the template wraps each in its #ifdef), so a
        // FireRed build has 132; they stand on 124 maps, the ALTERING CAVE holding 9 of them (variants picked by its variable),
        // and the 7 TANOBY chambers give none until a flag.
        let entries = group["encounters"].as_array().unwrap();
        let with = |s: &str| entries.iter().filter(|e| e["base_label"].as_str().unwrap().ends_with(s)).count();
        assert_eq!((entries.len(), with("_FireRed"), with("_LeafGreen")), (264, 132, 132), "the pinned file's headers");
        let mut per_map: HashMap<String, usize> = HashMap::new();
        for e in entries.iter().filter(|e| !e["base_label"].as_str().unwrap().contains("LeafGreen")) {
            *per_map.entry(e["map"].as_str().unwrap().to_lowercase()).or_default() += 1;
        }
        let several: Vec<_> = per_map.iter().filter(|(_, n)| **n > 1).collect();
        assert_eq!(several, vec![(&"map_six_island_altering_cave".to_string(), &9)], "a map with more than one FireRed header that is not on the list");
        assert_eq!(per_map.len(), 124);
        let data = Data::source();
        let has_tables = |e: &serde_json::Value| ["land_mons", "water_mons", "rock_smash_mons", "fishing_mons"].iter().any(|k| e.get(*k).is_some_and(|v| !v.is_null()));
        first.retain(|_, e| has_tables(e));
        assert_eq!(data.encounters.len(), first.len(), "a map with tables, none left out and none added");
        let rate_field = |kind: &str| group["fields"].as_array().unwrap().iter().find(|f| f["type"] == kind).unwrap()["encounter_rates"].clone();
        let mut tables = 0;
        for (map, e) in &first {
            let got = &data.encounters[map];
            for (kind, key, g) in [("land_mons", "land", &got.land), ("water_mons", "water", &got.water), ("rock_smash_mons", "rock_smash", &got.rock_smash)] {
                match (e.get(kind).filter(|v| !v.is_null()), g) {
                    (Some(want), Some(g)) => {
                        tables += 1;
                        assert_eq!(u64::from(g.rate), want["encounter_rate"].as_u64().unwrap(), "{map} {key} rate");
                        assert_eq!(have(g), slots(want), "{map} {key}");
                    }
                    (None, None) => {}
                    (w, g) => panic!("{map} {key}: the decomp has {} and the game {}", w.is_some(), g.is_some()),
                }
            }
            match (e.get("fishing_mons").filter(|v| !v.is_null()), &got.fishing) {
                (Some(want), Some(f)) => {
                    tables += 1;
                    assert_eq!(u64::from(f.rate), want["encounter_rate"].as_u64().unwrap(), "{map} fishing rate");
                    let wanted = slots(want);
                    assert_eq!(f.slots.iter().map(|s| (s.species.clone(), u64::from(s.min_level), u64::from(s.max_level))).collect::<Vec<_>>(), wanted, "{map} fishing");
                    let chances = rate_field("fishing_mons");
                    let groups = group["fields"].as_array().unwrap().iter().find(|f| f["type"] == "fishing_mons").unwrap()["groups"].clone();
                    assert_eq!(f.rods.len(), 3, "old, good and super");
                    for (rod, idx) in groups.as_object().unwrap() {
                        let idx: Vec<usize> = idx.as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as usize).collect();
                        assert_eq!(f.rods[rod].slots, idx, "{map} {rod} slots");
                        assert_eq!(f.rods[rod].chances, idx.iter().map(|&i| chances[i].as_u64().unwrap() as u8).collect::<Vec<_>>(), "{map} {rod} chances");
                    }
                }
                (None, None) => {}
                (w, g) => panic!("{map} fishing: the decomp has {} and the game {}", w.is_some(), g.is_some()),
            }
        }
        assert_eq!(tables, 219, "the tables of the 124 maps' first FireRed headers: land, water, rock smash, fishing");
        // The expected, listed gap: the ALTERING CAVE's other eight headers (132 headers = 124 maps + 8) are held as variants.
        let cave = &data.encounters["six_island_altering_cave"];
        let v = cave.variants.as_ref().expect("the nine variants");
        assert_eq!((v.picked_by.as_str(), v.tables.len()), ("VAR_ALTERING_CAVE_WILD_SET", 9));
        let nine: Vec<_> = entries.iter().filter(|e| e["map"] == "MAP_SIX_ISLAND_ALTERING_CAVE" && !e["base_label"].as_str().unwrap().contains("LeafGreen")).collect();
        for (i, e) in nine.iter().enumerate() {
            assert_eq!(have(v.tables[i].land.as_ref().unwrap()), slots(&e["land_mons"]), "variant {i}");
        }
        assert_eq!(first.len() + v.tables.len() - 1, 132, "124 maps and the 8 variants are the 132 headers");
        // The TANOBY chambers: a header only after FLAG_SYS_UNLOCKED_TANOBY_RUINS.
        let gated: Vec<_> = data.encounters.iter().filter(|(_, e)| e.gated_by.is_some()).map(|(m, _)| m.clone()).collect();
        assert_eq!(gated.len(), 7, "{gated:?}");
        assert!(gated.iter().all(|m| m.starts_with("seven_island_tanoby_ruins_") && data.encounters[m].gated_by.as_deref() == Some("FLAG_SYS_UNLOCKED_TANOBY_RUINS")));
    }

    /// BL-3254: five places where FireRed and LeafGreen differ, as the game holds them (FireRed's), read from the decomp
    /// by hand: LeafGreen's Pokemon are not there.
    #[test]
    fn firered_s_wild_kinds_where_leafgreen_differs() {
        let data = Data::source();
        let land = |m: &str, i: usize| data.encounters[m].land.as_ref().unwrap().slots[i].species.clone();
        assert_eq!(land("route24", 3), "Oddish", "LeafGreen has Bellsprout");
        assert_eq!(land("route5", 2), "Oddish", "LeafGreen has Bellsprout");
        assert_eq!(land("route4", 2), "Ekans", "LeafGreen has Sandshrew");
        assert_eq!(land("route11", 0), "Ekans", "LeafGreen has Sandshrew");
        assert_eq!(land("viridian_forest", 6), "Metapod", "LeafGreen has Kakuna");
        assert_eq!(data.encounters["route6"].water.as_ref().unwrap().slots[0].species, "Psyduck", "LeafGreen has Slowpoke");
        // The fishing tables are kept, with each rod's slots and chances (nothing reads them yet: no rod is in the game).
        let f = data.encounters["route22"].fishing.as_ref().unwrap();
        assert_eq!((f.rate, f.slots.len()), (20, 10));
        assert_eq!((f.rods["old_rod"].slots.clone(), f.rods["old_rod"].chances.clone()), (vec![0, 1], vec![70, 30]));
        assert_eq!(f.rods["super_rod"].chances, vec![40, 40, 15, 4, 1]);
        // The learnsets read FireRed's side too: Deoxys's 40 is ZAP CANNON (LeafGreen's is RECOVER), and Dugtrio has one
        // SCRATCH and one SAND-ATTACK at 1 (the raw text had both sides' lines).
        let core = crate::core::Data::source();
        let moves = |kind: &str| core.species[&core.id(&format!("SPECIES_{kind}")).unwrap()].learnset.clone();
        let (zap, scratch) = (core.id("MOVE_ZAP_CANNON").unwrap(), core.id("MOVE_SCRATCH").unwrap());
        assert!(moves("DEOXYS").contains(&[40, zap]));
        assert_eq!(moves("DUGTRIO").iter().filter(|m| m[1] == scratch).count(), 1);
    }

    /// D-1507: the meadow's list, FireRed's Safari levels and rate, none of its rare or water kinds.
    #[test]
    fn the_safari_meadow_has_its_own_wild_list() {
        let mut data = Data::source();
        let before = data.encounters.len();
        data.add_safari_meadow();
        assert_eq!(data.encounters.len(), before + 1);
        let list = data.encounters["safari_meadow"].chosen(0);
        let land = list.land.as_ref().expect("a land list");
        assert_eq!((land.rate, land.slots.len(), list.water.is_none()), (21, 12, true));
        let names: Vec<&str> = land.slots.iter().map(|s| s.species.as_str()).collect();
        assert!(["Scyther", "Pinsir", "Chansey", "Kangaskhan", "Tauros", "Dratini"].iter().all(|r| !names.contains(r)), "{names:?}");
    }
}
