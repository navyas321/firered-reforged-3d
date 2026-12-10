//! RULES PRESET PARITY, the library's half (row battle-rules-preset-parity, design/RULES-modern-mechanics.md sections 2a, 4 and 6).
//! Both ways to play, FireRed's original rules and the modern rules, are checked row by row: every rule row (rules_rows.rs) has a witness, a test
//! that goes through the game's own code and real data with the rule or the battle switch it turns on (MODERN) and off (ORIGINAL: `Rules::firered()`, or
//! the engine's own flag that `Rules::split` sets, as the field hands it to a battle) and asserts the row's stated difference. A row with no witness is
//! listed and the census fails; the list must be empty. The rows whose code is the game's (the bin crate) are in rules_parity_bin.rs, checked the same way.
use crate::core::{Data, OtId, Pokemon, Rules, State};
use crate::rules_rows::{rows, Home, SAME_IN_BOTH};

/// Each witness: the row it is for and the test that holds it. Most are tests that were written with their feature and already play the row under both
/// rules; the rest are at the foot of this file.
fn witnesses() -> Vec<(&'static str, &'static str, fn())> {
    vec![
        ("split", "battle::the_split_asks_the_move_and_firered_original_is_unchanged", crate::battle::tests::the_split_asks_the_move_and_firered_original_is_unchanged),
        ("split in the engine's turn", "engine::under_the_split_the_category_is_modern_s", crate::engine::tests::under_the_split_the_category_is_modern_s),
        ("modern formula", "battle::the_modern_formula_gives_the_simulator_s_damage", crate::battle::tests::the_modern_formula_gives_the_simulator_s_damage),
        ("critical hits", "battle::a_modern_critical_hit_is_one_and_a_half_times", crate::battle::tests::a_modern_critical_hit_is_one_and_a_half_times),
        ("critical hits", "engine::critical_chances_by_stage", crate::engine::tests::critical_chances_by_stage),
        ("recoil and drain", "engine::modern_recoil_and_drain_round_to_the_nearest", crate::engine::tests::modern_recoil_and_drain_round_to_the_nearest),
        ("recoil and drain", "engine::recoil_is_rounded_down_by_firered_s_fractions_and_to_the_nearest_by_modern_s", crate::engine::tests::recoil_is_rounded_down_by_firered_s_fractions_and_to_the_nearest_by_modern_s),
        ("paralysis and burn", "battle::modern_paralysis_and_burn", crate::battle::tests::modern_paralysis_and_burn),
        ("sleep", "engine::modern_sleep_lasts_one_to_three_turns", crate::engine::tests::modern_sleep_lasts_one_to_three_turns),
        ("fairy type", "engine::fairy_is_modern_s_alone", crate::engine::tests::fairy_is_modern_s_alone),
        ("modern details", "engine::modern_details_for_follow_me_conversion_2_and_endeavor", crate::engine::tests::modern_details_for_follow_me_conversion_2_and_endeavor),
        ("modern details", "engine::follow_me_fails_in_a_single_battle_only_with_modern_details", crate::engine::tests::follow_me_fails_in_a_single_battle_only_with_modern_details),
        ("modern numbers", "engine::modern_numbers_equal_the_table", crate::engine::tests::modern_numbers_equal_the_table),
        ("ev cap", "rules_parity::the_ev_cap", the_ev_cap),
        ("shedinja ball", "evolution_rules::nincada_makes_shedinja_with_a_slot_and_a_ball", crate::evolution_rules::tests::nincada_makes_shedinja_with_a_slot_and_a_ball),
        ("owed moves", "added_moves::wild_moves_follow_the_rules_list", crate::added_moves::tests::wild_moves_follow_the_rules_list),
        ("abilities", "engine::iron_fist_acts_on_a_punch_under_modern_abilities_only", crate::engine::tests::iron_fist_acts_on_a_punch_under_modern_abilities_only),
        ("exp_share", "field::oaks_aide_by_the_exp_share_row", crate::field::tests::oaks_aide_by_the_exp_share_row),
        ("poison_field", "rules_parity::poison_in_the_field", poison_in_the_field),
        ("premier_bonus", "rules_parity::free_premier_ball", free_premier_ball),
        ("bag_unlimited", "core::the_modern_item_rows_follow_the_presets_and_the_bag_grows", crate::core::repel_tests::the_modern_item_rows_follow_the_presets_and_the_bag_grows),
        ("repel_again", "encounter::repel_use_another_is_asked_under_modern_and_not_under_firered", crate::encounter::tests::repel_use_another_is_asked_under_modern_and_not_under_firered),
        ("wild_size", "rules_parity::wild_size_and_aura", wild_size_and_aura),
        ("smart_trainers", "battle::sensible_wild_and_smart_trainer_choices_follow_the_scripts", crate::battle::tests::sensible_wild_and_smart_trainer_choices_follow_the_scripts),
        ("sensible_wild", "battle::sensible_wild_and_smart_trainer_choices_follow_the_scripts", crate::battle::tests::sensible_wild_and_smart_trainer_choices_follow_the_scripts),
        ("egg_nature", "breeding::an_everstone_passes_its_nature_only_under_the_egg_nature_row", crate::breeding::tests::an_everstone_passes_its_nature_only_under_the_egg_nature_row),
        ("egg_ivs", "breeding::a_destiny_knot_passes_five_ivs_only_under_the_egg_ivs_row", crate::breeding::tests::a_destiny_knot_passes_five_ivs_only_under_the_egg_ivs_row),
        ("egg_mother_moves", "breeding::the_mothers_egg_moves_pass_only_under_the_egg_moves_from_the_mother_row", crate::breeding::tests::the_mothers_egg_moves_pass_only_under_the_egg_moves_from_the_mother_row),
        ("egg_ball", "breeding::the_egg_is_in_the_mothers_ball_only_under_the_egg_ball_row", crate::breeding::tests::the_egg_is_in_the_mothers_ball_only_under_the_egg_ball_row),
        ("egg_ability", "breeding::a_hidden_ability_passes_only_under_the_egg_ability_row", crate::breeding::tests::a_hidden_ability_passes_only_under_the_egg_ability_row),
        ("egg_cycles", "breeding::a_flame_body_halves_the_egg_cycle_only_under_the_egg_cycles_row", crate::breeding::tests::a_flame_body_halves_the_egg_cycle_only_under_the_egg_cycles_row),
        ("master_trainers", "rules_parity::master_trainers", master_trainers),
        ("day_night", "rules_parity::day_and_night", day_and_night),
        ("text_speed", "core::text_speed_is_fast_in_modern_and_mid_in_firered_and_missing_reads_as_the_default", crate::core::rules_tests::text_speed_is_fast_in_modern_and_mid_in_firered_and_missing_reads_as_the_default),
        ("text_speed", "rules_parity::text_speed_prints", text_speed_prints),
        ("no_hms", "field_move::a_technique_is_on_only_with_its_badge_and_its_hm", crate::field_move::tests::a_technique_is_on_only_with_its_badge_and_its_hm),
        ("shiny_odds", "shiny::the_shiny_test_is_fire_reds_and_the_rules_choose_the_odds", crate::shiny::tests::the_shiny_test_is_fire_reds_and_the_rules_choose_the_odds),
        ("modern_extras", "field::oaks_aide_on_route_11_gives_the_judge_under_modern_only", crate::field::tests::oaks_aide_on_route_11_gives_the_judge_under_modern_only),
        ("modern_extras", "field::the_nurse_warns_of_pokerus_under_modern_only", crate::field::tests::the_nurse_warns_of_pokerus_under_modern_only),
        ("following_pokemon", "rules_parity::following_pokemon", following_pokemon),
        ("beyond_kanto", "rules_parity::beyond_kanto", beyond_kanto),
        ("catching gives experience", "rules_parity::catch_experience", catch_experience),
        ("extra_legends", "rules_parity::extra_legends", extra_legends),
        ("ultimate_finals", "field::the_cape_brink_tutor_of_firered_original_refuses_a_sceptile", crate::field::tests::the_cape_brink_tutor_of_firered_original_refuses_a_sceptile),
        ("ultimate_finals", "field::the_cape_brink_tutor_of_modern_teaches_a_sceptile_frenzy_plant_again", crate::field::tests::the_cape_brink_tutor_of_modern_teaches_a_sceptile_frenzy_plant_again),
        ("tutors_again", "field::the_mega_punch_tutor_teaches_twice_under_modern_and_once_under_firered", crate::field::tests::the_mega_punch_tutor_teaches_twice_under_modern_and_once_under_firered),
    ]
}

