//! `mod attack_clip_tests` of `models.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
/// ML-16 with today's models: every move's attacker plays exactly the clip its class gave before the motions (3 physical, 6
/// special and status), whatever the row's motion key.
#[test]
fn every_move_plays_its_class_clip_with_today_s_models() {
    for id in firered_native_prototype::move_looks::looks().moves.keys() {
        assert_eq!(super::attack_clip(id, 3), 3, "{id}");
        assert_eq!(super::attack_clip(id, 6), 6, "{id}");
    }
    assert_eq!(super::attack_clip("MOVE_NOT_A_MOVE", 6), 6);
}
