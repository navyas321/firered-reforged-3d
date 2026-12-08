//! The Pokemon League's own rules (0.21.0, stretch 8): the rooms' lighting, the starter the Champion's scene names
//! and LANCE's draw of his Mega Evolution. Each is a small function of numbers, so a test can say it without a window.
//!
//! The lighting is FireRed's own timeline (field_specials.c 2085-2205, DoPokemonLeagueLightingEffect): a room's palette slot 7 is
//! loaded with the next of a ring of palettes each time a timer runs out. The Elite Four's four rooms have 11 palettes, the first held
//! for 40 frames and every other for 12; the Champion's room has 8, the first held for 20 and every other for 8. The timer runs only
//! once the player has walked in (FLAG_TEMP_2), and not while a battle or a speech holds the room (FLAG_TEMP_5); with FLAG_TEMP_3 set (the
//! room's battle is being fought) the effect is not made at all, and with FLAG_TEMP_4 set (the door is open) it ends on the last palette.
use crate::starter;

/// The room's light the scene is given (`Lighting::light`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightTint {
    /// The share of the room's light that is left, `DIM_LOW` to 1.
    pub dim: f32,
    /// The colour the ambient light takes (white is untinted).
    pub rgb: [f32; 3],
}
/// The least light the swell leaves: a room dips to this share of its light and no further.
pub const DIM_LOW: f32 = 0.72;

/// How many palettes the Elite Four's rooms cycle through (sEliteFourLightingPalettes) and how long each is held (sEliteFourLightingTimers).
pub const ELITE_FOUR_FRAMES: [u8; 11] = [40, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12];
/// The Champion's room (sChampionRoomLightingPalettes, sChampionRoomLightingTimers).
pub const CHAMPION_FRAMES: [u8; 8] = [20, 8, 8, 8, 8, 8, 8, 8];

/// The lighting effect of a room, one tick a game frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lighting {
    /// The palette the room shows now (data[1]).
    pub step: usize,
    /// The frames left of this palette (data[0]).
    pub timer: u8,
    holds: &'static [u8],
    /// The room's own palette (every room's is the same ring, but the Champion's).
    pub champion: bool,
    /// Done (FLAG_TEMP_4 was set): the room stays on its last palette.
    pub ended: bool,
    /// The room's battle is being fought (FLAG_TEMP_3 was set when it was made): FireRed makes the cancel task instead of the running one,
    /// and the room stays on its first palette until the door opens.
    pub cancel_only: bool,
}

impl Lighting {
    /// DoPokemonLeagueLightingEffect: the effect of a room, on its first palette.
    pub fn new(champion: bool) -> Self {
        let holds: &'static [u8] = if champion { &CHAMPION_FRAMES } else { &ELITE_FOUR_FRAMES };
        Lighting { step: 0, timer: holds[0], holds, champion, ended: false, cancel_only: false }
    }
    /// DoPokemonLeagueLightingEffect with FLAG_TEMP_3 set: the effect that only waits for the open door.
    pub fn cancel_task(champion: bool) -> Self {
        Lighting { cancel_only: true, ..Self::new(champion) }
    }
    /// The room's light now (the game has no palette to load, so the ring's palettes are one swell of the room's light and colour): how far
    /// the scene's lights are dimmed (1 is the room as built) and the colour the ambient light is drawn toward. The swell is brightest on the
    /// first palette (the long one) and dimmest half a ring on; the Elite Four's rooms lean to violet and the Champion's to gold, the colour
    /// coming in as the light goes down.
    pub fn light(&self) -> LightTint {
        let phase = self.step as f32 / self.holds.len() as f32;
        let swell = 0.5 + 0.5 * (std::f32::consts::TAU * phase).cos();
        let towards: [f32; 3] = if self.champion { [1.0, 0.82, 0.45] } else { [0.62, 0.52, 1.0] };
        let mix = 0.45 * (1. - swell);
        LightTint { dim: DIM_LOW + (1. - DIM_LOW) * swell, rgb: towards.map(|c| 1. + (c - 1.) * mix) }
    }
    /// The number of palettes in the ring.
    pub fn palettes(&self) -> usize {
        self.holds.len()
    }
    /// Task_RunPokemonLeagueLightingEffect: one frame. `walked_in` is FLAG_TEMP_2, `held` is FLAG_TEMP_5.
    pub fn tick(&mut self, walked_in: bool, held: bool) {
        if self.ended || self.cancel_only || !walked_in || held {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.step += 1;
            if self.step == self.holds.len() {
                self.step = 0;
            }
            self.timer = self.holds[self.step];
        }
    }
    /// Task_CancelPokemonLeagueLightingEffect: the door is open (FLAG_TEMP_4): the room stays on its last palette.
    pub fn end(&mut self) {
        self.ended = true;
        self.step = self.holds.len() - 1;
    }
}

