//! The egg's hatching (BR-8), FireRed's own: its frame table, its shards and the Pokemon the egg becomes. The scene that draws
//! it is `hatch_screen.rs`; everything that is a rule or a number is here, where a test reads it without a window.
//!
//! Source: src/egg_hatch.c (the Task_EggHatch states, SpriteCB_Egg_0 to _5, the shards' SpriteCB_EggShard and
//! sEggShardVelocities) and src/daycare.c (AddHatchedMonToParty, CreatedHatchedMon). Times are frames at 60 a second.
use crate::core::{Data, Pokemon, State};

/// The fade in from black, FireRed's 16 steps of one frame.
pub const FADE_IN: u32 = 16;
/// The wait before the first wobble, and before the second and the third (31 frames each).
pub const WAIT: u32 = 31;
/// The three wobbles: how long each moves, and how far it swings (Sin's amplitude, in GBA pixels).
pub const WOBBLES: [(u32, i32); 3] = [(20, 1), (20, 2), (38, 2)];
/// The egg stands still after the third wobble (Egg_3).
pub const STILL: u32 = 51;
/// The white fade (Egg_4): 16 frames, with four shards on each of its first four.
pub const WHITE_FADE: u32 = 16;
/// The Pokemon rises one pixel a frame for ten frames, the white drains from its eighth (16 frames), and the scene ends when its
/// frame passes 40 (Egg_5).
pub const RISE_FRAMES: u32 = 10;
pub const DRAIN_FROM: u32 = 8;
pub const DRAIN_FRAMES: u32 = 16;
pub const LAST_FRAME: u32 = 41;

/// The first frame of each part, from the scene's start.
pub const fn starts() -> Starts {
    let wobble1 = FADE_IN + WAIT;
    let wobble2 = wobble1 + WOBBLES[0].0 + WAIT;
    let wobble3 = wobble2 + WOBBLES[1].0 + WAIT;
    let still = wobble3 + WOBBLES[2].0;
    let white = still + STILL;
    let burst = white + WHITE_FADE;
    Starts { wobbles: [wobble1, wobble2, wobble3], still, white, burst, end: burst + LAST_FRAME }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Starts {
    pub wobbles: [u32; 3],
    pub still: u32,
    /// Egg_4: the fade to white begins.
    pub white: u32,
    /// Egg_5: the egg is gone and the Pokemon stands there.
    pub burst: u32,
    /// The scene's last frame; the cry and the lines follow it.
    pub end: u32,
}

/// What happens on one frame, for the scene to sound and show (`cues`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// SE_BALL: the egg rattles (frames 15 of the first and second wobble, 15 and 30 of the third).
    Ball,
    /// The egg cracks: this many shards fly (1 at the first wobble's beat, 2 at the third's, four a frame in the white's first four).
    Shards(u8),
    /// SE_EGG_HATCH: the egg is gone.
    Hatch,
}

/// The cues of frame `frame`, in the order FireRed does them.
pub fn cues(frame: u32) -> Vec<Cue> {
    let s = starts();
    let mut out = Vec::new();
    let local = |at: u32| frame.checked_sub(at);
    if local(s.wobbles[0]) == Some(15) {
        out.extend([Cue::Ball, Cue::Shards(1)]);
    }
    if local(s.wobbles[1]) == Some(15) {
        out.push(Cue::Ball);
    }
    if local(s.wobbles[2]) == Some(15) {
        out.extend([Cue::Ball, Cue::Shards(2)]);
    }
    if local(s.wobbles[2]) == Some(30) {
        out.push(Cue::Ball);
    }
    if local(s.white).is_some_and(|n| n < 4) {
        out.push(Cue::Shards(4));
    }
    if frame == s.burst {
        out.push(Cue::Hatch);
    }
    out
}

/// The shards in the whole scene: 1 + 2 + 4 * 4.
pub const SHARDS: usize = 19;

/// Sin (gSineTable's 256 scale, then `>> 8`): `amplitude` times the sine of `index` in 256ths of a turn, rounded down.
pub fn sin(index: u32, amplitude: i32) -> i32 {
    (amplitude * (256. * (std::f64::consts::TAU * f64::from(index & 0xFF) / 256.).sin()).round() as i32) >> 8
}

