//! Darkness and FLASH as FireRed has them (0.15.0, R-1): the rules, with no drawing (darkness.rs draws).
//!
//! FireRed (pret/pokefirered, read for this): a map header's `requires_flash` is the header's `cave` byte. SetDefaultFlashLevel
//! (overworld.c 956) runs on every map load: not a cave, level 0 (full light); a cave with FLAG_SYS_FLASH_ACTIVE set, level 0;
//! a cave without it, the darkest level (`gMaxFlashLevel`, 4). The level's circle is `sFlashLevelToRadius` = 200, 72, 56, 40,
//! 24 pixels of the 240 x 160 picture round the player (field_screen_effect.c 18); nothing outside it is drawn. FLASH
//! (fldeff_flash.c SetUpFieldMove_Flash): only in a cave, and not while the flag is set; the Pokemon comes out, then
//! FldEff_UseFlash sets the flag and runs EventScript_FldEffFlash (`animateflash 0`, `setflashlevel 0`): AnimateFlash opens
//! the circle from level 4's 24 pixels to 200, two pixels on every second frame, the script waiting for it. The flag is
//! cleared by a warp whose map is outdoors (LoadMapFromWarp), a whiteout, a teleport, a fly, DIG and the ESCAPE ROPE
//! (Overworld_ResetStateAfter*); it is a system flag, so a save keeps it.
use crate::core::State;
use crate::{Map, World};

/// FLAG_SYS_FLASH_ACTIVE (include/constants/flags.h: SYS_FLAGS 0x800 + 0x6).
pub const FLAG_SYS_FLASH_ACTIVE: u16 = 0x806;
/// sFlashLevelToRadius: the circle's radius in pixels of FireRed's 240 x 160 picture, for levels 0 (all of the picture) to 4.
pub const RADII: [i32; 5] = [200, 72, 56, 40, 24];
/// gMaxFlashLevel: a dark map's level until FLASH is used.
pub const MAX_LEVEL: u8 = 4;
/// FireRed's picture is this many pixels high: the circle's radius over it is the circle's size over the picture.
pub const PICTURE_HEIGHT: f32 = 160.;
/// The picture's centre, where AnimateFlash puts the circle (DISPLAY_WIDTH / 2, DISPLAY_HEIGHT / 2): the player stands there.
pub const CENTER: (i32, i32) = (120, 80);

/// gText_InUseAlready_PM: FLASH while it is already lit (DisplayCantUseFlashMessage).
pub const IN_USE_ALREADY: &str = "This is in use already.";

/// SetDefaultFlashLevel: the level a map load sets.
pub fn default_level(requires_flash: bool, active: bool) -> u8 {
    if !requires_flash || active {
        0
    } else {
        MAX_LEVEL
    }
}

/// The level where the player is now: the map's own header and the system flag.
pub fn level_here(map: &Map, state: &State) -> u8 {
    default_level(map.requires_flash, state.events.flag_get(FLAG_SYS_FLASH_ACTIVE))
}

/// The circle's radius at a level (0 is the whole picture).
pub fn radius_of(level: u8) -> i32 {
    RADII[usize::from(level.min(MAX_LEVEL))]
}

/// Why FLASH is not used (PARTY_MSG_CANT_USE_HERE / PARTY_MSG_ALREADY_IN_USE, DisplayCantUseFlashMessage).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The flag is set already.
    InUseAlready,
    /// Not a cave.
    CantUseHere,
}

impl Refusal {
    pub fn line(self) -> &'static str {
        match self {
            Refusal::InUseAlready => IN_USE_ALREADY,
            Refusal::CantUseHere => crate::field_move::CANT_USE_HERE,
        }
    }
}

/// SetUpFieldMove_Flash: FLASH works in a cave, while the flag is not set. (The badge is checked before, as for every HM.)
pub fn set_up(map: &Map, state: &State) -> Result<(), Refusal> {
    if !map.requires_flash {
        Err(Refusal::CantUseHere)
    } else if state.events.flag_get(FLAG_SYS_FLASH_ACTIVE) {
        Err(Refusal::InUseAlready)
    } else {
        Ok(())
    }
}

/// FH-6 and FH-15: FLASH, once it is a technique the player has (badge and HM), lights a dark cave by itself: true where FLASH
/// could be used (SetUpFieldMove_Flash) and it is on.
pub fn due(map: &Map, data: &crate::core::Data, state: &State) -> bool {
    set_up(map, state).is_ok() && crate::field_move::is_on(data, state, crate::field_move::FLASH)
}

/// FldEff_UseFlash's FlagSet: the cave stays lit until the flag is cleared.
pub fn light(state: &mut State) {
    state.events.flag_set(FLAG_SYS_FLASH_ACTIVE);
}

/// FlagClear(FLAG_SYS_FLASH_ACTIVE) of Overworld_ResetStateAfterFly, ...Teleport, ...DigEscRope and ...WhitingOut.
pub fn reset(state: &mut State) {
    state.events.flag_clear(FLAG_SYS_FLASH_ACTIVE);
}

