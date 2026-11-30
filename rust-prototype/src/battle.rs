//! Bounded native port of the opening rival battle. Original AI script data is
//! executed directly; unsupported state/opcodes are errors, never fallback AI.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Deserialize)]
pub struct Species {
    pub name: String,
    pub base: [u16; 6],
    #[serde(default)]
    pub types: [u8; 2],
    #[serde(default)]
    pub abilities: [u8; 2],
    pub moves: Vec<String>,
    pub exp_yield: u32,
    pub ev_yield: [u16; 6],
    /// The kind's growth curve (gExperienceTables index), from the core data.
    #[serde(default)]
    pub growth: usize,
}
#[derive(Clone, Deserialize)]
pub struct Move {
    pub power: u16,
    pub accuracy: u16,
    pub pp: u8,
    pub effect: String,
    #[serde(default)]
    pub move_type: u8,
    #[serde(default)]
    pub secondary_chance: u8,
    /// The move's category under the physical / special split (BL-2989 G2), from `CATEGORIES`.
    #[serde(skip)]
    pub category: Option<Category>,
}

/// A move's category under the physical / special split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Physical,
    Special,
    Status,
}

/// D-111: the category of the 52 released moves (and STRUGGLE), listed by hand by the planning session, 2026-11-29.
/// Since MB-1 (D-303) the game reads Modern's table instead (`category`); this list is only a test that the two
/// agree (`d111_rows_equal_the_modern_table`).
#[cfg(test)]
const CATEGORIES: [(&str, Category); 53] = {
    use Category::*;
    [
        ("MOVE_AERIAL_ACE", Physical), ("MOVE_BIND", Physical), ("MOVE_CONSTRICT", Physical), ("MOVE_HORN_ATTACK", Physical),
        ("MOVE_KARATE_CHOP", Physical), ("MOVE_LEECH_LIFE", Physical), ("MOVE_LOW_KICK", Physical), ("MOVE_PECK", Physical),
        ("MOVE_POISON_STING", Physical), ("MOVE_POUND", Physical), ("MOVE_QUICK_ATTACK", Physical), ("MOVE_RAPID_SPIN", Physical),
        ("MOVE_RAZOR_LEAF", Physical), ("MOVE_ROCK_THROW", Physical), ("MOVE_ROCK_TOMB", Physical), ("MOVE_SCRATCH", Physical),
        ("MOVE_SLAM", Physical), ("MOVE_SLASH", Physical), ("MOVE_TACKLE", Physical), ("MOVE_VINE_WHIP", Physical),
        ("MOVE_WING_ATTACK", Physical), ("MOVE_WRAP", Physical),
        // STRUGGLE, which either side uses when no move can be (BL-3091); PHYSICAL in the newest games' data.
        ("MOVE_STRUGGLE", Physical),
        ("MOVE_ABSORB", Special), ("MOVE_BUBBLE", Special), ("MOVE_BUBBLE_BEAM", Special), ("MOVE_CONFUSION", Special),
        ("MOVE_EMBER", Special), ("MOVE_GUST", Special), ("MOVE_SWIFT", Special), ("MOVE_THUNDER_SHOCK", Special),
        ("MOVE_WATER_GUN", Special),
        ("MOVE_DEFENSE_CURL", Status), ("MOVE_GROWL", Status), ("MOVE_HARDEN", Status), ("MOVE_KINESIS", Status),
        ("MOVE_LEECH_SEED", Status), ("MOVE_LEER", Status), ("MOVE_POISON_POWDER", Status), ("MOVE_RECOVER", Status),
        ("MOVE_SAND_ATTACK", Status), ("MOVE_SING", Status), ("MOVE_SLEEP_POWDER", Status), ("MOVE_SMOKESCREEN", Status),
        ("MOVE_SPORE", Status), ("MOVE_STRING_SHOT", Status), ("MOVE_STUN_SPORE", Status), ("MOVE_SUPERSONIC", Status),
        ("MOVE_TAIL_WHIP", Status), ("MOVE_TELEPORT", Status), ("MOVE_THUNDER_WAVE", Status), ("MOVE_WATER_SPORT", Status),
        ("MOVE_WITHDRAW", Status),
    ]
};

/// MOVE_STRUGGLE (BL-3091).
pub const STRUGGLE: &str = "MOVE_STRUGGLE";

/// Modern's table (data/modern.json: tools/import_modern.py from Showdown's pinned data, D-231/D-233), compiled in:
/// each FireRed move's power, accuracy (null: it never misses), PP, type (FireRed's numbers), category and
/// priority by FireRed's constant name; each kind's base stats in FireRed's order (HP, ATTACK, DEFENSE, SPEED,
/// SP. ATK, SP. DEF) by SPECIES_ name.
pub fn modern_table() -> &'static serde_json::Value {
    static TABLE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../data/modern.json")).expect("Generated Modern data"))
}

/// MA-2's rows (data/modern-class-a.json, made with modern.json by tools/import_modern.py): the added moves that
/// are one of FireRed's effects with numbers, as rows of FireRed's move table, compiled in. Modern only (MM-1):
/// only BattleData::with_modern_numbers reads them.
pub fn modern_class_a() -> &'static serde_json::Value {
    static TABLE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../data/modern-class-a.json")).expect("Generated Modern Class A rows"))
}

/// A move's numbers in Modern's table, as FireRed holds them: (power, accuracy, PP, type, priority). Showdown's
/// "never misses" (accuracy null) is FireRed's accuracy 0, which the accuracy check passes without a draw
/// (accuracy_roll_with). The type is None for a row whose type has no number yet (FAIRY's placeholder -1: CHARM,
/// SWEET KISS, MOONLIGHT, D-308 1): the move keeps the type it has until MB-7 gives FAIRY its number. None for a
/// move the table lacks.
pub fn modern_numbers(id: &str) -> Option<(u16, u16, u8, Option<u8>, i32)> {
    numbers_of(modern_table()["moves"].get(id)?)
}

/// `modern_numbers` of one row of the table.
fn numbers_of(m: &serde_json::Value) -> Option<(u16, u16, u8, Option<u8>, i32)> {
    Some((
        m["power"].as_u64()? as u16,
        m["accuracy"].as_u64().unwrap_or(0) as u16,
        m["pp"].as_u64()? as u8,
        m["type"].as_u64().map(|t| t as u8),
        m["priority"].as_i64()? as i32,
    ))
}

/// A kind's newest types in Modern's table, by its battle name (MB-7: CLEFAIRY FAIRY, ...); one type twice.
pub fn modern_kind_types(name: &str) -> Option<[u8; 2]> {
    let t = modern_table()["species"].get(format!("SPECIES_{}", name.to_ascii_uppercase()))?["types"].as_array()?;
    Some([t.first()?.as_u64()? as u8, t.get(1)?.as_u64()? as u8])
}

/// A kind's base stats in Modern's table, by its battle name (`Bulbasaur`): FireRed's order.
pub fn modern_base(name: &str) -> Option<[u16; 6]> {
    let stats = modern_table()["species"].get(format!("SPECIES_{}", name.to_ascii_uppercase()))?["base_stats"].as_array()?;
    let mut out = [0u16; 6];
    for (o, s) in out.iter_mut().zip(stats) {
        *o = s.as_u64()? as u16;
    }
    (stats.len() == 6).then_some(out)
}

/// FireRed's type constants by number (type_value's inverse for 0 to 17), and Modern's FAIRY as 18 (MB-7).
pub const TYPE_NAMES: [&str; 19] = [
    "TYPE_NORMAL", "TYPE_FIGHTING", "TYPE_FLYING", "TYPE_POISON", "TYPE_GROUND", "TYPE_ROCK", "TYPE_BUG", "TYPE_GHOST",
    "TYPE_STEEL", "TYPE_MYSTERY", "TYPE_FIRE", "TYPE_WATER", "TYPE_GRASS", "TYPE_ELECTRIC", "TYPE_PSYCHIC", "TYPE_ICE",
    "TYPE_DRAGON", "TYPE_DARK", "TYPE_FAIRY",
];

/// Every move's category in Modern's table, by FireRed's constant name. One source for the split (D-303 MB-1
/// ruling).
fn modern_categories() -> &'static HashMap<String, Category> {
    static TABLE: std::sync::OnceLock<HashMap<String, Category>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = HashMap::new();
        // FireRed's moves, then the added ones (MA-2: a Class A row is played under the split by its category).
        let added = modern_table()["added_moves"].as_object().into_iter().flatten();
        for (id, mv) in modern_table()["moves"].as_object().expect("Modern moves").iter().chain(added) {
            let category = match mv["category"].as_str() {
                Some("Physical") => Category::Physical,
                Some("Special") => Category::Special,
                Some("Status") => Category::Status,
                _ => continue,
            };
            out.insert(id.clone(), category);
        }
        out
    })
}

/// A move's category under the split (BL-2989 G2), from Modern's table: None for a move the table lacks, which
/// the engine's path stops on by name (D-223).
pub fn category(id: &str) -> Option<Category> {
    modern_categories().get(id).copied()
}

/// Whether a damaging move uses Attack and Defense: by the move's category with the split (Modern), by
/// its type as in FireRed without it.
pub fn is_physical(split: bool, mv: &Move) -> bool {
    if split { mv.category == Some(Category::Physical) } else { mv.move_type < 9 }
}
#[derive(Clone, Deserialize)]
pub struct Data {
    pub revision: String,
    pub species: Vec<Species>,
    pub moves: HashMap<String, Move>,
    pub labels: HashMap<String, usize>,
    pub instructions: Vec<(String, Vec<String>)>,
    pub natures: Vec<[i16; 5]>,
    pub rival_personality: u32,
    pub ai_roots: Vec<String>,
    pub experience: Vec<u32>,
    /// FireRed's six growth curves (experience needed per level), from the core data.
    #[serde(default)]
    pub growth_tables: Vec<Vec<u32>>,
    /// MOVE_STRUGGLE from the core data (gBattleMoves): not a move any Pokemon learns, so not among `moves`.
    #[serde(skip)]
    pub struggle: Option<Move>,
    /// Modern's numbers, types and base stats (with_modern_numbers): a battle on this data is under the Modern
    /// rules (E-2, D-308 point 2).
    #[serde(skip)]
    pub modern_numbers: bool,
}
impl Data {
    pub fn source() -> Self {
        let mut data: Self = serde_json::from_str(include_str!("../data/battle.json"))
            .expect("Imported battle data");
        for (id, mv) in &mut data.moves {
            mv.category = category(id);
        }
        let core = crate::core::Data::source();
        for species in &mut data.species {
            let symbol = format!("SPECIES_{}", species.name.to_ascii_uppercase());
            if let Some(info) = core.ids.get(&symbol).and_then(|id| core.species.get(id)) {
                species.abilities = info.abilities;
                species.growth = info.growth;
                if let Some(raw) = info.fields.get("types") {
                    let values: Vec<u8> = raw
                        .trim_matches(|c: char| c == '{' || c == '}' || c.is_whitespace())
                        .split(',')
                        .filter_map(|value| value.trim().parse().ok())
                        .collect();
                    if values.len() == 2 {
                        species.types = [values[0], values[1]];
                    }
                }
            }
        }
        data.growth_tables = core.experience.clone();
        for (name, mv) in &mut data.moves {
            if let Some(value) = core
                .ids
                .get(name)
                .and_then(|id| core.moves.get(id))
                .and_then(|info| info.fields.get("type"))
                .and_then(|value| value.parse().ok())
            {
                mv.move_type = value;
            }
            if let Some(value) = core
                .ids
                .get(name)
                .and_then(|id| core.moves.get(id))
                .and_then(|info| info.fields.get("secondaryEffectChance"))
                .and_then(|value| value.parse().ok())
            {
                mv.secondary_chance = value;
            }
        }
        data.struggle = core.ids.get(STRUGGLE).and_then(|id| core.moves.get(id)).map(|info| {
            let number = |k: &str| info.fields.get(k).and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
            Move {
                power: number("power"),
                accuracy: number("accuracy"),
                pp: number("pp") as u8,
                effect: info.fields.get("effect").cloned().unwrap_or_default(),
                move_type: number("type") as u8,
                secondary_chance: number("secondaryEffectChance") as u8,
                category: category(STRUGGLE),
            }
        });
        data
    }
    /// MB-2 (D-303, EM-13a): this data with Modern's numbers, the switch for Modern's table at the point where the
    /// battle takes its numbers: each move's power, accuracy, PP and type (STRUGGLE's too), each kind's base stats.
    /// Err names a move or kind the table lacks.
    pub fn with_modern_numbers(&self) -> Result<Self, String> {
        let mut out = self.clone();
        let set = |id: &str, mv: &mut Move| -> Result<(), String> {
            let (power, accuracy, pp, move_type, _) = modern_numbers(id).ok_or_else(|| format!("{id}: not in Modern's table"))?;
            // A move whose power its effect works out (RETURN, FRUSTRATION, MAGNITUDE, PRESENT...): Modern's table
            // gives 0 (Showdown computes it too), so the move keeps FireRed's (MB-8).
            let power = if power == 0 && mv.power != 0 { mv.power } else { power };
            (mv.power, mv.accuracy, mv.pp) = (power, accuracy, pp);
            if let Some(move_type) = move_type {
                mv.move_type = move_type;
            }
            Ok(())
        };
        // MOVE_NONE keeps its zeros, as in BattleData::with_modern_numbers.
        for (id, mv) in out.moves.iter_mut().filter(|(id, _)| *id != "MOVE_NONE") {
            set(id, mv)?;
        }
        if let Some(mv) = &mut out.struggle {
            set(STRUGGLE, mv)?;
        }
        for species in &mut out.species {
            species.base = modern_base(&species.name).ok_or_else(|| format!("{}: not in Modern's table", species.name))?;
            // MB-7: the kind's newest types.
            species.types = modern_kind_types(&species.name).ok_or_else(|| format!("{}: no types in Modern's table", species.name))?;
        }
        out.modern_numbers = true;
        Ok(out)
    }
    /// A move of today's battles by its id, STRUGGLE among them.
    pub fn move_data(&self, id: &str) -> Option<Move> {
        if id == STRUGGLE {
            return self.struggle.clone();
        }
        // A move outside today's battles (the new engine's to play): its data from the engine's.
        self.moves.get(id).cloned().or_else(|| crate::engine::active().and_then(|all| crate::engine::move_of(all, id).ok()))
    }
}
/// A move's id in the core data by its name (MOVE_...), for the write-back of a sketched move (Mon::sync_to_pokemon has
/// no core data at hand); made once from the core data's ids.
fn core_move_id(name: &str) -> Option<u16> {
    static IDS: std::sync::OnceLock<HashMap<String, u16>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| crate::core::Data::source().ids.into_iter().filter(|(k, _)| k.starts_with("MOVE_")).collect()).get(name).copied()
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Rng {
    pub state: u32,
    pub calls: u32,
}
impl Rng {
    /// src/random.c: ISO_RANDOMIZE1; wrapping is GBA unsigned arithmetic.
    pub fn next(&mut self) -> u16 {
        // MA-0 (D-301): while a comparison case is told (development only), a roll without a name stops the case.
        // Unset, this is the one extra branch and the numbers are FireRed's.
        if TELLING.with(std::cell::Cell::get) {
            TELLER.with(|t| {
                let mut t = t.borrow_mut();
                if t.unnamed.is_none() {
                    t.unnamed = Some(format!("an engine roll with no name (call {} of this battle)", self.calls + 1));
                }
            });
        }
        self.state = self.state.wrapping_mul(1103515245).wrapping_add(24691);
        self.calls += 1;
        (self.state >> 16) as u16
    }
    /// A roll with a name (MA-0, design BATTLE-modern-added-moves.md section 3, harness CASES.md): FireRed's draw, the
    /// same as `next`, unless a comparison case is told; then the case's value for `name`, turned by `answer` into the
    /// number this place compares (a hit's roll that hits, the damage roll's 0 to 15, ...). A name the case does not fix
    /// stops the case. The generator still moves on, as FireRed's would.
    pub fn told(&mut self, name: &str, answer: impl FnOnce(&serde_json::Value) -> u16) -> u16 {
        if !TELLING.with(std::cell::Cell::get) {
            return self.next();
        }
        TELLING.with(|t| t.set(false));
        let drawn = self.next();
        TELLING.with(|t| t.set(true));
        TELLER.with(|t| {
            let mut t = t.borrow_mut();
            match t.rolls.get(name).cloned() {
                Some(v) => {
                    t.used.push(name.to_owned());
                    answer(&v)
                }
                None => {
                    if t.unnamed.is_none() {
                        t.unnamed = Some(format!("roll \"{name}\" not fixed by the case"));
                    }
                    drawn
                }
            }
        })
    }
}

/// A comparison case's rolls by name (MA-0), and what happened to them: the names used, the first roll that was not
/// fixed (which stops the case).
#[derive(Default)]
pub struct Teller {
    pub rolls: serde_json::Map<String, serde_json::Value>,
    pub used: Vec<String>,
    pub unnamed: Option<String>,
}
thread_local! {
    static TELLING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub static TELLER: std::cell::RefCell<Teller> = std::cell::RefCell::new(Teller::default());
}
/// Starts telling a turn's rolls (MA-0); `untell` stops it. Development only.
pub fn tell(rolls: serde_json::Map<String, serde_json::Value>) {
    TELLER.with(|t| *t.borrow_mut() = Teller { rolls, ..Teller::default() });
    TELLING.with(|t| t.set(true));
}
pub fn untell() -> Teller {
    TELLING.with(|t| t.set(false));
    TELLER.with(|t| std::mem::take(&mut *t.borrow_mut()))
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct CatchContext {
    pub target_is_water_or_bug: bool,
    pub underwater: bool,
    pub target_previously_caught: bool,
    /// CT-6i: met while the player is on the water or fishing (the DIVE BALL's condition under Modern).
    pub on_water: bool,
    /// CT-6d: how many kinds the player has caught (the critical capture's chance grows with it).
    pub kinds_caught: u16,
}
/// What the player's RUN did: away, a failed try (the foe's turn follows), or not allowed (back to the menu, no
/// turn spent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunResult {
    Escaped,
    Failed,
    Forbidden,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mon {
    /// The name the battle shows: the player's nickname, else the kind's name (BL-2999).
    pub name: String,
    /// The kind's name in the battle data ("Pidgey"): every lookup by kind uses this, never `name`.
    pub species: String,
    pub level: u16,
    pub stats: [u16; 6],
    pub hp: u16,
    pub types: [u8; 2],
    /// Attack, Defense, Speed, Sp. Attack, Sp. Defense, Accuracy and Evasion stages.
    pub stages: [u8; 7],
    pub moves: Vec<String>,
    pub pp: Vec<u8>,
    pub personality: u32,
    pub ivs: [u16; 6],
    pub evs: [u16; 6],
    pub experience: u32,
    pub status: u32,
    pub status2: u32,
    pub status3: u32,
    pub poke_ball: u16,
    pub ability: u8,
    /// TryRunFromBattle: Run Away or a held Smoke Ball.
    pub always_run: bool,
    /// A held SMOKE BALL (HOLD_EFFECT_CAN_ALWAYS_RUN), which TryRunFromBattle reads before RUN AWAY and which
    /// has its own line.
    pub smoke_ball: bool,
    /// Cmd_getmoneyreward: a participating holder doubles trainer prize money.
    pub double_prize: bool,
    /// gDisableStructs[].mimickedMoves: the slots MIMIC filled this battle. Their move and PP are the battle's
    /// only: the party Pokemon keeps its own (FireRed never writes a mimicked slot back, ppreduce 7972).
    pub mimicked: u8,
    /// The slots SKETCH filled this battle: their move and PP are the party Pokemon's for good (Cmd_copymovepermanently
    /// sends REQUEST_MOVES_PP_BATTLE), so the write-back and a switch keep them.
    #[serde(default)]
    pub sketched: u8,
    /// The moves SKETCH wrote to those slots, by slot (kept apart from `moves`, which a TRANSFORM replaces).
    #[serde(default)]
    pub sketched_moves: [Option<String>; 4],
    /// A TRANSFORMED Pokemon's own PP as it was when it transformed: the party keeps that, never the copied five
    /// (ppreduce writes no PP of a TRANSFORMED Pokemon, battle_script_commands.c 1135-1150).
    #[serde(skip)]
    pub transform_pp: Option<Vec<u8>>,
    /// SetMoveEffect: Poison/Steel typing or Immunity blocks poison status.
    pub poison_immune: bool,
    pub last_move: Option<String>,
    /// The party Pokémon's friendship (RETURN, FRUSTRATION); None for one made for the battle (wild, trainer),
    /// which has its kind's base friendship, as CreateMon gives it (the engine reads it from FireRed's data).
    #[serde(default)]
    pub friendship: Option<u8>,
    /// The held item (an ITEM_ id; gBattleMons[].item), None for none. Its hold effect is read by
    /// engine_items::held (D-275, held items part 1).
    #[serde(default)]
    pub held_item: Option<String>,
    /// The held item's name as FireRed writes it (gItems[].name, "KING'S ROCK"), for B_LAST_ITEM; empty when unknown.
    #[serde(default)]
    pub held_item_name: String,
    /// The party Pokemon's PP Ups, two bits a slot (MON_DATA_PP_BONUSES), for CalculatePPWithBonus (LEPPA BERRY).
    #[serde(default)]
    pub pp_bonuses: u8,
    /// The held item's number in the save (an ITEM_ id's value), 0 for none or one not from the save: what the
    /// write-back gives the party Pokemon when it holds an item it did not hold before (a THIEF or COVET).
    #[serde(default)]
    pub held_item_id: u16,
    /// Its item was knocked off this battle (gWishFutureKnock.knockedOffMons): the party Pokemon keeps its own item
    /// (the write-back leaves it), and it cannot steal one (Cmd_setmoveeffect's STEAL_ITEM, 2628-2636).
    #[serde(default)]
    pub knocked_off: bool,
}
impl Mon {
    /// The status condition as FireRed's battle box shows it (BL-2953, D-51): SLP, PSN (also bad
    /// poison), BRN, FRZ or PAR; None when healthy.
    pub fn status_label(&self) -> Option<&'static str> {
        let s = self.status;
        if s & 0x7 != 0 {
            Some("SLP")
        } else if s & ((1 << 3) | (1 << 7)) != 0 {
            Some("PSN")
        } else if s & (1 << 4) != 0 {
            Some("BRN")
        } else if s & (1 << 5) != 0 {
            Some("FRZ")
        } else if s & (1 << 6) != 0 {
            Some("PAR")
        } else {
            None
        }
    }
    /// CalculateMonStats/CALC_STAT/ModifyStatByNature (pokemon.c).
    pub fn create(
        data: &Data,
        index: usize,
        ivs: [u16; 6],
        evs: [u16; 6],
        personality: u32,
    ) -> Self {
        Self::create_at_level(data, index, 5, ivs, evs, personality)
    }
    pub fn create_at_level(
        data: &Data,
        index: usize,
        level: u16,
        ivs: [u16; 6],
        evs: [u16; 6],
        personality: u32,
    ) -> Self {
        let species = &data.species[index];
        let ability = if species.abilities[1] != 0 {
            species.abilities[(personality & 1) as usize]
        } else {
            species.abilities[0]
        };
        let mut stats = [0; 6];
        for i in 0..6 {
            let n = (2 * species.base[i] + ivs[i] + evs[i] / 4) * level / 100;
            stats[i] = if i == 0 {
                n + level + 10
            } else {
                let modifier = data.natures[(personality % 25) as usize][i - 1];
                ((n + 5) as i32 * (100 + 10 * modifier as i32) / 100) as u16
            };
        }
        Self {
            name: species.name.clone(),
            species: species.name.clone(),
            level,
            stats,
            hp: stats[0],
            types: species.types,
            stages: [6; 7],
            moves: species.moves.clone(),
            pp: species.moves.iter().map(|m| data.moves[m].pp).collect(),
            personality,
            ivs,
            evs,
            experience: data.experience[level.min(100) as usize],
            status: 0,
            status2: 0,
            status3: 0,
            poke_ball: 4,
            ability,
            always_run: false,
            smoke_ball: false,
            double_prize: false,
            mimicked: 0,
            sketched: 0,
            sketched_moves: [None, None, None, None],
            transform_pp: None,
            poison_immune: ability == 17
                || species.types.contains(&3)
                || species.types.contains(&8),
            last_move: None,
            friendship: None,
            held_item: None,
            held_item_name: String::new(),
            pp_bonuses: 0,
            held_item_id: 0,
            knocked_off: false,
        }
    }
    /// Levels from experience by the kind's growth curve (GetLevelFromMonExp), one at a time: each
    /// recalculates the stats and raises HP by the gain. Returns the levels reached. No new moves or
    /// evolution yet (BL-2861 T2, plain levelling for 0.4.0, decision D-44).
    pub fn gain_levels(&mut self, data: &Data, index: usize) -> Vec<u16> {
        let table = data
            .growth_tables
            .get(data.species[index].growth)
            .unwrap_or(&data.experience);
        let mut reached = Vec::new();
        while self.level < 100 && table.get(usize::from(self.level) + 1).is_some_and(|&need| self.experience >= need) {
            self.level += 1;
            self.recalculate(data, index);
            reached.push(self.level);
        }
        reached
    }
    pub fn recalculate(&mut self, data: &Data, index: usize) {
        let old_max = self.stats[0];
        for i in 0..6 {
            let n = (2 * data.species[index].base[i] + self.ivs[i] + self.evs[i] / 4) * self.level
                / 100;
            self.stats[i] = if i == 0 {
                n + self.level + 10
            } else {
                ((n + 5) as i32
                    * (100 + 10 * data.natures[(self.personality % 25) as usize][i - 1] as i32)
                    / 100) as u16
            };
        }
        if self.hp != 0 {
            self.hp = self.hp + self.stats[0] - old_max;
        }
    }
    pub fn from_pokemon(
        data: &Data,
        core_data: &crate::core::Data,
        pokemon: &crate::core::Pokemon,
    ) -> Result<Self, String> {
        let species_name = core_data
            .ids
            .iter()
            .find(|(k, v)| **v == pokemon.species && k.starts_with("SPECIES_"))
            .map(|(k, _)| k.strip_prefix("SPECIES_").unwrap_or(k))
            .ok_or_else(|| format!("Unknown species {}", pokemon.species))?;
        let species_index = data
            .species
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(species_name))
            .ok_or_else(|| format!("Battle data missing species {species_name}"))?;
        let species = &data.species[species_index];
        let core_species = core_data
            .species
            .get(&pokemon.species)
            .ok_or_else(|| format!("Core data missing species {}", pokemon.species))?;
        let ability = core_species
            .abilities
            .get(usize::from(pokemon.ability_num))
            .copied()
            .unwrap_or(0);
        let smoke_ball = core_data
            .items
            .get(&pokemon.held_item)
            .and_then(|item| item.fields.get("holdEffect"))
            .and_then(serde_json::Value::as_str)
            == Some("HOLD_EFFECT_CAN_ALWAYS_RUN");
        let double_prize = core_data
            .items
            .get(&pokemon.held_item)
            .and_then(|item| item.fields.get("holdEffect"))
            .and_then(serde_json::Value::as_str)
            == Some("HOLD_EFFECT_DOUBLE_PRIZE");
        let poison_immune = ability == 17
            || core_data.species_has_type(pokemon.species, 3)?
            || core_data.species_has_type(pokemon.species, 8)?;
        let moves: Vec<String> = pokemon
            .moves
            .iter()
            .filter(|&&m| m != 0)
            .map(|&m| {
                core_data
                    .ids
                    .iter()
                    .find(|(k, v)| **v == m && k.starts_with("MOVE_"))
                    .map(|(k, _)| k.clone())
                    .unwrap_or_else(|| format!("UNSUPPORTED_MOVE_{m}"))
            })
            .collect();
        // E-1c (D-362 point 1): a move the engine claims under this data's rules (Modern's numbers are the MODERN
        // BATTLES row's) comes into battle with its Pokemon, as one of today's battle data does.
        // MW-1 (MA-W): an added move the rules do not claim stays in its slot with its PP and cannot be chosen
        // (Battle::is_rules_out).
        for name in &moves {
            if !data.moves.contains_key(name) && !crate::added_moves::is_added(name) && !crate::engine::active().is_some_and(|all| crate::engine::claims(all, name, data.modern_numbers)) {
                return Err(format!("Battle move {name} is not ported"));
            }
        }
        let pp: Vec<u8> = pokemon
            .moves
            .iter()
            .zip(pokemon.pp.iter())
            .filter_map(|(&id, &pp)| (id != 0).then_some(pp))
            .collect();
        let mut ivs = [0u16; 6];
        let mut evs = [0u16; 6];
        for i in 0..6 {
            ivs[i] = u16::from(pokemon.ivs[i]);
            evs[i] = u16::from(pokemon.evs[i]);
        }
        Ok(Self {
            name: pokemon.nickname.clone().unwrap_or_else(|| species.name.clone()),
            species: species.name.clone(),
            level: u16::from(pokemon.level),
            stats: pokemon.stats,
            hp: pokemon.hp,
            types: species.types,
            stages: [6; 7],
            moves,
            pp,
            personality: pokemon.personality,
            ivs,
            evs,
            experience: pokemon.experience,
            status: pokemon.status,
            status2: 0,
            status3: 0,
            poke_ball: pokemon.poke_ball,
            ability,
            always_run: ability == 50 || smoke_ball,
            smoke_ball,
            double_prize,
            mimicked: 0,
            sketched: 0,
            sketched_moves: [None, None, None, None],
            transform_pp: None,
            poison_immune,
            last_move: None,
            friendship: Some(pokemon.friendship),
            held_item: (pokemon.held_item != 0)
                .then(|| core_data.ids.iter().find(|(k, v)| **v == pokemon.held_item && k.starts_with("ITEM_")))
                .flatten()
                .map(|(k, _)| k.clone()),
            pp_bonuses: pokemon.pp_bonuses,
            held_item_id: pokemon.held_item,
            knocked_off: false,
            held_item_name: core_data.items.get(&pokemon.held_item).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
        })
    }
    /// What a Pokemon keeps when it leaves the field, by any way (a chosen switch, a forced one, back to a trainer's
    /// bench): FireRed keeps only its party data, so when it comes in again Cmd_switchindataupdate (battle_script_
    /// commands.c 4483-4485) reloads its types and ability from its kind and its moves from its party record. Here:
    /// `came` as it was in the party, with this one's HP, status, held item (KNOCK OFF's mark with it), experience,
    /// EVs and PP. Not kept: a ROLE PLAY or SKILL SWAP ability, CAMOUFLAGE or CONVERSION 2 types, a MIMIC slot (its move
    /// and PP) and a TRANSFORM (its moves, PP, stats and types); stages and the other battle states end at the switch.
    pub fn left_field(&self, came: &Mon) -> Mon {
        let mut m = came.clone();
        let transformed = self.status2 & (1 << 21) != 0;
        (m.hp, m.status) = (self.hp, self.status);
        (m.held_item, m.held_item_name, m.held_item_id, m.knocked_off) = (self.held_item.clone(), self.held_item_name.clone(), self.held_item_id, self.knocked_off);
        (m.experience, m.evs) = (self.experience, self.evs);
        if !transformed {
            (m.level, m.stats) = (self.level, self.stats);
        }
        // Its own PP: now, or as it was when it transformed (a TRANSFORMED Pokemon's PP never reach the party).
        let own_pp = if transformed { self.transform_pp.clone().unwrap_or_else(|| m.pp.clone()) } else { self.pp.clone() };
        for (i, pp) in m.pp.iter_mut().enumerate() {
            if self.mimicked & (1 << i) == 0 {
                *pp = own_pp.get(i).copied().unwrap_or(*pp);
            }
        }
        m.mimicked = 0;
        // A sketched move is the party Pokemon's already (SKETCH writes it to the party at once).
        for (i, sketched) in self.sketched_moves.iter().enumerate() {
            if let (Some(mv), Some(slot)) = (sketched, m.moves.get_mut(i)) {
                *slot = mv.clone();
            }
        }
        (m.sketched, m.sketched_moves, m.transform_pp) = (self.sketched, self.sketched_moves.clone(), None);
        m.last_move = None;
        m
    }
    pub fn sync_to_pokemon(&self, pokemon: &mut crate::core::Pokemon) {
        pokemon.experience = self.experience;
        pokemon.level = self.level as u8;
        pokemon.hp = self.hp;
        // A TRANSFORMED Pokemon's stats and PP are the copy's: the party keeps its own.
        let transformed = self.status2 & (1 << 21) != 0;
        if !transformed {
            pokemon.stats = self.stats;
        }
        pokemon.status = self.status;
        pokemon.poke_ball = self.poke_ball;
        for i in 0..6 {
            pokemon.evs[i] = self.evs[i] as u8;
        }
        let own_pp = if transformed { self.transform_pp.as_deref() } else { Some(self.pp.as_slice()) };
        for (i, &p) in own_pp.unwrap_or(&[]).iter().enumerate() {
            if i < 4 && self.mimicked & (1 << i) == 0 {
                pokemon.pp[i] = p;
            }
        }
        // A sketched slot's move is the party Pokemon's from now on (SKETCH, REQUEST_MOVES_PP_BATTLE).
        for (i, m) in self.sketched_moves.iter().enumerate() {
            if let Some(id) = m.as_deref().and_then(core_move_id) {
                pokemon.moves[i] = id;
            }
        }
        // An item used up in battle is gone from the party Pokemon too: removeitem sends REQUEST_HELDITEM_BATTLE
        // with 0 at once (Cmd_removeitem, battle_script_commands.c 6447-6457), so an eaten berry does not come
        // back after the battle. One taken with THIEF or COVET is the party Pokemon's from then on (STEAL_ITEM sends
        // REQUEST_HELDITEM_BATTLE, 2657-2659). One knocked off is gone for the battle only: KNOCK OFF changes
        // gBattleMons alone, so the party Pokemon keeps it.
        if self.knocked_off {
        } else if self.held_item.is_none() {
            pokemon.held_item = 0;
        } else if self.held_item_id != 0 {
            pokemon.held_item = self.held_item_id;
        }
    }
}
pub fn stage(stat: u16, stage: u8) -> u32 {
    // gStatStageRatios, pokemon.c. Preserve the original multiply/divide order.
    const RATIOS: [(u32, u32); 13] = [
        (10, 40),
        (10, 35),
        (10, 30),
        (10, 25),
        (10, 20),
        (10, 15),
        (10, 10),
        (15, 10),
        (20, 10),
        (25, 10),
        (30, 10),
        (35, 10),
        (40, 10),
    ];
    let (n, d) = RATIOS[stage as usize];
    stat as u32 * n / d
}

fn integer_sqrt(value: u32) -> u32 {
    if value < 2 {
        return value;
    }
    let mut low = 1u32;
    let mut high = value.min(65_535);
    while low < high {
        let mid = low + (high - low + 1) / 2;
        if mid <= value / mid {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}
/// CalculateBaseDamage's Generation III type-based physical/special branches and burn
/// penalty, with no items, badges, weather, screens or doubles.
pub fn base_damage(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
) -> u32 {
    base_damage_as(attacker, defender, power, move_type, critical, move_type < 9)
}
/// `base_damage` with the physical-or-special question answered by the caller (the split, BL-2989 G2):
/// the stats used and the burn penalty follow `physical`; everything else is FireRed's.
pub fn base_damage_as(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
) -> u32 {
    base_damage_core(attacker, defender, power, move_type, critical, physical, 0, false, true, false, false)
}
/// `base_damage_as` in weather (the new engine's; today's rules know none): `weather` is gBattleWeather, or 0
/// when CLOUD NINE or AIR LOCK is on the field (WEATHER_HAS_EFFECT2), and `solar_beam` says the move is SOLAR
/// BEAM. CalculateBaseDamage (pokemon.c 2607-2640) applies weather in its special branch, which is chosen by
/// the move's type (IS_TYPE_SPECIAL); with the split the stats follow `physical`, the weather still the type.
/// Damage is at least 1 before its +2 in the physical branch only (pokemon.c 2557-2558; the special branch has
/// no such line); with the split the branch is the one whose stats were used.
#[allow(clippy::too_many_arguments)]
pub fn base_damage_in(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
) -> u32 {
    base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, false, true, false)
}
/// `base_damage_in` with REFLECT (physical branch) or LIGHT SCREEN (special branch) up on the defender's side,
/// not for a critical hit: the damage halved after the burn's halving, before the weather (pokemon.c 2541-2548,
/// 2591-2598; doubles' two thirds not built). `screen` says the matching screen is up.
#[allow(clippy::too_many_arguments)]
pub fn base_damage_screened(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
    screen: bool,
) -> u32 {
    base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, false, true, screen)
}
/// `min_one_always`: today's rules make every move's damage at least 1 (BL-3084 point 4, fixed at M4).
#[allow(clippy::too_many_arguments)]
fn base_damage_core(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
    min_one_always: bool,
    engine: bool,
    screen: bool,
) -> u32 {
    let (attack_stat, defense_stat, attack_stage, defense_stage) = if move_type == 9 {
        return 2;
    } else if physical {
        (1, 2, 0, 1)
    } else {
        (4, 5, 3, 4)
    };
    // GUTS (pokemon.c 2488-2489), the new engine's: half again the ATTACK with any status, on the stat before
    // its stage. Today's rules are not patched (D-221).
    let mut attack = attacker.stats[attack_stat];
    if engine && physical && attacker.ability == 62 && attacker.status != 0 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let atk = if critical && attacker.stages[attack_stage] <= 6 {
        attack as u32
    } else {
        stage(attack, attacker.stages[attack_stage])
    };
    let def = if critical && defender.stages[defense_stage] >= 6 {
        defender.stats[defense_stat] as u32
    } else {
        stage(defender.stats[defense_stat], defender.stages[defense_stage])
    };
    let mut damage = atk * power as u32 * (2 * attacker.level as u32 / 5 + 2) / def / 50;
    // CalculateBaseDamage halves only the physical branch, before its final +2.
    if physical && attacker.status & (1 << 4) != 0 && attacker.ability != 62 {
        damage /= 2;
    }
    if screen && !critical {
        damage /= 2;
    }
    if move_type > 9 {
        // Rain (B_WEATHER_RAIN_TEMPORARY only) weakens FIRE and boosts WATER; any weather but sun halves SOLAR
        // BEAM; sun boosts FIRE and weakens WATER.
        if weather & 1 != 0 {
            match move_type {
                10 => damage /= 2,
                11 => damage = 15 * damage / 10,
                _ => {}
            }
        }
        if weather & (0b111 | 0b11 << 3 | 1 << 7) != 0 && solar_beam {
            damage /= 2;
        }
        if weather & (0b11 << 5) != 0 {
            match move_type {
                10 => damage = 15 * damage / 10,
                11 => damage /= 2,
                _ => {}
            }
        }
    }
    if physical || min_one_always {
        damage = damage.max(1);
    }
    (damage + 2) * if critical { 2 } else { 1 }
}

/// The newest games' modifier (Showdown's battle.ts `modify`): the factor as a fraction of 4096, the product
/// rounded half down: tr((tr(value * tr(num * 4096 / den)) + 2047) / 4096).
pub fn modern_modify(value: u32, num: u32, den: u32) -> u32 {
    let modifier = u64::from(num) * 4096 / u64::from(den);
    ((u64::from(value) * modifier + 2047) / 4096) as u32
}