/// The egg's sideways offset on `frame`, in GBA pixels: each wobble moves it by Sin(data1, amplitude) while data1 grows by 20 a frame
/// (SpriteCB_Egg_1 .. _3); it stands still between and after.
pub fn egg_offset(frame: u32) -> i32 {
    let s = starts();
    let mut data1 = 0u32;
    for (i, &(length, amplitude)) in WOBBLES.iter().enumerate() {
        let from = s.wobbles[i];
        if frame >= from && frame < from + length {
            return sin(data1 + 20 * (frame - from), amplitude);
        }
        data1 = (data1 + 20 * length) & 0xFF;
    }
    0
}

/// How far the screen is white on `frame`, 0 to 1: the fade to white (Egg_4) and the drain back (Egg_5).
pub fn white(frame: u32) -> f32 {
    let s = starts();
    if frame < s.white {
        0.
    } else if frame < s.burst {
        (frame - s.white + 1) as f32 / WHITE_FADE as f32
    } else {
        let n = frame - s.burst;
        if n < DRAIN_FROM {
            1.
        } else {
            (1. - (n - DRAIN_FROM + 1) as f32 / DRAIN_FRAMES as f32).max(0.)
        }
    }
}

/// How far the screen is black on `frame`: the fade in at the start.
pub fn black(frame: u32) -> f32 {
    if frame >= FADE_IN { 0. } else { 1. - (frame + 1) as f32 / FADE_IN as f32 }
}

/// The egg's lean on `frame`, in turns of the picture's tilt (radians): FireRed starts the egg sprite's animation 1 at the first rattle
/// and 2 at the second and third (StartSpriteAnim), each a swing to one side and back over 16 frames; stronger the later it is.
pub fn tilt(frame: u32) -> f32 {
    let s = starts();
    for (at, amplitude) in [(s.wobbles[0] + 15, 0.12_f32), (s.wobbles[1] + 15, 0.22), (s.wobbles[2] + 15, 0.22), (s.wobbles[2] + 30, 0.22)] {
        if let Some(k) = frame.checked_sub(at).filter(|k| *k < 16) {
            let k = k as f32 / 16.;
            return amplitude * (std::f32::consts::TAU * k).sin() * (1. - k);
        }
    }
    0.
}

/// Whether the egg is on screen on `frame`, and whether the Pokemon is.
pub fn egg_shown(frame: u32) -> bool {
    frame < starts().burst
}

/// How many pixels the Pokemon has risen on `frame` (one a frame for ten), None while it is not there.
pub fn mon_rise(frame: u32) -> Option<u32> {
    let n = frame.checked_sub(starts().burst)?;
    Some(n.min(RISE_FRAMES))
}

/// sEggShardVelocities (egg_hatch.c): Q8.8 pairs, in 256ths of a pixel a frame.
const VELOCITIES: [(i32, i32); SHARDS] = [
    (-384, -960),
    (-1280, -768),
    (896, -768),
    (-1024, -960),
    (512, -384),
    (-128, -1728),
    (1280, -576),
    (-384, -960),
    (1152, -384),
    (-256, -1728),
    (1024, -576),
    (-896, -960),
    (256, -384),
    (-900, -1728),
    (1152, -576),
    (-128, -1920),
    (256, -1152),
    (-640, -576),
    (640, -1920),
];
/// Gravity: 100 of the 256ths a frame (the shard's data[3]).
const GRAVITY: i32 = 100;

/// One shell piece: its place in GBA pixels relative to where it began, its Q8.8 speed, and which of the four pieces it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shard {
    /// Position in 256ths of a pixel from the place it began (120, 60).
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub piece: u8,
    pub alive: bool,
}

impl Shard {
    /// The shard FireRed makes as number `n` (its velocity from the table; `piece` is Random() % 4, which the caller draws).
    pub fn new(n: usize, piece: u8) -> Self {
        let (vx, vy) = VELOCITIES[n % SHARDS];
        Self { x: 0, y: 0, vx, vy, piece: piece % 4, alive: true }
    }
    /// One frame (SpriteCB_EggShard): it moves by its speed, gravity pulls the speed down, and it is gone once it has fallen more than
    /// 20 pixels below where it began and is still falling.
    pub fn step(&mut self) {
        if !self.alive {
            return;
        }
        self.x += self.vx;
        self.y += self.vy;
        self.vy += GRAVITY;
        if self.y > 20 * 256 && self.vy > 0 {
            self.alive = false;
        }
    }
    /// Pixels from the place it began.
    pub fn offset(&self) -> (f32, f32) {
        (self.x as f32 / 256., self.y as f32 / 256.)
    }
}