/// LoadMapFromWarp (overworld.c 804): a warp into an outdoor map clears the flag; one into any other map keeps it, so the
/// light carries from one floor of a cave to the next and lapses on the way out.
pub fn arrived(map: &Map, state: &mut State) {
    if map.outdoors() {
        reset(state);
    }
}

/// The maps of the world a dark map's exits lead to: the cells of its warps, which the picture marks (the story's note: the
/// darkness leaves the exits marked).
pub fn exits(world: &World, map: &Map) -> Vec<crate::Cell> {
    map.warps.iter().filter(|w| world.maps.iter().any(|m| m.id == w.map)).map(|w| w.at).collect()
}

/// AnimateFlash's circle growing (UpdateFlashLevelEffect, one call a frame): the radius shown now is `radius`; every second
/// frame it grows by `delta` pixels, and the effect is over once it is past the destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opening {
    cur: i32,
    dest: i32,
    delta: i32,
    second: bool,
    done: bool,
}

/// StartUpdateFlashLevelEffect's step (`delta` 2 in AnimateFlash).
const DELTA: i32 = 2;

impl Opening {
    /// AnimateFlash(`to`) from the level the player is at now (`from`).
    pub fn animate(from: u8, to: u8) -> Self {
        let (cur, dest) = (radius_of(from), radius_of(to));
        Self { cur, dest, delta: if cur < dest { DELTA } else { -DELTA }, second: false, done: false }
    }
    /// One frame (sixtieths of a second).
    pub fn tick(&mut self) {
        if self.done {
            return;
        }
        if !self.second {
            self.second = true;
            return;
        }
        self.second = false;
        self.cur += self.delta;
        if self.cur > self.dest {
            self.done = true;
        }
    }
    /// The radius drawn now, in pixels of FireRed's picture.
    pub fn radius(&self) -> i32 {
        self.cur
    }
    /// The effect is over (Task_WaitForFlashUpdate lets the script go on).
    pub fn done(&self) -> bool {
        self.done
    }
}