/// The census: the rows are every field of `Rules` that differs between the presets and every rule that follows the preset, each row has a witness in this
/// crate when it is a library row, and every witness runs and passes. Every failure is listed, not only the first.
#[test]
fn every_rule_row_is_played_under_both_presets() {
    let rows = rows();
    let (modern, firered) = (serde_json::to_value(Rules::modern()).unwrap(), serde_json::to_value(Rules::firered()).unwrap());
    let (modern, firered) = (modern.as_object().unwrap(), firered.as_object().unwrap());
    let mut problems = Vec::new();
    // 1. The rows are the Rules struct's: every key of it is a row (when the presets differ on it) or is listed as the same in both.
    let mut keys: Vec<&String> = modern.keys().chain(firered.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let differ = modern.get(key) != firered.get(key);
        let is_row = rows.iter().any(|r| r.field == Some(key.as_str()));
        match (differ, is_row, SAME_IN_BOTH.contains(&key.as_str())) {
            (true, true, false) | (false, false, true) => {}
            (true, false, _) => problems.push(format!("Rules::{key} differs between the presets and is no row of rules_rows.rs")),
            (true, true, true) => problems.push(format!("Rules::{key} is listed as the same in both presets and differs")),
            (false, true, _) => problems.push(format!("row {key} is a field the presets give the same value: it has no difference to witness")),
            (false, false, false) => problems.push(format!("Rules::{key} is the same in both presets and is not listed in SAME_IN_BOTH")),
        }
    }
    for r in &rows {
        if let Some(f) = r.field {
            if !modern.contains_key(f) {
                problems.push(format!("row {} names Rules::{f}, which Rules does not have", r.id));
            }
        }
        if let Some(observe) = r.observe {
            if observe(Rules::modern()) == observe(Rules::firered()) {
                problems.push(format!("row {}: the presets give it the same value ({})", r.id, observe(Rules::modern())));
            }
        }
    }
    // 2. Every row of this crate has a witness; every witness is for a row.
    let witnesses = witnesses();
    for r in &rows {
        if matches!(r.home, Home::Lib | Home::Both) && !witnesses.iter().any(|(id, _, _)| *id == r.id) {
            problems.push(format!("LISTED: row {} has no witness in the library", r.id));
        }
    }
    for (id, name, _) in &witnesses {
        match rows.iter().find(|r| r.id == *id) {
            None => problems.push(format!("witness {name} is for row {id}, which is not in rules_rows.rs")),
            Some(r) if r.home == Home::Bin => problems.push(format!("witness {name} is in the library but row {id} lives in the game")),
            _ => {}
        }
    }
    // 3. Every witness passes.
    for (id, name, run) in witnesses {
        if std::panic::catch_unwind(run).is_err() {
            problems.push(format!("row {id}: witness {name} failed (its message is above)"));
        }
    }
    assert!(problems.is_empty(), "the rule rows of the two presets are not whole:\n{}", problems.join("\n"));
}