/// The egg's three colours from the imported palette (graphics/pokemon/egg/normal.pal): the shell (colour 3), the spots (the first
/// green) and the shadow (the darkest of the shell's own warm family). A palette Setup has not made gives FireRed's own values.
pub fn egg_colours(data: &Data) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let pal = &data.breeding.egg_palette;
    let shell = pal.get(3).copied().unwrap_or([246, 246, 213]);
    let spot = pal.iter().copied().find(|c| c[1] > c[0].saturating_add(40) && c[1] > c[2].saturating_add(40)).unwrap_or([123, 205, 74]);
    let light = |c: &[u8; 3]| u32::from(c[0]) * 3 + u32::from(c[1]) * 6 + u32::from(c[2]);
    let shade = pal
        .iter()
        .copied()
        .filter(|c| *c != spot && *c != shell && light(c) < light(&shell) && c[0] >= c[2])
        .max_by_key(light)
        .unwrap_or([213, 205, 164]);
    (shell, spot, shade)
}

/// AddHatchedMonToParty (daycare.c 1639-1677) for party slot `slot`: the egg becomes a Pokemon at level 5 with its moves and IVs, its
/// friendship 120, a nickname that is its kind's name, in the ball the egg was made in (a POKe BALL unless EGG BALL gave it the mother's), met at level 0 where the player is now, its PP restored, its stats
/// worked out and its HP full; the POKeDEX has it seen and caught. `GAME_STAT_HATCHED_EGGS` counts it.
pub fn hatch(data: &Data, state: &mut State, slot: usize) -> Result<(), String> {
    let egg = state.party.get(slot).ok_or_else(|| format!("There is no Pokemon in slot {slot} to hatch"))?;
    if !egg.is_egg {
        return Err(format!("The Pokemon in slot {slot} is not an egg"));
    }
    let mon = hatched_mon(data, egg)?;
    state.pokedex.set_caught(mon.species, mon.personality)?;
    state.pokedex.set_form_seen(mon.species, mon.form);
    state.party[slot] = mon;
    state.hatched_eggs = state.hatched_eggs.saturating_add(1);
    Ok(())
}

