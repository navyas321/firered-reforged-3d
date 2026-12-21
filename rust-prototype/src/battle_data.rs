//! FireRed's whole battle data for the new engine (BL-3039 M1, design BATTLE-every-move-in-one-go.md EM-1 to
//! EM-3): every move, move effect and its battle script, every kind, ability and hold effect, as
//! `tools/import_battle_all.py` reads them from the decompilation into `data/battle_all.json`. Nothing here
//! plays a battle yet; today's rules still read `data/battle.json` (M2 runs the scripts, M4 switches over).
use serde::Deserialize;
use std::collections::HashMap;

/// One move as FireRed's `gBattleMoves` has it.
#[derive(Clone, Debug, Deserialize)]
pub struct Move {
    pub effect: String,
    pub power: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub accuracy: u32,
    pub pp: u32,
    #[serde(rename = "secondaryEffectChance")]
    pub secondary_chance: u32,
    pub target: String,
    pub priority: i32,
    /// The move's flags (contact, Protect, Mirror Move, King's Rock...); empty for none.
    #[serde(default, deserialize_with = "flags")]
    pub flags: Vec<String>,
    /// MA-3 part 1 (MM-5): Modern-only fields of an added move's row, read at the FireRed command that already decides
    /// that point; FireRed's own rows never carry them. A sure critical hit (critcalc).
    #[serde(default)]
    pub will_crit: bool,
    /// It lifts the target's PROTECT and hits (where PROTECT stops the move).
    #[serde(default)]
    pub breaks_protect: bool,
    /// "def": a special move against the target's DEFENSE (the damage's defending stat).
    #[serde(default)]
    pub defensive_stat: Option<String>,
    /// "target": the damage uses the target's ATTACK and its stages (the attacking stat).
    #[serde(default)]
    pub offensive_pokemon: Option<String>,
    /// A frozen target thaws as the hit lands (MOVEEND_DEFROST).
    #[serde(default)]
    pub thaws_target: bool,
    /// An added trapping move's own line (ADDED_LINES), chosen by the move as gTrappingMoves does.
    #[serde(default)]
    pub trap_line: Option<String>,
    /// MA-3 part 2 (MM-4: FireRed's effects given parameters): stat changes run after the move's script, each with
    /// FireRed's own stat lines (the first change of a status move is its FireRed effect's).
    #[serde(default)]
    pub extra_stat_changes: Vec<StatChange>,
    /// MA-3 part 2b: a second secondary rolled apart after the script (the fangs' flinch).
    #[serde(default)]
    pub extra_secondaries: Vec<ExtraSecondary>,
    /// MA-3 part 2b: the drain's share [numerator, denominator] where it is not a half (DRAINING KISS 3/4).
    #[serde(default)]
    pub drain: Option<[i64; 2]>,
    /// MA-3 part 2b: the recoil's share where it is not FireRed's (HEAD SMASH 1/2).
    #[serde(default)]
    pub recoil: Option<[i64; 2]>,
    /// D-374 CLEAR SMOG: after the hit, the target's stat changes are cleared.
    #[serde(default)]
    pub clear_target_stages: bool,
    /// D-374 ROOST: after the heal, the user's FLYING type is set aside until the turn ends.
    #[serde(default)]
    pub roost: bool,
    /// D-374, family 5: a test before the move ("target_attacking": SUCKER PUNCH).
    #[serde(default)]
    pub test: Option<String>,
    /// D-374 (added-moves-swaps-splits): what the move does, by name (EFFECT_MODERN_OWN's `modernown` command reads it: "power_swap",
    /// "guard_swap", "power_split", "guard_split", "worry_seed", "soak", "reflect_type").
    #[serde(default)]
    pub own: Option<String>,
    /// D-374: its own line (ADDED_LINES) in place of its FireRed effect's main one (CELEBRATE's for SPLASH's "But
    /// nothing happened!", STEALTH ROCK's for SPIKES' "SPIKES were scattered").
    #[serde(default)]
    pub line: Option<String>,
    /// D-374, family 2: the side condition it sets in place of SPIKES' layer ("stealthrock").
    #[serde(default)]
    pub side_condition: Option<String>,
    /// D-374 (design 2b): it goes through a SUBSTITUTE (the simulator's bypasssub: the sound moves). Modern only: an
    /// added row carries it, and Modern's numbers give it to FireRed's own sound moves.
    #[serde(default)]
    pub bypass_substitute: bool,
    /// D-374 (MM-5): after a hit that worked, the user leaves for the one chosen (U-TURN, VOLT SWITCH).
    #[serde(default)]
    pub self_switch: bool,
    /// D-374 (MM-5): after a hit that worked, the target is forced out (DRAGON TAIL, CIRCLE THROW).
    #[serde(default)]
    pub force_switch: bool,
    /// added-moves-formula: the name of the power or hit formula the engine reads for this row ("acrobatics", "electro_ball", "hex",
    /// "freeze_dry", "hurricane"...; calculate_base_damage, the accuracy and the type tests).
    #[serde(default)]
    pub formula: Option<String>,
    /// added-moves-formula: what the move does after it ("fell_stinger", "smack_down", "autotomize"; row_after).
    #[serde(default)]
    pub after: Option<String>,
    /// added-moves-formula-rest: the move thaws its frozen user as it is used (the simulator's `defrost` flag: BURN UP).
    #[serde(default)]
    pub thaws_user: bool,
    /// D-1280 AXE KICK (moves.ts axekick onMoveFail): the move was used and reached no target, so the user loses this share [numerator, denominator] of its most HP
    /// (row_after, BattleScript_ModernCrash). Absent on every FireRed row.
    #[serde(default)]
    pub crash: Option<[i64; 2]>,
}

fn flags<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    // One flag is a string, several a list, none the number 0.
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::String(s) => vec![s],
        serde_json::Value::Array(a) => a.into_iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => vec![],
    })
}

/// A move effect and the battle script that runs it.
#[derive(Clone, Debug, Deserialize)]
pub struct Effect {
    pub name: String,
    pub script: String,
}

/// FireRed's whole battle data.
#[derive(Clone, Debug, Deserialize)]
pub struct BattleData {
    pub revision: String,
    pub moves: HashMap<String, Move>,
    pub effects: Vec<Effect>,
    /// Script labels: the index of their first instruction.
    pub labels: HashMap<String, usize>,
    /// The battle scripts' instructions in order: the command and its arguments as written.
    pub instructions: Vec<(String, Vec<String>)>,
    /// Each kind's species info, field by field as the decompilation writes it.
    pub species: HashMap<String, HashMap<String, serde_json::Value>>,
    /// Level-up moves by the learnset's name (`Bulbasaur`, ...): (level, move).
    pub learnsets: HashMap<String, Vec<(u32, String)>>,
    pub abilities: Vec<String>,
    pub hold_effects: Vec<String>,
    /// Items with a hold effect: (hold effect, its parameter).
    pub item_holds: HashMap<String, (String, i64)>,
    /// The battle's lines by STRINGID, with FireRed's placeholders and control codes as written.
    pub strings: HashMap<String, String>,
    /// Each move's name as the battle shows it.
    #[serde(default)]
    pub move_names: HashMap<String, String>,
    /// The id tables printfromtable picks from (gMissStringIds and the like).
    pub string_tables: HashMap<String, Vec<String>>,
    /// gTypeEffectiveness in its order (attacking type, defending type, TYPE_MUL_*), with the TYPE_FORESIGHT marker.
    #[serde(default)]
    pub type_effectiveness: Vec<[String; 3]>,
}

/// One of a row's extra stat changes (MA-3 part 2): FireRed's stat id (STAT_ATK 1 ... STAT_EVASION 7), the stages,
/// the user's or the target's, and the chance in a hundred (0: every time the move works).
#[derive(Clone, Debug, Deserialize)]
pub struct StatChange {
    pub stat: u8,
    pub stages: i8,
    pub user: bool,
    pub chance: u8,
}

/// A second secondary effect of a row (MA-3 part 2b): "flinch" and its chance in a hundred.
#[derive(Clone, Debug, Deserialize)]
pub struct ExtraSecondary {
    pub effect: String,
    pub chance: u8,
}

/// gTrappingMoves (src/battle_script_commands.c): the order gWrappedStringIds' lines follow.
pub const FIRERED_TRAPPING: [&str; 6] = ["MOVE_BIND", "MOVE_WRAP", "MOVE_FIRE_SPIN", "MOVE_CLAMP", "MOVE_WHIRLPOOL", "MOVE_SAND_TOMB"];