/// The row-by-row list of the library's rows by their witnesses, for the PR body: `cargo test rules_parity::the_census_lists -- --nocapture`.
#[test]
fn the_census_lists_its_rows() {
    for (id, name, _) in witnesses() {
        println!("{id}: {name}");
    }
}

fn state(data: &Data, rules: Rules, seed: u32) -> State {
    let mut state = State::new(data, seed, 2);
    state.rules = Some(rules);
    state
}

/// POISON IN THE FIELD (BL-3217): FireRed original counts every step walked for field poison and the fifth takes 1 HP from a poisoned Pokemon; Modern's
/// walking never hurts. A forced-movement step is never counted.
fn poison_in_the_field() {
    let data = Data::source();
    for (rules, hurts) in [(Rules::firered(), true), (Rules::modern(), false)] {
        let mut st = state(&data, rules, 42);
        let mut mon = Pokemon::create(&data, &mut st.rng, data.ids["SPECIES_BULBASAUR"], 10, 31, Some(0), OtId::Player, st.trainer_id).unwrap();
        (mon.hp, mon.status) = (5, 1 << 3);
        st.party.push(mon);
        assert_eq!(st.field_poison_on(false), hurts, "{rules:?}");
        assert!(!st.field_poison_on(true), "a forced-movement step is never counted");
        // The field walks five steps; each asks the rule first, and only the steps it counts reach the step counter.
        for _ in 0..5 {
            if st.field_poison_on(false) {
                st.field_poison_step(&data, false).unwrap();
            }
        }
        assert_eq!(st.party[0].hp, if hurts { 4 } else { 5 }, "{rules:?}: five steps");
        assert_eq!(st.events.var_get(0x4022).unwrap(), 0, "{rules:?}: the step counter ends at 0, and under Modern no step was ever counted");
    }
}

