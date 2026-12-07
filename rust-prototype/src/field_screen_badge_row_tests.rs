//! `mod badge_row_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
#[test]
fn the_badge_row_decides_what_the_battle_is_told_of_the_badges() {
    let data = firered_native_prototype::core::Data::source();
    let mut state = firered_native_prototype::core::State::new(&data, 42, 1234);
    state.events.flag_set(super::super::trainer_card::FIRST_BADGE_FLAG);
    state.rules = Some(firered_native_prototype::core::Rules::modern());
    assert_eq!(badge_bits(&state), 0, "Modern: today's games boost nothing");
    state.rules = Some(firered_native_prototype::core::Rules::firered());
    assert_eq!(badge_bits(&state), 1, "FireRed original: BOULDERBADGE counts");
    state.rules = Some(firered_native_prototype::core::Rules { badge_boost: Some(true), ..firered_native_prototype::core::Rules::modern() });
    assert_eq!(badge_bits(&state), 1, "the row ON in Modern gives it");
}