/// K-8 (design 0.7.0-battle-comforts-and-wording.md): the lines the game adds for things FireRed does not have, in one
/// list with the reason for each. FireRed's style: its placeholders, capitals for moves, a break where its box breaks.
pub const ADDED_LINES: &[(&str, &str, &str)] = &[
    (
        "STRINGID_MODERN_POWER_TRICK",
        "{B_ATK_NAME_WITH_PREFIX} switched its\\nATTACK and DEFENSE!",
        "POWER TRICK (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_AFTER_YOU",
        "{B_DEF_NAME_WITH_PREFIX} took the\\nkind offer!",
        "AFTER YOU (Modern's added moves, added-moves-swaps-splits): the simulator's line is 'took the kind offer'",
    ),
    (
        "STRINGID_MODERN_QUASH",
        "{B_DEF_NAME_WITH_PREFIX}'s move was\\npostponed!",
        "QUASH (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_SIMPLE_BEAM",
        "{B_DEF_NAME_WITH_PREFIX} acquired\\nSIMPLE!",
        "SIMPLE BEAM (Modern's added moves, added-moves-swaps-splits): the ability it gives",
    ),
    (
        "STRINGID_MODERN_ENTRAINMENT",
        "{B_DEF_NAME_WITH_PREFIX} acquired\\n{B_DEF_ABILITY}!",
        "ENTRAINMENT (Modern's added moves, added-moves-swaps-splits): the user's ability, which the target now has",
    ),
    (
        "STRINGID_MODERN_ALLY_SWITCH",
        "{B_ATK_NAME_WITH_PREFIX} and\\n{B_DEF_NAME_WITH_PREFIX} switched places!",
        "ALLY SWITCH (Modern's added moves): the simulator's line when the two allies trade places (swapPosition, '-swap')",
    ),
    (
        "STRINGID_MODERN_GASTRO_ACID",
        "{B_DEF_NAME_WITH_PREFIX}'s ability\\nwas suppressed!",
        "GASTRO ACID (Modern's added moves): the simulator's line when the ability is suppressed (the volatile gastroacid's onStart, '-endability')",
    ),
    (
        "STRINGID_MODERN_POWER_SWAP",
        "{B_ATK_NAME_WITH_PREFIX} swapped its\\nATTACK/SP. ATK changes!",
        "POWER SWAP (Modern's added moves, added-moves-swaps-splits): FireRed has no move that swaps stat changes",
    ),
    (
        "STRINGID_MODERN_GUARD_SWAP",
        "{B_ATK_NAME_WITH_PREFIX} swapped its\\nDEFENSE/SP. DEF changes!",
        "GUARD SWAP (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_POWER_SPLIT",
        "{B_ATK_NAME_WITH_PREFIX} shared its\\npower with the target!",
        "POWER SPLIT (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_GUARD_SPLIT",
        "{B_ATK_NAME_WITH_PREFIX} shared its\\nguard with the target!",
        "GUARD SPLIT (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_WORRY_SEED",
        "{B_DEF_NAME_WITH_PREFIX} acquired\\nINSOMNIA!",
        "WORRY SEED (Modern's added moves, added-moves-swaps-splits): the ability it gives",
    ),
    (
        "STRINGID_MODERN_ELECTRIC_TERRAIN",
        "An electric current runs across\nthe battlefield!",
        "ELECTRIC TERRAIN set (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_GRASSY_TERRAIN",
        "Grass grew to cover\nthe battlefield!",
        "GRASSY TERRAIN set (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_MISTY_TERRAIN",
        "Mist swirled about\nthe battlefield!",
        "MISTY TERRAIN set (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_ELECTRIC_TERRAIN_ENDS",
        "The electric current disappeared\nfrom the battlefield.",
        "ELECTRIC TERRAIN ended (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_GRASSY_TERRAIN_ENDS",
        "The grass disappeared from\nthe battlefield.",
        "GRASSY TERRAIN ended (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_MISTY_TERRAIN_ENDS",
        "The mist disappeared from\nthe battlefield.",
        "MISTY TERRAIN ended (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_ELECTRIC_TERRAIN_PROTECTS",
        "{B_EFF_NAME_WITH_PREFIX} surrounds itself\nwith electrified terrain!",
        "ELECTRIC TERRAIN keeping a grounded battler awake (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_MISTY_TERRAIN_PROTECTS",
        "{B_EFF_NAME_WITH_PREFIX} surrounds itself\nwith a protective mist!",
        "MISTY TERRAIN keeping a grounded battler from a status (Modern's added moves, added-moves-terrains)",
    ),
    (
        "STRINGID_MODERN_TRICK_ROOM",
        "{B_ATK_NAME_WITH_PREFIX} twisted\\nthe dimensions!",
        "TRICK ROOM set (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_TRICK_ROOM_ENDS",
        "The twisted dimensions\\nreturned to normal!",
        "TRICK ROOM ended (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_GRAVITY",
        "Gravity intensified!",
        "GRAVITY set (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_GRAVITY_FALLS",
        "{B_DEF_NAME_WITH_PREFIX} fell from the sky\\ndue to the gravity!",
        "GRAVITY bringing a battler in the air down (Modern's added moves, added-moves-rooms-gravity-tailwind; moves.ts 7787-7810 onFieldStart's '-activate', said in Showdown's own words)",
    ),
    (
        "STRINGID_MODERN_GRAVITY_ENDS",
        "Gravity returned to normal!",
        "GRAVITY ended (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_MAGIC_ROOM",
        "It created a bizarre area in\\nwhich POKéMON's held items\\llose their effects!",
        "MAGIC ROOM set (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_MAGIC_ROOM_ENDS",
        "Magic Room wore off, and\\nheld items' effects\\lreturned to normal!",
        "MAGIC ROOM ended (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_WONDER_ROOM",
        "It created a bizarre area in\\nwhich DEFENSE and SP. DEF\\lstats are swapped!",
        "WONDER ROOM set (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_WONDER_ROOM_ENDS",
        "Wonder Room wore off, and\\nDEFENSE and SP. DEF stats\\lreturned to normal!",
        "WONDER ROOM ended (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_TAILWIND",
        "The Tailwind blew from\\nbehind {B_ATK_PREFIX2} team!",
        "TAILWIND set (Modern's added moves, added-moves-rooms-gravity-tailwind): the side named by the user's",
    ),
    (
        "STRINGID_MODERN_TAILWIND_ENDS",
        "{B_ATK_PREFIX2} team's Tailwind\\npetered out!",
        "TAILWIND ended (Modern's added moves, added-moves-rooms-gravity-tailwind)",
    ),
    (
        "STRINGID_MODERN_CANT_GRAVITY",
        "{B_ACTIVE_NAME_WITH_PREFIX} can't use\\n{B_CURRENT_MOVE} because of gravity!",
        "A move GRAVITY forbids (Modern's added moves, added-moves-rooms-gravity-tailwind): Showdown's 'cant ... move: Gravity'",
    ),
    (
        "STRINGID_MODERN_SOAK",
        "{B_DEF_NAME_WITH_PREFIX} transformed\\ninto the WATER type!",
        "SOAK (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_SMACK_DOWN",
        "{B_DEF_NAME_WITH_PREFIX} fell straight\\ndown!",
        "SMACK DOWN grounding its target (Modern's added moves, added-moves-formula)",
    ),
    (
        "STRINGID_MODERN_AUTOTOMIZE",
        "{B_ATK_NAME_WITH_PREFIX} became\\nnimble!",
        "AUTOTOMIZE lightening its user (Modern's added moves, added-moves-formula)",
    ),
    (
        "STRINGID_MODERN_STEAL_EAT",
        "{B_ATK_NAME_WITH_PREFIX} stole and ate its\\ntarget's {B_LAST_ITEM}!",
        "BUG BITE and PLUCK taking and eating the target's berry (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_FLING",
        "{B_ATK_NAME_WITH_PREFIX} flung its\\n{B_LAST_ITEM}!",
        "FLING throwing its held item (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_SPIKY_SHIELD_HURT",
        "{B_ATK_NAME_WITH_PREFIX} was hurt\\nby the SPIKY SHIELD!",
        "SPIKY SHIELD punishing a contact move (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_SNOW_STARTED",
        "It started to snow!",
        "SNOWSCAPE and CHILLY RECEPTION starting snow (Modern's added moves, D-1280)",
    ),
    (
        "STRINGID_MODERN_SNOW_CONTINUES",
        "Snow continues to fall.",
        "snow at a turn's end (Modern's added moves, D-1280)",
    ),
    (
        "STRINGID_MODERN_SNOW_STOPPED",
        "The snow stopped.",
        "snow ending (Modern's added moves, D-1280)",
    ),
    (
        "STRINGID_MODERN_CHILLY_JOKE",
        "{B_ATK_NAME_WITH_PREFIX} is preparing to tell\\na chillingly bad joke!",
        "CHILLY RECEPTION's joke, said as it is chosen (Modern's added moves, D-1280)",
    ),
    (
        "STRINGID_MODERN_QUICK_GUARD",
        "QUICK GUARD protected\\n{B_ATK_NAME_WITH_PREFIX}'s team!",
        "QUICK GUARD going up (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_WIDE_GUARD",
        "WIDE GUARD protected\\n{B_ATK_NAME_WITH_PREFIX}'s team!",
        "WIDE GUARD going up (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_AURORA_VEIL",
        "AURORA VEIL made {B_ATK_NAME_WITH_PREFIX}'s\\nteam stronger against attacks!",
        "AURORA VEIL going up (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_LASER_FOCUS",
        "{B_ATK_NAME_WITH_PREFIX} concentrated\\nintensely!",
        "LASER FOCUS (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_AQUA_RING",
        "{B_ATK_NAME_WITH_PREFIX} surrounded itself\\nwith a veil of water!",
        "AQUA RING (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_QUICK_GUARD_BLOCK",
        "QUICK GUARD protected\\n{B_DEF_NAME_WITH_PREFIX}!",
        "QUICK GUARD's block (the simulator's data/text/moves.ts quickguard block, outside the in-tree pin)",
    ),
    (
        "STRINGID_MODERN_WIDE_GUARD_BLOCK",
        "WIDE GUARD protected\\n{B_DEF_NAME_WITH_PREFIX}!",
        "WIDE GUARD's block (the simulator's data/text/moves.ts wideguard block, outside the in-tree pin)",
    ),
    (
        "STRINGID_MODERN_AQUA_RING_HEAL",
        "A veil of water restored\\n{B_ATK_NAME_WITH_PREFIX}'s HP!",
        "AQUA RING's heal at the turn's end (the simulator's data/text/moves.ts aquaring heal, outside the in-tree pin)",
    ),
    (
        "STRINGID_MODERN_STICKY_WEB",
        "A sticky web spreads out\\non the foe's side!",
        "STICKY WEB going up (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_TOXIC_SPIKES",
        "Poison spikes were scattered\\non the ground around the foe's team!",
        "TOXIC SPIKES going up (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_SHED_TAIL",
        "{B_ATK_NAME_WITH_PREFIX} shed its tail\\nto create a decoy!",
        "SHED TAIL (Modern's added moves, D-1280): the simulator's '-start ... Substitute' of the move, said in FireRed's style",
    ),
    (
        "STRINGID_MODERN_STICKY_WEB_HIT",
        "{B_SCR_ACTIVE_NAME_WITH_PREFIX} was caught\\nin a sticky web!",
        "STICKY WEB at a send-in (Modern's added moves, added-moves-shields-guards)",
    ),
    (
        "STRINGID_MODERN_HAZARD_GONE",
        "{B_ATK_PREFIX1}'s {B_BUFF1}\\ndisappeared!",
        "A hazard taken off a side (the simulator's '-sideend' from DEFOG or a POISON send-in on TOXIC SPIKES), said as FireRed's sText_PkmnsXWoreOff says a side's REFLECT wearing off",
    ),
    (
        "STRINGID_MODERN_MAGNET_RISE",
        "{B_ATK_NAME_WITH_PREFIX} levitated with\\nelectromagnetism!",
        "MAGNET RISE (Modern's added moves, added-moves-rest)",
    ),
    (
        "STRINGID_MODERN_MAGNET_RISE_ENDS",
        "{B_ATK_NAME_WITH_PREFIX}'s electromagnetism\\nwore off!",
        "MAGNET RISE ending (Modern's added moves, added-moves-rest)",
    ),
    (
        "STRINGID_MODERN_HP_RESTORED",
        "{B_ATK_NAME_WITH_PREFIX} had its\\nHP restored.",
        "A move's heal (the simulator's data/text/default.ts 79, heal; outside the in-tree pin)",
    ),
    (
        "STRINGID_MODERN_HEALING_WISH_TRUE",
        "The healing wish came true\\nfor {B_SCR_ACTIVE_NAME_WITH_PREFIX}!",
        "HEALING WISH reaching its place (Modern's added moves, added-moves-rest)",
    ),
    (
        "STRINGID_MODERN_BURN_ITEM",
        "{B_DEF_NAME_WITH_PREFIX}'s {B_LAST_ITEM}\\nwas burned up!",
        "INCINERATE burning up the target's berry (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_PHANTOM_FORCE_CHARGE",
        "{B_ATK_NAME_WITH_PREFIX} vanished\\ninstantly!",
        "PHANTOM FORCE's first turn (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_BURN_UP",
        "{B_ATK_NAME_WITH_PREFIX} burned\\nitself out!",
        "BURN UP taking its user's FIRE type (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_THROAT_CHOP",
        "The effects of THROAT CHOP prevent\\n{B_ATK_NAME_WITH_PREFIX} from using certain moves!",
        "THROAT CHOP stopping a sound move (Modern's added moves, added-moves-formula-rest)",
    ),
    (
        "STRINGID_MODERN_REFLECT_TYPE",
        "{B_ATK_NAME_WITH_PREFIX} became the same\\ntype as {B_DEF_NAME_WITH_PREFIX}!",
        "REFLECT TYPE (Modern's added moves, added-moves-swaps-splits)",
    ),
    (
        "STRINGID_MODERN_TRAP_INFESTATION",
        "{B_DEF_NAME_WITH_PREFIX} was infested\\nby {B_ATK_NAME_WITH_PREFIX}!",
        "INFESTATION's trap (Modern's added moves, MA-3): FireRed's trap lines each name their own move",
    ),
    (
        "STRINGID_MODERN_FELL_FOR_FEINT",
        "{B_DEF_NAME_WITH_PREFIX} fell for\\nthe FEINT!",
        "FEINT lifting PROTECT (Modern's added moves, MA-3): FireRed has no move that does",
    ),
    (
        "STRINGID_MODERN_CLEAR_SMOG",
        "{B_DEF_NAME_WITH_PREFIX}'s stat changes\\nwere removed!",
        "CLEAR SMOG's clearing (Modern's added moves, D-374): FireRed's HAZE line is for everyone",
    ),
    (
        "STRINGID_MODERN_CELEBRATE",
        "Congratulations!",
        "CELEBRATE (Modern's added moves, D-374): its line in place of SPLASH's",
    ),
    (
        "STRINGID_MODERN_STEALTH_ROCK",
        "Pointed stones float in the air\\naround {B_DEF_NAME_WITH_PREFIX}'s team!",
        "STEALTH ROCK set (Modern's added moves, D-374)",
    ),
    (
        "STRINGID_MODERN_STEALTH_ROCK_HURT",
        "Pointed stones dug into\\n{B_SCR_ACTIVE_NAME_WITH_PREFIX}!",
        "STEALTH ROCK at a send-in (Modern's added moves, D-374)",
    ),
    (
        "STRINGID_MODERN_MOLD_BREAKER",
        "{B_SCR_ACTIVE_NAME_WITH_PREFIX} breaks\nthe mold!",
        "MOLD BREAKER as it comes in (the Mega Evolutions' abilities, G2): FireRed has no such ability",
    ),
    (
        "STRINGID_MODERN_MEGA_REACT",
        "{B_ATK_NAME_WITH_PREFIX}'s {B_BUFF1} is\\nreacting to\\p{B_BUFF2}'s\\nKEY STONE!",
        "A Mega Evolution begins (MG-11, G2): FireRed has no Mega Evolution; the later games' line in FireRed's letter case",
    ),
    (
        "STRINGID_MODERN_MEGA_DONE",
        "{B_ATK_NAME_WITH_PREFIX} has Mega Evolved\\ninto {B_BUFF1}!",
        "A Mega Evolution is done (MG-11, G2): the later games' line in FireRed's letter case",
    ),
    (
        "STRINGID_MODERN_FRISK",
        "{B_ATK_NAME_WITH_PREFIX} frisked {B_DEF_NAME_WITH_PREFIX}\nand found its {B_LAST_ITEM}!",
        "FRISK naming a foe's held item (the Alolan forms' abilities, FV-6d): FireRed has no FRISK",
    ),
    (
        "STRINGID_MODERN_HAZARD_BLOWN_AWAY",
        "{B_ATK_NAME_WITH_PREFIX} blew away\\n{B_BUFF1}!",
        "RAPID SPIN clearing an added hazard, FireRed's own SPIKES line (sText_PkmnBlewAwaySpikes) with the hazard's name (Modern's added moves, D-374)",
    ),
];

