//! Bounded native port of the opening rival battle. Original AI script data is
//! executed directly; unsupported state/opcodes are errors, never fallback AI.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::show::ShowEvent;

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
    /// FV-1: what the battle shows as the kind's name when `name` is a form's key ("Rattata_Alola" shows RATTATA).
    #[serde(skip)]
    pub label: Option<String>,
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
/// The moves Showdown aims at the user or its partner (`target: "adjacentAllyOrSelf"`, sim/dex-moves.ts 8): ACUPRESSURE alone (moves.ts 163).
/// Their row's target is FireRed's MOVE_TARGET_USER (tools/modern_class_a.py): at the user in a single battle; in a double battle the player
/// picks the user or the partner (validTargetLoc, sim/battle.ts 2439-2440), a partner that has fainted turns it back on the user (2487-2490),
/// and a call with no target (METRONOME, the AI) is at the user (getRandomTarget, 2518).
pub const ALLY_OR_SELF: &[&str] = &["MOVE_ACUPRESSURE"];

/// Modern's table (data/modern.json: tools/import_modern.py from Showdown's pinned data, D-231/D-233), compiled in:
/// each FireRed move's power, accuracy (null: it never misses), PP, type (FireRed's numbers), category and
/// priority by FireRed's constant name; each kind's base stats in FireRed's order (HP, ATTACK, DEFENSE, SPEED,
/// SP. ATK, SP. DEF) by SPECIES_ name.
pub fn modern_table() -> &'static serde_json::Value {
    static TABLE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/modern.json"))).expect("Generated Modern data"))
}

/// MA-2's rows (data/modern-class-a.json, made with modern.json by tools/import_modern.py): the added moves that
/// are one of FireRed's effects with numbers, as rows of FireRed's move table, compiled in. Modern only (MM-1):
/// only BattleData::with_modern_numbers reads them.
pub fn modern_class_a() -> &'static serde_json::Value {
    static TABLE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/modern-class-a.json"))).expect("Generated Modern Class A rows"))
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
    let key = format!("SPECIES_{}", name.to_ascii_uppercase());
    let t = modern_table()["species"].get(&key).or_else(|| modern_table()["alolan_forms"].get(&key))?["types"].as_array()?;
    Some([t.first()?.as_u64()? as u8, t.get(1)?.as_u64()? as u8])
}