/// GetStarterSpecies (field_specials.c 1525: GetStarterSpeciesById, an index past the table is 0): the species of the starter the player
/// chose, by VAR_STARTER_MON (0 BULBASAUR, 1 SQUIRTLE, 2 CHARMANDER). The Champion's scene says it in OAK's congratulations.
pub fn starter_species_name(var: u16) -> &'static str {
    starter::BY_VAR.get(usize::from(var)).copied().unwrap_or(starter::BY_VAR[0])
}

/// VAR_GAME_LANCE_LAST_MEGA (own_scenes.rs TAKEN_VARIABLES): the form of the player's last battle with LANCE, 1 to 3, 0 for none yet.
pub const VAR_LANCE_LAST_MEGA: u16 = 0x40BE;
/// LANCE's three Mega Evolutions (D-292: "make lance randomly cycle between the 3 as a twist"), in the order the draw numbers them.
pub const LANCE_FORMS: [&str; 3] = ["aerodactyl_mega", "gyarados_mega", "charizard_mega_x"];

/// The form LANCE has this battle: one of the three drawn from `roll` (a number of the save's own random numbers, so a replay of the same
/// battle gives the same form), never the one of the player's last battle with him. `last` is that battle's form, 1 to 3 (0: none yet).
/// Returns the form's number, 1 to 3 (the next battle's `last`).
pub fn lance_draw(roll: u32, last: u16) -> u16 {
    let others: Vec<u16> = (1..=3u16).filter(|n| *n != last).collect();
    others[roll as usize % others.len()]
}

