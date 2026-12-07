//! startup_check_tests: tests of `field_screen`, moved out of it whole (split-hot-files).
#[test]
fn the_checks_the_game_starts_with_check_run() {
    let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
    super::check_walking(&world).expect("walking encounters");
    super::check_whiteout(&world).expect("whiteout");
    if firered_native_prototype::engine::active().is_some() {
        super::check_first_battle(&world).expect("the first battle");
    }
}