/// A kind's base stats in Modern's table, by its battle name (`Bulbasaur`): FireRed's order.
pub fn modern_base(name: &str) -> Option<[u16; 6]> {
    let key = format!("SPECIES_{}", name.to_ascii_uppercase());
    let stats = modern_table()["species"].get(&key).or_else(|| modern_table()["alolan_forms"].get(&key))?["base_stats"].as_array()?;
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
        let mut data: Self = serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/battle.json")))
            .expect("Imported battle data");
        for (id, mv) in &mut data.moves {
            mv.category = category(id);
        }
        let core = crate::core::Data::source();
        for species in &mut data.species {
            let symbol = format!("SPECIES_{}", species.name.to_ascii_uppercase());
            if let Some(id) = core.ids.get(&symbol) {
                // The name every screen shows is the game's own (gSpeciesNames: "NIDORAN" with its sign, "MR. MIME").
                species.label = Some(core.species_label(*id));
            }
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
        // FV-1: each Alolan form is a kind of the battle data of its own, keyed by its kind's name and `_Alola` (the key the
        // models and portraits are found by), with its kind's default moves and yields and its own stats, types and abilities;
        // the battle shows the kind's name (`label`).
        for row in core.forms.all() {
            let kanto_name = core.species_id_name(row.kind).replace(' ', "_");
            let Some(kanto) = data.species.iter().find(|s| s.name.eq_ignore_ascii_case(&kanto_name)).cloned() else { continue };
            let mut form = kanto.clone();
            form.name = format!("{}_Alola", kanto.name);
            form.label = kanto.label.clone().or_else(|| Some(kanto.name.clone()));
            form.base = row.species.base;
            form.abilities = row.species.abilities;
            form.types = row.types_firered;
            data.species.push(form);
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
            // A roll that is a list gives one value to each draw, in order; when the list is spent a draw has nothing fixed
            // for it (a case that names how many draws the simulator makes finds the engine's extra one).
            let fixed = match t.rolls.get_mut(name) {
                Some(serde_json::Value::Array(list)) => (!list.is_empty()).then(|| list.remove(0)),
                other => other.map(|v| v.clone()),
            };
            match fixed {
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
/// The kind key of the unidentified GHOST's picture (gGhostFrontPic): the picture file is `battle/ghost_front.png`.
pub const GHOST_KIND: &str = "Ghost";
/// BATTLE_TYPE_GHOST and BATTLE_TYPE_GHOST_UNVEILED (include/battle.h 61-70): a Pokemon Tower battle without the SILPH SCOPE
/// (the foe is an unidentified GHOST: the player's moves are refused, its own are "Get out", only RUN works, and no ball
/// reaches it) and the MAROWAK battle with it (the foe unveiled, an ordinary fight in which no ball reaches it either).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Ghost {
    #[default]
    None,
    Unknown,
    Unveiled,
}

/// What the player's RUN did: away, a failed try (the foe's turn follows), or not allowed (back to the menu, no
/// turn spent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunResult {
    Escaped,
    Failed,
    Forbidden,
}

/// The status condition a status1 value shows in FireRed's battle box (see `Mon::status_label`).
pub fn status_label_of(s: u32) -> Option<&'static str> {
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
    /// The party Pokemon's POKeRUS byte (MON_DATA_POKERUS; pokerus.rs): MonGainEVs doubles its yield once it has had it. 0 for one made
    /// for the battle.
    #[serde(default)]
    pub pokerus: u8,
    /// TryRunFromBattle: Run Away or a held Smoke Ball.
    pub always_run: bool,
    /// A held SMOKE BALL (HOLD_EFFECT_CAN_ALWAYS_RUN), which TryRunFromBattle reads before RUN AWAY and which
    /// has its own line.
    pub smoke_ball: bool,
    /// Its original trainer's number and name (None: the player's), for IsTradedMon (`Battle::is_other_trainer`).
    #[serde(skip)]
    pub ot_id: u32,
    #[serde(skip)]
    pub ot_name: Option<String>,
    /// SZ-1: its height scalar (size.rs), 128 (average) for one made for the battle (a trainer's); a wild one's decides the experience it
    /// is worth (SZ-5) and the size it is drawn at (SZ-3).
    #[serde(skip)]
    pub size: u8,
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
    /// POWER TRICK is up (its ATTACK and DEFENSE are swapped in `stats`; a second use swaps them back, leaving the field or the battle swaps them back too).
    pub power_trick: bool,
    /// The player's badges (bit n: FLAG_BADGE0{n+1}_GET) on the player's own Pokemon in battle, 0 on the foe's: what
    /// FireRed's badge boosts read (ShouldGetStatBadgeBoost, pokemon.c 2381-2382: the player's side only).
    pub badges: u8,
    /// FLASH FIRE's flag (gBattleResources->flags RESOURCE_FLAG_FLASH_FIRE, include/battle.h 137): set when it took a
    /// FIRE move; cleared at the battle's start, every coming in (SwitchInClearSetData, BATON PASS too) and a faint.
    pub flash_fire: bool,
    /// MG-6, MG-15: the Mega Evolution this Pokemon is in (the form's key, "charizard_mega_x"), or None. A state of the
    /// battle only: the party Pokemon is never changed (`sync_to_pokemon` keeps its own stats).
    #[serde(default)]
    pub mega: Option<String>,
    /// CASTFORM's look in this battle (`fr_forms::castform::Look`: 0 normal, 1 sunny, 2 rainy, 3 snowy; gBattleMonForms): the picture's key. Its
    /// types are the look's. It is its own again when it leaves (`switch_out_abilities`).
    #[serde(default)]
    pub castform: u8,
}
/// The one key rule for a battler's kind (Mon::kind_key, the show's battle boxes): the kind's name as the battle
/// holds it ("Mr. Mime", "Farfetch'd") to the key the models and pictures use ("mr_mime", "farfetchd").
pub fn kind_key_of(species: &str) -> String {
    species.to_lowercase().replace(['\'', '.'], "").replace([' ', '-'], "_") // kind-key-source: the one rule
}
impl Mon {
    /// The battler's kind as the game keys kinds everywhere (the models, the Summary, the POKéDEX:
    /// models::species_key): the SPECIES_ constant's name in lower case ("bulbasaur", "mr_mime", "nidoran_f").
    /// Taken from the kind, never from `name`, which shows a nickname when the Pokémon has one.
    pub fn kind_key(&self) -> String {
        kind_key_of(&self.species)
    }
    /// The name a line says for this Pokemon, in capitals: its own name, and the kind's when that is blank, so a "sent out" line never has a
    /// blank where the name goes (the owner's find, 0.17.3: "SAILOR sent out ").
    pub fn shown_name(&self) -> String {
        if self.name.trim().is_empty() { self.species.replace('_', " ").to_uppercase() } else { self.name.to_uppercase() }
    }
    /// The status condition as FireRed's battle box shows it (BL-2953, D-51): SLP, PSN (also bad
    /// poison), BRN, FRZ or PAR; None when healthy.
    pub fn status_label(&self) -> Option<&'static str> {
        status_label_of(self.status)
    }
    /// CalculateMonStats/CALC_STAT/ModifyStatByNature (pokemon.c).
    pub fn create(
        data: &Data,
        index: usize,
        ivs: [u16; 6],
        evs: [u16; 6],
        personality: u32,
    ) -> Result<Self, String> {
        Self::create_at_level(data, index, 5, ivs, evs, personality)
    }
    /// A battler of the battle data's kind `index` at `level`, with its default moves. Never an index into a table that
    /// may lack what is asked: each default move's PP comes from move_data (today's moves, else the engine's whole
    /// table, 355 moves); a kind, nature, level or move in no table is an Err naming it (Brock's ONIX and SCREECH,
    /// 0.9.1).
    pub fn create_at_level(
        data: &Data,
        index: usize,
        level: u16,
        ivs: [u16; 6],
        evs: [u16; 6],
        personality: u32,
    ) -> Result<Self, String> {
        let species = data.species.get(index).ok_or_else(|| format!("No kind number {index} in the battle data"))?;
        let nature = data.natures.get((personality % 25) as usize).ok_or_else(|| format!("No nature {} in the battle data", personality % 25))?;
        let experience = *data.experience.get(level.min(100) as usize).ok_or_else(|| format!("No experience for level {level} in the battle data"))?;
        let pp = species
            .moves
            .iter()
            .map(|m| data.move_data(m).map(|mv| mv.pp).ok_or_else(|| format!("{}'s move {m} is in no move table", species.name)))
            .collect::<Result<Vec<u8>, String>>()?;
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
                let modifier = nature[i - 1];
                ((n + 5) as i32 * (100 + 10 * modifier as i32) / 100) as u16
            };
        }
        Ok(Self {
            name: species.label.clone().unwrap_or_else(|| species.name.clone()),
            species: species.name.clone(),
            level,
            stats,
            hp: stats[0],
            types: species.types,
            stages: [6; 7],
            moves: species.moves.clone(),
            pp,
            personality,
            ivs,
            evs,
            experience,
            status: 0,
            status2: 0,
            status3: 0,
            poke_ball: 4,
            pokerus: 0,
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
            power_trick: false,
            badges: 0,
            flash_fire: false,
            mega: None,
            castform: 0,
            // SH-2: a Pokemon made for a battle (a trainer's) is never shiny, as OT_ID_RANDOM_NO_SHINY makes it (pokemon.c 1775-1800).
            ot_id: if crate::core::shiny_value(0, personality) >= crate::core::SHINY_ODDS_MODERN { 0 } else { 0x8000_0000 },
            ot_name: None,
            size: crate::size::AVERAGE,
        })
    }
    /// Levels from experience by the kind's growth curve (GetLevelFromMonExp), one at a time: each
    /// recalculates the stats and raises HP by the gain. Returns the levels reached. No new moves or
    /// evolution yet (BL-2861 T2, plain levelling for 0.4.0, decision D-44).
    /// The experience bar as it stands (WS-7): the experience within the level and the level's span; (0, 1) at 100.
    pub fn exp_bar(&self, data: &Data, index: usize) -> (u32, u32) {
        let table = data.growth_tables.get(data.species[index].growth).unwrap_or(&data.experience);
        let (lo, hi) = (table.get(usize::from(self.level)).copied().unwrap_or(0), table.get(usize::from(self.level) + 1).copied());
        match hi {
            Some(hi) if self.level < 100 => (self.experience.saturating_sub(lo).min(hi - lo), (hi - lo).max(1)),
            _ => (0, 1),
        }
    }
    pub fn gain_level_steps(&mut self, data: &Data, index: usize) -> Vec<(u16, u16, u16)> {
        self.gain_level_stats(data, index).into_iter().map(|(level, hp, max_hp, _, _)| (level, hp, max_hp)).collect()
    }
    /// `gain_level_steps` with the stats before and after each level too (what the level-up window shows, Cmd_drawlvlupbox).
    pub fn gain_level_stats(&mut self, data: &Data, index: usize) -> Vec<(u16, u16, u16, [u16; 6], [u16; 6])> {
        let table = data
            .growth_tables
            .get(data.species[index].growth)
            .unwrap_or(&data.experience);
        let mut reached = Vec::new();
        while self.level < 100 && table.get(usize::from(self.level) + 1).is_some_and(|&need| self.experience >= need) {
            // The window shows the party Pokemon's own stats (Cmd_drawlvlupbox reads GetMonData), POWER TRICK's swap undone.
            let before = self.unswapped_stats();
            self.level += 1;
            self.recalculate(data, index);
            reached.push((self.level, self.hp, self.stats[0], before, self.unswapped_stats()));
        }
        reached
    }
    /// The levels reached, each with the current and the maximum HP the Pokemon has at that level.
    pub fn gain_levels(&mut self, data: &Data, index: usize) -> Vec<u16> {
        self.gain_level_steps(data, index).into_iter().map(|(level, _, _)| level).collect()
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
        // POWER TRICK stays up through a level gained: its ATTACK and DEFENSE stay swapped (the volatile holds until it leaves the field).
        if self.power_trick {
            self.stats.swap(1, 2);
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
        // FV-1: a form is the battle data's kind of its own, "Rattata_Alola" (`core.forms`).
        let species_name = match core_data.forms.row(pokemon.species, pokemon.form) {
            Some(row) => row.key.clone(),
            None => species_name.to_string(),
        };
        let species_index = data
            .species
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&species_name))
            .ok_or_else(|| format!("Battle data missing species {species_name}"))?;
        let species = &data.species[species_index];
        let core_species = core_data
            .kind_row(pokemon.species, pokemon.form)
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
            || core_data.kind_has_type(pokemon.species, pokemon.form, 3)?
            || core_data.kind_has_type(pokemon.species, pokemon.form, 8)?;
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
            name: pokemon.nickname.clone().unwrap_or_else(|| species.label.clone().unwrap_or_else(|| species.name.clone())),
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
            pokerus: pokemon.pokerus,
            ability,
            always_run: ability == 50 || smoke_ball,
            smoke_ball,
            ot_id: pokemon.ot_id,
            ot_name: pokemon.ot_name.clone(),
            size: pokemon.size,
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
            power_trick: false,
            badges: 0,
            flash_fire: false,
            mega: None,
            castform: 0,
            held_item_name: core_data.items.get(&pokemon.held_item).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
        })
    }
    /// The stats as the party Pokemon has them: POWER TRICK's swap undone (Showdown's clearVolatile sets the species again on leaving).
    pub fn unswapped_stats(&self) -> [u16; 6] {
        let mut s = self.stats;
        if self.power_trick {
            s.swap(1, 2);
        }
        s
    }
    /// This Pokemon as it goes back to the party or the foe's bench: POWER TRICK ends with the switch (Showdown's clearVolatile sets the species
    /// again, sim/pokemon.ts 1530 and 1581), so its own ATTACK and DEFENSE are back.
    pub fn leaving(&self) -> Mon {
        let mut m = self.clone();
        (m.stats, m.power_trick) = (self.unswapped_stats(), false);
        m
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
        if !transformed && self.mega.is_none() {
            (m.level, m.stats) = (self.level, self.unswapped_stats());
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
        // A Mega Evolution is a state of the battle (MG-15): the party Pokemon keeps its own stats.
        if !transformed && self.mega.is_none() {
            pokemon.stats = self.unswapped_stats();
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
    base_damage_core(attacker, defender, power, move_type, critical, physical, 0, false, true, false, false, Doubles::default())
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
    base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, false, true, false, Doubles::default())
}
/// `base_damage_in` with REFLECT (physical branch) or LIGHT SCREEN (special branch) up on the defender's side,
/// not for a critical hit: the damage halved after the burn's halving, before the weather (pokemon.c 2541-2548,
/// 2591-2598; a double battle's two thirds are `Doubles`). `screen` says the matching screen is up.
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
    // The trainer AI's damage (AI_CalcDmg is CalculateBaseDamage, FireRed's form): HUGE POWER and PURE POWER double a physical move's
    // ATTACK (pokemon.c 2437-2438), PLUS and MINUS pair with the other on the field (2484-2487; here the two battlers).
    let mut user = attacker.clone();
    if physical && matches!(user.ability, 37 | 74) {
        user.stats[1] = (2 * u32::from(user.stats[1])).min(u32::from(u16::MAX)) as u16;
    }
    let paired = (attacker.ability == 57 && defender.ability == 58) || (attacker.ability == 58 && defender.ability == 57);
    let doubles = Doubles { today: Today { plus_minus: !physical && paired, ..Today::default() }, ..Doubles::default() };
    base_damage_core(&user, defender, power, move_type, critical, physical, weather, solar_beam, false, true, screen, doubles)
}
/// The confusion self-hit, FireRed's form (battle_util.c 1424: a full CalculateBaseDamage, POUND's 40 power, the Pokemon at
/// itself): HUGE POWER and PURE POWER double the ATTACK, and HUSTLE, GUTS and MARVEL SCALE read as they do in a move.
/// Today's confusion damage reads no ability (`base_damage`).
pub fn base_damage_self_hit(mon: &Mon) -> u32 {
    let mut user = mon.clone();
    if matches!(user.ability, 37 | 74) {
        user.stats[1] = (2 * u32::from(user.stats[1])).min(u32::from(u16::MAX)) as u16;
    }
    let mut target = mon.clone();
    if target.ability == 169 {
        target.ability = 0; // FUR COAT is an Alolan ability, not CalculateBaseDamage's
    }
    base_damage_core(&user, &target, 40, 0, false, true, 0, false, true, true, false, Doubles::default())
}
/// What a double battle changes in CalculateBaseDamage (pokemon.c): both of these read CountAliveMonsInBattle(BATTLE_ALIVE_DEF_SIDE)
/// == 2, which counts the places not in gAbsentBattlerFlags (pokemon.c 2672-2678), not the ones with HP.
#[derive(Clone, Copy, Debug, Default)]
pub struct Doubles {
    /// A double battle with both of the target's side's places occupied: REFLECT and LIGHT SCREEN take two thirds,
    /// `2 * (damage / 3)`, in place of a half (pokemon.c 2541-2547, 2591-2597).
    pub two_defenders: bool,
    /// A MOVE_TARGET_BOTH move with both of the target's side's places occupied: `damage /= 2`, after the screen and before
    /// the weather, in the physical branch (pokemon.c 2552-2554) and the special one (2603-2605). Not MOVE_TARGET_FOES_AND_ALLY.
    pub spread_half: bool,
    /// AB-1: the battle's ABILITIES row is MODERN (`Battle::modern_abilities`): the attacking stat's abilities are the
    /// newest games' (`Today`), in place of FireRed's lines for THICK FAT and FLASH FIRE here.
    pub today: Today,
}
/// AB-1, the damage abilities in today's form: the simulator's ModifyAtk / ModifySpA event, one chain for the attacker's
/// handlers (FLASH FIRE's condition, the pinch abilities: priority 5) and the target's (THICK FAT, priority 6), applied
/// once to the attacking stat after its stage (battle-actions.ts getDamage, `modify(atk, chain)`). FireRed's are a
/// halving of the raw stat (THICK FAT), a x1.5 of the damage after the weather (FLASH FIRE) and of the move's power (the
/// pinch abilities), none of them through this chain.
#[derive(Clone, Copy, Debug)]
pub struct Today {
    pub on: bool,
    /// The chain as a fraction of 4096 (4096 for none).
    pub atk_chain: u32,
    /// FireRed's form of PLUS and MINUS (pokemon.c 2484-2487): the attacker holds one and any battler on the field holds the other,
    /// so a special move's SP. ATK is half again (today's form is the chain's, with an ally only).
    pub plus_minus: bool,
    /// Snow's ICE-type DEFENSE (conditions.ts snowscape onModifyDef): 1.5 times the DEFENSE read against this hit, after its stage.
    pub snow_def: bool,
}
impl Default for Today {
    fn default() -> Self {
        Today { on: false, atk_chain: 4096, plus_minus: false, snow_def: false }
    }
}
impl Today {
    /// The chain after one more handler's factor (chainModify: previous times next, rounded, over 4096).
    pub fn chained(self, factor: u32) -> Self {
        Today { on: true, atk_chain: (self.atk_chain * factor + 2048) >> 12, plus_minus: self.plus_minus, snow_def: self.snow_def }
    }
    /// The attacking stat through the chain.
    pub fn apply(self, atk: u32) -> u32 {
        if self.on && self.atk_chain != 4096 { modern_modify(atk, self.atk_chain, 4096) } else { atk }
    }
}
/// `base_damage_screened` in a double battle (`doubles`).
#[allow(clippy::too_many_arguments)]
pub fn base_damage_doubles(
    attacker: &Mon,
    defender: &Mon,
    power: u16,
    move_type: u8,
    critical: bool,
    physical: bool,
    weather: u16,
    solar_beam: bool,
    screen: bool,
    doubles: Doubles,
) -> u32 {
    base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, false, true, screen, doubles)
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
    doubles: Doubles,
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
    // THICK FAT (pokemon.c 2480-2481): a FIRE or ICE move against it has the SP. ATK halved, on the stat before its
    // stage (FireRed's FIRE and ICE are special).
    if engine && !physical && defender.ability == 47 && matches!(move_type, 10 | 15) && !doubles.today.on {
        attack /= 2;
    }
    // HUSTLE (pokemon.c 2482-2483; data/abilities.ts hustle onModifyAtk): half again the ATTACK of a physical move.
    if engine && physical && attacker.ability == 55 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    // PLUS and MINUS (pokemon.c 2484-2487), FireRed's form: the pairing is found by the caller (`Today::plus_minus`).
    if engine && !physical && doubles.today.plus_minus {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    if engine && physical && attacker.ability == 62 && attacker.status != 0 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let atk = if critical && attacker.stages[attack_stage] <= 6 {
        attack as u32
    } else {
        stage(attack, attacker.stages[attack_stage])
    };
    let atk = doubles.today.apply(atk);
    // MARVEL SCALE (pokemon.c 2490-2491): half again the DEFENSE of a physical move at a Pokemon with a status.
    // Today's form (data/abilities.ts marvelscale onModifyDef) is a chain on the stat after its stage.
    let marvel = engine && physical && defender.ability == 63 && defender.status != 0;
    let mut defense = defender.stats[defense_stat];
    if marvel && !doubles.today.on {
        defense = (150 * u32::from(defense) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let def = if critical && defender.stages[defense_stage] >= 6 {
        defense as u32
    } else {
        stage(defense, defender.stages[defense_stage])
    };
    let def = if marvel && doubles.today.on { modern_modify(def, 6144, 4096) } else { def };
    // FUR COAT (an Alolan ability, FV-6f: owned under FireRed's rules too): a physical hit's DEFENSE doubled, after its stage.
    let def = if engine && physical && defender.ability == 169 { def * 2 } else { def };
    let mut damage = atk * power as u32 * (2 * attacker.level as u32 / 5 + 2) / def / 50;
    // CalculateBaseDamage halves only the physical branch, before its final +2.
    if physical && attacker.status & (1 << 4) != 0 && attacker.ability != 62 {
        damage /= 2;
    }
    if screen && !critical {
        if doubles.two_defenders {
            damage = 2 * (damage / 3);
        } else {
            damage /= 2;
        }
    }
    // Moves hitting both targets do half damage in double battles (pokemon.c 2552-2554, 2603-2605).
    if doubles.spread_half {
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
        // FLASH FIRE (pokemon.c 2643-2645): after the weather, a FIRE move of a battler whose flag is set.
        if attacker.flash_fire && move_type == 10 && !doubles.today.on {
            damage = 15 * damage / 10;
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
/// `defense_x2`: FUR COAT's doubling of the defending stat, after its stage (the simulator's ModifyDef).
#[allow(clippy::too_many_arguments)]
pub fn base_damage_modern(attacker: &Mon, defender: &Mon, power: u16, move_type: u8, critical: bool, crit: (u32, u32), physical: bool, weather: u16, solar_beam: bool, modern_burn: bool, defense_x2: bool) -> u32 {
    base_damage_modern_spread(attacker, defender, power, move_type, critical, crit, physical, weather, solar_beam, modern_burn, defense_x2, None)
}
/// `base_damage_modern` for a move that hits more than one target (`spread`: Some((3, 4))): the newest games' multi-target modifier, 0.75,
/// right after the +2 and before the weather and the critical hit (Showdown sim/battle-actions.ts modifyDamage 1791-1795,
/// `this.battle.modify(baseDamage, 0.75)`; the simulator's gen 3 mod has 0.5 for allAdjacentFoes only, which MODERN does not take).
/// The same place takes PARENTAL BOND's second hit, Some((1, 4)) (1796-1800, the bond modifier 0.25 in generation 7 on): one
/// or the other, as the simulator's else-if has it.
#[allow(clippy::too_many_arguments)]
pub fn base_damage_modern_spread(attacker: &Mon, defender: &Mon, power: u16, move_type: u8, critical: bool, crit: (u32, u32), physical: bool, weather: u16, solar_beam: bool, modern_burn: bool, defense_x2: bool, spread: Option<(u32, u32)>) -> u32 {
    base_damage_modern_today(attacker, defender, power, move_type, critical, crit, physical, weather, solar_beam, modern_burn, defense_x2, spread, Today::default())
}
/// `base_damage_modern_spread` with a battle's ABILITIES row (`today`, AB-1).
#[allow(clippy::too_many_arguments)]
pub fn base_damage_modern_today(attacker: &Mon, defender: &Mon, power: u16, move_type: u8, critical: bool, crit: (u32, u32), physical: bool, weather: u16, solar_beam: bool, modern_burn: bool, defense_x2: bool, spread: Option<(u32, u32)>, today: Today) -> u32 {
    if move_type == 9 {
        return 2;
    }
    let (attack_stat, defense_stat, attack_stage, defense_stage) = if physical { (1, 2, 0, 1) } else { (4, 5, 3, 4) };
    let mut attack = attacker.stats[attack_stat];
    // THICK FAT, FireRed's form (AB-1: the ABILITIES row MODERN has it in `today`'s chain instead): the SP. ATK of a special FIRE or ICE move halved.
    if !physical && defender.ability == 47 && matches!(move_type, 10 | 15) && !today.on {
        attack /= 2;
    }
    if physical && attacker.ability == 55 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    if !physical && today.plus_minus {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    if physical && attacker.ability == 62 && attacker.status != 0 {
        attack = (150 * u32::from(attack) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let atk = if critical && attacker.stages[attack_stage] <= 6 { u32::from(attack) } else { stage(attack, attacker.stages[attack_stage]) };
    let atk = today.apply(atk);
    let marvel = physical && defender.ability == 63 && defender.status != 0;
    let mut defense = defender.stats[defense_stat];
    if marvel && !today.on {
        defense = (150 * u32::from(defense) / 100).min(u32::from(u16::MAX)) as u16;
    }
    let def = if critical && defender.stages[defense_stage] >= 6 {
        u32::from(defense)
    } else {
        stage(defense, defender.stages[defense_stage])
    };
    let def = if marvel && today.on { modern_modify(def, 6144, 4096) } else { def };
    let def = if today.snow_def { modern_modify(def, 6144, 4096) } else { def };
    let def = if defense_x2 { def * 2 } else { def };
    let rain = weather & 1 != 0;
    let sun = weather & (0b11 << 5) != 0;
    let power = if solar_beam && weather & (0b111 | 0b11 << 3 | 1 << 7 | 1 << 8) != 0 && !sun { modern_modify(u32::from(power), 1, 2) } else { u32::from(power) };
    let mut damage = (2 * u32::from(attacker.level) / 5 + 2) * power * atk / def.max(1) / 50;
    // FireRed's burn: halves the physical branch inside the formula; with MB-6's switch modern_final does it.
    if !modern_burn && physical && attacker.status & (1 << 4) != 0 && attacker.ability != 62 {
        damage /= 2;
    }
    damage += 2;
    if let Some((num, den)) = spread {
        damage = modern_modify(damage, num, den);
    }
    match (move_type, rain, sun) {
        (11, true, _) | (10, _, true) => damage = modern_modify(damage, 3, 2),
        (10, true, _) | (11, _, true) => damage = modern_modify(damage, 1, 2),
        _ => {}
    }
    // FLASH FIRE, FireRed's form (AB-1: MODERN has it in `today`'s chain): after the weather, x1.5 (the simulator's gen3 and gen4
    // onModifyDamagePhase1, mods/gen4/abilities.ts 143-152).
    if attacker.flash_fire && move_type == 10 && !today.on {
        damage = modern_modify(damage, 3, 2);
    }
    if critical {
        damage = damage * crit.0 / crit.1;
    }
    damage
}

/// MB-3: what the newest games do after the random factor (modifyDamage): the same-type bonus (1.5, as a
/// modifier), the type's effect (`type_steps` doublings, or halvings each rounded down), the burn's ATTACK cut
/// (`burn`, MB-6: 0.5 as a modifier, a physical move of a burned user without GUTS), then REFLECT or LIGHT SCREEN
/// (`screen`, not on a critical hit: its modifier out of 4096, 0 for none; ModifyDamage), and at least 1.
pub fn modern_final(mut damage: u32, stab: bool, type_steps: i32, burn: bool, screen: u32) -> u32 {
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
    if screen != 0 {
        damage = modern_modify(damage, screen, 4096);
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
/// `typed_damage_as` in weather (see `base_damage_in`). Tests only since E-1d (the engine computes its own).
#[cfg(test)]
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
    let mut damage = base_damage_core(attacker, defender, power, move_type, critical, physical, weather, solar_beam, min_one_always, !min_one_always, false, Doubles::default());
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
pub const SEMI_INVULNERABLE: u32 = (1 << 6) | (1 << 7) | (1 << 18) | (1 << 22); // bit 22: PHANTOM FORCE (Modern's added moves)

/// Cmd_accuracycheck and Cmd_critcalc in one, checked against the C vectors: since E-1d only the tests' oracle for
/// the engine's own accuracy and critical rolls (the engine calls accuracy_roll_held and its critcalc).
#[cfg(test)]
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

/// The reel's takes (the promo film): while a take names the lead's moves, the player's Pokemon (battler 0) never misses, so the film shows the move and not
/// "its attack missed!". Off in every game a player plays.
static REEL_LEAD_LANDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Switches the reel's sure hit on or off (the reel's take sets it up; nothing else calls it).
pub fn set_reel_lead_lands(on: bool) {
    REEL_LEAD_LANDS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the battler `actor`'s move lands without an accuracy roll because a reel take asks for it.
pub fn reel_lead_lands(actor: usize) -> bool {
    lead_lands_when(REEL_LEAD_LANDS.load(std::sync::atomic::Ordering::Relaxed), actor)
}

/// The rule alone: with the reel's switch on, the player's battler lands its move and no other does.
fn lead_lands_when(on: bool, actor: usize) -> bool {
    on && actor == 0 /*RED*/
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
    accuracy_roll_with(mv, actor, flags, attacker, defender, rng, 0, skip, false, None, false, false, false)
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
    accuracy_roll_for(mv, actor, flags, attacker, defender, rng, weather, target_item, false, false, false)
}
/// `accuracy_roll_held` for a mover with HUSTLE using a physical move (`hustle`, which the caller works out under the rules'
/// split): the chance 80 in 100 of itself, after the stages (battle_script_commands.c 1073-1074).
#[allow(clippy::too_many_arguments)]
pub fn accuracy_roll_hustle(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
    weather: u16,
    target_item: Option<&crate::engine_items::Held>,
    hustle: bool,
) -> bool {
    accuracy_roll_for(mv, actor, flags, attacker, defender, rng, weather, target_item, false, hustle, false)
}
/// `accuracy_roll_held` for a battle's ABILITIES row (AB-1) and a HUSTLE mover: with `today` the accuracy abilities are the newest
/// games' (COMPOUND EYES 5325/4096, SAND VEIL 3277/4096, HUSTLE 3277/4096 on a physical move, chained in one modifier as the
/// simulator's ModifyAccuracy event does), else FireRed's own lines (130 and 80 percent, each rounded down).
#[allow(clippy::too_many_arguments)]
pub fn accuracy_roll_for(
    mv: &Move,
    actor: usize,
    flags: u8,
    attacker: &Mon,
    defender: &Mon,
    rng: &mut Rng,
    weather: u16,
    target_item: Option<&crate::engine_items::Held>,
    today: bool,
    hustle: bool,
    gravity: bool,
) -> bool {
    let skip = matches!(mv.effect.as_str(), "EFFECT_ALWAYS_HIT" | "EFFECT_VITAL_THROW")
        || (mv.effect == "EFFECT_THUNDER" && weather & 0b111 != 0);
    accuracy_roll_with(mv, actor, flags, attacker, defender, rng, weather, skip, true, target_item, today, hustle, gravity)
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
    today: bool,
    hustle: bool,
    gravity: bool,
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
        let mut accuracy;
        if today && engine {
            // AB-1, today's form (the simulator's ModifyAccuracy event, sim/battle-actions.ts 778: one chain for the field's, the
            // attacker's and the target's handlers, one modify of the move's accuracy at the end, and only then the stages, 779-793):
            // GRAVITY 6840/4096 (data/moves.ts 7813-7815), COMPOUND EYES 5325/4096 (data/abilities.ts 666), SAND VEIL in a sandstorm
            // 3277/4096 (4007-4017), SNOW CLOAK in hail the same (4371). FireRed floors each (x130 / 100, x80 / 100).
            let mut chain = 4096u32;
            let mut chained = |f: u32| chain = (chain * f + 2048) >> 12;
            if gravity {
                chained(6840);
            }
            if attacker.ability == 14 {
                chained(5325);
            }
            if (defender.ability == 8 && weather & (0b11 << 3) != 0) || (defender.ability == 81 && weather & ((1 << 7) | (1 << 8)) != 0) {
                chained(3277);
            }
            // HUSTLE (data/abilities.ts hustle, onSourceModifyAccuracy: 3277/4096 for a physical move of its holder).
            if hustle {
                chained(3277);
            }
            // The target's BRIGHT POWDER or LAX INCENSE (HOLD_EFFECT_EVASION_UP) is the same chain's last handler (data/items.ts 677 and 3315,
            // onModifyAccuracy at priority -2, chainModify([3686, 4096])): one modify with the rest, then the stages. WIDE LENS and ZOOM LENS
            // (onSourceModifyAccuracy, 7743 and 7855) are not items of this game.
            if target_item.is_some_and(|h| h.effect == "HOLD_EFFECT_EVASION_UP") {
                chained(3686);
            }
            // The stages come after the chain, by the simulator's own formula (sim/battle-actions.ts 779-793, hitStepAccuracy): the attacker's accuracy stage less the
            // target's evasion stage, from -6 to 6; above 0 the accuracy is trunc(accuracy * (3 + boost) / 3), below 0 trunc(accuracy * 3 / (3 - boost)). FireRed's table
            // (RATIOS: 133/100 at +1, 166/100, 233/100 ...) is the other form's.
            let boost = combined as i32 - 6;
            let modified = modern_modify(move_accuracy, chain, 4096);
            accuracy = match boost {
                1.. => modified * (3 + boost as u32) / 3,
                0 => modified,
                _ => modified * 3 / (3 + boost.unsigned_abs()),
            };
        } else {
            // GRAVITY (data/moves.ts 7813-7815, the simulator's ModifyAccuracy before the stages, sim/battle-actions.ts 778-793) under
            // FireRed's abilities: the field's one handler, so its chain is 6840 alone; FireRed's own ability lines follow the stages.
            accuracy = if gravity { modern_modify(move_accuracy, 6840, 4096) } else { move_accuracy } * numerator / denominator;
            // COMPOUND EYES (battle_script_commands.c 1069-1070), the new engine's: today's rules are not patched.
            if engine && attacker.ability == 14 {
                accuracy = accuracy * 130 / 100;
            }
            if defender.ability == 8 && weather & (0b11 << 3) != 0 {
                accuracy = accuracy * 80 / 100;
            }
            // HUSTLE (battle_script_commands.c 1073-1074): a physical move of its holder at 80 in 100 of its accuracy.
            if hustle {
                accuracy = accuracy * 80 / 100;
            }
            // SNOW CLOAK (an added ability, D-376 step 3; the simulator's onModifyAccuracy, data/abilities.ts snowcloak): a
            // move at it in hail has its accuracy 3277/4096.
            if defender.ability == 81 && weather & ((1 << 7) | (1 << 8)) != 0 {
                accuracy = modern_modify(accuracy, 3277, 4096);
            }
        }
        // FireRed's own order (Cmd_accuracycheck 1089-1090): the item after the stages and the abilities, each rounded down. Today's rules took it above.
        if !(today && engine) {
            accuracy = crate::engine_items::evasion_up(target_item, accuracy);
        }
        if u32::from(rng.told("hit", told_hit) % 100 + 1) > accuracy {
            return false;
        }
    }
    true
}

/// What a told "hit" roll says as the number the accuracy check reads (0 to 99, a miss when it plus 1 is above the
/// accuracy): a bool (true: the move hits, false: it misses), or the roll itself from 1 to 100 (the simulator hits when
/// the roll is not above the accuracy), so a comparison case can stand where accuracy differs by a rule (AB-8).
pub fn told_hit(v: &serde_json::Value) -> u16 {
    v.as_u64().map_or(if v.as_bool().unwrap_or(false) { 0 } else { 99 }, |n| (n as u16).saturating_sub(1))
}

/// sText_PkmnGainedEXP (battle_message.c 53), Cmd_getexp's line for each Pokémon given experience: "{B_BUFF1}
/// gained{B_BUFF2}\n{B_BUFF3} EXP. Points!". B_BUFF2 is " a boosted" for a traded one (STRINGID_ABOOSTED, `boosted`: its original
/// trainer is not the player), else empty (STRINGID_EMPTYSTRING4).
pub fn gained_exp_line(name: &str, exp: u32, boosted: bool) -> String {
    format!("{name} gained{}\n{exp} EXP. Points!", if boosted { " a boosted" } else { "" })
}

/// sText_PkmnGrewToLv (battle_message.c 56): "{B_BUFF1} grew to\nLV. {B_BUFF2}!".
pub fn grew_line(name: &str, level: u16) -> String {
    format!("{name} grew to\nLV. {level}!")
}

/// The engine's data for a battle (E-1d, D-370: every battle is the engine's). Err, said on the battle screen, only
/// when it could not be loaded.
fn engine_data() -> Result<&'static crate::battle_data::BattleData, String> {
    crate::engine::active().ok_or_else(|| "The battle data (battle_all.json) could not be loaded.".to_string())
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
    "get_used_held_item", "if_any_move_disabled", "if_any_move_encored", "count_alive_pokemon", "if_status_in_party", "get_considered_move_effect",
];
/// Commands `choose_as` runs only as a shortcut of the source under today's rules (D-221, D-241); `AI_FAITHFUL`
/// says which of them follow the source on the new engine's path.
#[cfg(test)]
const AI_SHORTCUTS: &[&str] = &["if_type_effectiveness", "get_how_powerful_move_is", "get_ability"];
#[cfg(test)]
const AI_FAITHFUL: &[&str] = &["if_type_effectiveness", "get_how_powerful_move_is", "get_ability"];

/// What the trainers' decisions see of the battle beyond the two Pokémon (M3 AI, design section 5b AI-2):
/// gBattleWeather, and PROTECT's count and isFirstTurn of the user and of the target (in that order). The commands
/// follow the source (D-241; since E-1d every battle is the engine's, so no shortcut is left).
#[derive(Clone, Debug, Default)]
pub struct AiView {
    /// gBattleWeather as CalculateBaseDamage sees it (WEATHER_HAS_EFFECT2: none under CLOUD NINE or AIR LOCK) and
    /// as GetWhoStrikesFirst does (WEATHER_HAS_EFFECT); `weather` itself is raw (get_weather reads it so).
    pub damage_weather: u16,
    pub speed_weather: u16,
    /// MB-6: paralysis halves SPEED (Battle::modern_status) in the AI's comparisons too.
    pub modern_status: bool,
    /// gRandomTurnNumber, for QUICK CLAW in GetWhoStrikesFirst (if_user_faster, if_target_faster).
    pub random_turn: u16,
    /// added-moves-rooms-gravity-tailwind: what the turn's order reads besides the two Pokemon (Battle::action_speed), so if_user_faster and
    /// if_target_faster answer as the real order: TAILWIND on the user's side and on the target's, TRICK ROOM, and MAGIC ROOM (no held item counts).
    pub tailwind: [bool; 2],
    pub trick_room: bool,
    pub magic_room: bool,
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
    /// The target is grounded (the engine's is_grounded: SMACK DOWN, INGRAIN): LEVITATE no longer keeps GROUND off it, and a FLYING one is no longer immune.
    pub foe_grounded: bool,
    pub disabled: [bool; 2],
    /// Whether each of user and target is held by ENCORE.
    pub encored: [bool; 2],
    pub party_status: [[u32; 6]; 2],
    pub weather: u16,
    /// BATTLE_TYPE_DOUBLE (if_not_double_battle).
    pub double: bool,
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

/// GetWhoStrikesFirst's speed (battle_main.c 3409-3440): SWIFT SWIM in rain and CHLOROPHYLL in sun double it
/// before its stage, when `weather` (gBattleWeather, or 0 when CLOUD NINE or AIR LOCK is out) says so;
/// paralysis quarters it (halves it with `modern_status`, MB-6: Showdown conditions.ts par, floor(spe * 50 / 100)).
/// No held items or badge boost yet.
pub fn weather_speed(mon: &Mon, weather: u16, modern_status: bool) -> u32 {
    paralysed_speed(mon, speed_before_status(mon, weather), modern_status)
}
/// weather_speed before paralysis: SWIFT SWIM or CHLOROPHYLL, the stage, THUNDERBADGE.
fn speed_before_status(mon: &Mon, weather: u16) -> u32 {
    let doubled = (mon.ability == 33 && weather & 0b111 != 0) || (mon.ability == 34 && weather & (0b11 << 5) != 0);
    let base = if doubled { mon.stats[3].saturating_mul(2) } else { mon.stats[3] };
    let speed = stage(base, mon.stages[2]);
    // THUNDERBADGE (GetWhoStrikesFirst, battle_main.c 3442-3446, 3467-3471): the player's Pokemon's speed times 1.1,
    // after its stage and before MACHO BRACE and paralysis; the badges the field gives (BADGE STAT BOOSTS: none in
    // today's games, S-8).
    if mon.badges & (1 << 2) != 0 { speed * 110 / 100 } else { speed }
}
/// Paralysis last (battle_main.c 3449-3450: a quarter; with `modern_status` data/conditions.ts 30-37, onModifySpePriority -101: Math.floor(spe *
/// 50 / 100), "after all other Speed modifiers").
fn paralysed_speed(mon: &Mon, speed: u32, modern_status: bool) -> u32 {
    if mon.status & (1 << 6) != 0 { speed / if modern_status { 2 } else { 4 } } else { speed }
}

/// GetWhoStrikesFirst's speed with the held items (battle_main.c 3423-3478, D-275): weather_speed, then MACHO BRACE
/// halves it and a QUICK CLAW that draws under the turn's number (gRandomTurnNumber) makes it the highest. `held` is the
/// built held item on the engine's path (none on today's rules). THUNDERBADGE's boost is in weather_speed (S-8).
///
/// `tailwind`: the battler's side has TAILWIND (an added move: moves.ts 18908-18910, onModifySpe chainModify(2)). It is one of the ModifySpe
/// modifiers the simulator chains with MACHO BRACE's chainModify(0.5) (items.ts machobrace) and applies at once (finalModify, the 4096-based
/// rounding of sim/battle.ts modify), before paralysis, which comes after all of them (conditions.ts 30-37): a paralysed SPEED of 101 under
/// TAILWIND is 202 halved, 101. The simulator's speed is at most 10000 (pokemon.ts 658, after every ModifySpe modifier, paralysis included).
pub fn strike_speed(mon: &Mon, weather: u16, held: Option<&crate::engine_items::Held>, random_turn: u16, modern_status: bool, tailwind: bool) -> u32 {
    if crate::engine_items::quick_claw(held, random_turn) {
        return u32::MAX;
    }
    if !tailwind {
        return crate::engine_items::macho_brace_speed(held, weather_speed(mon, weather, modern_status));
    }
    // chainModify: (previous * next + 2048) >> 12, from 4096; TAILWIND's 2 is 8192, MACHO BRACE's 0.5 is 2048.
    let mut modifier: u64 = (4096 * 8192 + 2048) >> 12;
    if held.is_some_and(|h| h.effect == "HOLD_EFFECT_MACHO_BRACE") {
        modifier = (modifier * 2048 + 2048) >> 12;
    }
    // speed_before_status is a u16 stat, doubled by SWIFT SWIM or CHLOROPHYLL and at most x4 by its stage, so the chained speed (x2 at most)
    // stays far inside u32.
    let chained = (u64::from(speed_before_status(mon, weather)) * modifier + 2047) / 4096;
    let chained = u32::try_from(chained).expect("a u16 speed x2 x4 x2 fits in u32");
    paralysed_speed(mon, chained, modern_status).min(10000)
}
/// The speed GetWhoStrikesFirst compares for the AI (`end` 0 the user, 1 the target), as the real order reads it (Battle::action_speed).
fn ai_order_speed(m: &Mon, view: &AiView, end: usize) -> u32 {
    let held = if view.magic_room { None } else { engine_held(m) };
    order_speed(strike_speed(m, view.speed_weather, held.as_ref(), view.random_turn, view.modern_status, view.tailwind[end]), view.trick_room)
}
/// A battler's speed (strike_speed, TAILWIND in it) for the order of the actions with TRICK ROOM (the simulator's getActionSpeed, outside the
/// in-tree pin, which holds data/ only: 10000 less the speed, truncated to 13 bits); a QUICK CLAW's highest speed stays.
pub(crate) fn order_speed(s: u32, trick_room: bool) -> u32 {
    if s == u32::MAX {
        return s;
    }
    if trick_room { (10000i64 - i64::from(s)) as u32 % 8192 } else { s }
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
    // A single battle's target is fixed: gBattlerTarget = gBattlerAttacker ^ BIT_SIDE with no draw
    // (battle_ai_script_commands.c 326-330).
    choose_picking(data, user, rng, split, |_| (foe, view))
}
/// TA-11, TA-12: which of a SMART trainer's Pokemon still to come it sends in against `foe`. Each is scored by what it knows the matchup to be:
/// the most its own moves do to the foe (low roll, as a share of the foe's HP) less the most a move of the foe's types (an 80 power move, the
/// foe's own better attack) does to it (as a share of its HP), and a bonus for knocking the foe out first. It reads only the foe's kind, types, HP
/// and stats (TA-6), never its moves. An expert holds its last-listed Pokemon (its ace) back while another is left (TA-12). The index into
/// `candidates`; ties go to the earlier one.
pub fn smart_switch_in(data: &Data, split: bool, level: crate::ai_smart::Level, foe: &Mon, candidates: &[&Mon]) -> usize {
    let mut best: (i32, usize) = (i32::MIN, 0);
    let ace = candidates.len().saturating_sub(1);
    for (i, c) in candidates.iter().enumerate() {
        if level == crate::ai_smart::Level::Expert && candidates.len() > 1 && i == ace {
            continue;
        }
        let score = matchup_score(data, split, c, foe);
        if score > best.0 {
            best = (score, i);
        }
    }
    best.1
}
/// How well `c` stands against `foe` as it is now (TA-11): what it does to the foe less what the foe's types do to it, each as a share of the
/// HP it hits, and 100 more when it knocks the foe out and is the faster.
pub fn matchup_score(data: &Data, split: bool, c: &Mon, foe: &Mon) -> i32 {
    let physical = foe.stats[1] >= foe.stats[4];
    let mut dealt = 0u32;
    for slot in 0..c.moves.len().min(4) {
        if c.pp.get(slot).copied().unwrap_or(0) == 0 {
            continue;
        }
        if let Some(mv) = ai_move(data, &c.moves[slot]) {
            if mv.power >= 2 {
                dealt = dealt.max(typed_damage_as(c, foe, mv.power, mv.move_type, false, is_physical(split, &mv)).0 * 85 / 100);
            }
        }
    }
    let mut taken = 0u32;
    for t in foe.types {
        taken = taken.max(typed_damage_as(foe, c, 80, t, false, physical).0 * 85 / 100);
    }
    let share = |d: u32, hp: u16| (d.min(hp.max(1) as u32) * 100 / hp.max(1) as u32) as i32;
    let mut score = share(dealt, foe.hp) - share(taken, c.hp);
    if dealt >= foe.hp as u32 && c.stats[3] > foe.stats[3] {
        score += 100;
    }
    score
}
/// TA-13: one of a trainer's bag items (battle_ai_switch_items.c, AI_TrySwitchOrUseItem): what it restores (`heal`, 0xFFFF all) and whether it
/// cures a condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoeItem {
    pub name: String,
    pub heal: u16,
    pub cure: bool,
    /// The item is FULL RESTORE (GetAI_ItemType tests the item's own number for it, battle_ai_switch_items.c 538).
    pub full_restore: bool,
    /// The item's row of FireRed's item effect table (gItemEffectTable), the bytes the AI reads in ShouldUseItem; None when the item has no
    /// row (the AI skips it, battle_ai_switch_items.c 583).
    pub row: Option<Vec<u8>>,
}
impl FoeItem {
    /// An item by its constant's name ("ITEM_FULL_RESTORE"): the potions and the full heals a trainer carries; none for any other. Its row is
    /// the one of item_effects.h (a test holds it to the imported table).
    pub fn from_constant(constant: &str) -> Option<FoeItem> {
        let (heal, cure, row): (u16, bool, [u8; 7]) = match constant {
            "ITEM_POTION" => (20, false, [0, 0, 0, 0, 0x04, 0, 20]),
            "ITEM_SUPER_POTION" => (50, false, [0, 0, 0, 0, 0x04, 0, 50]),
            "ITEM_HYPER_POTION" => (200, false, [0, 0, 0, 0, 0x04, 0, 200]),
            "ITEM_MAX_POTION" => (0xFFFF, false, [0, 0, 0, 0, 0x04, 0, 0xFF]),
            "ITEM_FULL_RESTORE" => (0xFFFF, true, [0, 0, 0, 0x3F, 0x04, 0, 0xFF]),
            "ITEM_FULL_HEAL" => (0, true, [0, 0, 0, 0x3F, 0, 0, 0]),
            _ => return None,
        };
        let row = if heal == 0 { row[..6].to_vec() } else { row.to_vec() };
        Some(FoeItem { name: constant.trim_start_matches("ITEM_").replace('_', " "), heal, cure, full_restore: constant == "ITEM_FULL_RESTORE", row: Some(row) })
    }
    /// An item by its number in the game's names table, which holds every kind of constant (id 19 is RATTATA, FLY and FULL RESTORE alike):
    /// only the ITEM_ names count.
    pub fn from_id(ids: &std::collections::HashMap<String, u16>, id: u16) -> Option<FoeItem> {
        ids.iter().find(|(k, v)| k.starts_with("ITEM_") && **v == id).and_then(|(k, _)| FoeItem::from_constant(k))
    }
    /// Any item a trainer's bag holds, as the AI sees it: the item's own row of the imported effect table (every kind: potions, cures, X items,
    /// GUARD SPEC), or none for an item with no row, which the AI passes over. None for a number that is no item.
    pub fn from_data(data: &crate::core::Data, id: u16) -> Option<FoeItem> {
        let constant = data.ids.iter().find(|(k, v)| k.starts_with("ITEM_") && **v == id).map(|(k, _)| k.clone())?;
        let row = data.item_effects.get(&id).cloned();
        let heal = row.as_ref().map_or(0, |r| if r.get(4).is_some_and(|b| b & 4 != 0) { u16::from(r.get(6 + usize::from(r[4] & 1) + usize::from(r[4] >> 1 & 1)).copied().unwrap_or(0)) } else { 0 });
        let cure = row.as_ref().is_some_and(|r| r.get(3).is_some_and(|b| b & 0x3F == 0x3F));
        Some(FoeItem { name: constant.trim_start_matches("ITEM_").replace('_', " "), heal: if heal == 0xFF { 0xFFFF } else { heal }, cure, full_restore: constant == "ITEM_FULL_RESTORE", row })
    }
}
/// TA-8: a wild Pokemon under SENSIBLE chooses at random among the moves FireRed's BAD MOVE script lets stand (never a turn wasted while a
/// move works); with none left, any it can use. The draw is the battle's own.
pub fn choose_sensible(data: &Data, user: &Mon, foe: &Mon, rng: &mut Rng, split: bool, view: AiView) -> Result<usize, String> {
    let roots = vec!["AI_CheckBadMove".to_string()];
    let ai = choose_picking_roots(data, &roots, user, rng, split, |_| (foe, view))?;
    let allowed = crate::ai_smart::sensible_allowed(&ai.scores, user.moves.len());
    if allowed.is_empty() {
        return Ok(ai.slot);
    }
    Ok(allowed[rng.next() as usize % allowed.len()])
}
/// TA-3 to TA-7: a SMART trainer's choice. FireRed's own scripts of its level score the moves (`ai_smart::roots`), the two-hit knock-out is
/// counted from the engine's own damage (`typed_damage_as`, the low roll), and a beginner errs one time in four (`ai_smart::refine`). It reads
/// only what FireRed's scripts read (TA-6: the foe's kind, types, HP, status and what it has shown).
pub fn choose_smart(data: &Data, user: &Mon, foe: &Mon, rng: &mut Rng, split: bool, view: AiView, level: crate::ai_smart::Level) -> Result<usize, String> {
    let roots: Vec<String> = crate::ai_smart::roots(level).iter().map(|r| r.to_string()).collect();
    let ai = choose_picking_roots(data, &roots, user, rng, split, |_| (foe, view))?;
    let mut damage = [0u32; 4];
    for slot in 0..user.moves.len().min(4) {
        if user.pp[slot] == 0 || ai.scores[slot] == 0 {
            continue;
        }
        if let Some(mv) = ai_move(data, &user.moves[slot]) {
            if mv.power >= 2 {
                // the lowest roll of the damage range: 85 percent (the simulated roll of FireRed's own check is 100 to 85)
                damage[slot] = typed_damage_as(user, foe, mv.power, mv.move_type, false, is_physical(split, &mv)).0 * 85 / 100;
            }
        }
    }
    let one_hit = (0..4).any(|i| damage[i] != 0 && damage[i] >= foe.hp as u32);
    let bonus: [i16; 4] = std::array::from_fn(|i| crate::ai_smart::two_hit_bonus(level, damage[i], foe.hp as u32, one_hit));
    let (mistake, tie) = (rng.next(), rng.next());
    Ok(crate::ai_smart::refine(&ai.scores, &bonus, level, user.moves.len(), mistake, tie))
}
/// `choose_in` for a decision whose target is picked after the four simulated rolls, as BattleAI_SetupAIData does
/// (battle_ai_script_commands.c 302-324: the loop draws `simulatedRNG` for each move, then in a double battle
/// `gBattlerTarget = Random() & BIT_FLANK`). `pick` runs at that point, with the battle's generator, and answers the
/// target and what the decision sees; in a single battle it draws nothing.
pub fn choose_picking<'a>(
    data: &Data,
    user: &Mon,
    rng: &mut Rng,
    split: bool,
    pick: impl FnOnce(&mut Rng) -> (&'a Mon, AiView),
) -> Result<AiDecision, String> {
    choose_picking_roots(data, &data.ai_roots, user, rng, split, pick)
}
/// `choose_picking` with the decision scripts it runs named (TA-3: SMART gives a trainer the scripts of its level, a wild Pokemon under
/// SENSIBLE only BAD MOVE). A name the data has no script for is left out.
pub fn choose_picking_roots<'a>(
    data: &Data,
    roots: &[String],
    user: &Mon,
    rng: &mut Rng,
    split: bool,
    pick: impl FnOnce(&mut Rng) -> (&'a Mon, AiView),
) -> Result<AiDecision, String> {
    let mut scores = [0; 4];
    let simulated = std::array::from_fn(|_| 100 - rng.next() % 16);
    let (foe, view) = pick(rng);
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
    for root in roots.iter().filter(|r| data.labels.contains_key(r.as_str())) {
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
                    "get_how_powerful_move_is" => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        result = crate::engine::ai_how_powerful(all, user, foe, slot, &simulated, split, view.damage_weather, view.side_status[1], view.foe_grounded)?.into();
                    }
                    // Cmd_get_ability (battle_ai_script_commands.c 1138-1196) on the new engine (D-241): the AI knows
                    // its own Pokémon's ability; for the player's it reads the battle's record, then a SHADOW TAG,
                    // MAGNET PULL or ARENA TRAP as it is, then the kind's only ability, or one of its two by a draw.
                    "get_ability" => {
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
                    // Cmd_if_type_effectiveness (battle_ai_script_commands.c 1240-1274) (D-241).
                    "if_type_effectiveness" => {
                        let all = crate::engine::active().ok_or("the engine's data is not loaded")?;
                        let mine = crate::engine::ai_effectiveness(all, user, foe, mv.move_type, mv.power, view.foe_grounded)?;
                        jump = ai_effectiveness_value(&a[0]).ok_or_else(|| format!("Unsupported AI effectiveness {}", a[0]))? == mine;
                    }
                    // Cmd_if_side_affecting (703-720): the side's gSideStatuses (REFLECT, LIGHT SCREEN, SAFEGUARD, MIST;
                    // SPIKES and FUTURE SIGHT come with their moves).
                    "if_side_affecting" => {
                        jump = view.side_status[usize::from(a[0] != "AI_USER")] & side_status_bits(&a[1])? != 0;
                    }
                    // Cmd_get_considered_move_effect (battle_ai_script_commands.c, AI_HPAware): the effect of the move being scored.
                    "get_considered_move_effect" => result = mv.effect.clone(),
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
                    // if_not_double_battle: is_double_battle (1806-1811) is gBattleTypeFlags & BATTLE_TYPE_DOUBLE, and the macro
                    // jumps when that is 0 (asm/macros/battle_ai_script.inc 590-593).
                    "if_not_double_battle" => jump = !view.double,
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
                        let speed = |m: &Mon, end: usize| ai_order_speed(m, &view, end);
                        let (u, t) = (speed(user, 0), speed(foe, 1));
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
                        let user_speed = ai_order_speed(user, &view, 0);
                        let target_speed = ai_order_speed(foe, &view, 1);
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

/// A scripted side's throw (BL-3248): its line (the string id of "The old man used {item}!"), how many times the ball shakes before the click,
/// the catch's string id and the pause that follows it (frames of 60 a second). The row of a scripted battle holds it; the throw is
/// `Battle::scripted_throw`, one for every scripted battle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptedThrow {
    pub used: &'static str,
    pub shakes: u8,
    pub caught: &'static str,
    pub pause_frames: u16,
}

/// The kind of the weather bits, in Brilliant Diamond's numbers (`ShowEvent::WeatherChanged`); snow, an added weather, wears
/// hail's.
fn weather_kind(weather: u16) -> u8 {
    use crate::engine::{WEATHER_HAIL, WEATHER_RAIN, WEATHER_SANDSTORM, WEATHER_SNOW, WEATHER_SUN};
    [(WEATHER_SUN, 1), (WEATHER_RAIN, 2), (WEATHER_HAIL | WEATHER_SNOW, 3), (WEATHER_SANDSTORM, 4)].iter().find(|(bits, _)| weather & bits != 0).map_or(0, |&(_, kind)| kind)
}

/// A battler's number is FireRed's (include/constants/battle.h 28-31): 0 player left, 1 foe left, 2 player right, 3 foe
/// right. The side is bit 0 (BIT_SIDE) and the partner is the other flank, bit 1 (BIT_FLANK). A single battle is battlers 0
/// and 1, so `side_of(b) == b` there and every side-indexed array reads exactly as it did.
pub fn side_of(battler: usize) -> usize {
    battler & 1
}
/// The foe facing a battler (battler ^ BIT_SIDE): in a single battle, "the other one".
pub fn opposite(battler: usize) -> usize {
    battler ^ 1
}
/// The battler beside a battler on its own side (battler ^ BIT_FLANK); only a double battle has one.
pub fn partner(battler: usize) -> usize {
    battler ^ 2
}
/// A field of `Battle` kept per battler (gBattleMons, gDisableStructs, gProtectStructs, gStatuses3, gLastMoves,
/// gWishFutureKnock by battler): four places, indexed by the battler number. A single battle uses places 0 and 1.
pub type Each<T> = [T; 4];
/// A field of `Battle` kept per side (gSideTimers, gSideStatuses): indexed by `side_of(battler)`.
pub type Side<T> = [T; 2];
/// One battler's action in a double battle's turn (`Battle::play_double`). A switch or an item is a first-group action in
/// FireRed's turn order (SetActionsAndBattlersTurnOrder); they come with D-7's choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DoubleAction {
    /// The move's slot, and the battler a one-target move is aimed at (gBattleStruct->moveTarget); None: GetMoveTarget's draw.
    Move { slot: usize, target: Option<usize> },
    /// A switch to a party slot of the player's side (a Pokemon that is in the party, standing, and not out), by choice: a first-group
    /// action in FireRed's turn order, run before any move (SetActionsAndBattlersTurnOrder).
    Switch(usize),
    /// A BAG item used on a party Pokemon (B_ACTION_USE_ITEM), a first-group action too. The bag worked its effect out when it was chosen (as
    /// FireRed's menus do, item_use.c), so the action carries only what the turn says: the lines, and the HP bar of the battler it healed
    /// (battler, HP before, HP after).
    Item { lines: Vec<String>, bar: Option<(usize, u16, u16)> },
    /// The POKe FLUTE used as the battler's action (B_ACTION_USE_ITEM with ITEM_POKE_FLUTE; HandleAction_UseItem, battle_main.c 4165-4168): a
    /// first-group action; when its place in the order comes everyone in battle that is not SOUNDPROOF wakes (`Battle::poke_flute`). The
    /// player's name and the item's name are the lines' words.
    Flute { player: String, item: String },
    /// A trainer's item used on its battler (AI_TrySwitchOrUseItem's ShouldUseItem chose it, battle_ai_switch_items.c 562-674; the item is
    /// already out of its bag): a first-group action; the item's own script runs when its place in the order comes (`Battle::double_foe_item`).
    /// `flags` is gBattleStruct->AI_itemFlags as ShouldUseItem set it (the conditions a cure was chosen for).
    TrainerItem { item: FoeItem, flags: u8 },
    /// An empty place (its Pokemon is down with none left to come in).
    Nothing,
}
/// A foe's place that fainted with its experience still to give (HandleFaintedMonActions case 1, BattleScript_GiveExp, getexp;
/// battle_util.c 1159-1181): what Cmd_getexp reads of it (the foe's kind and level, gBattleMons[gBattlerFainted]) and
/// `sent`, gSentPokesToOpponent[its flank] as it stood when it fell: the party-slot bits of the player's Pokemon that were
/// out against that place (B-10). The field drains these (`Battle::exp_owed`) and gives the experience.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoubleExp {
    pub battler: usize,
    pub species: String,
    pub level: u16,
    pub sent: u8,
}
/// A double battle's turn that stopped at a faint (`Battle::play_double`): where it was, so `Battle::resume_double` goes on
/// from there once the places are filled (HandleFaintedMonActions returns to HandleAction_TryFinish, which goes on to the
/// next action, battle_main.c 4433-4440).
#[derive(Clone, Debug)]
pub struct DoubleTurn {
    order: Vec<usize>,
    /// The next action of `order` to run.
    pos: usize,
    /// 0 the actions, 1 the end of the turn's effects next, 2 HandleWishPerishSongOnTurnEnd next, 3 over.
    stage: u8,
    slots: [Option<usize>; 4],
    aimed: [Option<usize>; 4],
    reported: [bool; 4],
    /// The faints after the last action (or end step) have not all been handled: they are, first, on resuming.
    faints_pending: bool,
    /// QUASH took the battler's action to the end of the turn (Showdown's action.order = 201).
    quashed: [bool; 4],
    /// The switches and items still to run (a first-group action is taken from here when its battler's turn comes).
    others: [Option<DoubleAction>; 4],
}
impl DoubleTurn {
    /// The two allied places traded (ALLY SWITCH): each Pokemon's action goes with it, and the order names the places the Pokemon now stand in.
    /// What the actions are aimed at stays: those are places.
    fn swap_places(&mut self, a: usize, b: usize) {
        self.slots.swap(a, b);
        self.aimed.swap(a, b);
        self.reported.swap(a, b);
        self.quashed.swap(a, b);
        self.others.swap(a, b);
        for v in self.order.iter_mut() {
            *v = if *v == a { b } else if *v == b { a } else { *v };
        }
    }
}
/// Where the player's move is aimed in a double battle (HandleInputChooseMove, battle_controller_player.c 441-497).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aim {
    /// No choice to make: the battler it is aimed at (a move at its user, at both foes, at a field; or the one place left).
    Fixed(usize),
    /// The player picks: the cursor starts at `cursor` and cycles through `list` (sTargetIdentities' order, the places in use).
    Choose { cursor: usize, list: Vec<usize> },
}
#[derive(Clone, Debug, Serialize)]
pub struct Battle {
    pub mons: Vec<Mon>,
    pub rng: Rng,
    pub turn: u32,
    /// OAK's lessons in FireRed's first battle (BtlCtrl_OakOldMan state2 flags, battle_controllers.h 287-293): 1 the
    /// foe's HP bar moved (INFLICT_DMG), 2 a foe's stat fell (STAT_CHG). An ordinary battle starts at 3.
    pub flags: u8,
    /// BATTLE_TYPE_FIRST_BATTLE: the Oak-lab rival battle (and the practice battle that repeats it). OAK's lessons
    /// (`flags`) decide accuracy and critical hits, and running is forbidden with OAK's line.
    #[serde(default)]
    pub first_battle: bool,
    pub log: Vec<String>,
    /// Each "NAME used MOVE!" line: its place in `log` and the side that moved (0 the player's). The
    /// names alone cannot say which side when both are the same kind (BL-3059: the stage animates by it).
    #[serde(default)]
    pub used: Vec<(usize, usize)>,
    pub winner: Option<usize>,
    pub last_ai: Option<AiDecision>,
    /// The foe's move for this turn, decided before the player's switch was played (`foe_decides`): FireRed's
    /// opponent chooses while the player does (OpponentHandleChooseMove, battle_controller_opponent.c), against
    /// the Pokemon then in battle, and its move then meets whoever came in.
    #[serde(skip)]
    pub foe_decided: Option<usize>,
    /// A scripted lesson's foe move (the TEACHY TV's POKe DUDE battles, battle_controller_pokedude.c 2100-2300: the opponent's cursor is
    /// scripted too): the move slot the foe uses this turn, ahead of its own choice. None: the foe chooses.
    #[serde(skip)]
    pub script_foe: Option<usize>,
    #[serde(default)]
    pub is_wild: bool,
    /// TA-1, TA-2: the TRAINERS and WILD POKEMON rows and this trainer's level (`ai_smart`); a battle from before the rows is ORIGINAL.
    #[serde(default)]
    pub smart_ai: crate::ai_smart::Rules,
    /// TA-6: what a SMART trainer has seen of the player's side (kinds and the moves they showed), kept when the player switches.
    #[serde(default)]
    pub seen: crate::ai_smart::Seen,
    /// TA-10, TA-13: the trainer's Pokemon still to come (kept equal to the field's bench), its bag, and its name for the lines; `foe_swap` is the
    /// bench place the Pokemon in battle changed places with this turn (the field takes it up), `foe_switched_last` that it switched last turn.
    #[serde(skip)]
    pub foe_bench: Vec<Mon>,
    #[serde(skip)]
    pub foe_items: Vec<FoeItem>,
    /// A DOUBLE battle's trainer bag as FireRed keeps it (battleHistory->trainerItems, battle_ai_script_commands.c 262-287): the four slots in
    /// the trainer's own order, a used item's slot left empty, and `foe_items_no` (battleHistory->itemsNo) the count it started with, which
    /// never goes down.
    #[serde(skip)]
    pub foe_item_slots: [Option<FoeItem>; 4],
    #[serde(skip)]
    pub foe_items_no: u8,
    /// gBattleStruct->monToSwitchIntoId of the trainer's two battlers (1 and 3) while a turn's choices are made: the party slot each has picked
    /// to send in (None: PARTY_SIZE), which the other one's choices leave out.
    #[serde(skip)]
    pub foe_picks: [Option<usize>; 4],
    /// The party places the player's battlers (0, 2) chose to switch into this turn (gBattleStruct->monToSwitchIntoId of the player's side): the
    /// player chooses first, and the AI's FindMonWithFlagsAndSuperEffective reads the one of the battler that hit it (after its battlerIn1 = by).
    pub player_picks: [Option<usize>; 4],
    /// The kinds the trainer sent in by its own choice (`double_switch`): (kind, personality) for the field to enter in the POKeDEX as seen.
    #[serde(skip)]
    pub foe_sent_out: Vec<(String, u32)>,
    #[serde(skip)]
    pub foe_label: String,
    /// The class of the trainer fought (Trainer::rank): the song of the battle and of its win follow it (music.rs theme).
    #[serde(skip)]
    pub foe_rank: crate::core::FoeRank,
    #[serde(skip)]
    pub foe_swap: Option<usize>,
    #[serde(skip)]
    pub foe_switched_last: bool,
    /// BATTLE_TYPE_LEGENDARY (StartLegendaryBattle): the song is MUS_VS_LEGEND and the way in is the blur (battle_blur.rs).
    #[serde(default)]
    pub legendary: bool,
    /// The song StartLegendaryBattle chose for the species (MUS_VS_MEWTWO, 340, for MEWTWO); 0 is MUS_VS_LEGEND's.
    #[serde(default)]
    pub legendary_song: u16,
    /// BATTLE_TYPE_ROAMER (RM-6, StartRoamerBattle): the foe is the player's roaming legendary. It flees every turn unless trapped
    /// (`roamer_flees`, AI_Roaming); the field carries its HP and status back to the roamer's record when the battle ends.
    #[serde(default)]
    pub roamer: bool,
    /// BATTLE_TYPE_DOUBLE: four battlers (0 player left, 1 foe left, 2 player right, 3 foe right). Set only by `Battle::from_double`.
    #[serde(default)]
    pub double: bool,
    /// gAbsentBattlerFlags in a double battle: a place whose Pokemon fainted with nobody left to send in (set where
    /// Cmd_openpartyscreen finds none, battle_script_commands.c 4647-4870, after the turn's end effects). Not set by a faint
    /// in the middle of a turn.
    #[serde(default)]
    pub absent: Each<bool>,
    /// The places whose Pokemon fainted with another left to send in: the turn stopped at the faint (`handle_double_faints`).
    #[serde(default)]
    pub replacement_owed: Each<bool>,
    /// B-10, gSentPokesToOpponent[2] (battle_util.c 239-283): for each foe place (flank 0 the left one, 1 the right), the party-slot
    /// bits of the player's Pokemon that were out against it. A double battle only.
    #[serde(skip)]
    pub sent_to: Side<u8>,
    /// gBattleStruct->givenExpMons: the foe party slots whose experience has been given (or owed) already.
    #[serde(skip)]
    pub given_exp: u8,
    /// The foe places that fainted, their experience still to give (the field drains it). Filled by `handle_double_faints`.
    #[serde(skip)]
    pub exp_owed: Vec<DoubleExp>,
    /// The field gives the experience: a turn stops at each faint that owes some (`handle_double_faints` returns an error naming
    /// it) so its lines come between the faint and what follows, as HandleFaintedMonActions' case 1 runs before case 4. Off in
    /// the engine's own tests, where the turn runs on and `exp_owed` collects.
    #[serde(skip)]
    pub exp_stops: bool,
    /// HandleFaintedMonActions case 6 is due (a replacement came in): INTIMIDATE1, TRACE, the items, FORECAST.
    #[serde(skip)]
    pub case6_due: bool,
    /// The player's party slots that left the field by choice in a double battle's turn (`DoubleAction::Switch`), as `left_field` kept
    /// them in `party_order`: the field writes each back to the team (Mon::sync_to_pokemon) and empties the list.
    #[serde(skip)]
    pub switched_out: Vec<usize>,
    /// A turn that stopped at a faint, waiting for `resume_double`.
    #[serde(skip)]
    pub double_turn: Option<DoubleTurn>,
    #[serde(default)]
    pub caught: bool,
    /// How many times the log started afresh (each move turn clears it); the battle director uses it to
    /// tell a new turn's log from lines added to the last one (BL-2944).
    #[serde(skip)]
    pub log_starts: u32,
    /// What the turn showed, in the order FireRed's scripts showed it (0.11.0 W-1, `show`): one event per show command
    /// the engine ran, and each line of `log` in its place. Cleared with the log at the start of a move turn.
    #[serde(skip)]
    pub events: Vec<crate::show::ShowEvent>,
    /// How many of the log's lines `events` already holds as `Line` events.
    #[serde(skip)]
    pub events_synced: usize,
    /// The weather's kind the show was last told (`ShowEvent::WeatherChanged`).
    #[serde(skip)]
    pub shown_weather: u8,
    /// Which side the show last said is away from the stage (semi-invulnerable: FLY, DIG, DIVE, BOUNCE), so an event says each change.
    pub away: [bool; 4],
    /// A test's record of every show command the scripts ran, by name (the events must name the same ones).
    #[serde(skip)]
    pub show_trace: Option<Vec<&'static str>>,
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
    pub future_counter: Each<u8>,
    #[serde(default)]
    pub future_move: Each<Option<String>>,
    #[serde(default)]
    pub future_attacker: Each<usize>,
    #[serde(default)]
    pub future_damage: Each<i64>,
    #[serde(skip)]
    pub party_order: Side<Vec<Mon>>,
    #[serde(skip)]
    pub party_active: Each<usize>,
    /// A forced switch made this turn (ROAR, WHIRLWIND): the party index that came in on each side. The field writes
    /// the one that left back to its party slot with the same function a chosen switch uses, then clears this.
    #[serde(skip)]
    pub forced_switch: Each<Option<usize>>,
    /// E-1b HEAL BELL and AROMATHERAPY (Cmd_healpartystatus): the party slots (by party index, each side) whose status
    /// the engine cured; the field writes them to the team and clears this.
    #[serde(skip)]
    pub party_healed: Side<u8>,
    /// E-1b: gSideTimers[].spikesAmount, each side's SPIKES layers (0-3).
    #[serde(default)]
    pub spikes: Side<u8>,
    /// E-1b: gDisableStructs[].substituteHP, each side's SUBSTITUTE HP.
    #[serde(default)]
    pub substitute_hp: Each<u16>,
    /// E-1b: gDisableStructs[].perishSongTimer (STATUS3_PERISH_SONG, bit 5, says it counts).
    #[serde(default)]
    pub perish_timer: Each<u8>,
    /// The end of this turn's battler order (end_turn_order), which HandleWishPerishSongOnTurnEnd walks again.
    #[serde(skip)]
    pub end_order: Vec<usize>,
    /// gBattlerByTurnOrder of the double turn being played (a snatch looks through it).
    pub turn_order: Vec<usize>,
    /// gCurrentTurnActionNumber of the double turn's move being played (SNATCH, MAGIC COAT and PROTECT ask whether it is the last of the four).
    pub action_number: usize,
    /// A move that put another battler's action first (AFTER YOU: true) or last (QUASH: false) in this double turn: (the battler, first); the turn
    /// loop takes it after the move and moves the action.
    pub reorder: Option<(usize, bool)>,
    /// ALLY SWITCH worked (`modernown`): the two allied places to trade, taken by the turn loop after the move (`swap_battlers`), so the
    /// move's own lines are said by the Pokemon that used it.
    #[serde(skip)]
    pub ally_swap: Option<(usize, usize)>,
    /// Showdown's allyswitch volatile (moves.ts 332-355) for each battler's Pokemon: the odds counter (3, then 9, 27 ... 729) and the turn it
    /// was last used. The volatile lasts through the turn after the use, so a use on the next turn is a restart with a chance of 1 in the counter.
    #[serde(default)]
    pub ally_switch_count: Each<u16>,
    #[serde(default)]
    pub ally_switch_turn: Each<u32>,
    /// The move last used in the battle by anyone (Showdown's lastMove: COPYCAT copies it).
    pub last_move_any: Option<String>,
    /// E-1b: gBattleStruct->lastTakenMove, the move that last hit each side (MOVEEND_MIRROR_MOVE), which MIRROR MOVE
    /// copies; cleared with a send-in.
    #[serde(default)]
    pub last_taken: Each<Option<String>>,
    /// D-374 ROOST: each side's types before it set its FLYING type aside this turn.
    #[serde(default)]
    pub roost_types: Each<Option<[u8; 2]>>,
    /// D-374: the conditions on each side (design 2b CF-1's side scope), by the pinned source's names; STEALTH ROCK
    /// ("stealthrock") is the first. A side's conditions stay when its Pokemon leaves (CF-5).
    #[serde(default)]
    pub side_conditions: Side<Vec<String>>,
    /// Each side's hazards ("spikes", "stealthrock", "stickyweb", "toxicspikes") in the order they were laid: the simulator's side conditions run
    /// their onSwitchIn in that order (effectOrder). A hazard laid again after it went moves to the end; one gone stays here and is skipped.
    #[serde(default)]
    pub hazard_order: Side<Vec<String>>,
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
    /// BATTLE_TYPE_TRAINER_TOWER: the battle gives no experience (battle_main.c, Cmd_getexp: the Tower's battles skip it). The Tower sets it.
    #[serde(default)]
    pub no_exp: bool,
    #[serde(default)]
    pub fled: bool,
    #[serde(default)]
    pub catch_rate: u16,
    #[serde(default)]
    pub run_tries: u8,
    /// The Safari Zone game's battle (safari.rs): its bait and rock counts, the factors and the balls left. None in every other battle.
    #[serde(default)]
    pub safari: Option<crate::safari::SafariBattle>,
    /// A Pokemon Tower ghost battle (gBattleTypeFlags' BATTLE_TYPE_GHOST), set by `set_ghost` before the battle begins.
    #[serde(default)]
    pub ghost: Ghost,
    #[serde(default)]
    pub catch_context: CatchContext,
    /// FireRed side timers: zero is inactive; Safeguard is initialized to five.
    #[serde(default)]
    pub safeguard_turns: Side<u8>,
    /// gWishFutureKnock.wishCounter: the turns until a WISH comes true (2 when made, ENDTURN_WISH counts down).
    /// gDisableStructs' stockpileCounter: STOCKPILE's count (0 to 3), lost on a switch.
    #[serde(default)]
    pub stockpile: Each<u8>,
    /// MB-8: the DEFENSE and SP. DEF stages STOCKPILE gave under Modern's details, by side, for SPIT UP and SWALLOW
    /// to take back (Showdown's stockpile layers).
    #[serde(default)]
    pub stockpile_gain: Each<[u8; 2]>,
    /// KNOCK OFF's record for the whole battle (gWishFutureKnock.knockedOffMons): by side, a bit per party slot whose
    /// item was knocked off (Battle::knock_off_active, set_active).
    #[serde(default)]
    pub knocked_off_slots: Side<u8>,
    /// The player's trainer number and name (Battle::set_owner), None where the field gave none.
    #[serde(default)]
    pub owner: Option<(u32, String)>,
    /// The player's badges (bit n: FLAG_BADGE0{n+1}_GET), given by the field (Battle::set_badges); every Pokemon of
    /// the player's that comes in carries them (Mon::badges).
    pub badges: u8,
    /// The player's real badges (bit n: FLAG_BADGE0{n+1}_GET) for IsMonDisobedient, whatever BADGE STAT BOOSTS says: the boost badges
    /// (`badges`) are none under Modern, but a traded Pokemon's obedience is FireRed's rule under both presets.
    #[serde(default)]
    pub obedience_badges: u8,
    /// gProtectStructs[].notFirstStrike: the battler's ppreduce took PP this turn (Cmd_ppreduce 1150); the absorbing
    /// abilities' scripts take the PP themselves when it has not (battle_util.c 1898-1958). Cleared at each turn.
    pub not_first_strike: Each<bool>,
    /// gPaydayMoney: PAY DAY's coins the player's side scattered (a u16, full at 0xFFFF), given at the battle's end by
    /// the field (Cmd_givepaydaymoney, times the AMULET COIN's two).
    #[serde(default)]
    pub payday_money: u16,
    /// gLastPrintedMoves: the move each side's last "used" line named (MOVE_UNAVAILABLE after MIMIC, SKETCH...), for
    /// SKETCH; none since it came in.
    #[serde(default)]
    pub last_printed: Each<Option<String>>,
    /// BATON PASS's incoming party slot as the player chose it on choosing the move (the battle screen's team chooser);
    /// openpartyscreen takes it. A trainer's is drawn there (the next able one in party order).
    #[serde(skip)]
    pub baton_target: Each<Option<usize>>,
    /// gCurrentMove as the last move's run left it (BL-3150): GetMostSuitableMonToSwitchInto's AI_CalcDmg reads it.
    #[serde(skip)]
    pub current_move: String,
    /// BL-3150: the player chooses at Cmd_openpartyscreen, in the middle of the move (BATON PASS, U-TURN): with this set
    /// and no choice yet, the run stops there (`awaiting_pick`) and the screen asks, then plays the turn again with it.
    #[serde(skip)]
    pub ask_mid_move: bool,
    #[serde(skip)]
    pub awaiting_pick: bool,
    /// A turn a faint ended still owes HandleWishPerishSongOnTurnEnd and its number, for after the replacement
    /// (BL-3144; Battle::after_replacement).
    #[serde(skip)]
    pub end_turn_owed: bool,
    /// Each side's Pokemon as it came into battle (its party data, before any change the battle makes to it): what
    /// Mon::left_field takes back when it leaves (#88 read, fix 2). Set where a battle is made and at every switch-in
    /// (Battle::enter); None in a battle made bare (tests), which falls back on the party order.
    #[serde(skip)]
    pub came_in: Each<Option<Mon>>,
    /// gProtectStructs[i].bounceMove: MAGIC COAT is up for side i this turn (the next move it is the target of with
    /// FLAG_MAGIC_COAT_AFFECTED comes back at its user).
    #[serde(default)]
    pub bounce_move: Each<bool>,
    /// gProtectStructs[i].stealMove: SNATCH is up for side i this turn (the next FLAG_SNATCH_AFFECTED move another
    /// uses is taken and used by i instead).
    #[serde(default)]
    pub steal_move: Each<bool>,
    /// gProtectStructs[i].helpingHand (battle_script_commands.c 8779-8795): HELPING HAND is up for battler i this turn, its
    /// move's damage times 1.5 (1219-1220, 1236-1237).
    #[serde(default)]
    pub helping_hand: Each<bool>,
    /// gSideTimers[side].followmeTimer and followmeTarget (battle_script_commands.c 8703-8706): FOLLOW ME was used on this side this
    /// turn, by this battler; the foes' MOVE_TARGET_SELECTED moves aim at it (battle_main.c 4026-4034). The timer is cleared by
    /// TurnValuesCleanUp (battle_main.c 3653-3654), at the start of each turn here.
    #[serde(default)]
    pub follow_me: Side<Option<usize>>,
    /// gSpecialStatuses[i].lightningRodRedirected (battle_main.c 4089): a move was drawn to battler i by its LIGHTNING ROD this
    /// action; Cmd_attackcanceler says it took the attack (battle_script_commands.c 888-894).
    #[serde(default)]
    pub lightning_rod_redirected: Each<bool>,
    /// gLastLandedMoves: the last move that landed on side i (MOVE_UNAVAILABLE as that name when one reached it
    /// without effect), gLastHitByType its type, gLastHitBy who used it. Set at MOVEEND_UPDATE_LAST_MOVES, cleared
    /// when side i's own action ends (HandleAction_ActionFinished) and when it comes in. CONVERSION 2 reads them.
    #[serde(default)]
    pub last_landed: Each<Option<String>>,
    #[serde(default)]
    pub last_hit_type: Each<u8>,
    #[serde(default)]
    pub last_hit_by: Each<Option<usize>>,
    #[serde(default)]
    pub wish_counter: Each<u8>,
    /// The name the line gives the one who wished (PREPARE_MON_NICK_WITH_PREFIX_BUFFER of wishMonId).
    #[serde(default)]
    pub wish_name: Each<String>,
    /// gLockedMoves: the move a side is locked into while STATUS2_MULTIPLETURNS or STATUS2_RECHARGE is on (the new
    /// engine's two-turn and recharge moves, M3); and gDisableStructs[].rechargeTimer.
    #[serde(default)]
    pub locked_move: Each<Option<String>>,
    #[serde(default)]
    pub recharge_timer: Each<u8>,
    /// The move each side chose this turn (gChosenMoveByBattler), for the end of the turn's order; None for a
    /// switch, an item or a run.
    #[serde(default)]
    pub chosen_move: Each<Option<String>>,
    /// gBattleStruct->wrappedMove: the move that trapped each side (WRAP, BIND), for its end-of-turn lines.
    #[serde(default)]
    pub wrapped_move: Each<Option<String>>,
    /// gDisableStructs[].isFirstTurn: 2 when a Pokémon comes in, one less each turn (SPEED BOOST waits for it).
    #[serde(default)]
    pub first_turn: Each<u8>,
    /// WasUnableToUseMove this turn (the protect struct's flags: fully paralysed, flinched, hurt in its confusion,
    /// or its move could not touch the target); cleared when a turn starts. THRASH's end of turn reads it.
    #[serde(default)]
    pub unable: Each<bool>,
    /// gDisableStructs[].truantCounter: a TRUANT Pokémon loafs while it is set; it flips at the end of each turn.
    #[serde(default)]
    pub truant: Each<bool>,
    /// gTakenDmg and gTakenDmgByBattler: the damage each side has taken since its BIDE began (setbide sets it to
    /// 0; the source never clears it otherwise), and from whom, for BIDE's double return.
    #[serde(default)]
    pub taken_damage: Each<u32>,
    #[serde(default)]
    pub taken_by: Each<usize>,
    /// gDisableStructs[].rolloutTimer and furyCutterCounter (ROLLOUT, ICE BALL; FURY CUTTER).
    #[serde(default)]
    pub rollout_timer: Each<u8>,
    #[serde(default)]
    pub fury_cutter: Each<u8>,
    /// gBattleStruct->usedHeldItems: the item each side used up (Cmd_removeitem), for the AI's get_used_held_item
    /// and RECYCLE (D-275).
    #[serde(default)]
    pub used_held_item: Each<Option<String>>,
    /// AB-6 (c): the battler used a held item up this turn (the simulator's `usedItemThisTurn`; set at Cmd_removeitem, cleared
    /// at the end of the turn after PICKUP's step), which today's PICKUP reads.
    #[serde(default)]
    pub used_item_turn: Each<bool>,
    /// gBattleWeather (B_WEATHER_* bits) and gWishFutureKnock.weatherDuration: the weather the new engine's moves
    /// set (RAIN DANCE, SUNNY DAY, SANDSTORM, HAIL) and its turns left. Today's rules know no weather.
    #[serde(default)]
    pub weather: u16,
    #[serde(default)]
    pub weather_turns: u8,
    /// The terrain (data/conditions via moves.ts electricterrain, grassyterrain, mistyterrain; Modern's added moves, added-moves-terrains):
    /// 0 none, 1 ELECTRIC, 2 GRASSY, 3 MISTY, and its turns left (five). FireRed has none.
    #[serde(default)]
    pub terrain: u8,
    #[serde(default)]
    pub terrain_turns: u8,
    /// Modern's field conditions of the added moves (added-moves-rooms-gravity-tailwind; moves.ts 19947-19987 trickroom, 7760-7848 gravity,
    /// 10761-10804 magicroom, 20982-21030 wonderroom, 18882-18921 tailwind): the turns each has left (0 none), TAILWIND for each side.
    #[serde(default)]
    pub trick_room_turns: u8,
    #[serde(default)]
    pub gravity_turns: u8,
    #[serde(default)]
    pub magic_room_turns: u8,
    #[serde(default)]
    pub wonder_room_turns: u8,
    #[serde(default)]
    pub tailwind_turns: [u8; 2],
    /// ECHOED VOICE's field condition (moves.ts echoedvoice): its multiplier (1 to 5) and the turns it has left (2 when used; at 0 it is gone).
    #[serde(default)]
    pub echoed_multiplier: u8,
    /// The move being played got past BeforeMove's checks (sleep, paralysis...: the attack canceller); ROUND's onTry asks it.
    pub try_move_passed: bool,
    #[serde(default)]
    pub echoed_duration: u8,
    /// The simulator's moveThisTurnResult and moveLastTurnResult for each battler (None: no move), STOMPING TANTRUM's test.
    #[serde(default)]
    pub move_this_result: Each<Option<bool>>,
    #[serde(default)]
    pub move_last_result: Each<Option<bool>>,
    /// SMACK DOWN's volatile (it grounds its holder until it leaves) and AUTOTOMIZE's uses (100 kg off the weight each).
    #[serde(default)]
    pub smacked_down: Each<bool>,
    /// BELCH's `ateBerry` (a berry eaten, its own or stolen, by the Pokemon in battle here: ate_berry_slots keeps it through a switch), LAST RESORT's `moveSlot.used` (a bit for each slot used
    /// since it came in) and THROAT CHOP's volatile (turns left: sound moves cannot be used).
    #[serde(default)]
    pub ate_berry: Each<bool>,
    /// The party slots (by side) whose Pokemon has eaten a berry this battle: `ateBerry` is on the Pokemon, not the place (pokemon.ts 450, 1826), so
    /// it stays through a switch out and back in.
    #[serde(default)]
    pub ate_berry_slots: Side<u8>,
    /// RETALIATE's memory (moves.ts retaliate; sim/side.ts faintedThisTurn and faintedLastTurn; D-1280, design GEN9-EIGHT-MOVES section 3): a Pokemon of the side fainted
    /// during this turn, and during the turn just past. Set where a faint is shown (note_faint), shifted as the next turn starts (clear_flinches). Belongs to the
    /// side, so a switch leaves it alone. Modern's added move reads it; FireRed's rules never do.
    #[serde(default)]
    pub fainted_this_turn: Side<bool>,
    #[serde(default)]
    pub fainted_last_turn: Side<bool>,
    /// RAGE FIST's count (moves.ts ragefist; sim/pokemon.ts timesAttacked; D-1280, design section 4): the hits that reached each Pokemon itself, by side and party slot. The
    /// simulator sets it to 0 when the Pokemon is made and never clears it, so a switch or a faint leaves it. Counted under Modern's rules only.
    #[serde(default)]
    pub times_hit: Side<[u8; 6]>,
    /// The simulator's attackedBy for each battler this turn: who hit it and the damage of each hit, in order (METAL BURST's getLastDamagedBy).
    #[serde(default)]
    pub hits_taken: Each<Vec<(usize, u16)>>,
    #[serde(default)]
    pub used_moves: Each<u8>,
    #[serde(default)]
    pub throat_chop: Each<u8>,
    /// The simulator's hurtThisTurn (set by any damage that took HP, cleared as a turn starts and when the Pokemon leaves) and ROUND's
    /// `sourceEffect === 'round'` (a ROUND brought forward behind another one in a double battle).
    #[serde(default)]
    pub hurt_this_turn: Each<bool>,
    #[serde(default)]
    pub round_boosted: Each<bool>,
    /// The simulator's attackedBy (thisTurn): `hit_by_this_turn[victim][attacker]`, a move's hit that took HP from the victim this turn. AVALANCHE
    /// reads the whole list (moves.ts 913-915), not the last hitter FireRed's record keeps.
    #[serde(default)]
    pub hit_by_this_turn: [[bool; 4]; 4],
    /// `queue.cancelMove(pokemon)` (SMACK DOWN on a target in the air, moves.ts 16975-16978): its move this turn is taken off the queue.
    #[serde(default)]
    pub cancel_action: Each<bool>,
    /// The double turn's battlers that chose a move this turn and are still the one that chose it (`DoubleTurn::slots`, read while the turn runs):
    /// one sent in this turn has no move action (Showdown's queue holds the action of the Pokemon that chose it, sim/battle-queue.ts 324-332).
    #[serde(default)]
    pub acting: Each<bool>,
    #[serde(default)]
    pub autotomized: Each<u8>,
    /// gProtectStructs[].protected and .endured (PROTECT / DETECT and ENDURE this turn), cleared as the turn
    /// starts (TurnValuesCleanUp) and with a send-in.
    #[serde(default)]
    pub protected: Each<bool>,
    #[serde(default)]
    pub endured: Each<bool>,
    /// gDisableStructs[].protectUses: PROTECT, DETECT and ENDURE in a row that worked.
    #[serde(default)]
    pub protect_uses: Each<u8>,
    /// BATTLE_HISTORY->abilities for the player's side (RecordAbilityBattle, battle_ai_script_commands.c 481-485):
    /// the last ability the battle showed for a Pokémon of the player's (0: none yet), which the trainers'
    /// get_ability reads on the new engine. It is kept through switches, as FireRed keeps it.
    #[serde(default)]
    pub ability_record: u8,
    /// The rest of each side's party, HP and status (side 0 the player's, side 1 the trainer's bench; empty in a
    /// wild battle), kept by the field screen: what count_alive_pokemon and if_status_in_party read.
    #[serde(default)]
    pub party_others: Side<Vec<(u16, u32)>>,
    /// gLastResultingMoves: the move each side last used (MOVEEND_UPDATE_LAST_MOVES); None for MOVE_NONE and for
    /// MOVE_UNAVAILABLE (a turn stopped before the move), which PROTECT's count reads alike.
    #[serde(default)]
    pub last_resulting_move: Each<Option<String>>,
    /// gDisableStructs[].battlerWithSureHit: who took aim at each side (LOCK-ON, MIND READER); read with the
    /// side's STATUS3_ALWAYS_HITS bits.
    #[serde(default)]
    pub sure_hit_by: Each<Option<usize>>,
    /// gDisableStructs[].chargeTimer: CHARGE's turns (2 from the move; at 0 STATUS3_CHARGED_UP goes).
    #[serde(default)]
    pub charge_timer: Each<u8>,
    /// gRandomTurnNumber: drawn once a turn (HandleEndTurn_ContinueBattle, battle_main.c 2999) and at the battle's
    /// start (TryDoEventsBeforeFirstTurn, 2926), read by QUICK CLAW in GetWhoStrikesFirst. Drawn by the engine only.
    #[serde(default)]
    pub random_turn: u16,
    /// gDisableStructs[].disabledMove and disableTimer: the move DISABLE shut off and its turns left.
    #[serde(default)]
    pub disabled_move: Each<Option<String>>,
    /// gBattleStruct->choicedMove: the move a CHOICE BAND holds its holder to (MOVEEND_CHOICE_MOVE sets it, a send-in
    /// clears it, battle_main.c 2426-2427 and 2490-2491). Set only by the engine (D-275).
    #[serde(default)]
    pub choiced_move: Each<Option<String>>,
    #[serde(default)]
    pub disable_timer: Each<u8>,
    /// gDisableStructs[].tauntTimer: TAUNT's turns left (no move without power while it runs).
    #[serde(default)]
    pub taunt_timer: Each<u8>,
    /// gDisableStructs[].encoredMove, encoredMovePos and encoreTimer: the move ENCORE holds a side to, its slot,
    /// and its turns left.
    #[serde(default)]
    pub encored_move: Each<Option<String>>,
    #[serde(default)]
    pub encore_pos: Each<usize>,
    #[serde(default)]
    pub encore_timer: Each<u8>,
    /// gProtectStructs[].physicalDmg / specialDmg and who dealt them (physicalBattlerId, specialBattlerId): the HP
    /// the last physical and special hit of this turn took from each side (COUNTER, MIRROR COAT, REVENGE). Today's
    /// rules record them at their damage too. Physical or special by the move's type (IS_TYPE_PHYSICAL), or by
    /// its category under the split. Cleared as the turn starts and with a send-in.
    #[serde(default)]
    pub physical_dmg: Each<u16>,
    #[serde(default)]
    pub physical_by: Each<usize>,
    #[serde(default)]
    pub special_dmg: Each<u16>,
    #[serde(default)]
    pub special_by: Each<usize>,
    /// gSideTimers[].reflectTimer, lightscreenTimer, mistTimer: REFLECT, LIGHT SCREEN and MIST on each side and
    /// their turns left (five from the move; the end of the turn counts them down).
    #[serde(default)]
    pub reflect_turns: Side<u8>,
    #[serde(default)]
    pub light_screen_turns: Side<u8>,
    /// added-moves-shields-guards (Modern's added moves): AURORA VEIL's turns left on each side (it weakens both kinds of hit like a screen).
    #[serde(default)]
    pub aurora_veil_turns: Side<u8>,
    /// AQUA RING on a battler (a sixteenth of its HP back each turn's end).
    #[serde(default)]
    pub aqua_ring: Each<bool>,
    /// LASER FOCUS's turns left (its next move is a sure critical hit).
    #[serde(default)]
    pub laser_focus: Each<u8>,
    /// SPIKY SHIELD up on a battler this turn (a contact move it stops hurts the user).
    #[serde(default)]
    pub spiky: Each<bool>,
    /// QUICK GUARD and WIDE GUARD up on a side this turn.
    #[serde(default)]
    pub quick_guard: Side<bool>,
    #[serde(default)]
    pub wide_guard: Side<bool>,
    /// The side's FOLLOW ME is a RAGE POWDER (a GRASS user is not drawn to it).
    #[serde(default)]
    pub rage_powder: Side<bool>,
    /// MAGNET RISE's turns left on a battler (it floats: no GROUND move reaches it, and it is not grounded).
    #[serde(default)]
    pub magnet_rise: Each<u8>,
    /// HEALING WISH waiting for the battler's place: whoever is sent in next is healed in full.
    #[serde(default)]
    pub healing_wish: Each<bool>,
    #[serde(default)]
    pub mist_turns: Side<u8>,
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
    /// AB-1 (BL-3151): the ABILITIES row's MODERN: each ability works as in today's games (Showdown's
    /// data/abilities.ts, in the places where the engine keeps FireRed's lines beside it); off, FireRed's own code.
    /// `set_modern_rules` sets it with the other modern flags; a battle played under a save's rules takes the row's
    /// own value after it (`set_modern_abilities`).
    #[serde(default)]
    pub modern_abilities: bool,
    /// MG-1 to MG-15 (design MEGA-evolution.md): Mega Evolution in this battle (the Mega Evolution rules row, the player's
    /// Key Stone, who has Mega Evolved); see `crate::mega`.
    #[serde(default)]
    pub mega: crate::mega::MegaState,
    /// CT-6a (BL-3119): the CATCH FORMULA row's MODERN: a ball is worked out the newest generation's way
    /// (modern_shakes); off, FireRed's (CT-1).
    #[serde(default)]
    pub modern_catch: bool,
    /// MB-8 (modern_details): MUD SPORT's and WATER SPORT's turns left as a field state, in that order.
    #[serde(default)]
    pub modern_sports: [u8; 2], // per field: mud sport, water sport
}
fn plain_ground() -> u8 {
    crate::ground::PLAIN
}
impl Battle {
    /// The battlers in this battle, 0 to gBattlersCount: 2 in a single battle, 4 in a double.
    pub fn battlers(&self) -> std::ops::Range<usize> {
        0..self.mons.len()
    }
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
        self.modern_abilities = modern;
    }
    /// AB-1: the ABILITIES row on its own, after `set_modern_rules` (a game's rows can be set one by one).
    pub fn set_modern_abilities(&mut self, modern: bool) {
        self.modern_abilities = modern;
    }




    /// Why the player's Pokémon cannot be switched out, in FireRed's words, or None
    /// (HandleTurnActionSelectionState: a foe's Shadow Tag, Arena Trap or Magnet Pull; wrapped, under
    /// Mean Look or rooted by Ingrain). The same tests as running away, without Run Away or a Smoke Ball.
    /// Whether the Pokemon of `side` cannot leave: wrapped, under MEAN LOOK, rooted by INGRAIN, or held by the other side's SHADOW TAG, ARENA
    /// TRAP or MAGNET PULL (the tests of `switch_blocked`, for either side; FireRed's ShouldSwitch reads the same ones).
    pub fn is_trapped(&self, side: usize) -> bool {
        let (own, foe) = (&self.mons[side], &self.mons[side ^ 1]);
        let ability = match foe.ability {
            23 => crate::engine::shadow_tag_holds(self.modern_abilities, foe, own),
            71 => crate::engine::arena_trap_catches(self, side),
            42 => own.types.contains(&8),
            _ => false,
        };
        ability || own.status2 & ((0b111 << 13) | (1 << 26)) != 0 || own.status3 & (1 << 10) != 0
    }
    pub fn switch_blocked(&self) -> Option<String> {
        let (own, foe) = (&self.mons[0], &self.mons[1]);
        let ability = match foe.ability {
            23 if crate::engine::shadow_tag_holds(self.modern_abilities, foe, own) => Some("SHADOW TAG"),
            71 if crate::engine::arena_trap_catches(self, 0) => Some("ARENA TRAP"),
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



    /// BattleUseFunc_PokeDoll's use (item_use.c 821-831, HandleAction_UseItem battle_main.c 4161-4164, BattleScript_UseFluffyTail): the POKe DOLL
    /// and the FLUFFY TAIL are a sure escape from a wild battle: the BAG's line "{PLAYER} used the {ITEM}.", the flee sound, the battle ends as RAN, with no other line, no ability (SHADOW TAG,
    /// ARENA TRAP and MAGNET PULL do not stop it), no speed roll and no try counted; the unidentified GHOST's battle is a wild one too, so it
    /// works there. In a trainer's battle FireRed says "not the time" and uses nothing: this returns Err and changes nothing. The caller
    /// uses the item up.
    pub fn use_escape_item(&mut self, player: &str, item_name: &str) -> Result<(), String> {
        if !self.is_wild {
            return Err("not the time".into());
        }
        // RemoveUsedItem leaves gText_PlayerUsedVar2 in the BAG (item_use.c 573-580); BattleScript_UseFluffyTail then only plays SE_FLEE and
        // sets RAN (battle_scripts_2.s 187-190): no printstring, so "Got away safely!" is not said.
        self.say(format!("{player} used the\n{item_name}."), None);
        self.show(ShowEvent::Effect { name: "SE_FLEE".into() });
        self.end_action_by_player();
        self.fled = true;
        self.winner = Some(2);
        Ok(())
    }

    pub fn new(data: &Data, seed: u32) -> Self {
        Self {
            mons: vec![
                // The tests' and tools' pair; the game never calls Battle::new (battle_screen's test), and every kind of
                // the battle data is made at 5 and 50 by every_kind_is_made_at_5_and_50.
                Mon::create(data, 0, [31; 6], [0; 6], 0).expect("the battle data's first kind"),
                Mon::create(data, 1, [0; 6], [0; 6], data.rival_personality).expect("the battle data's second kind"),
            ],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            flags: 0,
            first_battle: false,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            foe_decided: None,
            script_foe: None,
            log: vec![
                "RIVAL sent out SQUIRTLE! Go, CHARMANDER!".into(),
                "OAK: A battle is won by reducing your opponent's HP to zero.".into(),
            ],
            is_wild: false,
            smart_ai: Default::default(),
            seen: Default::default(),
            foe_bench: Vec::new(),
            foe_items: Vec::new(),
            foe_item_slots: Default::default(),
            foe_items_no: 0,
            foe_picks: [None; 4],
            player_picks: [None; 4],
            foe_sent_out: Vec::new(),
            foe_label: String::new(),
            foe_rank: Default::default(),
            foe_swap: None,
            foe_switched_last: false,
            legendary: false,
            legendary_song: 0,
            roamer: false,
            double: false,
            absent: [false; 4],
            replacement_owed: [false; 4],
            sent_to: [0; 2],
            given_exp: 0,
            exp_owed: Vec::new(),
            exp_stops: false,
            case6_due: false,
            switched_out: Vec::new(),
            double_turn: None,
            caught: false,
            log_starts: 0,
            events: Vec::new(),
            shown_weather: 0,
            events_synced: 0,
            away: [false; 4],
            show_trace: None,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_abilities: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 4],
            future_move: Default::default(),
            future_attacker: [0; 4],
            future_damage: [0; 4],
            party_order: Default::default(),
            party_active: [0; 4],
            forced_switch: [None, None, None, None],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 4],
            perish_timer: [0; 4],
            end_order: vec![0, 1],
            turn_order: Vec::new(),
            action_number: 0,
            reorder: None,
            ally_swap: None,
            ally_switch_count: [0; 4],
            ally_switch_turn: [0; 4],
            last_move_any: None,
            last_taken: Default::default(),
            roost_types: Default::default(),
            side_conditions: Default::default(),
            hazard_order: Default::default(),
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            no_exp: false,
            catch_rate: 0,
            run_tries: 0,
            safari: None,
            ghost: Ghost::None,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 4],
            stockpile: [0; 4],
            stockpile_gain: [[0; 2]; 4],
            knocked_off_slots: [0; 2],
            badges: 0,
            obedience_badges: 0,
            owner: None,
            not_first_strike: [false; 4],
            payday_money: 0,
            last_printed: Default::default(),
            baton_target: Default::default(),
            current_move: String::new(),
            ask_mid_move: false,
            awaiting_pick: false,
            end_turn_owed: false,
            came_in: Default::default(),
            bounce_move: [false; 4],
            steal_move: [false; 4],
            helping_hand: [false; 4],
            follow_me: [None; 2],
            lightning_rod_redirected: [false; 4],
            last_landed: Default::default(),
            last_hit_type: [0; 4],
            last_hit_by: [None; 4],
            wish_name: Default::default(),
            locked_move: Default::default(),
            recharge_timer: [0; 4],
            chosen_move: [None, None, None, None],
            wrapped_move: Default::default(),
            first_turn: [2, 2, 2, 2],
            unable: [false; 4],
            truant: [false; 4],
            taken_damage: [0; 4],
            taken_by: [1, 0, 3, 2],
            rollout_timer: [0; 4],
            fury_cutter: [0; 4],
            used_held_item: Default::default(),
            used_item_turn: Default::default(),
            weather: 0,
            weather_turns: 0,
            terrain: 0,
            terrain_turns: 0,
            trick_room_turns: 0,
            gravity_turns: 0,
            magic_room_turns: 0,
            wonder_room_turns: 0,
            tailwind_turns: [0; 2],
            mega: Default::default(),
            protected: [false; 4],
            endured: [false; 4],
            protect_uses: [0; 4],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 4],
            random_turn: 0,
            disabled_move: Default::default(),
            choiced_move: Default::default(),
            disable_timer: [0; 4],
            taunt_timer: [0; 4],
            encored_move: Default::default(),
            encore_pos: [0; 4],
            encore_timer: [0; 4],
            last_resulting_move: Default::default(),
            sure_hit_by: Default::default(),
            physical_dmg: [0; 4],
            echoed_multiplier: 0,
            try_move_passed: false,
            echoed_duration: 0,
            move_this_result: [None; 4],
            move_last_result: [None; 4],
            smacked_down: [false; 4],
            ate_berry: [false; 4],
            ate_berry_slots: [0; 2],
            fainted_this_turn: [false; 2],
            fainted_last_turn: [false; 2],
            times_hit: [[0; 6]; 2],
            hits_taken: Default::default(),
            used_moves: [0; 4],
            throat_chop: [0; 4],
            hurt_this_turn: [false; 4],
            round_boosted: [false; 4],
            hit_by_this_turn: [[false; 4]; 4],
            cancel_action: [false; 4],
            acting: [false; 4],
            autotomized: [0; 4],
            physical_by: [1, 0, 3, 2],
            special_dmg: [0; 4],
            special_by: [1, 0, 3, 2],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            aurora_veil_turns: [0; 2],
            aqua_ring: [false; 4],
            laser_focus: [0; 4],
            spiky: [false; 4],
            quick_guard: [false; 2],
            wide_guard: [false; 2],
            rage_powder: [false; 2],
            magnet_rise: [0; 4],
            healing_wish: [false; 4],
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
        let _ = data;
        let came_in = [Some(player_mon.clone()), Some(rival_mon.clone()), None, None];
        Self {
            came_in,
            mons: vec![player_mon, rival_mon],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            // Ordinary matchups begin after both Oak tutorial prompts.
            flags: 3,
            first_battle: false,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            foe_decided: None,
            script_foe: None,
            // Empty: a matchup says nothing of its own. The rival practice battle's two lines are its own (field_screen::practice_rival); every
            // other battle's opening is the director's, and OAK speaks in the first rival battle only (battle_director::oak_first_battle_start).
            log: Vec::new(),
            is_wild: false,
            smart_ai: Default::default(),
            seen: Default::default(),
            foe_bench: Vec::new(),
            foe_items: Vec::new(),
            foe_item_slots: Default::default(),
            foe_items_no: 0,
            foe_picks: [None; 4],
            player_picks: [None; 4],
            foe_sent_out: Vec::new(),
            foe_label: String::new(),
            foe_rank: Default::default(),
            foe_swap: None,
            foe_switched_last: false,
            legendary: false,
            legendary_song: 0,
            roamer: false,
            double: false,
            absent: [false; 4],
            replacement_owed: [false; 4],
            sent_to: [0; 2],
            given_exp: 0,
            exp_owed: Vec::new(),
            exp_stops: false,
            case6_due: false,
            switched_out: Vec::new(),
            double_turn: None,
            caught: false,
            log_starts: 0,
            events: Vec::new(),
            shown_weather: 0,
            events_synced: 0,
            away: [false; 4],
            show_trace: None,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_abilities: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 4],
            future_move: Default::default(),
            future_attacker: [0; 4],
            future_damage: [0; 4],
            party_order: Default::default(),
            party_active: [0; 4],
            forced_switch: [None, None, None, None],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 4],
            perish_timer: [0; 4],
            end_order: vec![0, 1],
            turn_order: Vec::new(),
            action_number: 0,
            reorder: None,
            ally_swap: None,
            ally_switch_count: [0; 4],
            ally_switch_turn: [0; 4],
            last_move_any: None,
            last_taken: Default::default(),
            roost_types: Default::default(),
            side_conditions: Default::default(),
            hazard_order: Default::default(),
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            no_exp: false,
            catch_rate: 0,
            run_tries: 0,
            safari: None,
            ghost: Ghost::None,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 4],
            stockpile: [0; 4],
            stockpile_gain: [[0; 2]; 4],
            knocked_off_slots: [0; 2],
            badges: 0,
            obedience_badges: 0,
            owner: None,
            not_first_strike: [false; 4],
            payday_money: 0,
            last_printed: Default::default(),
            baton_target: Default::default(),
            current_move: String::new(),
            ask_mid_move: false,
            awaiting_pick: false,
            end_turn_owed: false,
            bounce_move: [false; 4],
            steal_move: [false; 4],
            helping_hand: [false; 4],
            follow_me: [None; 2],
            lightning_rod_redirected: [false; 4],
            last_landed: Default::default(),
            last_hit_type: [0; 4],
            last_hit_by: [None; 4],
            wish_name: Default::default(),
            locked_move: Default::default(),
            recharge_timer: [0; 4],
            chosen_move: [None, None, None, None],
            wrapped_move: Default::default(),
            first_turn: [2, 2, 2, 2],
            unable: [false; 4],
            truant: [false; 4],
            taken_damage: [0; 4],
            taken_by: [1, 0, 3, 2],
            rollout_timer: [0; 4],
            fury_cutter: [0; 4],
            used_held_item: Default::default(),
            used_item_turn: Default::default(),
            weather: 0,
            weather_turns: 0,
            terrain: 0,
            terrain_turns: 0,
            trick_room_turns: 0,
            gravity_turns: 0,
            magic_room_turns: 0,
            wonder_room_turns: 0,
            tailwind_turns: [0; 2],
            mega: Default::default(),
            protected: [false; 4],
            endured: [false; 4],
            protect_uses: [0; 4],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 4],
            random_turn: 0,
            disabled_move: Default::default(),
            choiced_move: Default::default(),
            disable_timer: [0; 4],
            taunt_timer: [0; 4],
            encored_move: Default::default(),
            encore_pos: [0; 4],
            encore_timer: [0; 4],
            last_resulting_move: Default::default(),
            sure_hit_by: Default::default(),
            physical_dmg: [0; 4],
            echoed_multiplier: 0,
            try_move_passed: false,
            echoed_duration: 0,
            move_this_result: [None; 4],
            move_last_result: [None; 4],
            smacked_down: [false; 4],
            ate_berry: [false; 4],
            ate_berry_slots: [0; 2],
            fainted_this_turn: [false; 2],
            fainted_last_turn: [false; 2],
            times_hit: [[0; 6]; 2],
            hits_taken: Default::default(),
            used_moves: [0; 4],
            throat_chop: [0; 4],
            hurt_this_turn: [false; 4],
            round_boosted: [false; 4],
            hit_by_this_turn: [[false; 4]; 4],
            cancel_action: [false; 4],
            acting: [false; 4],
            autotomized: [0; 4],
            physical_by: [1, 0, 3, 2],
            special_dmg: [0; 4],
            special_by: [1, 0, 3, 2],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            aurora_veil_turns: [0; 2],
            aqua_ring: [false; 4],
            laser_focus: [0; 4],
            spiky: [false; 4],
            quick_guard: [false; 2],
            wide_guard: [false; 2],
            rage_powder: [false; 2],
            magnet_rise: [0; 4],
            healing_wish: [false; 4],
            mist_turns: [0; 2],
        }
    }
    pub fn wild(data: &Data, player_mon: Mon, wild_mon: Mon, catch_rate: u16, seed: u32) -> Self {
        let p_name = player_mon.name.to_uppercase();
        let w_name = wild_mon.name.to_uppercase();
        let _ = data;
        let came_in = [Some(player_mon.clone()), Some(wild_mon.clone()), None, None];
        Self {
            came_in,
            mons: vec![player_mon, wild_mon],
            rng: Rng {
                state: seed,
                calls: 0,
            },
            turn: 0,
            flags: 3,
            first_battle: false,
            used: Vec::new(),
            winner: None,
            last_ai: None,
            foe_decided: None,
            script_foe: None,
            log: vec![format!("Wild {w_name} appeared! Go, {p_name}!")],
            is_wild: true,
            smart_ai: Default::default(),
            seen: Default::default(),
            foe_bench: Vec::new(),
            foe_items: Vec::new(),
            foe_item_slots: Default::default(),
            foe_items_no: 0,
            foe_picks: [None; 4],
            player_picks: [None; 4],
            foe_sent_out: Vec::new(),
            foe_label: String::new(),
            foe_rank: Default::default(),
            foe_swap: None,
            foe_switched_last: false,
            legendary: false,
            legendary_song: 0,
            roamer: false,
            double: false,
            absent: [false; 4],
            replacement_owed: [false; 4],
            sent_to: [0; 2],
            given_exp: 0,
            exp_owed: Vec::new(),
            exp_stops: false,
            case6_due: false,
            switched_out: Vec::new(),
            double_turn: None,
            caught: false,
            log_starts: 0,
            events: Vec::new(),
            shown_weather: 0,
            // The announce line is the opening's to say (battle_director::opening_lines): it stays in the log for the plain battle box and
            // is no show event, or it is typed a second time after the HP cards.
            events_synced: 1,
            away: [false; 4],
            show_trace: None,
            split: false,
            modern_formula: false,
            modern_crit: false,
            modern_fractions: false,
            modern_status: false,
            modern_types: false,
            modern_details: false,
            modern_abilities: false,
            modern_catch: false,
            modern_sports: [0; 2],
            benched_standing: 0,
            ground: crate::ground::PLAIN,
            future_counter: [0; 4],
            future_move: Default::default(),
            future_attacker: [0; 4],
            future_damage: [0; 4],
            party_order: Default::default(),
            party_active: [0; 4],
            forced_switch: [None, None, None, None],
            party_healed: [0; 2],
            spikes: [0; 2],
            substitute_hp: [0; 4],
            perish_timer: [0; 4],
            end_order: vec![0, 1],
            turn_order: Vec::new(),
            action_number: 0,
            reorder: None,
            ally_swap: None,
            ally_switch_count: [0; 4],
            ally_switch_turn: [0; 4],
            last_move_any: None,
            last_taken: Default::default(),
            roost_types: Default::default(),
            side_conditions: Default::default(),
            hazard_order: Default::default(),
            exp_share: 0,
            bench_exp_shares: 0,
            exp_share_holder: 0,
            exp_items: false,
            team_share: false,
            fled: false,
            prize_doubled: false,
            no_exp: false,
            catch_rate,
            run_tries: 0,
            safari: None,
            ghost: Ghost::None,
            catch_context: CatchContext::default(),
            safeguard_turns: [0; 2],
            wish_counter: [0; 4],
            stockpile: [0; 4],
            stockpile_gain: [[0; 2]; 4],
            knocked_off_slots: [0; 2],
            badges: 0,
            obedience_badges: 0,
            owner: None,
            not_first_strike: [false; 4],
            payday_money: 0,
            last_printed: Default::default(),
            baton_target: Default::default(),
            current_move: String::new(),
            ask_mid_move: false,
            awaiting_pick: false,
            end_turn_owed: false,
            bounce_move: [false; 4],
            steal_move: [false; 4],
            helping_hand: [false; 4],
            follow_me: [None; 2],
            lightning_rod_redirected: [false; 4],
            last_landed: Default::default(),
            last_hit_type: [0; 4],
            last_hit_by: [None; 4],
            wish_name: Default::default(),
            locked_move: Default::default(),
            recharge_timer: [0; 4],
            chosen_move: [None, None, None, None],
            wrapped_move: Default::default(),
            first_turn: [2, 2, 2, 2],
            unable: [false; 4],
            truant: [false; 4],
            taken_damage: [0; 4],
            taken_by: [1, 0, 3, 2],
            rollout_timer: [0; 4],
            fury_cutter: [0; 4],
            used_held_item: Default::default(),
            used_item_turn: Default::default(),
            weather: 0,
            weather_turns: 0,
            terrain: 0,
            terrain_turns: 0,
            trick_room_turns: 0,
            gravity_turns: 0,
            magic_room_turns: 0,
            wonder_room_turns: 0,
            tailwind_turns: [0; 2],
            mega: Default::default(),
            protected: [false; 4],
            endured: [false; 4],
            protect_uses: [0; 4],
            ability_record: 0,
            party_others: Default::default(),
            charge_timer: [0; 4],
            random_turn: 0,
            disabled_move: Default::default(),
            choiced_move: Default::default(),
            disable_timer: [0; 4],
            taunt_timer: [0; 4],
            encored_move: Default::default(),
            encore_pos: [0; 4],
            encore_timer: [0; 4],
            last_resulting_move: Default::default(),
            sure_hit_by: Default::default(),
            physical_dmg: [0; 4],
            echoed_multiplier: 0,
            try_move_passed: false,
            echoed_duration: 0,
            move_this_result: [None; 4],
            move_last_result: [None; 4],
            smacked_down: [false; 4],
            ate_berry: [false; 4],
            ate_berry_slots: [0; 2],
            fainted_this_turn: [false; 2],
            fainted_last_turn: [false; 2],
            times_hit: [[0; 6]; 2],
            hits_taken: Default::default(),
            used_moves: [0; 4],
            throat_chop: [0; 4],
            hurt_this_turn: [false; 4],
            round_boosted: [false; 4],
            hit_by_this_turn: [[false; 4]; 4],
            cancel_action: [false; 4],
            acting: [false; 4],
            autotomized: [0; 4],
            physical_by: [1, 0, 3, 2],
            special_dmg: [0; 4],
            special_by: [1, 0, 3, 2],
            reflect_turns: [0; 2],
            light_screen_turns: [0; 2],
            aurora_veil_turns: [0; 2],
            aqua_ring: [false; 4],
            laser_focus: [0; 4],
            spiky: [false; 4],
            quick_guard: [false; 2],
            wide_guard: [false; 2],
            rage_powder: [false; 2],
            magnet_rise: [0; 4],
            healing_wish: [false; 4],
            mist_turns: [0; 2],
        }
    }
    /// Makes this a Pokemon Tower ghost battle (battle_setup.c DoGhostBattle, StartMarowakBattle), before it begins. The
    /// unidentified GHOST's nickname is "GHOST" (SetMonData(MON_DATA_NICKNAME, gText_Ghost)); the unveiled one shows its kind's.
    pub fn set_ghost(&mut self, ghost: Ghost) {
        self.ghost = ghost;
        if ghost == Ghost::Unknown {
            self.mons[1].name = "GHOST".into();
        }
    }
    /// The kind the foe's picture shows (the models and the camera ask this, not `mons[side].species`): the unidentified
    /// GHOST has FireRed's ghost picture (gGhostFrontPic, kind key `ghost`), whatever stands behind it. (The game shows
    /// GASTLY's own model and picture in its place where Setup has not made the ghost's picture: battle_director's
    /// `Player::shown_species`.)
    pub fn shown_species(&self, side: usize) -> String {
        if side == 1 && self.ghost == Ghost::Unknown {
            return GHOST_KIND.into();
        }
        self.mons[side].species.clone()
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
        self.run_from(true)
    }
    /// "Use next POKéMON?" answered NO (BattleScript_HandleFaintedMon, battle_scripts_1.s; Cmd_jumpifplayerran): the fainted
    /// battler tries to run with TryRunFromBattle alone, so none of the choice's checks (IsRunningFromBattleImpossible) come
    /// first. It gets away (the battle ends as RAN) or "Can't escape!" and the party screen follows.
    pub fn run_after_faint(&mut self) -> RunResult {
        self.run_from(false)
    }
    fn run_from(&mut self, at_choice: bool) -> RunResult {
        if !self.is_wild {
            self.say("Cannot run from a trainer battle!", Some("STRINGID_NORUNNINGFROMTRAINERS"));
            return RunResult::Failed;
        }
        let engine = crate::engine::active();
        if let Some(all) = engine.filter(|_| at_choice) {
            let (chooser, by) = crate::engine::run_impossible(self, 0);
            if chooser != 0 {
                let (line, id) = match by {
                    // B_MSG_PREVENTS_ESCAPE: "{B_SCR_ACTIVE_NAME_WITH_PREFIX} prevents\nescape with {B_SCR_ACTIVE_ABILITY}!"
                    Some(side) => {
                        let ability = all.abilities.get(usize::from(self.mons[side].ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
                        (format!("Wild {} prevents\nescape with {ability}!", self.mons[side].name.to_uppercase()), "STRINGID_PREVENTSESCAPE")
                    }
                    // B_MSG_CANT_ESCAPE.
                    None => ("Can't escape!".to_string(), "STRINGID_CANTESCAPE"),
                };
                self.say(line, Some(id));
                return RunResult::Forbidden;
            }
        }
        if self.mons[0].always_run {
            self.fled = true;
            self.winner = Some(2);
            let (line, id) = match engine {
                Some(_) if self.mons[0].smoke_ball => (format!("{} fled\nusing its SMOKE BALL!", self.mons[0].name.to_uppercase()), "STRINGID_PKMNFLEDUSINGITS"),
                Some(_) => (format!("{} fled\nusing RUN AWAY!", self.mons[0].name.to_uppercase()), "STRINGID_PKMNFLEDUSING"),
                None => ("Got away safely!".to_string(), "STRINGID_GOTAWAYSAFELY"),
            };
            self.say(line, Some(id));
            return RunResult::Escaped;
        }
        // TryRunFromBattle (battle_main.c 4252-4255): against an unidentified GHOST the player always gets away (RUN AWAY and
        // a SMOKE BALL, tested first above, have their own lines); no speed roll, no try counted.
        if self.ghost == Ghost::Unknown {
            self.fled = true;
            self.winner = Some(2);
            self.say("Got away safely!", Some("STRINGID_GOTAWAYSAFELY"));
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
            self.say("Got away safely!", Some("STRINGID_GOTAWAYSAFELY"));
            RunResult::Escaped
        } else {
            // ClearFuryCutterDestinyBondGrudge (battle_main.c 4311, battle_util.c 3041-3046): the FURY CUTTER
            // count, DESTINY BOND and GRUDGE (only the engine's) end; and the action's end (battle_main.c 4467-4468)
            // clears what last landed on the player.
            self.end_action_by_player();
            self.say("Can't escape!", Some("STRINGID_CANTESCAPE"));
            RunResult::Failed
        }
    }
    fn ball_multiplier(&self, ball: u16) -> Result<u32, String> {
        Ok(match ball {
            1 => 10, // Master Ball success is forced after ordinary shake calculation.
            2 => 20,
            3 => 15,
            4 => 10,
            // Cmd_handleballthrow (battle_script_commands.c 9540): the SAFARI BALL is 1.5 in the Safari Zone game; anywhere else it is not thrown.
            5 if self.safari.is_some() => 15,
            5 => return Err("The SAFARI BALL is thrown only in the Safari Zone.".into()),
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
    /// The player's use of a BAG item takes the turn (B_ACTION_USE_ITEM): HandleAction_UseItem (battle_main.c 4150-4172),
    /// which ends the FURY CUTTER count and DESTINY BOND, then the item's script on the engine, BattleScript_PlayerUseItem.
    /// The item's own effect was worked out by the bag (item_use), as FireRed's menus do; the foe's turn follows
    /// (`enemy_turn`).
    pub fn use_item(&mut self, _data: &Data) -> Result<(), String> {
        self.end_action_by_player();
        crate::engine::player_uses_item(self, engine_data()?)
    }
    /// The player's use of the POKe FLUTE as the turn's action (HandleAction_UseItem, battle_main.c 4165-4168, then
    /// BattleScript_UsePokeFlute, battle_scripts_2.s 192-208, with Cmd_various VARIOUS_CHECK_POKEFLUTE, battle_script_commands.c
    /// 6157-6204): everyone in battle that is not SOUNDPROOF is woken and loses its NIGHTMARE; every sleeping Pokemon of either
    /// party that is not SOUNDPROOF loses its status (AILMENT_FNT, 7, is the sleep mask). Whether the player's own party held a
    /// sleeper picks the lines: "{PLAYER} played the {ITEM}.", the fanfare and "The POKeMON hearing the FLUTE awoke!", or
    /// "{PLAYER} played the {ITEM}. Now, that's a catchy tune!". The flute is a key item: nothing is used up, and the foe's turn
    /// follows (the caller's `enemy_turn`).
    pub fn use_poke_flute(&mut self, player: &str, item_name: &str) -> Result<(), String> {
        self.end_action_by_player();
        self.poke_flute(player, item_name)
    }
    /// The POKe FLUTE's script (BattleScript_UsePokeFlute, Cmd_various VARIOUS_CHECK_POKEFLUTE): in a double battle too, every battler in
    /// battle (all four) that is not SOUNDPROOF wakes, and every sleeping Pokemon of either party that is not in a place.
    fn poke_flute(&mut self, player: &str, item_name: &str) -> Result<(), String> {
        const SOUNDPROOF: u8 = 43;
        const SLEEP: u32 = 7;
        const NIGHTMARE: u32 = 1 << 27;
        let on_field = |b: &Battle, side: usize, i: usize| b.battlers().any(|x| side_of(x) == side && b.party_active[x] == i);
        let mut woke = self.battlers().any(|x| side_of(x) == 0 && self.mons[x].status & SLEEP != 0 && self.mons[x].ability != SOUNDPROOF);
        for (i, m) in self.party_order[0].iter().enumerate() {
            if !on_field(self, 0, i) && m.status & SLEEP != 0 && m.ability != SOUNDPROOF {
                woke = true;
            }
        }
        for x in self.battlers() {
            if self.mons[x].ability != SOUNDPROOF {
                self.mons[x].status &= !SLEEP;
                self.mons[x].status2 &= !NIGHTMARE;
            }
        }
        for side in 0..2 {
            let actives: Vec<usize> = self.battlers().filter(|&x| side_of(x) == side).map(|x| self.party_active[x]).collect();
            let mut healed = 0u8;
            for (i, m) in self.party_order[side].iter_mut().enumerate() {
                if !actives.contains(&i) && m.status & SLEEP != 0 && m.ability != SOUNDPROOF {
                    m.status = 0;
                    healed |= 1 << i;
                }
            }
            self.party_healed[side] |= healed;
        }
        let data = engine_data()?;
        let said = |id: &str| crate::engine::text_of(data, id, &[("{B_PLAYER_NAME}", player), ("{B_LAST_ITEM}", item_name)]).ok_or_else(|| format!("The line {id} is missing from the battle data."));
        if woke {
            let played = said("STRINGID_POKEFLUTE")?;
            self.say(played, Some("STRINGID_POKEFLUTE"));
            self.show(ShowEvent::Fanfare { song: "MUS_POKE_FLUTE".into() });
            let awoke = said("STRINGID_MONHEARINGFLUTEAWOKE")?;
            self.say(awoke, Some("STRINGID_MONHEARINGFLUTEAWOKE"));
        } else {
            let catchy = said("STRINGID_POKEFLUTECATCHY")?;
            self.say(catchy, Some("STRINGID_POKEFLUTECATCHY"));
        }
        Ok(())
    }
    /// CH-3: the throw as FireRed's script says it (BattleScript_ThrowBall, battle_scripts_2.s 54-128): "{PLAYER} used
    /// {ITEM}!" (STRINGID_PLAYERUSEDITEM) first, then Cmd_handleballthrow (`catch`). A ball the rules cannot throw (the
    /// SAFARI BALL, until the Safari Zone) is refused before anything is said.
    pub fn throw_ball(&mut self, ball: u16, player: &str, item_name: &str) -> Result<bool, String> {
        if self.is_wild {
            if self.modern_catch {
                if ball != 1 {
                    self.modern_ball(ball)?;
                }
            } else {
                self.ball_multiplier(ball)?;
            }
        }
        self.end_action_by_player();
        let used = crate::engine::text_of(engine_data()?, "STRINGID_PLAYERUSEDITEM", &[("{B_PLAYER_NAME}", player), ("{B_LAST_ITEM}", item_name)])
            .ok_or("The line STRINGID_PLAYERUSEDITEM is missing from the battle data.")?;
        self.say(used, Some("STRINGID_PLAYERUSEDITEM"));
        self.handle_ball_throw(ball)
    }
    /// FireRed's line for a ball that shook `shakes` times (0 to 3) and broke out: gBallEscapeStringIds.
    pub fn break_out_line(data: &crate::battle_data::BattleData, shakes: u8) -> Option<(String, String)> {
        let id = data.string_tables.get("gBallEscapeStringIds")?.get(usize::from(shakes.min(3)))?.clone();
        Some((crate::engine::text_of(data, &id, &[])?, id))
    }
    /// The old man's lesson (BATTLE_TYPE_OLD_MAN_TUTORIAL): BattleScript_OldManThrowBall (battle_scripts_2.s 59-62) says
    /// "The old man used POKe BALL!" (STRINGID_OLDMANUSEDITEM) and Cmd_handleballthrow's branch for the lesson
    /// (battle_script_commands.c 9485-9489) throws the ball with BALL_3_SHAKES_SUCCESS: three shakes, the click, and
    /// BattleScript_OldMan_Pokedude_CaughtMessage's "Gotcha!" (STRINGID_GOTCHAPKMNCAUGHT2, ending in a pause of 127 frames, no
    /// button), the outcome B_OUTCOME_CAUGHT. It always succeeds, rolls nothing and touches no bag: nothing of the player's is
    /// in the battle.
    pub fn scripted_throw(&mut self, t: &ScriptedThrow, ball: u16, item_name: &str) -> Result<(), String> {
        let used = crate::engine::text_of(engine_data()?, t.used, &[("{B_LAST_ITEM}", item_name)]).ok_or_else(|| format!("The line {} is missing from the battle data.", t.used))?;
        self.say(used, Some(t.used));
        self.show(ShowEvent::BallThrow { ball });
        for _ in 0..t.shakes {
            self.show(ShowEvent::BallRock);
        }
        self.show(ShowEvent::BallClick);
        self.mons[1].poke_ball = ball;
        self.caught = true;
        self.winner = Some(0);
        self.say(format!("Gotcha! {} was caught!", self.mons[1].name), Some(t.caught));
        self.show(ShowEvent::Pause { frames: t.pause_frames });
        Ok(())
    }
    /// Cmd_handleballthrow regular single-battle branch. Returns whether caught.
    pub fn catch(&mut self, ball: u16) -> Result<bool, String> {
        // HandleAction_UseItem's ClearFuryCutterDestinyBondGrudge (battle_main.c 4155) and the action's end.
        self.end_action_by_player();
        self.handle_ball_throw(ball)
    }
    /// The Safari Zone game's battle begins (battle_main.c 2282-2287): the foe's flee and catch numbers from its species' row.
    /// `balls` is gNumSafariBalls. Nothing of the player's is in the battle: no Pokemon is sent out (`safari_battle`).
    pub fn begin_safari(&mut self, flee_rate: u8, catch_rate: u8, balls: u8) {
        self.safari = Some(crate::safari::SafariBattle::new(flee_rate, catch_rate, balls));
    }
    /// One Safari line from the battle data, with the placeholders FireRed's text uses filled in.
    fn safari_line(&mut self, id: &str, player: &str) -> Result<(), String> {
        let foe = self.mons[1].name.to_uppercase();
        let line = crate::engine::text_of(engine_data()?, id, &[("{B_PLAYER_NAME}", player), ("{B_OPPONENT_MON1_NAME}", &foe), ("{B_BUFF1}", &foe), ("{PLAY_SE SE_FLEE}", ""), ("{PLAY_SE SE_DING_DONG}", "")])
            .ok_or_else(|| format!("The line {id} is missing from the battle data."))?;
        // The sound tags and pauses that open and close a line are the screen's (text_of leaves none of them).
        self.say(line, Some(id));
        Ok(())
    }
    /// HandleAction_SafariZoneBallThrow (battle_main.c 4371-4380) and BattleScript_SafariBallThrow: one SAFARI BALL goes, "{PLAYER} used
    /// SAFARI BALL!", then Cmd_handleballthrow with the catch factor's rate (battle_script_commands.c 9496-9560). A throw that does not
    /// catch with no ball left prints STRINGID_OUTOFSAFARIBALLS and the battle ends as B_OUTCOME_NO_SAFARI_BALLS. Returns whether caught.
    pub fn safari_ball(&mut self, player: &str) -> Result<bool, String> {
        let Some(sf) = self.safari.as_mut() else { return Err("This is not a Safari Zone battle.".into()) };
        if sf.balls == 0 || self.winner.is_some() {
            return Err("There are no SAFARI BALLS to throw.".into());
        }
        sf.balls -= 1;
        self.catch_rate = sf.throw_rate();
        let caught = self.throw_ball(5, player, "SAFARI BALL")?;
        let sf = self.safari.as_mut().ok_or("This is not a Safari Zone battle.")?;
        if !caught && sf.balls == 0 {
            sf.out_of_balls = true;
            self.winner = Some(2);
            self.fled = true;
            self.safari_line("STRINGID_OUTOFSAFARIBALLS", player)?;
        }
        Ok(caught)
    }
    /// HandleAction_ThrowBait (battle_main.c 4383-4396), BattleScript_ThrowBait: "{PLAYER} threw some BAIT at the {FOE}!"
    pub fn safari_bait(&mut self, player: &str) -> Result<(), String> {
        let roll = self.rng.next();
        let Some(sf) = self.safari.as_mut() else { return Err("This is not a Safari Zone battle.".into()) };
        sf.throw_bait(roll);
        self.end_action_by_player();
        self.safari_line("STRINGID_THREWBAIT", player)
    }
    /// HandleAction_ThrowRock (battle_main.c 4398-4412), BattleScript_ThrowRock: "{PLAYER} threw a ROCK at the {FOE}!"
    pub fn safari_rock(&mut self, player: &str) -> Result<(), String> {
        let roll = self.rng.next();
        let Some(sf) = self.safari.as_mut() else { return Err("This is not a Safari Zone battle.".into()) };
        sf.throw_rock(roll);
        self.end_action_by_player();
        self.safari_line("STRINGID_THREWROCK", player)
    }
    /// HandleAction_SafariZoneRun (battle_main.c 4414-4421): the battle ends as B_OUTCOME_RAN, with the flee sound and no line.
    pub fn safari_run(&mut self) -> Result<(), String> {
        if self.safari.is_none() {
            return Err("This is not a Safari Zone battle.".into());
        }
        self.fled = true;
        self.winner = Some(2);
        Ok(())
    }
    /// The foe's turn in the Safari Zone game: AI_Safari's if_random_safari_flee (battle_ai_script_commands.c 1713-1736), then either it
    /// flees ("Wild {FOE} fled!", B_OUTCOME_MON_FLED) or HandleAction_WatchesCarefully (battle_main.c 4335-4369) says what it does.
    pub fn safari_foe_turn(&mut self) -> Result<(), String> {
        if self.winner.is_some() {
            return Ok(());
        }
        let roll = self.rng.next();
        let flees = self.safari.as_ref().ok_or("This is not a Safari Zone battle.")?.flees(roll);
        if flees {
            self.fled = true;
            self.winner = Some(2);
            return self.safari_line("STRINGID_WILDPKMNFLED", "");
        }
        let watch = self.safari.as_mut().ok_or("This is not a Safari Zone battle.")?.watch();
        let id = match watch {
            crate::safari::Watch::Carefully => "STRINGID_PKMNWATCHINGCAREFULLY",
            crate::safari::Watch::Angry => "STRINGID_PKMNANGRY",
            crate::safari::Watch::Eating => "STRINGID_PKMNEATING",
        };
        self.safari_line(id, "")
    }
    fn handle_ball_throw(&mut self, ball: u16) -> Result<bool, String> {
        if self.ghost != Ghost::None {
            // Cmd_handleballthrow (battle_script_commands.c 9473-9477), BattleScript_GhostBallDodge (battle_scripts_2.s
            // 124-128): any GHOST, unveiled or not; the ball is spent and the turn used.
            let id = "STRINGID_ITDODGEDBALL";
            let line = crate::engine::text_of(engine_data()?, id, &[]).ok_or_else(|| format!("The line {id} is missing from the battle data."))?;
            // The ball flies to the GHOST, which dodges it (Special_BallThrow's BallThrowGhostDodged), before the line.
            self.show(ShowEvent::BallDodged { ball });
            self.say(line, Some(id));
            return Ok(false);
        }
        if !self.is_wild {
            // BattleScript_TrainerBallBlock (battle_scripts_2.s 116-122): the ball is spent and the turn used.
            for id in ["STRINGID_TRAINERBLOCKEDBALL", "STRINGID_DONTBEATHIEF"] {
                let line = crate::engine::text_of(engine_data()?, id, &[]).ok_or_else(|| format!("The line {id} is missing from the battle data."))?;
                self.say(line, Some(id));
            }
            return Ok(false);
        }
        // CT-6a: the CATCH FORMULA row's MODERN (on in the Modern preset); FireRed's own below otherwise.
        let (shakes, critical) = if self.modern_catch {
            self.modern_shakes(ball)?
        } else {
            (self.firered_shakes(ball)?, false)
        };
        // WS-5: the catch's five beats are events of the same list: the throw, one rock per shake (three before a
        // click), then the break-out or the click, with FireRed's lines after.
        self.show(ShowEvent::BallThrow { ball });
        if critical {
            // CT-6d: a critical capture has its own line (K-8's added lines: FireRed has none).
            // MODERN BATTLES' own: FireRed has no critical capture.
            self.say("A critical capture!", None);
        }
        for _ in 0..shakes.min(3) {
            self.show(ShowEvent::BallRock);
        }
        if shakes == 4 {
            self.show(ShowEvent::BallClick);
            self.mons[1].poke_ball = ball;
            self.caught = true;
            self.winner = Some(0);
            self.say(format!("Gotcha! {} was caught!", self.mons[1].name), Some("STRINGID_GOTCHAPKMNCAUGHT"));
            Ok(true)
        } else {
            self.show(ShowEvent::BallBreakOut);
            let (line, id) = Self::break_out_line(engine_data()?, shakes).ok_or("gBallEscapeStringIds is missing from the battle data.")?;
            self.say(line, Some(&id));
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
    fn clear_flinches(&mut self) {
        for mon in &mut self.mons {
            mon.status2 &= !(1 << 3);
        }
        self.unable = [false; 4];
        // TurnValuesCleanUp: the protect structs start each turn empty.
        self.protected = [false; 4];
        (self.spiky, self.quick_guard, self.wide_guard) = ([false; 4], [false; 2], [false; 2]);
        self.bounce_move = [false; 4];
        self.steal_move = [false; 4];
        self.helping_hand = [false; 4];
        self.follow_me = [None; 2];
        self.rage_powder = [false; 2];
        self.lightning_rod_redirected = [false; 4];
        self.endured = [false; 4];
        self.physical_dmg = [0; 4];
        self.special_dmg = [0; 4];
        // The simulator's residual: moveLastTurnResult = moveThisTurnResult, then the latter cleared.
        self.move_last_result = self.move_this_result;
        self.move_this_result = [None; 4];
        (self.hurt_this_turn, self.round_boosted, self.hit_by_this_turn) = ([false; 4], [false; 4], [[false; 4]; 4]);
        self.hits_taken = Default::default();
        self.cancel_action = [false; 4];
        // RETALIATE (sim/battle.ts endTurn): last turn's faint memory takes this turn's, and this turn's starts empty.
        self.fainted_last_turn = std::mem::take(&mut self.fainted_this_turn);
        // TurnValuesCleanUp: isFirstTurn runs down (at the turn's end in the source; nothing reads it between).
        for t in &mut self.first_turn {
            *t = t.saturating_sub(1);
        }
        // TurnValuesCleanUp: the recharge timer runs down, and its status goes with it.
        for side in self.battlers() {
            if self.recharge_timer[side] != 0 {
                self.recharge_timer[side] -= 1;
                if self.recharge_timer[side] == 0 {
                    self.mons[side].status2 &= !(1 << 22);
                }
            }
        }
    }
    /// Whether the side's whole choice is skipped this turn (battle_main.c 3118-3124): a locked move or a recharge. ENCORE and STRUGGLE (3125-3160)
    /// only force the FIGHT choice: the menu is still asked (POKEMON, BAG and RUN stay).
    pub fn menu_skipped(&self, side: usize) -> bool {
        self.locked_slot(side).is_some()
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
    /// which keeps some of this, is `enter_passing`). The field calls this for every send-in. In order:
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
    /// An engine error is returned for the battle screen to show (E-1d: never printed and passed over).
    pub fn begin(&mut self) -> Result<(), String> {
        // TryDoEventsBeforeFirstTurn's ITEMEFFECT_ON_SWITCH_IN for both (battle_main.c 2893-2898): AMULET COIN.
        self.prize_doubled |= self.mons.iter().any(|m| m.double_prize);
        crate::engine::battle_start(self, engine_data()?)
    }
    /// A Pokémon sent in: Cmd_switchineffects on the engine (INTIMIDATE, SPIKES, the switch-in items). `data` is the
    /// battle's own (its rules' numbers), for a faint the coming-in causes. An engine error is returned for the battle
    /// screen to show (E-1d: never printed and passed over).
    pub fn send_in(&mut self, data: &Data, side: usize, mon: Mon) -> Result<(), String> {
        self.enter(side, mon);
        // Cmd_switchinanim: the newcomer comes out of its ball, before its switch-in effects.
        let event = self.switch_in_event(side);
        self.show(event);
        // The proof's record of the show commands counts this send-out as the command it stands for.
        if let Some(trace) = self.show_trace.as_mut() {
            trace.push("switchinanim");
        }
        crate::engine::switch_in_effects(self, engine_data()?, side)?;
        // E-1b (#98's read): one that fainted on SPIKES as it came in takes the faint path at once
        // (BattleScript_SpikesOnTargetFainted: tryfaintmon, getexp, HandleFaintedMon), with the battle's own data (its
        // rules' yields): the field then sends in the next one, or the battle ends, as after any faint.
        if self.mons[side].hp == 0 && self.winner.is_none() {
            self.resolve_faint(data, opposite(side));
        }
        Ok(())
    }
    /// Cmd_givepaydaymoney (battle_script_commands.c 7064-7080), at a battle the player won (BattleScript_PayDayMoneyAnd
    /// PickUpItems): PAY DAY's coins times gBattleStruct->moneyMultiplier (an AMULET COIN's two), with FireRed's line,
    /// once. The money to add; 0 when none was scattered.
    pub fn give_payday(&mut self) -> u32 {
        u32::from(std::mem::take(&mut self.payday_money)) * if self.prize_doubled { 2 } else { 1 }
    }
    /// givepaydaymoney's line (sText_PlayerPickedUpMoney, "{B_PLAYER_NAME} picked up ¥{B_BUFF1}!"), said at the win
    /// while the battle is on screen (the field's say_battle_end); give_payday pays it after. None when none scattered.
    pub fn payday_line(&self, player: &str) -> Option<String> {
        let coins = u32::from(self.payday_money) * if self.prize_doubled { 2 } else { 1 };
        (coins != 0).then(|| format!("{player} picked up {}!", crate::money(coins)))
    }
    /// The player's action that is not a move (a run that failed, a ball thrown): ClearFuryCutterDestinyBondGrudge
    /// (battle_util.c 3041-3046: the FURY CUTTER count, DESTINY BOND, GRUDGE) and HandleAction_ActionFinished's clearing
    /// of what last landed on the user and its type (battle_main.c 4467-4468).
    pub fn end_action_by_player(&mut self) {
        self.end_action_by_battler(0);
    }
    /// `end_action_by_player` for the battler whose action it was (a double battle has two on the player's side).
    pub fn end_action_by_battler(&mut self, b: usize) {
        self.fury_cutter[b] = 0;
        self.mons[b].status2 &= !(1 << 25);
        self.mons[b].status3 &= !(1 << 14); // STATUS3_GRUDGE
        self.last_landed[b] = None;
        self.last_hit_type[b] = 0;
    }
    /// KNOCK OFF's record (gWishFutureKnock.knockedOffMons): the party slot in battle on `side` lost its item for the
    /// battle. Kept on the Battle by side and party slot, as FireRed keeps it, so a switch out and back in never undoes it.
    pub fn knock_off_active(&mut self, side: usize) {
        self.knocked_off_slots[side_of(side)] |= 1 << self.party_active[side].min(7);
        self.mons[side].held_item = None;
        self.mons[side].knocked_off = true;
    }
    /// RAGE FIST's `timesAttacked` for the Pokemon in battle at `battler`: on its party slot for the whole battle (sim/pokemon.ts, never cleared).
    pub fn times_hit_of(&self, battler: usize) -> u8 {
        self.times_hit[side_of(battler)][self.party_active[battler].min(5)]
    }
    /// One more hit that reached the Pokemon in battle at `battler` itself (Modern's rules only: a FireRed-rules battle keeps the table at 0).
    pub fn count_hit(&mut self, battler: usize) {
        if self.modern_details {
            let n = &mut self.times_hit[side_of(battler)][self.party_active[battler].min(5)];
            *n = n.saturating_add(1);
        }
    }
    /// RETALIATE's `faintedThisTurn` (sim/battle.ts resolveFaints): a Pokemon of `side` fainted in this turn.
    fn note_faint(&mut self, side: usize) {
        self.fainted_this_turn[side_of(side)] = true;
    }
    /// BELCH's `ateBerry` for the Pokemon in battle at `battler`: on its party slot for the whole battle.
    pub fn record_ate_berry(&mut self, battler: usize) {
        self.ate_berry[battler] = true;
        self.ate_berry_slots[side_of(battler)] |= 1 << self.party_active[battler].min(7);
    }
    /// The party slot in battle on `side` (Battle::party_active), and Cmd_switchindataupdate's KNOCK OFF check
    /// (battle_script_commands.c 4487-4491): a Pokemon of a slot whose item was knocked off comes in with none. Every
    /// way a Pokemon comes in sets its slot here (the field's switches, the engine's forced switch).
    pub fn set_active(&mut self, side: usize, slot: usize) {
        self.party_active[side] = slot;
        self.ate_berry[side] = self.ate_berry_slots[side_of(side)] & (1 << slot.min(7)) != 0;
        if self.knocked_off_slots[side_of(side)] & (1 << slot.min(7)) != 0 {
            self.mons[side].held_item = None;
            self.mons[side].knocked_off = true;
        }
    }
    /// The coming in alone (SwitchInClearSetData, Cmd_switchindataupdate), without the switch-in effects: `send_in`
    /// is this and then Cmd_switchineffects. A forced switch says "was dragged out!" between the two.
    /// Showdown's queue.willMove(battler) (sim/battle-queue.ts 324-332): the battler has an action still to come this turn (one sent in this turn has none).
    /// Not fainted, its move action not cancelled (queue.cancelMove) and still to come in the turn's order.
    pub fn will_move(&self, battler: usize) -> bool {
        self.mons[battler].hp != 0
            && self.acting[battler]
            && !self.cancel_action[battler]
            && self.turn_order.get(self.action_number + 1..).is_some_and(|rest| rest.contains(&battler))
    }
    /// SwitchInClearSetData after BATON PASS (battle_main.c 2380-2440): the newcomer keeps the stat stages, CONFUSION,
    /// FOCUS ENERGY, SUBSTITUTE, ESCAPE_PREVENTION and CURSED of status2, and LEECH SEED (with its battler), the sure hit,
    /// PERISH SONG, ROOTED, MUD SPORT and WATER SPORT of status3; a foe's sure hit on it lasts its turn out
    /// (STATUS3_ALWAYS_HITS_TURN(2)) instead of ending. Everything else is a plain coming in (Battle::enter).
    pub fn enter_passing(&mut self, side: usize, mon: Mon) {
        let (stages, status2, status3) = (self.mons[side].stages, self.mons[side].status2, self.mons[side].status3);
        let power_trick = self.mons[side].power_trick;
        let foe_aims = self.sure_hit_by[opposite(side)] == Some(side) && self.mons[opposite(side)].status3 & (0b11 << 3) != 0;
        // The disable struct's substituteHP and perishSongTimer pass too, and the foe the passer trapped stays trapped
        // (SwitchInClearSetData clears a battlerPreventingEscape only without BATON PASS).
        let (substitute_hp, perish_timer) = (self.substitute_hp[side], self.perish_timer[side]);
        // AQUA RING, LASER FOCUS and MAGNET RISE (their turns left with them) pass as well: the simulator's copyVolatileFrom (sim/pokemon.ts
        // 1267-1276) copies every volatile whose condition has no noCopy, and none has one (moves.ts aquaring, laserfocus, magnetrise 10860-10896).
        let (aqua_ring, laser_focus, magnet_rise) = (self.aqua_ring[side], self.laser_focus[side], self.magnet_rise[side]);
        let foe_trapped = self.mons[opposite(side)].status2 & (1 << 26);
        // GASTRO ACID's volatile has no noCopy (moves.ts 6451-6461; its onCopy only drops it for an ability flagged cantsuppress, and none of the
        // game's is): the newcomer's ability stays suppressed. The engine's suppression is the battler's ability put to none while the party's own is not.
        let suppressed = self.mons[side].ability == 0 && self.party_order[side_of(side)].get(self.party_active[side]).is_some_and(|own| own.ability != 0);
        self.enter(side, mon);
        if suppressed {
            self.mons[side].ability = 0;
        }
        (self.substitute_hp[side], self.perish_timer[side]) = (substitute_hp, perish_timer);
        (self.aqua_ring[side], self.laser_focus[side], self.magnet_rise[side]) = (aqua_ring, laser_focus, magnet_rise);
        self.mons[opposite(side)].status2 |= foe_trapped;
        let new = &mut self.mons[side];
        new.stages = stages;
        if power_trick {
            // Baton Pass copies the volatile and its onCopy swaps the incoming Pokemon's stats (moves.ts powertrick).
            new.stats.swap(1, 2);
            new.power_trick = true;
        }
        new.status2 = status2 & (0b111 | 1 << 20 | 1 << 24 | 1 << 26 | 1 << 28);
        new.status3 = status3 & (0b11 | 1 << 2 | 0b11 << 3 | 1 << 5 | 1 << 10 | 1 << 16 | 1 << 17);
        if foe_aims {
            self.mons[opposite(side)].status3 = (self.mons[opposite(side)].status3 & !(0b11 << 3)) | (2 << 3);
            self.sure_hit_by[opposite(side)] = Some(side);
        }
    }
    /// SHED TAIL's way in (sim/pokemon.ts copyVolatileFrom for the one volatile `substitute`): the newcomer has the SUBSTITUTE with the HP it had and nothing else
    /// of the one that left; everything else is a plain coming in (`enter`).
    pub fn enter_keeping_substitute(&mut self, side: usize, mon: Mon) {
        let kept = (self.mons[side].status2 & (1 << 24) != 0).then_some(self.substitute_hp[side]);
        self.enter(side, mon);
        if let Some(hp) = kept {
            self.mons[side].status2 |= 1 << 24;
            self.substitute_hp[side] = hp;
        }
    }
    /// The player's trainer number and name, given by the field as a battle starts (gSaveBlock2Ptr's, which IsOtherTrainer reads).
    /// Without them (a test's battle) every Pokemon is the player's own.
    pub fn set_owner(&mut self, trainer_id: u32, player_name: &str) {
        self.owner = Some((trainer_id, player_name.to_string()));
    }
    /// IsTradedMon for the battler on `side`: only the player's side has an owner; the test is core::is_other_trainer, the one function.
    pub fn is_other_trainer(&self, side: usize) -> bool {
        side == 0
            && self.owner.as_ref().is_some_and(|(id, name)| crate::core::is_other_trainer(self.mons[0].ot_id, self.mons[0].ot_name.as_deref(), *id, name))
    }
    /// The player's badges for this battle (bit n: FLAG_BADGE0{n+1}_GET), on the battle and on the player's Pokemon in
    /// it and in its party (S-8). The field gives them as a battle starts.
    /// The player's real badges for a traded Pokemon's obedience (IsMonDisobedient), given by the field with the same flags under every rule set.
    pub fn set_obedience_badges(&mut self, badges: u8) {
        self.obedience_badges = badges;
    }
    pub fn set_badges(&mut self, badges: u8) {
        self.badges = badges;
        // The player's battlers: 0 in a single battle, 0 and 2 in a double.
        for (i, m) in self.mons.iter_mut().enumerate() {
            if side_of(i) == 0 {
                m.badges = badges;
            }
        }
        for m in &mut self.party_order[0] {
            m.badges = badges;
        }
    }
    pub fn enter(&mut self, side: usize, mon: Mon) {
        self.came_in[side] = Some(mon.clone());
        self.last_printed[side] = None;
        // Cmd_switchineffects' ITEMEFFECT_ON_SWITCH_IN: an AMULET COIN coming in doubles the prize for the battle.
        self.prize_doubled |= mon.double_prize;
        self.mons[side] = mon;
        // MG-5: a Pokemon that Mega Evolved comes in again as its Mega Evolution (before its switch-in effects).
        crate::mega::come_back(self, side);
        let badges = if side_of(side) == 0 { self.badges } else { 0 };
        let new = &mut self.mons[side];
        new.badges = badges;
        new.flash_fire = false;
        new.stages = [6; 7];
        new.status2 = 0;
        new.status3 = 0;
        new.last_move = None;
        // SwitchInClearSetData (battle_main.c 2398-2402): no move has landed on the newcomer.
        self.last_landed[side] = None;
        self.last_hit_type[side] = 0;
        self.last_hit_by[side] = None;
        let other = &mut self.mons[opposite(side)];
        other.status2 &= !((1 << 26) | (1 << (16 + side)) | (0b111 << 13)); // ESCAPE_PREVENTION, INFATUATED_WITH, WRAPPED
        if self.sure_hit_by[opposite(side)] == Some(side) {
            other.status3 &= !(0b11 << 3);
            self.sure_hit_by[opposite(side)] = None;
        }
        self.wrapped_move[opposite(side)] = None;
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
        self.acting[side] = false;
        self.last_resulting_move[side] = None;
        // E-1b: a SUBSTITUTE and a PERISH SONG count leave with the Pokemon (BATON PASS keeps them: enter_passing).
        (self.substitute_hp[side], self.perish_timer[side]) = (0, 0);
        self.last_taken[side] = None;
        self.roost_types[side] = None;
        self.mons[side].status2 &= !(1 << 24);
        self.mons[side].status3 &= !(1 << 5);
        self.locked_move[side] = None;
        self.protected[side] = false;
        (self.spiky[side], self.aqua_ring[side], self.laser_focus[side]) = (false, false, 0);
        self.magnet_rise[side] = 0;
        self.endured[side] = false;
        self.physical_dmg[side] = 0;
        self.special_dmg[side] = 0;
        (self.move_this_result[side], self.move_last_result[side]) = (None, None);
        (self.smacked_down[side], self.autotomized[side]) = (false, 0);
        (self.used_moves[side], self.throat_chop[side]) = (0, 0);
        self.ate_berry[side] = false; // set_active gives the party slot's own record back
        (self.hurt_this_turn[side], self.round_boosted[side]) = (false, false);
        self.hits_taken[side].clear();
        self.hit_by_this_turn[side] = [false; 4];
        self.cancel_action[side] = false;
        for victim in &mut self.hit_by_this_turn {
            victim[side] = false;
        }
    }
    /// WS-13: a Pokemon sent in with its line (SWITCHINMON's "Go! X!", or "X sent out Y!"). FireRed prints the line, then
    /// runs switchinanim (battle_scripts_1.s 2868-2870, 2879-2881, 3072-3074); every send-in of the game says its line
    /// through this one function, so the newcomer's ball and cry never come before the words.
    pub fn send_in_saying(&mut self, data: &Data, side: usize, mon: Mon, line: String, id: &str) -> Result<(), String> {
        self.say(line, Some(id));
        self.send_in(data, side, mon)
    }
    /// `send_in_saying` for a switch by choice (`switch_in`).
    pub fn switch_in_saying(&mut self, data: &Data, side: usize, mon: Mon, line: String, id: &str) -> Result<(), String> {
        self.say(line, Some(id));
        self.switch_in(data, side, mon)
    }
    /// A switch by choice in the middle of a turn: `send_in`, with isFirstTurn one higher. FireRed sets it to 2 at
    /// every send-in and counts it down at the end of the turn (TurnValuesCleanUp in BattleTurnPassed, after the
    /// fainted ones are replaced, and once before turn 1). Today's turn code (shared with today's rules) counts it
    /// down as the next turn starts instead (clear_flinches), which for a lead and for a Pokémon sent in between
    /// turns gives the same values. A switch by choice comes before that countdown, so it starts at 3 here to read
    /// what FireRed reads: 2 at the end of the turn it came in (no SPEED BOOST), 1 through its first turn of its
    /// own (FAKE OUT works), 0 after. M4 note 20: the countdown moves to the turn's end when the turn code is
    /// rebuilt, and this goes back to `send_in`.
    pub fn switch_in(&mut self, data: &Data, side: usize, mon: Mon) -> Result<(), String> {
        self.send_in(data, side, mon)?;
        self.first_turn[side] = 3;
        Ok(())
    }
    /// Cmd_switchoutabilities (battle_script_commands.c 9196-9212) for the Pokémon leaving by choice or by
    /// BATTLE STYLE SHIFT (BattleScript_DoSwitchOut 3063, BattleScript_FaintedMonTryChoose 2860; not one that
    /// fainted): NATURAL CURE clears its status, silently. Only on the new engine (the switch on and the battle
    /// its, D-222); today's rules are not patched (D-221). Call it before the leaving Pokémon is written back.
    pub fn switch_out_abilities(&mut self, side: usize) {
        let engine = crate::engine::active().is_some();
        // A CASTFORM leaving is its own again (the party's Pokemon is loaded fresh: NORMAL, no look).
        let m = &mut self.mons[side];
        crate::fr_forms::castform::reset(&mut m.types, &mut m.castform);
        if engine && self.mons[side].ability == 30 {
            self.mons[side].status = 0;
        }
    }
    /// Cmd_datahpupdate's record of a hit (battle_script_commands.c 1824-1853): the HP it took from `side`, dealt
    /// by `by`, as physical or special.
    pub fn record_hit(&mut self, side: usize, by: usize, dealt: u16, physical: bool) {
        self.hits_taken[side].push((by, dealt));
        if dealt != 0 {
            self.hit_by_this_turn[side][by] = true;
        }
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
        self.ai_view_for(1, 0)
    }
    /// `ai_view` for the battler `user` deciding against `target` (D-6, B-11): every per-battler value is read at its own
    /// battler, every per-side one at the battler's side. A single battle's (1, 0) is the old view, field for field.
    /// In a double the party counts leave out BOTH of a side's battlers on the field (Cmd_count_alive_pokemon,
    /// battle_ai_script_commands.c 1099-1120: `battlerOnField1` and `battlerOnField2`), and the party's statuses are the
    /// whole party's, the battlers' own current ones in their slots (Cmd_if_status_in_party, 1284-1334 reads gEnemyParty or
    /// gPlayerParty by the argument alone: the trainer's for AI_USER, the player's otherwise).
    pub fn ai_view_for(&self, user: usize, target: usize) -> AiView {
        let all = crate::engine::active();
        let sides = [side_of(user), side_of(target)];
        let ends = [user, target];
        AiView {
            double: self.double,
            recorded_ability: self.ability_record,
            side_status: sides.map(|side| {
                u32::from(self.reflect_turns[side] != 0)
                    | u32::from(self.light_screen_turns[side] != 0) << 1
                    | u32::from(self.safeguard_turns[side] != 0) << 5
                    | u32::from(self.mist_turns[side] != 0) << 8
            }),
            turn: self.turn,
            user_limited: std::array::from_fn(|i| i < self.mons[user].moves.len() && self.is_limited(user, i)),
            foe_grounded: crate::engine::is_grounded(self, target),
            disabled: ends.map(|b| self.disabled_move[b].is_some()),
            encored: ends.map(|b| self.encored_move[b].is_some()),
            alive_others: sides.map(|side| {
                if self.double {
                    self.reserve(side).len() as u8
                } else {
                    self.party_others[side].iter().filter(|(hp, _)| *hp != 0).count() as u8
                }
            }),
            party_status: sides.map(|side| {
                let mut all = [u32::MAX; 6];
                let standing: Vec<(u16, u32)> = if self.double {
                    (0..self.party_order[side].len().min(6))
                        .map(|i| match self.battlers().find(|&b| side_of(b) == side && self.party_active[b] == i) {
                            Some(b) => (self.mons[b].hp, self.mons[b].status),
                            None => (self.party_order[side][i].hp, self.party_order[side][i].status),
                        })
                        .collect()
                } else {
                    std::iter::once((self.mons[side].hp, self.mons[side].status)).chain(self.party_others[side].iter().copied()).collect()
                };
                for (slot, (hp, status)) in standing.into_iter().take(6).enumerate() {
                    if hp != 0 {
                        all[slot] = status;
                    }
                }
                all
            }),
            target_abilities: all.map_or([0, 0], |all| crate::engine::kind_abilities(all, &self.mons[target])),
            weather: self.weather,
            damage_weather: if all.is_some() && crate::engine::weather_has_effect2(self) { self.weather } else { 0 },
            speed_weather: if all.is_some() && crate::engine::weather_has_effect(self) { self.weather } else { 0 },
            modern_status: self.modern_status,
            random_turn: self.random_turn,
            tailwind: ends.map(|b| self.tailwind_turns[side_of(b)] != 0),
            trick_room: self.trick_room_turns != 0,
            magic_room: self.magic_room_turns != 0,
            protect_uses: ends.map(|b| self.protect_uses[b]),
            first_turn: ends.map(|b| self.first_turn[b]),
            stockpile: ends.map(|b| self.stockpile[b]),
            taunted: ends.map(|b| self.taunt_timer[b] != 0),
            hold_effect: ends.map(|b| {
                all.filter(|_| self.magic_room_turns == 0).and_then(|all| crate::engine::mon_held(all, &self.mons[b])).map_or_else(|| "HOLD_EFFECT_NONE".to_string(), |h| h.effect)
            }),
            used_item: ends.map(|b| self.used_held_item[b].clone().unwrap_or_else(|| "ITEM_NONE".to_string())),
        }
    }
    /// The trainer's two battlers decide in a double battle (D-6, B-11): battler 1, then battler 3, each as FireRed's
    /// OpponentHandleChooseMove does (battle_controller_opponent.c 1367-1397), answered as the `DoubleAction`s
    /// `play_double` takes (index 0 the foe on the left, 1 the one on the right). A place with nobody in it does nothing
    /// and draws nothing. A battler held to a move (a locked one, ENCORE) or with none to use is never asked
    /// (battle_main.c 3155-3160; the controller runs only when a choice is made), so it gets `slot` 0 and a target the turn
    /// draws as GetMoveTarget does; `play_double` swaps in the real move. Otherwise, in the source's order of draws:
    /// - BattleAI_SetupAIData (battle_ai_script_commands.c 302-324): one `simulatedRNG` draw for each of the four moves, then
    ///   ONE target for the whole decision, `Random() & BIT_FLANK` (the player's left, 0, or right, 2), the other one when
    ///   that place is absent (gAbsentBattlerFlags). A single battle has no such draw (326-330).
    /// - The four moves are scored against that target with `choose_in`'s scripts (the decision's `AiView` reads the user
    ///   and that target); the best score's ties are broken by one more draw, `Random() % numOfBestMoves` (408).
    /// - Then the aim (1376-1384): a USER or USER_OR_SELECTED move at the battler itself; a BOTH move at the player's left,
    ///   the right when the left is absent; any other move at the target the draw gave.
    pub fn foe_double_choices(&mut self, data: &Data) -> Result<[DoubleAction; 2], String> {
        self.last_ai = None;
        self.foe_picks = [None; 4];
        let left = self.foe_double_choice(data, 1)?;
        let right = self.foe_double_choice(data, 3)?;
        Ok([left, right])
    }
    /// One foe battler's decision (`foe_double_choices`): battler 1 or 3.
    pub fn foe_double_choice(&mut self, data: &Data, b: usize) -> Result<DoubleAction, String> {
        if !self.double || !matches!(b, 1 | 3) {
            return Err("foe_double_choice is for a foe battler (1 or 3) of a double battle (Battle::from_double)".into());
        }
        let all = engine_data()?;
        if self.absent[b] || self.mons[b].hp == 0 {
            return Ok(DoubleAction::Nothing);
        }
        // HandleTurnActionSelectionState (battle_main.c 3109-3135): a multi-turn move or a recharge is the action with no question asked; else
        // OpponentHandleChooseAction asks AI_TrySwitchOrUseItem (battle_controller_opponent.c 1337-1342), before any move is chosen (and
        // before a battler with nothing usable or ENCOREd is given its move).
        if self.locked_slot(b).is_some() {
            return Ok(DoubleAction::Move { slot: 0, target: None });
        }
        self.foe_picks[b] = None;
        if !TELLING.with(std::cell::Cell::get) {
            if let Some(action) = crate::foe_ai::try_switch_or_use_item(self, all, b)? {
                return Ok(action);
            }
        }
        if self.no_usable_move(b) || self.encore_slot(b).is_some() {
            return Ok(DoubleAction::Move { slot: 0, target: None });
        }
        let views = [self.ai_view_for(b, 0), self.ai_view_for(b, 2)];
        let (mons, absent) = (&self.mons, self.absent);
        let mut aimed = 0;
        let ai = choose_picking(data, &mons[b], &mut self.rng, self.split, |rng| {
            // gBattlerTarget = (Random() & BIT_FLANK), flipped when that place is absent (battle_ai_script_commands.c 317-324).
            aimed = usize::from(rng.next() & 2);
            if absent[aimed] {
                aimed ^= 2;
            }
            (&mons[aimed], views[aimed / 2].clone())
        })?;
        let slot = ai.slot;
        let kind = all.moves.get(&self.mons[b].moves[slot]).map(|m| m.target.as_str()).unwrap_or_default();
        let target = match kind {
            "MOVE_TARGET_USER" | "MOVE_TARGET_USER_OR_SELECTED" => b,
            "MOVE_TARGET_BOTH" => if self.absent[0] { 2 } else { 0 },
            _ => aimed,
        };
        self.last_ai = Some(ai);
        Ok(DoubleAction::Move { slot, target: Some(target) })
    }
    fn foe_choice(&mut self, data: &Data) -> Result<usize, String> {
        if let Some(slot) = self.script_foe.filter(|s| *s < self.mons[1].moves.len()) {
            self.last_ai = None;
            return Ok(slot);
        }
        // A trainer's Pokemon chooses by FireRed's decision scripts; while a comparison case is told (MA-0), the case
        // names the choice for a trainer too ("foe_slot"), as the simulator's battles have no decision scripts.
        if !self.is_wild && !TELLING.with(std::cell::Cell::get) && self.smart_ai.smart_trainers {
            let view = self.ai_view();
            let slot = choose_smart(data, &self.mons[1], &self.mons[0], &mut self.rng, self.split, view, self.smart_ai.level)?;
            self.last_ai = None;
            return Ok(slot);
        }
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
        // TA-9: an event Pokemon (a legendary, a static or roaming one) thinks like a seasoned trainer under TRAINERS: SMART.
        if self.is_wild && (self.legendary || self.roamer) && self.smart_ai.smart_trainers && !TELLING.with(std::cell::Cell::get) {
            let view = self.ai_view();
            return choose_smart(data, &self.mons[1], &self.mons[0], &mut self.rng, self.split, view, crate::ai_smart::Level::Seasoned);
        }
        if self.is_wild && self.smart_ai.sensible_wild && !TELLING.with(std::cell::Cell::get) {
            let view = self.ai_view();
            return choose_sensible(data, &self.mons[1], &self.mons[0], &mut self.rng, self.split, view);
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
        self.is_disabled(side, i) || self.is_tormented_out(side, i) || self.is_taunted_out(side, i) || self.is_encored_out(side, i) || self.is_gravity_out(side, i)
            || self.is_imprisoned(side, i) || self.is_choiced_out(side, i) || self.is_rules_out(side, i) || self.is_belch_or_chop_out(side, i)
    }
    /// BELCH before a berry is eaten (moves.ts belch onDisableMove) and a sound move under THROAT CHOP (its condition's onDisableMove).
    pub(crate) fn is_belch_or_chop_out(&self, side: usize, i: usize) -> bool {
        let Some(id) = self.mons[side].moves.get(i) else { return false };
        (id == "MOVE_BELCH" && !self.ate_berry[side])
            || (self.throat_chop[side] != 0 && crate::engine::active().is_some_and(|all| crate::engine::throat_chop_stops(all, id)))
    }
    /// MW-1 (MA-W): an added move the engine does not claim under this battle's rules (with MODERN BATTLES off, every
    /// added move) stays in its slot with its PP and cannot be chosen.
    pub(crate) fn is_rules_out(&self, side: usize, i: usize) -> bool {
        self.mons[side].moves.get(i).is_some_and(|m| {
            crate::added_moves::is_added(m) && !crate::engine::active().is_some_and(|all| crate::engine::claims(all, m, self.split))
        })
    }
    /// CHOICE BAND in CheckMoveLimitations (battle_util.c 397-399) and TrySetCantSelectMoveBattleScript (345-351): while
    /// its holder (it still holds one) is held to a move, every other move. MOVE_UNAVAILABLE is never stored here.
    /// A battler's speed for the order of the actions: `order_speed` with the field's TRICK ROOM (`s` is strike_speed's, its side's TAILWIND in it).
    pub(crate) fn action_speed(&self, s: u32) -> u32 {
        order_speed(s, self.trick_room_turns != 0)
    }
    /// The battler's side has TAILWIND (strike_speed's `tailwind`).
    pub(crate) fn tailwind_on(&self, side: usize) -> bool {
        self.tailwind_turns[side_of(side)] != 0
    }
    pub(crate) fn is_choiced_out(&self, side: usize, i: usize) -> bool {
        self.magic_room_turns == 0 // MAGIC ROOM: held items have no effect
            && self.choiced_move[side].as_ref().is_some_and(|c| self.mons[side].moves.get(i) != Some(c))
            && crate::engine::active()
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
    /// Whether GRAVITY keeps slot `i` of `side` from use: a move Showdown flags `gravity` (moves.ts: BOUNCE, FLY, FLYING PRESS, HIGH JUMP KICK,
    /// JUMP KICK, MAGNET RISE, SKY DROP, SPLASH, TELEKINESIS) while its turns run.
    fn is_gravity_out(&self, side: usize, i: usize) -> bool {
        self.gravity_turns != 0 && self.mons[side].moves.get(i).is_some_and(|m| crate::engine::GRAVITY_BANNED.contains(&m.as_str()))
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
        self.battlers().any(|other| {
            side_of(other) != side_of(side)
                && self.mons[other].status3 & STATUS3_IMPRISONED_OTHERS != 0
                && self.mons[side].moves.get(i).is_some_and(|m| m != STRUGGLE && self.mons[other].moves.contains(m))
        })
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
    /// CancelMultiTurnMoves: no more locked move, rampage, uproar or bide.
    fn cancel_multi_turn(&mut self, side: usize) {
        self.rollout_timer[side] = 0;
        self.fury_cutter[side] = 0;
        self.mons[side].status2 &= !((1 << 12) | (0b11 << 10) | 0x70 | (0b11 << 8));
        self.mons[side].status3 &= !SEMI_INVULNERABLE;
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
        if let Some(all) = crate::engine::active() {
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
    ///
    /// It waits for the replacement of the Pokemon that FAINTED: while either place still holds a fainted Pokemon
    /// nothing is done and the rest stays owed. (BL-3225: a trainer's Pokemon fainted, the player changed Pokemon at
    /// BATTLE STYLE SHIFT's question, and this ran with the fainted foe still in its place: its faint was resolved a
    /// second time and the newcomer was given the experience again.) And it resolves only a faint it causes itself.
    pub fn after_replacement(&mut self, data: &Data) -> Result<(), String> {
        if self.double {
            return Err("a double battle's replacements are not on the engine yet".into());
        }
        if !self.end_turn_owed || self.mons[0].hp == 0 || self.mons[1].hp == 0 {
            return Ok(());
        }
        self.end_turn_owed = false;
        // An engine error is the caller's to show (#92 read): never swallowed.
        if let Some(all) = crate::engine::active() {
            crate::engine::turn_end_wishes(self, all)?;
            if self.mons[0].hp == 0 {
                self.resolve_faint(data, 1);
            } else if self.mons[1].hp == 0 {
                self.resolve_faint(data, 0);
            }
        }
        Ok(())
    }
    /// Both down in one move: the first's faint, then the other's (FireRed's tryfaintmon order); DREW is a loss.
    fn resolve_both_down(&mut self, _data: &Data, first: usize) {
        let lines = [self.fainted_line(first), self.fainted_line(opposite(first))];
        for (i, line) in lines.into_iter().enumerate() {
            self.show_faint(first ^ i);
            self.say(line, Some("STRINGID_TARGETFAINTED"));
        }
        self.winner = Some(1);
    }

    /// WS-10: says a line of the battle by FireRed's own name for it: its STRINGID (gBattleStringsTable, or the
    /// code-built ids such as STRINGID_SWITCHINMON), or for a battle line outside that table its string's own label
    /// (gText_InflictingDamageIsKey in battle_controller_oak_old_man.c), so it carries its own sounds and marks; None
    /// only for a line FireRed has no string for. A test lists the lines said without one.
    pub fn say(&mut self, text: impl Into<String>, id: Option<&str>) {
        self.log.push(text.into()); // battle-line-source
        self.note_line(id);
    }
    /// Says lines in order, each with its own id (`say`).
    pub fn say_all(&mut self, lines: impl IntoIterator<Item = (String, Option<&'static str>)>) {
        for (text, id) in lines {
            self.say(text, id);
        }
    }
    /// Adds a line of the log to the events, in its place: the lines said since the last event first (no string id),
    /// then the last one with FireRed's string id when it has one.
    pub fn note_line(&mut self, id: Option<&str>) {
        let from = self.events_synced.min(self.log.len());
        let last = self.log.len();
        for (i, text) in self.log.iter().enumerate().skip(from) {
            let id = if i + 1 == last { id.map(str::to_owned) } else { None };
            self.events.push(crate::show::ShowEvent::Line { text: text.clone(), id });
        }
        self.events_synced = self.log.len();
    }
    /// A show command ran: the lines said before it first, then its event.
    pub fn show(&mut self, event: crate::show::ShowEvent) {
        let kind = weather_kind(self.weather);
        if kind != self.shown_weather {
            self.shown_weather = kind;
            self.events.push(crate::show::ShowEvent::WeatherChanged { kind });
        }
        self.note_line(None);
        self.sync_away();
        self.events.push(event);
    }
    /// Says, as an event, each change of a side's semi-invulnerable state (the engine's own: a charge turn sets it, the release clears it,
    /// and a cancelled release (full paralysis, sleep, a flinch, confusion: `cancel_multi_turn`) clears it with nothing else said), so the
    /// show shows the Pokemon again exactly when the engine says it is back.
    pub fn sync_away(&mut self) {
        for side in 0..self.mons.len().min(4) {
            let now = self.mons[side].status3 & SEMI_INVULNERABLE != 0;
            if now != self.away[side] {
                self.away[side] = now;
                self.events.push(crate::show::ShowEvent::AwayChanged { side: side as u8, away: now });
            }
        }
    }
    /// How many entries `show_events` has.
    pub fn show_len(&self) -> usize {
        self.events.len() + self.log.len().saturating_sub(self.events_synced.min(self.log.len()))
    }
    /// The turn's events with every line of the log in its place (lines said after the last event come last).
    pub fn show_events(&self) -> Vec<crate::show::ShowEvent> {
        let mut out = self.events.clone();
        for text in self.log.iter().skip(self.events_synced.min(self.log.len())) {
            out.push(crate::show::ShowEvent::Line { text: text.clone(), id: None });
        }
        out
    }
    /// switchinanim's event for the Pokemon on `side` now.
    pub fn switch_in_event(&self, side: usize) -> ShowEvent {
        let m = &self.mons[side];
        ShowEvent::SwitchInAnim { side: side as u8, name: m.name.clone(), species: m.species.clone(), level: m.level, hp: m.hp, max: m.stats[0], status: m.status, ball: m.poke_ball, form: m.form_key() }
    }
    /// tryfaintmon's faint (BattleScript_FaintTarget): the cry, then the faint animation, then the line.
    fn show_faint(&mut self, side: usize) {
        self.note_faint(side);
        self.show(ShowEvent::PlayFaintCry { side: side as u8 });
        self.show(ShowEvent::FaintAnimation { side: side as u8 });
    }
    /// The log starts afresh: its events go with it.
    pub fn clear_show(&mut self) {
        self.events.clear();
        self.events_synced = 0;
    }
    /// FireRed's B_ATK_NAME_WITH_PREFIX / B_DEF_NAME_WITH_PREFIX: the player's Pokémon by its name, the other side's
    /// with "Wild " or "Foe " before it (battle_message.c's prefixes), in capitals as the game's buffers hold them.
    pub fn name_with_prefix(&self, side: usize) -> String {
        let n = self.mons[side].name.to_uppercase();
        if side_of(side) == 0 { n } else if self.is_wild { format!("Wild {n}") } else { format!("Foe {n}") }
    }
    /// sText_AttackerFainted / sText_TargetFainted (battle_message.c 71-72): "{name}\nfainted!".
    pub fn fainted_line(&self, side: usize) -> String {
        format!("{}\nfainted!", self.name_with_prefix(side))
    }
    pub(crate) fn resolve_faint(&mut self, data: &Data, winner: usize) {
        let fainted = opposite(winner);
        self.winner = Some(winner);
        self.show_faint(fainted);
        let line = self.fainted_line(fainted);
        // FireRed says ATTACKERFAINTED when its script faints the attacker (BattleScript_FaintAttacker: recoil, a move
        // that faints its user) and TARGETFAINTED otherwise. This path does not know which; where the line comes from
        // the engine's script, the engine says it with the script's own id, never a guess.
        self.say(line, Some("STRINGID_TARGETFAINTED"));
        if winner != 0 {
            return;
        }
        self.award_exp(data);
    }
    /// BL-3271: under MODERN a wild Pokémon that is caught gives the experience defeating it would (Generation 6 on: the
    /// catch counts as a defeat for the experience), after "Gotcha!"; FireRed's own catch (the CATCH FORMULA row off) gives
    /// none, as pokefirered's BattleScript_SuccessBallThrow has no getexp. Nothing for a trainer's Pokémon or a lesson.
    pub fn give_catch_exp(&mut self, data: &Data) {
        if self.caught && self.modern_catch && self.is_wild {
            self.award_exp(data);
        }
    }
    /// Cmd_getexp for the player's Pokémon against the foe on the field: the yield, the lines and the bar's fills, in order.
    fn award_exp(&mut self, data: &Data) {
        if self.no_exp {
            return;
        }
        // Cmd_getexp: the yield split evenly between the participants still standing, at least 1 each, then the held items'
        // and the trainer's and a traded Pokemon's x1.5 (engine_items::exp_gained). The field credits the benched participants (D-42).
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
        // SZ-5: a wild Pokemon's size is worth more (1.5 times for S and L, 4 times for XS and XL); a trainer's is always average.
        let base_exp = if self.is_wild { crate::size::exp_for(base_exp, self.mons[1].size) } else { base_exp };
        let standing = self.benched_standing + u32::from(self.mons[0].hp > 0);
        // The held items of Cmd_getexp and MonGainEVs on the new engine's battles (D-275; today's rules are not
        // patched, D-221): EXP SHARE (its holders on the team share half), LUCKY EGG, MACHO BRACE, and the EV caps.
        // The benched participants and holders are the field's (exp_share, exp_share_holder).
        let engine = crate::engine::active();
        let held = engine.and_then(|all| crate::engine::mon_held(all, &self.mons[0])).filter(|h| crate::engine_items::built(Some(h)));
        // Under the EXP. SHARE row ON the item does nothing (ES-4): no holder halves anyone's share.
        let held = held.filter(|h| !(self.team_share && h.effect == "HOLD_EFFECT_EXP_SHARE"));
        let holds_share = self.mons[0].hp > 0 && held.as_ref().is_some_and(|h| h.effect == "HOLD_EFFECT_EXP_SHARE");
        let via_exp_share = if engine.is_some() && !self.team_share { self.bench_exp_shares + u32::from(holds_share) } else { 0 };
        let (share, share_exp) = crate::engine_items::exp_shares(base_exp, standing, via_exp_share);
        (self.exp_share, self.exp_share_holder, self.exp_items) = (share, share_exp, engine.is_some());
        let traded = self.is_other_trainer(0);
        let gain = crate::engine_items::exp_gained(share, share_exp, true, held.as_ref(), !self.is_wild, traded);
        // A participant that fainted gets nothing.
        if self.mons[0].hp == 0 {
            return;
        }
        let exp_before = self.mons[0].experience;
        let level_before = self.mons[0].level;
        self.mons[0].experience += gain;
        let yields = data.species[rival_idx].ev_yield;
        if engine.is_some() {
            self.mons[0].evs = crate::engine_items::gain_evs(self.mons[0].evs, yields, held.as_ref(), self.mons[0].pokerus, crate::engine_items::ev_stat_limit(self.modern_details));
        } else {
            for i in 0..6 {
                self.mons[0].evs[i] += yields[i] * crate::pokerus::ev_multiplier(self.mons[0].pokerus);
            }
        }
        let p_name = self.mons[0].name.to_uppercase();
        self.say(gained_exp_line(&p_name, gain, traded), Some("STRINGID_PKMNGAINEDEXP"));
        // WS-7: the bar fills, a level at a time (Task_GiveExpWithExpBar), each level gained ending a fill.
        let table = data.growth_tables.get(data.species[player_idx].growth).unwrap_or(&data.experience).clone();
        let mut levels = self.mons[0].gain_level_stats(data, player_idx).into_iter();
        for (from, to, max, level_up) in crate::show::exp_fills(&table, level_before, exp_before, self.mons[0].experience) {
            if !level_up {
                self.show(ShowEvent::ExpBar { side: 0, from, to, max, level_up, stats: None });
                continue;
            }
            let Some((level, hp, max_hp, stats_before, stats_after)) = levels.next() else {
                let now = (self.mons[0].hp, self.mons[0].stats[0]);
                self.show(ShowEvent::ExpBar { side: 0, from, to, max, level_up, stats: Some(now) });
                break;
            };
            self.show(ShowEvent::ExpBar { side: 0, from, to, max, level_up, stats: Some((hp, max_hp)) });
            // BattleScript_LevelUp: the level-up fanfare, then the line.
            self.show(ShowEvent::Fanfare { song: "MUS_LEVEL_UP".into() });
            self.say(grew_line(&p_name, level), Some("STRINGID_PKMNGREWTOLV"));
            // BattleScript_LevelUp's drawlvlupbox: the window of the gains, then of the new stats.
            self.show(ShowEvent::LevelUpStats { side: 0, before: stats_before, after: stats_after });
        }
    }
    /// The end of the turn (engine::end_of_turn, in FireRed's order); then the faints, the first in that order resolved
    /// (M4 note 10 for both at once). An engine error stops the battle with its name (E-1d: nothing falls back).
    fn end_turn_status_damage(&mut self, data: &Data) -> Result<(), String> {
        crate::engine::end_of_turn(self, engine_data()?)?;
        if self.mons[0].hp == 0 {
            self.resolve_faint(data, 1);
        } else if self.mons[1].hp == 0 {
            self.resolve_faint(data, 0);
        }
        Ok(())
    }
    /// The foe decides its move for the turn now, before a switch the player has chosen is played: a trainer's
    /// Pokemon by FireRed's decision scripts against the Pokemon that is still in, a wild one by its draw. Nothing
    /// when the turn gives it no choice (a locked move, no usable move, ENCORE), which `enemy_turn` finds itself.
    /// AI_Roaming (battle_ai_scripts.s 3226-3240, F-77): the roamer's choice every turn is to flee, and its flight always works; it
    /// does not only when it is wrapped or held (STATUS2_WRAPPED, ESCAPE_PREVENTION), or the player's Pokemon has SHADOW TAG, or ARENA
    /// TRAP (which a LEVITATE or flying roamer is clear of). Sets the battle's end as the player's RUN does (`fled`, winner 2), which
    /// never retires the roamer (RM-7). Returns whether it fled.
    pub fn roamer_flees(&mut self) -> bool {
        if !self.roamer || self.winner.is_some() || self.mons[0].hp == 0 || self.mons[1].hp == 0 || self.roamer_trapped() {
            return false;
        }
        self.fled = true;
        self.winner = Some(2);
        let line = format!("Wild {} fled!", self.mons[1].name.to_uppercase());
        self.say(line, Some("STRINGID_WILDPKMNFLED")); // sText_WildPkmnFled
        true
    }
    /// Whether AI_Roaming's three checks keep the roamer from fleeing.
    pub fn roamer_trapped(&self) -> bool {
        let (me, foe) = (&self.mons[1], &self.mons[0]);
        let held = me.status2 & ((1 << 26) | (0b111 << 13)) != 0;
        let shadow_tag = crate::engine::shadow_tag_holds(self.modern_abilities, foe, me);
        let arena_trap = foe.ability == 71 && crate::engine::arena_trap_catches(self, 1);
        held || shadow_tag || arena_trap
    }
    pub fn foe_decides(&mut self, data: &Data) -> Result<(), String> {
        self.foe_decided = None;
        if self.winner.is_some() || self.mons[0].hp == 0 || self.mons[1].hp == 0 {
            return Ok(());
        }
        if self.locked_slot(1).is_none() && !self.no_usable_move(1) && self.encore_slot(1).is_none() {
            self.foe_decided = Some(self.foe_choice(data)?);
        }
        Ok(())
    }
    pub fn enemy_turn(&mut self, data: &Data) -> Result<(), String> {
        let out = self.enemy_turn_with(data);
        self.drop_struggle();
        out
    }
    fn enemy_turn_with(&mut self, data: &Data) -> Result<(), String> {
        // A move decided before the player's switch belongs to THIS foe turn alone: taken here, before any way out,
        // so a turn that does not happen (the newcomer fainted as it came in) leaves nothing for a later one.
        let decided = self.foe_decided.take();
        if self.winner.is_some() || self.mons[0].hp == 0 || self.mons[1].hp == 0 {
            return Ok(());
        }
        // RM-6 (AI_Roaming): after a ball, an item or a switch of the player's, the roamer runs instead of moving.
        if self.roamer_flees() {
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
                // A move decided before the player's switch (`foe_decides`) is the one it makes.
                None => match decided.filter(|s| *s < self.mons[1].moves.len()) {
                    Some(slot) => slot,
                    None => self.foe_choice(data)?,
                },
            },
        };
        self.foe_decided = None;
        self.turn = (self.turn + 1).min(255);
        self.clear_flinches();
        let id = self.mons[1].moves[slot].clone();
        self.chosen_move = [None, Some(id.clone()), None, None];
        crate::engine::turn_starts(self)?;
        // MG-4, MG-13e: the other side's Mega Evolution comes first in a turn the player spent on a switch or an item too.
        self.mega_step(data)?;
        // E-1d (D-370): every move is the engine's, which checks what stops a Pokémon before its move itself
        // (attackcanceler, AtkCanceller_UnableToUseMove). A move it does not claim is an error, never another rule.
        let all = engine_data()?;
        if crate::engine::claims(all, &id, self.split) {
            crate::engine::run_move_or_fail(self, all, 1, slot, false, None)?;
        } else {
            crate::engine::move_failed(self, 1, slot, None, &format!("{id} is not on the battle engine yet"));
        }
        if self.mons[0].hp == 0 || self.mons[1].hp == 0 {
            self.resolve_turn_faints(data, 1)?;
        } else {
            self.end_turn_status_damage(data)?;
        }
        return Ok(());
    
    }
    /// A double battle starts (BATTLE_TYPE_DOUBLE; SetBattlePartyIds, battle_controllers.c 290-352): each side's first two
    /// able party members in party order, the first as the left battler (0 the player's, 1 the foe's) and the second as the
    /// right one (2 and 3). `from_matchup`'s build, with two more battlers. A side with fewer than two able Pokemon is an
    /// error here: the script refuses the battle before (GetMonsStateToDoubles), and every double trainer has two.
    pub fn from_double(data: &Data, player_party: Vec<Mon>, foe_party: Vec<Mon>, seed: u32) -> Result<Self, String> {
        let first_two = |party: &[Mon], whose: &str| -> Result<(usize, usize), String> {
            let mut able = party.iter().enumerate().filter(|(_, m)| m.hp != 0).map(|(i, _)| i);
            match (able.next(), able.next()) {
                (Some(left), Some(right)) => Ok((left, right)),
                _ => Err(format!("a double battle needs two able Pokemon on {whose} side")),
            }
        };
        let (p0, p2) = first_two(&player_party[..], "the player's")?;
        let (f1, f3) = first_two(&foe_party[..], "the foe's")?;
        let mut b = Self::from_matchup(data, player_party[p0].clone(), foe_party[f1].clone(), seed);
        b.mons.push(player_party[p2].clone());
        b.mons.push(foe_party[f3].clone());
        b.came_in[2] = Some(player_party[p2].clone());
        b.came_in[3] = Some(foe_party[f3].clone());
        b.double = true;
        b.log.clear();
        b.party_active = [p0, f1, p2, f3];
        b.party_order = [player_party, foe_party];
        // ResetSentPokesToOpponentValue (battle_util.c 239-252, from TryDoEventsBeforeFirstTurn, battle_main.c 2913): each foe
        // place starts with both of the player's battlers out against it.
        let bits = (1u8 << p0) | (1u8 << p2);
        b.sent_to = [bits; 2];
        Ok(b)
    }
    /// The party slots of `side` that can still come in: standing, and not one of the side's battlers on the field (the
    /// party's entry of one on the field is stale). A double battle only.
    pub fn reserve(&self, side: usize) -> Vec<usize> {
        let on_field = |i: usize| self.battlers().any(|b| side_of(b) == side && self.party_active[b] == i);
        self.party_order[side].iter().enumerate().filter(|(i, m)| m.hp != 0 && !on_field(*i)).map(|(i, _)| i).collect()
    }
    /// The side has lost (checkteamslost): both of its places empty and nobody left to fill one (B-8). A double battle only.
    fn side_lost(&self, side: usize) -> bool {
        self.battlers().filter(|&b| side_of(b) == side).all(|b| self.mons[b].hp == 0) && self.reserve(side).is_empty()
    }
    /// HandleFaintedMonActions (battle_util.c 1144-1222), which HandleAction_TryFinish (battle_main.c 4433-4440, B_ACTION_TRY_FINISH
    /// from Cmd_end and Cmd_end2, battle_script_commands.c 3802-3808) runs after EVERY action, and BattleTurnPassed (battle_main.c
    /// 2965) after the turn's end effects. In its order:
    /// - cases 1 and 2 (1159-1181): every fainted foe place whose experience is not given yet owes it (BattleScript_GiveExp, getexp
    ///   with that place's gSentPokesToOpponent flank, Cmd_getexp battle_script_commands.c 3118-3210), then that flank's record is
    ///   reset to the player's battlers still in (OpponentSwitchInResetSentPokesToOpponentValue, battle_util.c 254-270). The
    ///   experience is the field's (`exp_owed`); with `exp_stops` the turn stops here so its lines come first;
    /// - cases 4 and 5 (1183-1204), for each fainted place (BattleScript_HandleFaintedMon, battle_scripts_1.s 2824): checkteamslost, then
    ///   Cmd_openpartyscreen: nobody left for the place and it is absent from that moment on (battle_script_commands.c 4647-4870), so a
    ///   later action of the same turn aimed at it goes to the other foe (battle_main.c 4028-4110); someone left and a replacement
    ///   comes in at once, which the caller supplies (`replace_double`: the player's choice D-7, the foe's D-6): until then the turn
    ///   stops here with `replacement_owed` naming the places, as a named error;
    /// - case 6 (1206-1215), once a replacement has come in: INTIMIDATE1, TRACE, ItemBattleEffects(ITEMEFFECT_NORMAL) and FORECAST.
    /// Ok(true): the battle is over.
    fn handle_double_faints(&mut self) -> Result<bool, String> {
        for b in self.battlers() {
            if self.mons[b].hp == 0 && !self.absent[b] && side_of(b) == 1 && self.given_exp & (1 << self.party_active[b]) == 0 {
                self.given_exp |= 1 << self.party_active[b];
                let flank = (b & 2) >> 1;
                self.exp_owed.push(DoubleExp { battler: b, species: self.mons[b].species.clone(), level: self.mons[b].level, sent: self.sent_to[flank] });
                self.reset_sent_to(b);
            }
        }
        if self.exp_stops && !self.exp_owed.is_empty() {
            let owed: Vec<usize> = self.exp_owed.iter().map(|e| e.battler).collect();
            return Err(format!("battlers {owed:?} are owed their experience: the field gives it before the turn goes on (D-7)"));
        }
        for b in self.battlers() {
            if self.mons[b].hp != 0 || self.absent[b] {
                continue;
            }
            if self.settle_double() {
                return Ok(true);
            }
            if self.reserve(side_of(b)).is_empty() {
                self.absent[b] = true;
            } else {
                self.replacement_owed[b] = true;
            }
        }
        let owed: Vec<usize> = self.battlers().filter(|&b| self.replacement_owed[b]).collect();
        if !owed.is_empty() {
            return Err(format!("battlers {owed:?} need a replacement: the turn waits for `replace_double` (D-7)"));
        }
        if self.case6_due {
            self.case6_due = false;
            crate::engine::fainted_actions_case6(self, engine_data()?)?;
        }
        Ok(self.settle_double())
    }
    /// OpponentSwitchInResetSentPokesToOpponentValue (battle_util.c 254-270) for the foe place `battler`: its flank's record
    /// becomes the party slots of the player's battlers that are not absent.
    fn reset_sent_to(&mut self, battler: usize) {
        let mut bits = 0u8;
        for i in [0usize, 2] {
            if i < self.mons.len() && !self.absent[i] {
                bits |= 1 << self.party_active[i];
            }
        }
        self.sent_to[(battler & 2) >> 1] = bits;
    }
    /// A replacement comes in for a place whose Pokemon fainted (BattleScript_FaintedMonSendOutNew, battle_scripts_1.s 2866-2878):
    /// the party slot `slot` of the battler's side, saying `line` ("Go! X!"), then Cmd_switchindataupdate and Cmd_switchineffects
    /// (spikes, the items; INTIMIDATE and TRACE wait for HandleFaintedMonActions' case 6, which `resume_double` runs once every place
    /// is filled). A double's replacement does not end the battle (battle_scripts_1.s 2876-2877) and is not a faint of its own: one
    /// that falls on SPIKES as it comes in is a faint the turn finds next. Only a place that is owed one (`replacement_owed`)
    /// and a party member that can still come in (`reserve`: standing, not out, so never one out already or one already picked).
    /// The player's side also records it in gSentPokesToOpponent (UpdateSentPokesToOpponentValue, battle_util.c 273-285).
    pub fn replace_double(&mut self, _data: &Data, battler: usize, slot: usize, line: String) -> Result<(), String> {
        if !self.double || !self.replacement_owed.get(battler).copied().unwrap_or(false) {
            return Err(format!("battler {battler} is not owed a replacement"));
        }
        let side = side_of(battler);
        if !self.reserve(side).contains(&slot) {
            return Err(format!("party slot {slot} cannot come in for battler {battler}: it is out, down or not on the side"));
        }
        let mon = self.party_order[side][slot].clone();
        self.replacement_owed[battler] = false;
        // The one that fell goes back to its party place as it is (down), so it is never offered again (`reserve`).
        let out = self.party_active[battler];
        if let Some(place) = self.party_order[side].get_mut(out) {
            *place = self.mons[battler].leaving();
        }
        self.say(line, Some("STRINGID_SWITCHINMON"));
        self.enter(battler, mon);
        self.set_active(battler, slot);
        if side == 0 {
            for i in 1..self.mons.len() {
                self.sent_to[(i & 2) >> 1] |= 1 << slot;
            }
        }
        let event = self.switch_in_event(battler);
        self.show(event);
        if let Some(trace) = self.show_trace.as_mut() {
            trace.push("switchinanim");
        }
        // Cmd_switchineffects (battle_script_commands.c 5014-5018): the newcomer's own action this turn is cancelled
        // (B_ACTION_CANCEL_PARTNER), so a replacement never moves in the turn it came in.
        if let Some(turn) = self.double_turn.as_mut() {
            turn.slots[battler] = None;
        }
        self.acting[battler] = false;
        self.case6_due = true;
        crate::engine::replacement_effects(self, engine_data()?, battler)
    }
    /// A battler whose move is chosen for it, so the player is never asked: a locked move or a recharge (battle_main.c 3118-3124),
    /// ENCORE (3155-3160), no move that can be used (AreAllMovesUnusable, 3125-3134; STRUGGLE).
    pub fn double_auto(&self, battler: usize) -> bool {
        self.locked_slot(battler).is_some() || self.no_usable_move(battler) || self.encore_slot(battler).is_some()
    }
    /// TrySetCantSelectMoveBattleScript (battle_util.c 297-352) for battler `b` choosing slot `slot`: the line FireRed says when
    /// the move cannot be chosen (the last that applies, as the single battle's `play` says it), or None. A move with no PP is
    /// `play_double`'s own refusal.
    pub fn move_refusal(&mut self, b: usize, slot: usize) -> Option<String> {
        let (name, m) = (self.mons[b].name.to_uppercase(), self.mons[b].moves.get(slot)?.trim_start_matches("MOVE_").replace('_', " "));
        let mut refusal = None;
        if self.is_disabled(b, slot) {
            refusal = Some(format!("{name}'s {m} is disabled!"));
        }
        if self.is_tormented_out(b, slot) {
            self.cancel_multi_turn(b);
            refusal = Some(format!("{name} can't use the same move in a row due to the TORMENT!"));
        }
        if self.is_taunted_out(b, slot) {
            refusal = Some(format!("{name} can't use {m} after the TAUNT!"));
        }
        if self.is_rules_out(b, slot) {
            let m = crate::added_moves::name(&self.mons[b].moves[slot]).unwrap_or(m.as_str()).to_string();
            refusal = Some(if self.split { format!("{name} can't use {m} in this battle yet!") } else { format!("{name} can't use {m} without MODERN BATTLES!") });
        }
        if self.is_imprisoned(b, slot) {
            refusal = Some(format!("{name} can't use the sealed {m}!"));
        }
        // GRAVITY (moves.ts 7817-7823 onDisableMove): a move it forbids cannot be chosen, said with its canceller's line.
        if self.is_gravity_out(b, slot) {
            refusal = Some(format!("{name} can't use {m} because of gravity!"));
        }
        if self.is_choiced_out(b, slot) {
            let held = self.choiced_move[b].as_deref().unwrap_or("").trim_start_matches("MOVE_").replace('_', " ");
            refusal = Some(format!("{}'s effect allows only {held} to be used!", self.mons[b].held_item_name.to_uppercase()));
        }
        refusal
    }
    /// HandleInputChooseMove (battle_controller_player.c 441-497) for battler `b` having picked move `slot`: where the move is aimed
    /// and whether the player picks the target. The kind is the move's target (CURSE's is the user's for a Pokemon that is not
    /// a GHOST, 446-454); one with no target to pick (RANDOM, BOTH, DEPENDS, FOES_AND_ALLY, OPPONENTS_FIELD, USER) is aimed at its user
    /// (USER) or the foe on the player's left (the other side's position 0); a move with no PP, or no more than one place besides the
    /// user's in use (CountAliveMonsInBattle(BATTLE_ALIVE_EXCEPT_ACTIVE) counts the places not absent), is aimed at once at
    /// GetDefaultMoveTarget (pokemon.c 2684-2706: the left foe, the right one when that place is absent). Otherwise the player
    /// picks, the cursor starting on the user for a USER_OR_SELECTED move, else the left foe (the right one when that is absent),
    /// the places in sTargetIdentities' order (battle_controller_player.c 171: the player's left, the player's right, the foe's right,
    /// the foe's left), never an absent place, never the user's own unless USER_OR_SELECTED (383-390).
    pub fn aim_for(&self, b: usize, slot: usize) -> Aim {
        let id = self.mons[b].moves.get(slot).cloned().unwrap_or_default();
        let kind = if id == "MOVE_CURSE" {
            if self.mons[b].types.contains(&7) { "MOVE_TARGET_SELECTED".to_string() } else { "MOVE_TARGET_USER".to_string() }
        } else {
            crate::engine::active().and_then(|all| all.moves.get(&id)).map_or_else(|| "MOVE_TARGET_SELECTED".to_string(), |m| m.target.clone())
        };
        // ALLY_OR_SELF: the user or the partner, the cursor starting on the user; with the partner's place absent, the user alone.
        if self.double && ALLY_OR_SELF.contains(&id.as_str()) && self.mons[b].pp[slot] != 0 && !self.absent[b ^ 2] {
            let list: Vec<usize> = [0usize, 2, 3, 1].into_iter().filter(|&i| i < self.mons.len() && (i == b || i == b ^ 2)).collect();
            return Aim::Choose { cursor: b, list };
        }
        let user = kind == "MOVE_TARGET_USER";
        let user_or_selected = kind == "MOVE_TARGET_USER_OR_SELECTED";
        let facing_left = side_of(b) ^ 1;
        let default_foe = if self.absent[facing_left] { facing_left ^ 2 } else { facing_left };
        let mut can_choose = !matches!(
            kind.as_str(),
            "MOVE_TARGET_RANDOM" | "MOVE_TARGET_BOTH" | "MOVE_TARGET_DEPENDS" | "MOVE_TARGET_FOES_AND_ALLY" | "MOVE_TARGET_OPPONENTS_FIELD" | "MOVE_TARGET_USER"
        );
        let mut cursor = if user { b } else { facing_left };
        if self.mons[b].pp.get(slot).copied().unwrap_or(0) == 0 {
            can_choose = false;
        } else if !user && !user_or_selected && self.battlers().filter(|&i| i != b && !self.absent[i]).count() <= 1 {
            cursor = default_foe;
            can_choose = false;
        }
        if !can_choose {
            return Aim::Fixed(cursor);
        }
        let start = if user_or_selected { b } else { default_foe };
        let list: Vec<usize> = [0usize, 2, 3, 1]
            .into_iter()
            .filter(|&i| i < self.mons.len() && !self.absent[i] && (side_of(i) == 1 || i != b || user_or_selected))
            .collect();
        Aim::Choose { cursor: start, list }
    }
    /// The battle's outcome after a faint: a side that has lost ends it, the player winning when only the foe's has (a draw is
    /// a loss, as in a single battle). True when it is over.
    fn settle_double(&mut self) -> bool {
        let lost = [self.side_lost(0), self.side_lost(1)];
        if lost[0] || lost[1] {
            self.winner = Some(usize::from(lost[0]));
        }
        self.winner.is_some()
    }
    /// The faint of every battler that has just gone down and not been said yet (tryfaintmon's cry, animation and line).
    fn report_double_faints(&mut self, reported: &mut [bool; 4]) {
        for b in self.battlers() {
            if self.mons[b].hp == 0 && !reported[b] {
                reported[b] = true;
                self.show_faint(b);
                let line = self.fainted_line(b);
                self.say(line, Some("STRINGID_TARGETFAINTED"));
            }
        }
    }
    /// gBattlerTarget for `actor`'s move in a double battle: GetMoveTarget as the choice made it (battle_util.c 3060-3135;
    /// `chosen` is the target the player or the AI picked, None draws it as GetMoveTarget does) and HandleAction_UseMove's own
    /// change when the one aimed at is absent (battle_main.c 4028-4110): a foe absent goes to the other foe (BIT_FLANK), the
    /// partner absent to the foe facing the user, or its flank. "Absent" is gAbsentBattlerFlags, which the decomp sets only
    /// in Cmd_openpartyscreen (battle_script_commands.c 4647, 4676, 4698, 4719, 4741, 4804, 4820, 4870: no Pokemon left for the
    /// place, run by HandleFaintedMonActions after every action) and clears at 4528 (switchinanim), battle_util.c 1159 and pokemon.c 4269-4276 (a revive); the
    /// battle's start sets it to 0 (battle_main.c 2280). Nothing in HandleAction_UseMove, Cmd_attackcanceler (819-880) or
    /// Cmd_accuracycheck (1003-1090) reads the target's HP, so only absence redirects; but a foe that faints in an action is
    /// handled right after it (`handle_double_faints`), so a place with nobody left is absent before the next action runs.
    /// A FOLLOW ME on the other side draws `actor`'s move: RAGE POWDER's draw (moves.ts 14622-14630 onFoeRedirectTarget) passes over an attacker
    /// that `runStatusImmunity('powder')` (sim/pokemon.ts, outside the in-tree pin) lets off: the typechart's powder immunity (GRASS, while the
    /// newest types are on, MB-7), and the Immunity event's OVERCOAT (abilities.ts 3111, Showdown's number 142) and SAFETY GOGGLES (items.ts 5489),
    /// which MAGIC ROOM turns off as it turns off every held item (ignoringItem, sim/pokemon.ts 903).
    pub(crate) fn drawn_by_follow_me(&self, actor: usize) -> Option<usize> {
        let foes = side_of(actor) ^ 1;
        let t = self.follow_me[foes].filter(|&t| self.mons[t].hp != 0)?;
        let a = &self.mons[actor];
        let powder_immune = (self.modern_types && a.types.contains(&12))
            || (self.modern_abilities && a.ability == 142)
            || (self.magic_room_turns == 0 && a.held_item.as_deref() == Some("ITEM_SAFETY_GOGGLES"));
        (!(self.rage_powder[foes] && powder_immune)).then_some(t)
    }

    /// FOLLOW ME and LIGHTNING ROD (D-5), as HandleAction_UseMove picks the target (battle_main.c 4026-4112): a FOLLOW ME up on the
    /// other side draws a MOVE_TARGET_SELECTED move to its user while that one has HP (4027-4033); with none up, an ELECTRIC move
    /// aimed at another battler (every kind but MOVE_TARGET_USER, 4036-4037) goes to a foe with LIGHTNING ROD (the first in turn order, `order`, other than
    /// the one it was aimed at, 4034-4090) unless the one aimed at has it; a FOLLOW ME whose user has fainted draws nothing and
    /// blocks the LIGHTNING ROD branch too (the timer is still set, 4035). `electric` is the move row's type.
    fn double_target(&mut self, actor: usize, kind: &str, chosen: Option<usize>, id: &str, electric: bool, order: &[usize]) -> Result<usize, String> {
        let count = self.mons.len();
        if ALLY_OR_SELF.contains(&id) {
            return match chosen {
                None => Ok(actor),
                Some(t) if t == actor => Ok(actor),
                Some(t) if t == actor ^ 2 && t < count => Ok(if self.mons[t].hp == 0 || self.absent[t] { actor } else { t }),
                Some(t) => Err(format!("{id}: battler {t} is neither battler {actor} nor its partner")),
            };
        }
        let gone = |s: &Self, t: usize| s.absent[t];
        let foe_or_flank = |s: &Self, t: usize| if gone(s, t) { t ^ 2 } else { t };
        let foes = side_of(actor) ^ 1;
        if kind == "MOVE_TARGET_SELECTED" {
            if let Some(t) = self.drawn_by_follow_me(actor) {
                return Ok(t);
            }
        }
        // gBattleStruct->moveTarget[attacker]: where the choice aimed the move, before HandleAction_UseMove's absent-place change.
        let aimed = match kind {
            "MOVE_TARGET_USER" | "MOVE_TARGET_USER_OR_SELECTED" => return Ok(actor),
            "MOVE_TARGET_SELECTED" => match chosen {
                Some(t) if t < count && t != actor => t,
                Some(t) => return Err(format!("{id}: battler {t} cannot be the target of battler {actor}'s move")),
                None => {
                    // GetMoveTarget (battle_util.c 3066-3085): Random() % gBattlersCount until it is a foe that is not absent; an ELECTRIC
                    // move drawn while a foe has LIGHTNING ROD goes to the flank (targetId ^= BIT_FLANK, the ability recorded, the redirect
                    // marked) unless the drawn foe has it (the function's own count, ABILITYEFFECT_COUNT_OTHER_SIDE).
                    let mut found = None;
                    for _ in 0..256 {
                        let t = usize::from(self.rng.next()) % count;
                        if t != actor && side_of(t) != side_of(actor) && !gone(self, t) {
                            found = Some(t);
                            break;
                        }
                    }
                    let mut t = found.ok_or_else(|| format!("{id}: no target to draw"))?;
                    if electric && self.mons[t].ability != 31 && self.battlers().any(|i| side_of(i) == foes && self.mons[i].ability == 31) {
                        t ^= 2;
                        if side_of(t) == 0 {
                            self.ability_record = self.mons[t].ability;      // RecordAbilityBattle (battle_ai_script_commands.c 481): the player's side only
                        }
                        self.lightning_rod_redirected[t] = true;
                    }
                    t
                }
            },
            // The foe at position (GetBattlerPosition(attacker) & BIT_SIDE) ^ BIT_SIDE (battle_util.c 3088-3094): that is always the
            // LEFT battler of the other side (0 or 1), whichever flank the user stands on (the design's "the foe at the same
            // position" is not what the source computes). A move that hits many (BOTH, FOES_AND_ALLY) starts there too: its script
            // walks on from it (MOVEEND_NEXT_TARGET's flank; Cmd_selectfirstvalidtarget and Cmd_tryexplosion find their own first
            // target, battle_script_commands.c 8532, 6277).
            "MOVE_TARGET_DEPENDS" | "MOVE_TARGET_OPPONENTS_FIELD" | "MOVE_TARGET_BOTH" | "MOVE_TARGET_FOES_AND_ALLY" => foes,
            // Either living foe: one random bit, a set bit the left one (battle_main.c 4083-4098). (No ELECTRIC move has this target
            // kind in FireRed, so the LIGHTNING ROD branch is left out.)
            "MOVE_TARGET_RANDOM" => {
                let flank = if self.rng.next() & 1 != 0 { 0 } else { 2 };
                return Ok(foe_or_flank(self, opposite(actor) & 1 | flank));
            }
            other => return Err(format!("{id}: the target kind {other} is not on the double battle engine")),
        };
        // battle_main.c 4034-4090.
        if self.follow_me[foes].is_none() && electric && self.mons[aimed].ability != 31 {
            let rod = order.iter().copied().find(|&i| side_of(i) != side_of(actor) && i != aimed && self.mons[i].ability == 31);
            if let Some(i) = rod {
                self.lightning_rod_redirected[i] = true;
                return Ok(i);
            }
        }
        match kind {
            "MOVE_TARGET_SELECTED" => Ok(if !gone(self, aimed) {
                aimed
            } else if side_of(aimed) != side_of(actor) {
                aimed ^ 2
            } else if crate::added_moves::is_added(id) {
                // A Showdown move keeps a fainted partner as its target (getTarget, sim/battle.ts 2487-2492): it has no target then, and
                // fails (run_move_at's BattleScript_ModernNoTarget). FireRed's own moves go to the foe as HandleAction_UseMove sends them.
                aimed
            } else {
                foe_or_flank(self, opposite(actor))
            }),
            _ => Ok(foe_or_flank(self, aimed)),
        }
    }
    /// A turn of a double battle (D-3): the four battlers' actions, played in FireRed's order (SetActionsAndBattlersTurnOrder),
    /// each move at its target, the faints said as they happen, the end of the turn for four, and the win test. The foe's two
    /// moves are given (`foe_double_choices`, D-6), the player's two come from the choices (B-2, D-7). A turn that stops at a faint
    /// (an error: `replacement_owed` names the places, or `exp_owed` the experience owed) waits in `double_turn`:
    /// `replace_double` fills each place, then `resume_double` goes on from where it stopped.
    pub fn play_double(&mut self, _data: &Data, actions: [DoubleAction; 4]) -> Result<(), String> {
        let out = self.play_double_with(&actions);
        if self.double_turn.is_none() {
            self.drop_struggle();
        }
        out
    }
    fn play_double_with(&mut self, actions: &[DoubleAction; 4]) -> Result<(), String> {
        if !self.double {
            return Err("play_double is for a double battle (Battle::from_double)".into());
        }
        if self.winner.is_some() {
            return Err("Battle has ended; reset to play again".into());
        }
        self.foe_decided = None;
        self.last_ai = None;
        if self.replacement_owed.iter().any(|&o| o) || self.double_turn.is_some() {
            return Err("a replacement is owed: the turn waits for `replace_double` and `resume_double` (D-7)".into());
        }
        let all = engine_data()?;
        // A place whose Pokemon is down as the turn starts is empty (absentBattlerFlags): it does nothing, and says nothing.
        let reported: [bool; 4] = std::array::from_fn(|b| self.mons[b].hp == 0);
        let absent = reported;
        let mut slots = [None::<usize>; 4];
        let mut aimed = [None::<usize>; 4];
        let mut others: [Option<DoubleAction>; 4] = [None, None, None, None];
        for b in self.battlers() {
            match &actions[b] {
                DoubleAction::Switch(_) | DoubleAction::Item { .. } | DoubleAction::Flute { .. } | DoubleAction::TrainerItem { .. } if absent[b] => {}
                DoubleAction::Switch(slot) => {
                    // HandleTurnActionSelectionState / the party screen's refusals: the one coming in is standing and not out, and not the one
                    // the partner already picked; a trapped battler of the player cannot leave (the trainer's choice, AI_TrySwitchOrUseItem,
                    // has asked ShouldSwitch the same questions).
                    let side = side_of(b);
                    if !self.reserve(side).contains(slot) {
                        return Err(format!("party slot {slot} cannot come in for battler {b}: it is out, down or not on the side"));
                    }
                    if let Some(DoubleAction::Switch(other)) = actions.get(b ^ 2) {
                        if other == slot && !absent[b ^ 2] {
                            return Err(format!("{} has already been\nselected.", self.party_order[side][*slot].name.to_uppercase()));
                        }
                    }
                    if side == 0 {
                        if let Some(line) = self.switch_blocked_double(b) {
                            return Err(line);
                        }
                    }
                    others[b] = Some(actions[b].clone());
                }
                DoubleAction::Item { .. } | DoubleAction::Flute { .. } if side_of(b) != 0 => {
                    return Err(format!("battler {b} is not the player's: only the player's battlers use the bag"));
                }
                DoubleAction::TrainerItem { .. } if side_of(b) != 1 => {
                    return Err(format!("battler {b} is not the trainer's: only the trainer's battlers use its items"));
                }
                DoubleAction::Item { .. } | DoubleAction::Flute { .. } | DoubleAction::TrainerItem { .. } => others[b] = Some(actions[b].clone()),
                DoubleAction::Nothing if absent[b] => {}
                DoubleAction::Nothing => return Err(format!("battler {b} is standing and has no action")),
                DoubleAction::Move { .. } if absent[b] => {}
                DoubleAction::Move { slot, target } => {
                    // The choice as a single battle's player path takes it: a locked move, STRUGGLE with none usable, ENCORE.
                    let locked = self.locked_slot(b);
                    let encored = if locked.is_none() && !self.no_usable_move(b) { self.encore_slot(b) } else { None };
                    let slot = match locked {
                        None if self.no_usable_move(b) => self.take_struggle(b),
                        None => encored.unwrap_or(*slot),
                        Some(slot) => slot,
                    };
                    let locked = locked.or(encored);
                    if slot >= self.mons[b].moves.len() || (locked.is_none() && self.mons[b].pp[slot] == 0) {
                        return Err("That move has no PP".into());
                    }
                    let id = &self.mons[b].moves[slot];
                    if !crate::engine::claims(all, id, self.split) {
                        return Err(format!("{id} is not on the battle engine yet"));
                    }
                    slots[b] = Some(slot);
                    aimed[b] = *target;
                }
            }
        }
        self.chosen_move = std::array::from_fn(|b| slots[b].map(|s| self.mons[b].moves[s].clone()));
        self.turn = (self.turn + 1).min(255);
        self.clear_flinches();
        self.log.clear();
        self.clear_show();
        self.log_starts = self.log_starts.wrapping_add(1);
        crate::engine::turn_starts(self)?;
        // A switch or an item is a first-group action: those battlers go first, in battler order, then the moves by speed and priority.
        let first_group: [bool; 4] = std::array::from_fn(|b| others[b].is_some());
        let order = crate::engine::action_order(self, all, first_group);
        self.run_double_turn(DoubleTurn { order, pos: 0, stage: 0, slots, aimed, reported, faints_pending: false, quashed: [false; 4], others })
    }
    /// Why a double battle's battler cannot be switched out by choice, in FireRed's words, or None: HandleTurnActionSelectionState's
    /// B_ACTION_SWITCH tests (battle_main.c 3196-3220) for battler `b`: wrapped, under MEAN LOOK or rooted by INGRAIN; a SHADOW TAG, ARENA TRAP
    /// or (with `b` STEEL) MAGNET PULL holder. ABILITY_ON_OPPOSING_FIELD (battle_util.c 2303-2313, ABILITYEFFECT_CHECK_OTHER_SIDE) reads
    /// every battler of the other side whatever its HP; MAGNET PULL's check is every battler but `b` (CHECK_FIELD_EXCEPT_BATTLER).
    pub fn switch_blocked_double(&self, b: usize) -> Option<String> {
        let own = &self.mons[b];
        if own.status2 & ((0b111 << 13) | (1 << 26)) != 0 || own.status3 & (1 << 10) != 0 {
            return Some(format!("{} can't be switched out!", own.name.to_uppercase()));
        }
        let foes = || self.battlers().filter(|&f| side_of(f) != side_of(b));
        let holder = foes().find(|&f| crate::engine::shadow_tag_holds(self.modern_abilities, &self.mons[f], own)).map(|f| (f, "SHADOW TAG"))
            .or_else(|| foes().find(|&f| self.mons[f].ability == 71 && crate::engine::arena_trap_catches(self, b)).map(|f| (f, "ARENA TRAP")))
            .or_else(|| self.battlers().find(|&f| f != b && self.mons[f].ability == 42 && own.types.contains(&8)).map(|f| (f, "MAGNET PULL")));
        holder.map(|(f, a)| format!("{}'s {a} prevents switching!", self.mons[f].name.to_uppercase()))
    }
    /// A switch by choice in a double battle's turn (BattleScript_ActionSwitch, battle_scripts_1.s; the single battle's
    /// path in `field_screen::team_in_battle`): NATURAL CURE (Cmd_switchoutabilities), "X, come back!" and the ball, the one leaving kept as
    /// `left_field` has it in its party place, "Go! Y!", the newcomer's data and send-out, then Cmd_switchineffects (spikes, INTIMIDATE,
    /// TRACE, the items). It comes in with isFirstTurn as a switch by choice has it. The player's side says STRINGID_RETURNMON and
    /// STRINGID_SWITCHINMON as "X, come back!" and "Go! Y!" and adds to its record of who was out against each foe place
    /// (UpdateSentPokesToOpponentValue); the trainer's says "{TRAINER} withdrew X!" and "{TRAINER} sent out Y!" (battle_message.c 1628-1700) and
    /// resets the record of its own place to the player's battlers in (OpponentSwitchInResetSentPokesToOpponentValue, battle_util.c 254-270,
    /// 273-278). The kind it sends in is noted for the POKeDEX (`foe_sent_out`).
    fn double_switch(&mut self, all: &'static crate::battle_data::BattleData, battler: usize, slot: usize) -> Result<(), String> {
        let side = side_of(battler);
        if !self.reserve(side).contains(&slot) {
            return Err(format!("party slot {slot} cannot come in for battler {battler}"));
        }
        self.switch_out_abilities(battler);
        let (out, ball) = (self.mons[battler].shown_name(), self.mons[battler].poke_ball);
        let label = self.foe_label.clone();
        if side == 0 {
            self.say(format!("{out}, come back!"), Some("STRINGID_RETURNMON"));
        } else {
            self.say(format!("{label} withdrew {out}!"), Some("STRINGID_RETURNMON"));
        }
        self.show(ShowEvent::ReturnToBall { side: battler as u8, ball });
        let old = self.party_active[battler];
        let came = self.came_in[battler].clone();
        if let Some(place) = self.party_order[side].get_mut(old) {
            *place = self.mons[battler].left_field(came.as_ref().unwrap_or(&*place));
        }
        if side == 0 {
            self.switched_out.push(old);
        }
        let mon = self.party_order[side][slot].clone();
        if side == 0 {
            self.say(format!("Go! {}!", mon.name.to_uppercase()), Some("STRINGID_SWITCHINMON"));
        } else {
            self.say(format!("{label} sent out {}!", mon.shown_name()), Some("STRINGID_SWITCHINMON"));
            self.foe_sent_out.push((mon.species.clone(), mon.personality));
        }
        self.enter(battler, mon);
        self.set_active(battler, slot);
        self.first_turn[battler] = 3;
        if side == 0 {
            for i in 1..self.mons.len() {
                self.sent_to[(i & 2) >> 1] |= 1 << slot;
            }
        } else {
            self.reset_sent_to(battler);
        }
        let event = self.switch_in_event(battler);
        self.show(event);
        if let Some(trace) = self.show_trace.as_mut() {
            trace.push("switchinanim");
        }
        crate::engine::switch_in_effects(self, all, battler)
    }
    /// The trainer's item in a double battle's turn (HandleAction_UseItem, battle_main.c 4150-4227, for a battler of the opponent's side: the
    /// script by the item's kind, battle_scripts_2.s 149-203): ClearFuryCutterDestinyBondGrudge, "{TRAINER} used {ITEM}!", the item's
    /// effect (Cmd_useitemonopponent: a healing item's HP, which runs up the bar, then "{Foe X}'s {ITEM} restored health!"; a cure's conditions
    /// gone, said by the lowest condition `flags` names, battle_main.c 4181-4196, from gTrainerItemCuredStatusStringIds), and MOVEEND_CHANGED_ITEMS.
    fn double_foe_item(&mut self, all: &'static crate::battle_data::BattleData, battler: usize, item: &FoeItem, flags: u8) -> Result<(), String> {
        self.end_action_by_battler(battler);
        if self.mons[battler].hp == 0 {
            return Ok(());
        }
        let label = self.foe_label.clone();
        // battle_scripts_2.s BattleScript_AIUseFullRestoreOrHpHeal (and its kin): `playse SE_USE_ITEM` ahead of "{TRAINER} used {ITEM}!".
        self.show(ShowEvent::Effect { name: "SE_USE_ITEM".into() });
        self.say(format!("{label} used {}!", item.name), Some("STRINGID_TRAINER1USEDITEM"));
        let who = format!("Foe {}", self.mons[battler].shown_name());
        let row = item.row.clone().unwrap_or_default();
        let kind = crate::foe_ai::kind_of(item, &row);
        let (from, max) = (self.mons[battler].hp, self.mons[battler].stats[0]);
        // PokemonUseItemEffects (pokemon.c 4056-4260) for the battler: its row's fields in order.
        crate::foe_ai::use_item_effects(self, battler, &row);
        let to = self.mons[battler].hp;
        match kind {
            crate::foe_ai::Kind::FullRestore | crate::foe_ai::Kind::HealHp(_) => {
                self.show(ShowEvent::HealthBarUpdate { side: battler as u8, from, to, max, plays: to != from });
                self.show(ShowEvent::DataHpUpdate { side: battler as u8, from, to, max, substitute: false });
                self.say(format!("{who}'s {} restored health!", item.name), Some("STRINGID_PKMNSITEMRESTOREDHEALTH"));
            }
            crate::foe_ai::Kind::CureCondition => {
                // The line by the condition: the confusion's bit alone says its own (0), with others also set the sleep's (5); else the lowest bit set.
                let chooser = if flags & 1 != 0 {
                    if flags & 0x3E != 0 { 5 } else { 0 }
                } else {
                    let (mut f, mut n) = (flags, 0usize);
                    while f != 0 && f & 1 == 0 {
                        f >>= 1;
                        n += 1;
                    }
                    n
                };
                let (id, tail) = [
                    ("STRINGID_PKMNSITEMSNAPPEDOUT", "snapped it out of confusion"),
                    ("STRINGID_PKMNSITEMCUREDPARALYSIS", "cured paralysis"),
                    ("STRINGID_PKMNSITEMDEFROSTEDIT", "defrosted it"),
                    ("STRINGID_PKMNSITEMHEALEDBURN", "healed its burn"),
                    ("STRINGID_PKMNSITEMCUREDPOISON", "cured poison"),
                    ("STRINGID_PKMNSITEMWOKEIT", "woke it from its sleep"),
                ][chooser.min(5)];
                self.say(format!("{who}'s {} {tail}!", item.name), Some(id));
            }
            crate::foe_ai::Kind::XStat => {
                // HandleAction_UseItem (battle_main.c 4196-4217): gStatUpStringIds[4] with the lowest stat the flags name (STAT_ATK + its place), or
                // [5] (PKMNUSEDXTOGETPUMPED) for DIRE HIT's 0x80.
                if flags & 0x80 != 0 {
                    self.say(format!("{who} used {} to hustle!", item.name), Some("STRINGID_PKMNUSEDXTOGETPUMPED"));
                } else {
                    let (mut f, mut n) = (flags, 0usize);
                    while f != 0 && f & 1 == 0 {
                        f >>= 1;
                        n += 1;
                    }
                    // STAT_ATK + n: 0 ATTACK, 1 DEFENSE, 2 SPEED, 3 SP. ATK, 5 accuracy (gStatNamesTable).
                    let stat = ["ATTACK", "DEFENSE", "SPEED", "SP. ATK", "SP. DEF", "accuracy"][n.min(5)];
                    self.say(format!("Using {}, the {stat} of {who} rose!", item.name), Some("STRINGID_USINGITEMSTATOFPKMNROSE"));
                }
            }
            crate::foe_ai::Kind::GuardSpecs => {
                // HandleAction_UseItem (battle_main.c 4218-4223) chooses gMistUsedStringIds[2] in a double battle, but that table holds two
                // lines (battle_message.c 1052-1056): the third read is the word after it in the ROM, gFocusEnergyUsedStringIds[0],
                // STRINGID_PKMNGETTINGPUMPED. FireRed's own double-battle GUARD SPEC line is "{foe} is getting pumped!" (the mist still sets).
                self.say(format!("{who} is getting pumped!"), Some("STRINGID_PKMNGETTINGPUMPED"));
            }
            crate::foe_ai::Kind::NotRecognizable => {}
        }
        crate::engine::player_uses_item_as(self, all, battler)
    }
    /// The POKe FLUTE chosen by a battler of a double battle, at its place in the turn (`poke_flute`).
    fn double_flute(&mut self, _all: &'static crate::battle_data::BattleData, battler: usize, player: &str, item_name: &str) -> Result<(), String> {
        self.end_action_by_battler(battler);
        self.poke_flute(player, item_name)
    }
    /// A BAG item in a double battle's turn (HandleAction_UseItem, battle_main.c 4150-4172: ClearFuryCutterDestinyBondGrudge, then
    /// BattleScript_PlayerUseItem): the HP the item gave runs up the healed battler's bar, then the item's lines, then the script.
    fn double_item(&mut self, all: &'static crate::battle_data::BattleData, battler: usize, lines: Vec<String>, bar: Option<(usize, u16, u16)>) -> Result<(), String> {
        self.end_action_by_battler(battler);
        if let Some((who, from, to)) = bar {
            let max = self.mons[who].stats[0];
            self.show(ShowEvent::HealthBarUpdate { side: who as u8, from, to, max, plays: true });
            self.show(ShowEvent::DataHpUpdate { side: who as u8, from, to, max, substitute: false });
        }
        self.log.extend(lines); // battle-line-source: the bag's own lines (item_use), said as a single battle's item says them
        crate::engine::player_uses_item_as(self, all, battler)
    }
    /// A turn that stopped at a faint goes on, the places filled (`replace_double`), from where it stopped. It stops again at the
    /// next faint that owes something. Ok when the turn is over (the battle may be, `winner`).
    pub fn resume_double(&mut self, _data: &Data) -> Result<(), String> {
        let Some(turn) = self.double_turn.take() else {
            return Err("no double battle turn is waiting".into());
        };
        if self.replacement_owed.iter().any(|&o| o) {
            let owed: Vec<usize> = self.battlers().filter(|&b| self.replacement_owed[b]).collect();
            self.double_turn = Some(turn);
            return Err(format!("battlers {owed:?} still need a replacement"));
        }
        let out = self.run_double_turn(turn);
        if self.double_turn.is_none() {
            self.drop_struggle();
        }
        out
    }
    /// Whether a turn waits for its replacements or its experience (`resume_double`).
    pub fn double_turn_waiting(&self) -> bool {
        self.double_turn.is_some()
    }
    fn run_double_turn(&mut self, mut turn: DoubleTurn) -> Result<(), String> {
        let all = engine_data()?;
        self.turn_order = turn.order.clone();
        self.acting = turn.slots.map(|s| s.is_some());
        let out = self.double_turn_steps(all, &mut turn);
        let stopped = self.replacement_owed.iter().any(|&o| o) || (self.exp_stops && !self.exp_owed.is_empty());
        if out.is_err() && stopped && self.winner.is_none() {
            self.double_turn = Some(turn);
        }
        out
    }
    /// The faints after an action or an end step (`handle_double_faints`); when it stops, the turn remembers they are not done.
    fn turn_faints(&mut self, turn: &mut DoubleTurn) -> Result<bool, String> {
        turn.faints_pending = true;
        let over = self.handle_double_faints()?;
        turn.faints_pending = false;
        Ok(over)
    }
    fn double_turn_steps(&mut self, all: &'static crate::battle_data::BattleData, turn: &mut DoubleTurn) -> Result<(), String> {
        if turn.faints_pending && self.turn_faints(turn)? {
            return Ok(());
        }
        while turn.stage == 0 {
            let Some(&actor) = turn.order.get(turn.pos) else {
                turn.stage = 1;
                break;
            };
            turn.pos += 1;
            // A switch or an item (B_ACTION_SWITCH, B_ACTION_USE_ITEM): run at its place in the order; nothing of the battler's moves follows.
            if let Some(act) = turn.others[actor].take() {
                self.action_number = turn.pos - 1;
                match act {
                    DoubleAction::Switch(to) => self.double_switch(all, actor, to)?,
                    DoubleAction::Item { lines, bar } => self.double_item(all, actor, lines, bar)?,
                    DoubleAction::Flute { player, item } => self.double_flute(all, actor, &player, &item)?,
                    DoubleAction::TrainerItem { item, flags } => self.double_foe_item(all, actor, &item, flags)?,
                    _ => {}
                }
                self.report_double_faints(&mut turn.reported);
                if self.turn_faints(turn)? {
                    return Ok(());
                }
                continue;
            }
            let Some(slot) = turn.slots[actor] else { continue };
            if self.cancel_action[actor] {
                continue;
            }
            // A battler that went down earlier this turn does nothing (Cmd_attackcanceler: UNABLE_TO_USE_MOVE, no line).
            if self.mons[actor].hp == 0 {
                continue;
            }
            // HandleAction_UseMove: an ENCORE set earlier this turn takes hold now; a locked move and STRUGGLE go first.
            let slot = if self.locked_slot(actor).is_some() || self.mons[actor].moves.get(slot).map(String::as_str) == Some(STRUGGLE) {
                slot
            } else {
                self.encore_slot(actor).unwrap_or(slot)
            };
            let id = self.mons[actor].moves[slot].clone();
            let kind = all.moves.get(&id).map(|m| m.target.clone()).unwrap_or_default();
            let electric = all.moves.get(&id).is_some_and(|m| m.kind == "TYPE_ELECTRIC");
            let target = self.double_target(actor, &kind, turn.aimed[actor], &id, electric, &turn.order)?;
            self.action_number = turn.pos - 1;
            // queue.willMove (moves.ts 13196): only a battler that still has a move action in the queue (a replacement's, cancelled, has none).
            let later = target != actor && turn.order[turn.pos..].contains(&target) && turn.slots[target].is_some() && !self.cancel_action[target];
            // A move at its user keeps a single battle's run (the script sets its own target).
            let at = if target == actor { None } else { Some(target) };
            self.try_move_passed = false;
            crate::engine::run_move_or_fail(self, all, actor, slot, later, at)?;
            // ALLY SWITCH: the two allied places trade (the Pokemon, its state and its action go; the places keep their aims).
            if let Some((x, y)) = self.ally_swap.take() {
                self.swap_battlers(x, y);
                self.show(crate::show::ShowEvent::SwapPlaces { a: x as u8, b: y as u8 });
                turn.swap_places(x, y);
                self.turn_order = turn.order.clone();
            }
            // AFTER YOU: the target's action goes to the front of what is left (queue.prioritizeAction, sim/battle-queue.ts 282-292).
            // QUASH: it goes after every other action (order 201, moves.ts 14473), at the end of what is left.
            if let Some((t, first)) = self.reorder.take() {
                if let Some(i) = turn.order[turn.pos..].iter().position(|&x| x == t) {
                    let v = turn.order.remove(turn.pos + i);
                    turn.quashed[v] = !first;
                    turn.order.insert(if first { turn.pos } else { turn.order.len() }, v);
                    self.turn_order = turn.order.clone();
                }
            }
            // After each action the queue sorts again by the speeds as they are now (sim/battle.ts 2978-2985: updateSpeed, then getActionSpeed on
            // every queued action, then sort by comparePriority 409-416). The quashed actions all have order 201, so among themselves only their
            // priority and their speed now decide (a battler slowed this turn goes later). They are the end of the order (nothing is put after them).
            let tail = (turn.pos..turn.order.len()).find(|&k| turn.quashed[turn.order[k]]).unwrap_or(turn.order.len());
            if turn.order.len() - tail > 1 {
                let sorted = crate::engine::order_by_strike(self, all, turn.order[tail..].to_vec());
                turn.order.truncate(tail);
                turn.order.extend(sorted);
                self.turn_order = turn.order.clone();
            }
            // ROUND's onTry runs once the move is past BeforeMove (sleep, paralysis: sim/battle-actions.ts 312, then 554): the next ROUND waiting in the
            // turn's order is brought forward to follow this one, its power doubled. It is the order's next action, so after the move is the same place.
            if id == "MOVE_ROUND" && self.try_move_passed {
                let next = (turn.pos..turn.order.len()).find(|&k| {
                    let who = turn.order[k];
                    turn.slots[who].is_some_and(|sl| self.mons[who].moves.get(sl).map(String::as_str) == Some("MOVE_ROUND"))
                });
                if let Some(k) = next {
                    let who = turn.order.remove(k);
                    turn.order.insert(turn.pos, who);
                    self.round_boosted[who] = true;
                    self.turn_order = turn.order.clone();
                }
            }
            self.report_double_faints(&mut turn.reported);
            // HandleAction_TryFinish: the faints are handled now, not at the turn's end.
            if self.turn_faints(turn)? {
                return Ok(());
            }
        }
        // BattleTurnPassed: the end of the turn's effects, the faints they cause, then HandleWishPerishSongOnTurnEnd.
        if turn.stage == 1 {
            turn.stage = 2;
            crate::engine::end_of_turn_effects(self, all)?;
            self.report_double_faints(&mut turn.reported);
            if self.turn_faints(turn)? {
                return Ok(());
            }
        }
        if turn.stage == 2 {
            turn.stage = 3;
            crate::engine::turn_end_wishes(self, all)?;
            self.report_double_faints(&mut turn.reported);
            self.turn_faints(turn)?;
        }
        Ok(())
    }
    /// The most a move the player has SHOWN (TA-6, `seen`) does to `c` (the high roll, a hit that lands), never a move it has not used.
    fn seen_threat(&self, data: &Data, c: &Mon) -> u32 {
        let me = &self.mons[0];
        let mut worst = 0u32;
        for id in self.seen.moves_of(&me.species) {
            if let Some(mv) = ai_move(data, id) {
                if mv.power >= 2 {
                    worst = worst.max(typed_damage_as(me, c, mv.power, mv.move_type, false, is_physical(self.split, &mv)).0);
                }
            }
        }
        worst
    }
    /// TA-10, TA-13 (AI_TrySwitchOrUseItem, battle_ai_switch_items.c, with the design's cases): a SMART trainer in a single battle asks, before the
    /// turn's moves, whether to switch (the cases of `ai_smart::should_switch`) or use an item (`ai_smart::item_use`). True when the turn went to
    /// one: the foe then does not move. It reads only what it may know (the player's Pokemon in front of it and the moves it has shown).
    fn foe_acts(&mut self, data: &Data) -> Result<bool, String> {
        use crate::ai_smart::{Condition, ItemUse, Level, SwitchCase};
        let level = self.smart_ai.level;
        let last = std::mem::take(&mut self.foe_switched_last);
        if self.is_wild || self.double || !self.smart_ai.smart_trainers || level == Level::Beginner || TELLING.with(std::cell::Cell::get) {
            return Ok(false);
        }
        if self.winner.is_some() || self.mons[0].hp == 0 || self.mons[1].hp == 0 || (self.foe_bench.is_empty() && self.foe_items.is_empty()) {
            return Ok(false);
        }
        // A locked move (a charge, a rampage, a rollout) is played out: no switch and no item (the choice is made before FireRed's AI runs).
        if self.locked_slot(1).is_some() {
            return Ok(false);
        }
        let (me, foe) = (self.mons[0].clone(), self.mons[1].clone());
        // what its own moves do to the player (the low roll)
        let (mut touches, mut ko) = (false, false);
        for slot in 0..foe.moves.len().min(4) {
            if foe.pp.get(slot).copied().unwrap_or(0) == 0 {
                continue;
            }
            if let Some(mv) = ai_move(data, &foe.moves[slot]) {
                if mv.power >= 2 {
                    let d = typed_damage_as(&foe, &me, mv.power, mv.move_type, false, is_physical(self.split, &mv)).0 * 85 / 100;
                    touches |= d > 0;
                    ko |= d >= me.hp as u32;
                }
            }
        }
        let current = matchup_score(data, self.split, &foe, &me);
        let mates: Vec<&Mon> = self.foe_bench.iter().collect();
        let best_mate = if mates.is_empty() { None } else { Some(smart_switch_in(data, self.split, level, &me, &mates)) };
        let mate_score = best_mate.map(|i| matchup_score(data, self.split, mates[i], &me));
        let resists = best_mate.is_some_and(|i| {
            let c = mates[i];
            let taken = self.seen_threat(data, c);
            !self.seen.moves_of(&me.species).is_empty() && taken * 4 < c.hp as u32 && mate_score.unwrap_or(i32::MIN) > 0
        });
        let encored_useless = self.encore_slot(1).and_then(|s| foe.moves.get(s)).and_then(|id| ai_move(data, id)).is_some_and(|mv| mv.power < 2);
        let trapped = self.is_trapped(1);
        let case = SwitchCase {
            no_move_touches: !touches,
            can_ko_now: ko,
            mate_resists_and_hits_back: resists,
            attack_two_down: foe.stages[0] <= 4,
            healthy_mate: mates.iter().any(|m| u32::from(m.hp) * 2 > u32::from(m.stats[0])),
            locked_useless: encored_useless,
            mates_all_worse: mate_score.is_none_or(|s| s <= current),
            switched_last_turn: last,
        };
        if let (true, Some(pick)) = (!trapped && crate::ai_smart::should_switch(level, case), best_mate) {
            let (out, label) = (foe.shown_name(), self.foe_label.clone());
            self.say(format!("{label} withdrew {out}!"), Some("STRINGID_RETURNMON"));
            self.show(crate::show::ShowEvent::ReturnToBall { side: 1, ball: foe.poke_ball });
            self.switch_out_abilities(1);
            let old = self.mons[1].leaving();
            let new = std::mem::replace(&mut self.foe_bench[pick], old);
            let line = format!("{label} sent out {}!", new.shown_name());
            self.switch_in_saying(data, 1, new, line, "STRINGID_SWITCHINMON")?;
            self.foe_swap = Some(pick);
            self.foe_switched_last = true;
            return Ok(true);
        }
        // items: an expert's (TA-13)
        let status = if foe.status & 7 != 0 {
            Condition::Sleep
        } else if foe.status & 32 != 0 {
            Condition::Freeze
        } else if foe.status & 64 != 0 {
            Condition::Paralysis
        } else if foe.status & (8 | 128) != 0 {
            Condition::Poison
        } else {
            Condition::Healthy
        };
        let max = u32::from(foe.stats[0]);
        let next_hit = self.seen_threat(data, &foe);
        let items = self.foe_items.len().min(255) as u8;
        if let Some(act) = crate::ai_smart::item_use(level, u32::from(foe.hp), max, next_hit, status, items) {
            let want = |i: &FoeItem| match act {
                ItemUse::Heal => i.heal > 0,
                ItemUse::Cure => i.cure,
            };
            // A cure the bag does not have is not the end of it: the same turn may still call for a potion.
            let heal_wanted = u32::from(foe.hp) * 3 < max && next_hit < u32::from(foe.hp);
            let at = self.foe_items.iter().position(want).or_else(|| if act == ItemUse::Cure && heal_wanted { self.foe_items.iter().position(|i| i.heal > 0) } else { None });
            if let Some(at) = at {
                let item = self.foe_items.remove(at);
                let label = self.foe_label.clone();
                self.show(ShowEvent::Effect { name: "SE_USE_ITEM".into() });      // battle_scripts_2.s 137-178: `playse SE_USE_ITEM` ahead of the line
                self.say(format!("{label} used {}!", item.name), Some("STRINGID_TRAINER1USEDITEM"));
                let from = self.mons[1].hp;
                if item.heal > 0 {
                    let to = if item.heal == 0xFFFF { max as u16 } else { (u32::from(from) + u32::from(item.heal)).min(max) as u16 };
                    self.mons[1].hp = to;
                    // The bar runs up at FireRed's pace (healthbarupdate), then the number is written (datahpupdate).
                    self.show(crate::show::ShowEvent::HealthBarUpdate { side: 1, from, to, max: max as u16, plays: to != from });
                    self.show(crate::show::ShowEvent::DataHpUpdate { side: 1, from, to, max: max as u16, substitute: false });
                }
                if item.cure {
                    // FULL RESTORE and FULL HEAL end the status, the confusion (status2 bits 0-2) and the NIGHTMARE (bit 27).
                    self.mons[1].status = 0;
                    self.mons[1].status2 &= !(7 | (1 << 27));
                }
                return Ok(true);
            }
        }
        Ok(false)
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
        // A turn of moves decides the foe's move itself.
        self.foe_decided = None;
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
            // MW-1 (MA-W): an added move the rules do not claim; with MODERN BATTLES off, the row is named.
            if self.is_rules_out(0, player_slot) {
                let m = crate::added_moves::name(&self.mons[0].moves[player_slot]).unwrap_or(m.as_str());
                refusal = Some(if self.split { format!("{name} can't use {m} in this battle yet!") } else { format!("{name} can't use {m} without MODERN BATTLES!") });
            }
            // IMPRISON (339-344): sText_PkmnCantUseMoveSealed, "can't use the sealed X!".
            if self.is_imprisoned(0, player_slot) {
                refusal = Some(format!("{name} can't use the sealed {m}!"));
            }
            // GRAVITY (moves.ts 7817-7823 onDisableMove): a move it forbids cannot be chosen, said with its canceller's line.
            if self.is_gravity_out(0, player_slot) {
                refusal = Some(format!("{name} can't use {m} because of gravity!"));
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
        // RM-6 (SetActionsAndBattlersTurnOrder): a foe that chose to run goes first, before the player's move is played.
        if self.roamer_flees() {
            return Ok(());
        }
        // The turn's log and events start here, before the foe's switch or item: its lines belong to this turn.
        self.log.clear();
        self.clear_show();
        self.log_starts = self.log_starts.wrapping_add(1);
        // TA-10, TA-13: a SMART trainer may spend the turn on a switch or an item; it comes before the moves and the foe does not move.
        let acted = self.foe_acts(data)?;
        let enemy_slot = match self.locked_slot(1) {
            _ if acted => 0,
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
        {
            let (kind, mv) = (self.mons[0].species.clone(), self.mons[0].moves[player_slot].clone());
            self.seen.see_move(&kind, &mv);
        }
        // A foe that switched or used an item chose no move this turn.
        self.chosen_move = [Some(self.mons[0].moves[player_slot].clone()), if acted { None } else { Some(self.mons[1].moves[enemy_slot].clone()) }, None, None];
        self.turn = (self.turn + 1).min(255);
        self.clear_flinches();
        // BattleScript_NoMovesLeft's selection line (STRINGID_PKMNHASNOMOVESLEFT) for the player's STRUGGLE.
        if self.mons[0].moves.last().map(String::as_str) == Some(STRUGGLE) {
            self.say(format!("{} has no\nmoves left!", self.mons[0].name.to_uppercase()), Some("STRINGID_PKMNHASNOMOVESLEFT"));
        }
        crate::engine::turn_starts(self)?;
        // MG-4: a Mega Evolution is the first thing of the turn, before the order of the moves is worked out.
        self.mega_step(data)?;
        let p_mv = &self.mons[0].moves[slots[0]];
        let e_mv = &self.mons[1].moves[slots[1]];
        // Today's rules know one priority move, QUICK ATTACK; with the new engine on, every move has FireRed's
        // (gBattleMoves[].priority: PROTECT, DETECT and ENDURE +3, ...), whichever engine runs it.
        let engine_on = crate::engine::active();
        let priority = |id: &str| match engine_on {
            Some(all) => all.moves.get(id).map_or(0, |m| m.priority),
            None => i32::from(id == "MOVE_QUICK_ATTACK"),
        };
        let p_prio = priority(p_mv);
        let e_prio = priority(e_mv);
        // Weather is only ever up on the new engine (its moves set it); today's rules see 0.
        let weather = if self.mons.iter().any(|m| m.hp != 0 && matches!(m.ability, 13 | 77)) { 0 } else { self.weather };
        // With the held items on the engine's path (MACHO BRACE, QUICK CLAW; D-275).
        let held = |side: usize| engine_on.filter(|_| self.magic_room_turns == 0).and_then(|_| engine_held(&self.mons[side]));
        let p_speed = self.action_speed(strike_speed(&self.mons[0], weather, held(0).as_ref(), self.random_turn, self.modern_status, self.tailwind_on(0)));
        let e_speed = self.action_speed(strike_speed(&self.mons[1], weather, held(1).as_ref(), self.random_turn, self.modern_status, self.tailwind_on(1)));
        let first = if acted {
            0
        } else if p_prio != e_prio {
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
        // ROUND's onTry (moves.ts 15518-15525) looks through the whole queue: in a single battle the other side's ROUND, the next action, follows
        // a ROUND that got past BeforeMove with its power doubled (sourceEffect 'round').
        let mut round_led = false;
        for actor in [first, opposite(first)] {
            let foe = opposite(actor);
            if self.mons[actor].hp == 0 || self.mons[foe].hp == 0 {
                break;
            }
            if acted && actor == 1 {
                continue;
            }
            if self.cancel_action[actor] {
                continue;
            }
            let id = self.mons[actor].moves[slots[actor]].clone();
            // E-1d (D-370): every move is the engine's, which checks what stops a Pokémon before its move itself
            // (attackcanceler, AtkCanceller_UnableToUseMove). A move it does not claim is an error, never another rule.
            let all = engine_data()?;
            // HandleAction_UseMove (battle_main.c 3994-3999): an ENCORE set earlier this turn takes hold now, as
            // long as the move is still in its slot; a locked move and STRUGGLE go first.
            let slot = if self.locked_slot(actor).is_some() || self.mons[actor].moves.get(slots[actor]).map(String::as_str) == Some(STRUGGLE) {
                slots[actor]
            } else {
                self.encore_slot(actor).unwrap_or(slots[actor])
            };
            // Read before the move runs: a move can change the list it came from (TRANSFORM, MIMIC, SKETCH) or the Pokemon in the
            // slot, so the slot may not be there afterwards (a Modern case read moves[1] of a one-move list and stopped the battle).
            let used_round = self.mons[actor].moves.get(slot).map(String::as_str) == Some("MOVE_ROUND");
            if round_led && used_round {
                self.round_boosted[actor] = true;
            }
            if crate::engine::claims(all, &id, self.split) {
                self.try_move_passed = false;
                crate::engine::run_move_or_fail(self, all, actor, slot, actor == first, None)?;
                round_led = actor == first && used_round && self.try_move_passed;
            } else {
                crate::engine::move_failed(self, actor, slot, None, &format!("{id} is not on the battle engine yet"));
            }
            // A faint ends the turn's actions; the end of the turn and the faint are resolved after the loop
            // (resolve_turn_faints, BL-3144).
            if self.mons[0].hp == 0 || self.mons[1].hp == 0 {
                engine_faint = Some(actor);
                break;
            }
            if self.winner.is_some() {
                break;
            }
        }
        if let Some(actor) = engine_faint {
            self.resolve_turn_faints(data, actor)?;
        } else if self.winner.is_none() {
            self.end_turn_status_damage(data)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    /// The reel's takes (the promo film) show a move land, never "its attack missed!": with the reel's switch on the player's battler lands its move and the foe's
    /// still rolls; with it off (every game a player plays) nobody is helped.
    #[test]
    fn the_reel_makes_only_the_players_lead_land() {
        assert!(super::lead_lands_when(true, 0) && !super::lead_lands_when(true, 1) && !super::lead_lands_when(true, 2));
        assert!(!super::lead_lands_when(false, 0), "off: the player's move rolls like any other");
        assert!(!super::reel_lead_lands(0), "nothing switches it on in a test run");
    }

    use super::*;

    /// WS-7: a foe beaten gives the gained line, then the bar's fill; a level gained ends that fill full, then its
    /// fanfare and "grew to LV.", then the next fill from empty.
    #[test]
    fn experience_fills_then_a_level_s_fanfare_and_line() {
        let d = Data::source();
        let mut b = Battle::new(&d, 7);
        let index = d.species.iter().position(|s| s.name == b.mons[0].species).unwrap();
        let table = d.growth_tables.get(d.species[index].growth).unwrap_or(&d.experience).clone();
        b.mons[0].experience = table[usize::from(b.mons[0].level) + 1] - 1;
        b.mons[1].hp = 0;
        b.clear_show();
        b.resolve_faint(&d, 0);
        let events = b.show_events();
        let at = |f: &dyn Fn(&ShowEvent) -> bool| events.iter().position(|e| f(e)).unwrap_or_else(|| panic!("{events:#?}"));
        let gained = at(&|e| matches!(e, ShowEvent::Line { id: Some(id), .. } if id == "STRINGID_PKMNGAINEDEXP"));
        let full = at(&|e| matches!(e, ShowEvent::ExpBar { level_up: true, .. }));
        let fanfare = at(&|e| matches!(e, ShowEvent::Fanfare { .. }));
        let grew = at(&|e| matches!(e, ShowEvent::Line { id: Some(id), .. } if id == "STRINGID_PKMNGREWTOLV"));
        assert!(gained < full && full < fanfare && fanfare < grew, "{events:#?}");
        // Cmd_drawlvlupbox: the stats before and after follow the "grew" line, the gains the panel's rows are worked from.
        let stats = at(&|e| matches!(e, ShowEvent::LevelUpStats { side: 0, .. }));
        assert!(stats > grew, "{events:#?}");
        // The last one ends on the stats the Pokemon has now.
        let stats = events.iter().rposition(|e| matches!(e, ShowEvent::LevelUpStats { side: 0, .. })).unwrap();
        assert!(matches!(&events[stats], ShowEvent::LevelUpStats { before, after, .. } if after[0] > before[0] && after[0] == b.mons[0].stats[0]), "{:?}", events[stats]);
        assert!(matches!(events[full], ShowEvent::ExpBar { side: 0, from, to, max, .. } if to == max && from + 1 == to), "{:?}", events[full]);
        // The box takes the new current and maximum HP with the level (Task_UpdateLvlInHealthbox redraws it all).
        let now = (b.mons[0].hp, b.mons[0].stats[0]);
        let last = events.iter().rposition(|e| matches!(e, ShowEvent::ExpBar { level_up: true, .. })).unwrap();
        assert!(matches!(events[last], ShowEvent::ExpBar { stats: Some(s), .. } if s == now), "{now:?} {:?}", events[last]);
    }

    /// WS-10: every battle line FireRed has is said by its STRINGID. A line put in the log by hand (log.push or
    /// log.extend, not followed by note_line with an id) or said with None is listed here, in game code (test items
    /// skipped by core's outside_tests); the list only shrinks, and at the end holds only lines FireRed does not have (MODERN BATTLES' own).
    #[test]
    fn every_battle_line_firered_has_is_said_by_its_id() {
        const WITHOUT_ID: usize = 6;
        let mut found = Vec::new();
        let mut files: Vec<_> = ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            // Game code only: #179's outside_tests passes over every test item, wherever it stands in the file.
            for (n, line) in crate::core::friendship_tests::outside_tests(&text) {
                // The battle's log: Battle's own (self.log in battle.rs), a battle held by name elsewhere (b, battle).
                let own = path.file_name().is_some_and(|f| f == "battle.rs") && (line.contains("self.log.push(") || line.contains("self.log.extend("));
                let held = ["b.log.push(", "b.log.extend(", "battle.log.push(", "battle.log.extend("].iter().any(|c| line.contains(c));
                let raw = (own || held) && !line.contains("battle-line-source");
                let followed = lines.get(n + 1).is_some_and(|l| l.contains("note_line(Some("));
                let unnamed = (line.contains(".say(") && line.trim_end().ends_with("None);")) || line.contains("battle-line-without-id");
                if (raw && !followed) || unnamed {
                    found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, line.trim()));
                }
            }
        }
        println!("battle lines without FireRed's string id ({}):\n{}", found.len(), found.join("\n"));
        assert!(found.len() <= WITHOUT_ID, "a battle line was added without its id: {found:#?}");
    }

    /// The name a battle shows for a kind is the game's own, from gSpeciesNames (core.species_label), for every kind under both
    /// rule sets: NIDORAN with its male or female sign (the owner found "Nidoran_M"), MR. MIME, FARFETCH'D.
    #[test]
    fn every_kinds_display_name_is_the_name_tables() {
        let core = crate::core::Data::source();
        let fire = Data::source();
        let (male, female) = (char::from_u32(0x2642).unwrap(), char::from_u32(0x2640).unwrap());
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            let mut shown = std::collections::BTreeSet::new();
            for (index, kind) in rules.species.iter().enumerate() {
                let key = kind.name.strip_suffix("_Alola").unwrap_or(&kind.name);
                let id = *core.ids.get(&format!("SPECIES_{}", key.to_ascii_uppercase())).unwrap_or_else(|| panic!("{} has no id", kind.name));
                let want = core.species_label(id);
                let mon = Mon::create_at_level(&rules, index, 5, [31; 6], [0; 6], 0).unwrap();
                assert_eq!(mon.name, want, "{}", kind.name);
                assert!(!mon.name.contains('_'), "{}", mon.name);
                shown.insert(mon.name);
            }
            for name in [format!("NIDORAN{male}"), format!("NIDORAN{female}"), "MR. MIME".to_string(), "FARFETCH'D".to_string()] {
                assert!(shown.contains(&name), "{name} is not shown by any kind: {shown:?}");
            }
        }
    }

    /// 0.9.1 (Brock's ONIX, SCREECH): every kind of the battle data is made at levels 5 and 50 under both rule sets, its
    /// default moves each with their PP, though most kinds have a default move outside today's 52 (their PP comes
    /// from the engine's whole table). A move in no table is an Err naming the kind and the move, never a panic.
    #[test]
    fn every_kind_is_made_at_5_and_50() {
        let fire = Data::source();
        // The 386 kinds of FireRed's table (0.17.2) and the 18 Alolan forms the data has beside them (FV-1: each a kind of the battle
        // data with a label).
        // Every kind shows the game's own name (label), so none lacks one; the count of kinds is what the data holds.
        assert_eq!(fire.species.iter().filter(|s| s.label.is_none()).count(), 0);
        assert!(fire.species.len() >= 169);
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            let mut beyond_today = 0;
            for (index, kind) in rules.species.iter().enumerate() {
                beyond_today += usize::from(kind.moves.iter().any(|m| !rules.moves.contains_key(m)));
                for level in [5, 50] {
                    let mon = Mon::create_at_level(&rules, index, level, [31; 6], [0; 6], 0)
                        .unwrap_or_else(|e| panic!("{} at {level}: {e}", kind.name));
                    assert_eq!((mon.level, mon.moves.len()), (level, mon.pp.len()), "{}", kind.name);
                    assert!(mon.pp.iter().all(|&pp| pp > 0), "{}: {:?} {:?}", kind.name, mon.moves, mon.pp);
                }
            }
            assert!(beyond_today > 0, "the case the test is for: kinds whose default moves are not all in today's table");
        }
        let mut broken = fire.clone();
        broken.species[0].moves.push("MOVE_NOT_IN_ANY_TABLE".into());
        let err = Mon::create_at_level(&broken, 0, 5, [31; 6], [0; 6], 0).err().expect("a move in no table is an Err");
        assert!(err.contains(&broken.species[0].name) && err.contains("MOVE_NOT_IN_ANY_TABLE"), "{err}");
        assert!(Mon::create_at_level(&fire, 9999, 5, [31; 6], [0; 6], 0).is_err(), "a kind not in the data is an Err");
    }
    #[test]
    fn the_battle_box_names_each_status_as_firered_does() {
        let mut m = Battle::new(&Data::source(), 1).mons[0].clone();
        for (status, label) in [(0, None), (2, Some("SLP")), (1 << 3, Some("PSN")), (1 << 7, Some("PSN")), (1 << 4, Some("BRN")), (1 << 5, Some("FRZ")), (1 << 6, Some("PAR"))] {
            m.status = status;
            assert_eq!(m.status_label(), label, "status {status:#x}");
        }
    }
    /// E-1d (D-370): every battle is the engine's. A test fails if a caller of the old rules or the engine's switch
    /// comes back anywhere in the game's code: the switch (its hidden argument, set_on, the flags gate, battle_whole), the
    /// old-rules refusal, or a removed old-rules step. (The names are built from parts so this test does not find
    /// itself.)
    #[test]
    fn no_caller_of_the_old_rules_comes_back() {
        let gone: Vec<String> = [
            ["--new", "-engine"], ["set", "_on("], ["load_for", "_tests("], ["flags & 3", " == 3"], ["battle", "_whole("],
            ["is_old_rules", "_out("], ["sleep", "_stops("], ["freeze", "_stops("], ["paralysis", "_stops("], ["confusion", "_stops("],
            ["flinch", "_stops("], ["recharge", "_stops("], ["damaging", "_secondary("], ["status", "_move(&"], ["apply", "_absorb("],
            ["struggle", "_recoil("], ["set", "_safeguard("], ["tick", "_safeguard("], ["view", ".engine"],
        ]
        .iter()
        .map(|p| p.concat())
        .collect();
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for g in &gone {
                    if text.contains(g.as_str()) {
                        found.push(format!("{}: {g}", path.display()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "old-rules callers came back: {found:?}");
    }
    #[test]
    fn matches_original_c_ai_and_damage_vectors() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/battle-reference.json"))).unwrap();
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
            let mut m = Mon::create(&d, v[0] as usize, [v[2]; 6], [v[3]; 6], v[4] as u32).unwrap();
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
    /// JE-8: a battle won by a Pokemon that has had POKeRUS gives it doubled EVs (MonGainEVs), cured or not; under Modern's battles a stat
    /// stops at 252.
    #[test]
    fn a_victory_with_pokerus_doubles_the_effort_values() {
        let d = Data::source();
        for (byte, want) in [(0u8, [0u16, 0, 1, 0, 0, 0]), (0x21, [0, 0, 2, 0, 0, 0]), (0x20, [0, 0, 2, 0, 0, 0])] {
            let mut b = Battle::new(&d, 0x1234);
            b.mons[0].pokerus = byte;
            while b.winner.is_none() {
                b.play(&d, 0).unwrap();
            }
            assert_eq!((b.winner, b.mons[0].evs), (Some(0), want), "byte {byte:#x}");
        }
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
            let rival_mon = Mon::create(&d, 1, [0; 6], [0; 6], d.rival_personality).unwrap();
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
    fn a_battlers_model_key_is_its_kind_never_its_nickname() {
        // Orch's 0.9.0 finding: a nicknamed Pokémon (SKY) was looked up by the name shown and had no model.
        // Every kind that can battle keys as models::species_key does (its SPECIES_ constant in lower case),
        // with or without a nickname.
        let battle_data = Data::source();
        let core_data = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 0x12345678, calls: 0 };
        let mut kinds = 0;
        for (constant, &id) in core_data.ids.iter().filter(|(k, _)| k.starts_with("SPECIES_")) {
            let Ok(mut mon) = crate::core::Pokemon::create(&core_data, &mut rng, id, 5, 31, None, crate::core::OtId::Player, 12345)
            else {
                continue;
            };
            let Ok(plain) = Mon::from_pokemon(&battle_data, &core_data, &mon) else { continue };
            let want = constant.trim_start_matches("SPECIES_").to_lowercase(); // kind-key-source: the test's own expected key
            assert_eq!(plain.kind_key(), want);
            mon.nickname = Some("SKY".into());
            let named = Mon::from_pokemon(&battle_data, &core_data, &mon).unwrap();
            assert_eq!((named.name.as_str(), named.kind_key()), ("SKY", want));
            kinds += 1;
        }
        assert_eq!(kinds, 386, "every kind of FireRed's table keys by its constant");
    }

    /// 0.17.2 (every kind can battle): every kind the game's own data names is battle-ready, under both rule sets: a Pokemon of it made as
    /// the game makes one becomes a battler (`Mon::from_pokemon`, the player's side) and its battle party entry is found by name
    /// (`create_at_level`, a foe's side). The kinds are the ones the data names: every trainer's party, every wild table (every header,
    /// every group, the fishing's), the Trainer Tower's pools, the kinds FireRed's scripts hand out or fight (encounters.json
    /// `script_gives`) and the game's own scenes (own-scenes.json). MELTAN and MELMETAL (numbers past FireRed's table, 0.25.0) are not
    /// FireRed's kinds: the battle data holds FireRed's 386.
    #[test]
    fn every_kind_the_game_names_is_battle_ready() {
        use std::collections::BTreeMap;
        let core = crate::core::Data::source();
        let fire = Data::source();
        let wild = crate::encounter::Data::source();
        let symbol_of = |id: u16| core.ids.iter().find(|(k, v)| **v == id && k.starts_with("SPECIES_")).map(|(k, _)| k.clone()).unwrap();
        let mut named: BTreeMap<String, &str> = BTreeMap::new();
        for t in core.trainers.values() {
            for p in &t.party {
                named.entry(symbol_of(p.0)).or_insert("a trainer");
            }
        }
        for group in wild.encounters.values().flat_map(|m| std::iter::once(m).chain(m.variants.iter().flat_map(|v| v.tables.iter()))) {
            let land = group.land.iter().chain(&group.water).chain(&group.rock_smash).flat_map(|g| &g.slots);
            for slot in land.chain(group.fishing.iter().flat_map(|f| &f.slots)) {
                named.entry(format!("SPECIES_{}", slot.species.to_ascii_uppercase())).or_insert("a wild table");
            }
        }
        for floor in crate::trainer_tower::sets().floors.values() {
            for mon in floor.trainers.iter().flatten().flat_map(|t| &t.mons) {
                named.entry(mon.species.clone()).or_insert("the Trainer Tower");
            }
        }
        for symbol in wild.script_gives.keys() {
            named.entry(symbol.clone()).or_insert("a script's gift or static battle");
        }
        let scenes = std::fs::read_to_string("own-scenes.json").unwrap();
        for part in scenes.split("SPECIES_").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
            named.entry(format!("SPECIES_{name}")).or_insert("an own scene's gift");
        }
        let past_151 = named.keys().filter(|k| core.ids[*k] > 151).count();
        assert!(named.len() > 150 && past_151 > 30, "the data names {} kinds, {past_151} past the 151", named.len());
        for symbol in ["SPECIES_FERALIGATR", "SPECIES_MAGCARGO"] {
            assert!(named.contains_key(symbol), "{symbol}: #464's Trainer Tower kinds are named by the data");
        }
        let mut rng = crate::core::Rng { state: 0x2468ACE, calls: 0 };
        let mut failures = Vec::new();
        for rules in [fire.clone(), fire.with_modern_numbers().unwrap()] {
            for (symbol, who) in &named {
                let id = core.ids[symbol];
                if id > 411 {
                    continue; // MELTAN, MELMETAL
                }
                let key = symbol.trim_start_matches("SPECIES_");
                let made = crate::core::Pokemon::create(&core, &mut rng, id, 30, 31, None, crate::core::OtId::Player, 1)
                    .and_then(|p| Mon::from_pokemon(&rules, &core, &p))
                    .and_then(|_| {
                        let index = rules.species.iter().position(|s| s.name.eq_ignore_ascii_case(key)).ok_or("no battle data entry")?;
                        Mon::create_at_level(&rules, index, 30, [31; 6], [0; 6], 0).map(|_| ())
                    });
                if let Err(e) = made {
                    failures.push(format!("{key} ({who}, modern {}): {e}", rules.modern_numbers));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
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
        b.begin().unwrap();
        assert!(!b.prize_doubled, "no coin");
        b.send_in(&battle_data, 0, participant.clone()).unwrap();
        b.send_in(&battle_data, 0, plain.clone()).unwrap();
        assert!(b.prize_doubled, "the holder came in, then left");
        let mut foe = Battle::new(&battle_data, 1);
        foe.mons[1] = participant;
        foe.begin().unwrap();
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
    /// A wild battle's announce line is the opening's to say (battle_director::opening_lines), so it is no show event of the battle
    /// begun: with it there, "Wild PIDGEY appeared!" was typed a second time after the HP cards.
    #[test]
    fn a_wild_battle_says_its_appearance_once() {
        let d = Data::source();
        let player_mon = Mon::create(&d, 0, [31; 6], [0; 6], 0).unwrap();
        let wild = Mon::create_at_level(&d, 3, 3, [15; 6], [0; 6], 1234).unwrap();
        let mut b = Battle::wild(&d, player_mon, wild, 255, 0x1111);
        b.begin().unwrap();
        let again = b.show_events().iter().filter(|e| matches!(e, crate::show::ShowEvent::Line { text, .. } if text.contains("appeared!"))).count();
        assert_eq!(again, 0, "show events: {:?}", b.show_events());
        assert_eq!(b.log.iter().filter(|l| l.contains("appeared!")).count(), 1, "the plain battle box still has it: {:?}", b.log);
        // A trainer's battle and a double one have no announce line of their own to say again.
        let mon = || Mon::create_at_level(&d, 3, 3, [15; 6], [0; 6], 1234).unwrap();
        let mut trainer = Battle::from_matchup(&d, mon(), mon(), 0x1111);
        let mut double = Battle::from_double(&d, vec![mon(), mon()], vec![mon(), mon()], 0x1111).unwrap();
        for b in [&mut trainer, &mut double] {
            b.begin().unwrap();
            let said = b.show_events().iter().filter(|e| matches!(e, crate::show::ShowEvent::Line { text, .. } if text.contains("sent out") || text.contains("battle!"))).count();
            assert_eq!((said, b.log.iter().filter(|l| l.contains("sent out")).count()), (0, 0), "double {}: {:?}", b.double, b.log);
        }
    }
    /// RM-6 (AI_Roaming, F-77): the roamer flees every turn it can; wrapped or held (MEAN LOOK's escape prevention), or against a
    /// SHADOW TAG, it does not; ARENA TRAP does not hold a flier. Its flight ends the battle as a run does (winner 2), which RM-7 says
    /// never retires it. A Pokemon that is not the roamer never flees this way.
    #[test]
    fn a_roamer_flees_every_turn_unless_it_is_trapped() {
        let d = Data::source();
        let player_mon = Mon::create(&d, 0, [31; 6], [0; 6], 0).unwrap();
        let wild = Mon::create_at_level(&d, 3, 3, [15; 6], [0; 6], 1234).unwrap(); // PIDGEY: normal and flying
        let new = || {
            let mut b = Battle::wild(&d, player_mon.clone(), wild.clone(), 255, 0x1111);
            b.roamer = true;
            b
        };
        let mut plain = Battle::wild(&d, player_mon.clone(), wild.clone(), 255, 0x1111);
        assert!(!plain.roamer_flees() && plain.winner.is_none(), "a wild Pokemon that is not the roamer stays");
        let mut b = new();
        b.mons[1].status2 |= 1 << 26;
        assert!(!b.roamer_flees() && b.winner.is_none(), "escape prevention holds it");
        let mut b = new();
        b.mons[0].ability = 23;
        assert!(!b.roamer_flees() && b.winner.is_none(), "SHADOW TAG holds it");
        let mut b = new();
        b.mons[0].ability = 71;
        assert!(b.roamer_flees(), "ARENA TRAP does not hold a flier");
        let mut b = new();
        assert!(b.roamer_flees());
        assert!(b.fled && b.winner == Some(2) && !b.caught);
        assert!(b.log.last().is_some_and(|l| l == "Wild PIDGEY fled!"), "{:?}", b.log);
        assert!(!b.roamer_flees(), "it is over");
    }

    #[test]
    fn wild_battle_catch_and_flee_mechanics() {
        let d = Data::source();
        let player_mon = Mon::create(&d, 0, [31; 6], [0; 6], 0).unwrap(); // Charmander Lv 5
        let wild_pidgey = Mon::create_at_level(&d, 3, 3, [15; 6], [0; 6], 1234).unwrap(); // Pidgey Lv 3

        let mut b = Battle::wild(&d, player_mon.clone(), wild_pidgey.clone(), 255, 0x1111);
        assert!(b.is_wild);
        assert_eq!(b.mons[1].name, "PIDGEY");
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

    /// AB-1 (BL-3151): the battle's one flag for the ABILITIES row. It is set with the other modern flags by
    /// `set_modern_rules` (a Modern battle is Modern's whole), and the row's own value follows it
    /// (`set_modern_abilities`: a game's rows can be set one by one); a new battle is FireRed's.
    #[test]
    fn the_abilities_flag_follows_the_rules_and_then_its_own_row() {
        let d = Data::source();
        let mut b = Battle::new(&d, 1);
        assert!(!b.modern_abilities);
        b.set_modern_rules(true);
        assert!(b.modern_abilities && b.split && b.modern_details);
        b.set_modern_abilities(false);
        assert!(!b.modern_abilities && b.split, "the row on its own: the others stay");
        b.set_modern_rules(false);
        assert!(!b.modern_abilities && !b.split);
        b.set_modern_abilities(true);
        assert!(b.modern_abilities && !b.split);
    }

    /// BL-3119 (CT-6a to CT-6j, research\catch-formula-modern.md): the Modern catch's value against hand-worked
    /// numbers (most HP 100, full HP, catch rate 45, a POKe BALL: (300 - 200) * 45 * 4096 / 300 = 61440, X 15); the
    /// low-level bonus ((36 - 10) / 10 at level 5) and the status (2.5 asleep) multiply it; the NEST BALL rounds its
    /// (41 - level) / 10 half up; 255 or more is certain, with no draw; a critical capture needs more than 30 kinds
    /// caught; with the row off FireRed's catch draws as before.
    #[test]
    fn a_modern_catch_gives_the_experience_of_a_defeat_and_a_firered_catch_gives_none() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let mut weak = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        (weak.hp, weak.status) = (1, 2);
        let catch = |modern: bool| {
            let mut b = Battle::wild(&d, me.clone(), weak.clone(), 255, 7);
            b.modern_catch = modern;
            let _ = b.catch(2).unwrap();
            b.caught = true;
            let before = b.mons[0].experience;
            b.give_catch_exp(&d);
            (b.mons[0].experience - before, b.show_events())
        };
        let (gain, events) = catch(true);
        assert!(gain > 0, "the catch gave experience");
        assert!(events.iter().any(|e| matches!(e, ShowEvent::ExpBar { side: 0, .. })), "and the bar fills: {events:?}");
        let gotcha = events.iter().position(|e| matches!(e, ShowEvent::Line { text, .. } if text.starts_with("Gotcha!"))).unwrap();
        let bar = events.iter().position(|e| matches!(e, ShowEvent::ExpBar { .. })).unwrap();
        assert!(gotcha < bar, "after Gotcha!");
        let (none, events) = catch(false);
        assert_eq!(none, 0, "FireRed's catch gives none");
        assert!(!events.iter().any(|e| matches!(e, ShowEvent::ExpBar { .. })));
        // The same experience as defeating it: the faint path's yield.
        let mut beaten = Battle::wild(&d, me.clone(), weak.clone(), 255, 7);
        beaten.mons[1].hp = 0;
        let before = beaten.mons[0].experience;
        beaten.resolve_faint(&d, 0);
        assert_eq!(beaten.mons[0].experience - before, gain, "a catch is worth a defeat");
    }

    /// SZ-5, SZ-8: a wild Pokemon's size is worth more experience when it is defeated or, under Modern, caught: 1.5 times for S and L, 4 times for
    /// XS and XL, the plain amount for AV; a trainer's Pokemon never counts its scalar.
    #[test]
    fn a_wild_pokemon_s_size_changes_its_experience() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        let caught = |size: u8| {
            let mut weak = foe.clone();
            (weak.size, weak.hp, weak.status) = (size, 1, 2);
            let mut b = Battle::wild(&d, me.clone(), weak, 255, 7);
            b.modern_catch = true;
            let _ = b.catch(2).unwrap();
            b.caught = true;
            let before = b.mons[0].experience;
            b.give_catch_exp(&d);
            b.mons[0].experience - before
        };
        let plain = caught(crate::size::AVERAGE);
        assert!(plain > 0);
        assert_eq!(caught(250), plain * 4, "an XL");
        assert_eq!(caught(3), plain * 4, "an XS");
        assert_eq!((caught(220), caught(30)), (plain * 3 / 2, plain * 3 / 2), "an L and an S");
        // Beaten, the same; a trainer's Pokemon of any scalar gives the plain amount.
        let beaten = |size: u8, wild: bool| {
            let mut foe = foe.clone();
            (foe.size, foe.hp) = (size, 0);
            let mut b = Battle::wild(&d, me.clone(), foe, 255, 7);
            b.is_wild = wild;
            let before = b.mons[0].experience;
            b.resolve_faint(&d, 0);
            b.mons[0].experience - before
        };
        assert_eq!(beaten(250, true), plain * 4);
        assert_eq!(beaten(250, false), beaten(crate::size::AVERAGE, false), "a trainer's Pokemon is always average");
    }

    #[test]
    fn the_modern_catch_formula_is_the_newest_generation_s() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let mut foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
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
    /// Catch fairness (LEFT-OUT row 22): FireRed's catch formula (Cmd_handleballthrow: odds = catch rate * ball / 10 * (3 max - 2 hp)
    /// / (3 max), doubled asleep or frozen and half as much again poisoned, burned or paralysed; a shake passes when a draw is below
    /// 1048560 / sqrt(sqrt(16711680 / odds)); four shakes catch) thrown 10,000 times for each case, every throw its own seed. The
    /// rates asked of it are worked by hand from those lines (the first: odds 255 / 3 = 85, a shake passes 49931 of 65536 times, a catch
    /// is that to the fourth power, 33.69%), never read back from the code; a throw may stray from them by five standard deviations.
    #[test]
    fn ten_thousand_throws_catch_as_often_as_firereds_formula_says() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        // (what, catch rate, ball, the foe's HP of 100, its status, the catch's chance worked by hand)
        let cases: [(&str, u16, u16, u16, u32, f64); 6] = [
            ("rate 255, POKe BALL, full HP", 255, 4, 100, 0, 0.3369),
            ("rate 45, POKe BALL, full HP", 45, 4, 100, 0, 0.0625),
            ("rate 45, GREAT BALL, full HP", 45, 3, 100, 0, 0.0927),
            ("rate 45, ULTRA BALL, full HP", 45, 2, 100, 0, 0.1233),
            ("rate 45, POKe BALL, 1 HP", 45, 4, 1, 0, 0.1975),
            ("rate 45, POKe BALL, full HP, asleep", 45, 4, 100, 2, 0.1233),
        ];
        const THROWS: u32 = 10_000;
        for (what, rate, ball, hp, status, expected) in cases {
            let mut target = foe.clone();
            (target.stats[0], target.hp, target.status) = (100, hp, status);
            let caught = (0..THROWS)
                .filter(|i| {
                    let mut b = Battle::wild(&d, me.clone(), target.clone(), rate, i.wrapping_mul(2_654_435_761).wrapping_add(12_345));
                    b.catch(ball).unwrap()
                })
                .count() as f64;
            let seen = caught / f64::from(THROWS);
            let sigma = (expected * (1.0 - expected) / f64::from(THROWS)).sqrt();
            assert!((seen - expected).abs() < 5.0 * sigma + 0.0005, "{what}: caught {seen:.4} of {THROWS}, FireRed's formula says {expected:.4} (5 sigma = {:.4})", 5.0 * sigma);
        }
        // Weaker is never easier: the same foe at full HP, then at half, then at 1, is caught more and more often.
        let rate_at = |hp: u16| {
            let mut target = foe.clone();
            (target.stats[0], target.hp) = (100, hp);
            (0..2_000u32).filter(|i| Battle::wild(&d, me.clone(), target.clone(), 45, i.wrapping_mul(2_654_435_761).wrapping_add(99)).catch(4).unwrap()).count()
        };
        assert!(rate_at(100) < rate_at(50) && rate_at(50) < rate_at(1));
    }
    #[test]
    fn run_attempts_and_basic_ball_rng_follow_source_order() {
        let d = Data::source();
        let mut slow = Mon::create_at_level(&d, 0, 3, [0; 6], [0; 6], 0).unwrap();
        let mut fast = Mon::create_at_level(&d, 3, 50, [31; 6], [0; 6], 0).unwrap();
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
        let player = Mon::create_at_level(&data, 0, 5, [31; 6], [0; 6], 0).unwrap();
        let target = Mon::create_at_level(&data, 1, 5, [0; 6], [0; 6], 0).unwrap();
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
    fn generation_three_move_types_select_physical_or_special_stats() {
        let data = Data::source();
        assert_eq!(data.moves["MOVE_SCRATCH"].move_type, 0);
        assert_eq!(data.moves["MOVE_EMBER"].move_type, 10);

        let mut attacker = Mon::create_at_level(&data, 0, 50, [0; 6], [0; 6], 0).unwrap();
        let mut defender = Mon::create_at_level(&data, 1, 50, [0; 6], [0; 6], 0).unwrap();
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
        let mut attacker = Mon::create_at_level(&data, 0, 50, [0; 6], [0; 6], 0).unwrap();
        let mut defender = Mon::create_at_level(&data, 1, 50, [0; 6], [0; 6], 0).unwrap();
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
    pub(crate) fn the_split_asks_the_move_and_firered_original_is_unchanged() {
        let data = Data::source();
        let missing: Vec<&String> = data.moves.iter().filter(|(_, m)| m.category.is_none()).map(|(id, _)| id).collect();
        assert!(missing.is_empty(), "battle moves with no category: {missing:?}");
        let flips: Vec<&str> = data.moves.iter().filter(|(_, m)| m.power != 0 && is_physical(true, m) != is_physical(false, m)).map(|(id, _)| id.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        assert_eq!(flips, ["MOVE_GUST", "MOVE_RAZOR_LEAF", "MOVE_SWIFT", "MOVE_VINE_WHIP"]);
        // GUST with the split uses Sp. Atk: a strong special attacker hits harder than without it.
        let mut user = Mon::create_at_level(&data, 0, 20, [0; 6], [0; 6], 0).unwrap();
        user.stats[1] = 10;
        user.stats[4] = 200;
        let target = Mon::create_at_level(&data, 1, 20, [0; 6], [0; 6], 0).unwrap();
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
        let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("battle_all.json")).unwrap()).unwrap();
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
    pub(crate) fn the_modern_formula_gives_the_simulator_s_damage() {
        let data = Data::source().with_modern_numbers().unwrap();
        let mon = |n: &str| Mon::create_at_level(&data, data.species.iter().position(|s| s.name == n).unwrap(), 50, [31; 6], [0; 6], 0).unwrap();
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
            let base = base_damage_modern(&mon(a), &mon(d), power, ty, false, (2, 1), physical, 0, false, false, false);
            assert_eq!(modern_final(base * random / 100, stab, steps, false, 0), want, "{a} -> {d} {id}");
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
    pub(crate) fn a_modern_critical_hit_is_one_and_a_half_times() {
        let data = Data::source().with_modern_numbers().unwrap();
        let mon = |n: &str| Mon::create_at_level(&data, data.species.iter().position(|s| s.name == n).unwrap(), 50, [31; 6], [0; 6], 0).unwrap();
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
            let hit = |crit| modern_final(base_damage_modern(&mon(a), &mon(d), mv.power, mv.move_type, true, crit, is_physical(true, mv), 0, false, false, false), stab, steps, false, 0);
            assert_eq!(hit((3, 2)), want, "{id}");
            assert!(hit((2, 1)) > want, "{id}: FireRed's two times");
        }
    }

    /// MB-6 (D-303): paralysis halves SPEED with Modern's status rules and quarters it in FireRed; a burned user's
    /// physical hit is halved as a modifier after the type (rounded half down: 41 -> 20) with them, inside the
    /// formula without them.
    #[test]
    pub(crate) fn modern_paralysis_and_burn() {
        let data = Data::source();
        let mut m = Mon::create_at_level(&data, 0, 50, [31; 6], [0; 6], 0).unwrap();
        let speed = weather_speed(&m, 0, false);
        m.status = 1 << 6;
        assert_eq!(weather_speed(&m, 0, true), speed / 2);
        assert_eq!(weather_speed(&m, 0, false), speed / 4);
        assert_eq!(modern_final(41, false, 0, true, 0), 20);
        assert_eq!(modern_final(41, false, 0, false, 0), 41);
        let foe = Mon::create_at_level(&data, 1, 50, [31; 6], [0; 6], 0).unwrap();
        m.status = 1 << 4;
        let fire = base_damage_modern(&m, &foe, 80, 0, false, (2, 1), true, 0, false, false, false);
        let modern = base_damage_modern(&m, &foe, 80, 0, false, (2, 1), true, 0, false, true, false);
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

    /// OAK's lines are not the engine's to write in a world battle (FireRed: the first-battle gates are set for trainers 326..328 only, and the world's
    /// first rival battle gets its coaching from battle_director::oak_first_battle_start): a matchup logs nothing of its own; played to its end a
    /// later battle says nothing of OAK, the first battle says FireRed's HP bar lesson (`gText_InflictingDamageIsKey`, engine.rs healthbarupdate)
    /// once, page by page. (The practice rival battle writes its own two opening lines in field_screen::practice_rival; its test is
    /// the_rival_battle_is_the_players_own_starter_against_its_rival.)
    #[test]
    fn only_the_practice_rival_battle_has_oak_in_the_engines_log() {
        let data = Data::source();
        let build = |first: bool| {
            let mut b = Battle::from_matchup(&data, kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]), kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]), 5);
            b.is_wild = false;
            b.flags = 0;
            b.first_battle = first;
            b
        };
        let mut later = build(false);
        let mut first = build(true);
        assert!(later.log.is_empty() && first.log.is_empty(), "a matchup says nothing of its own: {:?} {:?}", later.log, first.log);
        // Played to the end: the first battle's HP bar prompt (engine.rs healthbarupdate: FireRed's gText_InflictingDamageIsKey, written when the
        // foe's HP bar first moves in a first battle) is the engine's one OAK text; a later battle has none of it.
        // The log holds one turn's lines (play starts each turn's anew): every turn's are kept here.
        let mut logs: [Vec<String>; 2] = [Vec::new(), Vec::new()];
        for (b, all) in [&mut later, &mut first].into_iter().zip(logs.iter_mut()) {
            for _ in 0..200 {
                if b.winner.is_some() {
                    break;
                }
                b.play(&data, 0).unwrap();
                all.extend(b.log.iter().cloned());
            }
            assert!(b.winner.is_some(), "the battle ended: {:?}", all);
        }
        let lesson = crate::engine::string_pages("gText_InflictingDamageIsKey", "");
        assert!(!lesson.is_empty());
        let said = |log: &[String]| log.iter().filter(|l| lesson.contains(l) || l.starts_with("OAK:")).cloned().collect::<Vec<_>>();
        assert_eq!(said(&logs[0]), Vec::<String>::new(), "a later battle says nothing of OAK: {:?}", logs[0]);
        assert_eq!(said(&logs[1]), lesson, "the first battle says FireRed's HP bar lesson, once, page by page: {:?}", logs[1]);
    }

    /// A kind of the released data by name, at a level, with these moves.
    fn kind(data: &Data, name: &str, level: u16, moves: &[&str]) -> Mon {
        let index = data.species.iter().position(|s| s.name == name).unwrap();
        let mut m = Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0).unwrap();
        m.moves = moves.iter().map(|s| s.to_string()).collect();
        m.pp = moves.iter().map(|s| data.moves[*s].pp).collect();
        m
    }

    /// TA-8, TA-5: through FireRed's own scripts on a real position. A wild Pokemon under SENSIBLE never uses the status move that cannot work on a
    /// sleeper while TACKLE can; a trainer with the foe on 1 HP always takes the move that knocks out, an expert every time and a beginner
    /// except on the one draw in four it errs.
    #[test]
    pub(crate) fn sensible_wild_and_smart_trainer_choices_follow_the_scripts() {
        let data = Data::source();
        let user = kind(&data, "Rattata", 20, &["MOVE_SLEEP_POWDER", "MOVE_TACKLE"]);
        let mut sleeper = kind(&data, "Pidgey", 10, &["MOVE_GROWL"]);
        sleeper.status = 3;
        let mut picks = [0; 2];
        for seed in 0..300 {
            let mut rng = Rng { state: seed, calls: 0 };
            picks[choose_sensible(&data, &user, &sleeper, &mut rng, false, AiView::default()).unwrap()] += 1;
        }
        assert_eq!(picks, [0, 300], "SLEEP POWDER at a sleeper is the turn BAD MOVE refuses");
        let user = kind(&data, "Rattata", 20, &["MOVE_GROWL", "MOVE_TACKLE"]);
        let mut weak = kind(&data, "Pidgey", 3, &["MOVE_GROWL"]);
        weak.hp = 1;
        let mut errs = 0;
        for seed in 0..400 {
            for level in [crate::ai_smart::Level::Expert, crate::ai_smart::Level::Beginner] {
                let mut rng = Rng { state: seed, calls: 0 };
                let slot = choose_smart(&data, &user, &weak, &mut rng, false, AiView::default(), level).unwrap();
                if level == crate::ai_smart::Level::Expert {
                    assert_eq!(slot, 1, "an expert takes the knock-out every time (seed {seed})");
                } else if slot != 1 {
                    errs += 1;
                }
            }
        }
        assert!(errs <= 400 / 3, "a beginner errs at most about one time in four: {errs}");
    }

    /// A SMART foe's switch is said in the turn's own log (the lines are not wiped by the turn's start), it chose no move that turn, the item
    /// lookup takes ITEM_ names only (id 19 is also RATTATA and FLY), and a trainer with no cure in the bag still heals.
    #[test]
    fn a_foe_trainer_s_item_plays_se_use_item_ahead_of_its_line() {
        // battle_scripts_2.s BattleScript_AIUseFullRestoreOrHpHeal, BattleScript_AIUseStatRestore, BattleScript_AIUseXstat: playse SE_USE_ITEM, then "{TRAINER} used {ITEM}!".
        use crate::ai_smart::{Level, Rules};
        let data = Data::source();
        let mut b = Battle::from_matchup(&data, kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]), kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]), 5);
        b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level: Level::Expert };
        b.is_wild = false;
        b.foe_label = "LEADER TEST".into();
        b.mons[1].hp = b.mons[1].stats[0] / 5;
        b.foe_items = vec![FoeItem::from_constant("ITEM_HYPER_POTION").unwrap()];
        assert!(b.foe_acts(&data).unwrap());
        let events = b.show_events();
        let used = events.iter().position(|e| matches!(e, ShowEvent::Line { id: Some(id), .. } if id == "STRINGID_TRAINER1USEDITEM")).expect("the line");
        assert!(matches!(&events[used - 1], ShowEvent::Effect { name } if name == "SE_USE_ITEM"), "the sound is the event just before the line: {:?}", &events[used.saturating_sub(2)..=used]);
    }

    #[test]
    fn a_smart_foes_switch_is_said_and_its_items_are_looked_up_by_item_names() {
        use crate::ai_smart::{Level, Rules};
        let data = Data::source();
        let player = kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]);
        let foe = kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]);
        let mut b = Battle::from_matchup(&data, player, foe, 5);
        b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level: Level::Expert };
        b.foe_label = "LEADER TEST".into();
        b.is_wild = false;
        b.foe_bench = vec![kind(&data, "Squirtle", 30, &["MOVE_WATER_GUN"])];
        b.play(&data, 0).unwrap();
        assert!(b.log.iter().any(|l| l.contains("withdrew PIKACHU")) && b.log.iter().any(|l| l.contains("sent out SQUIRTLE")), "{:?}", b.log);
        assert_eq!(b.chosen_move[1], None, "a foe that switched chose no move");
        for _ in 0..40 {
            let ids: std::collections::HashMap<String, u16> = [("SPECIES_RATTATA", 19), ("MOVE_FLY", 19), ("ITEM_FULL_RESTORE", 19), ("ITEM_POTION", 13)].iter().map(|(k, v)| (k.to_string(), *v)).collect();
            assert_eq!(FoeItem::from_id(&ids, 19).map(|i| i.name), Some("FULL RESTORE".to_string()));
        }
        // With only potions in the bag, a status the bag cannot cure does not stop the heal.
        let mut b = Battle::from_matchup(&data, kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]), kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]), 5);
        b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level: Level::Expert };
        b.is_wild = false;
        b.mons[1].status = 2; // asleep
        b.mons[1].hp = b.mons[1].stats[0] / 5;
        let before = b.mons[1].hp;
        b.foe_items = vec![FoeItem::from_constant("ITEM_HYPER_POTION").unwrap()];
        assert!(b.foe_acts(&data).unwrap() && b.mons[1].hp > before);
        // A trapped Pokemon does not switch.
        let mut b = Battle::from_matchup(&data, kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]), kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]), 5);
        b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level: Level::Expert };
        b.is_wild = false;
        b.foe_bench = vec![kind(&data, "Squirtle", 30, &["MOVE_WATER_GUN"])];
        b.mons[1].status2 |= 1 << 26; // MEAN LOOK
        assert!(!b.foe_acts(&data).unwrap());
    }

    /// POWER TRICK ends when its Pokemon goes back to the trainer's bench (Showdown's clearVolatile sets the species again, sim/pokemon.ts 1530
    /// and 1581): the bench keeps its own ATTACK and DEFENSE.
    #[test]
    fn a_foe_that_withdraws_goes_back_with_its_own_attack_and_defense() {
        use crate::ai_smart::{Level, Rules};
        let data = Data::source();
        let mut b = Battle::from_matchup(&data, kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]), kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]), 5);
        b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level: Level::Expert };
        b.is_wild = false;
        b.foe_bench = vec![kind(&data, "Squirtle", 30, &["MOVE_WATER_GUN"])];
        let own = b.mons[1].stats;
        assert_ne!(own[1], own[2]);
        b.mons[1].stats.swap(1, 2);
        b.mons[1].power_trick = true;
        assert!(b.foe_acts(&data).unwrap());
        assert_eq!((b.foe_bench[0].species.as_str(), b.foe_bench[0].stats, b.foe_bench[0].power_trick), ("Pikachu", own, false));
    }

    /// TA-10, TA-13 (comparison cases for FireRed's AI_TrySwitchOrUseItem): an expert whose only move cannot touch the foe leaves for the team
    /// mate that can, the turn goes to the switch and the bench takes its place; a seasoned trainer does the same, a beginner never; an expert
    /// at a fifth of its HP uses its potion once, a seasoned one does not, and nobody uses a bag it does not have.
    #[test]
    fn a_smart_trainer_switches_and_uses_items_by_its_level() {
        use crate::ai_smart::{Level, Rules};
        let data = Data::source();
        let build = |level: Level| {
            let player = kind(&data, "Sandshrew", 30, &["MOVE_SCRATCH"]);
            let foe = kind(&data, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"]);
            let mut b = Battle::from_matchup(&data, player, foe, 5);
            b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level };
            b.foe_label = "LEADER TEST".into();
            b.is_wild = false;
            b
        };
        for (level, switches) in [(Level::Expert, true), (Level::Seasoned, true), (Level::Beginner, false)] {
            let mut b = build(level);
            b.foe_bench = vec![kind(&data, "Squirtle", 30, &["MOVE_WATER_GUN"])];
            let acted = b.foe_acts(&data).unwrap();
            assert_eq!(acted, switches, "{level:?}");
            if switches {
                assert_eq!((b.mons[1].species.as_str(), b.foe_swap, b.foe_bench[0].species.as_str()), ("Squirtle", Some(0), "Pikachu"), "{level:?}");
                assert!(b.foe_switched_last);
                assert!(!b.foe_acts(&data).unwrap(), "never two switches in a row");
            }
        }
        for (level, uses) in [(Level::Expert, true), (Level::Seasoned, false)] {
            let mut b = build(level);
            b.mons[1].hp = b.mons[1].stats[0] / 5;
            let before = b.mons[1].hp;
            b.foe_items = vec![FoeItem::from_constant("ITEM_HYPER_POTION").unwrap()];
            assert_eq!(b.foe_acts(&data).unwrap(), uses, "{level:?}");
            assert_eq!(b.mons[1].hp > before, uses, "{level:?}");
            assert_eq!(b.foe_items.len(), usize::from(!uses), "{level:?}: the item is used up once");
        }
        let mut none = build(Level::Expert);
        none.mons[1].hp = 1;
        assert!(!none.foe_acts(&data).unwrap(), "no bag, no bench, nothing to do");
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
        let mine = b.log.iter().position(|l| *l == b.fainted_line(0));
        let foe = b.log.iter().position(|l| *l == b.fainted_line(1));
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

    /// Two sides that cannot hurt each other (each knows only GROWL and TAIL WHIP, with their full PP) still reach an end: every turn spends
    /// PP, and when it is gone both STRUGGLE (FireRed's HandleAction_UseMove: no usable move, gCurrentMove = MOVE_STRUGGLE; Showdown's
    /// getMoveRequestData answers `struggle` when every move is out of PP). A trainer's battle and a wild one, played with nothing else, end
    /// in under 200 turns, and no turn goes by with neither a PP spent nor a STRUGGLE.
    #[test]
    fn two_sides_that_cannot_hurt_each_other_end_in_under_200_turns() {
        let data = Data::source();
        for wild in [true, false] {
            let mut b = Battle::new(&data, 5);
            b.flags = 3;
            b.is_wild = wild;
            b.mons[0] = kind(&data, "Rattata", 15, &["MOVE_GROWL", "MOVE_TAIL_WHIP"]);
            b.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL", "MOVE_TAIL_WHIP"]);
            let (mut turns, mut struggled) = (0, false);
            while b.winner.is_none() && turns < 200 {
                let before: u32 = b.mons.iter().flat_map(|m| m.pp.iter()).map(|&p| u32::from(p)).sum();
                // A player picks a move with PP left, and with none left asks for the first (STRUGGLE).
                let slot = b.mons[0].pp.iter().position(|&p| p > 0).unwrap_or(0);
                b.play(&data, slot).unwrap_or_else(|e| panic!("wild {wild}, turn {turns}: {e}"));
                let after: u32 = b.mons.iter().flat_map(|m| m.pp.iter()).map(|&p| u32::from(p)).sum();
                struggled |= b.log.iter().any(|l| l.contains("used STRUGGLE!"));
                assert!(after < before || struggled, "wild {wild}, turn {turns}: nothing spent, nothing struggled");
                turns += 1;
            }
            assert!(b.winner.is_some(), "wild {wild}: no end in {turns} turns");
            assert!(struggled, "wild {wild}: the end came without STRUGGLE");
            assert!(turns < 200, "wild {wild}: {turns} turns");
        }
    }

    /// The same, with a trainer who has a bench and the AI to switch (no move of the one in front touches the player, the first case of
    /// AI_TrySwitchOrUseItem): over the whole battle it never withdraws on two turns running, and the battle still ends in under 200 turns.
    #[test]
    fn a_trainer_with_a_bench_never_switches_twice_running_and_the_battle_ends() {
        use crate::ai_smart::{Level, Rules};
        let data = Data::source();
        for level in [Level::Expert, Level::Seasoned] {
            let mut b = Battle::new(&data, 9);
            b.flags = 3;
            b.is_wild = false;
            b.smart_ai = Rules { smart_trainers: true, sensible_wild: false, level };
            b.foe_label = "TRAINER TEST".into();
            b.mons[0] = kind(&data, "Rattata", 15, &["MOVE_GROWL", "MOVE_TAIL_WHIP"]);
            b.mons[1] = kind(&data, "Pidgey", 15, &["MOVE_GROWL"]);
            b.foe_bench = vec![kind(&data, "Caterpie", 15, &["MOVE_STRING_SHOT"]), kind(&data, "Weedle", 15, &["MOVE_STRING_SHOT"])];
            let (mut turns, mut last_switched, mut switches) = (0, false, 0);
            while b.winner.is_none() && turns < 200 {
                let slot = b.mons[0].pp.iter().position(|&p| p > 0).unwrap_or(0);
                b.play(&data, slot).unwrap_or_else(|e| panic!("{level:?}, turn {turns}: {e}"));
                let switched = b.log.iter().any(|l| l.contains("withdrew"));
                assert!(!(switched && last_switched), "{level:?}: switched on turns {} and {turns} with nothing changed", turns - 1);
                switches += usize::from(switched);
                last_switched = switched;
                turns += 1;
            }
            assert!(b.winner.is_some(), "{level:?}: no end in {turns} turns ({switches} switches)");
            assert!(switches > 0, "{level:?}: the trainer never switched, so the rule was not tried");
            assert!(turns < 200, "{level:?}: {turns} turns");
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
        let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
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
        let user = kind(&data, "Rattata", 20, &["MOVE_TACKLE"]);
        let mut foe = kind(&data, "Pidgey", 10, &["MOVE_GROWL"]);
        foe.last_move = Some("MOVE_TACKLE".into());
        let base = AiView::default();
        // Every listed command runs.
        let args = |c: &str| -> Vec<&str> {
            match c {
                "end" | "get_how_powerful_move_is" | "get_move_power_from_result" | "get_move_type_from_result" | "get_target_type1" | "get_target_type2" | "get_user_type1" | "get_user_type2" | "get_weather" | "get_curr_move_type" | "get_move_effect_from_result" | "get_turn_count" | "get_considered_move_effect" => vec![],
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
        // The real order's TRICK ROOM and TAILWIND (order_speed): the slower user (30 against 40) goes first under TRICK ROOM; TAILWIND on the
        // user's side doubles it to 60, first again; both, 60 under TRICK ROOM is now the later one.
        assert!(branch(&data, &[("if_user_faster", &["YES"])], &swimmer, &quick, AiView { trick_room: true, ..base.clone() }));
        assert!(branch(&data, &[("if_user_faster", &["YES"])], &swimmer, &quick, AiView { tailwind: [true, false], ..base.clone() }));
        assert!(branch(&data, &[("if_target_faster", &["YES"])], &swimmer, &quick, AiView { tailwind: [true, false], trick_room: true, ..base.clone() }));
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
    }

    /// The view as the battle fills it: CLOUD NINE takes the weather away from the damage and the speed, never
    /// from get_weather.
    #[test]
    fn the_decisions_view_of_the_weather() {
        let data = Data::source();
        let mut b = Battle::new(&data, 4);
        b.flags = 3;
        b.weather = 1;
        let v = b.ai_view();
        assert_eq!((v.weather, v.damage_weather, v.speed_weather), (1, 1, 1));
        b.mons[0].ability = 13; // CLOUD NINE
        let v = b.ai_view();
        assert_eq!((v.weather, v.damage_weather, v.speed_weather), (1, 0, 0));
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

    /// BL-3221: the foe decides its move before the player's switch is played, as FireRed's opponent does (it chooses
    /// while the player does, against the Pokemon still in), the turn then makes that move against whoever came in,
    /// and nothing of it is carried into a later turn.
    #[test]
    fn the_foe_decides_before_the_player_s_switch_and_keeps_to_it() {
        let data = Data::source();
        let mut b = Battle::new(&data, 6);
        b.flags = 3;
        b.is_wild = false;
        b.mons[1] = kind(&data, "Pidgey", 20, &["MOVE_GROWL"]);
        b.mons[1].moves = vec!["MOVE_TACKLE".into(), "MOVE_GROWL".into()];
        b.mons[1].pp = vec![35, 40];
        b.foe_decides(&data).unwrap();
        let slot = b.foe_decided.expect("a trainer's Pokemon decided");
        assert_eq!(b.last_ai.as_ref().map(|a| a.slot), Some(slot), "by FireRed's decision scripts");
        let decided = b.mons[1].moves[slot].clone();
        // The player's switch: another Pokemon is in when the foe moves.
        b.mons[0] = kind(&data, "Rattata", 20, &["MOVE_TACKLE"]);
        b.enemy_turn(&data).unwrap();
        assert_eq!(b.chosen_move[1].as_deref(), Some(decided.as_str()), "the move decided before the switch is the one made");
        assert!(b.foe_decided.is_none(), "the decision is used up by its turn");
        // A battle that is over decides nothing.
        b.winner = Some(0);
        b.foe_decides(&data).unwrap();
        assert!(b.foe_decided.is_none());
    }

    /// M3 AI on the new engine: a trainer's decisions run for moves outside today's data (EXPLOSION here) and
    /// read the parties: CheckBadMove gives EXPLOSION -10 when the trainer has no one else standing and the
    /// player has (count_alive_pokemon), -1 when neither has (AI_CBM_Explosion, battle_ai_scripts.s 225-232).
    #[test]
    fn a_trainer_s_decisions_read_the_parties() {
        let data = Data::source();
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

    /// CH-3, CH-11 (d): the throw's lines are FireRed's text for their STRINGIDs, said by those ids: "{PLAYER} used
    /// {ITEM}!" first, then the caught line or one of the four break-out lines (gBallEscapeStringIds), or against a trainer
    /// "The TRAINER blocked the BALL!" and "Don't be a thief!" (BattleScript_TrainerBallBlock).
    #[test]
    fn the_throw_says_firered_s_lines_by_their_ids() {
        const ESCAPES: [(&str, &str); 4] = [
            ("Oh, no! The POKéMON broke free!", "STRINGID_PKMNBROKEFREE"),
            ("Aww! It appeared to be caught!", "STRINGID_ITAPPEAREDCAUGHT"),
            ("Aargh! Almost had it!", "STRINGID_AARGHALMOSTHADIT"),
            ("Shoot! It was so close, too!", "STRINGID_SHOOTSOCLOSE"),
        ];
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        let lines = |b: &Battle| -> Vec<(String, Option<String>)> {
            b.show_events().into_iter().filter_map(|e| if let ShowEvent::Line { text, id } = e { Some((text, id)) } else { None }).collect()
        };
        let (mut escapes, mut caught) = ([false; 4], false);
        for seed in 0..600 {
            let mut b = Battle::wild(&d, me.clone(), foe.clone(), 60, seed);
            let start = lines(&b).len();
            let won = b.throw_ball(4, "RED", "POKé BALL").unwrap();
            let said = lines(&b).split_off(start);
            assert_eq!(said[0], ("RED used POKé BALL!".to_string(), Some("STRINGID_PLAYERUSEDITEM".to_string())));
            let last = said.last().unwrap();
            if won {
                caught = true;
                assert_eq!(*last, (format!("Gotcha! {} was caught!", b.mons[1].name), Some("STRINGID_GOTCHAPKMNCAUGHT".to_string())));
            } else {
                let at = ESCAPES.iter().position(|(_, id)| Some(*id) == last.1.as_deref()).unwrap_or_else(|| panic!("{last:?}"));
                assert_eq!(last.0, ESCAPES[at].0);
                escapes[at] = true;
            }
        }
        assert!(caught && escapes.iter().all(|e| *e), "every ending was met: {caught} {escapes:?}");
        // The lines come from FireRed's table (gBallEscapeStringIds), one by the number of shakes.
        let data = crate::engine::active().unwrap();
        for (shakes, (text, id)) in ESCAPES.iter().enumerate() {
            assert_eq!(Battle::break_out_line(data, shakes as u8), Some((text.to_string(), id.to_string())));
        }
        // A trainer's Pokemon: the used line, then the two lines of BattleScript_TrainerBallBlock, the ball spent, no catch.
        let mut t = Battle::new(&d, 3);
        let start = lines(&t).len();
        assert!(!t.throw_ball(2, "RED", "ULTRA BALL").unwrap());
        assert_eq!(
            lines(&t).split_off(start),
            [
                ("RED used ULTRA BALL!", "STRINGID_PLAYERUSEDITEM"),
                ("The TRAINER blocked the BALL!", "STRINGID_TRAINERBLOCKEDBALL"),
                ("Don't be a thief!", "STRINGID_DONTBEATHIEF"),
            ]
            .map(|(t, i)| (t.to_string(), Some(i.to_string())))
        );
        assert!(!t.caught && t.winner.is_none());
    }

    /// The old man's lesson (BattleScript_OldManThrowBall, Cmd_handleballthrow's BATTLE_TYPE_OLD_MAN_TUTORIAL branch): his line,
    /// the throw, three shakes, the click, "Gotcha!" with its pause, and the catch always succeeds, whatever the foe and the seed.
    #[test]
    fn the_old_man_always_catches_and_says_his_own_lines() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        for seed in 0..200 {
            let mut b = Battle::wild(&d, me.clone(), foe.clone(), 3, seed);
            let calls = b.rng.calls;
            b.scripted_throw(&ScriptedThrow { used: "STRINGID_OLDMANUSEDITEM", shakes: 3, caught: "STRINGID_GOTCHAPKMNCAUGHT2", pause_frames: 127 }, 4, "POKé BALL").unwrap();
            assert_eq!((b.caught, b.winner, b.rng.calls), (true, Some(0), calls), "caught with no roll, seed {seed}");
            let events = b.show_events();
            let lines: Vec<(String, Option<String>)> = events.iter().filter_map(|e| if let ShowEvent::Line { text, id } = e { Some((text.clone(), id.clone())) } else { None }).collect();
            assert!(lines.contains(&("The old man used POKé BALL!".to_string(), Some("STRINGID_OLDMANUSEDITEM".to_string()))));
            assert_eq!(lines.last().unwrap(), &(format!("Gotcha! {} was caught!", b.mons[1].name), Some("STRINGID_GOTCHAPKMNCAUGHT2".to_string())));
            let kinds: Vec<&ShowEvent> = events.iter().filter(|e| !matches!(e, ShowEvent::Line { .. })).collect();
            assert!(matches!(kinds[..], [ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallClick, ShowEvent::Pause { frames: 127 }]), "{kinds:?}");
        }
    }

    /// CH-7, CT-1: each of the twelve balls' own factor (tenths), FireRed's (battle_script_commands.c 9505-9556, 808-814),
    /// with the conditions that move them; the SAFARI BALL waits for the Safari Zone.
    #[test]
    fn each_of_the_twelve_balls_has_its_own_factor() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let foe = |level| Mon::create_at_level(&d, 3, level, [31; 6], [0; 6], 0).unwrap();
        let mut b = Battle::wild(&d, me.clone(), foe(20), 45, 1);
        b.turn = 3;
        let plain: Vec<Option<u32>> = (1..=12).map(|ball| b.ball_multiplier(ball).ok()).collect();
        assert_eq!(plain, [10, 20, 15, 10].map(Some).into_iter().chain([None]).chain([10, 10, 20, 10, 13, 10, 10].map(Some)).collect::<Vec<_>>());
        b.catch_context = CatchContext { target_is_water_or_bug: true, underwater: true, target_previously_caught: true, ..CatchContext::default() };
        assert_eq!([6, 7, 9].map(|ball| b.ball_multiplier(ball).unwrap()), [30, 35, 30]);
        let mut old = Battle::wild(&d, me.clone(), foe(45), 45, 1);
        old.turn = 40;
        assert_eq!([8, 10].map(|ball| old.ball_multiplier(ball).unwrap()), [10, 40], "NEST BALL from level 40 on; TIMER BALL at most x4");
        assert!(b.ball_multiplier(13).is_err());
    }

    /// CH-11 (g): battler's catching_test.rs case "cannot_throw_ball_at_semi_invulnerable_mon" is different in FireRed:
    /// Cmd_handleballthrow (battle_script_commands.c 9463-9615) asks nothing of the target's status3, so a ball thrown at
    /// a Pokemon in the air, underground or underwater is thrown, and caught by the same rule.
    #[test]
    fn a_ball_thrown_at_a_pokemon_in_the_air_is_thrown_as_firered_does() {
        let d = Data::source();
        let me = Mon::create_at_level(&d, 0, 20, [31; 6], [0; 6], 0).unwrap();
        let mut foe = Mon::create_at_level(&d, 3, 20, [31; 6], [0; 6], 0).unwrap();
        (foe.hp, foe.status) = (1, 2);
        for flag in [1u32 << 6, 1 << 7, 1 << 18] {
            let mut foe = foe.clone();
            foe.status3 |= flag;
            let mut b = Battle::wild(&d, me.clone(), foe, 255, 9);
            assert!(b.throw_ball(4, "RED", "POKé BALL").unwrap(), "status3 {flag:#x}");
        }
    }
}
