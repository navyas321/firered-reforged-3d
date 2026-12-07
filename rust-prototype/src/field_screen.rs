//! Presentation/interaction adapter for the original field VM. No guest CPU.
use super::{persistence::Session, Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::{
    actors::{Actors, Data as ActorData},
    battle::Ghost,
    choice_list::{ChoiceList, Opened, Request},
    core::State,
    field::{Data, Host, Step, Vm},
};

mod part1;
#[allow(unused_imports)]
pub(crate) use part1::*;
mod part2;
#[allow(unused_imports)]
pub(crate) use part2::*;
mod part3;
#[allow(unused_imports)]
pub(crate) use part3::*;
mod part4;
#[allow(unused_imports)]
pub(crate) use part4::*;
mod part5;
#[allow(unused_imports)]
pub(crate) use part5::*;
mod part6;
#[allow(unused_imports)]
pub(crate) use part6::*;

#[cfg(test)]
mod mon_pic_cry_tests;

#[cfg(test)]
mod startup_check_tests;

#[cfg(test)]
mod text_tests;

#[cfg(test)]
mod map_load_tests;

#[cfg(test)]
mod sighting_turn_tests;

#[cfg(test)]
mod trainer_battle_tests;

#[cfg(test)]
mod button_wait_tests;

/// Scripts that ask for a Pokemon, through the real path a player takes: A pressed facing the person (`Game::interact`, the one
/// function the A key calls), the field's own update system running FireRed's script, its specials opening the team screen as the
/// chooser (`special ChoosePartyMon`) and the trade's scene (`special DoInGameTradeScene`), and the keys of the screens being the
/// ones the player's presses reach (`Team::press`, `Evolution::advance_trade`). No window: the game's parts without the part that
/// draws them.
#[cfg(test)]
mod chooser_tests;

#[cfg(test)]
mod scripted_walk_tests;

/// 0.13.0 T-4: the S.S. ANNE leaves as the player sees the script play.
#[cfg(test)]
mod ss_anne_tests;

/// B-14: the music a trainer plays when he spots the player.
#[cfg(test)]
mod trainer_music_tests;

#[cfg(test)]
mod no_save_tests;

#[cfg(test)]
mod exhibit_tests;

#[cfg(test)]
mod script_music_tests;

/// The scripts' songs reach the music itself (BL-3335): the real field update, then the real music system, from the player's A (or
/// from the map's own entry); what is asserted is the song the game WANTS (`Music::wanted`) and the volume, not the script music's own
/// state. No window, no sound: the music is silent, its choice is kept for the tests.
#[cfg(test)]
mod songs_reach_the_music_tests;

/// BL-3259, through the real path: the PC's script (EventScript_PC) on the runner, the list, the boxes, and the controller's B (the
/// keys the game's own context gives it) backing out one level at a time: a held Pokemon is put back, the action list shuts, the
/// boxes close to the PC's list, and the list's B is LOG OFF, which ends the visit. Every level answers B; none needs another key.
#[cfg(test)]
mod pc_back_out_tests;

/// 0.11.3: the gym leaders of the first two badges can be fought, and every text the first maps' scripts show can be shown.
#[cfg(test)]
mod gym_leader_text_tests;

#[cfg(test)]
mod tower_tests;

#[cfg(test)]
mod flute_tests;
#[cfg(test)]
mod fame_tests;
#[cfg(test)]
mod end_row_tests;
#[cfg(test)]
mod day_care_tests;

#[cfg(test)]
mod safari_tests;

#[cfg(test)]
mod vermilion_gym_tests;

/// R-2 D-7: the Route 8 Twins can be fought, and a place that falls in the middle of a double turn is refilled by the team chooser
/// and the turn goes on. The battle's own systems that need a window (the buttons, the director) are not run: the choices are made
/// through the same `Screen` calls the buttons and keys make (`act`, `double_keys`), and the field's own systems (`update`,
/// `send_in`) run as the game runs them.
#[cfg(test)]
mod twins_battle_tests;

/// The VS SEEKER as the player meets it (design VS-SEEKER-and-rematches.md T-3, T-6, T-9). The proof starts at the use of the device
/// (`vs_seeker_scene::use_it`, which the BAG's USE row and SELECT call), and ends at what the player sees: the marks, the battery, a
/// rematch battle begun by a talk and its win.
#[cfg(test)]
mod seeker_tests;

/// The BADGE STAT BOOSTS row reaches the battle: with a badge held, a Modern game tells the battle of none and FireRed original of it
/// (the flags the TRAINER CARD reads); the row turned ON in Modern gives them.
#[cfg(test)]
mod badge_row_tests;