/// The key of a form `lance_draw` numbered.
pub fn lance_form(number: u16) -> &'static str {
    LANCE_FORMS[usize::from(number.clamp(1, 3)) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_elite_four_rooms_cycle_eleven_palettes_and_the_champions_eight() {
        let mut room = Lighting::new(false);
        assert_eq!((room.palettes(), room.step, room.timer), (11, 0, 40));
        // Not yet walked in, or held by a speech: nothing runs.
        for _ in 0..100 {
            room.tick(false, false);
            room.tick(true, true);
        }
        assert_eq!((room.step, room.timer), (0, 40));
        // The first palette is held 40 frames, then every other 12.
        for _ in 0..39 {
            room.tick(true, false);
        }
        assert_eq!(room.step, 0);
        room.tick(true, false);
        assert_eq!((room.step, room.timer), (1, 12));
        for _ in 0..12 {
            room.tick(true, false);
        }
        assert_eq!(room.step, 2);
        // A whole ring is 40 + 10 * 12 frames and the next frame starts it again.
        let mut room = Lighting::new(false);
        for _ in 0..(40 + 10 * 12) {
            room.tick(true, false);
        }
        assert_eq!((room.step, room.timer), (0, 40));
        let mut champion = Lighting::new(true);
        assert_eq!((champion.palettes(), champion.timer), (8, 20));
        for _ in 0..(20 + 7 * 8) {
            champion.tick(true, false);
        }
        assert_eq!((champion.step, champion.timer), (0, 20));
    }

    #[test]
    fn a_room_whose_battle_is_fought_only_waits_for_the_door() {
        let mut room = Lighting::cancel_task(false);
        for _ in 0..200 {
            room.tick(true, false);
        }
        assert_eq!(room.step, 0, "it does not cycle");
        room.end();
        assert_eq!(room.step, 10);
    }

    #[test]
    fn the_rooms_light_swells_from_its_first_palette_and_never_goes_dark() {
        for champion in [false, true] {
            let mut room = Lighting::new(champion);
            let first = room.light();
            assert!((first.dim - 1.).abs() < 1e-5 && first.rgb == [1., 1., 1.], "the first palette is the room as built");
            let mut dimmest = 1f32;
            for _ in 0..1000 {
                room.tick(true, false);
                let l = room.light();
                assert!(l.dim >= DIM_LOW - 1e-4 && l.dim <= 1. + 1e-4, "{}", l.dim);
                assert!(l.rgb.iter().all(|c| (0.3..=1.0001).contains(c)), "{:?}", l.rgb);
                dimmest = dimmest.min(l.dim);
            }
            assert!(dimmest < 0.8, "it does dim: {dimmest}");
        }
    }

    #[test]
    fn an_open_door_ends_the_lighting_on_its_last_palette() {
        let mut room = Lighting::new(false);
        room.tick(true, false);
        room.end();
        assert_eq!(room.step, 10);
        room.tick(true, false);
        assert_eq!(room.step, 10, "it does not move again");
    }

    #[test]
    fn the_champion_scene_names_the_starter_the_player_chose() {
        assert_eq!(starter_species_name(0), "BULBASAUR");
        assert_eq!(starter_species_name(1), "SQUIRTLE");
        assert_eq!(starter_species_name(2), "CHARMANDER");
        assert_eq!(starter_species_name(9), "BULBASAUR", "past the table is the first");
    }

    #[test]
    fn the_hall_of_fame_keeps_fifty_teams_the_newest_last() {
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 1, 2);
        for seconds in 0..60u64 {
            state.play_seconds = seconds;
            state.enter_hall_of_fame();
        }
        assert_eq!(state.hall_of_fame.len(), crate::core::HOF_RECORDS);
        assert_eq!((state.hall_of_fame[0].play_seconds, state.hall_of_fame[49].play_seconds), (10, 59));
    }

    /// The League's own Hall of Fame script (PokemonLeague_HallOfFame_EventScript_EnterRoom) records the team on a first win and on every later
    /// one: the script's `special EnterHallOfFame` is its only way in, and nothing in it is skipped the second time (the map's VAR_TEMP_1 starts
    /// at 0 on each entry). The record keeps the time played, the count keeps going, and the Trainer Card's star reads that count.
    #[test]
    fn every_win_at_the_league_enters_the_hall_of_fame() {
        use crate::field::{Data as Field, Host, Step, Vm};
        let (core, field) = (crate::core::Data::source(), Field::source());
        let mut state = crate::core::State::new(&core, 5, 2);
        assert_eq!(state.hall_of_fame_entries(), 0);
        for (win, seconds) in [(1usize, 3_600u64), (2, 7_200)] {
            state.play_seconds = seconds;
            let mut vm = Vm::start(&field, "PokemonLeague_HallOfFame_EventScript_EnterRoom").unwrap();
            let mut entered = 0;
            for _ in 0..4096 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => break,
                    Step::Host(Host::Special { name, .. }) if name == "EnterHallOfFame" => {
                        entered += 1;
                        state.enter_hall_of_fame();
                    }
                    _ => {}
                }
            }
            assert_eq!(entered, 1, "win {win}: the script enters the Hall of Fame once");
            assert_eq!(state.hall_of_fame.len(), win);
            assert_eq!(state.hall_of_fame.last().map(|r| r.play_seconds), Some(seconds));
            assert_eq!(state.hall_of_fame_entries(), win as u32);
        }
    }

    #[test]
    fn lance_draws_one_of_three_and_never_the_last_one_twice() {
        for last in 0..=3u16 {
            for roll in 0..50u32 {
                let n = lance_draw(roll, last);
                assert!((1..=3).contains(&n));
                assert_ne!(n, last, "roll {roll}");
            }
        }
        // With none fought yet every one of the three can come; from each, the other two.
        let first: std::collections::HashSet<u16> = (0..30u32).map(|r| lance_draw(r, 0)).collect();
        assert_eq!(first.len(), 3);
        assert_eq!(lance_form(1), "aerodactyl_mega");
        assert_eq!(lance_form(3), "charizard_mega_x");
        assert_eq!(lance_draw(7, 0), lance_draw(7, 0), "the same roll, the same form");
    }
}