/// MB-3 (D-303): the damage before the random factor in the newest games' order (Showdown battle-actions.ts
/// getDamage and modifyDamage): tr(tr(tr(2L/5 + 2) * P * A) / D) / 50 with the stages as FireRed reads them
/// (critical ignoring, GUTS), + 2, then the weather as a modifier (rain: WATER 1.5, FIRE 0.5; sun the other way;
/// SOLAR BEAM's half on its power, as a base-power modifier), then the critical hit times `crit` (numerator,
/// denominator: FireRed's 2/1, the newest games' 3/2 with MB-4, rounded down). Still FireRed's until its step: the
/// burn's halving inside the formula (MB-6). The screens
/// come at the end (`modern_final`), not here; the same-type bonus and the type after the random factor.
#[allow(clippy::too_many_arguments)]
pub fn base_damage_modern(attacker: &Mon, defender: &Mon, power: u16, move_type: u8, critical: bool, crit: (u32, u32), physical: bool, weather: u16, solar_beam: bool, modern_burn: bool) -> u32 {
    if move_type == 9 {
        return 2;
    }
    let (attack_stat, defense_stat, attack_stage, defense_stage) = if physical { (1, 2, 0, 1) } else { (4, 5, 3, 4) };
    let mut attack = attacker.stats[attack_stat];
    if physical && attacker.ability == 62 && attacker.status != 0 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let atk = if critical && attacker.stages[attack_stage] <= 6 { u32::from(attack) } else { stage(attack, attacker.stages[attack_stage]) };
    let def = if critical && defender.stages[defense_stage] >= 6 {
        u32::from(defender.stats[defense_stat])
    } else {
        stage(defender.stats[defense_stat], defender.stages[defense_stage])
    };
    let rain = weather & 1 != 0;
    let sun = weather & (0b11 << 5) != 0;
    let power = if solar_beam && weather & (0b111 | 0b11 << 3 | 1 << 7) != 0 && !sun { modern_modify(u32::from(power), 1, 2) } else { u32::from(power) };
    let mut damage = (2 * u32::from(attacker.level) / 5 + 2) * power * atk / def.max(1) / 50;
    // FireRed's burn: halves the physical branch inside the formula; with MB-6's switch modern_final does it.
    if !modern_burn && physical && attacker.status & (1 << 4) != 0 && attacker.ability != 62 {
        damage /= 2;
    }
    damage += 2;
    match (move_type, rain, sun) {
        (11, true, _) | (10, _, true) => damage = modern_modify(damage, 3, 2),
        (10, true, _) | (11, _, true) => damage = modern_modify(damage, 1, 2),
        _ => {}
    }
    if critical {
        damage = damage * crit.0 / crit.1;
    }
    damage
}

/// MB-3: what the newest games do after the random factor (modifyDamage): the same-type bonus (1.5, as a
/// modifier), the type's effect (`type_steps` doublings, or halvings each rounded down), the burn's ATTACK cut
/// (`burn`, MB-6: 0.5 as a modifier, a physical move of a burned user without GUTS), then REFLECT or LIGHT SCREEN
/// (`screen`, not on a critical hit: 0.5 as a modifier, ModifyDamage), and at least 1.
pub fn modern_final(mut damage: u32, stab: bool, type_steps: i32, burn: bool, screen: bool) -> u32 {
    if stab {
        damage = modern_modify(damage, 3, 2);
    }
    for _ in 0..type_steps.max(0) {
        damage = damage.saturating_mul(2);
    }
    for _ in type_steps.min(0)..0 {
        damage /= 2;
    }
    if burn {
        damage = modern_modify(damage, 1, 2);
    }
    if screen {
        damage = modern_modify(damage, 1, 2);
    }
    damage.max(1)
}

/// One entry from `gTypeEffectiveness` in battle_main.c. Multipliers use the
/// source table's fixed-point scale: 0, 5, 10 or 20 mean x0, x0.5, x1 or x2.
pub fn type_matchup(move_type: u8, defender_type: u8) -> u32 {
    match move_type {
        0 => match defender_type {
            5 | 8 => 5,
            7 => 0,
            _ => 10,
        },
        1 => match defender_type {
            0 | 5 | 8 | 15 | 17 => 20,
            2 | 3 | 6 | 14 => 5,
            7 => 0,
            _ => 10,
        },
        2 => match defender_type {
            1 | 6 | 12 => 20,
            5 | 8 | 13 => 5,
            _ => 10,
        },
        3 => match defender_type {
            12 => 20,
            3 | 4 | 5 | 7 => 5,
            8 => 0,
            _ => 10,
        },
        4 => match defender_type {
            3 | 5 | 8 | 10 | 13 => 20,
            6 | 12 => 5,
            2 => 0,
            _ => 10,
        },
        5 => match defender_type {
            2 | 6 | 10 | 15 => 20,
            1 | 4 | 8 => 5,
            _ => 10,
        },
        6 => match defender_type {
            12 | 14 | 17 => 20,
            1 | 2 | 3 | 7 | 8 | 10 => 5,
            _ => 10,
        },
        7 => match defender_type {
            7 | 14 => 20,
            8 | 17 => 5,
            0 => 0,
            _ => 10,
        },
        8 => match defender_type {
            5 | 15 => 20,
            8 | 10 | 11 | 13 => 5,
            _ => 10,
        },
        10 => match defender_type {
            6 | 8 | 12 | 15 => 20,
            5 | 10 | 11 | 17 => 5,
            _ => 10,
        },
        11 => match defender_type {
            4 | 5 | 10 => 20,
            11 | 12 | 17 => 5,
            _ => 10,
        },
        12 => match defender_type {
            4 | 5 | 11 => 20,
            2 | 3 | 6 | 8 | 10 | 12 | 17 => 5,
            _ => 10,
        },
        13 => match defender_type {
            2 | 11 => 20,
            12 | 13 | 17 => 5,
            4 => 0,
            _ => 10,
        },
        14 => match defender_type {
            1 | 3 => 20,
            8 | 14 => 5,
            17 => 0,
            _ => 10,
        },
        15 => match defender_type {
            2 | 4 | 12 | 16 => 20,
            8 | 10 | 11 | 15 => 5,
            _ => 10,
        },
        16 => match defender_type {
            16 => 20,
            8 => 5,
            _ => 10,
        },
        17 => match defender_type {
            7 | 14 => 20,
            1 | 8 | 17 => 5,
            _ => 10,
        },
        _ => 10,
    }
}

/// `Cmd_typecalc`: apply STAB, then each distinct defending type in order.
/// The second result compares only type effectiveness with neutral (10).
pub fn typed_damage(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
) -> (u32, u32) {
    typed_damage_as(attacker, defender, power, move_type, critical, move_type < 9)
}
/// `typed_damage` with the physical-or-special question answered by the caller (BL-2989 G2).
pub fn typed_damage_as(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
) -> (u32, u32) {
    typed_damage_core(attacker, defender, power, move_type, critical, physical, 0, false, true)
}
/// `typed_damage_as` in weather (see `base_damage_in`).
#[allow(clippy::too_many_arguments)]
pub fn typed_damage_in(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
) -> (u32, u32) {
    typed_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, false)
}
#[allow(clippy::too_many_arguments)]
fn typed_damage_core(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
    min_one_always: bool,
) -> (u32, u32) {
    let mut damage = base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, min_one_always, !min_one_always, false);
    if attacker.types.contains(&move_type) {
        damage = damage * 15 / 10;
    }
    let first = type_matchup(move_type, defender.types[0]);
    damage = damage * first / 10;
    if damage == 0 && first != 0 {
        damage = 1;
    }
    let mut effectiveness = first;
    if defender.types[1] != defender.types[0] {
        let second = type_matchup(move_type, defender.types[1]);
        damage = damage * second / 10;
        if damage == 0 && second != 0 {
            damage = 1;
        }
        effectiveness = effectiveness * second / 10;
    }
    (damage, effectiveness)
}
/// STATUS3_ON_AIR, UNDERGROUND and UNDERWATER (FLY and BOUNCE, DIG, DIVE between their turns).
/// STATUS3_IMPRISONED_OTHERS (include/constants/battle.h): IMPRISON's user; the other side cannot use a move it knows.
pub const STATUS3_IMPRISONED_OTHERS: u32 = 1 << 13;
pub const SEMI_INVULNERABLE: u32 = (1 << 6) | (1 << 7) | (1 << 18);

/// Cmd_accuracycheck and Cmd_critcalc for the supported battle state. A target in the air, underground or
/// underwater (only the new engine's moves put one there) makes today's moves miss without a draw
/// (AccuracyCalcHelper; the moves that reach it, GUST, EARTHQUAKE, SURF and the rest, are the engine's).
pub fn accuracy_and_critical(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
) -> (bool, bool) {
    if defender.status3 & SEMI_INVULNERABLE != 0 {
        return (false, false);
    }
    if !accuracy_roll(mv, actor, flags, attacker, defender, rng) {
        return (false, false);
    }
    if mv.power == 0 {
        return (true, false);
    }
    (true, critical_roll(mv, flags, defender, rng))
}

/// Cmd_accuracycheck: whether the move hits (one draw, when the move checks accuracy at all).
pub fn accuracy_roll(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
) -> bool {
    // Today's rules pass EFFECT_ALWAYS_HIT and EFFECT_WATER_SPORT without a draw (unchanged; the engine has its own
    // list, in accuracy_roll_in).
    let skip = matches!(mv.effect.as_str(), "EFFECT_ALWAYS_HIT" | "EFFECT_WATER_SPORT");
    accuracy_roll_with(mv, actor, flags, attacker, defender, rng, 0, skip, false, None)
}
/// `accuracy_roll` in weather (the new engine's): `weather` is gBattleWeather, or 0 when CLOUD NINE or AIR LOCK
/// is on the field (WEATHER_HAS_EFFECT). THUNDER cannot miss in rain (no draw) and has 50 accuracy in sun; a
/// SAND VEIL target in a sandstorm takes the result to 80% (battle_script_commands.c 993, 1062-1072).
/// EFFECT_ALWAYS_HIT and EFFECT_VITAL_THROW pass without a draw (993-996; VITAL THROW has accuracy 100).
pub fn accuracy_roll_in(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
    weather: u16,
) -> bool {
    accuracy_roll_held(mv, actor, flags, attacker, defender, rng, weather, None)
}
/// `accuracy_roll_in` with the target's held item (D-275): BRIGHT POWDER (HOLD_EFFECT_EVASION_UP) takes the hit chance
/// to (100 - param) percent after SAND VEIL (battle_script_commands.c 1077-1090). None for no item or one not built.
#[allow(clippy::too_many_arguments)]
pub fn accuracy_roll_held(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
    weather: u16,
    target_item: Option<&crate::engine_items::Held>,
) -> bool {
    let skip = matches!(mv.effect.as_str(), "EFFECT_ALWAYS_HIT" | "EFFECT_VITAL_THROW")
        || (mv.effect == "EFFECT_THUNDER" && weather & 0b111 != 0);
    accuracy_roll_with(mv, actor, flags, attacker, defender, rng, weather, skip, true, target_item)
}
#[allow(clippy::too_many_arguments)]
fn accuracy_roll_with(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
    weather: u16,
    script_skips_accuracy: bool,
    engine: bool,
    target_item: Option<&crate::engine_items::Held>,
) -> bool {
    // ACC_CURR_MOVE=0 is tested before resolving it; MOVE_NONE.power=0.
    let bypass = actor == 0 && flags & 2 == 0;
    let thunder = mv.effect == "EFFECT_THUNDER";
    if !bypass && mv.accuracy != 0 && !script_skips_accuracy {
        const RATIOS: [(u32, u32); 13] = [
            (33, 100),
            (36, 100),
            (43, 100),
            (50, 100),
            (60, 100),
            (75, 100),
            (1, 1),
            (133, 100),
            (166, 100),
            (2, 1),
            (233, 100),
            (133, 50),
            (3, 1),
        ];
        let combined = (i16::from(attacker.stages[5]) + 6 - i16::from(defender.stages[6]))
            .clamp(0, 12) as usize;
        let (numerator, denominator) = RATIOS[combined];
        let move_accuracy = if thunder && weather & (0b11 << 5) != 0 { 50 } else { u32::from(mv.accuracy) };
        let mut accuracy = move_accuracy * numerator / denominator;
        // COMPOUND EYES (battle_script_commands.c 1069-1070), the new engine's: today's rules are not patched.
        if engine && attacker.ability == 14 {
            accuracy = accuracy * 130 / 100;
        }
        if defender.ability == 8 && weather & (0b11 << 3) != 0 {
            accuracy = accuracy * 80 / 100;
        }
        accuracy = crate::engine_items::evasion_up(target_item, accuracy);
        if u32::from(rng.told("hit", |v| if v.as_bool().unwrap_or(false) { 0 } else { 99 }) % 100 + 1) > accuracy {
            return false;
        }
    }
    true
}

/// Cmd_critcalc: whether this hit is a critical one.
pub fn critical_roll(mv: &Move, flags: u8, defender: &Mon, rng: &mut Rng) -> bool {
    // Cmd_critcalc short-circuits before Random for critical-hit immunity.
    if matches!(defender.ability, 4 | 75) {
        return false;
    }
    // C evaluates the random roll before the first-battle critical gate.
    let divisor = if mv.effect == "EFFECT_HIGH_CRITICAL" {
        8
    } else {
        16
    };
    let roll = rng.told("crit", |v| if v.as_bool().unwrap_or(false) { 0 } else { 1 }) % divisor == 0;
    roll && flags & 1 != 0
}

/// The decision commands `choose_as` runs (keep this in step with its match): a command not here, or a status
/// or stat its arguments name that `status_mask` / `stat_index` do not know, stops a decision with an error
/// (M3 AI, design section 5b: what_keeps_the_decisions_off_every_move ranks them).
#[cfg(test)]
const AI_COMMANDS: &[&str] = &[
    "end", "goto", "score", "if_effect", "if_not_effect", "if_move", "if_equal", "if_equal_", "if_not_equal",
    "if_not_equal_", "get_how_powerful_move_is", "get_ability", "get_last_used_move", "get_move_power_from_result",
    "get_move_type_from_result", "get_target_type1", "get_target_type2", "get_user_type1", "get_user_type2", "if_can_faint",
    "if_doesnt_have_move_with_effect", "if_has_move_with_effect", "if_hp_equal", "if_hp_less_than", "if_hp_more_than",
    "if_hp_not_equal", "if_in_bytes", "if_not_in_bytes", "if_status", "if_not_status", "if_status2", "if_not_status2",
    "if_status3", "if_not_status3", "if_random_less_than", "if_stat_level_equal", "if_stat_level_less_than",
    "if_stat_level_more_than", "if_target_faster", "if_type_effectiveness", "if_user_has_no_attacking_moves",
    "get_weather", "get_protect_count", "is_first_turn_for", "get_curr_move_type", "if_user_faster", "if_level_cond",
    "if_more_than", "if_less_than", "if_side_affecting", "get_move_effect_from_result", "get_turn_count", "if_not_double_battle",
    "if_in_hwords", "if_not_in_hwords", "if_target_not_taunted", "get_gender", "get_stockpile_count", "get_hold_effect",
    "get_used_held_item", "if_any_move_disabled", "if_any_move_encored", "count_alive_pokemon", "if_status_in_party",
];
/// Commands `choose_as` runs only as a shortcut of the source under today's rules (D-221, D-241); `AI_FAITHFUL`
/// says which of them follow the source on the new engine's path.
#[cfg(test)]
const AI_SHORTCUTS: &[&str] = &["if_type_effectiveness", "get_how_powerful_move_is", "get_ability"];
#[cfg(test)]
const AI_FAITHFUL: &[&str] = &["if_type_effectiveness", "get_how_powerful_move_is", "get_ability"];

/// What the trainers' decisions see of the battle beyond the two Pokémon (M3 AI, design section 5b AI-2):
/// gBattleWeather, and PROTECT's count and isFirstTurn of the user and of the target (in that order), and whether
/// the new engine plays the battle: then the commands follow the source; today's rules keep their shortcuts
/// (D-221, D-241).
#[derive(Clone, Debug, Default)]
pub struct AiView {
    pub engine: bool,
    /// gBattleWeather as CalculateBaseDamage sees it (WEATHER_HAS_EFFECT2: none under CLOUD NINE or AIR LOCK) and
    /// as GetWhoStrikesFirst does (WEATHER_HAS_EFFECT); `weather` itself is raw (get_weather reads it so).
    pub damage_weather: u16,
    pub speed_weather: u16,
    /// MB-6: paralysis halves SPEED (Battle::modern_status) in the AI's comparisons too.
    pub modern_status: bool,
    /// gRandomTurnNumber, for QUICK CLAW in GetWhoStrikesFirst (if_user_faster, if_target_faster).
    pub random_turn: u16,
    /// The battle's record of the player's side's ability (Battle::ability_record) and the target's kind's two
    /// abilities (gSpeciesInfo[].abilities), for get_ability.
    pub recorded_ability: u8,
    pub target_abilities: [u8; 2],
    /// gSideStatuses of the user's side and of the target's (SIDE_STATUS_* bits), and gBattleResults'
    /// battleTurnCounter.
    pub side_status: [u32; 2],
    pub turn: u32,
    /// The other Pokémon still standing on the user's side and the target's (count_alive_pokemon), and the
    /// statuses of every Pokémon standing in the trainer's party and in the player's (if_status_in_party; a
    /// slot with none standing is u32::MAX, which no status equals).
    pub alive_others: [u8; 2],
    /// The user's slots CheckMoveLimitations rules out (DISABLE, TORMENT, TAUNT), and whether each of user and
    /// target has a disabled move.
    pub user_limited: [bool; 4],
    pub disabled: [bool; 2],
    /// Whether each of user and target is held by ENCORE.
    pub encored: [bool; 2],
    pub party_status: [[u32; 6]; 2],
    pub weather: u16,
    pub protect_uses: [u8; 2],
    pub first_turn: [u8; 2],
    /// E-1c point 4 (AI-2): what the engine's battle now holds, read by the decisions as the source reads it, user
    /// then target: STOCKPILE's count (get_stockpile_count), a TAUNT running (if_target_not_taunted), the held
    /// item's hold effect (get_hold_effect, HOLD_EFFECT_* as written) and the item used up (get_used_held_item,
    /// ITEM_* as written; "ITEM_NONE" for none).
    pub stockpile: [u8; 2],
    pub taunted: [bool; 2],
    pub hold_effect: [String; 2],
    pub used_item: [String; 2],
}

/// A decision value as the source holds it, a number: a number written, or a constant the scripts compare
/// results with (AI_WEATHER_*, MOVE_POWER_* / MOVE_*_POWERFUL, TYPE_*). Others are compared as written.
fn ai_number(value: &str) -> Option<i64> {
    if let Ok(n) = value.parse::<i64>() {
        return Some(n);
    }
    Some(match value {
        "AI_WEATHER_SUN" => 0,
        "AI_WEATHER_RAIN" => 1,
        "AI_WEATHER_SANDSTORM" => 2,
        "AI_WEATHER_HAIL" => 3,
        "MOVE_POWER_DISCOURAGED" => 0,
        "MOVE_NOT_MOST_POWERFUL" => 1,
        "MOVE_MOST_POWERFUL" => 2,
        "MON_MALE" => 0,
        "MON_FEMALE" => 254,
        "MON_GENDERLESS" => 255,
        "HOLD_EFFECT_NONE" | "ITEM_NONE" | "MOVE_NONE" => 0,
        t if t.starts_with("TYPE_") => i64::from(type_value(t).ok()?),
        _ => return None,
    })
}
/// if_equal's test: as numbers when both are numbers to the source, else as written.
fn ai_same(result: &str, value: &str) -> bool {
    match (ai_number(result), ai_number(value)) {
        (Some(a), Some(b)) => a == b,
        _ => result == value,
    }
}
/// A move the decisions read: today's data, else (a move not in today's battles yet) the new engine's.
fn ai_move(data: &Data, id: &str) -> Option<Move> {
    // STRUGGLE through move_data (BL-3091), then a move outside today's battles from the engine's data.
    data.move_data(id).or_else(|| crate::engine::active().and_then(|all| crate::engine::move_of(all, id).ok()))
}