impl BattleData {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = crate::made(&std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?);
        let mut data: Self = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        // Where "Player" enters the table: FireRed's own battle_message.c writes the word in the two link-battle lines that end a trainer
        // battle (sText_PlayerDefeatedLinkTrainerTrainer1, sText_PlayerWhiteoutAgainstTrainer), and the import copies the C strings as
        // written. Here, once, the word becomes the placeholder every expansion fills with the save's name (`engine::name_the_player`).
        for text in data.strings.values_mut() {
            if text.contains("Player defeated") || text.contains("Player lost") {
                *text = text.replace("Player defeated", "{B_PLAYER_NAME} defeated").replace("Player lost", "{B_PLAYER_NAME} lost");
            }
        }
        data.add_forms()?;
        Ok(data)
    }
    /// FV-1: each Alolan form is a kind of the engine's data, "SPECIES_RATTATA_ALOLA": its kind's row with the form's base
    /// stats, FireRed-era types, abilities and weight, so the places that read a battler's kind by its key (weight, friendship,
    /// gender, BEAT UP) find the form.
    fn add_forms(&mut self) -> Result<(), String> {
        use serde_json::json;
        let forms = crate::battle::modern_table()["alolan_forms"].as_object().ok_or("no Alolan forms in Modern's table")?;
        for (constant, row) in forms {
            let kanto = self.species.get(row["base_species"].as_str().ok_or_else(|| format!("{constant}: no kind"))?).cloned().ok_or_else(|| format!("{constant}: its kind is not in the battle data"))?;
            let mut form = kanto;
            let stats = &row["base_stats"];
            for (key, i) in [("baseHP", 0), ("baseAttack", 1), ("baseDefense", 2), ("baseSpeed", 3), ("baseSpAttack", 4), ("baseSpDefense", 5)] {
                form.insert(key.into(), json!(stats[i].as_u64().ok_or_else(|| format!("{constant}: {key}"))?));
            }
            let types: Vec<&str> = row["types_firered"].as_array().into_iter().flatten().filter_map(|t| crate::battle::TYPE_NAMES.get(t.as_u64()? as usize).copied()).collect();
            form.insert("types".into(), json!(types));
            let abilities: Vec<String> = row["abilities"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).map(|a| format!("ABILITY_{}", a.to_uppercase().replace([' ', '-'], "_"))).collect();
            form.insert("abilities".into(), json!([abilities.first().cloned().unwrap_or_default(), abilities.get(1).or(abilities.first()).cloned().unwrap_or_default()]));
            form.insert("weight".into(), json!(row["weight_hg"]));
            self.species.insert(constant.clone(), form);
        }
        // FRISK's line, for a battle under FireRed's rules too: an owned form keeps its ability there (FV-6f).
        for (id, text, _) in ADDED_LINES.iter().filter(|(id, _, _)| *id == "STRINGID_MODERN_FRISK") {
            self.strings.insert((*id).to_string(), (*text).to_string());
        }
        Ok(())
    }
    /// MB-2 (D-303, EM-13a): this data with Modern's numbers for every move (power, accuracy, PP, type, priority:
    /// battle::modern_numbers), what the engine reads when Modern's table is on. MOVE_NONE keeps its zeros; Err
    /// names any other move the table lacks.
    pub fn with_modern_numbers(&self) -> Result<Self, String> {
        let mut out = self.clone();
        // D-374 (MM-5): the switch after a hit, in FireRed's own commands. The user's leaving is BATON PASS's tail from
        // its party screen on (battle_scripts_1.s BattleScript_EffectBatonPass), passing nothing; the target forced out is
        // ROAR's (BattleScript_SuccessForceOut) without its MoveEnd, for the move's own moveend has run.
        let script = |out: &mut Self, label: &str, lines: &[(&str, &[&str])]| {
            out.labels.insert(label.to_string(), out.instructions.len());
            for (op, args) in lines {
                out.instructions.push((op.to_string(), args.iter().map(|a| a.to_string()).collect()));
            }
        };
        script(&mut out, "BattleScript_ModernSelfSwitch", &[
            ("jumpifcantswitch", &["SWITCH_IGNORE_ESCAPE_PREVENTION | BS_ATTACKER", "BattleScript_ModernSwitchEnd"]),
            ("openpartyscreen", &["BS_ATTACKER", "BattleScript_ModernSwitchEnd"]),
            ("switchoutabilities", &["BS_ATTACKER"]),
            ("returntoball", &["BS_ATTACKER"]),
            ("getswitchedmondata", &["BS_ATTACKER"]),
            ("switchindataupdate", &["BS_ATTACKER"]),
            ("printstring", &["STRINGID_SWITCHINMON"]),
            ("switchinanim", &["BS_ATTACKER", "TRUE"]),
            ("switchineffects", &["BS_ATTACKER"]),
        ]);
        script(&mut out, "BattleScript_ModernSwitchEnd", &[("end", &[])]);
        // added-moves-swaps-splits: a status move with a part of its own (Move::own), done by `modernown` at the point FireRed's status moves
        // test their target (after the accuracy check, before the "used" line) and said with the row's own line in place of SPLASH's.
        // added-moves-terrains: the three terrains' lines. The ends and the blocks are said from tables (printfromtable) by the terrain's number;
        // the blocks sit in FireRed's own gUproarAwakeStringIds as its entries 3 (ELECTRIC) and 4 (MISTY), so the sleep moves' and REST's
        // "can't make asleep" scripts say them; the end-of-turn effects and a status block from a secondary effect use the two scripts below.
        out.string_tables.insert("gModernTerrainEnds".into(), vec![
            "STRINGID_MODERN_ELECTRIC_TERRAIN_ENDS".into(),
            "STRINGID_MODERN_GRASSY_TERRAIN_ENDS".into(),
            "STRINGID_MODERN_MISTY_TERRAIN_ENDS".into(),
        ]);
        if let Some(t) = out.string_tables.get_mut("gUproarAwakeStringIds") {
            t.truncate(3);
            t.push("STRINGID_MODERN_ELECTRIC_TERRAIN_PROTECTS".into());
            t.push("STRINGID_MODERN_MISTY_TERRAIN_PROTECTS".into());
        }
        // added-moves-rooms-gravity-tailwind: the end lines (printfromtable by the field's number: 0 TRICK ROOM, 1 GRAVITY, 2 MAGIC ROOM, 3 WONDER ROOM),
        // TAILWIND's own end line for the side, and a ROOM used again while it is up (Showdown's onFieldRestart: it ends) with the move's own
        // "used" line first, as BattleScript_ModernOwn does.
        out.string_tables.insert("gModernFieldEnds".into(), vec![
            "STRINGID_MODERN_TRICK_ROOM_ENDS".into(),
            "STRINGID_MODERN_GRAVITY_ENDS".into(),
            "STRINGID_MODERN_MAGIC_ROOM_ENDS".into(),
            "STRINGID_MODERN_WONDER_ROOM_ENDS".into(),
        ]);
        script(&mut out, "BattleScript_ModernFieldEnds", &[
            ("printfromtable", &["gModernFieldEnds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernTailwindEnds", &[
            ("printstring", &["STRINGID_MODERN_TAILWIND_ENDS"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernOwnEnds", &[
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("printfromtable", &["gModernFieldEnds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernMoveUsedGravity", &[
            ("printstring", &["STRINGID_MODERN_CANT_GRAVITY"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // STICKY WEB at a send-in (moves.ts stickyweb onSwitchIn: '-activate', then this.boost({spe: -1}) from the foe's side): the line, then
        // FireRed's own stat drop laid out as BattleScript_EffectStatDown (battle_scripts_1.s 542-555): ChangeStatBuffs lets MIST, CLEAR BODY
        // and WHITE SMOKE stop it with their lines, and at -6 it says the SPEED won't go lower.
        script(&mut out, "BattleScript_ModernStickyWeb", &[
            ("printstring", &["STRINGID_MODERN_STICKY_WEB_HIT"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("setstatchanger", &["STAT_SPEED", "1", "TRUE"]),
            ("statbuffchange", &["STAT_CHANGE_ALLOW_PTR | STAT_CHANGE_NOT_PROTECT_AFFECTED", "BattleScript_ModernStickyWebEnd"]),
            ("jumpifbyte", &["CMP_LESS_THAN", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_DECREASE", "BattleScript_ModernStickyWebAnim"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_FELL_EMPTY", "BattleScript_ModernStickyWebEnd"]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("goto", &["BattleScript_ModernStickyWebSay"]),
        ]);
        script(&mut out, "BattleScript_ModernStickyWebAnim", &[
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_TARGET", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("goto", &["BattleScript_ModernStickyWebSay"]),
        ]);
        script(&mut out, "BattleScript_ModernStickyWebSay", &[
            ("printfromtable", &["gStatDownStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernStickyWebEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernStickyWebEnd", &[("end3", &[])]);
        script(&mut out, "BattleScript_ModernTerrainEnds", &[
            ("printfromtable", &["gModernTerrainEnds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernTerrainBlocks", &[
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printfromtable", &["gUproarAwakeStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("return", &[]),
        ]);
        script(&mut out, "BattleScript_ModernTerrainHeal", &[
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("end2", &[]),
        ]);
        // AQUA RING's heal: BattleScript_IngrainTurnHeal's layout (battle_scripts_1.s 3553-3560) with its own line.
        // SPIKY SHIELD's damage to the user of a contact move it stopped: BattleScript_RoughSkinActivates's layout (battle_scripts_1.s 4147-4154)
        // with its own line; it returns into moveend.
        // A hazard taken off a side (DEFOG, a POISON send-in on TOXIC SPIKES): BattleScript_SideStatusWoreOff's layout (battle_scripts_1.s 3206-3209).
        script(&mut out, "BattleScript_ModernHazardGone", &[
            ("printstring", &["STRINGID_MODERN_HAZARD_GONE"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        // SPIKY SHIELD's damage to a move that it stopped: BattleScript_RoughSkinActivates's layout (battle_scripts_1.s 4147-4154). The stopped
        // move carries MOVE_RESULT_MISSED, and healthbarupdate and datahpupdate do nothing while it is set (battle_script_commands.c 1713, 1758),
        // so it is cleared around them and set again, as BattleScript_MoveMissedDoDamage does for a missed JUMP KICK (865-870).
        script(&mut out, "BattleScript_ModernSpikyShieldHurt", &[
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE | HITMARKER_PASSIVE_DAMAGE"]),
            ("bicbyte", &["gMoveResultFlags", "MOVE_RESULT_MISSED"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("orbyte", &["gMoveResultFlags", "MOVE_RESULT_MISSED"]),
            ("printstring", &["STRINGID_MODERN_SPIKY_SHIELD_HURT"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("tryfaintmon", &["BS_ATTACKER"]),
            ("return", &[]),
        ]);
        // AXE KICK's crash (moves.ts axekick: `this.damage(source.baseMaxhp / 2, source, source, ...)`): BattleScript_MoveMissedDoDamage's order (battle_scripts_1.s
        // 865-870: the line "kept going and crashed!", then the HP bar, the HP and the faint check) as passive damage, so it is no hit of the foe's (it is in neither
        // hits_taken nor physical_dmg, and RAGE FIST does not count it). Run after the move by row_after, a run of its own, so the missed move's result flags are not its own.
        script(&mut out, "BattleScript_ModernCrash", &[
            ("printstring", &["STRINGID_PKMNCRASHED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE | HITMARKER_PASSIVE_DAMAGE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("tryfaintmon", &["BS_ATTACKER"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernAquaRingHeal", &[
            ("printstring", &["STRINGID_MODERN_AQUA_RING_HEAL"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernOwn", &[
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("modernown", &["BattleScript_ButItFailedAtkStringPpReduce"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("printstring", &["STRINGID_BUTNOTHINGHAPPENED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // PSYCHO SHIFT (moves.ts psychoshift: onTryHit gives the move the user's status, self.onHit cures the user): `modernown` has given the status
        // (SetMoveEffect for the target) and cured the user and jumps here; the move's lines, then the status's own script (its line and icon), then
        // FireRed's "status returned to normal" for the user, with the icons.
        script(&mut out, "BattleScript_ModernPsychoShift", &[
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("modernpsychoshift", &["CALL"]),
            ("modernpsychoshift", &["CURED"]),
            ("updatestatusicon", &["BS_PLAYER2"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_OWN".to_string(), script: "BattleScript_ModernOwn".to_string() });
        // DEFOG (moves.ts 3459-3479 onHit): the evasion drop (not behind a SUBSTITUTE), laid out as BattleScript_EffectStatDown (battle_scripts_1.s
        // 542-555), then the clearing, which runs whether or not the drop worked (`moderndefog`). The move animates first, as the simulator shows a
        // move before its onHit.
        script(&mut out, "BattleScript_ModernDefog", &[
            ("setstatchanger", &["STAT_EVASION", "1", "TRUE"]),
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("moderndefogsubstitute", &["BattleScript_ModernDefogKept"]),
            ("statbuffchange", &["STAT_CHANGE_ALLOW_PTR", "BattleScript_ModernDefogKept"]),
            ("jumpifbyte", &["CMP_LESS_THAN", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_DECREASE", "BattleScript_ModernDefogDropped"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_FELL_EMPTY", "BattleScript_ModernDefogKept"]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printfromtable", &["gStatDownStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernDefogKept"]),
        ]);
        script(&mut out, "BattleScript_ModernDefogDropped", &[
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_TARGET", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("printfromtable", &["gStatDownStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("moderndefog", &["TRUE", "BattleScript_ModernDefogFailed"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernDefogKept", &[
            ("moderndefog", &["FALSE", "BattleScript_ModernDefogFailed"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // `return success` false (no drop, no hazard gone): the simulator's '-fail' (battle-actions.ts 1362-1366), FireRed's "But it failed!".
        script(&mut out, "BattleScript_ModernDefogFailed", &[
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printstring", &["STRINGID_BUTITFAILED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // The simulator's NOT_FAIL with its '-fail' (HEALING WISH with nobody to send in, moves.ts 8363-8368): the move is used and paid for and
        // "But it failed!" is said, with no MOVE_RESULT_FAILED (Run::not_fail).
        script(&mut out, "BattleScript_ModernNotFail", &[
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printstring", &["STRINGID_BUTITFAILED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // COPYCAT: MIRROR MOVE's own shape, with the move last used by anyone (Showdown's lastMove) in place of the one that hit the user.
        script(&mut out, "BattleScript_ModernCopycat", &[
            ("attackcanceler", &[]),
            ("attackstring", &[]),
            ("pause", &["B_WAIT_TIME_LONG"]),
            ("trycopycat", &["BattleScript_ModernCopycatNothing"]),
            ("ppreduce", &[]),
            ("orbyte", &["gMoveResultFlags", "MOVE_RESULT_FAILED"]),
            ("printstring", &["STRINGID_BUTITFAILED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_DEFOG".to_string(), script: "BattleScript_ModernDefog".to_string() });
        // A raise of three stages on the user (COTTON GUARD: the simulator's boost of 3, "rose drastically!"): FireRed's EFFECT_<STAT>_UP_2 script
        // (battle_scripts_1.s 929-931, setstatchanger then BattleScript_EffectStatUp) with 3 for its 2. (tools/modern_class_a.py, MODERN_EFFECTS.)
        for (effect, stat) in [
            ("ATTACK", "STAT_ATK"),
            ("DEFENSE", "STAT_DEF"),
            ("SPEED", "STAT_SPEED"),
            ("SPECIAL_ATTACK", "STAT_SPATK"),
            ("SPECIAL_DEFENSE", "STAT_SPDEF"),
            ("ACCURACY", "STAT_ACC"),
            ("EVASION", "STAT_EVASION"),
        ] {
            let label = format!("BattleScript_Modern{effect}Up3");
            script(&mut out, &label, &[("setstatchanger", &[stat, "3", "FALSE"]), ("goto", &["BattleScript_EffectStatUp"])]);
            out.effects.push(Effect { name: format!("EFFECT_{effect}_UP_3"), script: label });
        }
        // FLOWER SHIELD (moves.ts 5864-5880 onHitField): each GRASS battler in play (getAllActive's order, side by side) has its own boost of
        // DEFENSE 1 with its own line, "won't go higher" at +6; the move fails (`return success`) when none rose. No GRASS battler: it fails before its
        // animation (the simulator's '-fail' with '[still]', battle-actions.ts 1362-1366). Each raise is BattleScript_EffectStatUp's (battle_scripts_1.s
        // 496-508) with the raised one as its attacker.
        script(&mut out, "BattleScript_ModernFlowerShield", &[
            ("attackcanceler", &[]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("modernflowershield", &["TARGETS", "BattleScript_ButItFailed"]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("modernflowershield", &["RAISE", "BattleScript_ButItFailed"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_FLOWER_SHIELD".to_string(), script: "BattleScript_ModernFlowerShield".to_string() });
        script(&mut out, "BattleScript_ModernFlowerShieldRaise", &[
            ("setstatchanger", &["STAT_DEF", "1", "FALSE"]),
            ("statbuffchange", &["MOVE_EFFECT_AFFECTS_USER | STAT_CHANGE_ALLOW_PTR", "BattleScript_ModernFlowerShieldRaiseEnd"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_INCREASE", "BattleScript_ModernFlowerShieldRaiseWont"]),
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_ATTACKER", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("goto", &["BattleScript_ModernFlowerShieldRaiseSay"]),
        ]);
        // BattleScript_EffectStatUp's "won't go higher" path (battle_scripts_1.s 497-499): a short pause, then the line.
        script(&mut out, "BattleScript_ModernFlowerShieldRaiseWont", &[
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("goto", &["BattleScript_ModernFlowerShieldRaiseSay"]),
        ]);
        script(&mut out, "BattleScript_ModernFlowerShieldRaiseSay", &[
            ("printfromtable", &["gStatUpStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernFlowerShieldRaiseEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernFlowerShieldRaiseEnd", &[("end3", &[])]);
        // added-moves-rest: an added move whose onHit works on battlers through Showdown's boost and heal (`modernonhit`): what fails it before
        // anything is done fails it as FireRed's status moves fail (BattleScript_ButItFailedAtkStringPpReduce); the work comes after the
        // animation (the simulator shows a move before its onHit), and nothing coming of it is "But it failed!".
        script(&mut out, "BattleScript_ModernOnHit", &[
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("modernonhit", &["CHECK", "BattleScript_ButItFailedAtkStringPpReduce"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("modernonhit", &["DO", "BattleScript_ButItFailed"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // A target of a Modern onHit spread whose onHit fails (Run::spread_failed): nothing said for it; the one "But it failed!" of the
        // user comes at the move's end, when no target's worked (BattleScript_ModernSpreadFailed, run from MOVEEND_NEXT_TARGET's case).
        script(&mut out, "BattleScript_ModernOnHitSpreadMiss", &[
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // A target behind a SUBSTITUTE that the move cannot pass (substitute's onTryPrimaryHit, moves.ts 18348-18356): "But it failed!" with no
        // MOVE_RESULT_FAILED (the target's result is null, not false).
        script(&mut out, "BattleScript_ModernSubstituteFail", &[
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printstring", &["STRINGID_BUTITFAILED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // A Showdown move aimed at a partner that fainted earlier in the turn has no target (getMoveTargets, sim/pokemon.ts 859-861): after the
        // canceller, the user's "But it failed!" and the move failed (useMoveInner, sim/battle-actions.ts 578-581).
        script(&mut out, "BattleScript_ModernNoTarget", &[
            ("attackcanceler", &[]),
            ("goto", &["BattleScript_ButItFailedAtkStringPpReduce"]),
        ]);
        script(&mut out, "BattleScript_ModernSpreadFailed", &[
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printstring", &["STRINGID_BUTITFAILED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end3", &[]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_ON_HIT".to_string(), script: "BattleScript_ModernOnHit".to_string() });
        // One stat of a boost raised, as the raised one's own (its attacker): BattleScript_EffectStatUp's layout (battle_scripts_1.s 496-508).
        script(&mut out, "BattleScript_ModernBoostUp", &[
            ("statbuffchange", &["MOVE_EFFECT_AFFECTS_USER | STAT_CHANGE_ALLOW_PTR", "BattleScript_ModernBoostEnd"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_INCREASE", "BattleScript_ModernBoostUpSay"]),
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_ATTACKER", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("goto", &["BattleScript_ModernBoostUpSay"]),
        ]);
        script(&mut out, "BattleScript_ModernBoostUpSay", &[
            ("printfromtable", &["gStatUpStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernBoostEnd"]),
        ]);
        // One stat of a boost lowered, the move's on its target: BattleScript_EffectStatDown's layout (battle_scripts_1.s 542-555).
        script(&mut out, "BattleScript_ModernBoostDown", &[
            ("statbuffchange", &["STAT_CHANGE_ALLOW_PTR", "BattleScript_ModernBoostEnd"]),
            ("jumpifbyte", &["CMP_LESS_THAN", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_DECREASE", "BattleScript_ModernBoostDownAnim"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_FELL_EMPTY", "BattleScript_ModernBoostEnd"]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("goto", &["BattleScript_ModernBoostDownSay"]),
        ]);
        script(&mut out, "BattleScript_ModernBoostDownAnim", &[
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_TARGET", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("goto", &["BattleScript_ModernBoostDownSay"]),
        ]);
        script(&mut out, "BattleScript_ModernBoostDownSay", &[
            ("printfromtable", &["gStatDownStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernBoostEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernBoostEnd", &[("end3", &[])]);
        // A move's heal on its attacker: the bar, then "[POKEMON] had its HP restored." (BattleScript_WishComesTrue's bar, 3538-3542).
        script(&mut out, "BattleScript_ModernHpRestored", &[
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("printstring", &["STRINGID_MODERN_HP_RESTORED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end3", &[]),
        ]);
        // A heal on a target at full HP: "[POKEMON]'s HP is full!" (FireRed's own line).
        script(&mut out, "BattleScript_ModernHpFull", &[
            ("printstring", &["STRINGID_PKMNHPFULL"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end3", &[]),
        ]);
        // LIQUID OOZE against a heal it turns round: the user's bar falls and BattleScript_AbsorbLiquidOoze's line (battle_scripts_1.s 350-358).
        // The damage is the ability's (abilities.ts 2403-2411 liquidooze: `this.damage(damage)`), not the move's: passive, so it is not
        // counted as a physical or special hit (STRENGTH SAP is a status move).
        script(&mut out, "BattleScript_ModernLiquidOoze", &[
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE | HITMARKER_PASSIVE_DAMAGE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("setbyte", &["cMULTISTRING_CHOOSER", "B_MSG_ABSORB_OOZE"]),
            ("printfromtable", &["gAbsorbDrainStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end3", &[]),
        ]);
        // HEALING WISH coming true for an arrival (moves.ts 8354-8388, the slot condition's onSwap): its line, the bar back to full and the status
        // icon cleared.
        script(&mut out, "BattleScript_ModernHealingWishTrue", &[
            ("printstring", &["STRINGID_MODERN_HEALING_WISH_TRUE"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE"]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("updatestatusicon", &["BS_ATTACKER"]),
            ("end3", &[]),
        ]);
        // TOXIC THREAD (moves.ts 19796-19813: boosts {spe: -1} and status 'psn', each on its own, battle-actions.ts 1256-1259 then 1282): the SPEED
        // drop (BattleScript_EffectStatDown's layout), then the poison with BattleScript_EffectPoison's own checks (battle_scripts_1.s 988-1003).
        script(&mut out, "BattleScript_ModernToxicThread", &[
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("jumpifstatus2", &["BS_TARGET", "STATUS2_SUBSTITUTE", "BattleScript_ButItFailed"]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("setstatchanger", &["STAT_SPEED", "1", "TRUE"]),
            ("statbuffchange", &["STAT_CHANGE_ALLOW_PTR", "BattleScript_ModernToxicThreadPoison"]),
            ("jumpifbyte", &["CMP_LESS_THAN", "cMULTISTRING_CHOOSER", "B_MSG_STAT_WONT_DECREASE", "BattleScript_ModernToxicThreadDrop"]),
            ("jumpifbyte", &["CMP_EQUAL", "cMULTISTRING_CHOOSER", "B_MSG_STAT_FELL_EMPTY", "BattleScript_ModernToxicThreadPoison"]),
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("goto", &["BattleScript_ModernToxicThreadSay"]),
        ]);
        script(&mut out, "BattleScript_ModernToxicThreadDrop", &[
            ("setgraphicalstatchangevalues", &[]),
            ("playanimation", &["BS_TARGET", "B_ANIM_STATS_CHANGE", "sB_ANIM_ARG1"]),
            ("goto", &["BattleScript_ModernToxicThreadSay"]),
        ]);
        script(&mut out, "BattleScript_ModernToxicThreadSay", &[
            ("printfromtable", &["gStatDownStringIds"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_ModernToxicThreadPoison"]),
        ]);
        // (A SPEED that won't go lower leaves MOVE_RESULT_MISSED, ChangeStatBuffs's; the poison's own result is read apart from it.)
        script(&mut out, "BattleScript_ModernToxicThreadPoison", &[
            ("bicbyte", &["gMoveResultFlags", "MOVE_RESULT_MISSED"]),
            // The simulator's trySetStatus (sim/pokemon.ts 1691-1693: setStatus(this.status || status)) then setStatus (1721-1741): the same status
            // already, '-fail' with it ("is already poisoned"); any other status (BADLY POISONED too: 'tox' is not the move's 'psn'), '-fail' of the
            // source ("But it failed!"); only then the type immunity (runStatusImmunity, '-immune') and the SetStatus event (IMMUNITY, SAFEGUARD).
            ("jumpifstatus", &["BS_TARGET", "STATUS1_POISON", "BattleScript_ModernToxicThreadAlreadyPoisoned"]),
            ("jumpifstatus", &["BS_TARGET", "STATUS1_ANY", "BattleScript_ButItFailed"]),
            ("jumpiftype", &["BS_TARGET", "TYPE_POISON", "BattleScript_NotAffected"]),
            ("jumpiftype", &["BS_TARGET", "TYPE_STEEL", "BattleScript_NotAffected"]),
            ("jumpifability", &["BS_TARGET", "ABILITY_IMMUNITY", "BattleScript_ModernToxicThreadImmunity"]),
            ("jumpifsideaffecting", &["BS_TARGET", "SIDE_STATUS_SAFEGUARD", "BattleScript_ModernToxicThreadSafeguard"]),
            ("setmoveeffect", &["MOVE_EFFECT_POISON"]),
            ("seteffectprimary", &[]),
            ("resultmessage", &[]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // A poison that fails fails the move, the SPEED drop's success set aside (runMoveEffects, sim/battle-actions.ts 1283-1288: `damage[i] =
        // false; continue`, so no target is left and moveThisTurnResult is false): FireRed's own line, then MOVE_RESULT_FAILED for STOMPING
        // TANTRUM's record, with no "But it failed!" (FireRed's three scripts set no result flag: battle_scripts_1.s 708-718, 3211-3215).
        for (label, then) in [
            ("BattleScript_ModernToxicThreadAlreadyPoisoned", "BattleScript_AlreadyPoisoned"),
            ("BattleScript_ModernToxicThreadImmunity", "BattleScript_ImmunityProtected"),
            ("BattleScript_ModernToxicThreadSafeguard", "BattleScript_SafeguardProtected"),
        ] {
            script(&mut out, label, &[("orbyte", &["gMoveResultFlags", "MOVE_RESULT_FAILED"]), ("goto", &[then])]);
        }
        out.effects.push(Effect { name: "EFFECT_MODERN_TOXIC_THREAD".to_string(), script: "BattleScript_ModernToxicThread".to_string() });
        // No move used yet in the battle: copycat's onHit returns nothing (moves.ts 2862-2863), which counts as done, so no "But it failed!".
        script(&mut out, "BattleScript_ModernCopycatNothing", &[
            ("ppreduce", &[]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_COPYCAT".to_string(), script: "BattleScript_ModernCopycat".to_string() });
        // SHED TAIL (moves.ts shedtail 16165-16200), in the shape of BattleScript_EffectSubstitute: `modernshedtail` makes the three tests in the simulator's
        // order and, when they pass, the payment and the SUBSTITUTE; a failure says FireRed's own line for it (the table, by the chooser) and is NOT_FAIL.
        // The user then leaves for the one chosen (row_after, as U-TURN), and the newcomer keeps the SUBSTITUTE alone (switchindataupdate).
        out.string_tables.insert("gModernShedTailFails".into(), vec![
            "STRINGID_BUTITFAILED".into(),
            "STRINGID_PKMNHASSUBSTITUTE".into(),
            "STRINGID_TOOWEAKFORSUBSTITUTE".into(),
        ]);
        script(&mut out, "BattleScript_ModernShedTail", &[
            ("attackcanceler", &[]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("modernshedtail", &["BattleScript_ModernShedTailFailed"]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("healthbarupdate", &["BS_ATTACKER"]),
            ("datahpupdate", &["BS_ATTACKER"]),
            ("printstring", &["STRINGID_MODERN_SHED_TAIL"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        script(&mut out, "BattleScript_ModernShedTailFailed", &[
            ("pause", &["B_WAIT_TIME_SHORT"]),
            ("printfromtable", &["gModernShedTailFails"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_SHED_TAIL".to_string(), script: "BattleScript_ModernShedTail".to_string() });
        // added-moves-formula-rest: FINAL GAMBIT and METAL BURST, a fixed damage (SONIC BOOM's script with `modernfixed` for its `setword`).
        script(&mut out, "BattleScript_ModernFixed", &[
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("typecalc", &[]),
            ("bicbyte", &["gMoveResultFlags", "MOVE_RESULT_SUPER_EFFECTIVE | MOVE_RESULT_NOT_VERY_EFFECTIVE"]),
            ("modernfixed", &[]),
            ("adjustsetdamage", &[]),
            ("goto", &["BattleScript_HitFromAtkAnimation"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_FIXED".to_string(), script: "BattleScript_ModernFixed".to_string() });
        // PHANTOM FORCE: EFFECT_SEMI_INVULNERABLE's own script with a first-turn line of its own (entry 8 of gFirstTurnOfTwoStringIds); the second
        // turn and the first turn's rest are FireRed's (setsemiinvulnerablebit takes its own bit).
        if let Some(t) = out.string_tables.get_mut("gFirstTurnOfTwoStringIds") {
            t.truncate(8);
            t.push("STRINGID_MODERN_PHANTOM_FORCE_CHARGE".into());
        }
        // SNOWSCAPE (D-1280, D-1287: snow beside hail): BattleScript_EffectHail with `setsnow`; the weather's start line is the seventh entry of gMoveWeatherChangeStringIds
        // (index 6, "It started to snow!"), and the turn's end says its own lines like the sun's (BattleScript_SunlightContinues, SunlightFaded) without an animation.
        if let Some(t) = out.string_tables.get_mut("gMoveWeatherChangeStringIds") {
            t.truncate(6);
            t.push("STRINGID_MODERN_SNOW_STARTED".into());
        }
        script(&mut out, "BattleScript_ModernSnowscape", &[
            ("attackcanceler", &[]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("setsnow", &[]),
            ("goto", &["BattleScript_MoveWeatherChange"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_SNOWSCAPE".to_string(), script: "BattleScript_ModernSnowscape".to_string() });
        script(&mut out, "BattleScript_ModernSnowContinues", &[
            ("printstring", &["STRINGID_MODERN_SNOW_CONTINUES"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        script(&mut out, "BattleScript_ModernSnowStopped", &[
            ("printstring", &["STRINGID_MODERN_SNOW_STOPPED"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("end2", &[]),
        ]);
        // CHILLY RECEPTION (moves.ts chillyreception): the joke first (before every check that can stop the move), then SNOWSCAPE's; snow already up is no failure
        // (`setsnow` with a label jumps there and leaves the result clean): the move then fails only when nobody can come in. The user's leaving is row_after's
        // (the row's `self_switch`), as U-TURN's.
        script(&mut out, "BattleScript_ModernChillyReception", &[
            ("modernjoke", &[]),
            ("attackcanceler", &[]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("setsnow", &["BattleScript_ModernChillySnowWasUp"]),
            ("goto", &["BattleScript_MoveWeatherChange"]),
        ]);
        script(&mut out, "BattleScript_ModernChillySnowWasUp", &[
            ("jumpifcantswitch", &["SWITCH_IGNORE_ESCAPE_PREVENTION | BS_ATTACKER", "BattleScript_ButItFailed"]),
            ("attackanimation", &[]),
            ("waitanimation", &[]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_CHILLY_RECEPTION".to_string(), script: "BattleScript_ModernChillyReception".to_string() });
        script(&mut out, "BattleScript_ModernPhantomForce", &[
            ("jumpifstatus2", &["BS_ATTACKER", "STATUS2_MULTIPLETURNS", "BattleScript_SecondTurnSemiInvulnerable"]),
            ("jumpifword", &["CMP_COMMON_BITS", "gHitMarker", "HITMARKER_NO_ATTACKSTRING", "BattleScript_SecondTurnSemiInvulnerable"]),
            ("setbyte", &["sTWOTURN_STRINGID", "8"]),
            ("goto", &["BattleScript_FirstTurnSemiInvulnerable"]),
        ]);
        out.effects.push(Effect { name: "EFFECT_MODERN_PHANTOM".to_string(), script: "BattleScript_ModernPhantomForce".to_string() });
        // EERIE IMPULSE: SP. ATK down two stages (FireRed's EFFECT_SPECIAL_ATTACK_DOWN_2 has no script of its own: DEFENSE DOWN 2's with the stat changed).
        script(&mut out, "BattleScript_ModernSpAtkDown2", &[
            ("setstatchanger", &["STAT_SPATK", "2", "TRUE"]),
            ("goto", &["BattleScript_EffectStatDown"]),
        ]);
        out.effects.iter_mut().find(|e| e.name == "EFFECT_SPECIAL_ATTACK_DOWN_2").ok_or("EFFECT_SPECIAL_ATTACK_DOWN_2 is not in the battle data's effects")?.script =
            "BattleScript_ModernSpAtkDown2".to_string();
        // THROAT CHOP's block (the canceller's step beside TAUNT's).
        script(&mut out, "BattleScript_ModernMoveUsedThroatChop", &[
            ("printstring", &["STRINGID_MODERN_THROAT_CHOP"]),
            ("waitmessage", &["B_WAIT_TIME_LONG"]),
            ("goto", &["BattleScript_MoveEnd"]),
        ]);
        // PARENTAL BOND (data/abilities.ts 3171-3188): BattleScript_EffectHit's own opening, then the multi-hit loop with two hits
        // (setmultihitcounter 2, as EFFECT_MULTI_HIT's 290-296 sets up); the second hit's quarter damage is the engine's (`Run::parental`).
        script(&mut out, "BattleScript_ModernParentalHit", &[
            ("jumpifnotmove", &["MOVE_SURF", "BattleScript_ModernParentalCanceler"]),
            ("jumpifnostatus3", &["BS_TARGET", "STATUS3_UNDERWATER", "BattleScript_ModernParentalCanceler"]),
            ("orword", &["gHitMarker", "HITMARKER_IGNORE_UNDERWATER"]),
            ("setbyte", &["sDMG_MULTIPLIER", "2"]),
        ]);
        script(&mut out, "BattleScript_ModernParentalCanceler", &[
            ("attackcanceler", &[]),
            ("accuracycheck", &["BattleScript_PrintMoveMissed", "ACC_CURR_MOVE"]),
            ("attackstring", &[]),
            ("ppreduce", &[]),
            ("setmultihitcounter", &["2"]),
            ("initmultihitstring", &[]),
            ("setbyte", &["sMULTIHIT_EFFECT", "cEFFECT_CHOOSER"]),
            ("goto", &["BattleScript_MultiHitLoop"]),
        ]);
        script(&mut out, "BattleScript_ModernForceOut", &[
            ("switchoutabilities", &["BS_TARGET"]),
            ("returntoball", &["BS_TARGET"]),
            ("getswitchedmondata", &["BS_TARGET"]),
            ("switchindataupdate", &["BS_TARGET"]),
            ("switchinanim", &["BS_TARGET", "FALSE"]),
            ("printstring", &["STRINGID_PKMNWASDRAGGEDOUT"]),
            ("switchineffects", &["BS_TARGET"]),
            ("end", &[]),
        ]);
        script(&mut out, "BattleScript_ModernForceOutFlee", &[
            ("switchoutabilities", &["BS_TARGET"]),
            ("returntoball", &["BS_TARGET"]),
            ("setbyte", &["gBattleOutcome", "B_OUTCOME_PLAYER_TELEPORTED"]),
            ("end", &[]),
        ]);
        for (id, mv) in &mut out.moves {
            if id == "MOVE_NONE" {
                continue;
            }
            let (power, accuracy, pp, move_type, priority) =
                crate::battle::modern_numbers(id).ok_or_else(|| format!("{id}: not in Modern's table"))?;
            // A move whose power its effect works out (RETURN, FRUSTRATION, ...): Modern's table gives 0, so the
            // move keeps FireRed's (MB-8).
            let power = if power == 0 && mv.power != 0 { mv.power } else { u32::from(power) };
            (mv.power, mv.accuracy, mv.pp, mv.priority) = (power, accuracy.into(), pp.into(), priority);
            // D-1287 (Q2): BLIZZARD never misses in snow, and in hail under Modern (the pinned source's `['hail', 'snowscape']`): its row names the rule (engine: accuracy).
            if id == "MOVE_BLIZZARD" {
                mv.formula = Some("blizzard".into());
            }
            // D-374: FireRed's own sound moves go through a SUBSTITUTE under Modern (the newest games' bypasssub).
            mv.bypass_substitute |= crate::battle::modern_table()["moves"][id.as_str()]["bypass_substitute"].as_bool().unwrap_or(false);
            // The simulator's pulse flag (WATER PULSE), which MEGA LAUNCHER reads under Modern.
            if crate::battle::modern_table()["moves"][id.as_str()]["pulse"].as_bool() == Some(true) && !mv.flags.iter().any(|f| f == "FLAG_PULSE") {
                mv.flags.push("FLAG_PULSE".into());
            }
            // The simulator's punch flag, which IRON FIST reads under Modern.
            if crate::battle::modern_table()["moves"][id.as_str()]["punch"].as_bool() == Some(true) && !mv.flags.iter().any(|f| f == "FLAG_PUNCH") {
                mv.flags.push("FLAG_PUNCH".into());
            }
            // A type with no number yet (FAIRY's placeholder) keeps the move's own until MB-7 (D-308 1).
            if let Some(move_type) = move_type {
                mv.kind = crate::battle::TYPE_NAMES.get(usize::from(move_type)).ok_or_else(|| format!("{id}: type {move_type}"))?.to_string();
            }
        }
        // MB-7 (EM-15): Modern's type chart with FAIRY in gTypeEffectiveness's shape: every row but NORMAL and
        // FIGHTING against GHOST, the TYPE_FORESIGHT separator, then those two (FORESIGHT lifts them, as in FireRed).
        let chart = crate::battle::modern_table()["type_chart"].as_array().ok_or("no type chart in Modern's table")?;
        let name = |t: &serde_json::Value| -> Result<String, String> {
            t.as_u64().and_then(|t| crate::battle::TYPE_NAMES.get(t as usize)).map(|t| t.to_string()).ok_or_else(|| format!("type {t}"))
        };
        let mul = |m: u64| match m {
            0 => "TYPE_MUL_NO_EFFECT",
            5 => "TYPE_MUL_NOT_EFFECTIVE",
            20 => "TYPE_MUL_SUPER_EFFECTIVE",
            _ => "TYPE_MUL_NORMAL",
        }
        .to_string();
        let (mut rows, mut lifted) = (Vec::new(), Vec::new());
        for r in chart {
            let row = [name(&r[0])?, name(&r[1])?, mul(r[2].as_u64().unwrap_or(10))];
            if row[1] == "TYPE_GHOST" && (row[0] == "TYPE_NORMAL" || row[0] == "TYPE_FIGHTING") && row[2] == "TYPE_MUL_NO_EFFECT" {
                lifted.push(row);
            } else {
                rows.push(row);
            }
        }
        rows.push(["TYPE_FORESIGHT".into(), "TYPE_FORESIGHT".into(), "TYPE_MUL_NO_EFFECT".into()]);
        rows.extend(lifted);
        out.type_effectiveness = rows;
        // K-8's added lines (ADDED_LINES) the added moves say; FireRed's own string table has none of them.
        for (id, text, _why) in ADDED_LINES {
            out.strings.insert((*id).to_string(), (*text).to_string());
        }
        // MA-2 (MM-1, MM-4): the added moves that are FireRed effects with numbers join the table under Modern only,
        // each with its name for the battle's lines.
        let class_a = crate::battle::modern_class_a()["rows"].as_object().ok_or("no rows in Modern's Class A table")?;
        for (id, row) in class_a {
            let mv: Move = serde_json::from_value(row.clone()).map_err(|e| format!("{id}: {e}"))?;
            if out.moves.insert(id.clone(), mv).is_some() {
                return Err(format!("{id}: a Class A row with a FireRed move's name"));
            }
            out.move_names.insert(id.clone(), row["name"].as_str().ok_or_else(|| format!("{id}: no name"))?.to_string());
            // MA-3 part 1: an added trapping move joins gTrappingMoves with its own line in gWrappedStringIds (the
            // engine chooses the line by the move's place in that list, as FireRed does).
            if let Some(line) = row["trap_line"].as_str() {
                if !out.strings.contains_key(line) {
                    return Err(format!("{id}: its trap line {line} is not among the added lines"));
                }
                let trapping = out.string_tables.entry("gTrappingMoves".into()).or_insert_with(|| FIRERED_TRAPPING.iter().map(|m| m.to_string()).collect());
                trapping.push(id.clone());
                out.string_tables.get_mut("gWrappedStringIds").ok_or("no gWrappedStringIds")?.push(line.to_string());
            }
        }
        // D-376 step 3: the abilities the later slices' kinds bring (none is FireRed's) join the table under Modern at
        // the simulator's own numbers, above FireRed's last (77), as an added move does; the numbers between stay unnamed.
        if let Some(added) = crate::battle::modern_table()["added_abilities"].as_object() {
            for (sid, a) in added {
                let num = a["num"].as_u64().filter(|n| (78..256).contains(n)).ok_or_else(|| format!("{sid}: not a number for an added ability"))? as usize;
                let name = a["name"].as_str().ok_or_else(|| format!("{sid}: no name"))?;
                if out.abilities.len() <= num {
                    out.abilities.resize(num + 1, String::new());
                }
                if !out.abilities[num].is_empty() {
                    return Err(format!("{sid}: number {num} is {}'s", out.abilities[num]));
                }
                out.abilities[num] = format!("ABILITY_{}", name.to_uppercase().replace([' ', '-'], "_"));
            }
        }
        Ok(out)
    }
    /// The script a move runs: its effect's.
    pub fn script_of(&self, move_name: &str) -> Option<&str> {
        let effect = &self.moves.get(move_name)?.effect;
        self.effects.iter().find(|e| &e.name == effect).map(|e| e.script.as_str())
    }
    /// The commands the scripts use, with how often (M2's list to build, EM-2).
    pub fn commands(&self) -> Vec<(String, usize)> {
        let mut n: HashMap<&str, usize> = HashMap::new();
        for (op, _) in &self.instructions {
            *n.entry(op.as_str()).or_default() += 1;
        }
        let mut out: Vec<(String, usize)> = n.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M1: the import's counts equal the original's, and every move reaches a script that exists.
    #[test]
    fn every_move_effect_kind_ability_and_hold_effect_is_there() {
        let d = BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        assert_eq!(d.moves.len() - 1, 354, "moves (and MOVE_NONE)");
        assert_eq!(d.effects.len(), 214, "move effects");
        // The 386 of the original and the 18 Alolan forms (FV-1) the game adds beside them.
        assert_eq!((d.species.len(), d.species.keys().filter(|k| k.ends_with("_ALOLA")).count()), (386 + 18, 18), "kinds");
        assert_eq!(d.abilities.len() - 1, 77, "abilities (and ABILITY_NONE)");
        assert_eq!(d.hold_effects.len(), 67, "hold effects");
        for (name, m) in &d.moves {
            let script = d.script_of(name).unwrap_or_else(|| panic!("{name}: effect {} has no script", m.effect));
            assert!(d.labels.contains_key(script), "{name}: {script} is not a label");
        }
        // Spot checks against the original's table.
        let tackle = &d.moves["MOVE_TACKLE"];
        assert_eq!((tackle.power, tackle.accuracy, tackle.pp, tackle.kind.as_str()), (35, 95, 35, "TYPE_NORMAL"));
        assert!(tackle.flags.contains(&"FLAG_MAKES_CONTACT".to_string()));
        assert_eq!(d.script_of("MOVE_TACKLE"), Some("BattleScript_EffectHit"));
        assert_eq!(d.species["SPECIES_BULBASAUR"]["baseHP"], 45);
        assert!(d.learnsets["Bulbasaur"].contains(&(1, "MOVE_TACKLE".to_string())));
        assert_eq!(d.item_holds["ITEM_LEFTOVERS"].0, "HOLD_EFFECT_LEFTOVERS");
        // Every line a script prints is there: 374 in the table, OAK's nine (battle_message.c 507-515, by their own
        // names) and the two opening lines the game asks for a page wait (380, 388), and every id an id table names.
        // (and FRISK's line, which a form's ability needs under FireRed's rules too).
        assert_eq!(d.strings.len(), 374 + 9 + 2 + 1);
        assert_eq!(d.strings["STRINGID_ATTACKMISSED"], r"{B_ATK_NAME_WITH_PREFIX}'s\nattack missed!", "control codes as written");
        assert_eq!(d.string_tables["gMissStringIds"][0], "STRINGID_ATTACKMISSED");
        // The commands M2 has to build: the original has 249; the scripts use most of them.
        let commands = d.commands();
        assert!(commands.len() > 150 && commands.iter().any(|(c, _)| c == "attackcanceler"), "{} commands", commands.len());
    }
}
