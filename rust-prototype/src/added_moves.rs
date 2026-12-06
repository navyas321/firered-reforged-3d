//! MA-W (D-374, BL-3149; design BATTLE-modern-added-moves.md MM-11, MM-13 and section 4): the moves later games
//! added reach the game. Each has a number in the game's tables (saves hold it), its name and a line for the
//! screens, and the kinds numbered 1 to 151 learn by Let's Go's level-up lists under MODERN BATTLES. Every row comes
//! from Modern's shipped table (data/modern.json, made by tools/import_modern.py from the pinned source); nothing of
//! another game's text is shipped: the lines below are written for this game.
//!
//! The gate stays the engine's (engine::claims, E-1c): a move here is only offered or used once the engine claims it
//! under the save's rules; until then it is owed, as an unopened FireRed move is.
use crate::battle::modern_table;
use std::collections::HashMap;

/// FireRed's last move (MOVE_PSYCHO_BOOST): every added move is numbered above it.
pub const FIRERED_LAST: u16 = 354;

/// The number rule (MA-W point 1): an added move's number in the game's tables is the move's own number in the shipped
/// table (`num`: the simulator's national move number, the same in every later game). Every move FireRed lacks has one
/// above FireRed's 354, and no two moves share one, so a move's number never depends on which other rows the table
/// holds: a row added later takes its own number and moves no other. Saves hold these numbers. None for a row whose
/// number breaks the rule (the import is then wrong; `add_to` stops on it).
pub fn number(row: &serde_json::Value) -> Option<u16> {
    let n = row["num"].as_u64()?;
    (n > u64::from(FIRERED_LAST) && n < u64::from(u16::MAX)).then_some(n as u16)
}

/// The added moves' lines for the Summary's MOVES page and REMEMBER MOVES (MM-11): one line each in FireRed's short
/// style, written for this game (no game's text), at most FireRed's longest line (78 characters). Let's Go's added
/// moves, the ones kinds 1 to 151 can come by; Brilliant Diamond's come with their own learn lists.
pub const DESCRIPTIONS: &[(&str, &str)] = &[
    ("MOVE_AIR_SLASH", "The foe is struck with a blade of air. It may make the foe flinch."),
    ("MOVE_AQUA_JET", "The user lunges at the foe at high speed. It is sure to strike first."),
    ("MOVE_BUG_BUZZ", "The user buzzes to make a damaging sound wave. It may lower SP. DEF."),
    ("MOVE_CELEBRATE", "The POKéMON is delighted and celebrates with its TRAINER."),
    ("MOVE_CLEAR_SMOG", "The foe is hit with a clear smog that undoes all of its stat changes."),
    ("MOVE_DARK_PULSE", "The user lets out a wave of dark thoughts. It may make the foe flinch."),
    ("MOVE_DAZZLING_GLEAM", "The user flashes a strong, dazzling light to damage the foe."),
    ("MOVE_DRAGON_PULSE", "The foe is hit by a shock wave sent from the user's open mouth."),
    ("MOVE_DRAGON_TAIL", "Strikes last and knocks the foe away, forcing it out of the battle."),
    ("MOVE_DRILL_RUN", "The user spins like a drill to attack. It has a high critical-hit ratio."),
    ("MOVE_FEINT", "An attack that hits a foe using PROTECT or DETECT and lifts the effect."),
    ("MOVE_FLARE_BLITZ", "A fiery charge that may burn the foe. The user is also hurt by recoil."),
    ("MOVE_FLASH_CANNON", "Light energy is fired at the foe. It may lower the foe's SP. DEF."),
    ("MOVE_FOUL_PLAY", "The foe's own strength is turned against it: its ATTACK sets the damage."),
    ("MOVE_ICE_SHARD", "Chunks of ice are hurled at the foe at high speed. It strikes first."),
    ("MOVE_MOONBLAST", "The power of the moon is used to attack. It may lower the foe's SP. ATK."),
    ("MOVE_NASTY_PLOT", "The user thinks up wicked plans to sharply raise its SP. ATK."),
    ("MOVE_PLAY_ROUGH", "The user plays rough with the foe. It may lower the foe's ATTACK."),
    ("MOVE_POISON_JAB", "The foe is stabbed with a poisoned arm or spike. It may poison the foe."),
    ("MOVE_POWER_WHIP", "The user whirls its vines or tentacles and lashes the foe hard."),
    ("MOVE_QUIVER_DANCE", "A light, mystic dance that raises SP. ATK, SP. DEF and SPEED."),
    ("MOVE_ROOST", "The user lands and rests its body. It restores up to half its max HP."),
    ("MOVE_SCALD", "Boiling water is shot at the foe. It may give the foe a burn."),
    ("MOVE_SHELL_SMASH", "Breaks its shell: sharply raises ATTACK, SP. ATK, SPEED; lowers defenses."),
    ("MOVE_STEALTH_ROCK", "Pointed stones float around the foe's side to hurt any POKéMON sent in."),
    ("MOVE_SUCKER_PUNCH", "Strikes first if the foe is readying an attack. It fails otherwise."),
    ("MOVE_U_TURN", "The user attacks, then hurries back to switch with a waiting POKéMON."),
    ("MOVE_X_SCISSOR", "The user slashes the foe with its scythes or claws crossed like scissors."),
];