/// The circle to draw: its radius in pixels of FireRed's picture, or None for the whole picture (no darkness). An opening under
/// way shows its own radius; else the level's.
pub fn shown_radius(level: u8, opening: Option<&Opening>) -> Option<i32> {
    match opening {
        Some(o) if !o.done() => Some(o.radius()),
        _ if level == 0 => None,
        _ => Some(radius_of(level)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Data;

    fn world() -> World {
        World::load(std::path::Path::new("data/world.json")).expect("world.json")
    }

    /// The rules, through the game's own data (the imported headers, the flag in a real state): Rock Tunnel's two floors are
    /// the dark maps and nothing outdoors is; the darkest level until FLASH is used, then full light, kept by a warp from one
    /// floor to the other and cleared by the way out; FLASH is refused outdoors and while it is lit; a whiteout clears it.
    #[test]
    fn rock_tunnel_is_dark_until_flash_is_used_and_the_light_lapses_outdoors() {
        let (world, data) = (world(), Data::source());
        let mut dark: Vec<&str> = world.maps.iter().filter(|m| m.requires_flash).map(|m| m.id.as_str()).collect();
        dark.sort_unstable();
        assert_eq!(dark, ["rock_tunnel_1f", "rock_tunnel_b1f"], "the imported headers: FireRed's two maps with requires_flash");
        let (floor, below, route) = (world.map("rock_tunnel_1f"), world.map("rock_tunnel_b1f"), world.map("route10"));
        let mut state = State::new(&data, 1, 2);
        assert_eq!(level_here(floor, &state), MAX_LEVEL);
        assert_eq!(level_here(route, &state), 0);
        assert_eq!(set_up(route, &state), Err(Refusal::CantUseHere));
        assert_eq!(set_up(floor, &state), Ok(()));
        light(&mut state);
        assert_eq!(level_here(floor, &state), 0, "lit");
        assert_eq!(set_up(floor, &state), Err(Refusal::InUseAlready));
        arrived(below, &mut state);
        assert_eq!(level_here(below, &state), 0, "the other floor of the cave keeps the light");
        arrived(route, &mut state);
        assert_eq!(level_here(floor, &state), MAX_LEVEL, "the way out puts it out");
        light(&mut state);
        state.whiteout(&data).unwrap();
        assert!(!state.events.flag_get(FLAG_SYS_FLASH_ACTIVE), "a whiteout puts it out (Overworld_ResetStateAfterWhitingOut)");
    }

    /// FLASH's own script, FireRed's, through the game's script runner: after the light is made (FldEff_UseFlash) it asks for the
    /// circle to open to level 0 (`animateflash 0`, where the field waits for it) and goes on to its end (`setflashlevel 0`, `end`).
    /// The card lists FLASH for a Pokemon that knows it.
    #[test]
    fn flash_runs_its_script_and_the_card_lists_it() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), Data::source());
        let mut state = State::new(&core, 1, 2);
        light(&mut state);
        let mut vm = Vm::start(&field, "EventScript_FldEffFlash").unwrap();
        let (mut asked, mut ended) = (vec![], false);
        for _ in 0..8 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::Host(h) => asked.push(h),
                Step::Budget => {}
                Step::End => {
                    ended = true;
                    break;
                }
            }
        }
        assert_eq!(asked, [Host::AnimateFlash(0)]);
        assert!(ended && state.events.flag_get(FLAG_SYS_FLASH_ACTIVE));
        let mut rng = crate::core::Rng { state: 3, calls: 0 };
        let mut mon = crate::core::Pokemon::create(&core, &mut rng, core.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        mon.moves = [core.ids["MOVE_FLASH"], 0, 0, 0];
        assert_eq!(crate::field_move::listed(&core, &mon), vec![crate::field_move::FLASH]);
    }

    /// FH-6 and FH-15: FLASH lights a dark cave by itself, once the player holds the BOULDERBADGE and has been given the HM, with no Pokemon that
    /// knows FLASH and an empty or unfit team (STARYU is lent); never with only one of the two, never where it is lit or outdoors; a save that already
    /// holds both has it at once (nothing to do beyond holding them).
    #[test]
    fn flash_lights_a_dark_cave_on_its_own_with_the_badge_and_the_hm() {
        use crate::field_move::{doer, Doer, FLASH, LENT_SLOT};
        let (world, data) = (world(), Data::source());
        let (cave, route) = (world.map("rock_tunnel_1f"), world.map("route10"));
        let mut state = State::new(&data, 1, 2);
        assert!(!due(cave, &data, &state), "neither");
        state.events.flag_set(0x820);
        assert!(!due(cave, &data, &state), "the badge alone");
        state.events.flag_clear(0x820);
        assert!(state.bag.add(&data, &mut state.events, data.ids["ITEM_HM05"], 1));
        assert!(!due(cave, &data, &state), "the HM alone");
        state.events.flag_set(0x820);
        assert!(due(cave, &data, &state) && !due(route, &data, &state), "both: in the dark cave, not outdoors");
        state.rules = Some(crate::core::Rules::firered());
        assert!(!due(cave, &data, &state), "FH-14: FireRed original lights nothing by itself");
        state.rules = None;
        assert_eq!(doer(&data, &state, FLASH, None), Some(Doer::Lent(data.ids["SPECIES_STARYU"])), "an empty team: STARYU is lent");
        assert_eq!(Doer::Lent(0).slot(), LENT_SLOT);
        light(&mut state);
        assert!(!due(cave, &data, &state), "lit already");
        arrived(route, &mut state);
        assert!(due(cave, &data, &state), "the way out put it out: the next cave lights again");
    }

    /// The exits that stay marked in the dark are the cells of the map's own warps (FireRed's header, in data/world.json) and nothing
    /// else: Rock Tunnel 1F's two ways to Route 10 and its four ladders down, none of them the player's cell; a lit map's list is the
    /// same data (the picture marks them only while it is dark).
    #[test]
    fn the_marked_exits_are_the_warps_of_the_map_and_nothing_else() {
        let world = world();
        let floor = world.map("rock_tunnel_1f");
        let mut marked = exits(&world, floor);
        marked.sort_by_key(|c| (c.1, c.0));
        let from_header = [(17, 2), (4, 2), (20, 13), (45, 2), (45, 21), (18, 37)];
        let mut want: Vec<crate::Cell> = from_header.iter().map(|&(x, y)| crate::Cell(x, y)).collect();
        want.sort_by_key(|c| (c.1, c.0));
        assert_eq!(marked, want, "FireRed's six warps of RockTunnel_1F: x,y of its map.json");
        assert!(exits(&world, world.map("route10")).len() > 0 && marked.len() <= 8, "the picture marks up to eight");
    }

    /// The circle: FireRed's five radii, the darkest 24 pixels; FLASH opens it from 24 to 200 two pixels on every second frame
    /// (UpdateFlashLevelEffect), 178 frames and then one more call that ends it, and nothing is drawn once it is over.
    #[test]
    fn the_circle_opens_from_the_darkest_radius_to_the_whole_picture() {
        assert_eq!(RADII, [200, 72, 56, 40, 24]);
        assert_eq!(shown_radius(0, None), None);
        assert_eq!(shown_radius(MAX_LEVEL, None), Some(24));
        let mut o = Opening::animate(MAX_LEVEL, 0);
        assert_eq!(shown_radius(0, Some(&o)), Some(24));
        let mut frames = 0;
        let mut last = 24;
        while !o.done() {
            o.tick();
            frames += 1;
            assert!(o.radius() >= last && o.radius() - last <= 2, "grows by two at most");
            last = o.radius();
            assert!(frames < 1000);
        }
        assert_eq!(frames, 2 * ((200 - 24) / 2 + 1), "two frames for each two pixels, the last step past 200");
        assert_eq!(shown_radius(0, Some(&o)), None, "over: the whole picture");
    }
}
