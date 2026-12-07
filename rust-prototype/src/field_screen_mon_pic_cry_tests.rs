//! `mod mon_pic_cry_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;
use firered_native_prototype::sound::{CryMode, Request};

#[test]
fn each_starter_shown_in_the_lab_plays_its_own_cry() {
    let mut sound = super::super::sound_device::SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true);
    let data = firered_native_prototype::core::Data::source();
    let starters = ["SPECIES_BULBASAUR", "SPECIES_SQUIRTLE", "SPECIES_CHARMANDER"].map(|k| data.ids[k]);
    for species in starters {
        mon_pic_cry(&mut sound, species);
    }
    let want: Vec<Request> = starters.iter().map(|&species| Request::Cry { species, mode: CryMode::Normal, pan: 0 }).collect();
    assert_eq!(sound.sounds.requests(), &want[..], "one cry per ball, each its own kind, never the same one three times");
    assert!(want.windows(2).all(|w| w[0] != w[1]));
}