/// Whether a move is one of the moves Modern adds (a row of the shipped table's `added_moves`).
pub fn is_added(id: &str) -> bool {
    modern_table()["added_moves"].get(id).is_some()
}

/// An added move's name in FireRed's capitals ("U-TURN"), from the shipped table; None for any other move.
pub fn name(id: &str) -> Option<&'static str> {
    modern_table()["added_moves"].get(id)?["name"].as_str()
}

/// Puts the added moves into the game's tables (core::Data::source): each one's number (`number`) under its constant
/// name, its PP, type, power, accuracy and priority as the screens read FireRed's (the shipped table's: an added move
/// has no FireRed numbers, so it shows these under either rule set), its name and its line; and Let's Go's level-up
/// lists for the kinds numbered 1 to 151, by the game's numbers, read only under MODERN BATTLES
/// (core::Data::level_up_moves). Err names a row that breaks the number rule or meets a number already taken.
pub fn add_to(data: &mut crate::core::Data) -> Result<(), String> {
    let table = modern_table();
    let added = table["added_moves"].as_object().ok_or("no added moves in Modern's table")?;
    let taken: HashMap<u16, String> = data.ids.iter().filter(|(k, _)| k.starts_with("MOVE_")).map(|(k, v)| (*v, k.clone())).collect();
    let descriptions: HashMap<&str, &str> = DESCRIPTIONS.iter().copied().collect();
    for (name, row) in added {
        let id = number(row).ok_or_else(|| format!("{name}: no number above {FIRERED_LAST}"))?;
        if let Some(other) = taken.get(&id) {
            return Err(format!("{name}: number {id} is {other}'s"));
        }
        if data.ids.insert(name.clone(), id).is_some() {
            return Err(format!("{name}: already a constant"));
        }
        let pp = row["pp"].as_u64().ok_or_else(|| format!("{name}: no PP"))? as u8;
        let ty = row["type"].as_i64().filter(|t| *t >= 0).ok_or_else(|| format!("{name}: no type number"))?;
        let mut fields = HashMap::new();
        fields.insert("type".to_string(), ty.to_string());
        fields.insert("power".to_string(), row["power"].as_u64().unwrap_or(0).to_string());
        // "Never misses" (null) is FireRed's accuracy 0, as battle::modern_numbers reads it.
        fields.insert("accuracy".to_string(), row["accuracy"].as_u64().unwrap_or(0).to_string());
        fields.insert("pp".to_string(), pp.to_string());
        fields.insert("priority".to_string(), row["priority"].as_i64().unwrap_or(0).to_string());
        data.moves.insert(id, crate::core::Move { pp, fields });
        let label = row["name"].as_str().map_or_else(|| name.trim_start_matches("MOVE_").replace('_', " "), str::to_string);
        data.text.move_names.insert(id.to_string(), label);
        if let Some(line) = descriptions.get(name.as_str()) {
            data.text.move_descriptions.insert(id.to_string(), (*line).to_string());
        }
    }
    for (kind, row) in table["species"].as_object().ok_or("no kinds in Modern's table")? {
        // D-457 (ST-1): a kind with the newest games' list (the three Kanto starter lines) learns by it, else Let's Go's.
        let Some(list) = row.get("newest_level_up").or_else(|| row.get("letsgo_level_up")).and_then(|l| l.as_array()) else { continue };
        let Some(&species) = data.ids.get(kind) else { continue };
        let mut out = Vec::with_capacity(list.len());
        for entry in list {
            let level = entry[0].as_u64().ok_or_else(|| format!("{kind}: a level-up row with no level"))? as u16;
            let mv = entry[1].as_str().ok_or_else(|| format!("{kind}: a level-up row with no move"))?;
            let id = *data.ids.get(mv).ok_or_else(|| format!("{kind}: {mv} has no number"))?;
            out.push([level, id]);
        }
        data.modern_learnsets.insert(species, out);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MA-W point 1: every added move has a number above FireRed's 354 that no FireRed move or other added move has,
    /// and the number is the row's own: the same numbers come out of a table with a row added later (or one taken
    /// away), so a save's moves never change meaning between versions.
    #[test]
    fn the_number_rule_is_stable() {
        let added = modern_table()["added_moves"].as_object().unwrap();
        let numbers: HashMap<&String, u16> = added.iter().map(|(k, v)| (k, number(v).unwrap())).collect();
        let mut seen: Vec<u16> = numbers.values().copied().collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), added.len(), "no number twice");
        assert!(seen[0] > FIRERED_LAST);
        // A later table: one more row (the simulator's number for a move of a later game) and one row fewer.
        let mut later = added.clone();
        later.insert("MOVE_LATER_ONE".into(), serde_json::json!({"num": 801, "pp": 10, "type": 0}));
        later.remove("MOVE_ACID_SPRAY");
        for (k, v) in &later {
            if let Some(n) = numbers.get(k) {
                assert_eq!(number(v), Some(*n), "{k}");
            }
        }
        // Pinned values: a change here is a change to every save holding the move.
        assert_eq!(numbers[&"MOVE_AIR_SLASH".to_string()], 403);
        assert_eq!(numbers[&"MOVE_ROOST".to_string()], 355);
        assert_eq!(numbers[&"MOVE_U_TURN".to_string()], 369);
        // A number at or under FireRed's last is refused.
        assert_eq!(number(&serde_json::json!({"num": 354})), None);
    }

    /// MA-W points 1 and 3: the game's tables hold every added move under its constant and number, with the name
    /// in FireRed's capitals; every Let's Go move has its own line, no longer than FireRed's longest.
    #[test]
    fn the_tables_name_every_added_move() {
        let d = crate::core::Data::source();
        let added = modern_table()["added_moves"].as_object().unwrap();
        for (k, row) in added {
            let id = d.ids[k];
            assert_eq!(Some(id), number(row));
            assert!(d.moves.contains_key(&id), "{k}");
            let name = d.text.move_name(id).unwrap();
            assert_eq!(name, name.to_uppercase());
        }
        assert_eq!(d.text.move_name(d.ids["MOVE_U_TURN"]), Some("U-TURN"));
        assert_eq!(d.text.move_name(d.ids["MOVE_AIR_SLASH"]), Some("AIR SLASH"));
        // FireRed's own numbers are untouched.
        assert_eq!((d.ids["MOVE_POUND"], d.ids["MOVE_PSYCHO_BOOST"]), (1, 354));
        for (k, row) in added {
            if row["learned_by"].as_array().unwrap().iter().any(|w| w["game"] == "letsgo" && w["partner"] == false) {
                let line = d.text.move_description(d.ids[k]).unwrap_or_else(|| panic!("{k}: no line"));
                assert!(line.chars().count() <= 78 && !line.contains('\n'), "{k}: {line}");
            }
        }
        for (k, _) in DESCRIPTIONS {
            assert!(added.contains_key(*k), "{k}: a line for a move the table lacks");
        }
        // Let's Go's list for kinds 1 to 151 only.
        assert_eq!(d.modern_learnsets.len(), 151);
        assert!(!d.modern_learnsets.contains_key(&d.ids["SPECIES_CHIKORITA"]));
    }

    use crate::core::{Data, OtId, Pokemon, Rng};
    use crate::learn::{self, Step};

    /// The engine's data on for this thread, under the rules given (MODERN BATTLES or not).
    fn engine(modern: bool) {
        crate::engine::set_modern(modern);
    }

    /// The one gate (E-1c): a core move number the engine claims under the rules.
    fn claimed(d: &Data, split: bool) -> impl Fn(u16) -> bool + '_ {
        move |m| {
            d.ids.iter().find(|(k, v)| **v == m && k.starts_with("MOVE_")).is_some_and(|(k, _)| {
                crate::engine::active().is_some_and(|all| crate::engine::claims(all, k, split))
            })
        }
    }

    fn mon(d: &Data, kind: &str, level: u8) -> Pokemon {
        Pokemon::create(d, &mut Rng { state: 7, calls: 0 }, d.ids[kind], level, 0, Some(0), OtId::Player, 1).unwrap()
    }

    /// MA-W point 2 (MM-13): under MODERN BATTLES a level-up teaches an added move by Let's Go's list: PIDGEY (one of
    /// the kinds that battle today) learns AIR SLASH at 27, through the engine's claim. Under FireRed's rules the same
    /// level teaches nothing of the kind.
    #[test]
    fn a_modern_level_up_teaches_an_added_move() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let air = d.ids["MOVE_AIR_SLASH"];
        assert!(claimed(&d, true)(air), "the engine claims AIR SLASH under Modern");
        let mut p = mon(&d, "SPECIES_PIDGEY", 26);
        p.moves[3] = 0;
        p.level = 27;
        let steps = learn::level_up(&d, &mut p, 26, claimed(&d, true)).unwrap();
        assert!(steps.contains(&Step::Learned { move_id: air, slot: 3 }), "{steps:?}");
        assert_eq!((p.moves[3], p.pp[3]), (air, 15), "AIR SLASH with its 15 PP");
        // FireRed's rules: FireRed's list, no added move.
        crate::engine::set_modern(false);
        let fire = Data::source();
        let mut q = mon(&fire, "SPECIES_PIDGEY", 26);
        q.moves[3] = 0;
        q.level = 27;
        let steps = learn::level_up(&fire, &mut q, 26, claimed(&fire, false)).unwrap();
        assert!(steps.iter().all(|s| !matches!(s, Step::Learned { move_id, .. } | Step::Ask { move_id } | Step::Owed { move_id, .. } if *move_id > FIRERED_LAST)), "{steps:?}");
    }

    /// MA-W point 7 (E-1c's gate): an added move the engine does not claim yet is owed at its level, never learned,
    /// and offered at a later level-up once claimed; one it claims is learned. ROOST (PIDGEY at 17) either way.
    #[test]
    fn an_unclaimed_added_move_is_owed() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let roost = d.ids["MOVE_ROOST"];
        let mut p = mon(&d, "SPECIES_PIDGEY", 16);
        p.moves[3] = 0;
        p.level = 17;
        // A gate that does not claim it: owed, said once.
        let without = |m: u16| m != roost && claimed(&d, true)(m);
        let steps = learn::level_up(&d, &mut p, 16, without).unwrap();
        assert!(steps.contains(&Step::Owed { move_id: roost, first: true }), "{steps:?}");
        assert!(!p.moves.contains(&roost) && p.owed_moves.iter().any(|&[m, l]| m == roost && l == 17));
        // The engine's own answer today decides the next level-up.
        p.level = 18;
        let steps = learn::level_up(&d, &mut p, 17, claimed(&d, true)).unwrap();
        if claimed(&d, true)(roost) {
            assert!(steps.contains(&Step::Learned { move_id: roost, slot: 3 }), "{steps:?}");
        } else {
            assert!(!p.moves.contains(&roost) && p.owed_moves.iter().any(|&[m, _]| m == roost), "still owed");
        }
    }

    /// MA-W section 4: REMEMBER MOVES offers a Modern move due at a level already passed (PIDGEY 30: AIR SLASH at 27),
    /// under MODERN BATTLES only.
    #[test]
    fn remember_moves_offers_an_added_move() {
        let mut d = Data::source();
        let air = d.ids["MOVE_AIR_SLASH"];
        let p = mon(&d, "SPECIES_PIDGEY", 30);
        assert!(!learn::rememberable(&d, &p).contains(&air), "FireRed's rules: FireRed's list");
        d.use_modern_numbers(true);
        let mut q = mon(&d, "SPECIES_PIDGEY", 30);
        q.moves = [d.ids["MOVE_TACKLE"], 0, 0, 0];
        let list = learn::rememberable(&d, &q);
        assert!(list.contains(&air), "{list:?}");
        learn::remember(&d, &mut q, air, None).unwrap();
        assert_eq!((q.moves[1], q.pp[1]), (air, 15));
    }

    /// D-457 (ST-1, ST-2, ST-4): under MODERN BATTLES the three Kanto starter lines learn by the newest games' list with
    /// METAL CLAW at 10 for CHARMANDER: a CHARMANDER levelling from 9 to 10 learns it through the player's own path
    /// (the engine's gate); a level-13 one that never got it is OFFERED it, and DRAGON BREATH (12), by REMEMBER MOVES
    /// and not given by itself. FireRed's rules keep FireRed's list (METAL CLAW at 13, FireRed's own line).
    #[test]
    fn starters_learn_the_newest_games_list_under_modern() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let claw = d.ids["MOVE_METAL_CLAW"];
        let breath = d.ids["MOVE_DRAGON_BREATH"];
        let mut c = mon(&d, "SPECIES_CHARMANDER", 9);
        c.moves[3] = 0;
        c.level = 10;
        let steps = learn::level_up(&d, &mut c, 9, claimed(&d, true)).unwrap();
        assert!(steps.contains(&Step::Learned { move_id: claw, slot: 3 }), "{steps:?}");
        // Past both levels already: nothing taught by itself, both offered.
        let mut old = mon(&d, "SPECIES_CHARMANDER", 13);
        old.moves = [d.ids["MOVE_SCRATCH"], d.ids["MOVE_EMBER"], 0, 0];
        let before = old.moves;
        let list = learn::rememberable(&d, &old);
        assert!(list.contains(&claw) && list.contains(&breath), "{list:?}");
        assert_eq!(old.moves, before);
        // FireRed's rules: FireRed's list, METAL CLAW at 13 and no DRAGON BREATH.
        let fire = Data::source();
        let kind = fire.ids["SPECIES_CHARMANDER"];
        assert!(fire.level_up_moves(kind).contains(&[13, claw]) && !fire.level_up_moves(kind).iter().any(|[_, m]| *m == breath));
        assert!(!fire.level_up_moves(kind).contains(&[10, claw]));
    }

    /// D-457 (ST-1): none of the nine kinds' Modern lists holds a move the game lacks (a move of the newest list the
    /// game does not ship is left out by the generator), and every kind of the three lines takes the newest list.
    #[test]
    fn the_starter_lists_hold_only_moves_the_game_has() {
        let mut d = Data::source();
        d.use_modern_numbers(true);
        for name in ["BULBASAUR", "IVYSAUR", "VENUSAUR", "CHARMANDER", "CHARMELEON", "CHARIZARD", "SQUIRTLE", "WARTORTLE", "BLASTOISE"] {
            let kind = d.ids[&format!("SPECIES_{name}")];
            let list = d.level_up_moves(kind);
            assert!(!list.is_empty(), "{name}");
            for [_, m] in list {
                assert!(d.moves.contains_key(m) && d.text.move_name(*m).is_some(), "{name}: move {m} is not in the game");
            }
        }
        let squirtle = d.level_up_moves(d.ids["SPECIES_SQUIRTLE"]);
        assert!(squirtle.contains(&[3, d.ids["MOVE_WATER_GUN"]]), "the newest list: WATER GUN at 3, not Let's Go's 18");
    }

    /// MA-W point 2: wild and trainers' Pokemon without set moves take Let's Go's list under MODERN BATTLES (through
    /// the gate), and never an added move under FireRed's rules.
    #[test]
    fn wild_moves_follow_the_rules_list() {
        engine(true);
        let mut d = Data::source();
        d.use_modern_numbers(true);
        let air = d.ids["MOVE_AIR_SLASH"];
        let mut wild = mon(&d, "SPECIES_PIDGEOTTO", 40);
        crate::encounter::owe_unclaimed_moves(&d, &mut wild, true);
        assert!(wild.moves.contains(&air), "{:?}", wild.moves);
        assert!(d.initial_moves_where(d.ids["SPECIES_PIDGEOTTO"], 40, claimed(&d, true)).contains(&air));
        crate::engine::set_modern(false);
        let fire = Data::source();
        // FireRed's own kinds (MELTAN and MELMETAL, numbered past them, have only Let's Go's list: FireRed has none for them).
        for (&kind, info) in fire.species.iter().filter(|(kind, _)| **kind < crate::added_species::MELTAN) {
            if info.learnset.is_empty() {
                continue;
            }
            for level in [5u8, 20, 40, 60, 100] {
                assert!(fire.initial_moves(kind, level).iter().all(|&m| m <= FIRERED_LAST), "kind {kind} at {level}");
            }
        }
    }

    /// MA-W point 2: under FireRed's rules every list is FireRed's, bit for bit: each kind's level-up list is its
    /// learnset, and a Pokemon made at any level (wild, gift, trainer) knows what the old code gave it
    /// (GiveBoxMonInitialMoveset over the learnset). Under MODERN BATTLES kinds above 151 keep FireRed's.
    #[test]
    fn firered_rules_are_unchanged() {
        let fire = Data::source();
        let old = |kind: u16, level: u8| {
            let mut moves = [0u16; 4];
            for &[l, m] in &fire.species[&kind].learnset {
                if l > u16::from(level) {
                    break;
                }
                if moves.contains(&m) {
                    continue;
                }
                match moves.iter().position(|&x| x == 0) {
                    Some(s) => moves[s] = m,
                    None => {
                        moves.rotate_left(1);
                        moves[3] = m;
                    }
                }
            }
            moves
        };
        for (&kind, info) in &fire.species {
            assert_eq!(fire.level_up_moves(kind), info.learnset.as_slice());
            if info.learnset.is_empty() || info.dex == 0 {
                continue;
            }
            for level in [1u8, 5, 12, 27, 50, 100] {
                assert_eq!(fire.initial_moves(kind, level), old(kind, level), "kind {kind} at {level}");
                let made = Pokemon::create(&fire, &mut Rng { state: 3, calls: 0 }, kind, level, 0, Some(0), OtId::Player, 1).unwrap();
                assert_eq!(made.moves, old(kind, level), "kind {kind} made at {level}");
            }
        }
        let mut modern = Data::source();
        modern.use_modern_numbers(true);
        let chikorita = modern.ids["SPECIES_CHIKORITA"];
        assert_eq!(modern.level_up_moves(chikorita), fire.species[&chikorita].learnset.as_slice());
        let pidgey = modern.ids["SPECIES_PIDGEY"];
        assert_ne!(modern.level_up_moves(pidgey), fire.species[&pidgey].learnset.as_slice());
    }

    /// MA-W point 5: a Pokemon knowing an added move saves and loads with it and its PP; a save without one (as every
    /// older save is) loads to the same thing it was.
    #[test]
    fn a_save_round_trips_an_added_move() {
        let d = Data::source();
        let dir = std::env::temp_dir().join(format!("fr3d-added-moves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut state = crate::core::State::new(&d, 5, 5);
        let old = mon(&d, "SPECIES_PIDGEY", 30);
        state.party.push(old.clone());
        let older = dir.join("older.json");
        state.save(&older).unwrap();
        let back = crate::core::State::load(&d, &older).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&state).unwrap(), "an older save loads unchanged");
        let (air, u_turn) = (d.ids["MOVE_AIR_SLASH"], d.ids["MOVE_U_TURN"]);
        let mut p = old;
        p.moves[1] = air;
        p.pp[1] = 9;
        p.owed_moves = vec![[u_turn, 29]];
        state.party.push(p.clone());
        let path = dir.join("added.json");
        state.save(&path).unwrap();
        let back = crate::core::State::load(&d, &path).unwrap();
        assert_eq!((back.party[1].moves, back.party[1].pp, back.party[1].owed_moves.clone()), (p.moves, p.pp, p.owed_moves));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// MW-1: with MODERN BATTLES off a Pokemon that knows an added move keeps it in its slot with its PP; it cannot be
    /// chosen and one line says so (the other moves still can). Under MODERN BATTLES the engine's claim lets it be
    /// chosen.
    #[test]
    fn mw1_an_added_move_stays_but_cannot_be_chosen_without_modern_battles() {
        use crate::battle::{Battle, Data as BattleRules, Mon};
        engine(false);
        let core = Data::source();
        let rules = BattleRules::source();
        let air = core.ids["MOVE_AIR_SLASH"];
        let mut p = mon(&core, "SPECIES_PIDGEY", 30);
        p.moves = [core.ids["MOVE_TACKLE"], air, 0, 0];
        p.pp = [35, 12, 0, 0];
        let me = Mon::from_pokemon(&rules, &core, &p).expect("a Pokemon with an added move still battles");
        assert_eq!((me.moves[1].as_str(), me.pp[1]), ("MOVE_AIR_SLASH", 12), "kept in its slot with its PP");
        let foe = Mon::from_pokemon(&rules, &core, &mon(&core, "SPECIES_RATTATA", 5)).unwrap();
        let mut b = Battle::wild(&rules, me.clone(), foe.clone(), 255, 9);
        b.set_modern_rules(false);
        assert!(b.is_rules_out(0, 1) && b.is_limited(0, 1) && !b.is_rules_out(0, 0));
        assert_eq!(b.play(&rules, 1).unwrap_err(), "PIDGEY can't use AIR SLASH without MODERN BATTLES!");
        assert_eq!(b.mons[0].pp[1], 12, "no PP spent");
        // Under MODERN BATTLES the engine claims it: no refusal.
        crate::engine::set_modern(true);
        let modern = rules.with_modern_numbers().unwrap();
        let mut b = Battle::wild(&modern, me, foe, 255, 9);
        b.set_modern_rules(true);
        assert!(!b.is_rules_out(0, 1));
    }
}
