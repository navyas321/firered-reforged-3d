//! MA-0's engine side (D-301; design BATTLE-modern-added-moves.md section 3; showdown-src\harness\CASES.md): one
//! comparison case run on the engine (the battle engine every battle plays) with every roll fixed by name
//! (battle::tell), and the state after every turn in the simulator's names, for harness\compare.js. Development only:
//! it changes nothing in a battle that is not told, and nothing calls it but its own runner test.
//!
//! Run: set MA0_CASE=<case.json> and MA0_OUT=<out.json>, then
//! `cargo test --lib --no-default-features ma0::tests::run_one_case -- --exact`.
use crate::battle::{self, Battle};
use crate::battle_data::BattleData;
use serde_json::{json, Map, Value};

fn norm(s: &str) -> String {
    s.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// A kind outside the released battle data, from the engine's whole data by its simulator id: gSpeciesInfo's base
/// stats in FireRed's order, types, yields and growth curve (abilities none: the cases fix them, "No Ability").
fn kind_of(all: &BattleData, id: &str, modern: bool) -> Result<battle::Species, String> {
    let (key, info) = all.species.iter().find(|(k, _)| norm(k.trim_start_matches("SPECIES_")) == norm(id)).ok_or_else(|| format!("no kind {id}"))?;
    let n = |f: &str| info.get(f).and_then(Value::as_u64).unwrap_or(0) as u16;
    let types: Vec<u8> = info.get("types").and_then(Value::as_array).into_iter().flatten().filter_map(|t| t.as_str()).map(battle::type_value).collect::<Result<_, _>>()?;
    let growth = match info.get("growthRate").and_then(Value::as_str).unwrap_or("") {
        "GROWTH_ERRATIC" => 1,
        "GROWTH_FLUCTUATING" => 2,
        "GROWTH_MEDIUM_SLOW" => 3,
        "GROWTH_FAST" => 4,
        "GROWTH_SLOW" => 5,
        _ => 0, // GROWTH_MEDIUM_FAST
    };
    let name = key.trim_start_matches("SPECIES_").to_string();
    let mut kind = battle::Species {
        name: name.clone(),
        base: [n("baseHP"), n("baseAttack"), n("baseDefense"), n("baseSpeed"), n("baseSpAttack"), n("baseSpDefense")],
        types: [*types.first().ok_or("no type")?, *types.get(1).or(types.first()).ok_or("no type")?],
        abilities: [0, 0],
        moves: Vec::new(),
        exp_yield: u32::from(n("expYield")),
        ev_yield: [n("evYield_HP"), n("evYield_Attack"), n("evYield_Defense"), n("evYield_Speed"), n("evYield_SpAttack"), n("evYield_SpDefense")],
        growth,
        label: None,
    };
    if modern {
        kind.base = battle::modern_base(&name).ok_or_else(|| format!("{name}: not in Modern's table"))?;
        kind.types = battle::modern_kind_types(&name).ok_or_else(|| format!("{name}: no types in Modern's table"))?;
    }
    Ok(kind)
}

/// A case's Pokemon as the engine's battle copy: the kind by its simulator id, its level, its moves by FireRed's
/// constants (the simulator's id is the name without spaces), IVs 31 and EVs 0, personality 0 (HARDY).
fn mon(data: &battle::Data, all: &BattleData, p: &Value, modern: bool) -> Result<battle::Mon, String> {
    let species = p["species"].as_str().ok_or("no species")?;
    let level = p["level"].as_u64().unwrap_or(50) as u16;
    // The case gives the moves, so the kind is made without its own level-up list (some kinds' lists hold moves the
    // released battle data has not got: CLEFAIRY, PARAS, MANKEY; MB-7's cases).
    let mut bare = data.clone();
    let index = match data.species.iter().position(|s| norm(&s.name) == norm(species)) {
        Some(i) => i,
        // A kind the released battle data has not got (MAGNEMITE, GASTLY; MB-7 and MB-8's cases): made from the
        // engine's whole data (gSpeciesInfo: base stats, types, growth), and under Modern's rules its newest base
        // stats and types, as with_modern_numbers gives the released kinds.
        None => {
            bare.species.push(kind_of(all, species, modern)?);
            bare.species.len() - 1
        }
    };
    bare.species[index].moves.clear();
    let mut m = battle::Mon::create_at_level(&bare, index, level, [31; 6], [0; 6], 0)?;
    // The simulator's side has the case's ability; "No Ability" is FireRed's ABILITY_NONE (CLEFAIRY's CUTE CHARM would
    // otherwise draw on every contact move, MB-7's cases).
    if p["ability"].as_str() == Some("No Ability") {
        m.ability = 0;
    } else if let Some(name) = p["ability"].as_str() {
        // A named ability (D-376's cases: GRIMER's second, STICKY HOLD) is the engine's too, by FireRed's constant.
        let want = format!("ABILITY_{}", name.to_uppercase().replace(' ', "_"));
        if let Some(i) = all.abilities.iter().position(|a| *a == want) {
            m.ability = i as u8;
        }
    }
    // A held item for the engine alone (the case's "held": "ITEM_KINGS_ROCK", AB-8): the simulator's own "item" is its set's.
    if let Some(item) = p["held"].as_str() {
        m.held_item = Some(item.to_string());
        m.held_item_name = item.trim_start_matches("ITEM_").replace('_', " ");
    }
    // The simulator's happiness, 255 unless the case says (Showdown's set default): RETURN and FRUSTRATION read it.
    m.friendship = Some(p["happiness"].as_u64().unwrap_or(255).min(255) as u8);
    let mut moves = Vec::new();
    for id in p["moves"].as_array().ok_or("no moves")? {
        let id = id.as_str().unwrap_or("");
        // By Modern's table's Showdown id first (a move renamed later: HI JUMP KICK is highjumpkick), else the name.
        let (table, added) = (&battle::modern_table()["moves"], &battle::modern_table()["added_moves"]);
        let name = all
            .moves
            .keys()
            .find(|k| table[k.as_str()]["showdown"].as_str() == Some(id) || added[k.as_str()]["showdown"].as_str() == Some(id))
            .or_else(|| all.moves.keys().find(|k| norm(k.trim_start_matches("MOVE_")) == norm(id)))
            .ok_or_else(|| format!("no move {id}"))?;
        moves.push(name.clone());
    }
    m.pp = moves.iter().map(|mv| all.moves.get(mv).map(|d| d.pp as u8).ok_or_else(|| format!("{id}'s move {mv} is in no move table", id = m.species))).collect::<Result<_, _>>()?;
    m.moves = moves;
    if let Some(hp) = p["hp"].as_u64() {
        m.hp = hp as u16;
    }
    // A status the case starts with (MB-6), as run-case.js's setStatus: sleep for `status_turns` (else 3), bad
    // poison at its first count.
    let bits = match p["status"].as_str() {
        Some("slp") => p["status_turns"].as_u64().unwrap_or(3) as u32 & 7,
        Some("psn") => 1 << 3,
        Some("brn") => 1 << 4,
        Some("frz") => 1 << 5,
        Some("par") => 1 << 6,
        Some("tox") => 1 << 7,
        Some(other) => return Err(format!("status {other} not known")),
        None => 0,
    };
    m.status |= bits;
    // A move's PP left, by slot (STRUGGLE's case: no usable move, D-308 4).
    if let Some(pp) = p["pp"].as_array() {
        for (slot, v) in m.pp.iter_mut().zip(pp) {
            if let Some(v) = v.as_u64() {
                *slot = v as u8;
            }
        }
    }
    Ok(m)
}

const STAGES: [&str; 7] = ["atk", "def", "spe", "spa", "spd", "accuracy", "evasion"];

fn side(b: &Battle, s: usize, name: &str) -> Value {
    let m = &b.mons[s];
    let status = match m.status {
        x if x & 7 != 0 => Some("slp"),
        x if x & (1 << 7) != 0 => Some("tox"),
        x if x & (1 << 3) != 0 => Some("psn"),
        x if x & (1 << 4) != 0 => Some("brn"),
        x if x & (1 << 5) != 0 => Some("frz"),
        x if x & (1 << 6) != 0 => Some("par"),
        _ => None,
    };
    // A fainted Pokemon's stages and volatiles are cleared in the simulator's report (Showdown resets them when it
    // faints); the engine keeps them until it is replaced (MB-8: ROCK TOMB's case).
    let fainted = m.hp == 0;
    let mut boosts = Map::new();
    for (i, k) in STAGES.iter().enumerate() {
        boosts.insert((*k).into(), json!(if fainted { 0 } else { i64::from(m.stages[i]) - 6 }));
    }
    let mut vol = Map::new();
    if m.status2 & 7 != 0 {
        vol.insert("confusion".into(), json!(m.status2 & 7));
    }
    if m.status3 & (1 << 2) != 0 {
        vol.insert("leechseed".into(), Value::Null);
    }
    // In love (STATUS2_INFATUATION, bits 16-19), the simulator's attract volatile (CUTE CHARM's cases, AB-8).
    if m.status2 & 0xf_0000 != 0 {
        vol.insert("attract".into(), Value::Null);
    }
    // FLASH FIRE's flag, the simulator's flashfire volatile (D-376 batch 2).
    if m.flash_fire && !fainted {
        vol.insert("flashfire".into(), Value::Null);
    }
    // YAWN's turns before the sleep (STATUS3_YAWN, bits 11-12), as the simulator's yawn by turns left; IMPRISON on its
    // user (STATUS3_IMPRISONED_OTHERS), as the simulator's imprison (no turns).
    if (m.status3 >> 11) & 3 != 0 {
        vol.insert("yawn".into(), json!((m.status3 >> 11) & 3));
    }
    if m.status3 & battle::STATUS3_IMPRISONED_OTHERS != 0 {
        vol.insert("imprison".into(), Value::Null);
    }
    // MB-8: the counters the simulator reports by turns left: a binding's turns, a rampage's, UPROAR's, DISABLE's, and
    // PROTECT's run (stall: 1 while PROTECT, DETECT or ENDURE was used in a row).
    for (key, n) in [("partiallytrapped", (m.status2 >> 13) & 7), ("lockedmove", (m.status2 >> 10) & 3), ("uproar", (m.status2 >> 4) & 7)] {
        if n != 0 {
            vol.insert(key.into(), json!(n));
        }
    }
    if b.disabled_move[s].is_some() && b.disable_timer[s] != 0 {
        vol.insert("disable".into(), json!(b.disable_timer[s]));
    }
    if b.protect_uses[s] != 0 {
        vol.insert("stall".into(), json!(1));
    }
    // BIDE's turns left (status2 bits 8-9, as the simulator's bide) and FURY CUTTER's run (the simulator reports 1
    // while it lasts) (MB-8).
    if (m.status2 >> 8) & 3 != 0 {
        vol.insert("bide".into(), json!((m.status2 >> 8) & 3));
    }
    if b.fury_cutter[s] != 0 {
        vol.insert("furycutter".into(), json!(1));
    }
    // A recharge owed (STATUS2_RECHARGE, bit 22: HYPER BEAM's family), as the simulator's mustrecharge (MA-2).
    if m.status2 & (1 << 22) != 0 {
        vol.insert("mustrecharge".into(), json!(1));
    }
    // A two-turn move between its turns (MB-8): the simulator's twoturnmove, and the move's own volatile (1 while
    // out of reach: DIG, DIVE, FLY, BOUNCE; none otherwise: SKULL BASH...).
    if let Some(id) = charging(b, s) {
        vol.insert("twoturnmove".into(), json!(1));
        let hidden = m.status3 & battle::SEMI_INVULNERABLE != 0;
        vol.insert(norm(id.trim_start_matches("MOVE_")), if hidden { json!(1) } else { Value::Null });
    }
    // LOCK-ON / MIND READER: the simulator keeps it on the user, the engine on the target (its turns left).
    let aim = (b.mons[1 - s].status3 >> 3) & 3;
    if b.sure_hit_by[1 - s] == Some(s) && aim != 0 {
        vol.insert("lockon".into(), json!(aim));
    }
    // E-1b SUBSTITUTE: the simulator's substitute while it stands; generation 3 also marks the turn it broke
    // (substitutebroken). PERISH SONG: the count FireRed says, its timer plus one.
    if m.status2 & (1 << 24) != 0 {
        vol.insert("substitute".into(), Value::Null);
    } else if !b.modern_details && b.log.iter().any(|l| l.contains(&m.name.to_uppercase()) && l.contains("SUBSTITUTE faded")) {
        vol.insert("substitutebroken".into(), Value::Null);
    }
    if m.status3 & (1 << 5) != 0 {
        vol.insert("perishsong".into(), json!(b.perish_timer[s] + 1));
    }
    // E-1b FOCUS PUNCH: the simulator keeps its focuspunch volatile to the turn's end, unless the user lost its focus.
    let lost_focus = b.log.iter().any(|l| l.contains(&m.name.to_uppercase()) && l.contains("lost its focus"));
    if b.chosen_move[s].as_deref() == Some("MOVE_FOCUS_PUNCH") && !lost_focus && m.hp != 0 {
        vol.insert("focuspunch".into(), json!(1));
    }
    // E-1b: the side's screens and guards with their turns left, as the simulator's side conditions (BRICK BREAK).
    let mut side = serde_json::Map::new();
    if b.spikes[s] != 0 {
        side.insert("spikes".into(), json!({ "duration": Value::Null, "layers": b.spikes[s] }));
    }
    // D-374: the side's conditions by the simulator's own names (STEALTH ROCK).
    for c in &b.side_conditions[s] {
        side.insert(c.clone(), json!({ "duration": Value::Null, "layers": Value::Null }));
    }
    for (key, turns) in [("reflect", b.reflect_turns[s]), ("lightscreen", b.light_screen_turns[s]), ("safeguard", b.safeguard_turns[s]), ("mist", b.mist_turns[s])] {
        if turns != 0 {
            side.insert(key.into(), json!({ "duration": turns, "layers": Value::Null }));
        }
    }
    json!({ "species": name, "hp": m.hp, "maxhp": m.stats[0], "status": status,
            "status_turns": if m.status & 7 != 0 { json!(m.status & 7) } else { Value::Null },
            "boosts": boosts, "volatiles": vol, "side": side, "item": m.held_item.as_deref().map_or(Value::Null, |i| json!(norm(i.trim_start_matches("ITEM_")))), "used_item": Value::Null, "fainted": m.hp == 0 })
}

/// The field states the simulator reports by turns left (MB-8: the newest games' MUD SPORT and WATER SPORT).
fn pseudo(b: &Battle) -> Value {
    let mut out = Map::new();
    for (key, n) in [("mudsport", b.modern_sports[0]), ("watersport", b.modern_sports[1])] {
        if n != 0 {
            out.insert(key.into(), json!(n));
        }
    }
    Value::Object(out)
}

/// The two-turn move a side is charging (MB-8): locked into one of FireRed's two-turn moves between its turns.
fn charging(b: &Battle, s: usize) -> Option<&str> {
    const TWO_TURN: [&str; 8] = ["MOVE_RAZOR_WIND", "MOVE_SKULL_BASH", "MOVE_SKY_ATTACK", "MOVE_SOLAR_BEAM", "MOVE_DIG", "MOVE_FLY", "MOVE_DIVE", "MOVE_BOUNCE"];
    let id = b.locked_move[s].as_deref()?;
    (b.mons[s].status2 & (1 << 12) != 0 && TWO_TURN.contains(&id)).then_some(id)
}

/// The turn's events by kind and side, as run-case.js reports them: a miss, a move that failed or did not affect, a
/// Pokemon that could not move.
fn events(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines {
        // The battle text breaks its lines; the events are read across them.
        let l = &l.replace('\n', " ");
        let tag = if l.contains("missed") || l.contains("avoided") {
            "-miss"
        // FireRed's own ways of saying a move failed (MB-8): a status already there, HP already full.
        } else if l.contains("But it failed") || l.contains(" is already ") || l.contains("already has a burn") || l.contains("'s HP is full!")
            // E-1b SUBSTITUTE at a quarter or less (B_MSG_SUBSTITUTE_FAILED: "It was too weak to make a SUBSTITUTE!").
            || l.contains("too weak to make")
            // MIRROR MOVE with nothing to copy (STRINGID_MIRRORMOVEFAILED, E-1b).
            || l.contains("MIRROR MOVE failed")
            // OBLIVIOUS against ATTRACT ("prevents romance", STRINGID_PKMNPREVENTSROMANCEWITH): the simulator's gen3 "-fail".
            || l.contains("prevents romance")
            // Batch 4: CLEAR BODY ("prevents stat loss!") and HYPER CUTTER ("prevents ATTACK loss!"): the simulator's
            // "-fail ... unboost [from] ability".
            || (l.contains("prevents") && l.contains(" loss!")) {
            "-fail"
        } else if l.contains("doesn't affect") || l.contains("It doesn't affect")
            // An ability that stops the move (D-376): LEVITATE's "makes GROUND moves miss" (B_MSG_GROUND_MISS) and
            // SOUNDPROOF's "blocks" (STRINGID_PKMNSXBLOCKSY), the simulator's "-immune ... [from] ability".
            || l.contains("makes GROUND moves miss") || l.contains(" blocks ")
            // STURDY against a one-hit KO move ("was protected by STURDY!", BattleScript_SturdyPreventsOHKO): the same.
            || l.contains("was protected by STURDY")
            // Batch 2: WATER/VOLT ABSORB at full HP ("made ... useless!") and FLASH FIRE already on ("made ...
            // ineffective!"): the simulator's "-immune".
            || l.contains(" useless!") || l.contains(" ineffective!")
            // Batch 3: LIMBER and OWN TEMPO ("prevents paralysis", "prevents confusion").
            || l.contains("prevents paralysis") || l.contains("prevents confusion")
            // Batch 4: INSOMNIA ("stayed awake using") and IMMUNITY ("prevents poisoning").
            || l.contains("stayed awake using") || l.contains("prevents poisoning") {
            "-immune"
        // A sleeping turn is FireRed's "is fast asleep." (STRINGID_PKMNFASTASLEEP), not "fell asleep!" (falling asleep);
        // a frozen turn "is frozen solid!" (STRINGID_PKMNISFROZEN), not "was frozen solid!" (being frozen, MA-3).
        // A disabled move not used (CANCELLER_DISABLED: "... is disabled!", MB-8) is a turn lost too, and so is a
        // recharging turn (CANCELLER_RECHARGE: "... must recharge!", MA-2).
        // DAMP ("prevents ... from using", STRINGID_PKMNPREVENTSUSAGE): the simulator's "cant ... [from] ability: Damp".
        } else if l.contains(" from using ") || l.contains("can't move") || l.contains("fast asleep") || l.contains("is frozen solid") || l.contains("flinched") || l.contains("is disabled!") || l.contains("must recharge!")
            // A move IMPRISON sealed (CANCELLER_IMPRISONED: "... can't use the sealed ...!") is a turn lost too.
            || l.contains("can't use the sealed")
            // FOCUS PUNCH hit first (BattleScript_EffectFocusPunch: "... lost its focus and couldn't move!", E-1b).
            || l.contains("lost its focus") {
            "cant"
        } else {
            continue;
        };
        out.push(tag.to_string());
    }
    out
}

/// BL-3150: `side`'s Pokemon fainted and another of its party (a case's bench) is able: it comes in (SwitchInClearSetData,
/// the slot, the switch-in effects), the battle going on (Battle::after_replacement). p2, a trainer, sends FireRed's
/// choice (engine::most_suitable_switch_in, the fainted one leaving); p1 the case's next "sends" place, else the first
/// able one. Nothing when none is able.
fn replace_fainted(b: &mut Battle, data: &battle::Data, all: &BattleData, side: usize, sends: &mut std::collections::VecDeque<usize>) -> Result<(), String> {
    if b.mons[side].hp != 0 || b.party_order[side].len() < 2 {
        return Ok(());
    }
    let active = b.party_active[side];
    b.party_order[side][active] = b.mons[side].clone();
    let able: Vec<usize> = (0..b.party_order[side].len()).filter(|&i| i != active && b.party_order[side][i].hp != 0).collect();
    let Some(&first) = able.first() else { return Ok(()) };
    let slot = if side == 1 {
        let mons: Vec<&battle::Mon> = able.iter().map(|&i| &b.party_order[1][i]).collect();
        crate::engine::most_suitable_switch_in(b, all, 1, &mons)?.map_or(first, |k| able[k])
    } else {
        sends.pop_front().and_then(|n| n.checked_sub(1)).filter(|i| able.contains(i)).unwrap_or(first)
    };
    b.winner = None;
    let mon = b.party_order[side][slot].clone();
    b.enter(side, mon);
    b.set_active(side, slot);
    crate::engine::switch_in_effects(b, all, side)?;
    b.after_replacement(data)
}

/// Whether a run is under Modern's rules: the case's "rules" field, else MA0_RULES, says "modern".
pub fn rules_modern(case: &Value) -> bool {
    let rules = case["rules"].as_str().map(str::to_string).or_else(|| std::env::var("MA0_RULES").ok()).unwrap_or_default();
    rules.eq_ignore_ascii_case("modern")
}

/// Runs one case; Err names the first roll the case did not fix.
pub fn run_case(case: &Value, data: &battle::Data, all: &BattleData) -> Result<Value, String> {
    run_case_shown(case, data, all, None)
}

/// A turn's show: the script commands that showed something, in the order the scripts ran them, and the events the
/// battle left (0.11.0 W-1, WS-6), with the log lines of that turn.
pub type TurnShow = (Vec<&'static str>, Vec<crate::show::ShowEvent>, Vec<String>);

/// `run_case`, also giving each turn's show to `sink` (the proof that no show command is dropped).
pub fn run_case_shown(case: &Value, data: &battle::Data, all: &BattleData, mut sink: Option<&mut Vec<TurnShow>>) -> Result<Value, String> {
    // Kinds by the simulator's id (lower case, letters and digits), as run-case.js prints them.
    let names = [norm(case["p1"]["species"].as_str().unwrap_or("")), norm(case["p2"]["species"].as_str().unwrap_or(""))];
    let mut b = Battle::new(data, 1);
    let modern = rules_modern(case);
    b.mons = vec![mon(data, all, &case["p1"], modern)?, mon(data, all, &case["p2"], modern)?];
    // A case's bench ("bench": [Pokemon], #109): it stands behind the side's Pokemon. A move after which the user
    // leaves takes the first of it (the simulator's "switch 2"); a forced switch draws from it by the case's roll.
    let mut bench_names: [Vec<String>; 2] = Default::default();
    for (s, key) in ["p1", "p2"].into_iter().enumerate() {
        if let Some(list) = case[key]["bench"].as_array() {
            let mut order = vec![b.mons[s].clone()];
            for p in list {
                order.push(mon(data, all, p, modern)?);
                bench_names[s].push(norm(p["species"].as_str().unwrap_or("")));
            }
            b.party_order[s] = order;
            b.party_active[s] = 0;
            b.baton_target[s] = Some(1);
        }
    }
    // The kind in the field by the simulator's id: the case's own, or the bench's one that came in.
    let name = |b: &Battle, s: usize| match b.party_active[s] {
        0 => names[s].clone(),
        i => bench_names[s].get(i - 1).cloned().unwrap_or_else(|| names[s].clone()),
    };
    b.flags = 3;
    // A wild battle unless the case says "trainer": true (the simulator's battles are one against one and
    // trainer-style: ROAR, WHIRLWIND and TELEPORT fail there, as FireRed's do against a trainer with no other Pokemon).
    b.is_wild = !case["trainer"].as_bool().unwrap_or(false);
    // The rules the case is compared under (D-303, EM-9: each rule a named switch). "modern" turns on Modern's rows
    // that reach the engine today: the physical / special split (MB-1) here, and Modern's numbers (MB-2) in the data
    // the runner loads (run_one_case). Anything else is FireRed's rules.
    b.split = rules_modern(case);
    b.modern_formula = rules_modern(case);
    b.modern_crit = rules_modern(case);
    b.modern_fractions = rules_modern(case);
    b.modern_status = rules_modern(case);
    b.modern_types = rules_modern(case);
    b.modern_details = rules_modern(case);
    // AB-1: each ability in today's form under Modern's rules, FireRed's own otherwise (the ABILITIES row, which the
    // cases follow with the others).
    b.modern_abilities = rules_modern(case);
    // S-8: the player's badges (bit n: FLAG_BADGE0{n+1}_GET) when the case gives them ("badges" on p1); the simulator has
    // no badge rule.
    if let Some(bits) = case["p1"]["badges"].as_u64() {
        b.set_badges(bits as u8);
    }
    b.log.clear();
    b.show_trace = sink.as_ref().map(|_| Vec::new());
    // The battle's start (its speed order and turn number) as the first turn's rolls say.
    let first = case["turns"][0]["rolls"].as_object().cloned().unwrap_or_default();
    battle::tell(first);
    b.begin()?;
    let t = battle::untell();
    if let Some(e) = t.unnamed {
        return Err(format!("battle start: {e}"));
    }
    // The start's own commands (an ability that acts as it comes in) go with its log, which the first turn clears: not a turn's show.
    if let Some(trace) = b.show_trace.as_mut() {
        trace.clear();
    }
    // BL-3150: a side's "sends" (the simulator's "switch N", N the place in the team from 1) answer its switch
    // requests in order; with none, the first able one (the simulator's "switch 2").
    let mut sends: [std::collections::VecDeque<usize>; 2] = ["p1", "p2"]
        .map(|k| case[k]["sends"].as_array().map(|v| v.iter().filter_map(Value::as_u64).map(|n| n as usize).collect()).unwrap_or_default());
    let mut turns = Vec::new();
    for (i, turn) in case["turns"].as_array().ok_or("no turns")?.iter().enumerate() {
        let slot = |k: &str| turn[k].as_str().and_then(|c| c.strip_prefix("move ")).and_then(|n| n.parse::<usize>().ok()).unwrap_or(1) - 1;
        let mut rolls = turn["rolls"].as_object().cloned().unwrap_or_default();
        rolls.insert("foe_slot".into(), json!(slot("p2")));
        // A battle already ended (a one-hit KO on turn 1) plays no more turns: the simulator reports them empty.
        if b.mons.iter().any(|m| m.hp == 0) {
            turns.push(json!({ "turn": i + 1, "order": [], "events": [], "log": [], "rolls_used": [],
                "p1": side(&b, 0, &name(&b, 0)), "p2": side(&b, 1, &name(&b, 1)), "field": turns.last().map_or(Value::Null, |t: &Value| t["field"].clone()) }));
            continue;
        }
        let from = b.log.len();
        let starts = b.log_starts;
        let used_from = b.used.len();
        battle::tell(rolls);
        let played = b.play(data, slot("p1"));
        let t = battle::untell();
        if let Some(e) = t.unnamed {
            return Err(format!("turn {}: {e}", i + 1));
        }
        played?;
        // BL-3150: a fainted Pokemon with another able to come in is replaced in its turn, as the simulator answers its
        // switch request: p2 by FireRed's choice (engine::most_suitable_switch_in), p1 by the case's "sends".
        for s in 0..2 {
            replace_fainted(&mut b, data, all, s, &mut sends[s])?;
        }
        if let Some(sink) = sink.as_deref_mut() {
            let trace = b.show_trace.as_mut().map(std::mem::take).unwrap_or_default();
            sink.push((trace, b.show_events(), b.log.clone()));
        }
        // A turn that starts a new log (Battle::play clears it, log_starts counts) is all of it; one that adds to
        // the last turn's is what follows. Reading `from` on a cleared log lost a later turn's lines (D-308 4).
        let from = if b.log_starts != starts { 0 } else { from.min(b.log.len()) };
        let lines: Vec<String> = b.log.iter().skip(from).cloned().collect();
        let mut order: Vec<&str> = b.used.iter().skip(used_from).map(|(_, s)| if *s == 0 { "p1" } else { "p2" }).collect();
        // A side that charged a two-turn move this turn moved too in the simulator's report ("|move|...|[still]"):
        // before the other side if the turn's first line is not the other side's move (MB-8).
        for side in b.battlers() {
            let tag = if side == 0 { "p1" } else { "p2" };
            if charging(&b, side).is_some() && !order.contains(&tag) {
                let other = b.mons[1 - side].name.to_uppercase();
                let other_first = lines.first().is_some_and(|l| l.to_uppercase().contains(&format!("{other} USED")));
                if other_first { order.push(tag) } else { order.insert(0, tag) }
            }
        }
        let weather = if b.weather & 0b111 != 0 { json!("raindance") } else if b.weather & (0b11 << 5) != 0 { json!("sunnyday") } else if b.weather & (0b11 << 3) != 0 { json!("sandstorm") } else if b.weather & (1 << 7) != 0 { json!("hail") } else if b.weather & (1 << 8) != 0 { json!("snow") } else { Value::Null };
        turns.push(json!({ "turn": i + 1, "order": order, "events": events(&lines), "log": lines, "rolls_used": t.used,
            "p1": side(&b, 0, &name(&b, 0)), "p2": side(&b, 1, &name(&b, 1)),
            "field": { "weather": weather, "weather_turns": if weather.is_null() { Value::Null } else { json!(b.weather_turns) },
                       "terrain": Value::Null, "terrain_turns": Value::Null, "pseudo": pseudo(&b) } }));
    }
    Ok(json!({ "case": case["name"], "simulator": "firered engine (new engine on)", "turns": turns }))
}

#[cfg(test)]
mod tests {
    /// A Pokemon falling asleep is no event; a turn it sleeps through is one (the runner read "fell asleep!" as a
    /// turn it could not move, which put a second "cant" on DREAM EATER's case and on SLEEP POWDER's first turn).
    #[test]
    fn falling_asleep_is_not_a_turn_lost() {
        let lines = ["Wild PIDGEY
fell asleep!".to_string(), "Wild PIDGEY is fast asleep.".to_string()];
        assert_eq!(super::events(&lines), ["cant"]);
    }

    /// IMPRISON's sealed move costs the foe its turn: the simulator's "cant" (F5, the gen3 IMPRISON case).
    #[test]
    fn a_sealed_move_is_a_turn_lost() {
        let lines = ["RATTATA sealed the opponent's move(s)!".to_string(), "Wild PIDGEY can't use the sealed SPLASH!".to_string()];
        assert_eq!(super::events(&lines), ["cant"]);
    }

    /// A case is a wild battle unless it says "trainer": true: TELEPORT leaves a wild battle and fails against a trainer,
    /// in FireRed as in the simulator's trainer-style battles.
    #[test]
    fn a_trainer_case_is_a_trainer_battle() {
        let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        let run = |trainer: bool| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
            let mut case = serde_json::json!({ "name": "teleport", "rules": "firered", "p1": { "species": "Abra", "level": 50, "moves": ["teleport", "splash"] },
                "p2": { "species": "Pidgey", "level": 5, "moves": ["splash"] }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            if trainer {
                case["trainer"] = serde_json::json!(true);
            }
            super::run_case(&case, &crate::battle::Data::source(), &all).map(|v| v["turns"][0]["events"].clone())
        };
        let (wild, trainer) = (run(false), run(true));
        assert_eq!(trainer, Ok(serde_json::json!(["-fail"])), "wild {wild:?}");
        // In a wild battle TELEPORT goes on to leave (its escape draws a roll no case names yet): no "-fail".
        assert_ne!(wild, trainer);
    }

    /// MB-3 on the engine's path: a case under Modern's rules plays the newest games' damage order. EMBER from
    /// CHARMANDER into BULBASAUR (same numbers and stats in both tables), the lowest roll: the simulator's generation 9
    /// leaves 76 HP (harness ember-low); FireRed's order, as the same case under FireRed's rules shows, 75.
    #[test]
    fn a_modern_case_plays_the_newest_damage_order() {
        let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        let hp = |rules: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "low", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
            let case = serde_json::json!({ "name": "ember", "rules": rules, "p1": { "species": "Charmander", "level": 50, "moves": ["ember", "splash"] },
                "p2": { "species": "Bulbasaur", "level": 50, "moves": ["splash"] }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["p2"]["hp"].as_u64().unwrap()
        };
        assert_eq!(hp("modern"), 76);
        assert_eq!(hp("firered"), 75);
        // MB-4: a critical QUICK ATTACK from RATTATA into PIDGEY (same numbers and stats in both tables), the highest
        // roll: the simulator's generation 9 leaves 61 HP (harness quickattack-crit); FireRed's two times leaves less.
        let crit = |rules: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": true, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
            let case = serde_json::json!({ "name": "qa", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": ["quickattack", "splash"] },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"] }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["p2"]["hp"].as_u64().unwrap()
        };
        assert_eq!(crit("modern"), 61);
        assert!(crit("firered") < 61);
        // MB-6: a burned RATTATA (105 HP) loses 1/16 at the turn's end under Modern's rules (99, harness mb6-burn) and
        // FireRed's 1/8 (92); confused on turn 2 with the self-hit told true, it hurts itself under Modern (one in
        // three's roll) and moves under FireRed's (one in two's roll, told: it moves).
        let one = |rules: &str, p1: serde_json::Value, p2: serde_json::Value, extra: serde_json::Value| {
            let mut rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535, "onStart:2-6": 3, "onBeforeMove:1/2": true });
            rolls.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let turn = serde_json::json!({ "p1": "move 1", "p2": "move 1", "rolls": rolls });
            let case = serde_json::json!({ "name": "status", "rules": rules, "p1": p1, "p2": p2, "turns": [turn.clone(), { "p1": "move 1", "p2": "move 2", "rolls": rolls }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()
        };
        let burned = serde_json::json!({ "species": "Rattata", "level": 50, "moves": ["splash"], "status": "brn" });
        let pidgey = serde_json::json!({ "species": "Pidgey", "level": 50, "moves": ["splash", "splash"] });
        let hp = |out: &serde_json::Value| out["turns"][0]["p1"]["hp"].as_u64().unwrap();
        assert_eq!(hp(&one("modern", burned.clone(), pidgey.clone(), serde_json::json!({}))), 99);
        assert_eq!(hp(&one("firered", burned, pidgey, serde_json::json!({}))), 92);
        let rattata = serde_json::json!({ "species": "Rattata", "level": 50, "moves": ["splash"] });
        let confuser = serde_json::json!({ "species": "Pidgey", "level": 50, "moves": ["confuseray", "splash"] });
        let hurt = serde_json::json!({ "onBeforeMove:33/100": true });
        let after = |out: &serde_json::Value| out["turns"][1]["p1"]["hp"].as_u64().unwrap();
        assert!(after(&one("modern", rattata.clone(), confuser.clone(), hurt.clone())) < 105, "hurts itself");
        assert_eq!(after(&one("firered", rattata, confuser, hurt)), 105, "FireRed's roll is its own");
        // MB-7: the newest types' immunities. SLEEP POWDER on BULBASAUR (GRASS) and THUNDER WAVE on PIKACHU (ELECTRIC)
        // do nothing under Modern ("It doesn't affect", harness mb7 cases) and work under FireRed's rules.
        let status_of = |rules: &str, user: &str, mv: &str, target: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535, "onStart:2-5": 3 });
            let case = serde_json::json!({ "name": "immune", "rules": rules, "p1": { "species": user, "level": 50, "moves": [mv], "ability": "No Ability" },
                "p2": { "species": target, "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            let out = super::run_case(&case, &crate::battle::Data::source(), &all).unwrap();
            (out["turns"][0]["p2"]["status"].clone(), out["turns"][0]["events"].clone())
        };
        assert_eq!(status_of("modern", "Oddish", "sleeppowder", "Bulbasaur"), (serde_json::Value::Null, serde_json::json!(["-immune"])));
        assert_eq!(status_of("firered", "Oddish", "sleeppowder", "Bulbasaur").0, "slp");
        assert_eq!(status_of("modern", "Pidgey", "thunderwave", "Pikachu"), (serde_json::Value::Null, serde_json::json!(["-immune"])));
        assert_eq!(status_of("firered", "Pidgey", "thunderwave", "Pikachu").0, "par");
        // GASTLY and MAGNEMITE are not in the released battle data: the runner makes them from the engine's whole data.
        // MEAN LOOK does not hold a GHOST under Modern ("-immune", harness mb7-ghost-meanlook).
        assert_eq!(status_of("modern", "Pidgey", "meanlook", "Gastly").1, serde_json::json!(["-immune"]));
        assert_eq!(status_of("firered", "Pidgey", "meanlook", "Gastly").1, serde_json::json!([]));
        // BITE into MAGNEMITE (ELECTRIC and STEEL): STEEL no longer halves DARK under Modern (harness mb7-dark-steel:
        // 76 of 100 HP left; FireRed's halving 92).
        let bitten = |rules: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
            let case = serde_json::json!({ "name": "steel", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": ["bite"], "ability": "No Ability" },
                "p2": { "species": "Magnemite", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["p2"]["hp"].as_u64().unwrap()
        };
        assert_eq!(bitten("firered"), 92);
        assert!(bitten("modern") < 92);
        // MB-8: WRAP from RATTATA into PIDGEY over two turns (same numbers in both tables): the simulator's
        // generation 9 binds for 5 (4 and 3 left) at 1/8 a turn (86 then 57 HP), generation 3 at 1/16 (93, 71); DISABLE
        // lasts 4 turns under Modern (3 left after its turn) and FireRed's told 3 (2 left).
        let two = |rules: &str, mv: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535,
                "durationCallback:5-7": 5, "durationCallback:3-7": 5, "durationCallback:2-6": 3 });
            let turn = serde_json::json!({ "p1": "move 1", "p2": "move 1", "rolls": rolls });
            let case = serde_json::json!({ "name": "details", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": [mv, "splash"], "ability": "No Ability" },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [turn.clone(), turn] });
            let out = super::run_case(&case, &crate::battle::Data::source(), &all).unwrap();
            out["turns"].as_array().unwrap().iter().map(|t| (t["p2"]["hp"].as_u64().unwrap(), t["p2"]["volatiles"].clone())).collect::<Vec<_>>()
        };
        let wrap = |rules| two(rules, "wrap").into_iter().map(|(hp, v)| (hp, v["partiallytrapped"].clone())).collect::<Vec<_>>();
        assert_eq!(wrap("modern"), [(86, serde_json::json!(4)), (57, serde_json::json!(3))]);
        assert_eq!(wrap("firered"), [(93, serde_json::json!(4)), (71, serde_json::json!(3))]);
        assert_eq!(two("modern", "disable")[1].1["disable"], 3);
        assert_eq!(two("firered", "disable")[1].1["disable"], 2);
        // MB-8 part 2b: FireRed's "is already paralyzed!" is a failure in both (harness mb2-thunderwave); a second
        // FORESIGHT on an identified target fails under Modern only (FireRed's script has no such branch).
        let events = |rules: &str, mv: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535, "onBeforeMove:1/4": false });
            let turn = serde_json::json!({ "p1": "move 1", "p2": "move 1", "rolls": rolls });
            let case = serde_json::json!({ "name": "fails", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": [mv], "ability": "No Ability" },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [turn.clone(), turn] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][1]["events"].clone()
        };
        assert_eq!(events("firered", "thunderwave"), serde_json::json!(["-fail"]));
        assert_eq!(events("modern", "foresight"), serde_json::json!(["-fail"]));
        assert_eq!(events("firered", "foresight"), serde_json::json!([]));
        // MB-8 part 2c: GROWTH raises ATTACK too and MINIMIZE evasion by two under Modern (harness mb2-growth,
        // mb2-minimize: +1 / +2 after one use); FireRed's GROWTH leaves ATTACK and MINIMIZE gives +1.
        let boosts = |rules: &str, mv: &str| {
            let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
            let case = serde_json::json!({ "name": "boosts", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": [mv], "ability": "No Ability" },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["p1"]["boosts"].clone()
        };
        assert_eq!((boosts("modern", "growth")["atk"].clone(), boosts("firered", "growth")["atk"].clone()), (serde_json::json!(1), serde_json::json!(0)));
        assert_eq!((boosts("modern", "minimize")["evasion"].clone(), boosts("firered", "minimize")["evasion"].clone()), (serde_json::json!(2), serde_json::json!(1)));
        assert_eq!((boosts("modern", "tailglow")["spa"].clone(), boosts("firered", "tailglow")["spa"].clone()), (serde_json::json!(3), serde_json::json!(2)));
        // MB-8 part 2e: DIG's charging turn is reported as the simulator reports it (harness mb2-dig, both
        // generations): RATTATA in the turn's order before PIDGEY, with twoturnmove and dig (out of reach).
        let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
        let case = serde_json::json!({ "name": "dig", "p1": { "species": "Rattata", "level": 50, "moves": ["dig"], "ability": "No Ability" },
            "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
        let t = super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0].clone();
        assert_eq!(t["order"], serde_json::json!(["p1", "p2"]));
        assert_eq!(t["p1"]["volatiles"], serde_json::json!({ "twoturnmove": 1, "dig": 1 }));
        // MB-8 part 2f: BIDE's turns left and FURY CUTTER's run are reported as the simulator reports them (harness
        // mb2-bide: bide 2 after its first turn; mb2-furycutter: furycutter 1).
        let first = |mv: &str| {
            let case = serde_json::json!({ "name": "vol", "p1": { "species": "Rattata", "level": 50, "moves": [mv], "ability": "No Ability" },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls.clone() }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["p1"]["volatiles"].clone()
        };
        assert_eq!(first("bide"), serde_json::json!({ "bide": 2 }));
        assert_eq!(first("furycutter"), serde_json::json!({ "furycutter": 1 }));
        // MB-8 part 2f: MUD SPORT is a field state for 5 turns under Modern (harness mb2-mudsport: 4 left after its turn),
        // on the user under FireRed's rules (no field state).
        let field = |rules: &str| {
            let case = serde_json::json!({ "name": "sport", "rules": rules, "p1": { "species": "Rattata", "level": 50, "moves": ["mudsport"], "ability": "No Ability" },
                "p2": { "species": "Pidgey", "level": 50, "moves": ["splash"], "ability": "No Ability" }, "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls.clone() }] });
            super::run_case(&case, &crate::battle::Data::source(), &all).unwrap()["turns"][0]["field"]["pseudo"].clone()
        };
        assert_eq!(field("modern"), serde_json::json!({ "mudsport": 4 }));
        assert_eq!(field("firered"), serde_json::json!({}));
    }

    /// D-308 4: Battle::play starts each turn's log afresh, so a later turn shorter than the one before kept no lines
    /// and no events. TELEPORT's case: turn 1 has four lines; turn 2 (MEAN LOOK again, TELEPORT held) has its own.
    #[test]
    fn a_later_turn_s_lines_are_its_own() {
        let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        let rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
        let case = serde_json::json!({ "name": "log", "p1": { "species": "Geodude", "level": 50, "moves": ["teleport", "splash"] },
            "p2": { "species": "Pidgey", "level": 50, "moves": ["meanlook"] },
            "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls }, { "p1": "move 1", "p2": "move 1", "rolls": rolls }] });
        let out = super::run_case(&case, &crate::battle::Data::source(), &all).unwrap();
        let log = |t: usize| out["turns"][t]["log"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().replace('\n', " ")).collect::<Vec<_>>();
        assert!(log(0).iter().any(|l| l == "GEODUDE used TELEPORT!"), "{:?}", log(0));
        assert!(log(1).iter().any(|l| l == "GEODUDE used TELEPORT!") && log(1).iter().any(|l| l.contains("used MEAN LOOK!")), "{:?}", log(1));
    }

    /// 0.11.0 W-1, WS-6: what one case's turns showed names exactly the commands the scripts ran (none dropped), keeps
    /// every line of the log in its place, and each health bar ends where the HP really went.
    fn check_show(name: &str, turns: &[super::TurnShow]) -> Vec<String> {
        use crate::show::ShowEvent;
        let mut faults = Vec::new();
        for (i, (trace, events, log)) in turns.iter().enumerate() {
            let named: Vec<&str> = events.iter().filter_map(ShowEvent::command).collect();
            if &named != trace {
                faults.push(format!("{name} turn {}: the scripts ran {trace:?}, the events name {named:?}", i + 1));
            }
            let lines: Vec<&String> = events.iter().filter_map(|e| if let ShowEvent::Line { text, .. } = e { Some(text) } else { None }).collect();
            if lines.len() != log.len() || lines.iter().zip(log).any(|(a, b)| *a != b) {
                faults.push(format!("{name} turn {}: the lines {lines:?} are not the log {log:?}", i + 1));
            }
            // A bar that plays ends where the next data update of that side says (Cmd_healthbarupdate then Cmd_datahpupdate).
            for (k, e) in events.iter().enumerate() {
                if let ShowEvent::HealthBarUpdate { side, from, to, plays: true, .. } = e {
                    let data = events[k + 1..].iter().find_map(|d| match d {
                        ShowEvent::DataHpUpdate { side: s, from: f, to: t, substitute: false, .. } if s == side => Some((*f, *t)),
                        _ => None,
                    });
                    if data != Some((*from, *to)) {
                        faults.push(format!("{name} turn {}: the bar of side {side} runs {from} to {to}, the HP went {data:?}", i + 1));
                    }
                }
            }
        }
        faults
    }

    fn replay(dir: &std::path::Path, modern: bool, faults: &mut Vec<String>, count: &mut (usize, usize)) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                replay(&path, modern, faults, count);
                continue;
            }
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Some(case) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).filter(|c| c["turns"].is_array()) else { continue };
            if super::rules_modern(&case) != modern {
                continue;
            }
            let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
            let mut data = crate::battle::Data::source();
            let mut all = all;
            if modern {
                data = data.with_modern_numbers().unwrap();
                all = all.with_modern_numbers().unwrap();
            }
            crate::engine::enable(all.clone());
            let mut sink = Vec::new();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // A case the engine cannot play yet (an error) is not this proof's: the comparison reports it.
            if super::run_case_shown(&case, &data, &all, Some(&mut sink)).is_err() {
                count.1 += 1;
                continue;
            }
            count.0 += 1;
            faults.extend(check_show(&name, &sink));
        }
    }

    /// The comparison cases, replayed under FireRed's rules: no show command is dropped. SHOW_CASES names the folder
    /// (the harness's `cases`, the default is the sibling `showdown-src`); the inline cases always run.
    #[test]
    fn show_events_drop_no_script_command() {
        let mut faults = Vec::new();
        let mut count = (0, 0);
        let rolls = |damage: &str, hit: bool| serde_json::json!({ "hit": hit, "crit": false, "damage": damage, "speedtie": "keep", "secondary": false, "turnnumber": 65535 });
        let inline = [
            // A physical move, a special move, a status move on itself, a stat drop on the other side, a miss.
            ("tackle", "Rattata", "tackle", "Pidgey", true),
            ("ember", "Charmander", "ember", "Bulbasaur", true),
            ("harden", "Squirtle", "harden", "Pidgey", true),
            ("growl", "Rattata", "growl", "Pidgey", true),
            ("miss", "Rattata", "tackle", "Pidgey", false),
            ("faint", "Charmander", "scratch", "Caterpie", true),
        ];
        for (name, mine, mv, foe, hit) in inline {
            let level = if name == "faint" { 50 } else { 20 };
            let foe_level = if name == "faint" { 3 } else { 20 };
            let case = serde_json::json!({ "name": name, "rules": "firered", "p1": { "species": mine, "level": level, "moves": [mv, "splash"] },
                "p2": { "species": foe, "level": foe_level, "moves": ["tackle"] },
                "turns": [{ "p1": "move 1", "p2": "move 1", "rolls": rolls("high", hit) }, { "p1": "move 1", "p2": "move 1", "rolls": rolls("low", hit) }] });
            let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
            crate::engine::enable(all.clone());
            let mut sink = Vec::new();
            let out = super::run_case_shown(&case, &crate::battle::Data::source(), &all, Some(&mut sink));
            assert!(out.is_ok(), "{name}: {out:?}");
            assert!(!sink.is_empty());
            faults.extend(check_show(name, &sink));
            // The turn showed its moves: an attack animation for a move that landed, none for the miss.
            let first = &sink[0].1;
            let attacks = first.iter().filter(|e| matches!(e, crate::show::ShowEvent::AttackAnimation { plays: true, .. })).count();
            assert_eq!(attacks > 0, hit, "{name}: {first:?}");
            // FireRed's own order for a hit (BattleScript_EffectHit): the "used" line, the attacker's clip, the sound, the
            // target's hurt, the bar, the data (attackstring, attackanimation, waitanimation, effectivenesssound,
            // hitanimation, waitstate, healthbarupdate, datahpupdate), whatever the player's side.
            if name == "tackle" || name == "ember" {
                let names: Vec<&str> = first.iter().filter_map(crate::show::ShowEvent::command).collect();
                let expect = ["attackanimation", "waitanimation", "effectivenesssound", "hitanimation", "waitstate", "healthbarupdate", "datahpupdate"];
                let mut at = 0;
                for want in expect {
                    at += names[at..].iter().position(|n| *n == want).unwrap_or_else(|| panic!("{name}: {want} after {at} in {names:?}")) + 1;
                }
                // The attacker's clip is the move's own kind (WS-3): TACKLE physical, EMBER special.
                let class = first.iter().find_map(|e| if let crate::show::ShowEvent::AttackAnimation { class, side: 0, .. } = e { Some(*class) } else { None });
                let want = if name == "tackle" { crate::show::AttackClass::Physical } else { crate::show::AttackClass::Special };
                assert_eq!(class, Some(want), "{name}: {first:?}");
            }
            // A miss (FireRed's own miss script): the move is said, no clip plays, the miss is the sound's result, the line says it.
            if name == "miss" {
                assert!(first.iter().any(|e| matches!(e, crate::show::ShowEvent::EffectivenessSound { side: 1, result: crate::show::Effect::Missed })), "{name}: {first:?}");
                assert!(!first.iter().any(|e| matches!(e, crate::show::ShowEvent::HitAnimation { side: 1, plays: true })), "{name}: {first:?}");
            }
            if name == "harden" {
                let class = first.iter().find_map(|e| if let crate::show::ShowEvent::AttackAnimation { class, side: 0, at_self, .. } = e { Some((*class, *at_self)) } else { None });
                assert_eq!(class, Some((crate::show::AttackClass::Status, true)), "{name}: {first:?}");
            }
            if name == "growl" {
                let class = first.iter().find_map(|e| if let crate::show::ShowEvent::AttackAnimation { class, side: 0, at_self, .. } = e { Some((*class, *at_self)) } else { None });
                assert_eq!(class, Some((crate::show::AttackClass::Status, false)), "{name}: {first:?}");
            }
        }
        let dir = std::env::var("SHOW_CASES").unwrap_or_else(|_| "../../showdown-src/harness/cases".into());
        replay(std::path::Path::new(&dir), false, &mut faults, &mut count);
        eprintln!("show proof: {} cases replayed under FireRed's rules, {} the engine does not play", count.0, count.1);
        assert!(faults.is_empty(), "show commands dropped or misplaced:
{}", faults.join("
"));
    }

    /// The same under MODERN BATTLES' rules; run alone (the engine's data is the process's first): by hand.
    #[test]
    #[ignore = "slow: the cases under Modern's rules (run alone: the engine's data is set once per process)"]
    fn show_events_drop_no_script_command_modern() {
        let mut faults = Vec::new();
        let mut count = (0, 0);
        let dir = std::env::var("SHOW_CASES").unwrap_or_else(|_| "../../showdown-src/harness/cases".into());
        // The cases are the harness's (showdown-src, outside this repository): where there are none there is nothing to replay.
        if !std::path::Path::new(&dir).is_dir() {
            eprintln!("show proof (Modern): no cases at {dir}; nothing to replay");
            return;
        }
        replay(std::path::Path::new(&dir), true, &mut faults, &mut count);
        eprintln!("show proof: {} cases replayed under Modern's rules, {} the engine does not play", count.0, count.1);
        assert!(count.0 > 0 && faults.is_empty(), "show commands dropped or misplaced:
{}", faults.join("
"));
    }

    /// The runner, by hand: MA0_CASE and MA0_OUT name the files. With MA0_CASE unset (the ordinary run) there is nothing to run.
    #[test]
    fn run_one_case() {
        let Ok(case_file) = std::env::var("MA0_CASE") else { return };
        let case: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(case_file).unwrap()).unwrap();
        let mut data = crate::battle::Data::source();
        let mut all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        // MB-2: under Modern's rules both tables take Modern's numbers before the engine is given its data.
        if super::rules_modern(&case) {
            data = data.with_modern_numbers().unwrap();
            all = all.with_modern_numbers().unwrap();
        }
        crate::engine::enable(all.clone());
        let out = match super::run_case(&case, &data, &all) {
            Ok(v) => v,
            Err(e) => serde_json::json!({ "case": case["name"], "error": e }),
        };
        std::fs::write(std::env::var("MA0_OUT").unwrap(), serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }
}