/// FREE PREMIER BALL (BL-3276): ten POKe BALLS bought at once throw in one PREMIER BALL under Modern's rule and nothing under FireRed's shop.c.
fn free_premier_ball() {
    let data = Data::source();
    let (ball, premier) = (data.ids["ITEM_POKE_BALL"], data.ids["ITEM_PREMIER_BALL"]);
    for (rules, thrown) in [(Rules::modern(), 1u16), (Rules::firered(), 0)] {
        let mut st = state(&data, rules, 1);
        st.money = 100_000;
        assert_eq!(crate::shops::buy_counted(&data, &mut st, ball, 10), Ok((2000, thrown)), "{rules:?}");
        assert_eq!((crate::shops::in_bag(&data, &st, ball), crate::shops::in_bag(&data, &st, premier)), (10, thrown), "{rules:?}");
    }
}

/// WILD POKeMON'S SIZE AND AURA (SZ-6): a wild Pokemon is made with the height scalar `size::roll` gives its personality under Modern's rule (and the
/// rolls are not all average), and every wild Pokemon is average under FireRed's.
fn wild_size_and_aura() {
    let data = Data::source();
    let mut modern_sizes = Vec::new();
    for seed in 1..40 {
        for (rules, rolled) in [(Rules::modern(), true), (Rules::firered(), false)] {
            let mut st = state(&data, rules, seed);
            let mon = crate::encounter::create_land_mon(&data, &mut st, "PIDGEY", 5).unwrap();
            if rolled {
                assert_eq!(mon.size, crate::size::roll(mon.personality, mon.ot_id), "seed {seed}");
                modern_sizes.push(mon.size);
            } else {
                assert_eq!(mon.size, crate::size::AVERAGE, "seed {seed}: FireRed's wild Pokemon are average");
            }
        }
    }
    assert!(modern_sizes.iter().any(|&s| s != crate::size::AVERAGE), "Modern's rolls are not all average: {modern_sizes:?}");
}

/// MASTER TRAINERS (MT-1): the Master Trainers' duels and the title on the Trainer Card exist under Modern's rule and not under FireRed's.
fn master_trainers() {
    use crate::master_trainers::{card_title, record_win, verdict, Verdict};
    let data = Data::source();
    let (mut firered, mut modern) = (state(&data, Rules::firered(), 1), state(&data, Rules::modern(), 1));
    (firered.party.clear(), modern.party.clear());
    assert_eq!(verdict(&firered, 0, 1), Verdict::Off, "FireRed: no duel");
    assert_eq!(verdict(&modern, 0, 1), Verdict::NoPokemon, "Modern: the duel is on offer, and waits for a Pokemon to fight it");
    // The same win in the book under both: Modern's card shows the title of the kind, FireRed original's shows none.
    let kind = data.ids["SPECIES_PIDGEY"];
    assert!(!record_win(&mut modern, kind, 3), "one win is not the GRAND MASTER");
    firered.masters = modern.masters.clone();
    assert_eq!(card_title(&modern, &data), Some(format!("{} MASTER", data.species_label(kind))), "Modern shows the title");
    assert_eq!(card_title(&firered, &data), None, "FireRed original shows none, with the same book");
}

