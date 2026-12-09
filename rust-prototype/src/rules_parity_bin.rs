//! RULES PRESET PARITY, the game's half (row battle-rules-preset-parity, design/RULES-modern-mechanics.md sections 2a, 4 and 6; the library's half is
//! src/rules_parity.rs). The rule rows (firered_native_prototype::rules_rows) whose code is the game's own: each has a witness here that goes through
//! the game's own code and real data under ORIGINAL (`Rules::firered()`) and under MODERN (`Rules::modern()`) and asserts the row's stated difference.
//! A row with no witness is listed and the census fails. The last test is the save's: a save made under one preset loads under the other without
//! changing a Pokemon's stored values.
use firered_native_prototype::rules_rows::{rows, Home};

/// Each witness: the row it is for and the test that holds it.
fn witnesses() -> Vec<(&'static str, &'static str, fn())> {
    vec![
        ("boxes_from_menu", "boxes_screen::the_boxes_open_from_the_menu_only_under_the_boxes_from_the_menu_row", crate::boxes_screen::tests::the_boxes_open_from_the_menu_only_under_the_boxes_from_the_menu_row),
        ("remember_moves", "pokemon_screen::the_moves_page_names_move_memory_only_under_the_move_memory_row", crate::pokemon_screen::tests::the_moves_page_names_move_memory_only_under_the_move_memory_row),
        ("autosave", "persistence::autosave_follows_the_rules_and_a_0_6_0_save_takes_its_preset", crate::persistence::tests::autosave_follows_the_rules_and_a_0_6_0_save_takes_its_preset),
        ("exp_share", "field_screen::the_exp_share_row_shares_with_the_whole_team", crate::field_screen::trainer_battle_tests::the_exp_share_row_shares_with_the_whole_team),
        ("catch_formula", "field_screen::the_catch_formula_row_picks_the_formula_a_throw_uses", crate::field_screen::trainer_battle_tests::the_catch_formula_row_picks_the_formula_a_throw_uses),
        ("nickname_catch", "battle_director::the_nickname_question_follows_a_catch_only_under_the_nickname_after_a_catch_row", crate::battle_director::tests::the_nickname_question_follows_a_catch_only_under_the_nickname_after_a_catch_row),
        ("tms_kept", "item_flow::a_tm_stays_in_the_bag_under_the_modern_rule", crate::item_flow::tests::a_tm_stays_in_the_bag_under_the_modern_rule),
        ("mega", "field_screen::a_leader_s_team_holds_its_stone_only_under_modern_and_with_the_key_stone", crate::field_screen::trainer_battle_tests::a_leader_s_team_holds_its_stone_only_under_modern_and_with_the_key_stone),
        ("badge_boost", "field_screen::the_badge_row_decides_what_the_battle_is_told_of_the_badges", crate::field_screen::badge_row_tests::the_badge_row_decides_what_the_battle_is_told_of_the_badges),
        ("regional_forms", "field_screen::an_alolan_trader_takes_a_kanto_rattata_and_gives_an_alolan_one", crate::field_screen::chooser_tests::an_alolan_trader_takes_a_kanto_rattata_and_gives_an_alolan_one),
        ("smart_trainers", "field_screen::the_battle_is_told_how_its_foes_choose_by_the_trainers_and_wild_pokemon_rows", crate::field_screen::ai_row_tests::the_battle_is_told_how_its_foes_choose_by_the_trainers_and_wild_pokemon_rows),
        ("sensible_wild", "field_screen::the_battle_is_told_how_its_foes_choose_by_the_trainers_and_wild_pokemon_rows", crate::field_screen::ai_row_tests::the_battle_is_told_how_its_foes_choose_by_the_trainers_and_wild_pokemon_rows),
        ("battle_scenes", "battle_director::the_camera_shots_play_only_under_the_full_battle_scenes_row", crate::battle_director::tests::the_camera_shots_play_only_under_the_full_battle_scenes_row),
        ("category chip", "pokemon_screen::a_moves_category_chip_is_shown_only_under_the_split", crate::pokemon_screen::tests::a_moves_category_chip_is_shown_only_under_the_split),
        ("braille_reading", "field_screen::a_braille_sign_s_reading_is_kept_only_under_modern", crate::field_screen::chooser_tests::a_braille_sign_s_reading_is_kept_only_under_modern),
        ("shoes_from_start", "persistence::the_shoes_are_given_by_the_switch_and_never_taken_with_it_or_from_an_old_save", crate::persistence::tests::the_shoes_are_given_by_the_switch_and_never_taken_with_it_or_from_an_old_save),
    ]
}

/// Every row of the game's has a witness here, every witness is for a row, and every witness passes. Every failure is listed, not only the first.
#[test]
fn every_rule_row_of_the_game_is_played_under_both_presets() {
    let rows = rows();
    let witnesses = witnesses();
    let mut problems = Vec::new();
    for r in &rows {
        if matches!(r.home, Home::Bin | Home::Both) && !witnesses.iter().any(|(id, _, _)| *id == r.id) {
            problems.push(format!("LISTED: row {} has no witness in the game", r.id));
        }
    }
    for (id, name, _) in &witnesses {
        match rows.iter().find(|r| r.id == *id) {
            None => problems.push(format!("witness {name} is for row {id}, which is not in rules_rows.rs")),
            Some(r) if r.home == Home::Lib => problems.push(format!("witness {name} is in the game but row {id} lives in the library")),
            _ => {}
        }
    }
    for (id, name, run) in witnesses {
        if std::panic::catch_unwind(run).is_err() {
            problems.push(format!("row {id}: witness {name} failed (its message is above)"));
        }
    }
    assert!(problems.is_empty(), "the rule rows of the two presets are not whole:\n{}", problems.join("\n"));
}

/// RULES-modern-mechanics section 6, test 4: a save made under one preset loads under the other without changing a Pokemon's stored values.
#[test]
fn a_save_made_under_one_preset_loads_under_the_other_without_changing_a_pokemon() {
    crate::persistence::tests::a_save_made_under_one_preset_loads_under_the_other_with_every_pokemon_unchanged();
}