/// SIDE_STATUS_* (include/constants/battle.h 185-192).
fn side_status_bits(name: &str) -> Result<u32, String> {
    Ok(match name {
        "SIDE_STATUS_REFLECT" => 1 << 0,
        "SIDE_STATUS_LIGHTSCREEN" => 1 << 1,
        "SIDE_STATUS_SPIKES" => 1 << 4,
        "SIDE_STATUS_SAFEGUARD" => 1 << 5,
        "SIDE_STATUS_FUTUREATTACK" => 1 << 6,
        "SIDE_STATUS_MIST" => 1 << 8,
        _ => return Err(format!("Unsupported AI side status {name}")),
    })
}
/// Cmd_if_in_hwords (battle_ai_script_commands.c 865-879): whether the result is one of the halfwords at the
/// label, up to the -1 that ends them.
fn result_in_hword_list(data: &Data, label: &str, result: &str) -> Result<bool, String> {
    let mut pc = *data.labels.get(label).ok_or("Missing AI halfword-list label")?;
    loop {
        let (op, args) = data.instructions.get(pc).ok_or("Unterminated AI halfword list")?;
        if op != ".2byte" || args.len() != 1 {
            return Err(format!("Malformed AI halfword list {label}"));
        }
        if args[0] == "-1" || args[0] == "0xFFFF" {
            return Ok(false);
        }
        if ai_same(result, &args[0]) {
            return Ok(true);
        }
        pc += 1;
    }
}
/// AI_EFFECTIVENESS_* (include/constants/battle_ai.h 18-23).
fn ai_effectiveness_value(name: &str) -> Option<u8> {
    Some(match name {
        "AI_EFFECTIVENESS_x4" => 160,
        "AI_EFFECTIVENESS_x2" => 80,
        "AI_EFFECTIVENESS_x1" => 40,
        "AI_EFFECTIVENESS_x0_5" => 20,
        "AI_EFFECTIVENESS_x0_25" => 10,
        "AI_EFFECTIVENESS_x0" => 0,
        _ => return None,
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct AiDecision {
    pub slot: usize,
    pub scores: [i16; 4],
    pub simulated: [u16; 4],
}
fn target<'a>(arg: &str, user: &'a Mon, foe: &'a Mon) -> &'a Mon {
    if arg == "AI_USER" {
        user
    } else {
        foe
    }
}
pub fn type_value(value: &str) -> Result<u8, String> {
    Ok(match value {
        "TYPE_NORMAL" => 0,
        "TYPE_FIGHTING" => 1,
        "TYPE_FLYING" => 2,
        "TYPE_POISON" => 3,
        "TYPE_GROUND" => 4,
        "TYPE_ROCK" => 5,
        "TYPE_BUG" => 6,
        "TYPE_GHOST" => 7,
        "TYPE_STEEL" => 8,
        "TYPE_MYSTERY" => 9,
        "TYPE_FIRE" => 10,
        "TYPE_WATER" => 11,
        "TYPE_GRASS" => 12,
        "TYPE_ELECTRIC" => 13,
        "TYPE_PSYCHIC" => 14,
        "TYPE_ICE" => 15,
        "TYPE_DRAGON" => 16,
        "TYPE_DARK" => 17,
        // MB-7: Modern's eighteenth type; only Modern's table holds it (FireRed's data never does).
        "TYPE_FAIRY" => 18,
        "TYPE_NONE" => 255,
        _ => value
            .parse()
            .map_err(|_| format!("Unsupported source type {value}"))?,
    })
}
fn result_in_byte_list(data: &Data, label: &str, result: &str) -> Result<bool, String> {
    let mut pc = *data.labels.get(label).ok_or("Missing AI byte-list label")?;
    loop {
        let (op, args) = data
            .instructions
            .get(pc)
            .ok_or("Unterminated AI byte list")?;
        if op != ".byte" || args.len() != 1 {
            return Err(format!("Malformed AI byte list {label}"));
        }
        if args[0] == "-1" {
            return Ok(false);
        }
        if ai_same(result, &args[0]) {
            return Ok(true);
        }
        pc += 1;
    }
}
fn status_mask(value: &str) -> Result<u32, String> {
    // A mask of several, "A | B | C" (FACADE's and REFRESH's lines).
    if value.contains('|') {
        return value.split('|').map(str::trim).try_fold(0, |all, one| Ok(all | status_mask(one)?));
    }
    Ok(match value {
        "STATUS1_NONE" => 0,
        "STATUS1_SLEEP" => 0x7,
        "STATUS1_POISON" => 1 << 3,
        "STATUS1_BURN" => 1 << 4,
        "STATUS1_FREEZE" => 1 << 5,
        "STATUS1_PARALYSIS" => 1 << 6,
        "STATUS1_TOXIC_POISON" => 1 << 7,
        "STATUS1_PSN_ANY" => (1 << 3) | (1 << 7),
        "STATUS1_ANY" => 0xff,
        // STATUS2_* and STATUS3_* as include/constants/battle.h has them: every name data/battle_ai_scripts.s
        // tests, so a foe that knows WRAP, SUPERSONIC or WATER SPORT no longer stops the scripts (BL-3088).
        "STATUS2_CONFUSION" => 0b111,
        "STATUS2_WRAPPED" => 0b111 << 13,
        "STATUS2_INFATUATION" => 0b1111 << 16,
        "STATUS2_FOCUS_ENERGY" => 1 << 20,
        "STATUS2_SUBSTITUTE" => 1 << 24,
        "STATUS2_ESCAPE_PREVENTION" => 1 << 26,
        "STATUS2_NIGHTMARE" => 1 << 27,
        "STATUS2_CURSED" => 1 << 28,
        "STATUS2_FORESIGHT" => 1 << 29,
        "STATUS2_TORMENT" => 1 << 31,
        "STATUS3_LEECHSEED" => 1 << 2,
        "STATUS3_PERISH_SONG" => 1 << 5,
        "STATUS3_ROOTED" => 1 << 10,
        "STATUS3_YAWN" => 0b11 << 11,
        "STATUS3_IMPRISONED_OTHERS" => 1 << 13,
        "STATUS3_MUDSPORT" => 1 << 16,
        "STATUS3_WATERSPORT" => 1 << 17,
        _ => return Err(format!("Unsupported AI status {value}")),
    })
}
fn stat_index(arg: &str) -> Result<usize, String> {
    match arg {
        "STAT_ATK" => Ok(0),
        "STAT_DEF" => Ok(1),
        "STAT_SPEED" => Ok(2),
        "STAT_SPATK" => Ok(3),
        "STAT_SPDEF" => Ok(4),
        "STAT_ACC" => Ok(5),
        "STAT_EVASION" => Ok(6),
        _ => Err(format!("Unsupported AI stat {arg}")),
    }
}

fn effective_speed(mon: &Mon) -> u32 {
    weather_speed(mon, 0, false)
}
/// GetWhoStrikesFirst's speed (battle_main.c 3409-3440): SWIFT SWIM in rain and CHLOROPHYLL in sun double it
/// before its stage, when `weather` (gBattleWeather, or 0 when CLOUD NINE or AIR LOCK is out) says so;
/// paralysis quarters it (halves it with `modern_status`, MB-6: Showdown conditions.ts par, floor(spe * 50 / 100)).
/// No held items or badge boost yet.
pub fn weather_speed(mon: &Mon, weather: u16, modern_status: bool) -> u32 {
    let doubled = (mon.ability == 33 && weather & 0b111 != 0) || (mon.ability == 34 && weather & (0b11 << 5) != 0);
    let base = if doubled { mon.stats[3].saturating_mul(2) } else { mon.stats[3] };
    let mut speed = stage(base, mon.stages[2]);
    if mon.status & (1 << 6) != 0 {
        speed /= if modern_status { 2 } else { 4 };
    }
    speed
}

/// GetWhoStrikesFirst's speed with the held items (battle_main.c 3423-3478, D-275): weather_speed, then MACHO BRACE
/// halves it and a QUICK CLAW that draws under the turn's number (gRandomTurnNumber) makes it the highest. `held` is the
/// built held item on the engine's path (none on today's rules); no badge boost yet.
pub fn strike_speed(mon: &Mon, weather: u16, held: Option<&crate::engine_items::Held>, random_turn: u16, modern_status: bool) -> u32 {
    let speed = crate::engine_items::macho_brace_speed(held, weather_speed(mon, weather, modern_status));
    if crate::engine_items::quick_claw(held, random_turn) { u32::MAX } else { speed }
}
/// The built held item of a Pokemon in an engine battle (what strike_speed reads), else None.
fn engine_held(mon: &Mon) -> Option<crate::engine_items::Held> {
    crate::engine::active().and_then(|all| crate::engine::mon_held(all, mon)).filter(|h| crate::engine_items::built(Some(h)))
}

/// BattleAI_SetupAIData / BattleAI_ChooseMoveOrAction / original script order.
/// The duplicate candidate when a later slot becomes best is retained from C.
pub fn choose(data: &Data, user: &Mon, foe: &Mon, rng: &mut Rng) -> Result<AiDecision, String> {
    choose_as(data, user, foe, rng, false)
}
/// `choose`, its damage estimate under the split when `split` (BL-2989 G2: the opponent scores a move by
/// the stats it uses).
pub fn choose_as(data: &Data, user: &Mon, foe: &Mon, rng: &mut Rng, split: bool) -> Result<AiDecision, String> {
    choose_in(data, user, foe, rng, split, AiView::default())
}
/// `choose_as` with what the decisions see of the battle (`AiView`).
pub fn choose_in(data: &Data, user: &Mon, foe: &Mon, rng: &mut Rng, split: bool, view: AiView) -> Result<AiDecision, String> {
    let mut scores = [0; 4];
    let simulated = std::array::from_fn(|_| 100 - rng.next() % 16);
    for i in 0..user.moves.len() {
        // BattleAI_SetupAIData (battle_ai_script_commands.c 302-308): a move CheckMoveLimitations rules out (no PP,
        // DISABLE, TORMENT, TAUNT) starts at 0.
        if user.pp[i] != 0 && !view.user_limited.get(i).copied().unwrap_or(false) {
            scores[i] = 100;
        }
    }
    // AI_THINKING_STRUCT->funcResult (zeroed by BattleAI_SetupAIData): kept from move to move and from script to
    // script (the scripts run outer, the moves inner, 362-373); only count_alive_pokemon sets it afresh.
    let mut result = String::from("0");
    for root in &data.ai_roots {
        for slot in 0..user.moves.len() {
            if user.pp[slot] == 0 {
                scores[slot] = 0;
                continue;
            }
            let considered = ai_move(data, &user.moves[slot]).ok_or_else(|| format!("AI: no move {}", user.moves[slot]))?;
            let mv = &considered;
            let mut pc = data.labels[root];
            let mut ended = false;
            for _ in 0..1024 {
                let (op, a) = &data.instructions[pc];
                pc += 1;
                let mut jump = false;
                match op.as_str() {
                    "end" => {
                        ended = true;
                        break;
                    }
                    "goto" => {
                        pc = *data.labels.get(&a[0]).ok_or("Missing AI label")?;
                    }
                    "score" => {
                        scores[slot] =
                            (scores[slot] + a[0].parse::<i16>().map_err(|e| e.to_string())?).max(0);
                    }
                    "if_effect" => jump = mv.effect == a[0],
                    "if_not_effect" => jump = mv.effect != a[0],
                    "if_move" => jump = user.moves[slot] == a[0],
                    "if_equal" | "if_equal_" => jump = ai_same(&result, &a[0]),
                    "if_not_equal" | "if_not_equal_" => jump = !ai_same(&result, &a[0]),
                    "if_more_than" | "if_less_than" => {
                        let (r, n) = (ai_number(&result).unwrap_or(0), ai_number(&a[0]).unwrap_or(0));
                        jump = if op == "if_more_than" { r > n } else { r < n };
                    }
                    // Cmd_get_how_powerful_move_is (battle_ai_script_commands.c 966-1028) on the new engine: the
                    // damage of each of the user's moves (AI_CalcDmg, TypeCalc, the simulated roll) against the
                    // considered one's (D-241).
                    "get_how_powerful_move_is" if view.engine => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        result = crate::engine::ai_how_powerful(all, user, foe, slot, &simulated, split, view.damage_weather, view.side_status[1])?.into();
                    }
                    "get_how_powerful_move_is" => {
                        result = if mv.power <= 1 {
                            "MOVE_POWER_DISCOURAGED"
                        } else {
                            "MOVE_MOST_POWERFUL"
                        }
                        .into();
                    }
                    // Cmd_get_ability (battle_ai_script_commands.c 1138-1196) on the new engine (D-241): the AI knows
                    // its own Pokémon's ability; for the player's it reads the battle's record, then a SHADOW TAG,
                    // MAGNET PULL or ARENA TRAP as it is, then the kind's only ability, or one of its two by a draw.
                    "get_ability" if view.engine => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        let id = if a[0] == "AI_USER" {
                            user.ability
                        } else if view.recorded_ability != 0 {
                            view.recorded_ability
                        } else if matches!(foe.ability, 23 | 42 | 71) {
                            foe.ability
                        } else if view.target_abilities[0] != 0 {
                            if view.target_abilities[1] != 0 {
                                if rng.next() % 2 != 0 { view.target_abilities[0] } else { view.target_abilities[1] }
                            } else {
                                view.target_abilities[0]
                            }
                        } else {
                            view.target_abilities[1]
                        };
                        result = all.abilities.get(usize::from(id)).cloned().unwrap_or_default();
                    }
                    "get_ability" => {
                        result = if target(&a[0], user, foe).species == "Charmander" {
                            "ABILITY_BLAZE"
                        } else {
                            "ABILITY_TORRENT"
                        }
                        .into();
                    }
                    "get_last_used_move" => {
                        result = target(&a[0], user, foe)
                            .last_move
                            .clone()
                            .unwrap_or_else(|| "MOVE_NONE".into());
                    }
                    "get_move_power_from_result" => {
                        // MOVE_UNAVAILABLE (gLastMoves after a stopped turn or MIMIC): FireRed indexes gBattleMoves with
                        // 0xFFFF, past the table's end; read here as MOVE_NONE (power and type 0).
                        result = if ai_same(&result, "MOVE_NONE") || result == crate::engine::MOVE_UNAVAILABLE {
                            "0".into()
                        } else {
                            // Through ai_move (move_data first): the target's last move may be STRUGGLE (power 50, NORMAL,
                            // battle_moves.h 2148-2152), which AI_CV_DefenseUp4, AI_CV_SpDefUp4, AI_CV_Disable and
                            // AI_CV_MirrorCoat3 read (battle_ai_scripts.s 943-946, 1023-1026, 1711-1714, 2257-2260).
                            ai_move(data, &result)
                                .ok_or("AI result references an unsupported move")?
                                .power
                                .to_string()
                        };
                    }
                    "get_move_type_from_result" => {
                        result = if ai_same(&result, "MOVE_NONE") || result == crate::engine::MOVE_UNAVAILABLE {
                            "0".into()
                        } else {
                            ai_move(data, &result)
                                .ok_or("AI result references an unsupported move")?
                                .move_type
                                .to_string()
                        };
                    }
                    "get_target_type1" => result = foe.types[0].to_string(),
                    "get_target_type2" => result = foe.types[1].to_string(),
                    "get_user_type1" => result = user.types[0].to_string(),
                    "get_user_type2" => result = user.types[1].to_string(),
                    // Cmd_if_type_effectiveness (battle_ai_script_commands.c 1240-1274) on the new engine (D-241);
                    // today's rules answer only x1.
                    "if_type_effectiveness" if view.engine => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        let mine = crate::engine::ai_effectiveness(all, user, foe, mv.move_type, mv.power)?;
                        jump = ai_effectiveness_value(&a[0]).ok_or_else(|| format!("Unsupported AI effectiveness {}", a[0]))? == mine;
                    }
                    "if_type_effectiveness" => jump = a[0] == "AI_EFFECTIVENESS_x1",
                    // Cmd_if_side_affecting (703-720): the side's gSideStatuses (REFLECT, LIGHT SCREEN, SAFEGUARD, MIST;
                    // SPIKES and FUTURE SIGHT come with their moves).
                    "if_side_affecting" => {
                        jump = view.side_status[usize::from(a[0] != "AI_USER")] & side_status_bits(&a[1])? != 0;
                    }
                    // Cmd_get_move_effect_from_result (1840-1845): the effect of the move in the result.
                    "get_move_effect_from_result" => {
                        result = ai_move(data, &result).map_or_else(|| "EFFECT_HIT".into(), |m| m.effect);
                    }
                    // Cmd_count_alive_pokemon (1080-1124): the side's other party Pokémon with HP (not an egg).
                    "count_alive_pokemon" => result = view.alive_others[usize::from(a[0] != "AI_USER")].to_string(),
                    // Cmd_if_status_in_party (1284-1334): the party by the argument as FireRed reads it (1, AI_USER:
                    // the trainer's; anything else, AI_TARGET's 0 among them: the player's), and a standing
                    // Pokémon whose status EQUALS the mask (STATUS1_ANY never does).
                    "if_status_in_party" => {
                        let mask = status_mask(&a[1])?;
                        let party = &view.party_status[usize::from(a[0] != "AI_USER")];
                        jump = party.contains(&mask);
                    }
                    // Cmd_get_turn_count (931-935): gBattleResults.battleTurnCounter.
                    "get_turn_count" => result = view.turn.to_string(),
                    // if_not_double_battle: is_double_battle (1806-1811) is 0 in a single battle, the only kind.
                    "if_not_double_battle" => jump = true,
                    "if_in_hwords" | "if_not_in_hwords" => {
                        let found = result_in_hword_list(data, &a[0], &result)?;
                        jump = if op == "if_in_hwords" { found } else { !found };
                    }
                    // Cmd_if_target_not_taunted (1941-1947): the target's TAUNT timer (E-1c point 4).
                    "if_target_not_taunted" => jump = !view.taunted[1],
                    // Cmd_get_gender (1764-1776).
                    "get_gender" => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        result = crate::engine::gender(all, target(&a[0], user, foe)).to_string();
                    }
                    // Cmd_get_stockpile_count (1792-1804), Cmd_get_hold_effect (1743-1762) and Cmd_get_used_held_item
                    // (1813-1824): the battle's own (E-1c point 4), user or target as the script names.
                    "get_stockpile_count" => result = view.stockpile[usize::from(a[0] != "AI_USER")].to_string(),
                    "get_hold_effect" => result = view.hold_effect[usize::from(a[0] != "AI_USER")].clone(),
                    "get_used_held_item" => result = view.used_item[usize::from(a[0] != "AI_USER")].clone(),
                    // Cmd_if_any_move_disabled_or_encored (1657-1684): DISABLE and ENCORE from the battle.
                    "if_any_move_disabled" => jump = view.disabled[usize::from(a[0] != "AI_USER")],
                    "if_any_move_encored" => jump = view.encored[usize::from(a[0] != "AI_USER")],
                    // Cmd_get_weather (1385-1397): the last of rain, sandstorm, sun and hail that is on; with none
                    // the result is left as it was.
                    "get_weather" => {
                        for (bits, name) in [(0b111u16, "AI_WEATHER_RAIN"), (0b11 << 3, "AI_WEATHER_SANDSTORM"), (0b11 << 5, "AI_WEATHER_SUN"), (1 << 7, "AI_WEATHER_HAIL")] {
                            if view.weather & bits != 0 {
                                result = name.into();
                            }
                        }
                    }
                    // Cmd_get_protect_count (1847-1859), Cmd_is_first_turn_for (1778-1790).
                    "get_protect_count" => result = view.protect_uses[usize::from(a[0] != "AI_USER")].to_string(),
                    "is_first_turn_for" => result = view.first_turn[usize::from(a[0] != "AI_USER")].to_string(),
                    // get_curr_move_type: Cmd_get_type AI_TYPE_MOVE, the considered move's type.
                    "get_curr_move_type" => result = mv.move_type.to_string(),
                    // if_user_faster: Cmd_if_would_go_first 0: GetWhoStrikesFirst(user, target, TRUE) is 0, the user
                    // faster or, on a tie, the draw's low bit 0.
                    "if_user_faster" => {
                        let speed = |m: &Mon| if view.engine { strike_speed(m, view.speed_weather, engine_held(m).as_ref(), view.random_turn, view.modern_status) } else { effective_speed(m) };
                        let (u, t) = (speed(user), speed(foe));
                        jump = if u == t { rng.next() & 1 == 0 } else { u > t };
                    }
                    // Cmd_if_level_compare (if_level_cond 0, 1, 2): the user's level above, below, equal to the
                    // target's.
                    "if_level_cond" => {
                        jump = match a[0].as_str() {
                            "0" => user.level > foe.level,
                            "1" => user.level < foe.level,
                            _ => user.level == foe.level,
                        };
                    }
                    "if_in_bytes" | "if_not_in_bytes" => {
                        let found = result_in_byte_list(data, &a[0], &result)?;
                        jump = if op == "if_in_bytes" { found } else { !found };
                    }
                    "if_stat_level_equal"
                    | "if_stat_level_more_than"
                    | "if_stat_level_less_than" => {
                        let value = target(&a[0], user, foe).stages[stat_index(&a[1])?];
                        let n = a[2].parse::<u8>().map_err(|e| e.to_string())?;
                        jump = match op.as_str() {
                            "if_stat_level_equal" => value == n,
                            "if_stat_level_more_than" => value > n,
                            _ => value < n,
                        };
                    }
                    "if_status" | "if_not_status" | "if_status2" | "if_not_status2"
                    | "if_status3" | "if_not_status3" => {
                        let mon = target(&a[0], user, foe);
                        let mask = status_mask(&a[1])?;
                        let value = match op.as_str() {
                            "if_status" | "if_not_status" => mon.status,
                            "if_status2" | "if_not_status2" => mon.status2,
                            _ => mon.status3,
                        };
                        let present = value & mask != 0;
                        jump = if op.starts_with("if_not_") {
                            !present
                        } else {
                            present
                        };
                    }
                    "if_hp_more_than" | "if_hp_less_than" | "if_hp_equal" | "if_hp_not_equal" => {
                        let mon = target(&a[0], user, foe);
                        let pct = 100 * mon.hp as u32 / mon.stats[0] as u32;
                        let n = a[1].parse::<u32>().map_err(|e| e.to_string())?;
                        jump = match op.as_str() {
                            "if_hp_more_than" => pct > n,
                            "if_hp_less_than" => pct < n,
                            "if_hp_equal" => pct == n,
                            _ => pct != n,
                        };
                    }
                    // Cmd_if_user_has_no_attacking_moves (battle_ai_script_commands.c 914-929): jump when none
                    // of the user's moves has power.
                    "if_user_has_no_attacking_moves" => {
                        jump = !user.moves.iter().any(|m| ai_move(data, m).is_some_and(|m| m.power != 0));
                    }
                    // Cmd_if_has_move_with_effect (1599-1626): for the user, jump when one of its moves has
                    // the effect; for the target the original jumps whatever the moves it has seen (its
                    // loop's result is not used), and so does this.
                    "if_has_move_with_effect" => {
                        jump = match a[0].as_str() {
                            "AI_USER" | "AI_USER_PARTNER" => user.moves.iter().any(|m| ai_move(data, m).is_some_and(|m| m.effect == a[1])),
                            _ => true,
                        };
                    }
                    // Cmd_if_doesnt_have_move_with_effect (1628-1660): for the user, jump when none of its
                    // moves has the effect; for the target the original never jumps (its loop's result is not
                    // used: `sAIScriptPtr += 7`), and neither does this.
                    "if_doesnt_have_move_with_effect" => {
                        jump = match a[0].as_str() {
                            "AI_USER" | "AI_USER_PARTNER" => !user.moves.iter().any(|m| ai_move(data, m).is_some_and(|m| m.effect == a[1])),
                            _ => false,
                        };
                    }
                    "if_random_less_than" => {
                        jump = rng.next() % 256 < a[0].parse::<u16>().map_err(|e| e.to_string())?
                    }
                    "if_target_faster" => {
                        // GetWhoStrikesFirst(user, target, TRUE) (battle_main.c 3409-3421): the weather's speed on the
                        // engine's path; today's rules know no weather.
                        let speed = |m: &Mon| if view.engine { strike_speed(m, view.speed_weather, engine_held(m).as_ref(), view.random_turn, view.modern_status) } else { effective_speed(m) };
                        let user_speed = speed(user);
                        let target_speed = speed(foe);
                        // GetWhoStrikesFirst consumes Random on equal speed even though
                        // the target-faster branch cannot be taken on that tie.
                        if user_speed == target_speed {
                            rng.next();
                        }
                        jump = user_speed < target_speed;
                    }
                    "if_can_faint" => {
                        let power = if mv.move_type == 10
                            && (user.status3 | foe.status3) & (1 << 17) != 0
                        {
                            mv.power / 2
                        } else {
                            mv.power
                        };
                        let damage = typed_damage_as(user, foe, power, mv.move_type, false, is_physical(split, mv)).0;
                        jump = mv.power >= 2
                            && damage != 0
                            && foe.hp as u32 <= (damage * simulated[slot] as u32 / 100).max(1)
                    }
                    other => {
                        return Err(format!(
                            "Unsupported AI instruction {other} in {root}; fixture must be expanded explicitly"
                        ));
                    }
                }
                if jump {
                    pc = *data
                        .labels
                        .get(a.last().ok_or("AI branch without destination")?)
                        .ok_or("Missing AI destination")?;
                }
            }
            if !ended {
                return Err("AI instruction budget exceeded".into());
            }
        }
    }
    let mut best = scores[0];
    let mut candidates = vec![0];
    for i in 1..4 {
        if best < scores[i] {
            best = scores[i];
            candidates = vec![i];
        }
        if best == scores[i] {
            candidates.push(i);
        }
    }
    let slot = candidates[rng.next() as usize % candidates.len()];
    if slot >= user.moves.len() || user.pp[slot] == 0 {
        return Err("All moves exhausted; Struggle is outside this fixture".into());
    }
    Ok(AiDecision {
        slot,
        scores,
        simulated,
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct Battle {
    pub mons: [Mon; 2],
    pub rng: Rng,
    pub turn: u32,
    pub flags: u8,
    pub log: Vec<String>,
    /// Each "NAME used MOVE!" line: its place in `log` and the side that moved (0 the player's). The
    /// names alone cannot say which side when both are the same kind (BL-3059: the stage animates by it).
    #[serde(default)]
    pub used: Vec<(usize, usize)>,
    pub winner: Option<usize>,
    pub last_ai: Option<AiDecision>,
    #[serde(default)]
    pub is_wild: bool,
    #[serde(default)]
    pub caught: bool,
    /// How many times the log started afresh (each move turn clears it); the battle director uses it to
    /// tell a new turn's log from lines added to the last one (BL-2944).
    #[serde(skip)]
    pub log_starts: u32,
    /// Team members besides the one in battle that fought this foe and are still standing: experience
    /// is shared with them (Cmd_getexp). Set by the field, which keeps the team (BL-2861, D-42).
    #[serde(skip)]
    pub benched_standing: u32,
    /// Team members besides the one in battle, standing and holding an EXP SHARE, sent in or not (Cmd_getexp's
    /// viaExpShare less the one in battle). Set by the field with benched_standing (D-275).
    #[serde(skip)]
    pub bench_exp_shares: u32,
    /// From the last foe that fainted, for the field to credit the team: each standing sent-in Pokemon's share before
    /// any multiplier (Cmd_getexp's *exp), and an EXP SHARE holder's (gExpShareExp; 0 with no holder).
    /// The rule ground (BATTLE_TERRAIN_*, crate::ground): where the battle started, from the tile and the map's
    /// type (Map::battle_ground); CAMOUFLAGE, NATURE POWER and SECRET POWER read it. PLAIN until the field says.
    #[serde(default = "plain_ground")]
    pub ground: u8,
    /// Each side's party in party order as battle-ready Mons, and the index of the one in battle (its entry is stale
    /// while it battles): the field fills them where it fills party_others. ROAR and WHIRLWIND draw over this order
    /// (Cmd_forcerandomswitch); empty in a battle the field does not run (the rival practice), where they fail.
    /// gWishFutureKnock's FUTURE SIGHT and DOOM DESIRE, by target: the turns left, the move, its user's side and the
    /// damage worked out when it was used (Cmd_trysetfutureattack).
    #[serde(default)]
    pub future_counter: [u8; 2],
    #[serde(default)]
    pub future_move: [Option<String>; 2],
    #[serde(default)]
    pub future_attacker: [usize; 2],
    #[serde(default)]
    pub future_damage: [i64; 2],
    #[serde(skip)]
    pub party_order: [Vec<Mon>; 2],
    #[serde(skip)]
    pub party_active: [usize; 2],
    /// A forced switch made this turn (ROAR, WHIRLWIND): the party index that came in on each side. The field writes
    /// the one that left back to its party slot with the same function a chosen switch uses, then clears this.
    #[serde(skip)]
    pub forced_switch: [Option<usize>; 2],
    /// E-1b HEAL BELL and AROMATHERAPY (Cmd_healpartystatus): the party slots (by party index, each side) whose status
    /// the engine cured; the field writes them to the team and clears this.
    #[serde(skip)]
    pub party_healed: [u8; 2],
    /// E-1b: gSideTimers[].spikesAmount, each side's SPIKES layers (0-3).
    #[serde(default)]
    pub spikes: [u8; 2],
    /// E-1b: gDisableStructs[].substituteHP, each side's SUBSTITUTE HP.
    #[serde(default)]
    pub substitute_hp: [u16; 2],
    /// E-1b: gDisableStructs[].perishSongTimer (STATUS3_PERISH_SONG, bit 5, says it counts).
    #[serde(default)]
    pub perish_timer: [u8; 2],
    /// The end of this turn's battler order (end_turn_order), which HandleWishPerishSongOnTurnEnd walks again.
    #[serde(skip)]
    pub end_order: [usize; 2],
    /// E-1b: gBattleStruct->lastTakenMove, the move that last hit each side (MOVEEND_MIRROR_MOVE), which MIRROR MOVE
    /// copies; cleared with a send-in.
    #[serde(default)]
    pub last_taken: [Option<String>; 2],
    #[serde(skip)]
    pub exp_share: u32,
    #[serde(skip)]
    pub exp_share_holder: u32,
    /// Whether that foe fell in a battle the engine plays (D-275): the held items (EXP SHARE, LUCKY EGG, MACHO BRACE)
    /// and MonGainEVs' caps count only then (today's rules are not patched, D-221).
    #[serde(skip)]
    pub exp_items: bool,
    /// The EXP. SHARE rule row is ON (D-297 ES-2): the field shares with the whole team, and the held EXP. SHARE does
    /// nothing (ES-4). Set by the field with the counts above.
    #[serde(skip)]
    pub team_share: bool,
    /// gBattleStruct->moneyMultiplier 2: ITEMEFFECT_ON_SWITCH_IN's DOUBLE_PRIZE (battle_util.c 2535-2537) for any battler
    /// holding an AMULET COIN that came in, either side, at the start or later; it stays for the battle (D-275).
    #[serde(default)]
    pub prize_doubled: bool,
    #[serde(default)]
    pub fled: bool,
    #[serde(default)]
    pub catch_rate: u16,
    #[serde(default)]
    pub run_tries: u8,
    #[serde(default)]
    pub catch_context: CatchContext,
    /// FireRed side timers: zero is inactive; Safeguard is initialized to five.
    #[serde(default)]
    pub safeguard_turns: [u8; 2],
    /// gWishFutureKnock.wishCounter: the turns until a WISH comes true (2 when made, ENDTURN_WISH counts down).
    /// gDisableStructs' stockpileCounter: STOCKPILE's count (0 to 3), lost on a switch.
    #[serde(default)]
    pub stockpile: [u8; 2],
    /// MB-8: the DEFENSE and SP. DEF stages STOCKPILE gave under Modern's details, by side, for SPIT UP and SWALLOW
    /// to take back (Showdown's stockpile layers).
    #[serde(default)]
    pub stockpile_gain: [[u8; 2]; 2],
    /// KNOCK OFF's record for the whole battle (gWishFutureKnock.knockedOffMons): by side, a bit per party slot whose
    /// item was knocked off (Battle::knock_off_active, set_active).
    #[serde(default)]
    pub knocked_off_slots: [u8; 2],
    /// gPaydayMoney: PAY DAY's coins the player's side scattered (a u16, full at 0xFFFF), given at the battle's end by
    /// the field (Cmd_givepaydaymoney, times the AMULET COIN's two).
    #[serde(default)]
    pub payday_money: u16,
    /// gLastPrintedMoves: the move each side's last "used" line named (MOVE_UNAVAILABLE after MIMIC, SKETCH...), for
    /// SKETCH; none since it came in.
    #[serde(default)]
    pub last_printed: [Option<String>; 2],
    /// BATON PASS's incoming party slot as the player chose it on choosing the move (the battle screen's team chooser);
    /// openpartyscreen takes it. A trainer's is drawn there (the next able one in party order).
    #[serde(skip)]
    pub baton_target: [Option<usize>; 2],
    /// A turn a faint ended still owes HandleWishPerishSongOnTurnEnd and its number, for after the replacement
    /// (BL-3144; Battle::after_replacement).
    #[serde(skip)]
    pub end_turn_owed: bool,
    /// Each side's Pokemon as it came into battle (its party data, before any change the battle makes to it): what
    /// Mon::left_field takes back when it leaves (#88 read, fix 2). Set where a battle is made and at every switch-in
    /// (Battle::enter); None in a battle made bare (tests), which falls back on the party order.
    #[serde(skip)]
    pub came_in: [Option<Mon>; 2],
    /// gProtectStructs[i].bounceMove: MAGIC COAT is up for side i this turn (the next move it is the target of with
    /// FLAG_MAGIC_COAT_AFFECTED comes back at its user).
    #[serde(default)]
    pub bounce_move: [bool; 2],
    /// gProtectStructs[i].stealMove: SNATCH is up for side i this turn (the next FLAG_SNATCH_AFFECTED move another
    /// uses is taken and used by i instead).
    #[serde(default)]
    pub steal_move: [bool; 2],
    /// gLastLandedMoves: the last move that landed on side i (MOVE_UNAVAILABLE as that name when one reached it
    /// without effect), gLastHitByType its type, gLastHitBy who used it. Set at MOVEEND_UPDATE_LAST_MOVES, cleared
    /// when side i's own action ends (HandleAction_ActionFinished) and when it comes in. CONVERSION 2 reads them.
    #[serde(default)]
    pub last_landed: [Option<String>; 2],
    #[serde(default)]
    pub last_hit_type: [u8; 2],
    #[serde(default)]
    pub last_hit_by: [Option<usize>; 2],
    #[serde(default)]
    pub wish_counter: [u8; 2],
    /// The name the line gives the one who wished (PREPARE_MON_NICK_WITH_PREFIX_BUFFER of wishMonId).
    #[serde(default)]
    pub wish_name: [String; 2],
    /// gLockedMoves: the move a side is locked into while STATUS2_MULTIPLETURNS or STATUS2_RECHARGE is on (the new
    /// engine's two-turn and recharge moves, M3); and gDisableStructs[].rechargeTimer.
    #[serde(default)]
    pub locked_move: [Option<String>; 2],
    #[serde(default)]
    pub recharge_timer: [u8; 2],
    /// The move each side chose this turn (gChosenMoveByBattler), for the end of the turn's order; None for a
    /// switch, an item or a run.
    #[serde(default)]
    pub chosen_move: [Option<String>; 2],
    /// gBattleStruct->wrappedMove: the move that trapped each side (WRAP, BIND), for its end-of-turn lines.
    #[serde(default)]
    pub wrapped_move: [Option<String>; 2],
    /// gDisableStructs[].isFirstTurn: 2 when a Pokémon comes in, one less each turn (SPEED BOOST waits for it).
    #[serde(default)]
    pub first_turn: [u8; 2],
    /// WasUnableToUseMove this turn (the protect struct's flags: fully paralysed, flinched, hurt in its confusion,
    /// or its move could not touch the target); cleared when a turn starts. THRASH's end of turn reads it.
    #[serde(default)]
    pub unable: [bool; 2],
    /// gDisableStructs[].truantCounter: a TRUANT Pokémon loafs while it is set; it flips at the end of each turn.
    #[serde(default)]
    pub truant: [bool; 2],
    /// gTakenDmg and gTakenDmgByBattler: the damage each side has taken since its BIDE began (setbide sets it to
    /// 0; the source never clears it otherwise), and from whom, for BIDE's double return.
    #[serde(default)]
    pub taken_damage: [u32; 2],
    #[serde(default)]
    pub taken_by: [usize; 2],
    /// gDisableStructs[].rolloutTimer and furyCutterCounter (ROLLOUT, ICE BALL; FURY CUTTER).
    #[serde(default)]
    pub rollout_timer: [u8; 2],
    #[serde(default)]
    pub fury_cutter: [u8; 2],
    /// gBattleStruct->usedHeldItems: the item each side used up (Cmd_removeitem), for the AI's get_used_held_item
    /// and RECYCLE (D-275).
    #[serde(default)]
    pub used_held_item: [Option<String>; 2],
    /// gBattleWeather (B_WEATHER_* bits) and gWishFutureKnock.weatherDuration: the weather the new engine's moves
    /// set (RAIN DANCE, SUNNY DAY, SANDSTORM, HAIL) and its turns left. Today's rules know no weather.
    #[serde(default)]
    pub weather: u16,
    #[serde(default)]
    pub weather_turns: u8,
    /// gProtectStructs[].protected and .endured (PROTECT / DETECT and ENDURE this turn), cleared as the turn
    /// starts (TurnValuesCleanUp) and with a send-in.
    #[serde(default)]
    pub protected: [bool; 2],
    #[serde(default)]
    pub endured: [bool; 2],
    /// gDisableStructs[].protectUses: PROTECT, DETECT and ENDURE in a row that worked.
    #[serde(default)]
    pub protect_uses: [u8; 2],
    /// BATTLE_HISTORY->abilities for the player's side (RecordAbilityBattle, battle_ai_script_commands.c 481-485):
    /// the last ability the battle showed for a Pokémon of the player's (0: none yet), which the trainers'
    /// get_ability reads on the new engine. It is kept through switches, as FireRed keeps it.
    #[serde(default)]
    pub ability_record: u8,
    /// The rest of each side's party, HP and status (side 0 the player's, side 1 the trainer's bench; empty in a
    /// wild battle), kept by the field screen: what count_alive_pokemon and if_status_in_party read.
    #[serde(default)]
    pub party_others: [Vec<(u16, u32)>; 2],
    /// gLastResultingMoves: the move each side last used (MOVEEND_UPDATE_LAST_MOVES); None for MOVE_NONE and for
    /// MOVE_UNAVAILABLE (a turn stopped before the move), which PROTECT's count reads alike.
    #[serde(default)]
    pub last_resulting_move: [Option<String>; 2],
    /// gDisableStructs[].battlerWithSureHit: who took aim at each side (LOCK-ON, MIND READER); read with the
    /// side's STATUS3_ALWAYS_HITS bits.
    #[serde(default)]
    pub sure_hit_by: [Option<usize>; 2],
    /// gDisableStructs[].chargeTimer: CHARGE's turns (2 from the move; at 0 STATUS3_CHARGED_UP goes).
    #[serde(default)]
    pub charge_timer: [u8; 2],
    /// gRandomTurnNumber: drawn once a turn (HandleEndTurn_ContinueBattle, battle_main.c 2999) and at the battle's
    /// start (TryDoEventsBeforeFirstTurn, 2926), read by QUICK CLAW in GetWhoStrikesFirst. Drawn by the engine only.
    #[serde(default)]
    pub random_turn: u16,
    /// gDisableStructs[].disabledMove and disableTimer: the move DISABLE shut off and its turns left.
    #[serde(default)]
    pub disabled_move: [Option<String>; 2],
    /// gBattleStruct->choicedMove: the move a CHOICE BAND holds its holder to (MOVEEND_CHOICE_MOVE sets it, a send-in
    /// clears it, battle_main.c 2426-2427 and 2490-2491). Set only by the engine (D-275).
    #[serde(default)]
    pub choiced_move: [Option<String>; 2],
    #[serde(default)]
    pub disable_timer: [u8; 2],
    /// gDisableStructs[].tauntTimer: TAUNT's turns left (no move without power while it runs).
    #[serde(default)]
    pub taunt_timer: [u8; 2],
    /// gDisableStructs[].encoredMove, encoredMovePos and encoreTimer: the move ENCORE holds a side to, its slot,
    /// and its turns left.
    #[serde(default)]
    pub encored_move: [Option<String>; 2],
    #[serde(default)]
    pub encore_pos: [usize; 2],
    #[serde(default)]
    pub encore_timer: [u8; 2],
    /// gProtectStructs[].physicalDmg / specialDmg and who dealt them (physicalBattlerId, specialBattlerId): the HP
    /// the last physical and special hit of this turn took from each side (COUNTER, MIRROR COAT, REVENGE). Today's
    /// rules record them at their damage too. Physical or special by the move's type (IS_TYPE_PHYSICAL), or by
    /// its category under the split. Cleared as the turn starts and with a send-in.
    #[serde(default)]
    pub physical_dmg: [u16; 2],
    #[serde(default)]
    pub physical_by: [usize; 2],
    #[serde(default)]
    pub special_dmg: [u16; 2],
    #[serde(default)]
    pub special_by: [usize; 2],
    /// gSideTimers[].reflectTimer, lightscreenTimer, mistTimer: REFLECT, LIGHT SCREEN and MIST on each side and
    /// their turns left (five from the move; the end of the turn counts them down).
    #[serde(default)]
    pub reflect_turns: [u8; 2],
    #[serde(default)]
    pub light_screen_turns: [u8; 2],
    #[serde(default)]
    pub mist_turns: [u8; 2],
    /// The physical / special split is on (the save's rules, BL-2989 G2): set by the field.
    #[serde(default)]
    pub split: bool,
    /// MB-3 (D-303, EM-9): the damage formula in the newest games' order and rounding, on the engine's path. Only the
    /// comparison runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_formula: bool,
    /// MB-4 (D-303, EM-9): critical hits as the newest games have them: one and a half times, chances 1/24, 1/8,
    /// 1/2 and always by stage. Only the comparison runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_crit: bool,
    /// MB-5 (D-303, EM-9): recoil and drain as the newest games take them: rounded to the nearest (Showdown's
    /// Math.round), DOUBLE-EDGE's share 33/100, STRUGGLE's a quarter of the user's most HP. Only the comparison
    /// runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_fractions: bool,
    /// MB-6 (D-303, EM-9): the status conditions as the newest games have them: burn 1/16 and its ATTACK cut as a
    /// modifier after the type, paralysis halving SPEED, sleep of 1 to 3 turns, confusion hurting one time in three.
    /// Only the comparison runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_status: bool,
    /// MB-7 (D-303, EM-15): the immunities that came with the newest types: GRASS to powders, ELECTRIC to paralysis.
    /// (The chart with FAIRY and the kinds' newest types come with Modern's table: with_modern_numbers.) Only the
    /// comparison runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_types: bool,
    /// MB-8 (D-303, EM-9): the details as the newest games have them: a binding's 4 or 5 turns at 1/8 a turn,
    /// DISABLE's 4 turns, HIDDEN POWER's fixed power. Only the comparison runner turns it on until 0.8.0 (D-308 2).
    #[serde(default)]
    pub modern_details: bool,
    /// CT-6a (BL-3119): the CATCH FORMULA row's MODERN: a ball is worked out the newest generation's way
    /// (modern_shakes); off, FireRed's (CT-1).
    #[serde(default)]
    pub modern_catch: bool,
    /// MB-8 (modern_details): MUD SPORT's and WATER SPORT's turns left as a field state, in that order.
    #[serde(default)]
    pub modern_sports: [u8; 2],
}
fn plain_ground() -> u8 {
    crate::ground::PLAIN
}
impl Battle {
    /// E-2 (D-308 point 2): the battle under the Modern rules or FireRed's, every row at once (MB-1 to MB-8: the
    /// split, the formula, critical hits, fractions, status, the types' immunities, the details), never one by one.
    /// Modern's numbers come with the data the battle is given (Data::with_modern_numbers, engine::set_modern).
    pub fn set_modern_rules(&mut self, modern: bool) {
        self.split = modern;
        self.modern_formula = modern;
        self.modern_crit = modern;
        self.modern_fractions = modern;
        self.modern_status = modern;
        self.modern_types = modern;
        self.modern_details = modern;
    }
    fn move_power(&self, mv: &Move) -> u16 {
        // CalculateBaseDamage changes gBattleMovePower before the ordinary
        // formula whenever any battler has an active Water Sport marker.
        if mv.move_type == 10 && self.mons.iter().any(|mon| mon.status3 & (1 << 17) != 0) {
            mv.power / 2
        } else {
            mv.power
        }
    }

    fn restore_half_hp(&mut self, actor: usize) -> bool {
        let max_hp = self.mons[actor].stats[0];
        if self.mons[actor].hp == max_hp {
            self.log.push("But it failed!".into());
            return false;
        }
        let amount = (max_hp / 2).max(1);
        let healed = amount.min(max_hp - self.mons[actor].hp);
        self.mons[actor].hp += healed;
        self.log.push(format!(
            "{} regained health! {healed} HP restored",
            self.mons[actor].name
        ));
        true
    }

    fn defense_curl(&mut self, actor: usize) {
        // Cmd_setdefensecurlbit precedes statbuffchange, so the Rollout marker
        // is retained even when Defense is already at its stage ceiling.
        self.mons[actor].status2 |= 1 << 30;
        if self.mons[actor].stages[1] == 12 {
            self.log.push(format!(
                "{}'s Defense won't go higher!",
                self.mons[actor].name
            ));
        } else {
            self.mons[actor].stages[1] += 1;
            self.log
                .push(format!("{}'s Defense rose!", self.mons[actor].name));
        }
    }

    fn water_sport(&mut self, actor: usize) -> bool {
        if self.mons[actor].status3 & (1 << 17) != 0 {
            self.log.push("But it failed!".into());
            return false;
        }
        self.mons[actor].status3 |= 1 << 17;
        self.log.push("Fire's power was weakened!".into());
        true
    }

    /// Why the player's Pokémon cannot be switched out, in FireRed's words, or None
    /// (HandleTurnActionSelectionState: a foe's Shadow Tag, Arena Trap or Magnet Pull; wrapped, under
    /// Mean Look or rooted by Ingrain). The same tests as running away, without Run Away or a Smoke Ball.
    pub fn switch_blocked(&self) -> Option<String> {
        let (own, foe) = (&self.mons[0], &self.mons[1]);
        let ability = match foe.ability {
            23 => Some("SHADOW TAG"),
            71 if own.ability != 26 && !own.types.contains(&2) => Some("ARENA TRAP"),
            42 if own.types.contains(&8) => Some("MAGNET PULL"),
            _ => None,
        };
        if let Some(a) = ability {
            return Some(format!("{}'s {a} prevents switching!", foe.name.to_uppercase()));
        }
        if own.status2 & ((0b111 << 13) | (1 << 26)) != 0 || own.status3 & (1 << 10) != 0 {
            return Some(format!("{} can't be switched out!", own.name.to_uppercase()));
        }
        None
    }

    fn teleport(&mut self, actor: usize) -> bool {
        if !self.is_wild {
            self.log.push("But it failed!".into());
            return false;
        }
        let foe = actor ^ 1;
        let actor_mon = &self.mons[actor];
        let foe_mon = &self.mons[foe];
        let trapped_by_ability = foe_mon.ability == 23
            || (foe_mon.ability == 71 && actor_mon.ability != 26 && !actor_mon.types.contains(&2))
            || (foe_mon.ability == 42 && actor_mon.types.contains(&8));
        let trapped_by_status = actor_mon.status2 & ((0b111 << 13) | (1 << 26)) != 0
            || actor_mon.status3 & (1 << 10) != 0;
        // IsRunningFromBattleImpossible checks Run Away/Smoke Ball first.
        if !actor_mon.always_run && (trapped_by_ability || trapped_by_status) {
            self.log.push("But it failed!".into());
            return false;
        }
        self.fled = true;
        self.winner = Some(2);
        self.log
            .push(format!("{} fled from battle!", self.mons[actor].name));
        true
    }

    fn log_effectiveness(&mut self, effectiveness: u32, foe: usize) {
        if effectiveness == 0 {
            self.log
                .push(format!("It doesn't affect {}...", self.mons[foe].name));
        } else if effectiveness < 10 {
            self.log.push("It's not very effective...".into());
        } else if effectiveness > 10 {
            self.log.push("It's super effective!".into());
        }
    }

    pub fn new(data: &Data, seed: u32) -> Self {
        Self {
            mons: [
                Mon::create(data, 0, [31; 6], [0; 6], 0),
                Mon::create(data, 1, [0; 6], [0; 6], data.rival_personality),
            ],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            flags: 0,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            log: vec![
                "RIVAL sent out SQUIRTLE! Go, CHARMANDER!".into(),
                "OAK: A battle is won by reducing your opponent's HP to zero.".into(),
            ],
            is_wild: false,
            caught: false,
            log_starts: 0,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 2],
            future_move: [None, None],
            future_attacker: [0; 2],
            future_damage: [0; 2],
            party_order: Default::default(),
            party_active: [0; 2],
            forced_switch: [None; 2],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 2],
            perish_timer: [0; 2],
            end_order: [0, 1],
            last_taken: [None, None],
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            catch_rate: 0,
            run_tries: 0,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 2],
            stockpile: [0; 2],
            stockpile_gain: [[0; 2]; 2],
            knocked_off_slots: [0; 2],
            payday_money: 0,
            last_printed: [None, None],
            baton_target: [None, None],
            end_turn_owed: false,
            came_in: [None, None],
            bounce_move: [false; 2],
            steal_move: [false; 2],
            last_landed: [None, None],
            last_hit_type: [0; 2],
            last_hit_by: [None; 2],
            wish_name: [String::new(), String::new()],
            locked_move: [None, None],
            recharge_timer: [0; 2],
            chosen_move: [None, None],
            wrapped_move: [None, None],
            first_turn: [2, 2],
            unable: [false; 2],
            truant: [false; 2],
            taken_damage: [0; 2],
            taken_by: [1, 0],
            rollout_timer: [0; 2],
            fury_cutter: [0; 2],
            used_held_item: [None, None],
            weather: 0,
            weather_turns: 0,
            protected: [false; 2],
            endured: [false; 2],
            protect_uses: [0; 2],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 2],
            random_turn: 0,
            disabled_move: [None, None],
            choiced_move: [None, None],
            disable_timer: [0; 2],
            taunt_timer: [0; 2],
            encored_move: [None, None],
            encore_pos: [0; 2],
            encore_timer: [0; 2],
            last_resulting_move: [None, None],
            sure_hit_by: [None, None],
            physical_dmg: [0; 2],
            physical_by: [1, 0],
            special_dmg: [0; 2],
            special_by: [1, 0],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            mist_turns: [0; 2],
        }
    }
    /// No battle: the battle screen's value while none is open, never shown (every battle the screen opens is given it:
    /// the story's, a wild one, the rival practice battle built from the save; BL-3113). Battle::new's fixed first
    /// pairing stays for tests only.
    pub fn none(data: &Data) -> Self {
        let mut b = Self::new(data, 0);
        b.log.clear();
        b
    }
    pub fn from_matchup(data: &Data, player_mon: Mon, rival_mon: Mon, seed: u32) -> Self {
        let p_name = player_mon.name.to_uppercase();
        let r_name = rival_mon.name.to_uppercase();
        let _ = data;
        let came_in = [Some(player_mon.clone()), Some(rival_mon.clone())];
        Self {
            came_in,
            mons: [player_mon, rival_mon],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            // Ordinary matchups begin after both Oak tutorial prompts.
            flags: 3,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            log: vec![
                format!("RIVAL sent out {r_name}! Go, {p_name}!"),
                "OAK: A battle is won by reducing your opponent's HP to zero.".into(),
            ],
            is_wild: false,
            caught: false,
            log_starts: 0,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 2],
            future_move: [None, None],
            future_attacker: [0; 2],
            future_damage: [0; 2],
            party_order: Default::default(),
            party_active: [0; 2],
            forced_switch: [None; 2],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 2],
            perish_timer: [0; 2],
            end_order: [0, 1],
            last_taken: [None, None],
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            catch_rate: 0,
            run_tries: 0,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 2],
            stockpile: [0; 2],
            stockpile_gain: [[0; 2]; 2],
            knocked_off_slots: [0; 2],
            payday_money: 0,
            last_printed: [None, None],
            baton_target: [None, None],
            end_turn_owed: false,
            bounce_move: [false; 2],
            steal_move: [false; 2],
            last_landed: [None, None],
            last_hit_type: [0; 2],
            last_hit_by: [None; 2],
            wish_name: [String::new(), String::new()],
            locked_move: [None, None],
            recharge_timer: [0; 2],
            chosen_move: [None, None],
            wrapped_move: [None, None],
            first_turn: [2, 2],
            unable: [false; 2],
            truant: [false; 2],
            taken_damage: [0; 2],
            taken_by: [1, 0],
            rollout_timer: [0; 2],
            fury_cutter: [0; 2],
            used_held_item: [None, None],
            weather: 0,
            weather_turns: 0,
            protected: [false; 2],
            endured: [false; 2],
            protect_uses: [0; 2],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 2],
            random_turn: 0,
            disabled_move: [None, None],
            choiced_move: [None, None],
            disable_timer: [0; 2],
            taunt_timer: [0; 2],
            encored_move: [None, None],
            encore_pos: [0; 2],
            encore_timer: [0; 2],
            last_resulting_move: [None, None],
            sure_hit_by: [None, None],
            physical_dmg: [0; 2],
            physical_by: [1, 0],
            special_dmg: [0; 2],
            special_by: [1, 0],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            mist_turns: [0; 2],
        }
    }
    pub fn wild(data: &Data, player_mon: Mon, wild_mon: Mon, catch_rate: u16, seed: u32) -> Self {
        let p_name = player_mon.name.to_uppercase();
        let w_name = wild_mon.name.to_uppercase();
        let _ = data;
        let came_in = [Some(player_mon.clone()), Some(wild_mon.clone())];
        Self {
            came_in,
            mons: [player_mon, wild_mon],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            flags: 3,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            log: vec![format!("Wild {w_name} appeared! Go, {p_name}!")],
            is_wild: true,
            caught: false,
            log_starts: 0,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 2],
            future_move: [None, None],
            future_attacker: [0; 2],
            future_damage: [0; 2],
            party_order: Default::default(),
            party_active: [0; 2],
            forced_switch: [None; 2],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 2],
            perish_timer: [0; 2],
            end_order: [0, 1],
            last_taken: [None, None],
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            catch_rate,
            run_tries: 0,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 2],
            stockpile: [0; 2],
            stockpile_gain: [[0; 2]; 2],
            knocked_off_slots: [0; 2],
            payday_money: 0,
            last_printed: [None, None],
            baton_target: [None, None],
            end_turn_owed: false,
            bounce_move: [false; 2],
            steal_move: [false; 2],
            last_landed: [None, None],
            last_hit_type: [0; 2],
            last_hit_by: [None; 2],
            wish_name: [String::new(), String::new()],
            locked_move: [None, None],
            recharge_timer: [0; 2],
            chosen_move: [None, None],
            wrapped_move: [None, None],
            first_turn: [2, 2],
            unable: [false; 2],
            truant: [false; 2],
            taken_damage: [0; 2],
            taken_by: [1, 0],
            rollout_timer: [0; 2],
            fury_cutter: [0; 2],
            used_held_item: [None, None],
            weather: 0,
            weather_turns: 0,
            protected: [false; 2],
            endured: [false; 2],
            protect_uses: [0; 2],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 2],
            random_turn: 0,
            disabled_move: [None, None],
            choiced_move: [None, None],
            disable_timer: [0; 2],
            taunt_timer: [0; 2],
            encored_move: [None, None],
            encore_pos: [0; 2],
            encore_timer: [0; 2],
            last_resulting_move: [None, None],
            sure_hit_by: [None, None],
            physical_dmg: [0; 2],
            physical_by: [1, 0],
            special_dmg: [0; 2],
            special_by: [1, 0],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            mist_turns: [0; 2],
        }
    }
    pub fn set_catch_context(&mut self, context: CatchContext) {
        self.catch_context = context;
    }
    pub fn flee(&mut self) -> bool {
        self.run() == RunResult::Escaped
    }
    /// The player's RUN. On the new engine (the switch on and the battle its, D-222) as FireRed: first
    /// IsRunningFromBattleImpossible at the choice (battle_main.c 3002-3059, 3246-3254): a foe's SHADOW TAG,
    /// ARENA TRAP or MAGNET PULL, or being wrapped, kept from escaping or rooted, keeps the player in the menu with
    /// its line and costs no turn (RUN AWAY and a SMOKE BALL pass all of it); then TryRunFromBattle (4228-4277)
    /// with its own line for a SMOKE BALL (read first) and RUN AWAY (HandleEndTurn_RanFromBattle). Today's
    /// rules keep their own path (D-221).
    pub fn run(&mut self) -> RunResult {
        if !self.is_wild {
            self.log.push("Cannot run from a trainer battle!".into());
            return RunResult::Failed;
        }
        let engine = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self));
        if let Some(all) = engine {
            let (chooser, by) = crate::engine::run_impossible(self, 0);
            if chooser != 0 {
                let line = match by {
                    // B_MSG_PREVENTS_ESCAPE: "{B_SCR_ACTIVE_NAME_WITH_PREFIX} prevents\nescape with {B_SCR_ACTIVE_ABILITY}!"
                    Some(side) => {
                        let ability = all.abilities.get(usize::from(self.mons[side].ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
                        format!("Wild {} prevents\nescape with {ability}!", self.mons[side].name.to_uppercase())
                    }
                    // B_MSG_CANT_ESCAPE.
                    None => "Can't escape!".to_string(),
                };
                self.log.push(line);
                return RunResult::Forbidden;
            }
        }
        if self.mons[0].always_run {
            self.fled = true;
            self.winner = Some(2);
            let line = match engine {
                Some(_) if self.mons[0].smoke_ball => format!("{} fled\nusing its SMOKE BALL!", self.mons[0].name.to_uppercase()),
                Some(_) => format!("{} fled\nusing RUN AWAY!", self.mons[0].name.to_uppercase()),
                None => "Got away safely!".to_string(),
            };
            self.log.push(line);
            return RunResult::Escaped;
        }
        let p_spd = self.mons[0].stats[3] as u32;
        let e_spd = (self.mons[1].stats[3] as u32).max(1);
        let escaped = if p_spd >= e_spd {
            true
        } else {
            // speedVar is u8 in source, including overflow after enough attempts.
            let odds = ((p_spd * 128 / e_spd).wrapping_add(u32::from(self.run_tries) * 30)) as u8;
            u16::from(odds) > (self.rng.next() & 0xff)
        };
        self.run_tries = self.run_tries.wrapping_add(1);
        if escaped {
            self.fled = true;
            self.winner = Some(2);
            self.log.push("Got away safely!".into());
            RunResult::Escaped
        } else {
            // ClearFuryCutterDestinyBondGrudge (battle_main.c 4311, battle_util.c 3041-3046): the FURY CUTTER
            // count, DESTINY BOND and GRUDGE (only the engine's) end; and the action's end (battle_main.c 4467-4468)
            // clears what last landed on the player.
            self.end_action_by_player();
            self.log.push("Can't escape!".into());
            RunResult::Failed
        }
    }
    fn ball_multiplier(&self, ball: u16) -> Result<u32, String> {
        Ok(match ball {
            1 => 10, // Master Ball success is forced after ordinary shake calculation.
            2 => 20,
            3 => 15,
            4 => 10,
            5 => return Err("Safari Ball needs Safari catch-factor setup".into()),
            6 => {
                if self.catch_context.target_is_water_or_bug {
                    30
                } else {
                    10
                }
            }
            7 => {
                if self.catch_context.underwater {
                    35
                } else {
                    10
                }
            }
            8 => {
                if self.mons[1].level < 40 {
                    (40 - u32::from(self.mons[1].level)).max(10)
                } else {
                    10
                }
            }
            9 => {
                if self.catch_context.target_previously_caught {
                    30
                } else {
                    10
                }
            }
            10 => {
                // The source stores the counter and multiplier in u8. Preserve
                // its late-battle wrapping before applying the normal x4 cap.
                u32::from((self.turn.min(255) as u8).wrapping_add(10)).min(40)
            }
            11 | 12 => 10,
            _ => return Err(format!("Ball item {ball} is not ported")),
        })
    }
    /// CT-6e, CT-6h, CT-6i (research\\catch-formula-modern.md section 6): a ball's factor under the CATCH FORMULA row's
    /// MODERN, in 4096ths, the newest numbers for FireRed's balls (a fraction rounded half up). The MASTER BALL is not
    /// here: it always catches.
    fn modern_ball(&self, ball: u16) -> Result<u32, String> {
        let level = u32::from(self.mons[1].level);
        let c = &self.catch_context;
        Ok(match ball {
            2 => 8192,                                                        // ULTRA BALL 2
            3 | 5 => 6144,                                                    // GREAT BALL 1.5; SAFARI BALL 1.5 (CT-6h)
            4 | 11 | 12 => 4096,                                              // POKe, LUXURY, PREMIER 1
            6 => if c.target_is_water_or_bug { 14336 } else { 4096 },         // NET BALL 3.5
            7 => if c.on_water { 14336 } else { 4096 },                       // DIVE BALL 3.5 on the water (CT-6i)
            8 => if level < 30 { ((41 - level) * 4096 + 5) / 10 } else { 4096 }, // NEST BALL (41 - level) / 10
            9 => if c.target_previously_caught { 14336 } else { 4096 },       // REPEAT BALL 3.5
            10 => (4096 + u32::from(self.turn) * 1229).min(16384),           // TIMER BALL 1 + turns * 1229 / 4096, at most 4
            _ => return Err(format!("Ball item {ball} is not ported")),
        })
    }
    /// CT-6a to CT-6j (D-300; research\\catch-formula-modern.md): the newest generation's catch. The value a, in
    /// 4096ths, is the floor of (3 most HP - 2 HP) / (3 most HP) * the catch rate * the ball, then times the low-level
    /// bonus ((36 - 2 level) / 10 at level 13 and under) and the status (2.5 asleep or frozen, 1.5 poisoned, paralysed
    /// or burned); no badge penalty (CT-6c). 255 or more, or the MASTER BALL, catches (CT-6j). Else a critical capture
    /// (CT-6d: a draw 0 to 255 below min(255, X) * P / 6, P by kinds caught) makes one shake check, otherwise four; each
    /// a draw 0 to 65535 below 65536 * (a / 1044480)^0.1875. Returns the checks passed and whether it was critical.
    fn modern_shakes(&mut self, ball: u16) -> Result<(u8, bool), String> {
        if ball == 1 {
            return Ok((4, false));
        }
        let a = self.modern_value(ball)?;
        if a >= 255 * 4096 {
            return Ok((4, false));
        }
        let x = a as f64 / 4096.0;
        let p = match self.catch_context.kinds_caught {
            0..=30 => 0.0,
            31..=150 => 0.5,
            151..=300 => 1.0,
            301..=450 => 1.5,
            451..=600 => 2.0,
            _ => 2.5,
        };
        let cc = (x.min(255.0) * p / 6.0).floor() as u16;
        let critical = self.rng.next() % 256 < cc;
        let threshold = (65536.0 * (a as f64 / 1_044_480.0).powf(0.1875)).floor() as u32;
        let checks = if critical { 1 } else { 4 };
        let mut passed = 0;
        while passed < checks && u32::from(self.rng.next()) < threshold {
            passed += 1;
        }
        // A critical capture's one passed check catches (four shakes' worth).
        Ok((if critical && passed == 1 { 4 } else { passed }, critical))
    }
    /// The Modern catch's value a, in 4096ths (CT-6b): HP, catch rate and ball floored together, then the low-level
    /// bonus and the status.
    fn modern_value(&self, ball: u16) -> Result<u64, String> {
        let factor = u64::from(self.modern_ball(ball)?);
        let max_hp = u64::from(self.mons[1].stats[0].max(1));
        let hp = u64::from(self.mons[1].hp);
        let mut a = (3 * max_hp - 2 * hp) * u64::from(self.catch_rate) * factor / (3 * max_hp);
        let level = u64::from(self.mons[1].level);
        let low = if level <= 13 { 36 - 2 * level } else { 10 };
        let status = if self.mons[1].status & (0x7 | 0x20) != 0 {
            25
        } else if self.mons[1].status & (0x8 | 0x10 | 0x40 | 0x80) != 0 {
            15
        } else {
            10
        };
        a = a * low * status / 100;
        Ok(a)
    }
    /// Cmd_handleballthrow regular single-battle branch. Returns whether caught.
    pub fn catch(&mut self, ball: u16) -> Result<bool, String> {
        // HandleAction_UseItem's ClearFuryCutterDestinyBondGrudge (battle_main.c 4155) and the action's end.
        self.end_action_by_player();
        if !self.is_wild {
            self.log.push("The trainer blocked the BALL!".into());
            return Ok(false);
        }
        // CT-6a: the CATCH FORMULA row's MODERN (on in the Modern preset); FireRed's own below otherwise.
        let (shakes, critical) = if self.modern_catch {
            self.modern_shakes(ball)?
        } else {
            (self.firered_shakes(ball)?, false)
        };
        if critical {
            // CT-6d: a critical capture has its own line (K-8's added lines: FireRed has none).
            self.log.push("A critical capture!".into());
        }
        if shakes == 4 {
            self.mons[1].poke_ball = ball;
            self.caught = true;
            self.winner = Some(0);
            self.log
                .push(format!("Gotcha! {} was caught!", self.mons[1].name));
            Ok(true)
        } else {
            self.log.push(
                match shakes {
                    0 => "Oh no! The Pokémon broke free!",
                    1 => "Aww! It appeared to be caught!",
                    2 => "Aargh! Almost had it!",
                    _ => "Shoot! It was so close too!",
                }
                .into(),
            );
            Ok(false)
        }
    }
    /// Cmd_handleballthrow's shakes (FireRed's formula, CT-1).
    fn firered_shakes(&mut self, ball: u16) -> Result<u8, String> {
        let multiplier = self.ball_multiplier(ball)?;
        let max_hp = (self.mons[1].stats[0] as u32).max(1);
        let cur_hp = self.mons[1].hp as u32;
        let mut odds =
            u32::from(self.catch_rate) * multiplier / 10 * (3 * max_hp - 2 * cur_hp) / (3 * max_hp);
        if self.mons[1].status & (0x7 | 0x20) != 0 {
            odds *= 2;
        }
        if self.mons[1].status & (0x8 | 0x10 | 0x40 | 0x80) != 0 {
            odds = odds * 15 / 10;
        }
        let mut shakes = if odds > 254 {
            4
        } else if odds == 0 {
            0
        } else {
            let threshold = 1_048_560 / integer_sqrt(integer_sqrt(16_711_680 / odds));
            let mut shakes = 0;
            while shakes < 4 && u32::from(self.rng.next()) < threshold {
                shakes += 1;
            }
            shakes
        };
        // Source forces Master Ball success only after calculating ordinary shakes.
        // This preserves its otherwise-surprising RNG consumption for low catch odds.
        if ball == 1 {
            shakes = 4;
        }
        Ok(shakes)
    }
    fn damaging_secondary(&mut self, mv: &Move, foe: usize, no_effect: bool) {
        if !matches!(
            mv.effect.as_str(),
            "EFFECT_POISON_HIT"
                | "EFFECT_BURN_HIT"
                | "EFFECT_FREEZE_HIT"
                | "EFFECT_PARALYZE_HIT"
                | "EFFECT_CONFUSE_HIT"
                | "EFFECT_SPEED_DOWN_HIT"
        ) {
            return;
        }
        // Cmd_seteffectwithchance uses <= rather than < and consumes this draw
        // even when SetMoveEffect later rejects a fainted/immune/statused target.
        let chance = if self.mons[foe ^ 1].ability == 32 {
            u16::from(mv.secondary_chance) * 2
        } else {
            u16::from(mv.secondary_chance)
        };
        let succeeds = self.rng.next() % 100 <= chance;
        if !succeeds || no_effect {
            return;
        }
        if mv.effect == "EFFECT_SPEED_DOWN_HIT" {
            if self.mons[foe].hp == 0 || self.mons[foe].status2 & (1 << 24) != 0 {
                return;
            }
            // SetMoveEffect marks >=100% effects certain. That source flag
            // bypasses Shield Dust, Clear Body and White Smoke in ChangeStatBuffs.
            if chance < 100 && matches!(self.mons[foe].ability, 19 | 29 | 73) {
                return;
            }
            if self.mons[foe].stages[2] == 0 {
                self.log.push("The stat cannot fall any lower!".into());
            } else {
                self.mons[foe].stages[2] -= 1;
                self.log
                    .push(format!("{}'s Speed fell!", self.mons[foe].name));
            }
            return;
        }
        if self.mons[foe].ability == 19 {
            return;
        }
        // SetMoveEffect checks Safeguard after Shield Dust but before the fainted
        // target and Substitute gates. The chance draw above is still consumed.
        if self.safeguard_turns[foe] != 0 {
            return;
        }
        if self.mons[foe].hp == 0 || self.mons[foe].status2 & (1 << 24) != 0 {
            return;
        }
        match mv.effect.as_str() {
            "EFFECT_POISON_HIT" if self.mons[foe].status == 0 && !self.mons[foe].poison_immune => {
                self.mons[foe].status = 1 << 3;
                self.log
                    .push(format!("{} was poisoned!", self.mons[foe].name));
            }
            "EFFECT_BURN_HIT"
                if self.mons[foe].status == 0
                    && !self.mons[foe].types.contains(&10)
                    && self.mons[foe].ability != 41 =>
            {
                self.mons[foe].status = 1 << 4;
                self.log
                    .push(format!("{} was burned!", self.mons[foe].name));
            }
            "EFFECT_FREEZE_HIT"
                if self.mons[foe].status == 0
                    && !self.mons[foe].types.contains(&15)
                    && self.mons[foe].ability != 40 =>
            {
                // The source also rejects freeze in harsh sunlight. Weather is
                // not represented by this bounded battle state yet.
                self.mons[foe].status = 1 << 5;
                self.log
                    .push(format!("{} was frozen solid!", self.mons[foe].name));
            }
            "EFFECT_PARALYZE_HIT" if self.mons[foe].status == 0 && self.mons[foe].ability != 7 => {
                self.mons[foe].status = 1 << 6;
                self.log.push(format!(
                    "{} is paralyzed! It may be unable to move!",
                    self.mons[foe].name
                ));
            }
            "EFFECT_CONFUSE_HIT"
                if self.mons[foe].status2 & 7 == 0 && self.mons[foe].ability != 20 =>
            {
                self.mons[foe].status2 |= u32::from(self.rng.next() % 4 + 2);
                self.log
                    .push(format!("{} became confused!", self.mons[foe].name));
            }
            _ => {}
        }
    }
    /// The status moves (BL-2968 batch 2): EFFECT_PARALYZE (STUN SPORE, THUNDER WAVE), EFFECT_POISON
    /// (POISON POWDER) and EFFECT_CONFUSE (SUPERSONIC), with BattleScript_EffectParalyze, EffectPoison and
    /// EffectConfuse's checks in their order (the hit has been rolled already) and FireRed's lines.
    fn status_move(&mut self, mv: &Move, foe: usize) {
        let name = self.mons[foe].name.clone();
        let (ability, status) = (self.mons[foe].ability, self.mons[foe].status);
        let substitute = self.mons[foe].status2 & (1 << 24) != 0;
        let line = match mv.effect.as_str() {
            "EFFECT_PARALYZE" => {
                // Cmd_typecalc: THUNDER WAVE does not affect GROUND.
                let immune = type_matchup(mv.move_type, self.mons[foe].types[0]) == 0
                    || type_matchup(mv.move_type, self.mons[foe].types[1]) == 0;
                if ability == 7 {
                    format!("{name}'s LIMBER prevents paralysis!")
                } else if substitute {
                    "But it failed!".into()
                } else if immune {
                    format!("It doesn't affect {name}\u{2026}")
                } else if status & (1 << 6) != 0 {
                    format!("{name} is already paralyzed!")
                } else if status != 0 {
                    "But it failed!".into()
                } else if self.safeguard_turns[foe] != 0 {
                    format!("{name}'s party is protected by SAFEGUARD!")
                } else {
                    self.mons[foe].status = 1 << 6;
                    format!("{name} is paralyzed! It may be unable to move!")
                }
            }
            "EFFECT_POISON" => {
                if ability == 17 {
                    format!("{name}'s IMMUNITY prevents poisoning!")
                } else if substitute {
                    "But it failed!".into()
                } else if status & ((1 << 3) | (1 << 7)) != 0 {
                    format!("{name} is already poisoned.")
                } else if self.mons[foe].poison_immune {
                    format!("It doesn't affect {name}\u{2026}")
                } else if status != 0 {
                    "But it failed!".into()
                } else if self.safeguard_turns[foe] != 0 {
                    format!("{name}'s party is protected by SAFEGUARD!")
                } else {
                    self.mons[foe].status = 1 << 3;
                    format!("{name} was poisoned!")
                }
            }
            "EFFECT_CONFUSE" => {
                if ability == 20 {
                    format!("{name}'s OWN TEMPO prevents confusion!")
                } else if substitute {
                    "But it failed!".into()
                } else if self.mons[foe].status2 & 7 != 0 {
                    format!("{name} is already confused!")
                } else if self.safeguard_turns[foe] != 0 {
                    format!("{name}'s party is protected by SAFEGUARD!")
                } else {
                    self.mons[foe].status2 |= u32::from(self.rng.next() % 4 + 2);
                    format!("{name} became confused!")
                }
            }
            _ => return,
        };
        self.log.push(line);
    }
    fn apply_absorb(&mut self, mv: &Move, actor: usize, foe: usize, dealt: u16) -> bool {
        if mv.effect != "EFFECT_ABSORB" || dealt == 0 {
            return false;
        }
        // Cmd_negativedamage uses actual HP dealt and integer division. It does
        // not force a minimum, so one point of damage restores zero HP.
        let drain = dealt / 2;
        if self.mons[foe].ability == 64 {
            self.mons[actor].hp = self.mons[actor].hp.saturating_sub(drain);
            self.log.push(format!(
                "{} sucked up the liquid ooze! {drain} damage",
                self.mons[actor].name
            ));
            self.mons[actor].hp == 0
        } else {
            let missing = self.mons[actor].stats[0].saturating_sub(self.mons[actor].hp);
            let healed = drain.min(missing);
            self.mons[actor].hp += healed;
            self.log.push(format!(
                "{} had its energy drained! {healed} HP restored",
                self.mons[foe].name
            ));
            false
        }
    }
    fn paralysis_stops(&mut self, actor: usize) -> bool {
        if self.mons[actor].status & (1 << 6) == 0 || self.rng.next() % 4 != 0 {
            return false;
        }
        self.log.push(format!(
            "{} is paralyzed! It can't move!",
            self.mons[actor].name
        ));
        self.unable[actor] = true;
        true
    }
    fn confusion_stops(&mut self, actor: usize, data: &Data) -> bool {
        if self.mons[actor].status2 & 7 == 0 {
            return false;
        }
        self.mons[actor].status2 -= 1;
        if self.mons[actor].status2 & 7 == 0 {
            self.log.push(format!(
                "{} snapped out of confusion!",
                self.mons[actor].name
            ));
            return false;
        }
        self.log
            .push(format!("{} is confused!", self.mons[actor].name));
        if self.rng.next() & 1 != 0 {
            return false;
        }
        let base = base_damage(&self.mons[actor], &self.mons[actor], 40, 0, false);
        let damage = (base * (100 - self.rng.next() % 16) as u32 / 100).max(1) as u16;
        self.mons[actor].hp = self.mons[actor].hp.saturating_sub(damage);
        self.log
            .push(format!("It hurt itself in its confusion! {damage} damage"));
        self.unable[actor] = true;
        if self.mons[actor].hp == 0 {
            self.resolve_faint(data, actor ^ 1);
        }
        true
    }
    fn sleep_stops(&mut self, actor: usize) -> bool {
        if self.mons[actor].status & 7 == 0 {
            return false;
        }
        if self.mons[actor].ability != 43 && self.mons.iter().any(|mon| mon.status2 & 0x70 != 0) {
            self.mons[actor].status &= !7;
            self.mons[actor].status2 &= !(1 << 27);
            self.log
                .push(format!("{} woke up in the uproar!", self.mons[actor].name));
            return false;
        }
        let decrement = if self.mons[actor].ability == 48 { 2 } else { 1 };
        let turns = self.mons[actor].status & 7;
        self.mons[actor].status = if turns < decrement {
            self.mons[actor].status & !7
        } else {
            self.mons[actor].status - decrement
        };
        if self.mons[actor].status & 7 != 0 {
            self.log
                .push(format!("{} is fast asleep.", self.mons[actor].name));
            true
        } else {
            self.mons[actor].status2 &= !(1 << 27);
            self.log.push(format!("{} woke up!", self.mons[actor].name));
            false
        }
    }
    fn freeze_stops(&mut self, actor: usize, thawing_move: bool) -> bool {
        if self.mons[actor].status & (1 << 5) == 0 {
            return false;
        }
        if self.rng.next() % 5 == 0 {
            self.mons[actor].status &= !(1 << 5);
            self.log
                .push(format!("{} thawed out!", self.mons[actor].name));
            return false;
        }
        // BattleScript_MoveUsedIsFrozen defers thawing moves until the later
        // canceller stage, after confusion and paralysis have had their turn.
        if thawing_move {
            return false;
        }
        self.log
            .push(format!("{} is frozen solid!", self.mons[actor].name));
        true
    }
    /// A flinch (set only by the new engine's added effects, M3) stops the move and is used up; any flinch
    /// left from the last turn is cleared when a turn starts (TurnValuesCleanUp).
    fn flinch_stops(&mut self, actor: usize) -> bool {
        if self.mons[actor].status2 & (1 << 3) == 0 {
            return false;
        }
        self.mons[actor].status2 &= !(1 << 3);
        self.unable[actor] = true;
        self.cancel_multi_turn(actor);
        self.log.push(format!("{} flinched!", self.mons[actor].name));
        true
    }
    fn clear_flinches(&mut self) {
        for mon in &mut self.mons {
            mon.status2 &= !(1 << 3);
        }
        self.unable = [false; 2];
        // TurnValuesCleanUp: the protect structs start each turn empty.
        self.protected = [false; 2];
        self.bounce_move = [false; 2];
        self.steal_move = [false; 2];
        self.endured = [false; 2];
        self.physical_dmg = [0; 2];
        self.special_dmg = [0; 2];
        // TurnValuesCleanUp: isFirstTurn runs down (at the turn's end in the source; nothing reads it between).
        for t in &mut self.first_turn {
            *t = t.saturating_sub(1);
        }
        // TurnValuesCleanUp: the recharge timer runs down, and its status goes with it.
        for side in 0..2 {
            if self.recharge_timer[side] != 0 {
                self.recharge_timer[side] -= 1;
                if self.recharge_timer[side] == 0 {
                    self.mons[side].status2 &= !(1 << 22);
                }
            }
        }
    }
    /// The slot of the move a side is locked into this turn (STATUS2_MULTIPLETURNS or STATUS2_RECHARGE): FireRed
    /// skips that side's choice, the AI's included, and uses the locked move.
    fn locked_slot(&self, side: usize) -> Option<usize> {
        if self.mons[side].status2 & ((1 << 12) | (1 << 22)) == 0 {
            return None;
        }
        let id = self.locked_move[side].as_ref()?;
        self.mons[side].moves.iter().position(|m| m == id)
    }
    /// A Pokémon comes in on `side`: SwitchInClearSetData without BATON PASS (battle_main.c 2329-2431; BATON PASS,
    /// which keeps some of this, is not built). The field calls this for every send-in. In order:
    /// - the one coming in: every stat stage back to 0 (6 here), status2 and status3 to 0 (confusion, the lock and
    ///   the rampage, FORESIGHT, the sports, LEECH SEED on it, out of reach, a sure hit on it);
    /// - the other battlers: escape prevention, the sure hit and infatuation with this side, and a wrap this side
    ///   set, cleared (in a single battle only this side can have set them);
    /// - its DisableStruct to 0: PROTECT's count, the ROLLOUT timer and FURY CUTTER's counter, TRUANT's counter,
    ///   the recharge timer, battlerWithSureHit; then isFirstTurn = 2;
    /// - its last moves (gLastMoves, gLastResultingMoves; gLastLandedMoves, gLastHitByType, gLastPrintedMoves,
    ///   gLastHitBy and the taken-move records are not kept here) and the locked and chosen move.
    /// It does not touch gProtectStructs: FaintClearSetData clears those, and a send-in follows a faint or a
    /// switch made before any move of the turn, so PROTECT and ENDURE are already off; they are cleared here too.
    /// Also cleared by the function, each to get its line here when its move or ability comes: the substitute's
    /// HP; the DISABLE, ENCORE, TAUNT and CHARGE timers; FLASH FIRE's flag (gBattleResources->flags); the choiced
    /// move.
    /// The battle's start on the new engine (the switch on and the battle its, D-222): TryDoEventsBeforeFirstTurn's
    /// abilities (INTIMIDATE). Called once both leads are in. Today's rules have none (D-221).
    pub fn begin(&mut self) {
        // TryDoEventsBeforeFirstTurn's ITEMEFFECT_ON_SWITCH_IN for both (battle_main.c 2893-2898): AMULET COIN.
        self.prize_doubled |= self.mons.iter().any(|m| m.double_prize);
        if let Some(all) = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self)) {
            if let Err(e) = crate::engine::battle_start(self, all) {
                eprintln!("[engine] {e}; no start-of-battle abilities");
            }
        }
    }
    pub fn send_in(&mut self, side: usize, mon: Mon) {
        self.enter(side, mon);
        // Cmd_switchineffects' abilities (INTIMIDATE) on the new engine (D-222); today's rules have none (D-221).
        if let Some(all) = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self)) {
            if let Err(e) = crate::engine::switch_in_effects(self, all, side) {
                eprintln!("[engine] {e}; no switch-in abilities");
            }
        }
        // E-1b (#98's read): one that fainted on SPIKES as it came in takes the faint path at once
        // (BattleScript_SpikesOnTargetFainted: tryfaintmon, getexp, HandleFaintedMon): the field then sends in the next
        // one, or the battle ends, as after any faint.
        if self.mons[side].hp == 0 && self.winner.is_none() {
            self.resolve_faint(&Data::source(), side ^ 1);
        }
    }
    /// Cmd_givepaydaymoney (battle_script_commands.c 7064-7080), at a battle the player won (BattleScript_PayDayMoneyAnd
    /// PickUpItems): PAY DAY's coins times gBattleStruct->moneyMultiplier (an AMULET COIN's two), with FireRed's line,
    /// once. The money to add; 0 when none was scattered.
    pub fn give_payday(&mut self) -> u32 {
        let coins = u32::from(std::mem::take(&mut self.payday_money)) * if self.prize_doubled { 2 } else { 1 };
        if coins != 0 {
            self.log.push(format!("RED picked up {}!", crate::money(coins)));
        }
        coins
    }
    /// The player's action that is not a move (a run that failed, a ball thrown): ClearFuryCutterDestinyBondGrudge
    /// (battle_util.c 3041-3046: the FURY CUTTER count, DESTINY BOND, GRUDGE) and HandleAction_ActionFinished's clearing
    /// of what last landed on the user and its type (battle_main.c 4467-4468).
    pub fn end_action_by_player(&mut self) {
        self.fury_cutter[0] = 0;
        self.mons[0].status2 &= !(1 << 25);
        self.mons[0].status3 &= !(1 << 14); // STATUS3_GRUDGE
        self.last_landed[0] = None;
        self.last_hit_type[0] = 0;
    }
    /// KNOCK OFF's record (gWishFutureKnock.knockedOffMons): the party slot in battle on `side` lost its item for the
    /// battle. Kept on the Battle by side and party slot, as FireRed keeps it, so a switch out and back in never undoes it.
    pub fn knock_off_active(&mut self, side: usize) {
        self.knocked_off_slots[side] |= 1 << self.party_active[side].min(7);
        self.mons[side].held_item = None;
        self.mons[side].knocked_off = true;
    }
    /// The party slot in battle on `side` (Battle::party_active), and Cmd_switchindataupdate's KNOCK OFF check
    /// (battle_script_commands.c 4487-4491): a Pokemon of a slot whose item was knocked off comes in with none. Every
    /// way a Pokemon comes in sets its slot here (the field's switches, the engine's forced switch).
    pub fn set_active(&mut self, side: usize, slot: usize) {
        self.party_active[side] = slot;
        if self.knocked_off_slots[side] & (1 << slot.min(7)) != 0 {
            self.mons[side].held_item = None;
            self.mons[side].knocked_off = true;
        }
    }
    /// The coming in alone (SwitchInClearSetData, Cmd_switchindataupdate), without the switch-in effects: `send_in`
    /// is this and then Cmd_switchineffects. A forced switch says "was dragged out!" between the two.
    /// SwitchInClearSetData after BATON PASS (battle_main.c 2380-2440): the newcomer keeps the stat stages, CONFUSION,
    /// FOCUS ENERGY, SUBSTITUTE, ESCAPE_PREVENTION and CURSED of status2, and LEECH SEED (with its battler), the sure hit,
    /// PERISH SONG, ROOTED, MUD SPORT and WATER SPORT of status3; a foe's sure hit on it lasts its turn out
    /// (STATUS3_ALWAYS_HITS_TURN(2)) instead of ending. Everything else is a plain coming in (Battle::enter).
    pub fn enter_passing(&mut self, side: usize, mon: Mon) {
        let (stages, status2, status3) = (self.mons[side].stages, self.mons[side].status2, self.mons[side].status3);
        let foe_aims = self.sure_hit_by[side ^ 1] == Some(side) && self.mons[side ^ 1].status3 & (0b11 << 3) != 0;
        self.enter(side, mon);
        let new = &mut self.mons[side];
        new.stages = stages;
        new.status2 = status2 & (0b111 | 1 << 20 | 1 << 24 | 1 << 26 | 1 << 28);
        new.status3 = status3 & (0b11 | 1 << 2 | 0b11 << 3 | 1 << 5 | 1 << 10 | 1 << 16 | 1 << 17);
        if foe_aims {
            self.mons[side ^ 1].status3 = (self.mons[side ^ 1].status3 & !(0b11 << 3)) | (2 << 3);
            self.sure_hit_by[side ^ 1] = Some(side);
        }
    }
    pub fn enter(&mut self, side: usize, mon: Mon) {
        self.came_in[side] = Some(mon.clone());
        self.last_printed[side] = None;
        // Cmd_switchineffects' ITEMEFFECT_ON_SWITCH_IN: an AMULET COIN coming in doubles the prize for the battle.
        self.prize_doubled |= mon.double_prize;
        self.mons[side] = mon;
        let new = &mut self.mons[side];
        new.stages = [6; 7];
        new.status2 = 0;
        new.status3 = 0;
        new.last_move = None;
        // SwitchInClearSetData (battle_main.c 2398-2402): no move has landed on the newcomer.
        self.last_landed[side] = None;
        self.last_hit_type[side] = 0;
        self.last_hit_by[side] = None;
        let other = &mut self.mons[side ^ 1];
        other.status2 &= !((1 << 26) | (1 << (16 + side)) | (0b111 << 13)); // ESCAPE_PREVENTION, INFATUATED_WITH, WRAPPED
        if self.sure_hit_by[side ^ 1] == Some(side) {
            other.status3 &= !(0b11 << 3);
            self.sure_hit_by[side ^ 1] = None;
        }
        self.wrapped_move[side ^ 1] = None;
        self.protect_uses[side] = 0;
        self.rollout_timer[side] = 0;
        self.fury_cutter[side] = 0;
        self.truant[side] = false;
        self.recharge_timer[side] = 0;
        self.sure_hit_by[side] = None;
        self.charge_timer[side] = 0;
        self.disabled_move[side] = None;
        self.disable_timer[side] = 0;
        self.choiced_move[side] = None;
        self.taunt_timer[side] = 0;
        self.stockpile[side] = 0;
        self.stockpile_gain[side] = [0; 2];
        self.encored_move[side] = None;
        self.encore_pos[side] = 0;
        self.encore_timer[side] = 0;
        self.first_turn[side] = 2;
        self.last_resulting_move[side] = None;
        // E-1b: a SUBSTITUTE and a PERISH SONG count leave with the Pokemon (no BATON PASS yet).
        (self.substitute_hp[side], self.perish_timer[side]) = (0, 0);
        self.last_taken[side] = None;
        self.mons[side].status2 &= !(1 << 24);
        self.mons[side].status3 &= !(1 << 5);
        self.locked_move[side] = None;
        self.protected[side] = false;
        self.endured[side] = false;
        self.physical_dmg[side] = 0;
        self.special_dmg[side] = 0;
    }
    /// A switch by choice in the middle of a turn: `send_in`, with isFirstTurn one higher. FireRed sets it to 2 at
    /// every send-in and counts it down at the end of the turn (TurnValuesCleanUp in BattleTurnPassed, after the
    /// fainted ones are replaced, and once before turn 1). Today's turn code (shared with today's rules) counts it
    /// down as the next turn starts instead (clear_flinches), which for a lead and for a Pokémon sent in between
    /// turns gives the same values. A switch by choice comes before that countdown, so it starts at 3 here to read
    /// what FireRed reads: 2 at the end of the turn it came in (no SPEED BOOST), 1 through its first turn of its
    /// own (FAKE OUT works), 0 after. M4 note 20: the countdown moves to the turn's end when the turn code is
    /// rebuilt, and this goes back to `send_in`.
    pub fn switch_in(&mut self, side: usize, mon: Mon) {
        self.send_in(side, mon);
        self.first_turn[side] = 3;
    }
    /// Cmd_switchoutabilities (battle_script_commands.c 9196-9212) for the Pokémon leaving by choice or by
    /// BATTLE STYLE SHIFT (BattleScript_DoSwitchOut 3063, BattleScript_FaintedMonTryChoose 2860; not one that
    /// fainted): NATURAL CURE clears its status, silently. Only on the new engine (the switch on and the battle
    /// its, D-222); today's rules are not patched (D-221). Call it before the leaving Pokémon is written back.
    pub fn switch_out_abilities(&mut self, side: usize) {
        let engine = crate::engine::active().is_some() && self.flags & 3 == 3 && crate::engine::battle_whole(self);
        if engine && self.mons[side].ability == 30 {
            self.mons[side].status = 0;
        }
    }
    /// Cmd_datahpupdate's record of a hit (battle_script_commands.c 1824-1853): the HP it took from `side`, dealt
    /// by `by`, as physical or special.
    pub fn record_hit(&mut self, side: usize, by: usize, dealt: u16, physical: bool) {
        if physical {
            self.physical_dmg[side] = dealt;
            self.physical_by[side] = by;
        } else {
            self.special_dmg[side] = dealt;
            self.special_by[side] = by;
        }
    }
    /// OpponentHandleChooseMove (battle_controller_opponent.c 115-150): the decision scripts only in a trainer
    /// battle (BATTLE_TYPE_TRAINER; the first battle is a trainer's too; SAFARI and ROAMER are not in the game
    /// yet). A wild foe draws Random() & 3 until the slot holds a move, each draw made, and uses it. Today's rules
    /// had asked the scripts for wild foes too, which is not FireRed's and stopped the battle on script lines
    /// that were not built (BL-3088).
    /// What the trainers' decisions see of the battle (AiView): the user is the foe (side 1), the target the
    /// player.
    pub fn ai_view(&self) -> AiView {
        let all = crate::engine::active();
        AiView {
            engine: all.is_some() && self.flags & 3 == 3 && crate::engine::battle_whole(self),
            recorded_ability: self.ability_record,
            side_status: [1, 0].map(|side| {
                u32::from(self.reflect_turns[side] != 0)
                    | u32::from(self.light_screen_turns[side] != 0) << 1
                    | u32::from(self.safeguard_turns[side] != 0) << 5
                    | u32::from(self.mist_turns[side] != 0) << 8
            }),
            turn: self.turn,
            user_limited: std::array::from_fn(|i| i < self.mons[1].moves.len() && self.is_limited(1, i)),
            disabled: [self.disabled_move[1].is_some(), self.disabled_move[0].is_some()],
            encored: [self.encored_move[1].is_some(), self.encored_move[0].is_some()],
            alive_others: [1, 0].map(|side| self.party_others[side].iter().filter(|(hp, _)| *hp != 0).count() as u8),
            party_status: [1, 0].map(|side| {
                let mut all = [u32::MAX; 6];
                let standing = std::iter::once((self.mons[side].hp, self.mons[side].status)).chain(self.party_others[side].iter().copied());
                for (slot, (hp, status)) in standing.take(6).enumerate() {
                    if hp != 0 {
                        all[slot] = status;
                    }
                }
                all
            }),
            target_abilities: all.map_or([0, 0], |all| crate::engine::kind_abilities(all, &self.mons[0])),
            weather: self.weather,
            damage_weather: if all.is_some() && crate::engine::weather_has_effect2(self) { self.weather } else { 0 },
            speed_weather: if all.is_some() && crate::engine::weather_has_effect(self) { self.weather } else { 0 },
            modern_status: self.modern_status,
            random_turn: self.random_turn,
            protect_uses: [self.protect_uses[1], self.protect_uses[0]],
            first_turn: [self.first_turn[1], self.first_turn[0]],
            stockpile: [self.stockpile[1], self.stockpile[0]],
            taunted: [self.taunt_timer[1] != 0, self.taunt_timer[0] != 0],
            hold_effect: [1, 0].map(|side| {
                all.and_then(|all| crate::engine::mon_held(all, &self.mons[side])).map_or_else(|| "HOLD_EFFECT_NONE".to_string(), |h| h.effect)
            }),
            used_item: [1, 0].map(|side| self.used_held_item[side].clone().unwrap_or_else(|| "ITEM_NONE".to_string())),
        }
    }
    fn foe_choice(&mut self, data: &Data) -> Result<usize, String> {
        // A trainer's Pokemon chooses by FireRed's decision scripts; while a comparison case is told (MA-0), the case
        // names the choice for a trainer too ("foe_slot"), as the simulator's battles have no decision scripts.
        if !self.is_wild && !TELLING.with(std::cell::Cell::get) {
            let view = self.ai_view();
            let ai = choose_in(data, &self.mons[1], &self.mons[0], &mut self.rng, self.split, view)?;
            let slot = ai.slot;
            self.last_ai = Some(ai);
            return Ok(slot);
        }
        self.last_ai = None;
        if self.mons[1].moves.is_empty() {
            return Err("The wild Pok\u{e9}mon has no move".into());
        }
        loop {
            // MA-0: a case names the foe's choice ("foe_slot", the slot of its "move N").
            let slot = usize::from(self.rng.told("foe_slot", |v| v.as_u64().unwrap_or(0) as u16) & 3);
            if slot < self.mons[1].moves.len() {
                return Ok(slot);
            }
            // A told slot the foe does not have would be drawn the same forever (review F2): the case is wrong.
            if TELLING.with(std::cell::Cell::get) {
                return Err(format!("the case's foe_slot {slot} is not one of the foe's {} moves", self.mons[1].moves.len()));
            }
        }
    }
    /// CheckMoveLimitations' answer (battle_util.c 361-404): every move out of PP, DISABLEd, (TORMENT) the last
    /// one used, (TAUNT) without power, (IMPRISON) known to the other side's IMPRISON user or (CHOICE BAND) not the
    /// move it holds to.
    fn no_usable_move(&self, side: usize) -> bool {
        (0..self.mons[side].moves.len()).all(|i| self.mons[side].pp[i] == 0 || self.is_limited(side, i))
    }
    /// Whether DISABLE, TORMENT, TAUNT, ENCORE or a CHOICE BAND rules out slot `i` of `side` (CheckMoveLimitations
    /// without PP).
    pub(crate) fn is_limited(&self, side: usize, i: usize) -> bool {
        self.is_disabled(side, i) || self.is_tormented_out(side, i) || self.is_taunted_out(side, i) || self.is_encored_out(side, i)
            || self.is_imprisoned(side, i) || self.is_choiced_out(side, i) || self.is_old_rules_out(side, i) || self.is_rules_out(side, i)
    }
    /// MW-1 (MA-W): an added move the engine does not claim under this battle's rules (with MODERN BATTLES off, every
    /// added move) stays in its slot with its PP and cannot be chosen.
    pub(crate) fn is_rules_out(&self, side: usize, i: usize) -> bool {
        self.mons[side].moves.get(i).is_some_and(|m| {
            crate::added_moves::is_added(m) && !crate::engine::active().is_some_and(|all| crate::engine::claims(all, m, self.split))
        })
    }
    /// E-1c (D-368 point 2): the two sets of battle code are never mixed in one battle. In a battle today's rules play
    /// (one whose Pokemon has an ability not built whole, D-222) a move outside today's battle data cannot be chosen:
    /// they cannot play it, and the engine never plays half a battle. (None of the 55 kinds that battle today can
    /// bring that about.)
    pub(crate) fn is_old_rules_out(&self, side: usize, i: usize) -> bool {
        static TODAY: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
        let on_engine = crate::engine::active().is_some() && self.flags & 3 == 3 && crate::engine::battle_whole(self);
        !on_engine
            && crate::engine::active().is_some()
            && self.mons[side].moves.get(i).is_some_and(|m| m != STRUGGLE && !TODAY.get_or_init(|| Data::source().moves.into_keys().collect()).contains(m))
    }
    /// CHOICE BAND in CheckMoveLimitations (battle_util.c 397-399) and TrySetCantSelectMoveBattleScript (345-351): while
    /// its holder (it still holds one) is held to a move, every other move. MOVE_UNAVAILABLE is never stored here.
    pub(crate) fn is_choiced_out(&self, side: usize, i: usize) -> bool {
        self.choiced_move[side].as_ref().is_some_and(|c| self.mons[side].moves.get(i) != Some(c))
            && crate::engine::active()
                .filter(|_| self.flags & 3 == 3)
                .and_then(|all| crate::engine::mon_held(all, &self.mons[side]))
                .is_some_and(|h| h.effect == "HOLD_EFFECT_CHOICE_BAND")
    }
    /// VARIOUS_UPDATE_CHOICE_MOVE_ON_LVL_UP (battle_script_commands.c 6098-6117): after a move is forgotten for a new
    /// one in battle, the hold ends if the move it held to is gone.
    pub fn update_choice_after_learning(&mut self, side: usize) {
        if self.choiced_move[side].as_ref().is_some_and(|c| !self.mons[side].moves.contains(c)) {
            self.choiced_move[side] = None;
        }
    }
    /// ENCORE in CheckMoveLimitations (battle_util.c 394-396): while it runs, every move but the encored one.
    fn is_encored_out(&self, side: usize, i: usize) -> bool {
        self.encore_timer[side] != 0 && self.mons[side].moves.get(i) != self.encored_move[side].as_ref()
    }
    /// The slot ENCORE chooses for `side` (HandleTurnActionSelectionState, battle_main.c 3155-3160; the move
    /// still in its slot, 3994-3997).
    pub(crate) fn encore_slot(&self, side: usize) -> Option<usize> {
        let id = self.encored_move[side].as_ref()?;
        (self.mons[side].moves.get(self.encore_pos[side]) == Some(id)).then_some(self.encore_pos[side])
    }
    /// Whether TORMENT keeps slot `i` of `side` from use: the move it used last (gLastMoves, here
    /// last_resulting_move: no called move is built, so gChosenMove is gCurrentMove), never STRUGGLE.
    fn is_tormented_out(&self, side: usize, i: usize) -> bool {
        self.mons[side].status2 & (1 << 31) != 0
            && self.mons[side].moves.get(i).is_some_and(|m| m != STRUGGLE && self.last_resulting_move[side].as_ref() == Some(m))
    }
    /// Whether TAUNT keeps slot `i` of `side` from use: a move without power while its turns run (only the
    /// engine sets them, so the power is the engine's data).
    fn is_taunted_out(&self, side: usize, i: usize) -> bool {
        self.taunt_timer[side] != 0
            && self.mons[side].moves.get(i).is_some_and(|id| crate::engine::active().and_then(|all| all.moves.get(id)).is_some_and(|m| m.power == 0))
    }
    /// GetImprisonedMovesCount (battle_util.c 425-445): slot `i` of `side` is a move the other side's IMPRISON user
    /// knows (STRUGGLE never is).
    pub(crate) fn is_imprisoned(&self, side: usize, i: usize) -> bool {
        let other = 1 - side;
        self.mons[other].status3 & STATUS3_IMPRISONED_OTHERS != 0
            && self.mons[side].moves.get(i).is_some_and(|m| m != STRUGGLE && self.mons[other].moves.contains(m))
    }
    /// Whether slot `i` of `side` is the move DISABLE shut off.
    fn is_disabled(&self, side: usize, i: usize) -> bool {
        self.disabled_move[side].as_deref().is_some_and(|m| self.mons[side].moves.get(i).map(String::as_str) == Some(m))
    }
    /// STRUGGLE for `side` this turn (BL-3091): a slot of its own, gone at the turn's end (drop_struggle). The
    /// player's "has no moves left!" is said once the turn's lines start (play).
    fn take_struggle(&mut self, side: usize) -> usize {
        self.mons[side].moves.push(STRUGGLE.into());
        self.mons[side].pp.push(1);
        self.mons[side].moves.len() - 1
    }
    /// STRUGGLE's slot taken away again at the end of a turn (no PP is spent on it, HITMARKER_NO_PPDEDUCT).
    fn drop_struggle(&mut self) {
        for m in &mut self.mons {
            if m.moves.last().map(String::as_str) == Some(STRUGGLE) {
                m.moves.pop();
                m.pp.pop();
            }
        }
    }
    /// STRUGGLE's recoil on today's rules (BattleScript_EffectRecoil, MOVE_EFFECT_RECOIL_25: a quarter of what it
    /// dealt, at least 1; ROCK HEAD does not stop it for STRUGGLE): "is hit with recoil!"; the battle ends if a
    /// side faints. The recoil script's tryfaintmon for the user runs before the target's; with both last
    /// Pokemon down checkteamslost gives LOST and WON, B_OUTCOME_DREW, which ends as a loss
    /// (battle_script_commands.c 3385-3413, battle_main.c 585): the player's side is checked first. True when it
    /// ended.
    fn struggle_recoil(&mut self, data: &Data, actor: usize, dealt: u16) -> bool {
        let foe = actor ^ 1;
        let recoil = (dealt / 4).max(1).min(self.mons[actor].hp);
        self.mons[actor].hp -= recoil;
        self.log.push(format!("{} is hit with recoil! {recoil} damage", self.mons[actor].name));
        let _ = foe;
        if self.mons[0].hp == 0 && self.mons[1].hp == 0 {
            self.resolve_both_down(data, actor);
            return true;
        }
        if self.mons[0].hp == 0 {
            self.resolve_faint(data, 1);
            return true;
        }
        if self.mons[1].hp == 0 {
            self.resolve_faint(data, 0);
            return true;
        }
        false
    }
    /// CancelMultiTurnMoves: no more locked move, rampage, uproar or bide.
    fn cancel_multi_turn(&mut self, side: usize) {
        self.rollout_timer[side] = 0;
        self.fury_cutter[side] = 0;
        self.mons[side].status2 &= !((1 << 12) | (0b11 << 10) | 0x70 | (0b11 << 8));
        self.mons[side].status3 &= !SEMI_INVULNERABLE;
    }
    /// CANCELLER_RECHARGE: the turn after a recharge move goes to recharging.
    fn recharge_stops(&mut self, actor: usize) -> bool {
        if self.mons[actor].status2 & (1 << 22) == 0 {
            return false;
        }
        self.mons[actor].status2 &= !(1 << 22);
        self.recharge_timer[actor] = 0;
        self.cancel_multi_turn(actor);
        self.log.push(format!("{} must recharge!", self.mons[actor].name));
        true
    }
    fn thaw_for_move(&mut self, actor: usize, effect: &str) {
        if effect == "EFFECT_THAW_HIT" && self.mons[actor].status & (1 << 5) != 0 {
            self.mons[actor].status &= !(1 << 5);
            self.log
                .push(format!("{} thawed out!", self.mons[actor].name));
        }
    }
    fn thaw_from_fire_hit(
        &mut self,
        mv: &Move,
        attacker: usize,
        target: usize,
        damage: u16,
        no_effect: bool,
    ) {
        if attacker != target
            && mv.move_type == 10
            && damage != 0
            && !no_effect
            && self.mons[target].hp != 0
            && self.mons[target].status & (1 << 5) != 0
        {
            self.mons[target].status &= !(1 << 5);
            self.log
                .push(format!("{} thawed out!", self.mons[target].name));
        }
    }
    fn sleep_move_blocked(&mut self, foe: usize) -> bool {
        let foe_name = self.mons[foe].name.clone();
        if self.mons[foe].ability == 43 {
            self.log
                .push(format!("{foe_name}'s Soundproof blocks Sing!"));
        } else if self.mons[foe].status2 & (1 << 24) != 0 {
            self.log.push("But it failed!".into());
        } else if self.mons[foe].status & 7 != 0 {
            self.log.push(format!("{foe_name} is already asleep!"));
        } else if self.mons.iter().any(|mon| mon.status2 & 0x70 != 0)
            || matches!(self.mons[foe].ability, 15 | 72)
        {
            self.log.push(format!("{foe_name} stayed awake!"));
        } else if self.mons[foe].status != 0 {
            self.log.push("But it failed!".into());
        } else {
            return false;
        }
        true
    }
    fn apply_sleep(&mut self, foe: usize) {
        self.mons[foe].status = u32::from((self.rng.next() & 3) + 2);
        self.log
            .push(format!("{} fell asleep!", self.mons[foe].name));
    }
    fn set_safeguard(&mut self, actor: usize) -> bool {
        if self.safeguard_turns[actor] != 0 {
            self.log.push("But it failed!".into());
            return false;
        }
        self.safeguard_turns[actor] = 5;
        self.log.push(if actor == 0 {
            "Your team became cloaked in a mystical veil!".into()
        } else {
            "The foe's team became cloaked in a mystical veil!".into()
        });
        true
    }
    fn tick_safeguard(&mut self) {
        for side in 0..2 {
            if self.safeguard_turns[side] == 0 {
                continue;
            }
            self.safeguard_turns[side] -= 1;
            if self.safeguard_turns[side] == 0 {
                self.log.push(if side == 0 {
                    "Your team's Safeguard faded!".into()
                } else {
                    "The foe's Safeguard faded!".into()
                });
            }
        }
    }
    /// Both last Pokemon down after `first`'s move: DESTINY BOND's taker (tryfaintmon BS_ATTACKER inside
    /// BattleScript_DestinyBondTakesLife runs before the target's BattleScript_FaintTarget, battle_script_commands.c
    /// 2870-2893) or STRUGGLE's user (its recoil's tryfaintmon first) faints first, then the other; checkteamslost
    /// gives DREW, a loss (battle_main.c 585).
    /// Whether a battle goes on after this turn's faints: every side with its Pokemon down has another able to come
    /// in (FireRed's gBattleOutcome stays 0: checkteamslost). A wild foe has no other.
    fn battle_goes_on(&self) -> bool {
        (0..2).all(|side| self.mons[side].hp != 0 || self.party_others[side].iter().any(|(hp, _)| *hp != 0))
    }
    /// A turn on the engine in which a Pokemon fainted (BL-3144; BattleTurnPassed, battle_main.c 2953-2969). The faint
    /// and its experience come first, in the move's own script (tryfaintmon); then, while the battle's outcome is
    /// undecided, the end of the turn's effects run for those standing (poison, weather, LEECH SEED, WISH, YAWN...:
    /// engine::end_of_turn_effects), a faint they cause resolved after; HandleWishPerishSongOnTurnEnd (FUTURE SIGHT,
    /// DOOM DESIRE) and the turn's number wait for the replacement (after_replacement). `actor`: whose move it was, the
    /// first down when both went down in it.
    fn resolve_turn_faints(&mut self, data: &Data, actor: usize) -> Result<(), String> {
        let goes_on = self.battle_goes_on();
        let down = [self.mons[0].hp == 0, self.mons[1].hp == 0];
        if down[0] && down[1] {
            self.resolve_both_down(data, actor);
        } else if down[0] {
            self.resolve_faint(data, 1);
        } else {
            self.resolve_faint(data, 0);
        }
        if !goes_on {
            return Ok(());
        }
        // An engine error stops the battle with its name, as at every other step (#92 read): never swallowed.
        if let Some(all) = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self)) {
            crate::engine::end_of_turn_effects(self, all)?;
            self.end_turn_owed = true;
        }
        // One the end of the turn took down too (poison after the other's faint): its faint as well.
        if !down[0] && self.mons[0].hp == 0 {
            self.resolve_faint(data, 1);
        } else if !down[1] && self.mons[1].hp == 0 {
            self.resolve_faint(data, 0);
        }
        Ok(())
    }
    /// After a fainted Pokemon's replacement has come in (the field's send-in): the rest of the turn a faint ended
    /// (BL-3144), HandleWishPerishSongOnTurnEnd and the turn's number (engine::turn_end_wishes), so a FUTURE SIGHT due
    /// at that place hits the newcomer, as in FireRed; a faint it causes is resolved here. Nothing owed, nothing done.
    pub fn after_replacement(&mut self, data: &Data) -> Result<(), String> {
        if !std::mem::take(&mut self.end_turn_owed) {
            return Ok(());
        }
        // An engine error is the caller's to show (#92 read): never swallowed.
        if let Some(all) = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self)) {
            crate::engine::turn_end_wishes(self, all)?;
            if self.mons[0].hp == 0 {
                self.resolve_faint(data, 1);
            } else if self.mons[1].hp == 0 {
                self.resolve_faint(data, 0);
            }
        }
        Ok(())
    }
    fn resolve_both_down(&mut self, data: &Data, first: usize) {
        self.log.push(format!("{} fainted.", self.mons[first].name));
        if first == 1 {
            self.resolve_faint(data, 1);
        } else {
            self.winner = Some(1);
            let won = if self.is_wild { "Wild Pokémon won!" } else { "RIVAL won!" };
            self.log.push(format!("{} fainted. {won}", self.mons[1].name));
        }
    }
    fn resolve_faint(&mut self, data: &Data, winner: usize) {
        let fainted = winner ^ 1;
        self.winner = Some(winner);
        self.log.push(format!(
            "{} fainted. {}",
            self.mons[fainted].name,
            if winner == 0 {
                "You won!"
            } else if self.is_wild {
                "Wild Pokémon won!"
            } else {
                "RIVAL won!"
            }
        ));
        if winner != 0 {
            return;
        }
        // Cmd_getexp: the yield split evenly between the participants still standing, at least 1 each;
        // no traded bonus, Exp Share or item. The field credits the benched participants (D-42).
        let rival_idx = data
            .species
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&self.mons[1].species))
            .unwrap_or(1);
        let player_idx = data
            .species
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&self.mons[0].species))
            .unwrap_or(0);
        let base_exp = data.species[rival_idx].exp_yield * self.mons[1].level as u32 / 7;
        let standing = self.benched_standing + u32::from(self.mons[0].hp > 0);
        // The held items of Cmd_getexp and MonGainEVs on the new engine's battles (D-275; today's rules are not
        // patched, D-221): EXP SHARE (its holders on the team share half), LUCKY EGG, MACHO BRACE, and the EV caps.
        // The benched participants and holders are the field's (exp_share, exp_share_holder).
        let engine = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self));
        let held = engine.and_then(|all| crate::engine::mon_held(all, &self.mons[0])).filter(|h| crate::engine_items::built(Some(h)));
        // Under the EXP. SHARE row ON the item does nothing (ES-4): no holder halves anyone's share.
        let held = held.filter(|h| !(self.team_share && h.effect == "HOLD_EFFECT_EXP_SHARE"));
        let holds_share = self.mons[0].hp > 0 && held.as_ref().is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE");
        let via_exp_share = if engine.is_some() && !self.team_share { self.bench_exp_shares + u32::from(holds_share) } else { 0 };
        let (share, share_exp) = crate::engine_items::exp_shares(base_exp, standing, via_exp_share);
        (self.exp_share, self.exp_share_holder, self.exp_items) = (share, share_exp, engine.is_some());
        let gain = crate::engine_items::exp_gained(share, share_exp, true, held.as_ref(), !self.is_wild);
        // A participant that fainted gets nothing.
        if self.mons[0].hp == 0 {
            return;
        }
        self.mons[0].experience += gain;
        let yields = data.species[rival_idx].ev_yield;
        if engine.is_some() {
            self.mons[0].evs = crate::engine_items::gain_evs(self.mons[0].evs, yields, held.as_ref());
        } else {
            for i in 0..6 {
                self.mons[0].evs[i] += yields[i];
            }
        }
        let p_name = self.mons[0].name.clone();
        self.log
            .push(format!("{p_name} gained {gain} experience points!"));
        for level in self.mons[0].gain_levels(data, player_idx) {
            self.log.push(format!("{p_name} grew to level {level}!"));
        }
    }
    fn end_turn_status_damage(&mut self, data: &Data) {
        // M3 (hidden switch): the engine's end of the turn, in the source's order (engine::end_of_turn); then the
        // faints, the first in that order resolved (M4 note 10 for both at once).
        // D-222: only in a battle whose Pokémon all have abilities built whole, as at the two move seams.
        if let Some(all) = crate::engine::active().filter(|_| self.flags & 3 == 3 && crate::engine::battle_whole(self)) {
            match crate::engine::end_of_turn(self, all) {
                Ok(()) => {
                    if self.mons[0].hp == 0 {
                        self.resolve_faint(data, 1);
                    } else if self.mons[1].hp == 0 {
                        self.resolve_faint(data, 0);
                    }
                    return;
                }
                Err(e) => {
                    eprintln!("[engine] {e}; the old end of the turn instead");
                }
            }
        }
        for battler in 0..2 {
            if self.mons[battler].hp == 0 {
                continue;
            }
            // ENDTURN_LEECH_SEED: the seeded one loses an eighth of its most HP (at least 1) and the one that
            // seeded it gains what it lost, while both stand (LIQUID OOZE is the new engine's).
            let seed = self.mons[battler].status3;
            let seeder = (seed & 0b11) as usize;
            if seed & (1 << 2) != 0 && self.mons[seeder].hp != 0 {
                let lost = (self.mons[battler].stats[0] / 8).max(1).min(self.mons[battler].hp);
                self.mons[battler].hp -= lost;
                self.mons[seeder].hp = (self.mons[seeder].hp + lost).min(self.mons[seeder].stats[0]);
                self.log.push(format!("{}'s health is sapped by LEECH SEED! {lost} damage", self.mons[battler].name));
                if self.mons[battler].hp == 0 {
                    self.resolve_faint(data, battler ^ 1);
                    break;
                }
            }
            let (damage, cause) = if self.mons[battler].status & (1 << 3) != 0 {
                ((self.mons[battler].stats[0] / 8).max(1), "poison")
            } else if self.mons[battler].status & (1 << 7) != 0 {
                let base = (self.mons[battler].stats[0] / 16).max(1);
                if self.mons[battler].status & 0xf00 != 0xf00 {
                    self.mons[battler].status += 1 << 8;
                }
                let counter = ((self.mons[battler].status & 0xf00) >> 8) as u16;
                (base.saturating_mul(counter), "poison")
            } else if self.mons[battler].status & (1 << 4) != 0 {
                ((self.mons[battler].stats[0] / 8).max(1), "its burn")
            } else {
                continue;
            };
            self.mons[battler].hp = self.mons[battler].hp.saturating_sub(damage);
            self.log.push(format!(
                "{} is hurt by {cause}! {damage} damage",
                self.mons[battler].name,
            ));
            if self.mons[battler].hp == 0 {
                self.resolve_faint(data, battler ^ 1);
                break;
            }
        }
        if self.winner.is_none() {
            self.tick_safeguard();
        }
    }
    pub fn enemy_turn(&mut self, data: &Data) -> Result<(), String> {
        let out = self.enemy_turn_with(data);
        self.drop_struggle();
        out
    }
    fn enemy_turn_with(&mut self, data: &Data) -> Result<(), String> {
        if self.winner.is_some() || self.mons[0].hp == 0 || self.mons[1].hp == 0 {
            return Ok(());
        }
        let slot = match self.locked_slot(1) {
            Some(slot) => slot,
            None if self.no_usable_move(1) => self.take_struggle(1),
            // ENCORE sets the move with no choice (battle_main.c 3155-3160): the AI is never asked and draws nothing
            // (it runs only from OpponentHandleChooseMove, battle_controller_opponent.c 1350-1359).
            None => match self.encore_slot(1) {
                Some(slot) => {
                    self.last_ai = None;
                    slot
                }
                None => self.foe_choice(data)?,
            },
        };
        self.turn = (self.turn + 1).min(255);
        self.clear_flinches();
        let id = self.mons[1].moves[slot].clone();
        self.chosen_move = [None, Some(id.clone())];
        crate::engine::turn_starts(self)?;
        let mv = &data.move_data(&id).ok_or_else(|| format!("no data for {id}"))?;
        // M2 (hidden switch): a move whose whole script is built runs on the new engine, which checks what stops
        // a Pokémon before its move itself (attackcanceler, AtkCanceller_UnableToUseMove).
        let engine = crate::engine::active().filter(|all| self.flags & 3 == 3 && crate::engine::claims(all, &id, self.split) && crate::engine::battle_whole(self));
        if engine.is_none()
            && (self.sleep_stops(1)
                || self.freeze_stops(1, mv.effect == "EFFECT_THAW_HIT")
                || self.recharge_stops(1)
                || self.flinch_stops(1)
                || self.confusion_stops(1, data)
                || self.paralysis_stops(1))
        {
            self.last_resulting_move[1] = None;
            if self.winner.is_none() {
                self.end_turn_status_damage(data);
            }
            return Ok(());
        }
        if engine.is_none() {
            self.last_resulting_move[1] = Some(id.clone());
        }
        if engine.is_none() {
            self.thaw_for_move(1, &mv.effect);
        }
        if let Some(all) = engine {
            crate::engine::run_move_in_turn(self, all, 1, slot, false)?;
            if self.mons[0].hp == 0 || self.mons[1].hp == 0 {
                self.resolve_turn_faints(data, 1)?;
            } else {
                self.end_turn_status_damage(data);
            }
            return Ok(());
        }
        self.mons[1].pp[slot] = self.mons[1].pp[slot].saturating_sub(1);
        self.mons[1].last_move = Some(id.clone());
        self.used.push((self.log.len(), 1));
        self.log.push(format!(
            "{} used {}!",
            self.mons[1].name,
            id.trim_start_matches("MOVE_").replace('_', " ")
        ));
        if mv.effect == "EFFECT_SLEEP" && self.sleep_move_blocked(0) {
            self.end_turn_status_damage(data);
            return Ok(());
        }
        let (hit, critical) = accuracy_and_critical(
            mv,
            1,
            self.flags,
            &self.mons[1],
            &self.mons[0],
            &mut self.rng,
        );
        if !hit {
            self.log.push("The attack missed!".into());
            self.end_turn_status_damage(data);
            return Ok(());
        }
        if mv.power != 0 {
            let (base, effectiveness) = if id == STRUGGLE {
                (base_damage_as(&self.mons[1], &self.mons[0], self.move_power(mv), mv.move_type, critical, is_physical(self.split, mv)), 10)
            } else {
                typed_damage_as(
                    &self.mons[1],
                    &self.mons[0],
                    self.move_power(mv),
                    mv.move_type,
                    critical,
                    is_physical(self.split, mv),
                )
            };
            let random = (100 - self.rng.next() % 16) as u32;
            let damage = if base == 0 {
                0
            } else {
                (base * random / 100).max(1) as u16
            };
            let hp_before = self.mons[0].hp;
            self.mons[0].hp = self.mons[0].hp.saturating_sub(damage);
            self.taken_damage[0] += u32::from(damage);
            self.taken_by[0] = 1;
            let dealt = hp_before - self.mons[0].hp;
            self.record_hit(0, 1, dealt, is_physical(self.split, mv));
            self.log.push(format!(
                "{} damage{}",
                damage,
                if critical { " - critical hit!" } else { "" }
            ));
            self.log_effectiveness(effectiveness, 0);
            self.damaging_secondary(mv, 0, effectiveness == 0);
            self.thaw_from_fire_hit(mv, 1, 0, damage, effectiveness == 0);
            if self.apply_absorb(mv, 1, 0, dealt) {
                self.resolve_faint(data, 0);
                return Ok(());
            }
            if id == STRUGGLE && self.struggle_recoil(data, 1, dealt) {
                return Ok(());
            }
        } else {
            match mv.effect.as_str() {
                "EFFECT_ATTACK_DOWN" => {
                    if self.mons[0].stages[0] == 0 {
                        self.log.push("The stat cannot fall any lower!".into());
                    } else {
                        self.mons[0].stages[0] -= 1;
                        self.log
                            .push(format!("{}'s Attack fell!", self.mons[0].name));
                    }
                }
                "EFFECT_DEFENSE_DOWN" => {
                    if self.mons[0].stages[1] == 0 {
                        self.log.push("The stat cannot fall any lower!".into());
                    } else {
                        self.mons[0].stages[1] -= 1;
                        self.log
                            .push(format!("{}'s Defense fell!", self.mons[0].name));
                    }
                }
                "EFFECT_DEFENSE_UP" => {
                    if self.mons[1].stages[1] == 12 {
                        self.log
                            .push(format!("{}'s Defense won't go higher!", self.mons[1].name));
                    } else {
                        self.mons[1].stages[1] += 1;
                        self.log
                            .push(format!("{}'s Defense rose!", self.mons[1].name));
                    }
                }
                "EFFECT_RESTORE_HP" => {
                    self.restore_half_hp(1);
                }
                "EFFECT_DEFENSE_CURL" => self.defense_curl(1),
                "EFFECT_WATER_SPORT" => {
                    self.water_sport(1);
                }
                "EFFECT_TELEPORT" => {
                    if self.teleport(1) {
                        return Ok(());
                    }
                }
                "EFFECT_SPEED_DOWN" => {
                    if self.mons[0].stages[2] == 0 {
                        self.log.push("The stat cannot fall any lower!".into());
                    } else {
                        self.mons[0].stages[2] -= 1;
                        self.log
                            .push(format!("{}'s Speed fell!", self.mons[0].name));
                    }
                }
                "EFFECT_ACCURACY_DOWN" => {
                    if self.mons[0].stages[5] == 0 {
                        self.log.push("The stat cannot fall any lower!".into());
                    } else {
                        self.mons[0].stages[5] -= 1;
                        self.log
                            .push(format!("{}'s Accuracy fell!", self.mons[0].name));
                    }
                }
                "EFFECT_SLEEP" if self.safeguard_turns[0] != 0 => {
                    self.log.push("Safeguard protected the target!".into());
                }
                "EFFECT_SLEEP" => self.apply_sleep(0),
                "EFFECT_SAFEGUARD" => {
                    self.set_safeguard(1);
                }
                "EFFECT_PARALYZE" | "EFFECT_POISON" | "EFFECT_CONFUSE" => self.status_move(&mv, 0),
                _ => {}
            }
        }
        if self.mons[0].hp == 0 {
            self.resolve_faint(data, 1);
        } else {
            self.end_turn_status_damage(data);
        }
        Ok(())
    }
    pub fn play(&mut self, data: &Data, player_slot: usize) -> Result<(), String> {
        let out = self.play_with(data, player_slot);
        self.drop_struggle();
        out
    }
    fn play_with(&mut self, data: &Data, player_slot: usize) -> Result<(), String> {
        if self.winner.is_some() {
            return Err("Battle has ended; reset to play again".into());
        }
        let player_locked = self.locked_slot(0);
        // AreAllMovesUnusable (battle_util.c 405-424): with no move it can use, the player is told so and STRUGGLES
        // (HandleAction_UseMove, battle_main.c 3983-3988), whatever was chosen. Else ENCORE chooses its move
        // (battle_main.c 3155-3160), with no selection and so no refusal; a locked move goes before both.
        let encored = if player_locked.is_none() && !self.no_usable_move(0) { self.encore_slot(0) } else { None };
        let player_slot = match player_locked {
            None if self.no_usable_move(0) => self.take_struggle(0),
            None => encored.unwrap_or(player_slot),
            Some(slot) => slot,
        };
        let player_locked = player_locked.or(encored);
        if player_slot >= self.mons[0].moves.len() || (player_locked.is_none() && self.mons[0].pp[player_slot] == 0) {
            return Err("That move has no PP".into());
        }
        // TrySetCantSelectMoveBattleScript (battle_util.c 297-338): each limit sets the selection script, so the
        // last that applies is the one said (DISABLE, then TORMENT, then TAUNT).
        if player_locked.is_none() {
            let (name, m) = (self.mons[0].name.to_uppercase(), self.mons[0].moves[player_slot].trim_start_matches("MOVE_").replace('_', " "));
            let mut refusal = None;
            if self.is_disabled(0, player_slot) {
                refusal = Some(format!("{name}'s {m} is disabled!"));
            }
            if self.is_tormented_out(0, player_slot) {
                // Its branch alone calls CancelMultiTurnMoves (battle_util.c 317-321): the FURY CUTTER and ROLLOUT
                // counts end.
                self.cancel_multi_turn(0);
                refusal = Some(format!("{name} can't use the same move in a row due to the TORMENT!"));
            }
            if self.is_taunted_out(0, player_slot) {
                refusal = Some(format!("{name} can't use {m} after the TAUNT!"));
            }
            // E-1c (D-368): a move today's rules cannot play, in a battle they play.
            if self.is_old_rules_out(0, player_slot) {
                refusal = Some(format!("{name} can't use {m} in this battle yet!"));
            }
            // MW-1 (MA-W): an added move the rules do not claim; with MODERN BATTLES off, the row is named.
            if self.is_rules_out(0, player_slot) {
                let m = crate::added_moves::name(&self.mons[0].moves[player_slot]).unwrap_or(m.as_str());
                refusal = Some(if self.split { format!("{name} can't use {m} in this battle yet!") } else { format!("{name} can't use {m} without MODERN BATTLES!") });
            }
            // IMPRISON (339-344): sText_PkmnCantUseMoveSealed, "can't use the sealed X!".
            if self.is_imprisoned(0, player_slot) {
                refusal = Some(format!("{name} can't use the sealed {m}!"));
            }
            // CHOICE BAND (345-351), after IMPRISON: sText_ItemAllowsOnlyYMove with gCurrentMove the move
            // it holds to.
            if self.is_choiced_out(0, player_slot) {
                let held = self.choiced_move[0].as_deref().unwrap_or("").trim_start_matches("MOVE_").replace('_', " ");
                refusal = Some(format!("{}'s effect allows only {held} to be used!", self.mons[0].held_item_name.to_uppercase()));
            }
            if let Some(refusal) = refusal {
                return Err(refusal);
            }
        }
        let enemy_slot = match self.locked_slot(1) {
            Some(slot) => slot,
            None if self.no_usable_move(1) => self.take_struggle(1),
            None => match self.encore_slot(1) {
                Some(slot) => {
                    self.last_ai = None;
                    slot
                }
                None => self.foe_choice(data)?,
            },
        };
        let slots = [player_slot, enemy_slot];
        self.chosen_move = [Some(self.mons[0].moves[player_slot].clone()), Some(self.mons[1].moves[enemy_slot].clone())];
        self.turn = (self.turn + 1).min(255);
        self.clear_flinches();
        self.log.clear();
        self.log_starts = self.log_starts.wrapping_add(1);
        // BattleScript_NoMovesLeft's selection line (STRINGID_PKMNHASNOMOVESLEFT) for the player's STRUGGLE.
        if self.mons[0].moves.last().map(String::as_str) == Some(STRUGGLE) {
            self.log.push(format!("{} has no\nmoves left!", self.mons[0].name.to_uppercase()));
        }
        crate::engine::turn_starts(self)?;
        let p_mv = &self.mons[0].moves[slots[0]];
        let e_mv = &self.mons[1].moves[slots[1]];
        // Today's rules know one priority move, QUICK ATTACK; with the new engine on, every move has FireRed's
        // (gBattleMoves[].priority: PROTECT, DETECT and ENDURE +3, ...), whichever engine runs it.
        let engine_on = crate::engine::active().filter(|_| self.flags & 3 == 3);
        let priority = |id: &str| match engine_on {
            Some(all) => all.moves.get(id).map_or(0, |m| m.priority),
            None => i32::from(id == "MOVE_QUICK_ATTACK"),
        };
        let p_prio = priority(p_mv);
        let e_prio = priority(e_mv);
        // Weather is only ever up on the new engine (its moves set it); today's rules see 0.
        let weather = if self.mons.iter().any(|m| m.hp != 0 && matches!(m.ability, 13 | 77)) { 0 } else { self.weather };
        // With the held items on the engine's path (MACHO BRACE, QUICK CLAW; D-275).
        let held = |side: usize| engine_on.filter(|_| crate::engine::battle_whole(self)).and_then(|_| engine_held(&self.mons[side]));
        let p_speed = strike_speed(&self.mons[0], weather, held(0).as_ref(), self.random_turn, self.modern_status);
        let e_speed = strike_speed(&self.mons[1], weather, held(1).as_ref(), self.random_turn, self.modern_status);
        let first = if p_prio != e_prio {
            if p_prio > e_prio {
                0
            } else {
                1
            }
        } else if p_speed < e_speed {
            1
        } else if p_speed == e_speed {
            (self.rng.next() & 1) as usize
        } else {
            0
        };
        // A faint on the engine ends the actions; resolved with the end of the turn after the loop (BL-3144).
        let mut engine_faint: Option<usize> = None;
        for actor in [first, first ^ 1] {
            let foe = actor ^ 1;
            if self.mons[actor].hp == 0 || self.mons[foe].hp == 0 {
                break;
            }
            let id = self.mons[actor].moves[slots[actor]].clone();
            let mv = &data.move_data(&id).ok_or_else(|| format!("no data for {id}"))?;
            // M2 (hidden switch): a move whose whole script is built runs on the new engine, past the first
            // battle's tutorial (which keeps its own lines); the engine checks what stops a Pokémon before its
            // move itself (attackcanceler, AtkCanceller_UnableToUseMove), the old stops are for the rest.
            let engine = crate::engine::active().filter(|all| self.flags & 3 == 3 && crate::engine::claims(all, &id, self.split) && crate::engine::battle_whole(self));
            if engine.is_none()
                && (self.sleep_stops(actor)
                    || self.freeze_stops(actor, mv.effect == "EFFECT_THAW_HIT")
                    || self.recharge_stops(actor)
                    || self.flinch_stops(actor)
                    || self.confusion_stops(actor, data)
                    || self.paralysis_stops(actor))
            {
                // gLastResultingMoves for today's rules (the engine's moveend sets it for its moves): a stopped
                // turn leaves MOVE_UNAVAILABLE, a move that goes ahead is the move.
                self.last_resulting_move[actor] = None;
                continue;
            }
            if engine.is_none() {
                self.last_resulting_move[actor] = Some(id.clone());
            }
            if engine.is_none() {
                self.thaw_for_move(actor, &mv.effect);
            }
            if let Some(all) = engine {
                // HandleAction_UseMove (battle_main.c 3994-3999): an ENCORE set earlier this turn takes hold now, as
                // long as the move is still in its slot; a locked move and STRUGGLE go first.
                let slot = if self.locked_slot(actor).is_some() || self.mons[actor].moves.get(slots[actor]).map(String::as_str) == Some(STRUGGLE) {
                    slots[actor]
                } else {
                    self.encore_slot(actor).unwrap_or(slots[actor])
                };
                crate::engine::run_move_in_turn(self, all, actor, slot, actor == first)?;
                // A faint ends the turn's actions; the end of the turn and the faint are resolved after the loop
                // (resolve_turn_faints, BL-3144).
                if self.mons[0].hp == 0 || self.mons[1].hp == 0 {
                    engine_faint = Some(actor);
                    break;
                }
                if self.winner.is_some() {
                    break;
                }
                continue;
            }
            self.mons[actor].pp[slots[actor]] -= 1;
            self.mons[actor].last_move = Some(id.clone());
            self.used.push((self.log.len(), actor));
            self.log.push(format!(
                "{} used {}!",
                self.mons[actor].name,
                id.trim_start_matches("MOVE_").replace('_', " ")
            ));
            if mv.effect == "EFFECT_SLEEP" && self.sleep_move_blocked(foe) {
                continue;
            }
            // Cmd_accuracycheck tests gBattleMoves[ACC_CURR_MOVE=0].power BEFORE
            // resolving the current move. MOVE_NONE has power 0: preserve this
            // original first-battle quirk, rather than 'fixing' its RNG calls.
            let (hit, critical) = accuracy_and_critical(
                mv,
                actor,
                self.flags,
                &self.mons[actor],
                &self.mons[foe],
                &mut self.rng,
            );
            if !hit {
                self.log.push("The attack missed!".into());
                continue;
            }
            if mv.power != 0 {
                // Cmd_critcalc consumes Random even while tutorial flag gates crits.
                let (base, effectiveness) = if id == STRUGGLE {
                    (base_damage_as(&self.mons[actor], &self.mons[foe], self.move_power(mv), mv.move_type, critical, is_physical(self.split, mv)), 10)
                } else {
                    typed_damage_as(
                        &self.mons[actor],
                        &self.mons[foe],
                        self.move_power(mv),
                        mv.move_type,
                        critical,
                        is_physical(self.split, mv),
                    )
                };
                let random = (100 - self.rng.next() % 16) as u32;
                let damage = if base == 0 {
                    0
                } else {
                    (base * random / 100).max(1) as u16
                };
                let hp_before = self.mons[foe].hp;
                self.mons[foe].hp = self.mons[foe].hp.saturating_sub(damage);
                self.taken_damage[foe] += u32::from(damage);
                self.taken_by[foe] = actor;
                let dealt = hp_before - self.mons[foe].hp;
                self.record_hit(foe, actor, dealt, is_physical(self.split, mv));
                self.log.push(format!(
                    "{} damage{}",
                    damage,
                    if critical { " - critical hit!" } else { "" }
                ));
                self.log_effectiveness(effectiveness, foe);
                self.damaging_secondary(mv, foe, effectiveness == 0);
                self.thaw_from_fire_hit(mv, actor, foe, damage, effectiveness == 0);
                if self.apply_absorb(mv, actor, foe, dealt) {
                    self.resolve_faint(data, foe);
                    break;
                }
                if id == STRUGGLE && self.struggle_recoil(data, actor, dealt) {
                    break;
                }
                if actor == 0 && self.flags & 1 == 0 {
                    self.flags |= 1;
                    self.log
                        .push("OAK: Inflicting damage is key to any battle.".into());
                }
            } else {
                match mv.effect.as_str() {
                    "EFFECT_ATTACK_DOWN" => {
                        if self.mons[foe].stages[0] == 0 {
                            self.log.push("The stat cannot fall any lower!".into());
                        } else {
                            self.mons[foe].stages[0] -= 1;
                            self.log
                                .push(format!("{}'s Attack fell!", self.mons[foe].name));
                            if actor == 0 && self.flags & 2 == 0 {
                                self.flags |= 2;
                                self.log.push(
                                    "OAK: Lowering the foe's stats can put you at an advantage."
                                        .into(),
                                );
                            }
                        }
                    }
                    "EFFECT_DEFENSE_DOWN" => {
                        if self.mons[foe].stages[1] == 0 {
                            self.log.push("The stat cannot fall any lower!".into());
                        } else {
                            self.mons[foe].stages[1] -= 1;
                            self.log
                                .push(format!("{}'s Defense fell!", self.mons[foe].name));
                            if actor == 0 && self.flags & 2 == 0 {
                                self.flags |= 2;
                                self.log.push(
                                    "OAK: Lowering the foe's stats can put you at an advantage."
                                        .into(),
                                );
                            }
                        }
                    }
                    "EFFECT_DEFENSE_UP" => {
                        if self.mons[actor].stages[1] == 12 {
                            self.log.push(format!(
                                "{}'s Defense won't go higher!",
                                self.mons[actor].name
                            ));
                        } else {
                            self.mons[actor].stages[1] += 1;
                            self.log
                                .push(format!("{}'s Defense rose!", self.mons[actor].name));
                        }
                    }
                    "EFFECT_RESTORE_HP" => {
                        self.restore_half_hp(actor);
                    }
                    "EFFECT_DEFENSE_CURL" => self.defense_curl(actor),
                    "EFFECT_WATER_SPORT" => {
                        self.water_sport(actor);
                    }
                    "EFFECT_TELEPORT" => {
                        if self.teleport(actor) {
                            break;
                        }
                    }
                    "EFFECT_SPEED_DOWN" => {
                        if self.mons[foe].stages[2] == 0 {
                            self.log.push("The stat cannot fall any lower!".into());
                        } else {
                            self.mons[foe].stages[2] -= 1;
                            self.log
                                .push(format!("{}'s Speed fell!", self.mons[foe].name));
                            if actor == 0 && self.flags & 2 == 0 {
                                self.flags |= 2;
                                self.log.push(
                                    "OAK: Lowering the foe's stats can put you at an advantage."
                                        .into(),
                                );
                            }
                        }
                    }
                    "EFFECT_ACCURACY_DOWN" => {
                        if self.mons[foe].stages[5] == 0 {
                            self.log.push("The stat cannot fall any lower!".into());
                        } else {
                            self.mons[foe].stages[5] -= 1;
                            self.log
                                .push(format!("{}'s Accuracy fell!", self.mons[foe].name));
                            if actor == 0 && self.flags & 2 == 0 {
                                self.flags |= 2;
                                self.log.push(
                                    "OAK: Lowering the foe's stats can put you at an advantage."
                                        .into(),
                                );
                            }
                        }
                    }
                    // Cmd_setseeded (battle_script_commands.c): already seeded, it "evaded the attack!"; a GRASS
                    // target is not affected; else it is seeded for the user (STATUS3_LEECHSEED and the user's
                    // battler in the low bits). Today's rules had no arm for it and stopped the turn (BL-3087).
                    "EFFECT_LEECH_SEED" => {
                        if self.mons[foe].status3 & (1 << 2) != 0 {
                            self.log.push(format!("{} evaded the attack!", self.mons[foe].name));
                        } else if self.mons[foe].types.contains(&12) {
                            self.log.push(format!("It doesn't affect {}...", self.mons[foe].name));
                        } else {
                            self.mons[foe].status3 = (self.mons[foe].status3 & !0b11) | (1 << 2) | actor as u32;
                            self.log.push(format!("{} was seeded!", self.mons[foe].name));
                        }
                    }
                    "EFFECT_SLEEP" if self.safeguard_turns[foe] != 0 => {
                        self.log.push("Safeguard protected the target!".into());
                    }
                    "EFFECT_SLEEP" => self.apply_sleep(foe),
                    "EFFECT_SAFEGUARD" => {
                        self.set_safeguard(actor);
                    }
                    "EFFECT_PARALYZE" | "EFFECT_POISON" | "EFFECT_CONFUSE" => self.status_move(&mv, foe),
                    // BattleScript_EffectSplash (battle_scripts_1.s 1168-1177): STRINGID_BUTNOTHINGHAPPENED (BL-3115).
                    "EFFECT_SPLASH" => self.log.push("But nothing happened!".into()),
                    _ => return Err("Unsupported move effect".into()),
                }
            }
            if self.mons[foe].hp == 0 {
                self.resolve_faint(data, actor);
                break;
            }
            if self.winner.is_some() {
                break;
            }
        }
        if let Some(actor) = engine_faint {
            self.resolve_turn_faints(data, actor)?;
        } else if self.winner.is_none() {
            self.end_turn_status_damage(data);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_battle_box_names_each_status_as_firered_does() {
        let mut m = Battle::new(&Data::source(), 1).mons[0].clone();
        for (status, label) in [(0, None), (2, Some("SLP")), (1 << 3, Some("PSN")), (1 << 7, Some("PSN")), (1 << 4, Some("BRN")), (1 << 5, Some("FRZ")), (1 << 6, Some("PAR"))] {
            m.status = status;
            assert_eq!(m.status_label(), label, "status {status:#x}");
        }
    }
    #[test]
    fn matches_original_c_ai_and_damage_vectors() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../data/battle-reference.json")).unwrap();
        let d = Data::source();
        for row in vectors["ai"].as_array().unwrap() {
            let v: Vec<u32> = row
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u32)
                .collect();
            let mut b = Battle::new(&d, v[0] * 73 + v[1] * 9 + v[2]);
            b.mons[0].hp = v[0] as u16;
            b.mons[0].stages[1] = v[1] as u8;
            b.mons[1].stages[0] = v[2] as u8;
            let ai = choose(&d, &b.mons[1], &b.mons[0], &mut b.rng).unwrap();
            assert_eq!(
                [
                    ai.slot as u32,
                    ai.scores[0] as u32,
                    ai.scores[1] as u32,
                    b.rng.state,
                    b.rng.calls
                ],
                [v[3], v[4], v[5], v[6], v[7]],
                "C AI fixture {v:?}"
            );
        }
        for row in vectors["damage"].as_array().unwrap() {
            let v: Vec<u32> = row
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u32)
                .collect();
            let mut b = Battle::new(&d, 0);
            b.mons[0].stats[1] = v[0] as u16;
            b.mons[1].stats[2] = v[1] as u16;
            b.mons[0].stages[0] = v[3] as u8;
            b.mons[1].stages[1] = v[3] as u8;
            assert_eq!(
                base_damage(&b.mons[0], &b.mons[1], 40, 0, v[2] == 2),
                v[4],
                "C damage fixture {v:?}"
            );
        }
        // BL-2968 batch 1: the same formula at the new moves' powers (10-80), a level-20 attacker.
        let at_power = vectors["damage_power"].as_array().unwrap();
        assert!(at_power.len() >= 6 * 12 * 12 * 2);
        for row in at_power {
            let v: Vec<u32> = row.as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as u32).collect();
            let mut b = Battle::new(&d, 0);
            b.mons[0].level = 20;
            b.mons[0].stats[1] = v[1] as u16;
            b.mons[1].stats[2] = v[2] as u16;
            b.mons[0].stages[0] = 6;
            b.mons[1].stages[1] = 6;
            assert_eq!(base_damage(&b.mons[0], &b.mons[1], v[0] as u16, 0, v[3] == 2), v[4], "C damage-at-power fixture {v:?}");
        }
        for row in vectors["checks"].as_array().unwrap() {
            let v: Vec<u32> = row
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u32)
                .collect();
            let b = Battle::new(&d, v[0]);
            let mut rng = b.rng;
            let mv = &d.moves[&b.mons[v[2] as usize].moves[v[3] as usize]];
            let actor = v[2] as usize;
            let (hit, crit) = accuracy_and_critical(
                mv,
                actor,
                v[1] as u8,
                &b.mons[actor],
                &b.mons[actor ^ 1],
                &mut rng,
            );
            assert_eq!(
                [hit as u32, crit as u32, rng.state, rng.calls],
                [v[4], v[5], v[6], v[7]],
                "C checks fixture {v:?}"
            );
        }
        for row in vectors["stats"].as_array().unwrap() {
            let v: Vec<u16> = row
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u16)
                .collect();
            let mut m = Mon::create(&d, v[0] as usize, [v[2]; 6], [v[3]; 6], v[4] as u32);
            m.level = v[1];
            m.recalculate(&d, v[0] as usize);
            assert_eq!(m.stats, &v[5..11], "C stat fixture {v:?}");
        }
    }
    #[test]
    fn original_fixture_stats_and_moves() {
        let d = Data::source();
        let b = Battle::new(&d, 0);
        assert_eq!(b.mons[0].stats, [20, 11, 10, 13, 12, 11]);
        assert_eq!(b.mons[1].stats, [19, 9, 9, 9, 10, 11]);
        assert_eq!(b.mons[1].moves, ["MOVE_TACKLE", "MOVE_TAIL_WHIP"]);
        assert_eq!(d.moves["MOVE_TACKLE"].power, 35);
        assert_eq!(d.moves["MOVE_TACKLE"].accuracy, 95);
    }
    #[test]
    fn original_ai_exercises_every_lowered_stage_and_hp() {
        let d = Data::source();
        for hp in 1..=20 {
            for defense in 0..=6 {
                for attack in 0..=6 {
                    let mut b = Battle::new(&d, hp * 73 + defense * 9 + attack);
                    b.mons[0].hp = hp as u16;
                    b.mons[0].stages[1] = defense as u8;
                    b.mons[1].stages[0] = attack as u8;
                    let ai = choose(&d, &b.mons[1], &b.mons[0], &mut b.rng).unwrap();
                    assert!(ai.slot < 2);
                }
            }
        }
    }
    #[test]
    fn battle_can_finish_and_reset_without_touching_exploration() {
        let d = Data::source();
        for seed in 0..100 {
            let mut b = Battle::new(&d, seed);
            for _ in 0..35 {
                if b.winner.is_some() {
                    break;
                }
                b.play(&d, 0).unwrap();
            }
            assert!(b.winner.is_some());
        }
    }
    #[test]
    fn pp_exhaustion_is_rejected_without_rng_or_state_changes() {
        let d = Data::source();
        let mut b = Battle::new(&d, 5);
        b.mons[0].pp[0] = 0;
        assert!(b.play(&d, 0).is_err());
        assert_eq!(b.rng.calls, 0);
        assert_eq!(b.turn, 0);
    }
    #[test]
    fn first_battle_victory_awards_original_exp_ev_and_level() {
        let d = Data::source();
        let mut b = Battle::new(&d, 0x1234);
        while b.winner.is_none() {
            b.play(&d, 0).unwrap();
        }
        assert_eq!(b.winner, Some(0));
        assert_eq!(b.mons[0].experience, 205);
        assert_eq!(b.mons[0].level, 6);
        assert_eq!(b.mons[0].evs, [0, 0, 1, 0, 0, 0]);
        assert_eq!(b.mons[0].stats, [22, 13, 12, 14, 14, 12]);
        assert!(b.play(&d, 0).is_err());
    }
    /// D-42: experience is split evenly between the participants still standing (Cmd_getexp).
    #[test]
    fn experience_is_shared_between_standing_participants() {
        let d = Data::source();
        let mut b = Battle::new(&d, 0x1234);
        let before = b.mons[0].experience;
        b.benched_standing = 1;
        while b.winner.is_none() {
            b.play(&d, 0).unwrap();
        }
        assert_eq!(b.winner, Some(0));
        let foe = d.species.iter().position(|s| s.name.eq_ignore_ascii_case(&b.mons[1].name)).unwrap();
        let base = d.species[foe].exp_yield * u32::from(b.mons[1].level) / 7;
        // Two standing: half each (Cmd_getexp's *exp, what the field gives the benched one), then the trainer-battle
        // bonus.
        assert_eq!(b.exp_share, (base / 2).max(1));
        assert_eq!(b.exp_share_holder, 0, "no EXP SHARE");
        assert_eq!(b.mons[0].experience, before + b.exp_share * 150 / 100);
    }
    /// D-44: levels follow the kind's growth curve, one at a time, stats and HP with them.
    #[test]
    fn levels_follow_the_kinds_growth_curve() {
        let d = Data::source();
        let kinds: std::collections::HashSet<usize> = d.species.iter().map(|s| s.growth).collect();
        assert!(kinds.len() > 1, "every kind on one curve: growth not imported");
        let mut b = Battle::new(&d, 0x1234);
        let index = d.species.iter().position(|s| s.name.eq_ignore_ascii_case(&b.mons[0].name)).unwrap();
        let table = d.growth_tables[d.species[index].growth].clone();
        let m = &mut b.mons[0];
        let (level, hp, max) = (m.level, m.hp, m.stats[0]);
        // Banked experience for three more levels.
        m.experience = table[usize::from(level) + 3] + 1;
        assert_eq!(m.gain_levels(&d, index), vec![level + 1, level + 2, level + 3]);
        assert!(m.stats[0] > max);
        assert_eq!(m.hp, hp + (m.stats[0] - max));
        // Nothing more until the next threshold.
        assert!(m.gain_levels(&d, index).is_empty());
    }
    /// D-42: FireRed refuses a switch while trapped, in its own words.
    #[test]
    fn trapped_pokemon_cannot_be_switched_out() {
        let d = Data::source();
        let mut b = Battle::new(&d, 1);
        assert_eq!(b.switch_blocked(), None);
        b.mons[0].status2 |= 1 << 26; // Mean Look
        assert!(b.switch_blocked().unwrap().ends_with("can't be switched out!"));
        b.mons[0].status2 = 0;
        b.mons[0].status3 |= 1 << 10; // Ingrain
        assert!(b.switch_blocked().unwrap().ends_with("can't be switched out!"));
        b.mons[0].status3 = 0;
        b.mons[1].ability = 23;
        assert!(b.switch_blocked().unwrap().ends_with("'s SHADOW TAG prevents switching!"));
    }
    #[test]
    fn player_can_lose_without_exp_or_ev_rewards() {
        let d = Data::source();
        let mut b = Battle::new(&d, 0x1234);
        while b.winner.is_none() {
            b.play(&d, 1).unwrap();
        }
        assert_eq!(b.winner, Some(1));
        assert_eq!(b.mons[0].hp, 0);
        assert_eq!(b.mons[0].experience, 135);
        assert_eq!(b.mons[0].evs, [0; 6]);
    }
    #[test]
    fn all_three_starters_can_battle_and_sync() {
        let d = Data::source();
        let core_data = crate::core::Data::source();
        let mut rng = crate::core::Rng {
            state: 0x12345678,
            calls: 0,
        };
        // Starters: Bulbasaur (1), Charmander (4), Squirtle (7)
        let starters = [1u16, 4u16, 7u16];
        for species_id in starters {
            let mut mon = crate::core::Pokemon::create(
                &core_data,
                &mut rng,
                species_id,
                5,
                31,
                None,
                crate::core::OtId::Player,
                12345,
            )
            .unwrap();
            let battle_mon = Mon::from_pokemon(&d, &core_data, &mon).unwrap();
            assert_eq!(battle_mon.level, 5);
            assert!(battle_mon.hp > 0);
            assert!(!battle_mon.moves.is_empty());

            // Rival mon (e.g. Squirtle at index 1)
            let rival_mon = Mon::create(&d, 1, [0; 6], [0; 6], d.rival_personality);
            let mut b = Battle::from_matchup(&d, battle_mon, rival_mon, 0x5678);
            while b.winner.is_none() {
                b.play(&d, 0).unwrap();
            }
            assert!(b.winner.is_some());
            b.mons[0].sync_to_pokemon(&mut mon);
            assert_eq!(mon.level as u16, b.mons[0].level);
            assert_eq!(mon.experience, b.mons[0].experience);
        }
    }
    #[test]
    fn amulet_coin_marks_the_participant_for_double_prize() {
        let battle_data = Data::source();
        let core_data = crate::core::Data::source();
        let mut rng = crate::core::Rng {
            state: 0x12345678,
            calls: 0,
        };
        let mut mon = crate::core::Pokemon::create(
            &core_data,
            &mut rng,
            core_data.id("SPECIES_CHARMANDER").unwrap(),
            5,
            31,
            None,
            crate::core::OtId::Player,
            12345,
        )
        .unwrap();
        mon.held_item = core_data.id("ITEM_AMULET_COIN").unwrap();
        let participant = Mon::from_pokemon(&battle_data, &core_data, &mon).unwrap();
        assert!(participant.double_prize);
        // Part 5c (battle_util.c 2535-2537): the prize stays doubled once a holder came in, even if it leaves, and a
        // foe's coin counts too; without one it is not.
        let plain = Mon::from_pokemon(&battle_data, &core_data, &crate::core::Pokemon { held_item: 0, ..mon.clone() }).unwrap();
        let mut b = Battle::new(&battle_data, 1);
        b.begin();
        assert!(!b.prize_doubled, "no coin");
        b.send_in(0, participant.clone());
        b.send_in(0, plain.clone());
        assert!(b.prize_doubled, "the holder came in, then left");
        let mut foe = Battle::new(&battle_data, 1);
        foe.mons[1] = participant;
        foe.begin();
        assert!(foe.prize_doubled, "the foe's lead holds one");
    }
    /// MIMIC's slot is the battle's only: after the battle the party Pokemon keeps its own move and its PP there.
    #[test]
    fn a_mimicked_slot_is_not_written_back() {
        let battle_data = Data::source();
        let core_data = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 0x2468ace0, calls: 0 };
        let mut mon = crate::core::Pokemon::create(&core_data, &mut rng, core_data.id("SPECIES_PIDGEY").unwrap(), 5, 31, None, crate::core::OtId::Player, 12345).unwrap();
        let (moves, pp) = (mon.moves, mon.pp);
        let mut fighter = Mon::from_pokemon(&battle_data, &core_data, &mon).unwrap();
        fighter.moves[0] = "MOVE_TACKLE".into();
        fighter.pp[0] = 3;
        fighter.mimicked = 1;
        if fighter.pp.len() > 1 {
            fighter.pp[1] = 0;
        }
        fighter.sync_to_pokemon(&mut mon);
        assert_eq!((mon.moves, mon.pp[0]), (moves, pp[0]), "slot 1 is the party's own");
        if fighter.pp.len() > 1 {
            assert_eq!(mon.pp[1], 0, "an unmimicked slot's PP goes back");
        }
    }
    /// Cmd_removeitem sends REQUEST_HELDITEM_BATTLE 0 at once: an item used up in battle is gone from the party
    /// Pokemon after it; one kept stays.
    #[test]
    fn an_item_used_up_in_battle_is_gone_after_it() {
        let battle_data = Data::source();
        let core_data = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 0x2468ace0, calls: 0 };
        let mut mon = crate::core::Pokemon::create(&core_data, &mut rng, core_data.id("SPECIES_PIDGEY").unwrap(), 5, 31, None, crate::core::OtId::Player, 12345).unwrap();
        let oran = core_data.id("ITEM_ORAN_BERRY").unwrap();
        mon.held_item = oran;
        let mut fighter = Mon::from_pokemon(&battle_data, &core_data, &mon).unwrap();
        assert_eq!(fighter.held_item.as_deref(), Some("ITEM_ORAN_BERRY"));
        fighter.sync_to_pokemon(&mut mon);
        assert_eq!(mon.held_item, oran, "kept through a battle that did not use it");
        fighter.held_item = None;
        fighter.sync_to_pokemon(&mut mon);
        assert_eq!(mon.held_item, 0, "eaten in battle: gone after it");
    }
    #[test]
    fn poison_sting_and_end_turn_poison_follow_source_order() {
        let data = Data::source();
        let core_data = crate::core::Data::source();
        let mut core_rng = crate::core::Rng {
            state: 0x12345678,
            calls: 0,
        };
        let charmander = crate::core::Pokemon::create(
            &core_data,
            &mut core_rng,
            core_data.id("SPECIES_CHARMANDER").unwrap(),
            5,
            31,
            Some(0),
            crate::core::OtId::Player,
            12345,
        )
        .unwrap();
        let bulbasaur = crate::core::Pokemon::create(
            &core_data,
            &mut core_rng,
            core_data.id("SPECIES_BULBASAUR").unwrap(),
            5,
            31,
            Some(0),
            crate::core::OtId::Player,
            12345,
        )
        .unwrap();
        let player = Mon::from_pokemon(&data, &core_data, &charmander).unwrap();
        let immune = Mon::from_pokemon(&data, &core_data, &bulbasaur).unwrap();
        assert!(!player.poison_immune);
        assert!(immune.poison_immune);

        let seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 100 <= 30
            })
            .unwrap();
        let weedle = Mon::create_at_level(&data, 8, 9, [0; 6], [0; 6], 0);
        let mut battle = Battle::from_matchup(&data, player, weedle.clone(), seed);
        battle.damaging_secondary(&data.moves["MOVE_POISON_STING"], 0, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[0].status, 1 << 3);
        let before = battle.mons[0].hp;
        battle.end_turn_status_damage(&data);
        assert_eq!(
            battle.mons[0].hp,
            before - (battle.mons[0].stats[0] / 8).max(1)
        );

        let mut protected = Battle::from_matchup(&data, immune, weedle, seed);
        protected.damaging_secondary(&data.moves["MOVE_POISON_STING"], 0, false);
        assert_eq!(protected.rng.calls, 1);
        assert_eq!(protected.mons[0].status, 0);

        protected.mons[0].poison_immune = false;
        protected.mons[0].status = 1 << 7;
        let before = protected.mons[0].hp;
        protected.end_turn_status_damage(&data);
        assert_eq!(protected.mons[0].status & 0xf00, 1 << 8);
        assert_eq!(
            protected.mons[0].hp,
            before - (protected.mons[0].stats[0] / 16).max(1)
        );

        protected.mons[0].status = 0;
        protected.mons[1].status = 1 << 3;
        protected.mons[1].hp = 1;
        let experience = protected.mons[0].experience;
        protected.end_turn_status_damage(&data);
        assert_eq!(protected.winner, Some(0));
        assert!(protected.mons[0].experience > experience);
    }
    #[test]
    fn wild_battle_catch_and_flee_mechanics() {
        let d = Data::source();
        let player_mon = Mon::create(&d, 0, [31; 6], [0; 6], 0); // Charmander Lv 5
        let wild_pidgey = Mon::create_at_level(&d, 3, 3, [15; 6], [0; 6], 1234); // Pidgey Lv 3

        let mut b = Battle::wild(&d, player_mon.clone(), wild_pidgey.clone(), 255, 0x1111);
        assert!(b.is_wild);
        assert_eq!(b.mons[1].name, "Pidgey");
        assert_eq!(b.mons[1].level, 3);

        // Flee should succeed when player is faster (Charmander Speed 13 vs Pidgey Lv 3)
        assert!(b.flee());
        assert!(b.fled);
        assert_eq!(b.winner, Some(2));

        // A Master Ball always succeeds.
        let mut b2 = Battle::wild(&d, player_mon, wild_pidgey, 255, 0x2222);
        assert!(b2.catch(1).unwrap());
        assert!(b2.caught);
        assert_eq!(b2.winner, Some(0));

        // Trainer battle should reject flee and catch
        let mut trainer_b = Battle::new(&d, 0x3333);
        assert!(!trainer_b.flee());
        assert!(!trainer_b.catch(4).unwrap());
    }

    /// BL-3119 (CT-6a to CT-6j, research\catch-formula-modern.md): the Modern catch's value against hand-worked
    /// numbers (most HP 100, full HP, catch rate 45, a POKe BALL: (300 - 200) * 45 * 4096 / 300 = 61440, X 15); the
    /// low-level bonus ((36 - 10) / 10 at level 5) and the status (2.5 asleep) multiply it; the NEST BALL rounds its
    /// (41 - level) / 10 half up; 255 or more is certain, with no draw; a critical capture needs more than 30 kinds
    /// caught; with the row off FireRed's catch draws as before.
    #[test]
    fn the_modern_catch_formula_is_the_newest_generation_s() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0);
        let mut foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0);
        (foe.stats[0], foe.hp) = (100, 100);
        let fresh = |foe: &Mon| {
            let mut b = Battle::wild(&d, me.clone(), foe.clone(), 45, 7);
            b.modern_catch = true;
            b
        };
        assert_eq!(fresh(&foe).modern_value(4).unwrap(), 61440);
        let mut young = foe.clone();
        young.level = 5;
        assert_eq!(fresh(&young).modern_value(4).unwrap(), 61440 * 26 / 10);
        let mut asleep = foe.clone();
        asleep.status = 2;
        assert_eq!(fresh(&asleep).modern_value(4).unwrap(), 61440 * 25 / 10);
        assert_eq!(fresh(&young).modern_ball(8).unwrap(), (36 * 4096 + 5) / 10);
        // Certain at 255 or more: no draw.
        let mut weak = foe.clone();
        (weak.hp, weak.status) = (1, 2);
        let mut b = Battle::wild(&d, me.clone(), weak, 255, 7);
        b.modern_catch = true;
        assert!(b.catch(2).unwrap());
        assert_eq!(b.rng.calls, 0);
        // A critical capture: never with 30 kinds caught; some of 200 throws with 600 (catch rate 80, 1 HP, asleep: X about
        // 199, below the certain 255, so the critical draw is made).
        let mut near = foe.clone();
        (near.hp, near.status) = (1, 2);
        let crits = |kinds: u16| {
            (0..200u32)
                .filter(|seed| {
                    let mut b = Battle::wild(&d, me.clone(), near.clone(), 80, *seed);
                    b.modern_catch = true;
                    b.catch_context.kinds_caught = kinds;
                    let _ = b.catch(4).unwrap();
                    b.log.iter().any(|l| l == "A critical capture!")
                })
                .count()
        };
        assert_eq!(crits(30), 0);
        assert!(crits(600) > 0);
        // The row off: FireRed's catch, as before (the same draws for the same seed).
        let mut fire = Battle::wild(&d, me.clone(), foe.clone(), 45, 7);
        let mut again = Battle::wild(&d, me.clone(), foe.clone(), 45, 7);
        assert_eq!(fire.catch(4).unwrap(), again.catch(4).unwrap());
        assert_eq!(fire.rng.calls, again.rng.calls);
    }
    #[test]
    fn run_attempts_and_basic_ball_rng_follow_source_order() {
        let d = Data::source();
        let mut slow = Mon::create_at_level(&d, 0, 3, [0; 6], [0; 6], 0);
        let mut fast = Mon::create_at_level(&d, 3, 50, [31; 6], [0; 6], 0);
        slow.stats[3] = 1;
        fast.stats[3] = 255;
        let mut battle = Battle::wild(&d, slow.clone(), fast.clone(), 1, 0);
        assert!(!battle.flee());
        assert_eq!(battle.run_tries, 1);
        assert_eq!(battle.rng.calls, 1);
        battle.mons[0].always_run = true;
        assert!(battle.flee());
        assert_eq!(battle.run_tries, 1);
        assert_eq!(battle.rng.calls, 1);

        let mut guaranteed = Battle::wild(&d, slow.clone(), fast.clone(), 255, 0);
        guaranteed.mons[1].hp = 1;
        guaranteed.mons[1].status = 1;
        assert!(guaranteed.catch(4).unwrap());
        assert_eq!(guaranteed.rng.calls, 0);

        let mut hard = Battle::wild(&d, slow, fast, 1, 0);
        assert!(!hard.catch(4).unwrap());
        assert!(hard.rng.calls <= 4);
        assert!(hard.catch(5).is_err());

        let mut master = Battle::wild(&d, hard.mons[0].clone(), hard.mons[1].clone(), 3, 0);
        assert!(master.catch(1).unwrap());
        assert!(master.rng.calls > 0);
        assert!(master.rng.calls <= 4);
    }

    #[test]
    fn special_ball_multipliers_preserve_source_context_and_u8_order() {
        let data = Data::source();
        let player = Mon::create_at_level(&data, 0, 5, [31; 6], [0; 6], 0);
        let target = Mon::create_at_level(&data, 1, 5, [0; 6], [0; 6], 0);
        let mut battle = Battle::wild(&data, player, target, 45, 0);

        assert_eq!(battle.ball_multiplier(6).unwrap(), 10);
        assert_eq!(battle.ball_multiplier(7).unwrap(), 10);
        assert_eq!(battle.ball_multiplier(8).unwrap(), 35);
        assert_eq!(battle.ball_multiplier(9).unwrap(), 10);
        assert_eq!(battle.ball_multiplier(10).unwrap(), 10);
        assert_eq!(battle.ball_multiplier(11).unwrap(), 10);
        assert_eq!(battle.ball_multiplier(12).unwrap(), 10);
        assert!(battle.ball_multiplier(5).is_err());

        battle.set_catch_context(CatchContext {
            target_is_water_or_bug: true,
            underwater: true,
            target_previously_caught: true,
            ..CatchContext::default()
        });
        assert_eq!(battle.ball_multiplier(6).unwrap(), 30);
        assert_eq!(battle.ball_multiplier(7).unwrap(), 35);
        assert_eq!(battle.ball_multiplier(9).unwrap(), 30);

        battle.mons[1].level = 31;
        assert_eq!(battle.ball_multiplier(8).unwrap(), 10);
        battle.turn = 30;
        assert_eq!(battle.ball_multiplier(10).unwrap(), 40);
        battle.turn = 255;
        assert_eq!(battle.ball_multiplier(10).unwrap(), 9);

        battle.catch_rate = 255;
        battle.mons[1].hp = 1;
        battle.mons[1].status = 1;
        assert!(battle.catch(6).unwrap());
        assert_eq!(battle.mons[1].poke_ball, 6);
    }

    #[test]
    fn string_shot_speed_stage_changes_turn_order() {
        let data = Data::source();
        let player = Mon::create_at_level(&data, 0, 5, [31; 6], [0; 6], 0);
        let mut caterpie = Mon::create_at_level(&data, 5, 5, [0; 6], [0; 6], 0);
        caterpie.pp[0] = 0;

        let mut lowered = None;
        for seed in 0..256 {
            let mut battle = Battle::from_matchup(&data, player.clone(), caterpie.clone(), seed);
            battle.enemy_turn(&data).unwrap();
            if battle.mons[0].stages[2] == 5 {
                lowered = Some(battle);
                break;
            }
        }
        let lowered = lowered.expect("String Shot should hit for at least one deterministic seed");
        assert!(lowered
            .log
            .iter()
            .any(|line| line == "Charmander's Speed fell!"));

        let mut player = player;
        player.stats[3] = 12;
        player.stages[2] = 5;
        let mut caterpie = caterpie;
        caterpie.stats[3] = 10;
        caterpie.pp[0] = 35;
        caterpie.pp[1] = 0;
        let mut battle = Battle::from_matchup(&data, player, caterpie, 0);
        assert_eq!(effective_speed(&battle.mons[0]), 8);
        assert_eq!(effective_speed(&battle.mons[1]), 10);
        battle.play(&data, 0).unwrap();
        assert!(battle.log[0].starts_with("Caterpie used "));

        battle.mons[0].stages[2] = 6;
        battle.mons[0].status = 1 << 6;
        assert_eq!(effective_speed(&battle.mons[0]), 3);
    }

    #[test]
    fn harden_raises_defense_and_uses_no_accuracy_roll() {
        let data = Data::source();
        let harden = &data.moves["MOVE_HARDEN"];
        let mut rng = Rng { state: 7, calls: 0 };
        let fixture = Battle::new(&data, 0);
        assert_eq!(
            accuracy_and_critical(harden, 1, 0, &fixture.mons[1], &fixture.mons[0], &mut rng),
            (true, false)
        );
        assert_eq!(rng.calls, 0);

        let mut player_harden = Battle::new(&data, 11);
        player_harden.mons[0].moves[0] = "MOVE_HARDEN".into();
        player_harden.mons[0].pp[0] = harden.pp;
        player_harden.play(&data, 0).unwrap();
        assert_eq!(player_harden.mons[0].stages[1], 7);
        assert!(player_harden
            .log
            .iter()
            .any(|line| line == "Charmander's Defense rose!"));

        let mut capped = Battle::new(&data, 11);
        capped.mons[0].moves[0] = "MOVE_HARDEN".into();
        capped.mons[0].pp[0] = harden.pp;
        capped.mons[0].stages[1] = 12;
        capped.play(&data, 0).unwrap();
        assert_eq!(capped.mons[0].stages[1], 12);
        assert!(capped
            .log
            .iter()
            .any(|line| line == "Charmander's Defense won't go higher!"));

        let mut attacker = capped.mons[1].clone();
        attacker.level = 50;
        attacker.stats[1] = 100;
        let mut defender = capped.mons[0].clone();
        defender.stats[2] = 50;
        defender.stages[1] = 6;
        let before = base_damage(&attacker, &defender, 40, 0, false);
        defender.stages[1] = 7;
        assert!(base_damage(&attacker, &defender, 40, 0, false) < before);

        assert_eq!(data.species[6].types, [6, 6]);
        assert_eq!(data.moves["MOVE_SCRATCH"].move_type, 0);
        assert!(result_in_byte_list(&data, "AI_CV_DefenseUp_PhysicalTypes", "0").unwrap());
        assert!(!result_in_byte_list(&data, "AI_CV_DefenseUp_PhysicalTypes", "10").unwrap());

        for seed in 0..256 {
            let player = Mon::create_at_level(&data, 0, 5, [31; 6], [0; 6], 0);
            let metapod = Mon::create_at_level(&data, 6, 5, [0; 6], [0; 6], 0);
            let mut opponent_harden = Battle::from_matchup(&data, player, metapod, seed);
            opponent_harden.play(&data, 0).unwrap();
            opponent_harden.play(&data, 0).unwrap();
            assert_eq!(opponent_harden.mons[1].stages[1], 8);
            assert_eq!(
                opponent_harden.mons[0].last_move.as_deref(),
                Some("MOVE_SCRATCH")
            );
        }
    }

    #[test]
    fn sand_attack_changes_accuracy_with_source_stage_ratios() {
        let data = Data::source();
        let player = Mon::create_at_level(&data, 0, 5, [31; 6], [0; 6], 0);
        let mut pidgey = Mon::create_at_level(&data, 3, 3, [0; 6], [0; 6], 0);
        pidgey.pp[0] = 0;
        let mut battle = Battle::from_matchup(&data, player, pidgey, 0);
        battle.enemy_turn(&data).unwrap();
        assert_eq!(battle.mons[0].stages[5], 5);
        assert!(battle
            .log
            .iter()
            .any(|line| line == "Charmander's Accuracy fell!"));

        let scratch = &data.moves["MOVE_SCRATCH"];
        let mut saw_stage_miss = false;
        for seed in 0..1024 {
            let mut rng = Rng {
                state: seed,
                calls: 0,
            };
            let (hit, _) =
                accuracy_and_critical(scratch, 1, 0, &battle.mons[0], &battle.mons[1], &mut rng);
            if !hit {
                assert_eq!(rng.calls, 1);
                saw_stage_miss = true;
                break;
            }
        }
        assert!(saw_stage_miss);

        battle.mons[0].stages[5] = 6;
        battle.mons[1].stages[6] = 7;
        let mut rng = Rng {
            state: u32::MAX,
            calls: 0,
        };
        let _ = accuracy_and_critical(scratch, 1, 0, &battle.mons[0], &battle.mons[1], &mut rng);
        assert!(rng.calls >= 1);
    }

    #[test]
    fn generation_three_move_types_select_physical_or_special_stats() {
        let data = Data::source();
        assert_eq!(data.moves["MOVE_SCRATCH"].move_type, 0);
        assert_eq!(data.moves["MOVE_EMBER"].move_type, 10);

        let mut attacker = Mon::create_at_level(&data, 0, 50, [0; 6], [0; 6], 0);
        let mut defender = Mon::create_at_level(&data, 1, 50, [0; 6], [0; 6], 0);
        attacker.stats[1] = 1;
        attacker.stats[4] = 100;
        defender.stats[2] = 200;
        defender.stats[5] = 50;

        let physical = base_damage(&attacker, &defender, 40, 0, false);
        let special = base_damage(&attacker, &defender, 40, 10, false);
        assert_eq!(physical, 3);
        assert!(special > physical);

        attacker.stages[3] = 5;
        let lowered_special = base_damage(&attacker, &defender, 40, 10, false);
        assert!(lowered_special < special);
        assert!(base_damage(&attacker, &defender, 40, 10, true) > lowered_special);
    }

    #[test]
    fn stab_and_generation_three_type_chart_modify_damage_in_source_order() {
        let data = Data::source();
        let mut attacker = Mon::create_at_level(&data, 0, 50, [0; 6], [0; 6], 0);
        let mut defender = Mon::create_at_level(&data, 1, 50, [0; 6], [0; 6], 0);
        attacker.types = [10, 10]; // Fire
        defender.types = [12, 3]; // Grass / Poison
        let raw = base_damage(&attacker, &defender, 40, 10, false);
        let (damage, effectiveness) = typed_damage(&attacker, &defender, 40, 10, false);
        assert_eq!(damage, raw * 15 / 10 * 20 / 10);
        assert_eq!(effectiveness, 20);

        defender.types = [11, 11]; // Duplicate Water is only applied once.
        let (damage, effectiveness) = typed_damage(&attacker, &defender, 40, 10, false);
        assert_eq!(damage, raw * 15 / 10 * 5 / 10);
        assert_eq!(effectiveness, 5);

        attacker.types = [0, 0];
        defender.types = [7, 7]; // Normal cannot affect Ghost.
        assert_eq!(typed_damage(&attacker, &defender, 40, 0, false), (0, 0));

        attacker.types = [10, 10];
        defender.types = [12, 11]; // Fire's x2 and x0.5 cancel.
        assert_eq!(typed_damage(&attacker, &defender, 40, 10, false).1, 10);
    }

    #[test]
    fn ember_burn_uses_source_chance_immunity_damage_and_guts_rules() {
        let data = Data::source();
        let ember = &data.moves["MOVE_EMBER"];
        assert_eq!(ember.secondary_chance, 10);

        let attacker = Mon::create_at_level(&data, 0, 50, [0; 6], [0; 6], 0);
        let target = Mon::create_at_level(&data, 1, 50, [0; 6], [0; 6], 0);
        let seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 100 <= 10
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, attacker, target, seed);
        battle.damaging_secondary(ember, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status, 1 << 4);
        let before = battle.mons[1].hp;
        battle.end_turn_status_damage(&data);
        assert_eq!(battle.mons[1].hp, before - battle.mons[1].stats[0] / 8);
        assert!(battle
            .log
            .iter()
            .any(|line| line.contains("hurt by its burn")));

        let mut physical_user = battle.mons[0].clone();
        physical_user.stats[1] = 100;
        physical_user.stats[4] = 100;
        physical_user.status = 1 << 4;
        let mut defender = battle.mons[1].clone();
        defender.stats[2] = 50;
        defender.stats[5] = 50;
        let burned = base_damage(&physical_user, &defender, 40, 0, false);
        physical_user.status = 0;
        let healthy = base_damage(&physical_user, &defender, 40, 0, false);
        assert!(burned < healthy);
        physical_user.status = 1 << 4;
        assert_eq!(
            base_damage(&physical_user, &defender, 40, 10, false),
            healthy
        );
        physical_user.ability = 62;
        assert_eq!(
            base_damage(&physical_user, &defender, 40, 0, false),
            healthy
        );

        let mut fire_target = defender.clone();
        fire_target.types = [10, 10];
        fire_target.status = 0;
        let mut protected = Battle::from_matchup(&data, battle.mons[0].clone(), fire_target, seed);
        protected.damaging_secondary(ember, 1, false);
        assert_eq!(protected.rng.calls, 1);
        assert_eq!(protected.mons[1].status, 0);
        protected.mons[1].types = [11, 11];
        protected.mons[1].ability = 41;
        protected.rng = Rng {
            state: seed,
            calls: 0,
        };
        protected.damaging_secondary(ember, 1, false);
        assert_eq!(protected.rng.calls, 1);
        assert_eq!(protected.mons[1].status, 0);
    }

    #[test]
    fn thunder_shock_paralysis_uses_source_chance_speed_and_action_check() {
        let data = Data::source();
        let thunder_shock = &data.moves["MOVE_THUNDER_SHOCK"];
        assert_eq!(thunder_shock.secondary_chance, 10);
        let attacker = Mon::create_at_level(&data, 11, 5, [0; 6], [0; 6], 0);
        let target = Mon::create_at_level(&data, 0, 5, [0; 6], [0; 6], 0);
        let status_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 100 <= 10
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, attacker, target, status_seed);
        let original_speed = effective_speed(&battle.mons[1]);
        battle.damaging_secondary(thunder_shock, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status, 1 << 6);
        assert_eq!(effective_speed(&battle.mons[1]), original_speed / 4);

        battle.mons[1].status = 0;
        battle.mons[1].ability = 7;
        battle.rng = Rng {
            state: status_seed,
            calls: 0,
        };
        battle.damaging_secondary(thunder_shock, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status, 0);

        let stop_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 4 == 0
            })
            .unwrap();
        battle.mons[1].ability = 0;
        battle.mons[1].status = 1 << 6;
        battle.rng = Rng {
            state: stop_seed,
            calls: 0,
        };
        assert!(battle.paralysis_stops(1));
        assert_eq!(battle.rng.calls, 1);

        let mut saw_stopped_turn = false;
        for seed in 0..2048 {
            let mut fixture = Battle::new(&data, seed);
            fixture.mons[0].status = 1 << 6;
            let pp = fixture.mons[0].pp[0];
            fixture.play(&data, 0).unwrap();
            if fixture
                .log
                .iter()
                .any(|line| line == "Charmander is paralyzed! It can't move!")
            {
                assert_eq!(fixture.mons[0].pp[0], pp);
                assert_eq!(fixture.mons[0].last_move, None);
                saw_stopped_turn = true;
                break;
            }
        }
        assert!(saw_stopped_turn);
    }

    #[test]
    fn sing_sleep_uses_source_duration_prevention_and_wakeup_order() {
        let data = Data::source();
        let sing = &data.moves["MOVE_SING"];
        assert_eq!(sing.accuracy, 55);
        let sleeper = Mon::create_at_level(&data, 23, 5, [0; 6], [0; 6], 0);
        let target = Mon::create_at_level(&data, 0, 5, [0; 6], [0; 6], 0);
        let duration_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() & 3 == 0
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, sleeper, target, duration_seed);
        battle.apply_sleep(1);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status & 7, 2);
        assert!(battle.sleep_stops(1));
        assert_eq!(battle.mons[1].status & 7, 1);
        assert!(!battle.sleep_stops(1));
        assert_eq!(battle.mons[1].status & 7, 0);
        assert!(battle.log.iter().any(|line| line == "Charmander woke up!"));

        battle.mons[1].status = 5;
        battle.mons[1].ability = 48;
        assert!(battle.sleep_stops(1));
        assert_eq!(battle.mons[1].status & 7, 3);
        battle.mons[1].ability = 15;
        battle.mons[1].status = 0;
        assert!(battle.sleep_move_blocked(1));
        battle.mons[1].ability = 43;
        assert!(battle.sleep_move_blocked(1));

        battle.mons[1].ability = 0;
        battle.mons[1].status = 4;
        battle.mons[1].status2 = 1 << 27;
        battle.mons[0].status2 = 1 << 4;
        assert!(!battle.sleep_stops(1));
        assert_eq!(battle.mons[1].status & 7, 0);
        assert_eq!(battle.mons[1].status2 & (1 << 27), 0);

        let mut saw_sleep = false;
        for seed in 0..4096 {
            let mut fixture = Battle::new(&data, seed);
            fixture.flags = 2;
            fixture.mons[0].moves[0] = "MOVE_SING".into();
            fixture.mons[0].pp[0] = sing.pp;
            let enemy_pp = fixture.mons[1].pp.clone();
            fixture.play(&data, 0).unwrap();
            if fixture
                .log
                .iter()
                .any(|line| line == "Squirtle fell asleep!")
            {
                assert!(fixture.mons[1].status & 7 != 0);
                assert_eq!(fixture.mons[1].pp, enemy_pp);
                assert_eq!(fixture.mons[1].last_move, None);
                assert!(fixture
                    .log
                    .iter()
                    .any(|line| line == "Squirtle is fast asleep."));
                saw_sleep = true;
                break;
            }
        }
        assert!(saw_sleep);
    }

    #[test]
    fn confusion_uses_source_duration_action_rng_and_self_damage() {
        let data = Data::source();
        let confusion = &data.moves["MOVE_CONFUSION"];
        assert_eq!(confusion.secondary_chance, 10);
        let attacker = Mon::create_at_level(&data, 7, 10, [0; 6], [0; 6], 0);
        let mut target = Mon::create_at_level(&data, 0, 10, [0; 6], [0; 6], 0);
        target.status = 1 << 4; // Volatile confusion can coexist with burn.
        let duration_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 100 <= 10 && rng.next() % 4 == 0
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, attacker, target, duration_seed);
        battle.damaging_secondary(confusion, 1, false);
        assert_eq!(battle.rng.calls, 2);
        assert_eq!(battle.mons[1].status2 & 7, 2);
        assert_eq!(battle.mons[1].status, 1 << 4);

        battle.mons[1].status2 = 0;
        battle.mons[1].ability = 20;
        battle.rng = Rng {
            state: duration_seed,
            calls: 0,
        };
        battle.damaging_secondary(confusion, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status2 & 7, 0);

        let self_hit_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() & 1 == 0
            })
            .unwrap();
        battle.mons[1].ability = 0;
        battle.mons[1].status2 = 2;
        battle.mons[1].hp = battle.mons[1].stats[0];
        battle.rng = Rng {
            state: self_hit_seed,
            calls: 0,
        };
        let before = battle.mons[1].hp;
        let base = base_damage(&battle.mons[1], &battle.mons[1], 40, 0, false);
        let mut expected_rng = battle.rng;
        assert_eq!(expected_rng.next() & 1, 0);
        let expected = (base * (100 - expected_rng.next() % 16) as u32 / 100).max(1) as u16;
        assert!(battle.confusion_stops(1, &data));
        assert_eq!(battle.rng.calls, 2);
        assert_eq!(battle.mons[1].status2 & 7, 1);
        assert_eq!(battle.mons[1].hp, before - expected);

        battle.mons[1].status2 = 1;
        battle.rng.calls = 0;
        assert!(!battle.confusion_stops(1, &data));
        assert_eq!(battle.rng.calls, 0);
        assert!(battle
            .log
            .iter()
            .any(|line| line == "Charmander snapped out of confusion!"));
    }

    #[test]
    fn safeguard_uses_source_side_timer_and_secondary_rng_order() {
        let data = Data::source();
        let confusion = &data.moves["MOVE_CONFUSION"];
        let attacker = Mon::create_at_level(&data, 7, 10, [0; 6], [0; 6], 0);
        let target = Mon::create_at_level(&data, 0, 10, [0; 6], [0; 6], 0);
        let status_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 100 <= 10
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, attacker, target, status_seed);

        assert!(battle.set_safeguard(1));
        assert_eq!(battle.safeguard_turns, [0, 5]);
        assert!(!battle.set_safeguard(1));
        assert_eq!(battle.safeguard_turns, [0, 5]);
        battle.damaging_secondary(confusion, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status2 & 7, 0);

        assert!(battle.set_safeguard(0));
        battle.rng = Rng {
            state: status_seed,
            calls: 0,
        };
        battle.damaging_secondary(confusion, 0, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[0].status2 & 7, 0);

        for turns in [4, 3, 2, 1, 0] {
            battle.end_turn_status_damage(&data);
            assert_eq!(battle.safeguard_turns, [turns, turns]);
        }
        battle.rng = Rng {
            state: status_seed,
            calls: 0,
        };
        battle.damaging_secondary(confusion, 1, false);
        assert_eq!(battle.rng.calls, 2);
        assert_ne!(battle.mons[1].status2 & 7, 0);

        let mut saw_primary_block = false;
        for seed in 0..4096 {
            let mut fixture = Battle::new(&data, seed);
            fixture.flags = 2;
            fixture.mons[0].moves[0] = "MOVE_SING".into();
            fixture.mons[0].pp[0] = data.moves["MOVE_SING"].pp;
            fixture.safeguard_turns[1] = 1;
            let pp = fixture.mons[0].pp[0];
            fixture.play(&data, 0).unwrap();
            if fixture
                .log
                .iter()
                .any(|line| line == "Safeguard protected the target!")
            {
                assert_eq!(fixture.mons[1].status & 7, 0);
                assert_eq!(fixture.mons[0].pp[0], pp - 1);
                assert_eq!(fixture.safeguard_turns[1], 0);
                saw_primary_block = true;
                break;
            }
        }
        assert!(saw_primary_block);
    }

    #[test]
    fn freeze_uses_source_infliction_action_and_thaw_rules() {
        let data = Data::source();
        let attacker = Mon::create_at_level(&data, 7, 10, [0; 6], [0; 6], 0);
        let mut target = Mon::create_at_level(&data, 0, 10, [0; 6], [0; 6], 0);
        target.ability = 0;
        target.types = [0, 0];
        let freeze_hit = Move {
            power: 40,
            accuracy: 100,
            pp: 10,
            effect: "EFFECT_FREEZE_HIT".into(),
            move_type: 15,
            secondary_chance: 100,
            category: None,
        };
        let mut battle = Battle::from_matchup(&data, attacker, target, 0);

        battle.damaging_secondary(&freeze_hit, 1, false);
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status, 1 << 5);

        for (types, ability, status, safeguard, substitute) in [
            ([15, 15], 0, 0, 0, false),
            ([0, 0], 40, 0, 0, false),
            ([0, 0], 0, 1 << 4, 0, false),
            ([0, 0], 0, 0, 1, false),
            ([0, 0], 0, 0, 0, true),
        ] {
            battle.mons[1].types = types;
            battle.mons[1].ability = ability;
            battle.mons[1].status = status;
            battle.mons[1].status2 = if substitute { 1 << 24 } else { 0 };
            battle.safeguard_turns[1] = safeguard;
            battle.rng = Rng { state: 0, calls: 0 };
            battle.damaging_secondary(&freeze_hit, 1, false);
            assert_eq!(battle.rng.calls, 1);
            assert_eq!(battle.mons[1].status, status);
        }

        let frozen_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 5 != 0
            })
            .unwrap();
        battle.mons[1].status = 1 << 5;
        battle.rng = Rng {
            state: frozen_seed,
            calls: 0,
        };
        assert!(battle.freeze_stops(1, false));
        assert_eq!(battle.rng.calls, 1);
        assert_eq!(battle.mons[1].status, 1 << 5);

        let thaw_seed = (0..u32::MAX)
            .find(|seed| {
                let mut rng = Rng {
                    state: *seed,
                    calls: 0,
                };
                rng.next() % 5 == 0
            })
            .unwrap();
        battle.rng = Rng {
            state: thaw_seed,
            calls: 0,
        };
        assert!(!battle.freeze_stops(1, false));
        assert_eq!(battle.mons[1].status, 0);

        battle.mons[1].status = 1 << 5;
        battle.rng = Rng {
            state: frozen_seed,
            calls: 0,
        };
        assert!(!battle.freeze_stops(1, true));
        assert_eq!(battle.mons[1].status, 1 << 5);
        battle.thaw_for_move(1, "EFFECT_THAW_HIT");
        assert_eq!(battle.mons[1].status, 0);

        let ember = &data.moves["MOVE_EMBER"];
        battle.mons[1].status = 1 << 5;
        battle.mons[1].hp = 1;
        battle.thaw_from_fire_hit(ember, 0, 1, 1, false);
        assert_eq!(battle.mons[1].status, 0);
        for (hp, damage, no_effect) in [(0, 1, false), (1, 0, false), (1, 1, true)] {
            battle.mons[1].status = 1 << 5;
            battle.mons[1].hp = hp;
            battle.thaw_from_fire_hit(ember, 0, 1, damage, no_effect);
            assert_eq!(battle.mons[1].status, 1 << 5);
        }

        let mut saw_blocked_turn = false;
        for seed in 0..4096 {
            let mut fixture = Battle::new(&data, seed);
            fixture.mons[0].status = 1 << 5;
            let pp = fixture.mons[0].pp[0];
            fixture.play(&data, 0).unwrap();
            if fixture
                .log
                .iter()
                .any(|line| line == "Charmander is frozen solid!")
            {
                assert_eq!(fixture.mons[0].pp[0], pp);
                assert_eq!(fixture.mons[0].last_move, None);
                saw_blocked_turn = true;
                break;
            }
        }
        assert!(saw_blocked_turn);
    }

    /// BL-2916 / BL-3010 (N-11): every kind a battle-ready kind evolves into by level is battle-ready, so an
    /// evolution never has to wait for battle data.
    #[test]
    fn every_level_evolution_of_a_battle_ready_kind_is_battle_ready() {
        let data = Data::source();
        let core = crate::core::Data::source();
        let ready = |name: &str| data.species.iter().any(|s| s.name.eq_ignore_ascii_case(name));
        let mut missing = Vec::new();
        for s in &data.species {
            let Some(id) = core.ids.get(&format!("SPECIES_{}", s.name.to_ascii_uppercase())) else { continue };
            for (method, _, into) in &core.species[id].evolutions {
                if method != "EVO_LEVEL" {
                    continue;
                }
                let name = core.ids.iter().find(|(k, v)| **v == *into && k.starts_with("SPECIES_")).map(|(k, _)| k[8..].to_string()).unwrap_or_default();
                if !ready(&name) {
                    missing.push(format!("{} -> {name}", s.name));
                }
            }
        }
        assert!(missing.is_empty(), "evolutions into kinds with no battle data: {missing:?}");
    }

    /// BL-2989 G2: every battle move has a category; with the split GUST and SWIFT are special and
    /// RAZOR LEAF and VINE WHIP physical; without it, FireRed's by-type answer is unchanged.
    #[test]
    fn the_split_asks_the_move_and_firered_original_is_unchanged() {
        let data = Data::source();
        let missing: Vec<&String> = data.moves.iter().filter(|(_, m)| m.category.is_none()).map(|(id, _)| id).collect();
        assert!(missing.is_empty(), "battle moves with no category: {missing:?}");
        let flips: Vec<&str> = data.moves.iter().filter(|(_, m)| m.power != 0 && is_physical(true, m) != is_physical(false, m)).map(|(id, _)| id.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        assert_eq!(flips, ["MOVE_GUST", "MOVE_RAZOR_LEAF", "MOVE_SWIFT", "MOVE_VINE_WHIP"]);
        // GUST with the split uses Sp. Atk: a strong special attacker hits harder than without it.
        let mut user = Mon::create_at_level(&data, 0, 20, [0; 6], [0; 6], 0);
        user.stats[1] = 10;
        user.stats[4] = 200;
        let target = Mon::create_at_level(&data, 1, 20, [0; 6], [0; 6], 0);
        let gust = &data.moves["MOVE_GUST"];
        let with = typed_damage_as(&user, &target, gust.power, gust.move_type, false, is_physical(true, gust)).0;
        let without = typed_damage_as(&user, &target, gust.power, gust.move_type, false, is_physical(false, gust)).0;
        assert!(with > without, "{with} vs {without}");
        // FireRed original: the old by-type function and the split-aware one agree on every move.
        for (id, m) in &data.moves {
            if m.power != 0 {
                assert_eq!(typed_damage(&user, &target, m.power, m.move_type, false), typed_damage_as(&user, &target, m.power, m.move_type, false, is_physical(false, m)), "{id}");
            }
        }
    }

    /// D-303 MB-1 ruling: the split reads one table, Modern's. D-111's hand list must say the same for each of its
    /// 53 rows (a disagreement means one of the two is wrong: the planning session rules it); every FireRed move
    /// but MOVE_NONE has a category, BITE (DARK, special by type in FireRed) among them as physical.
    #[test]
    fn d111_rows_equal_the_modern_table() {
        let differ: Vec<String> = CATEGORIES
            .iter()
            .filter(|(id, c)| category(id) != Some(*c))
            .map(|(id, c)| format!("{id}: D-111 {c:?}, Modern {:?}", category(id)))
            .collect();
        assert!(differ.is_empty(), "{} of 53 agree; differ: {differ:?}", 53 - differ.len());
        let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/battle_all.json").unwrap()).unwrap();
        let missing: Vec<&String> = all["moves"].as_object().unwrap().keys().filter(|id| *id != "MOVE_NONE" && category(id).is_none()).collect();
        assert!(missing.is_empty(), "FireRed moves Modern's table has no category for: {missing:?}");
        assert_eq!(category("MOVE_BITE"), Some(Category::Physical));
        assert_eq!(category("MOVE_SPLASH"), Some(Category::Status));
        assert_eq!(category("MOVE_NONE"), None);
    }

    /// MB-3 (D-303): the newest games' order and rounding gives the simulator's damage (Modern's numbers and base
    /// stats, level 50, IVs 31; the HP each lost in the harness's generation 9 runs). The mb3 cases (TACKLE high and
    /// low, WATER GUN same-type, not same-type, not very effective) and the five first-run low rolls MB-3 turned
    /// (ABSORB, EMBER, THUNDER SHOCK, VINE WHIP, WATER GUN, each same-type and super effective), which FireRed's
    /// order (random last, the bonus and the type rounded down) gets 1 or 2 HP wrong.
    #[test]
    fn the_modern_formula_gives_the_simulator_s_damage() {
        let data = Data::source().with_modern_numbers().unwrap();
        let mon = |n: &str| Mon::create_at_level(&data, data.species.iter().position(|s| s.name == n).unwrap(), 50, [31; 6], [0; 6], 0);
        // (attacker, defender, move, random percent, same type, type steps, the simulator's damage)
        let cases = [
            ("Rattata", "Pidgey", "MOVE_TACKLE", 100, true, 0, 36),
            ("Rattata", "Pidgey", "MOVE_TACKLE", 85, true, 0, 30),
            ("Squirtle", "Rattata", "MOVE_WATER_GUN", 100, true, 0, 36),
            ("Rattata", "Pidgey", "MOVE_WATER_GUN", 100, false, 0, 16),
            ("Squirtle", "Bulbasaur", "MOVE_WATER_GUN", 100, true, -1, 12),
            ("Oddish", "Squirtle", "MOVE_ABSORB", 85, true, 1, 26),
            ("Charmander", "Bulbasaur", "MOVE_EMBER", 85, true, 1, 44),
            ("Pikachu", "Squirtle", "MOVE_THUNDER_SHOCK", 85, true, 1, 38),
            ("Bulbasaur", "Squirtle", "MOVE_VINE_WHIP", 85, true, 1, 44),
            ("Squirtle", "Charmander", "MOVE_WATER_GUN", 85, true, 1, 48),
        ];
        let mut firered_misses = 0;
        for (a, d, id, random, stab, steps, want) in cases {
            let mv = &data.moves[id];
            let (power, ty, physical) = (mv.power, mv.move_type, is_physical(true, mv));
            let base = base_damage_modern(&mon(a), &mon(d), power, ty, false, (2, 1), physical, 0, false, false);
            assert_eq!(modern_final(base * random / 100, stab, steps, false, false), want, "{a} -> {d} {id}");
            // FireRed's order on the same base: the bonus and the type rounded down, the random factor last.
            let mut fr = if stab { base * 15 / 10 } else { base };
            fr = match steps { -1 => fr * 5 / 10, 1 => fr * 20 / 10, _ => fr };
            fr = (fr * random / 100).max(1);
            firered_misses += usize::from(fr != want);
        }
        assert!(firered_misses >= 5, "the cases tell the two orders apart: {firered_misses}");
        assert_eq!(modern_modify(100, 3, 2), 150);
        assert_eq!(modern_modify(15, 3, 2), 22, "22.5 rounds half down");
        assert_eq!(modern_modify(17, 1, 2), 8, "8.5 rounds half down");
    }

    /// MB-4 (D-303): a critical hit is one and a half times (rounded down, before the random factor) in the newest
    /// games: the six first-run critical cases' damage in the simulator's generation 9 (highest roll), which FireRed's
    /// two times overshoots in every one.
    #[test]
    fn a_modern_critical_hit_is_one_and_a_half_times() {
        let data = Data::source().with_modern_numbers().unwrap();
        let mon = |n: &str| Mon::create_at_level(&data, data.species.iter().position(|s| s.name == n).unwrap(), 50, [31; 6], [0; 6], 0);
        // (attacker, defender, move, same type, type steps, the simulator's damage)
        for (a, d, id, stab, steps, want) in [
            ("Oddish", "Squirtle", "MOVE_ABSORB", true, 1, 48),
            ("Rattata", "Pidgey", "MOVE_QUICK_ATTACK", true, 0, 54),
            ("Sandshrew", "Rattata", "MOVE_SLASH", false, 0, 82),
            ("Rattata", "Pidgey", "MOVE_TACKLE", true, 0, 54),
            ("Bulbasaur", "Squirtle", "MOVE_VINE_WHIP", true, 1, 80),
            ("Squirtle", "Charmander", "MOVE_WATER_GUN", true, 1, 84),
        ] {
            let mv = &data.moves[id];
            let hit = |crit| modern_final(base_damage_modern(&mon(a), &mon(d), mv.power, mv.move_type, true, crit, is_physical(true, mv), 0, false, false), stab, steps, false, false);
            assert_eq!(hit((3, 2)), want, "{id}");
            assert!(hit((2, 1)) > want, "{id}: FireRed's two times");
        }
    }

    /// MB-6 (D-303): paralysis halves SPEED with Modern's status rules and quarters it in FireRed; a burned user's
    /// physical hit is halved as a modifier after the type (rounded half down: 41 -> 20) with them, inside the
    /// formula without them.
    #[test]
    fn modern_paralysis_and_burn() {
        let data = Data::source();
        let mut m = Mon::create_at_level(&data, 0, 50, [31; 6], [0; 6], 0);
        let speed = weather_speed(&m, 0, false);
        m.status = 1 << 6;
        assert_eq!(weather_speed(&m, 0, true), speed / 2);
        assert_eq!(weather_speed(&m, 0, false), speed / 4);
        assert_eq!(modern_final(41, false, 0, true, false), 20);
        assert_eq!(modern_final(41, false, 0, false, false), 41);
        let foe = Mon::create_at_level(&data, 1, 50, [31; 6], [0; 6], 0);
        m.status = 1 << 4;
        let fire = base_damage_modern(&m, &foe, 80, 0, false, (2, 1), true, 0, false, false);
        let modern = base_damage_modern(&m, &foe, 80, 0, false, (2, 1), true, 0, false, true);
        assert!(modern > fire, "the newest games leave the burn's cut to the end: {modern} {fire}");
    }

    /// D-308 1: a row whose type has no number yet (FAIRY's placeholder -1, as the importer writes CHARM) gives no
    /// type, so the move keeps its own until MB-7; its other numbers are read as usual.
    #[test]
    fn a_fairy_placeholder_keeps_the_move_s_type() {
        let charm = serde_json::json!({ "power": 0, "accuracy": 100, "pp": 20, "type": -1, "type_name": "FAIRY", "category": "Status", "priority": 0 });
        assert_eq!(numbers_of(&charm), Some((0, 100, 20, None, 0)));
        let curse = serde_json::json!({ "power": 0, "accuracy": null, "pp": 10, "type": 7, "type_name": "GHOST", "category": "Status", "priority": 0 });
        assert_eq!(numbers_of(&curse), Some((0, 0, 10, Some(7), 0)));
    }

    #[test]
    fn batch_two_status_moves_follow_firered_s_checks() {
        // BL-2968 batch 2: the status moves, with battle_moves.h's values.
        let data = Data::source();
        for (name, accuracy, pp, effect, move_type) in [
            ("MOVE_STUN_SPORE", 75, 30, "EFFECT_PARALYZE", 12),
            ("MOVE_THUNDER_WAVE", 100, 20, "EFFECT_PARALYZE", 13),
            ("MOVE_POISON_POWDER", 75, 35, "EFFECT_POISON", 3),
            ("MOVE_SUPERSONIC", 55, 20, "EFFECT_CONFUSE", 0),
        ] {
            let m = &data.moves[name];
            assert_eq!((m.power, m.accuracy, m.pp, m.effect.as_str(), m.move_type), (0, accuracy, pp, effect, move_type), "{name}");
        }
        let attacker = Mon::create_at_level(&data, 0, 20, [0; 6], [0; 6], 0);
        let defender = Mon::create_at_level(&data, 1, 20, [0; 6], [0; 6], 0);
        let fresh = || Battle::from_matchup(&data, attacker.clone(), defender.clone(), 0);
        let name = defender.name.clone();
        let last = |b: &Battle| b.log.last().cloned().unwrap_or_default();
        // Paralysis, then "already"; LIMBER; GROUND against THUNDER WAVE; SAFEGUARD.
        let mut b = fresh();
        b.status_move(&data.moves["MOVE_STUN_SPORE"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (1 << 6, format!("{name} is paralyzed! It may be unable to move!")));
        b.status_move(&data.moves["MOVE_STUN_SPORE"], 1);
        assert_eq!(last(&b), format!("{name} is already paralyzed!"));
        let mut b = fresh();
        b.mons[1].ability = 7;
        b.status_move(&data.moves["MOVE_THUNDER_WAVE"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (0, format!("{name}'s LIMBER prevents paralysis!")));
        let mut b = fresh();
        b.mons[1].types = [4, 4];
        b.status_move(&data.moves["MOVE_THUNDER_WAVE"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (0, format!("It doesn't affect {name}\u{2026}")));
        let mut b = fresh();
        b.safeguard_turns[1] = 5;
        b.status_move(&data.moves["MOVE_STUN_SPORE"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (0, format!("{name}'s party is protected by SAFEGUARD!")));
        // Poison, then "already"; a POISON or STEEL kind is not affected; another status fails.
        let mut b = fresh();
        b.status_move(&data.moves["MOVE_POISON_POWDER"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (1 << 3, format!("{name} was poisoned!")));
        b.status_move(&data.moves["MOVE_POISON_POWDER"], 1);
        assert_eq!(last(&b), format!("{name} is already poisoned."));
        let mut b = fresh();
        b.mons[1].poison_immune = true;
        b.status_move(&data.moves["MOVE_POISON_POWDER"], 1);
        assert_eq!((b.mons[1].status, last(&b)), (0, format!("It doesn't affect {name}\u{2026}")));
        let mut b = fresh();
        b.mons[1].status = 1 << 6;
        b.status_move(&data.moves["MOVE_POISON_POWDER"], 1);
        assert_eq!(last(&b), "But it failed!");
        // Confusion for 2 to 5 turns, then "already"; OWN TEMPO.
        let mut b = fresh();
        b.status_move(&data.moves["MOVE_SUPERSONIC"], 1);
        assert!((2..=5).contains(&(b.mons[1].status2 & 7)) && last(&b) == format!("{name} became confused!"));
        b.status_move(&data.moves["MOVE_SUPERSONIC"], 1);
        assert_eq!(last(&b), format!("{name} is already confused!"));
        let mut b = fresh();
        b.mons[1].ability = 20;
        b.status_move(&data.moves["MOVE_SUPERSONIC"], 1);
        assert_eq!((b.mons[1].status2 & 7, last(&b)), (0, format!("{name}'s OWN TEMPO prevents confusion!")));
    }

    #[test]
    fn batch_one_moves_carry_source_data_and_run_through_their_effects() {
        // BL-2968 batch 1 (D-57): eleven moves the early kinds learn, whose effects the battles already run.
        let data = Data::source();
        let core = crate::core::Data::source();
        let expect: [(&str, u16, u16, u8, &str, u8, u8); 11] = [
            // name, power, accuracy, pp, effect, type (pokefirered battle_moves.h), secondary chance
            ("MOVE_HORN_ATTACK", 65, 100, 25, "EFFECT_HIT", 0, 0),
            ("MOVE_SLAM", 80, 75, 20, "EFFECT_HIT", 0, 0),
            ("MOVE_WING_ATTACK", 60, 100, 35, "EFFECT_HIT", 2, 0),
            ("MOVE_BUBBLE_BEAM", 65, 100, 20, "EFFECT_SPEED_DOWN_HIT", 11, 10),
            ("MOVE_CONSTRICT", 10, 100, 35, "EFFECT_SPEED_DOWN_HIT", 0, 10),
            ("MOVE_RAZOR_LEAF", 55, 95, 25, "EFFECT_HIGH_CRITICAL", 12, 0),
            ("MOVE_SLASH", 70, 100, 20, "EFFECT_HIGH_CRITICAL", 0, 0),
            ("MOVE_SLEEP_POWDER", 0, 75, 15, "EFFECT_SLEEP", 12, 0),
            ("MOVE_SPORE", 0, 100, 15, "EFFECT_SLEEP", 12, 0),
            ("MOVE_AERIAL_ACE", 60, 0, 20, "EFFECT_ALWAYS_HIT", 2, 0),
            ("MOVE_SMOKESCREEN", 0, 100, 20, "EFFECT_ACCURACY_DOWN", 0, 0),
        ];
        for (name, power, accuracy, pp, effect, move_type, chance) in expect {
            let m = &data.moves[name];
            assert_eq!(
                (m.power, m.accuracy, m.pp, m.effect.as_str(), m.move_type, m.secondary_chance),
                (power, accuracy, pp, effect, move_type, chance),
                "{name}"
            );
            // The level-up rules count it as a move the battles run (BL-2967).
            assert!(core.ids.contains_key(name));
        }

        // Aerial Ace never misses: no accuracy roll even against the highest evasion.
        let attacker = Mon::create_at_level(&data, 0, 20, [0; 6], [0; 6], 0);
        let mut defender = Mon::create_at_level(&data, 1, 20, [0; 6], [0; 6], 0);
        let mut aerial_ace = data.moves["MOVE_AERIAL_ACE"].clone();
        aerial_ace.accuracy = 1;
        let mut blind = attacker.clone();
        blind.stages[5] = 0;
        defender.stages[6] = 12;
        let mut rng = Rng { state: 0, calls: 0 };
        assert!(accuracy_and_critical(&aerial_ace, 1, 1, &blind, &defender, &mut rng).0);
        assert_eq!(rng.calls, 1);
        defender.stages[6] = 6;

        // Slash and Razor Leaf use the high critical-hit stage.
        let crit_seed = (0..u32::MAX)
            .find(|seed| {
                let mut candidate = Rng { state: *seed, calls: 0 };
                let value = candidate.next();
                value % 8 == 0 && value % 16 != 0
            })
            .unwrap();
        for name in ["MOVE_SLASH", "MOVE_RAZOR_LEAF"] {
            let mut mv = data.moves[name].clone();
            mv.accuracy = 0;
            let mut rng = Rng { state: crit_seed, calls: 0 };
            assert!(accuracy_and_critical(&mv, 1, 1, &attacker, &defender, &mut rng).1, "{name}");
        }

        // Bubble Beam and Constrict lower Speed one stage at their 10% chance.
        let proc_seed = (0..u32::MAX)
            .find(|seed| {
                let mut candidate = Rng { state: *seed, calls: 0 };
                candidate.next() % 100 == 5
            })
            .unwrap();
        for name in ["MOVE_BUBBLE_BEAM", "MOVE_CONSTRICT"] {
            let mut battle = Battle::from_matchup(&data, attacker.clone(), defender.clone(), proc_seed);
            battle.damaging_secondary(&data.moves[name], 1, false);
            assert_eq!(battle.mons[1].stages[2], 5, "{name}");
        }

        // Spore puts the foe to sleep; Smokescreen lowers its accuracy; Horn Attack deals damage. Each
        // through a whole turn, costing one PP.
        let mut slept = false;
        let mut blinded = false;
        let mut hurt = false;
        for seed in 0..4096 {
            for (name, done) in [("MOVE_SPORE", &mut slept), ("MOVE_SMOKESCREEN", &mut blinded), ("MOVE_HORN_ATTACK", &mut hurt)] {
                if *done {
                    continue;
                }
                let mut fixture = Battle::new(&data, seed);
                fixture.flags = 2;
                fixture.mons[0].moves[0] = name.into();
                fixture.mons[0].pp[0] = data.moves[name].pp;
                let hp = fixture.mons[1].hp;
                fixture.play(&data, 0).unwrap();
                assert_eq!(fixture.mons[0].pp[0], data.moves[name].pp - 1, "{name}");
                *done = match name {
                    "MOVE_SPORE" => fixture.mons[1].status & 7 != 0,
                    "MOVE_SMOKESCREEN" => fixture.mons[1].stages[5] == 5,
                    _ => fixture.mons[1].hp < hp,
                };
            }
            if slept && blinded && hurt {
                break;
            }
        }
        assert!(slept && blinded && hurt, "spore {slept}, smokescreen {blinded}, horn attack {hurt}");
    }

    #[test]
    fn imported_damage_effects_use_source_accuracy_crit_drain_and_speed_drop() {
        let data = Data::source();
        let attacker = Mon::create_at_level(&data, 0, 20, [0; 6], [0; 6], 0);
        let mut defender = Mon::create_at_level(&data, 1, 20, [0; 6], [0; 6], 0);

        let mut swift = data.moves["MOVE_SWIFT"].clone();
        swift.accuracy = 1; // Prove the effect, rather than imported zero, bypasses accuracy.
        let mut inaccurate = attacker.clone();
        inaccurate.stages[5] = 0;
        defender.stages[6] = 12;
        let mut rng = Rng { state: 0, calls: 0 };
        assert!(accuracy_and_critical(&swift, 1, 1, &inaccurate, &defender, &mut rng).0);
        assert_eq!(rng.calls, 1); // Critical roll only.

        let mut karate_chop = data.moves["MOVE_KARATE_CHOP"].clone();
        karate_chop.accuracy = 0;
        let crit_seed = (0..u32::MAX)
            .find(|seed| {
                let mut candidate = Rng {
                    state: *seed,
                    calls: 0,
                };
                let value = candidate.next();
                value % 8 == 0 && value % 16 != 0
            })
            .unwrap();
        let mut high_rng = Rng {
            state: crit_seed,
            calls: 0,
        };
        assert!(accuracy_and_critical(&karate_chop, 1, 1, &attacker, &defender, &mut high_rng).1);
        let mut ordinary = karate_chop.clone();
        ordinary.effect = "EFFECT_HIT".into();
        let mut ordinary_rng = Rng {
            state: crit_seed,
            calls: 0,
        };
        assert!(!accuracy_and_critical(&ordinary, 1, 1, &attacker, &defender, &mut ordinary_rng).1);
        defender.ability = 4;
        let mut armor_rng = Rng {
            state: crit_seed,
            calls: 0,
        };
        assert!(!accuracy_and_critical(&karate_chop, 1, 1, &attacker, &defender, &mut armor_rng).1);
        assert_eq!(armor_rng.calls, 0);

        defender.ability = 0;
        defender.stages[2] = 6;
        let bubble = &data.moves["MOVE_BUBBLE"];
        assert_eq!(bubble.secondary_chance, 10);
        let proc_seed = (0..u32::MAX)
            .find(|seed| {
                let mut candidate = Rng {
                    state: *seed,
                    calls: 0,
                };
                candidate.next() % 100 == 10
            })
            .unwrap();
        let mut battle = Battle::from_matchup(&data, attacker.clone(), defender.clone(), proc_seed);
        battle.damaging_secondary(bubble, 1, false);
        assert_eq!(battle.mons[1].stages[2], 5);
        assert_eq!(battle.rng.calls, 1);

        battle.mons[1].stages[2] = 6;
        battle.mons[1].ability = 29;
        battle.rng = Rng {
            state: proc_seed,
            calls: 0,
        };
        battle.damaging_secondary(bubble, 1, false);
        assert_eq!(battle.mons[1].stages[2], 6);
        let rock_tomb = &data.moves["MOVE_ROCK_TOMB"];
        assert_eq!(rock_tomb.secondary_chance, 100);
        battle.rng = Rng { state: 0, calls: 0 };
        battle.damaging_secondary(rock_tomb, 1, false);
        assert_eq!(battle.mons[1].stages[2], 5);
        assert_eq!(battle.rng.calls, 1);

        battle.mons[0].hp = 1;
        let before = battle.mons[0].hp;
        assert!(!battle.apply_absorb(&data.moves["MOVE_ABSORB"], 0, 1, 5));
        assert_eq!(battle.mons[0].hp, before + 2);
        let before = battle.mons[0].hp;
        assert!(!battle.apply_absorb(&data.moves["MOVE_ABSORB"], 0, 1, 1));
        assert_eq!(battle.mons[0].hp, before);
        battle.mons[0].hp = 3;
        battle.mons[1].ability = 64;
        assert!(battle.apply_absorb(&data.moves["MOVE_LEECH_LIFE"], 0, 1, 6));
        assert_eq!(battle.mons[0].hp, 0);

        let mut integrated = Battle::new(&data, 0);
        integrated.flags = 3;
        integrated.mons[0].moves[0] = "MOVE_ABSORB".into();
        integrated.mons[0].pp[0] = data.moves["MOVE_ABSORB"].pp;
        integrated.mons[0].hp = 1;
        integrated.mons[1].status = 5;
        integrated.play(&data, 0).unwrap();
        assert!(integrated.mons[0].hp > 1);
        assert!(integrated
            .log
            .iter()
            .any(|line| line.contains("HP restored")));
    }

    #[test]
    fn self_effects_use_source_heal_curl_sport_and_teleport_rules() {
        let data = Data::source();
        let mut battle = Battle::new(&data, 0);
        battle.flags = 3;

        battle.mons[0].stats[0] = 11;
        battle.mons[0].hp = 2;
        assert!(battle.restore_half_hp(0));
        assert_eq!(battle.mons[0].hp, 7);
        battle.mons[0].hp = 11;
        assert!(!battle.restore_half_hp(0));

        battle.mons[0].stages[1] = 11;
        battle.defense_curl(0);
        assert_eq!(battle.mons[0].stages[1], 12);
        assert_ne!(battle.mons[0].status2 & (1 << 30), 0);
        battle.defense_curl(0);
        assert_eq!(battle.mons[0].stages[1], 12);

        let ember = &data.moves["MOVE_EMBER"];
        assert_eq!(battle.move_power(ember), ember.power);
        let mut sport_rng = Rng { state: 0, calls: 0 };
        assert!(
            accuracy_and_critical(
                &data.moves["MOVE_WATER_SPORT"],
                1,
                3,
                &battle.mons[1],
                &battle.mons[0],
                &mut sport_rng,
            )
            .0
        );
        assert_eq!(sport_rng.calls, 0);
        assert!(battle.water_sport(1));
        assert_eq!(battle.move_power(ember), ember.power / 2);
        assert!(!battle.water_sport(1));

        battle.is_wild = false;
        assert!(!battle.teleport(0));
        battle.is_wild = true;
        battle.mons[0].status2 = 1 << 26;
        assert!(!battle.teleport(0));
        battle.mons[0].always_run = true;
        assert!(battle.teleport(0));
        assert!(battle.fled);
        assert_eq!(battle.winner, Some(2));

        let mut trapped = Battle::new(&data, 0);
        trapped.is_wild = true;
        trapped.mons[1].ability = 23;
        assert!(!trapped.teleport(0));
        trapped.mons[1].ability = 71;
        trapped.mons[0].types = [2, 2];
        assert!(trapped.teleport(0));

        for (move_id, setup) in [
            ("MOVE_RECOVER", 0u8),
            ("MOVE_DEFENSE_CURL", 1),
            ("MOVE_WATER_SPORT", 2),
        ] {
            let mut fixture = Battle::new(&data, 7);
            fixture.flags = 3;
            fixture.mons[0].moves[0] = move_id.into();
            fixture.mons[0].pp[0] = data.moves[move_id].pp;
            fixture.mons[1].status = 2;
            if setup == 0 {
                fixture.mons[0].hp = 1;
            }
            fixture.play(&data, 0).unwrap();
            assert_eq!(fixture.mons[0].pp[0], data.moves[move_id].pp - 1);
            match setup {
                0 => assert!(fixture.mons[0].hp > 1),
                1 => assert_ne!(fixture.mons[0].status2 & (1 << 30), 0),
                _ => assert_ne!(fixture.mons[0].status3 & (1 << 17), 0),
            }
        }

        let mut wild = Battle::new(&data, 11);
        wild.flags = 3;
        wild.is_wild = true;
        wild.mons[0].moves[0] = "MOVE_TELEPORT".into();
        wild.mons[0].pp[0] = data.moves["MOVE_TELEPORT"].pp;
        wild.play(&data, 0).unwrap();
        assert_eq!(wild.mons[0].pp[0], data.moves["MOVE_TELEPORT"].pp - 1);
        assert!(wild.fled);
        assert_eq!(wild.winner, Some(2));
    }

    #[test]
    fn battle_reports_source_type_effectiveness_messages() {
        let data = Data::source();
        let mut battle = Battle::new(&data, 11);
        battle.mons[0].moves[0] = "MOVE_EMBER".into();
        battle.mons[0].pp[0] = data.moves["MOVE_EMBER"].pp;
        battle.mons[1].types = [12, 3];
        battle.play(&data, 0).unwrap();
        assert!(battle
            .log
            .iter()
            .any(|line| line == "It's super effective!"));
    }

    /// A kind of the released data by name, at a level, with these moves.
    fn kind(data: &Data, name: &str, level: u16, moves: &[&str]) -> Mon {
        let index = data.species.iter().position(|s| s.name == name).unwrap();
        let mut m = Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0);
        m.moves = moves.iter().map(|s| s.to_string()).collect();
        m.pp = moves.iter().map(|s| data.moves[*s].pp).collect();
        m
    }

    /// PR #69 review: after a STRUGGLE, a trainer's decision scripts read the target's last move (AI_CV_DefenseUp4
    /// and the like): STRUGGLE is a move there (power 50, NORMAL), not an unknown one that stops the turn. A trainer's
    /// METAPOD with HARDEN, the viability script on, against a player out of PP, to the battle's end.
    #[test]
    fn a_trainer_decides_after_a_struggle() {
        let data = Data::source();
        // AI_CV_DefenseUp3 to 4 (battle_ai_scripts.s 938-949): the user under 70% HP and from 40%, the target's
        // last move read for its power and type.
        // HARDEN is EFFECT_DEFENSE_UP, which AI_CheckViability sends to AI_CV_DefenseUp (DEFENSE CURL reaches only
        // the bad-move check): a trainer's METAPOD or KAKUNA.
        let mut user = kind(&data, "Metapod", 12, &["MOVE_HARDEN", "MOVE_TACKLE"]);
        user.hp = user.stats[0] / 2;
        let mut foe = kind(&data, "Rattata", 14, &["MOVE_TACKLE"]);
        foe.last_move = Some(STRUGGLE.into());
        for seed in 1..=20 {
            let mut rng = Rng { state: seed, calls: 0 };
            choose_as(&data, &user, &foe, &mut rng, false).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        }
        // And a whole battle: a trainer's GEODUDE against a player out of PP, to its end.
        for seed in 1..=6 {
            let mut b = Battle::new(&data, seed);
            b.flags = 3;
            b.is_wild = false;
            b.mons[0] = kind(&data, "Rattata", 14, &["MOVE_TACKLE"]);
            b.mons[0].pp = vec![0];
            b.mons[1] = kind(&data, "Metapod", 12, &["MOVE_HARDEN", "MOVE_TACKLE"]);
            let mut turns = 0;
            while b.winner.is_none() && turns < 200 {
                b.play(&data, 0).unwrap_or_else(|e| panic!("seed {seed}, turn {turns}: {e}"));
                turns += 1;
            }
            assert!(b.winner.is_some(), "seed {seed}: no end in {turns} turns");
        }
    }

    /// BL-3091: with a move that still has PP the player does not STRUGGLE (a slot at 0 PP is refused, the other
    /// used); STRUGGLE's recoil is a quarter of the damage dealt, at least 1; a wild foe out of PP STRUGGLES too.
    #[test]
    fn struggle_only_without_pp_with_a_quarter_back_and_for_a_wild_foe() {
        let data = Data::source();
        let mut b = Battle::new(&data, 4);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = kind(&data, "Rattata", 15, &["MOVE_TACKLE", "MOVE_TAIL_WHIP"]);
        b.mons[0].pp = vec![0, 30];
        b.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL"]);
        assert_eq!(b.play(&data, 0).unwrap_err(), "That move has no PP");
        b.play(&data, 1).unwrap();
        assert!(!b.log.iter().any(|l| l.contains("STRUGGLE") || l.contains("no moves left")), "{:?}", b.log);
        // The recoil: a quarter of what was dealt, at least 1.
        let mut r = Battle::new(&data, 9);
        r.flags = 3;
        r.is_wild = true;
        r.mons[0] = kind(&data, "Rattata", 30, &["MOVE_TACKLE"]);
        r.mons[0].pp = vec![0];
        r.mons[1] = kind(&data, "Pidgey", 30, &["MOVE_GROWL"]);
        r.mons[1].stats[0] = 999;
        r.mons[1].hp = 999;
        let (foe_before, mine_before) = (r.mons[1].hp, r.mons[0].hp);
        r.play(&data, 0).unwrap();
        let dealt = foe_before - r.mons[1].hp;
        if dealt > 0 {
            let recoil = r.log.iter().find_map(|l| l.split("is hit with recoil! ").nth(1)).and_then(|t| t.split(' ').next()).and_then(|n| n.parse::<u16>().ok());
            assert_eq!(recoil, Some((dealt / 4).max(1)), "{:?}", r.log);
            assert!(r.mons[0].hp <= mine_before - (dealt / 4).max(1));
        }
        // A wild foe with no PP left STRUGGLES.
        let mut w = Battle::new(&data, 5);
        w.flags = 3;
        w.is_wild = true;
        w.mons[0] = kind(&data, "Rattata", 15, &["MOVE_TAIL_WHIP"]);
        w.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL"]);
        w.mons[1].pp = vec![0];
        w.play(&data, 0).unwrap();
        assert!(w.log.iter().any(|l| l.contains("used STRUGGLE!")), "{:?}", w.log);
        assert_eq!(w.mons[1].moves.len(), 1, "STRUGGLE's slot does not stay");
    }

    /// BL-3091: a STRUGGLE whose recoil downs the user as its hit downs the last foe is a loss, both faints said,
    /// the user's first.
    #[test]
    fn struggle_that_downs_both_is_a_loss_with_both_faints_mover_first() {
        let data = Data::source();
        let mut b = Battle::new(&data, 21);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = kind(&data, "Rattata", 30, &["MOVE_TACKLE"]);
        b.mons[1] = kind(&data, "Pidgey", 5, &["MOVE_GROWL"]);
        b.mons[0].pp = vec![0];
        b.mons[0].hp = 1;
        b.mons[1].hp = 1;
        b.play(&data, 0).unwrap();
        let mine = b.log.iter().position(|l| *l == format!("{} fainted.", b.mons[0].name));
        let foe = b.log.iter().position(|l| l.starts_with(&format!("{} fainted. ", b.mons[1].name)));
        assert!(mine.is_some() && mine < foe, "{:?}", b.log);
        assert_eq!(b.winner, Some(1));
    }

    /// BL-3091: with every move out of PP, the player is told it has no moves left and STRUGGLES, a trainer's
    /// Pokemon STRUGGLES without being asked, each hit typeless with a quarter of the damage back; the battle goes
    /// on to its end and STRUGGLE's slot never stays.
    #[test]
    fn out_of_pp_either_side_struggles_to_the_end() {
        let data = Data::source();
        for (side, wild) in [(0usize, true), (1, false), (0, false)] {
            let mut b = Battle::new(&data, 21);
            b.flags = 3;
            b.is_wild = wild;
            b.mons[0] = kind(&data, "Rattata", 15, &["MOVE_TACKLE"]);
            b.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL"]);
            b.mons[side].pp = vec![0];
            if side == 0 && !wild {
                b.mons[1].pp = vec![0];
            }
            let (mut turns, mut said) = (0, Vec::new());
            while b.winner.is_none() && turns < 200 {
                b.play(&data, 0).unwrap_or_else(|e| panic!("side {side}, turn {turns}: {e}"));
                said.extend(b.log.iter().map(|l| l.replace('\n', " ")));
                turns += 1;
                assert_eq!(b.mons[0].moves.len(), 1, "STRUGGLE's slot is gone after the turn");
                assert_eq!(b.mons[1].moves.len(), 1);
            }
            assert!(b.winner.is_some(), "side {side}: ended in {turns} turns");
            let all = said.join(" | ");
            assert!(all.contains("used STRUGGLE!") && all.contains("is hit with recoil!"), "{all}");
            assert_eq!(all.contains("has no moves left!"), side == 0, "{all}");
        }
    }

    /// M3 AI (design section 5b, AI-2): every decision command and state the three scripts trainers use
    /// (`ai_roots`) can reach that `choose_as` does not run, with the moves whose lines reach it (a move's own
    /// `if_effect` / `if_move` branch; a stop on the common path counts for every move), most moves first. Run
    /// with --nocapture to read it. The released moves reach none: a trainer battle of today cannot stop on one.
    #[test]
    fn what_keeps_the_decisions_off_every_move() {
        use std::collections::{BTreeMap, BTreeSet, HashSet};
        let data = Data::source();
        let all = crate::battle_data::BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
        let ins = &data.instructions;
        // What stops a decision at one instruction, if anything.
        let stop = |op: &str, a: &[String]| -> Option<String> {
            if !AI_COMMANDS.contains(&op) && !op.starts_with("if_not_") {
                return Some(op.to_string());
            }
            if !AI_COMMANDS.contains(&op) && !AI_COMMANDS.contains(&op.replacen("if_not_", "if_", 1).as_str()) {
                return Some(op.to_string());
            }
            let bad = match op {
                "if_status" | "if_not_status" | "if_status2" | "if_not_status2" | "if_status3" | "if_not_status3" => a.get(1).filter(|v| status_mask(v).is_err()),
                "if_stat_level_equal" | "if_stat_level_less_than" | "if_stat_level_more_than" => a.get(1).filter(|v| stat_index(v).is_err()),
                _ => None,
            };
            bad.map(|v| format!("{op} {v}"))
        };
        // From `start`, what can be reached and stops; with `branches` false the moves' own branches are not
        // followed (the common path).
        let reach = |start: usize, branches: bool| -> BTreeSet<String> {
            let (mut seen, mut todo, mut stops) = (HashSet::new(), vec![start], BTreeSet::new());
            while let Some(pc) = todo.pop() {
                if pc >= ins.len() || !seen.insert(pc) {
                    continue;
                }
                let (op, a) = &ins[pc];
                if op.starts_with('.') || op.starts_with('#') {
                    continue;
                }
                if let Some(why) = stop(op, a) {
                    stops.insert(why);
                    continue;
                }
                if op == "end" {
                    continue;
                }
                // A move's own branch, or one taken only for a Pokemon with an ability (get_ability, then
                // if_equal ABILITY_X): not the common path.
                let own_branch = matches!(op.as_str(), "if_effect" | "if_move")
                    || (matches!(op.as_str(), "if_equal" | "if_not_equal") && a.first().is_some_and(|v| v.starts_with("ABILITY_")));
                if branches || !own_branch {
                    if let Some(target) = a.last().and_then(|l| data.labels.get(l)) {
                        todo.push(*target);
                    }
                }
                if op != "goto" {
                    todo.push(pc + 1);
                }
            }
            stops
        };
        let roots: Vec<usize> = data.ai_roots.iter().map(|r| data.labels[r]).collect();
        let common: BTreeSet<String> = roots.iter().flat_map(|r| reach(*r, false)).collect();
        // The moves' own branches, from every if_effect / if_move the scripts can reach.
        let mut reachable = HashSet::new();
        let mut todo = roots.clone();
        let mut branch: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        while let Some(pc) = todo.pop() {
            if pc >= ins.len() || !reachable.insert(pc) {
                continue;
            }
            let (op, a) = &ins[pc];
            if op.starts_with('.') || op == "end" {
                continue;
            }
            let by_ability = matches!(op.as_str(), "if_equal" | "if_not_equal") && a.first().is_some_and(|v| v.starts_with("ABILITY_"));
            if matches!(op.as_str(), "if_effect" | "if_move") || by_ability {
                if let (Some(key), Some(target)) = (a.first(), a.last().and_then(|l| data.labels.get(l))) {
                    branch.entry(key.clone()).or_default().insert(*target);
                }
            }
            if let Some(target) = a.last().and_then(|l| data.labels.get(l)) {
                todo.push(*target);
            }
            if op != "goto" {
                todo.push(pc + 1);
            }
        }
        let stops_of = |id: &str, effect: &str| -> BTreeSet<String> {
            let mut out = common.clone();
            for key in [effect, id] {
                for target in branch.get(key).into_iter().flatten() {
                    out.extend(reach(*target, true));
                }
            }
            out
        };
        let mut ranking: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut ids: Vec<&String> = all.moves.keys().filter(|m| *m != "MOVE_NONE").collect();
        ids.sort();
        for id in &ids {
            for why in stops_of(id, &all.moves[*id].effect) {
                ranking.entry(why).or_default().push(id.trim_start_matches("MOVE_").to_string());
            }
        }
        // A Pokemon's ability opens its own lines (the target's VOLT ABSORB, LEVITATE...).
        let mut by_ability: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (key, targets) in &branch {
            if key.starts_with("ABILITY_") {
                for target in targets {
                    // Its lines only: where they rejoin the scripts, the moves' branches are counted per move.
                    for why in reach(*target, false) {
                        by_ability.entry(why).or_default().insert(key.trim_start_matches("ABILITY_").to_string());
                    }
                }
            }
        }
        let mut rows: Vec<_> = ranking.iter().collect();
        rows.sort_by_key(|(why, moves)| (std::cmp::Reverse(moves.len()), why.to_string()));
        println!("{} decision commands or states not built; on the common path: {:?}", rows.len() + by_ability.len(), common);
        for (why, moves) in &rows {
            println!("{:>4} moves  {why}: {}", moves.len(), moves.iter().take(8).cloned().collect::<Vec<_>>().join(", "));
        }
        for (why, abilities) in &by_ability {
            println!("  ability  {why}: with {}", abilities.iter().cloned().collect::<Vec<_>>().join(", "));
        }
        // D-241: shortcuts of the source under today's rules; on the new engine's path the faithful ones.
        let still: Vec<_> = AI_SHORTCUTS.iter().filter(|c| !AI_FAITHFUL.contains(c)).collect();
        println!("shortcuts under today's rules: {AI_SHORTCUTS:?}; on the new engine still a shortcut: {still:?}");
        for id in data.moves.keys() {
            let stops = stops_of(id, &all.moves[id].effect);
            assert!(stops.is_empty(), "{id}, released, can stop a trainer's decision: {stops:?}");
        }
        // No released kind has an ability whose lines stop a decision.
        for kind in &data.species {
            let key = format!("SPECIES_{}", kind.name.to_uppercase().replace(['\'', '.'], "").replace([' ', '-'], "_"));
            for ability in all.species.get(&key).and_then(|s| s.get("abilities")).and_then(|a| a.as_array()).into_iter().flatten().filter_map(|a| a.as_str()) {
                let name = ability.trim_start_matches("ABILITY_");
                let stops: Vec<_> = by_ability.iter().filter(|(_, with)| with.contains(name)).map(|(why, _)| why).collect();
                assert!(stops.is_empty(), "{}'s {name} can stop a trainer's decision: {stops:?}", kind.name);
            }
        }
    }

    /// A decision script of `lines` ("LABEL:" for a label) as the only root, for a user whose one move is
    /// `user.moves[0]`: its score (100, plus the score lines taken) and the draws made.
    fn decide(data: &Data, lines: &[(&str, &[&str])], user: &Mon, foe: &Mon, view: AiView, seed: u32) -> Result<(i16, u32), String> {
        let mut d = data.clone();
        d.instructions.clear();
        d.labels.clear();
        for (op, args) in lines {
            if let Some(label) = op.strip_suffix(':') {
                d.labels.insert(label.to_string(), d.instructions.len());
            } else {
                d.instructions.push((op.to_string(), args.iter().map(|s| s.to_string()).collect()));
            }
        }
        d.ai_roots = vec!["T".into()];
        let mut rng = Rng { state: seed, calls: 0 };
        let ai = choose_in(&d, user, foe, &mut rng, false, view)?;
        Ok((ai.scores[0], rng.calls))
    }

    /// `decide` for a script that runs `body` and then scores +1 if the last test jumped to YES, -1 if not.
    fn branch(data: &Data, body: &[(&str, &[&str])], user: &Mon, foe: &Mon, view: AiView) -> bool {
        let mut lines: Vec<(&str, &[&str])> = vec![("T:", &[])];
        lines.extend_from_slice(body);
        lines.extend_from_slice(&[("score", &["-1"]), ("end", &[]), ("YES:", &[]), ("score", &["+1"]), ("end", &[]), ("LISTH:", &[]), (".2byte", &["MOVE_TACKLE"]), (".2byte", &["-1"]), ("LISTB:", &[]), (".byte", &["TYPE_NORMAL"]), (".byte", &["-1"])]);
        let (score, _) = decide(data, &lines, user, foe, view, 3).unwrap_or_else(|e| panic!("{body:?}: {e}"));
        assert!(score == 101 || score == 99, "{body:?}: {score}");
        score == 101
    }

    /// M3 AI: every command on AI_COMMANDS runs in a script without "Unsupported" (the list is the match's),
    /// and each command that reads the battle's view answers both ways from it.
    #[test]
    fn each_decision_command_reads_its_input() {
        let data = Data::source();
        let all = crate::battle_data::BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
        crate::engine::load_for_tests(all.clone());
        crate::engine::set_on(true);
        let user = kind(&data, "Rattata", 20, &["MOVE_TACKLE"]);
        let mut foe = kind(&data, "Pidgey", 10, &["MOVE_GROWL"]);
        foe.last_move = Some("MOVE_TACKLE".into());
        let base = AiView { engine: true, ..Default::default() };
        // Every listed command runs.
        let args = |c: &str| -> Vec<&str> {
            match c {
                "end" | "get_how_powerful_move_is" | "get_move_power_from_result" | "get_move_type_from_result" | "get_target_type1" | "get_target_type2" | "get_user_type1" | "get_user_type2" | "get_weather" | "get_curr_move_type" | "get_move_effect_from_result" | "get_turn_count" => vec![],
                "goto" | "if_can_faint" | "if_target_faster" | "if_user_faster" | "if_user_has_no_attacking_moves" | "if_not_double_battle" | "if_target_not_taunted" => vec!["YES"],
                "score" => vec!["+1"],
                "if_effect" | "if_not_effect" => vec!["EFFECT_HIT", "YES"],
                "if_move" => vec!["MOVE_TACKLE", "YES"],
                "if_equal" | "if_equal_" | "if_not_equal" | "if_not_equal_" | "if_more_than" | "if_less_than" | "if_level_cond" => vec!["0", "YES"],
                "get_ability" | "get_last_used_move" | "get_gender" => vec!["AI_TARGET"],
                "get_protect_count" | "is_first_turn_for" | "get_stockpile_count" | "get_hold_effect" | "get_used_held_item" | "count_alive_pokemon" => vec!["AI_USER"],
                "if_has_move_with_effect" | "if_doesnt_have_move_with_effect" => vec!["AI_USER", "EFFECT_HIT", "YES"],
                "if_hp_equal" | "if_hp_less_than" | "if_hp_more_than" | "if_hp_not_equal" => vec!["AI_USER", "50", "YES"],
                "if_in_bytes" | "if_not_in_bytes" => vec!["LISTB", "YES"],
                "if_in_hwords" | "if_not_in_hwords" => vec!["LISTH", "YES"],
                "if_status" | "if_not_status" => vec!["AI_TARGET", "STATUS1_SLEEP", "YES"],
                "if_status2" | "if_not_status2" => vec!["AI_TARGET", "STATUS2_CONFUSION", "YES"],
                "if_status3" | "if_not_status3" => vec!["AI_TARGET", "STATUS3_LEECHSEED", "YES"],
                "if_random_less_than" => vec!["128", "YES"],
                "if_stat_level_equal" | "if_stat_level_more_than" | "if_stat_level_less_than" => vec!["AI_USER", "STAT_ATK", "6", "YES"],
                "if_type_effectiveness" => vec!["AI_EFFECTIVENESS_x1", "YES"],
                "if_side_affecting" => vec!["AI_USER", "SIDE_STATUS_REFLECT", "YES"],
                "if_any_move_disabled" | "if_any_move_encored" => vec!["AI_USER", "YES"],
                "if_status_in_party" => vec!["AI_TARGET", "STATUS1_POISON", "YES"],
                other => panic!("no arguments for {other}: add them here"),
            }
        };
        for c in AI_COMMANDS {
            let a = args(c);
            let lines: Vec<(&str, &[&str])> = vec![("T:", &[]), (c, a.as_slice()), ("end", &[]), ("YES:", &[]), ("end", &[]), ("LISTH:", &[]), (".2byte", &["MOVE_TACKLE"]), (".2byte", &["-1"]), ("LISTB:", &[]), (".byte", &["TYPE_NORMAL"]), (".byte", &["-1"])];
            decide(&data, &lines, &user, &foe, base.clone(), 3).unwrap_or_else(|e| panic!("{c}: {e}"));
        }
        // get_weather: rain reads as AI_WEATHER_RAIN; no weather leaves the result as it was (a stale 1 from
        // get_protect_count still reads as AI_WEATHER_RAIN, as in FireRed).
        let weather = |w: u16, uses: u8| branch(&data, &[("get_protect_count", &["AI_USER"]), ("get_weather", &[]), ("if_equal", &["AI_WEATHER_RAIN", "YES"])], &user, &foe, AiView { weather: w, protect_uses: [uses, 0], ..base.clone() });
        assert!(weather(1, 0) && !weather(0, 0) && weather(0, 1) && !weather(1 << 5, 1));
        // get_protect_count, is_first_turn_for, get_turn_count, count_alive_pokemon by side.
        assert!(branch(&data, &[("get_protect_count", &["AI_USER"]), ("if_equal", &["2", "YES"])], &user, &foe, AiView { protect_uses: [2, 0], ..base.clone() }));
        assert!(!branch(&data, &[("get_protect_count", &["AI_TARGET"]), ("if_equal", &["2", "YES"])], &user, &foe, AiView { protect_uses: [2, 0], ..base.clone() }));
        assert!(branch(&data, &[("is_first_turn_for", &["AI_TARGET"]), ("if_equal", &["1", "YES"])], &user, &foe, AiView { first_turn: [0, 1], ..base.clone() }));
        assert!(!branch(&data, &[("is_first_turn_for", &["AI_USER"]), ("if_equal", &["1", "YES"])], &user, &foe, AiView { first_turn: [0, 1], ..base.clone() }));
        assert!(branch(&data, &[("get_turn_count", &[]), ("if_equal", &["7", "YES"])], &user, &foe, AiView { turn: 7, ..base.clone() }));
        assert!(!branch(&data, &[("get_turn_count", &[]), ("if_equal", &["7", "YES"])], &user, &foe, AiView { turn: 6, ..base.clone() }));
        assert!(branch(&data, &[("count_alive_pokemon", &["AI_TARGET"]), ("if_equal", &["2", "YES"])], &user, &foe, AiView { alive_others: [0, 2], ..base.clone() }));
        assert!(!branch(&data, &[("count_alive_pokemon", &["AI_USER"]), ("if_equal", &["2", "YES"])], &user, &foe, AiView { alive_others: [0, 2], ..base.clone() }));
        // if_more_than, if_less_than.
        assert!(branch(&data, &[("get_protect_count", &["AI_USER"]), ("if_more_than", &["1", "YES"])], &user, &foe, AiView { protect_uses: [2, 0], ..base.clone() }));
        assert!(!branch(&data, &[("get_protect_count", &["AI_USER"]), ("if_more_than", &["1", "YES"])], &user, &foe, AiView { protect_uses: [1, 0], ..base.clone() }));
        assert!(branch(&data, &[("get_protect_count", &["AI_USER"]), ("if_less_than", &["1", "YES"])], &user, &foe, base.clone()));
        // if_side_affecting by side and bit.
        assert!(branch(&data, &[("if_side_affecting", &["AI_TARGET", "SIDE_STATUS_REFLECT", "YES"])], &user, &foe, AiView { side_status: [0, 1], ..base.clone() }));
        assert!(!branch(&data, &[("if_side_affecting", &["AI_USER", "SIDE_STATUS_REFLECT", "YES"])], &user, &foe, AiView { side_status: [0, 1], ..base.clone() }));
        assert!(!branch(&data, &[("if_side_affecting", &["AI_TARGET", "SIDE_STATUS_MIST", "YES"])], &user, &foe, AiView { side_status: [0, 1], ..base.clone() }));
        // if_in_hwords: the target's last move.
        assert!(branch(&data, &[("get_last_used_move", &["AI_TARGET"]), ("if_in_hwords", &["LISTH", "YES"])], &user, &foe, base.clone()));
        assert!(!branch(&data, &[("get_last_used_move", &["AI_TARGET"]), ("if_not_in_hwords", &["LISTH", "YES"])], &user, &foe, base.clone()));
        // if_level_cond: 0 above, 1 below, 2 equal (the user is level 20, the target 10).
        assert!(branch(&data, &[("if_level_cond", &["0", "YES"])], &user, &foe, base.clone()));
        assert!(!branch(&data, &[("if_level_cond", &["1", "YES"])], &user, &foe, base.clone()));
        assert!(!branch(&data, &[("if_level_cond", &["2", "YES"])], &user, &foe, base.clone()));
        // if_user_faster with the weather: SWIFT SWIM doubles the user in rain on the engine's path only.
        let mut swimmer = user.clone();
        swimmer.ability = 33;
        swimmer.stats[3] = 30;
        let mut quick = foe.clone();
        quick.stats[3] = 40;
        assert!(branch(&data, &[("if_user_faster", &["YES"])], &swimmer, &quick, AiView { speed_weather: 1, ..base.clone() }));
        assert!(!branch(&data, &[("if_user_faster", &["YES"])], &swimmer, &quick, base.clone()));
        assert!(!branch(&data, &[("if_target_faster", &["YES"])], &swimmer, &quick, AiView { speed_weather: 1, ..base.clone() }));
        // if_status_in_party: the player's party by AI_TARGET, the status equal to the mask.
        let mut party = [u32::MAX; 6];
        party[1] = 1 << 3;
        assert!(branch(&data, &[("if_status_in_party", &["AI_TARGET", "STATUS1_POISON", "YES"])], &user, &foe, AiView { party_status: [[u32::MAX; 6], party], ..base.clone() }));
        assert!(!branch(&data, &[("if_status_in_party", &["AI_USER", "STATUS1_POISON", "YES"])], &user, &foe, AiView { party_status: [[u32::MAX; 6], party], ..base.clone() }));
        assert!(!branch(&data, &[("if_status_in_party", &["AI_TARGET", "STATUS1_ANY", "YES"])], &user, &foe, AiView { party_status: [[u32::MAX; 6], party], ..base.clone() }));
        // get_ability: the record first; a kind of two abilities draws once, none drawn otherwise.
        let script: &[(&str, &[&str])] = &[("T:", &[]), ("get_ability", &["AI_TARGET"]), ("end", &[])];
        let draws = |view: AiView| decide(&data, script, &user, &foe, view, 9).unwrap().1;
        let two = AiView { target_abilities: [50, 62], ..base.clone() };
        assert_eq!(draws(two.clone()) - draws(AiView { target_abilities: [50, 0], ..base.clone() }), 1);
        assert_eq!(draws(AiView { recorded_ability: 51, ..two.clone() }), draws(AiView { target_abilities: [50, 0], ..base.clone() }));
        assert!(branch(&data, &[("get_ability", &["AI_TARGET"]), ("if_equal", &["ABILITY_KEEN_EYE", "YES"])], &user, &foe, AiView { recorded_ability: 51, ..two.clone() }));
        crate::engine::set_on(false);
    }

    /// The view as the battle fills it: CLOUD NINE takes the weather away from the damage and the speed, never
    /// from get_weather.
    #[test]
    fn the_decisions_view_of_the_weather() {
        let data = Data::source();
        let all = crate::battle_data::BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
        crate::engine::load_for_tests(all);
        crate::engine::set_on(true);
        let mut b = Battle::new(&data, 4);
        b.flags = 3;
        b.weather = 1;
        let v = b.ai_view();
        assert_eq!((v.weather, v.damage_weather, v.speed_weather), (1, 1, 1));
        b.mons[0].ability = 13; // CLOUD NINE
        let v = b.ai_view();
        assert_eq!((v.weather, v.damage_weather, v.speed_weather), (1, 0, 0));
        crate::engine::set_on(false);
    }

    /// M3 AI: results compare as the source's numbers (AI_WEATHER_SUN is 0, a gender is a number), halfword lists
    /// end at -1, and the side statuses the scripts name are known.
    #[test]
    fn decision_values_lists_and_side_statuses() {
        let data = Data::source();
        assert!(ai_same("0", "AI_WEATHER_SUN") && ai_same("AI_WEATHER_HAIL", "3") && !ai_same("AI_WEATHER_RAIN", "AI_WEATHER_SUN"));
        assert!(ai_same("254", "MON_FEMALE") && ai_same("MOVE_MOST_POWERFUL", "2") && ai_same("EFFECT_HIT", "EFFECT_HIT"));
        assert!(ai_same("10", "TYPE_FIRE") && !ai_same("EFFECT_HIT", "EFFECT_SLEEP"));
        let list = "AI_CV_MirrorMove_EncouragedMovesToMirror";
        assert!(result_in_hword_list(&data, list, "MOVE_SING").unwrap());
        assert!(!result_in_hword_list(&data, list, "MOVE_TACKLE").unwrap());
        assert_eq!(side_status_bits("SIDE_STATUS_SAFEGUARD").unwrap(), 1 << 5);
        assert!(side_status_bits("SIDE_STATUS_X4").is_err());
    }

    /// M3 AI on the new engine: a trainer's decisions run for moves outside today's data (EXPLOSION here) and
    /// read the parties: CheckBadMove gives EXPLOSION -10 when the trainer has no one else standing and the
    /// player has (count_alive_pokemon), -1 when neither has (AI_CBM_Explosion, battle_ai_scripts.s 225-232).
    #[test]
    fn a_trainer_s_decisions_read_the_parties() {
        let data = Data::source();
        let all = crate::battle_data::BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
        crate::engine::load_for_tests(all.clone());
        crate::engine::set_on(true);
        let explosion_score = |player_others: Vec<(u16, u32)>, trainer_others: Vec<(u16, u32)>| {
            let mut b = Battle::new(&data, 6);
            b.flags = 3;
            b.is_wild = false;
            b.mons[1] = kind(&data, "Pidgey", 20, &["MOVE_GROWL"]);
            b.mons[1].moves = vec!["MOVE_EXPLOSION".into(), "MOVE_GROWL".into()];
            b.mons[1].pp = vec![5, 40];
            b.mons[1].ability = 51;
            b.mons[0].ability = 65;
            b.party_others = [player_others, trainer_others];
            b.foe_choice(&data).unwrap();
            b.last_ai.clone().unwrap().scores[0] as i32
        };
        let alone_vs_two = explosion_score(vec![(20, 0), (15, 0)], vec![]);
        let alone_vs_none = explosion_score(vec![(0, 0)], vec![]);
        let with_others = explosion_score(vec![(20, 0)], vec![(30, 0)]);
        crate::engine::set_on(false);
        assert_eq!(alone_vs_none - alone_vs_two, 9, "-1 against -10: {alone_vs_none} {alone_vs_two}");
        assert_eq!(with_others - alone_vs_none, 1, "with others standing, no penalty: {with_others} {alone_vs_none}");
    }

    /// DISABLE at the turn: the player cannot choose the disabled move (BattleScript_SelectingDisabledMove), and a
    /// side whose only usable move is disabled STRUGGLES (CheckMoveLimitations).
    #[test]
    fn a_disabled_move_cannot_be_chosen() {
        let data = Data::source();
        let mut b = Battle::new(&data, 2);
        b.flags = 3;
        b.mons[0] = kind(&data, "Rattata", 15, &["MOVE_TACKLE", "MOVE_TAIL_WHIP"]);
        b.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL"]);
        b.disabled_move[0] = Some("MOVE_TACKLE".into());
        b.disable_timer[0] = 3;
        assert_eq!(b.play(&data, 0).unwrap_err(), "RATTATA's TACKLE is disabled!");
        assert!(b.play(&data, 1).is_ok());
        b.mons[0].pp[1] = 0;
        assert!(b.play(&data, 0).is_ok());
        assert!(b.log.iter().any(|l| l.contains("used STRUGGLE!")), "{:?}", b.log);
    }

    /// AI_CV_Heal5 (battle_ai_scripts.s 1417-1423): `if_doesnt_have_move_with_effect AI_TARGET, EFFECT_SNATCH`
    /// never jumps in the original, so a RECOVER below 70% HP against a faster foe gets +2 only past two draws
    /// (100 and 20 in 256: about 56% of the time), not past one (about 92%, as when it jumped to AI_CV_Heal6).
    #[test]
    fn a_trainers_recover_reaches_the_heal_lines_as_firered_does() {
        let data = Data::source();
        let mut counts = std::collections::BTreeMap::<i16, usize>::new();
        let runs = 4000;
        for seed in 1..=runs {
            let mut rng = Rng { state: seed, calls: 0 };
            let mut user = kind(&data, "Kadabra", 30, &["MOVE_RECOVER"]);
            user.hp = user.stats[0] * 2 / 5;
            let mut foe = kind(&data, "Pidgeotto", 30, &["MOVE_GUST"]);
            foe.stats[3] = user.stats[3] + 50;
            let ai = choose_as(&data, &user, &foe, &mut rng, false).unwrap();
            *counts.entry(ai.scores[0]).or_default() += 1;
        }
        let top = *counts.keys().max().unwrap();
        let share = counts[&top] as f64 / runs as f64;
        assert!((0.50..0.62).contains(&share), "{counts:?}: +2 in {share:.3} of the runs, FireRed about 0.562");
    }

    /// BL-3088: a wild foe chooses as the original does (battle_controller_opponent.c): draws of Random() & 3
    /// until the slot holds a move, never the decision scripts. With two moves the first draw that is 0 or 1 is
    /// the choice, every draw before it made and counted.
    #[test]
    fn a_wild_foe_draws_its_move_and_asks_no_script() {
        let data = Data::source();
        let mut seen = [0usize; 2];
        for seed in 1..200 {
            let mut b = Battle::new(&data, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = kind(&data, "Charmander", 12, &["MOVE_SCRATCH"]);
            b.mons[1] = kind(&data, "Jigglypuff", 12, &["MOVE_SING", "MOVE_DEFENSE_CURL"]);
            let mut expect = b.rng.clone();
            let mut draws = 0;
            let slot = loop {
                draws += 1;
                let slot = usize::from(expect.next() & 3);
                if slot < 2 {
                    break slot;
                }
            };
            let before = b.rng.calls;
            let got = b.foe_choice(&data).unwrap();
            assert_eq!((got, b.rng.calls - before), (slot, draws), "seed {seed}");
            assert!(b.last_ai.is_none(), "no script was asked");
            seen[got] += 1;
        }
        assert!(seen[0] > 60 && seen[1] > 60, "{seen:?}: both moves come up about evenly");
    }

    /// BL-3088: the released kinds whose moves stopped the decision scripts now play a whole turn, as a wild foe
    /// and as a trainer's (the scripts' STATUS2 / STATUS3 names and two instructions were not built).
    #[test]
    fn a_foe_that_knows_wrap_sing_supersonic_water_sport_or_leech_seed_plays_its_turn() {
        let data = Data::source();
        let foes: [(&str, &[&str]); 6] = [
            ("Ekans", &["MOVE_WRAP", "MOVE_LEER"]),
            ("Jigglypuff", &["MOVE_SING", "MOVE_DEFENSE_CURL"]),
            ("Zubat", &["MOVE_LEECH_LIFE", "MOVE_SUPERSONIC"]),
            ("Goldeen", &["MOVE_PECK", "MOVE_TAIL_WHIP", "MOVE_WATER_SPORT"]),
            ("Ivysaur", &["MOVE_TACKLE", "MOVE_GROWL", "MOVE_LEECH_SEED"]),
            ("Seaking", &["MOVE_PECK", "MOVE_TAIL_WHIP", "MOVE_WATER_SPORT", "MOVE_SUPERSONIC"]),
        ];
        for (name, moves) in foes {
            for wild in [true, false] {
                for seed in 1..40 {
                    let mut b = Battle::new(&data, seed);
                    b.flags = 3;
                    b.is_wild = wild;
                    b.mons[0] = kind(&data, "Charmander", 14, &["MOVE_SCRATCH", "MOVE_GROWL"]);
                    b.mons[1] = kind(&data, name, 14, moves);
                    for turn in 0..3 {
                        if b.winner.is_some() {
                            break;
                        }
                        let r = b.play(&data, turn % 2);
                        assert!(r.is_ok(), "{name}, wild {wild}, seed {seed}, turn {turn}: {r:?}");
                    }
                }
            }
        }
    }

    /// BL-3087: LEECH SEED on today's rules. The target is seeded with FireRed's line, loses an eighth of its
    /// most HP at the end of each turn and the user gains what it lost; a GRASS target is not affected; a seeded
    /// one "evaded the attack!"; the seed's drain comes before poison.
    #[test]
    fn leech_seed_seeds_drains_and_spares_grass() {
        let data = Data::source();
        let mut seeded = None;
        for seed in 1..60 {
            let mut b = Battle::new(&data, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = kind(&data, "Bulbasaur", 20, &["MOVE_LEECH_SEED"]);
            b.mons[1] = kind(&data, "Charmander", 20, &["MOVE_GROWL"]);
            b.mons[0].hp -= 20;
            let (hp_user, hp_foe) = (b.mons[0].hp, b.mons[1].hp);
            b.log.clear();
            b.play(&data, 0).unwrap();
            if b.mons[1].status3 & (1 << 2) == 0 {
                continue; // it missed
            }
            let eighth = (b.mons[1].stats[0] / 8).max(1);
            assert!(b.log.iter().any(|l| l == "Charmander was seeded!"), "{:?}", b.log);
            assert_eq!(b.mons[1].status3 & 0b111, 1 << 2, "seeded for side 0");
            assert_eq!((hp_foe - b.mons[1].hp, b.mons[0].hp - hp_user), (eighth, eighth), "{:?}", b.log);
            assert!(b.log.iter().any(|l| l.starts_with("Charmander's health is sapped by LEECH SEED!")), "{:?}", b.log);
            // Again on a seeded target: FireRed's own line, no second seed.
            b.log.clear();
            b.play(&data, 0).unwrap();
            if b.log.iter().any(|l| l == "Charmander evaded the attack!") {
                seeded = Some(seed);
                break;
            }
        }
        assert!(seeded.is_some(), "no seed landed twice in 60 seeds");
        // A GRASS target is never seeded.
        for seed in 1..40 {
            let mut b = Battle::new(&data, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = kind(&data, "Bulbasaur", 20, &["MOVE_LEECH_SEED"]);
            b.mons[1] = kind(&data, "Oddish", 20, &["MOVE_ABSORB"]);
            b.play(&data, 0).unwrap();
            assert_eq!(b.mons[1].status3 & (1 << 2), 0, "seed {seed}: {:?}", b.log);
        }
    }
}