/// DAY AND NIGHT (TD-1): the bed offers to rest through the day under Modern's GAME TIME and offers nothing under FireRed's ALWAYS DAY, where the sun never moves.
fn day_and_night() {
    use crate::daynight::{bed_offer, DayNight};
    assert_eq!((Rules::modern().day_night(), Rules::firered().day_night()), (DayNight::GameTime, DayNight::AlwaysDay));
    assert!(bed_offer(Rules::modern().day_night(), crate::daynight::MORNING_AT).is_some());
    assert!(bed_offer(Rules::firered().day_night(), crate::daynight::MORNING_AT).is_none());
}

/// FOLLOWING POKEMON (design FP): the Pokemon the player chose walks behind him under Modern and nobody follows under FireRed original.
fn following_pokemon() {
    let data = Data::source();
    for (rules, slot) in [(Rules::modern(), Some(1)), (Rules::firered(), None)] {
        let mut st = state(&data, rules, 7);
        for n in 0..2u32 {
            let mut mon = Pokemon::create(&data, &mut st.rng, data.ids["SPECIES_PIDGEY"], 5, 31, Some(n), OtId::Player, st.trainer_id).unwrap();
            mon.follows = n == 1;
            st.party.push(mon);
        }
        assert_eq!(crate::field_move::follower_slot(&st), slot, "{rules:?}");
    }
}

/// POKeDEX-every-kind PX-9: the ALTERING CAVE holds the table the boat trips stepped to under Modern once the National POKeDEX is on, and FireRed's first under
/// FireRed original whatever the variable says.
fn beyond_kanto() {
    let data = Data::source();
    for (rules, table) in [(Rules::modern(), 3), (Rules::firered(), 0)] {
        let mut st = state(&data, rules, 1);
        st.events.flag_set(crate::encounter::FLAG_SYS_NATIONAL_DEX);
        st.events.var_set(crate::own_scenes::VAR_GAME_ALTERING_CAVE, 3).unwrap();
        assert_eq!(crate::encounter::altering_variant(&st), table, "{rules:?}");
    }
    // PX-1, both versions' wild Pokemon: the land step reads `both` from the rules; a slot that holds VULPIX in LeafGreen gives it by one more draw under
    // Modern (draw 0, the coin 0: LeafGreen's, at its own level 20; draw 1, the coin 1: FireRed's) and FireRed's own kind with no coin under FireRed original.
    use crate::encounter::{Data as Wild, EncounterState, LandStep, LeafGreenSlot};
    let mut wild = Wild::source();
    wild.encounters.get_mut("route1").unwrap().land.as_mut().unwrap().slots[0].lg = Some(LeafGreenSlot { species: "Vulpix".into(), min_level: 20, max_level: 20 });
    let own = wild.encounters["route1"].land.as_ref().unwrap().slots[0].species.clone();
    let go = |rules: Rules, draw: u32| {
        let mut state = EncounterState::seeded(0);
        state.steps_since_encounter = 6;
        let mut calls = 0;
        let step = LandStep { behavior: 2, eligible_terrain: true, both: rules.beyond_kanto(), ..Default::default() };
        let got = wild.land_step("route1", &mut state, step, || {
            calls += 1;
            draw
        });
        (got, calls)
    };
    let (modern_lg, modern_calls) = go(Rules::modern(), 0);
    assert_eq!(modern_lg, Some(("Vulpix".to_string(), 20)));
    assert_eq!(go(Rules::modern(), 1).0.map(|(s, _)| s), Some(own.clone()));
    let (firered_own, firered_calls) = go(Rules::firered(), 0);
    assert_eq!(firered_own.map(|(s, _)| s), Some(own));
    assert_eq!(modern_calls, firered_calls + 1, "the coin is one more draw");
}