/// The Pokemon an egg becomes (the party-independent half of `hatch`).
pub fn hatched_mon(data: &Data, egg: &Pokemon) -> Result<Pokemon, String> {
    let mut mon = egg.clone();
    let info = data.kind_row(mon.species, mon.form).ok_or("Unsupported species")?;
    mon.is_egg = false;
    mon.level = crate::breeding::EGG_HATCH_LEVEL;
    mon.experience = data.experience[info.growth][usize::from(mon.level)];
    mon.set_friendship(120);
    mon.nickname = None;
    mon.met_place = crate::core::region_section();
    mon.status = 0;
    mon.hp = 0;
    mon.stats[0] = 0;
    mon.restore_pp(data)?;
    mon.recalculate(data)?;
    // CreateMon makes a Pokemon with full HP; the egg had none (it stays out of every battle check until now).
    mon.hp = mon.stats[0];
    Ok(mon)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FireRed's frame counts add up: fade 16, wait 31, wobbles of 20, 20 and 38 with 31 between, 51 still, 16 white, then 41.
    #[test]
    fn the_scene_s_frames_are_firered_s() {
        let s = starts();
        assert_eq!(s.wobbles, [47, 98, 149]);
        assert_eq!((s.still, s.white, s.burst, s.end), (187, 238, 254, 295));
    }

    /// Nineteen shards in all, at FireRed's beats; the egg rattles four times; the hatch sound comes once, when the white is full.
    #[test]
    fn the_cues_come_at_their_frames() {
        let mut shards = 0;
        let (mut balls, mut hatches) = (Vec::new(), Vec::new());
        for frame in 0..=starts().end {
            for cue in cues(frame) {
                match cue {
                    Cue::Shards(n) => shards += usize::from(n),
                    Cue::Ball => balls.push(frame),
                    Cue::Hatch => hatches.push(frame),
                }
            }
        }
        assert_eq!(shards, SHARDS);
        assert_eq!(balls, [62, 113, 164, 179]);
        assert_eq!(hatches, [254]);
    }

    /// Each wobble swings by its amplitude (1, then 2, then 2) and the egg stands still outside them.
    #[test]
    fn the_egg_wobbles_by_sin_and_stands_still_between() {
        let s = starts();
        assert_eq!(egg_offset(0), 0);
        assert_eq!(egg_offset(s.wobbles[0] - 1), 0);
        let first: Vec<i32> = (0..20).map(|n| egg_offset(s.wobbles[0] + n)).collect();
        // Sin(index, 1) is gSineTable[index] >> 8: -1 on the whole negative half (a floor), 0 on most of the positive half, and 1 only where the
        // table reaches 256 (index 64): the swing of amplitude 1 is -1 to 1.
        assert!(first.iter().all(|x| (-1..=1).contains(x)) && first.contains(&-1) && first.contains(&1), "{first:?}");
        let second: Vec<i32> = (0..20).map(|n| egg_offset(s.wobbles[1] + n)).collect();
        assert!(second.iter().any(|x| *x == 1) && second.iter().all(|x| (-2..=2).contains(x)), "{second:?}");
        assert_eq!(egg_offset(s.wobbles[0] + 20), 0);
        assert_eq!(egg_offset(s.still), 0);
        assert_eq!(sin(0, 2), 0);
        assert_eq!(sin(64, 2), 2);
        assert_eq!(sin(192, 2), -2);
    }

    /// The fades: black at the start, white to full and back, the Pokemon rising a pixel a frame for ten.
    #[test]
    fn the_fades_and_the_rise() {
        let s = starts();
        assert!(black(0) > 0.9 && black(FADE_IN) == 0.);
        assert_eq!((white(s.white - 1), white(s.burst - 1), white(s.burst)), (0., 1., 1.));
        assert!(white(s.burst + DRAIN_FROM + DRAIN_FRAMES) == 0.);
        assert!(egg_shown(s.burst - 1) && !egg_shown(s.burst));
        assert_eq!((mon_rise(s.burst - 1), mon_rise(s.burst), mon_rise(s.burst + 5), mon_rise(s.burst + 30)), (None, Some(0), Some(5), Some(10)));
    }

    /// A shard flies up and out with its table speed, gravity bends it, and it is gone once it has fallen 20 pixels below its start.
    #[test]
    fn a_shard_falls_and_is_gone() {
        let mut shard = Shard::new(5, 7);
        assert_eq!((shard.vx, shard.vy, shard.piece), (-128, -1728, 3));
        let mut frames = 0;
        let mut highest = 0.;
        while shard.alive {
            shard.step();
            frames += 1;
            highest = f32::min(highest, shard.offset().1);
            assert!(frames < 200);
        }
        assert!(highest < -30., "it flew up to {highest}");
        assert!(shard.offset().1 > 20. && shard.offset().0 < 0.);
        // Every table row is a different flight.
        assert_eq!((0..SHARDS).map(|n| Shard::new(n, 0).vx).collect::<std::collections::HashSet<_>>().len(), 15);
    }

    /// The egg's colours when Setup has not made the palette are FireRed's own.
    #[test]
    fn the_colours_without_a_palette() {
        let data = Data::source();
        let (shell, spot, _) = egg_colours(&data);
        assert_eq!(shell, [246, 246, 213]);
        assert!(spot[1] > spot[0] && spot[1] > spot[2], "the spots are green: {spot:?}");
    }

    /// AddHatchedMonToParty: the egg becomes a level 5 Pokemon of full HP with its moves and IVs kept, friendship 120, no nickname of its
    /// own, no egg; the POKeDEX has it caught; the count of hatched eggs goes up; a Pokemon that is not an egg is refused.
    #[test]
    fn an_egg_becomes_its_pokemon() {
        use crate::core::OtId;
        let data = Data::source();
        let mut state = State::new(&data, 9, 2);
        let pidgey = data.id("SPECIES_PIDGEY").unwrap();
        let mut egg = Pokemon::create_form(&data, &mut state.rng, pidgey, 0, 5, 32, Some(0x1234_0777), OtId::Player, state.trainer_id).unwrap();
        egg.is_egg = true;
        egg.hp = 0;
        egg.friendship = 1;
        egg.ivs = [1, 2, 3, 4, 5, 6];
        let moves = egg.moves;
        state.party.push(egg);
        let slot = state.party.len() - 1;
        hatch(&data, &mut state, slot).unwrap();
        let mon = &state.party[slot];
        assert!(!mon.is_egg && mon.level == 5 && mon.friendship == 120 && mon.hp == mon.stats[0] && mon.hp > 0);
        assert_eq!((mon.ivs, mon.moves, mon.nickname.clone()), ([1, 2, 3, 4, 5, 6], moves, None));
        assert_eq!(state.hatched_eggs, 1);
        assert!(state.pokedex.caught(pidgey));
        assert!(hatch(&data, &mut state, slot).is_err(), "it is no longer an egg");
    }
}
