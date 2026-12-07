//! `mod shiny_key_tests` of `models.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
/// SH-3: the team screen, the Summary and the field draw a Pokemon by `mon_key`: its kind's shiny model when its ids pass FireRed's
/// shiny test (before the catalog is made every key is held), its kind's own when they do not.
#[test]
fn a_shiny_pokemon_is_drawn_by_the_shiny_key() {
    use firered_native_prototype::core::{self, OtId};
    let data = core::Data::source();
    let trainer = 0x1234_5678u32;
    let mut rng = core::Rng { state: 5, calls: 0 };
    let shiny_personality = ((trainer >> 16) ^ (trainer & 0xFFFF) ^ 2) << 16;
    let make = |personality: u32, rng: &mut core::Rng| core::Pokemon::create(&data, rng, 25, 5, 32, Some(personality), OtId::Player, trainer).unwrap();
    assert_eq!(super::mon_key(&data, &make(shiny_personality, &mut rng)), "pikachu_shiny");
    assert_eq!(super::mon_key(&data, &make(shiny_personality ^ 0x8000_0000, &mut rng)), "pikachu");
}