/// EXPERIENCE FOR CATCHING (design section 4, Generation 6): a wild Pokemon caught under Modern's catch (the CATCH FORMULA row) gives the experience defeating
/// it would, and under FireRed original none.
fn catch_experience() {
    use crate::battle::{Battle, Mon};
    let data = crate::battle::Data::source();
    let me = Mon::create_at_level(&data, 0, 20, [31; 6], [0; 6], 0).unwrap();
    let mut weak = Mon::create_at_level(&data, 3, 20, [31; 6], [0; 6], 0).unwrap();
    (weak.hp, weak.status) = (1, 2);
    let caught = |rules: Rules| {
        let mut b = Battle::wild(&data, me.clone(), weak.clone(), 255, 7);
        b.modern_catch = rules.catch_formula();
        b.caught = b.catch(2).unwrap();
        assert!(b.caught, "the throw caught it");
        let before = b.mons[0].experience;
        b.give_catch_exp(&data);
        b.mons[0].experience - before
    };
    let mut beaten = Battle::wild(&data, me.clone(), weak.clone(), 255, 7);
    beaten.mons[1].hp = 0;
    let before = beaten.mons[0].experience;
    beaten.resolve_faint(&data, 0);
    let defeat = beaten.mons[0].experience - before;
    assert!(defeat > 0);
    assert_eq!(caught(Rules::modern()), defeat, "Modern: a catch is worth a defeat");
    assert_eq!(caught(Rules::firered()), 0, "FireRed original: none");
}

/// The legends from later games: the pier sailor lets the player onto the empty dock under Modern after the National POKeDEX and never under FireRed original.
fn extra_legends() {
    let data = Data::source();
    for (rules, open) in [(Rules::modern(), true), (Rules::firered(), false)] {
        let mut st = state(&data, rules, 1);
        assert!(!crate::mew_truck::dock_open(&st), "{rules:?}: before the National POKeDEX");
        st.events.flag_set(crate::encounter::FLAG_SYS_NATIONAL_DEX);
        assert_eq!(crate::mew_truck::dock_open(&st), open, "{rules:?}");
    }
}

/// TEXT SPEED (row text_speed): the presets' values, played on a real message.
fn text_speed_prints() {
    // TEXT SPEED on a real field message (the first page of PalletTown_Text_CanStoreItemsAndMonsInPC, as the game's own field data has it) through the game's printer
    // (`talk::Typed::run`, the frame clock the field box uses) at the speed each preset gives: a letter a frame under Modern (FAST), four frames a letter under
    // FireRed original (MID, sTextSpeedFrameDelays).
    let field = crate::field::Data::source();
    let raw = field.text(field.label("PalletTown_Text_CanStoreItemsAndMonsInPC").unwrap()).unwrap();
    let page = raw.trim_end_matches('$').split("\\p").next().unwrap().to_string();
    assert_eq!(page, "Technology is incredible!", "the field's own first page of the message");
    let letters = page.chars().count();
    // The box after each frame, from the first: letter n is on the box on frame (n - 1) * delay (counted from 0).
    let frames_a_letter = |rules: Rules| {
        let mut t = crate::talk::Typed::default();
        let speed = rules.text_speed();
        let mut boxes = vec![t.run(1, 0, &page, 1, speed, false, false)];
        while !t.done() {
            boxes.push(t.run(1, 0, &page, 1, speed, false, false));
        }
        assert_eq!(boxes.last().unwrap(), &page, "the whole page ends on the box");
        let at = |n: usize| boxes.iter().position(|b| b.chars().count() == n).unwrap_or_else(|| panic!("letter {n} never on the box"));
        (at(letters) - at(letters - 1), at(2) - at(1))
    };
    assert_eq!((frames_a_letter(Rules::modern()), frames_a_letter(Rules::firered())), ((1, 1), (4, 4)), "Modern: a letter a frame; FireRed original: four frames a letter");
    assert_eq!((crate::talk::FAST, crate::talk::MID), (1, 4));
}

/// STATS ST-3: the most EVs one stat can hold is FireRed's 255 with FireRed original's rules and 252 with Modern's (the last three could never add a point).
fn the_ev_cap() {
    // The limit the rules give, then the gain of a battle's yield through the real function: 250 EVs and a yield of 10 end at 255 under FireRed's rules and 252 under Modern's.
    let gained = |rules: Rules| crate::engine_items::gain_evs([250, 0, 0, 0, 0, 0], [10, 0, 0, 0, 0, 0], None, 0, crate::engine_items::ev_stat_limit(rules.split));
    assert_eq!((crate::engine_items::ev_stat_limit(Rules::firered().split), crate::engine_items::ev_stat_limit(Rules::modern().split)), (255, 252));
    assert_eq!((gained(Rules::firered())[0], gained(Rules::modern())[0]), (255, 252));
}
