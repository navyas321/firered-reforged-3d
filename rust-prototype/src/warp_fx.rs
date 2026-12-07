//! The player's own effects on a warp, as FireRed plays them (0.18.2 warp-arrival-effects): the teleport out and in (`warpteleport`,
//! `warpspinenter`, and the escape of a link room), and the fall out of the ceiling (`warphole`). One frame is one step of [`Effect::step`]
//! (60 a second); each step answers what the player's model shows that frame. The field (field_screen.rs) runs them and draws them.
//!
//! - teleport out (field_player_avatar.c 2030-2069, Task_TeleportWarpOutPlayerAnim): SE_WARP_IN as it starts, he spins (a quarter turn every
//!   8 frames, S W N E) and rises faster each frame (1, 4, 7 ... sixteenths of a pixel) until he is past the top of the screen;
//! - teleport in (2082-2141, Task_TeleportWarpInPlayerAnim, with FieldCB_TeleportWarpIn's SE_WARP_OUT): he comes down from the top of the
//!   screen spinning, 116 sixteenths of a pixel the first frame and 3 less each frame down to 4, waits 9 frames on the ground still
//!   spinning, and spins on until he faces the way he went in (the facing saved on the way out, `warpspinenter` saves the one he has);
//! - the fall (field_effect.c 1155-1290, FieldCB_FallWarpExit, FallWarpEffect_1 to 7): he is hidden, then SE_FALL as he comes down from
//!   the top of the screen (1, 2, 4, then 8 pixels a frame), SE_M_STRENGTH as he lands, and the screen shakes 4 pixels up and down,
//!   then 2, then 1, four frames of each.
//!
//! The player stands at the middle of the GBA screen, 80 pixels down ([`PLAYER_SCREEN_Y`]); sizes are in pixels, 16 to a tile.
use crate::Cell;

/// The screen row the player's sprite stands on (the screen is 160 tall, the camera is on him), for the height he rises and falls from.
pub const PLAYER_SCREEN_Y: i32 = 80;
/// The teleport's spin: a quarter turn every this many calls (TeleportAnim_RotatePlayer's timer).
pub const TURN_EVERY: i32 = 8;
/// The sprite is 32 tall: a rise past the top of the screen by this much is out of sight (the out effect's end; the in effect's start).
const OUT_OF_SIGHT: i32 = 32;
/// FallWarpEffect_3 (field_effect.c): y2 = -(y + centerToCornerVecY + gSpriteCoordOffsetY - 2 * centerToCornerVecY) = -(80 - 16 - 8 + 32): the sprite
/// starts 88 px above the ground (gSpriteCoordOffsetY is -8 with the camera still: UpdateCameraPanning), just off the screen's top edge.
pub const FALL_FROM_PX: i32 = PLAYER_SCREEN_Y + 8;

/// sTeleportFacingDirectionSequence: south to west to north to east and round.
pub fn turned(d: Cell) -> Cell {
    match (d.0, d.1) {
        (0, 1) => Cell(-1, 0),
        (-1, 0) => Cell(0, -1),
        (0, -1) => Cell(1, 0),
        _ => Cell(0, 1),
    }
}

/// The sounds, by the hooks of sound_hooks.rs.
pub const SOUND_OUT: &str = "warp.out";
pub const SOUND_IN: &str = "warp.in";
pub const SOUND_FALL: &str = "fall";
pub const SOUND_LAND: &str = "fall.land";

/// What the model shows in one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// The way he faces, when the effect turns him.
    pub facing: Option<Cell>,
    /// How high above his cell he is, in pixels (16 to a tile).
    pub rise_px: f32,
    /// How far the camera is pushed up (+) or down (-), in pixels: the landing's shake.
    pub shake_px: f32,
    /// He is not drawn yet (the fall's first frames).
    pub hidden: bool,
    /// A sound to play now.
    pub sound: Option<&'static str>,
    /// The effect is over: he stands, the field may let him go.
    pub done: bool,
}

#[derive(Clone, Debug)]
enum Part {
    Out { timer: i32, delta: i32, ydef: i32 },
    In { timer: i32, delta: i32, ydef: i32, state: u8, delay: i32, goal: Cell },
    Fall { state: u8, d1: i32, d2: i32, y2: i32, shake: i32 },
}

/// One effect, run a frame at a time.
#[derive(Clone, Debug)]
pub struct Effect {
    part: Part,
    facing: Cell,
    began: bool,
}

/// TeleportAnim_RotatePlayer: the quarter turn every [`TURN_EVERY`] calls; returns the way he faces after it.
fn rotate(timer: &mut i32, facing: &mut Cell) -> Cell {
    if *timer < TURN_EVERY {
        *timer += 1;
        if *timer < TURN_EVERY {
            return *facing;
        }
    }
    *facing = turned(*facing);
    *timer = 0;
    *facing
}

impl Effect {
    /// The teleport out, from the way he faces now.
    pub fn out(facing: Cell) -> Self {
        Self { part: Part::Out { timer: 0, delta: 1, ydef: 0 }, facing, began: false }
    }
    /// The teleport in: he ends facing `goal` (the way he faced when he went out).
    pub fn into(goal: Cell) -> Self {
        // He starts facing the one after the goal (the sequence's own start), so three turns later he faces the goal.
        let rise16 = (PLAYER_SCREEN_Y + OUT_OF_SIGHT) * 16;
        Self { part: Part::In { timer: 0, delta: 116, ydef: rise16, state: 1, delay: 0, goal }, facing: turned(goal), began: false }
    }
    /// The fall out of the ceiling.
    pub fn fall(facing: Cell) -> Self {
        Self { part: Part::Fall { state: 1, d1: 1, d2: 0, y2: -FALL_FROM_PX, shake: 4 }, facing, began: false }
    }
    /// What he looks like before the first frame is stepped (the map is on screen with him in it): up out of sight for the spin in, hidden for the fall.
    pub fn first_look(&self) -> Frame {
        match self.part {
            Part::Out { .. } => Frame::default(),
            Part::In { .. } => Frame { facing: Some(self.facing), rise_px: (PLAYER_SCREEN_Y + OUT_OF_SIGHT) as f32, ..Default::default() },
            Part::Fall { .. } => Frame { rise_px: FALL_FROM_PX as f32, hidden: true, ..Default::default() },
        }
    }
    /// One frame.
    pub fn step(&mut self) -> Frame {
        let first = !std::mem::replace(&mut self.began, true);
        let mut f = Frame::default();
        let facing = &mut self.facing;
        match &mut self.part {
            Part::Out { timer, delta, ydef } => {
                if first {
                    f.sound = Some(SOUND_OUT);
                }
                if *ydef > (PLAYER_SCREEN_Y + OUT_OF_SIGHT) * 16 {
                    // case 2: the task ends.
                    f.rise_px = (PLAYER_SCREEN_Y + OUT_OF_SIGHT) as f32;
                    f.facing = Some(*facing);
                    f.done = true;
                    return f;
                }
                f.facing = Some(rotate(timer, facing));
                *ydef += *delta;
                *delta += 3;
                f.rise_px = *ydef as f32 / 16.;
            }
            Part::In { timer, delta, ydef, state, delay, goal } => {
                if first {
                    f.sound = Some(SOUND_IN);
                }
                match *state {
                    1 => {
                        f.facing = Some(rotate(timer, facing));
                        // tYdeflection is the sprite's y, going down: the rise is what is left to the ground.
                        *ydef -= *delta;
                        *delta = (*delta - 3).max(4);
                        if *ydef <= 0 {
                            *ydef = 0;
                            *delay = 0;
                            *state = 2;
                        }
                        f.rise_px = *ydef as f32 / 16.;
                    }
                    2 => {
                        f.facing = Some(rotate(timer, facing));
                        *delay += 1;
                        if *delay > 8 {
                            *state = 3;
                        }
                    }
                    _ => {
                        let now = rotate(timer, facing);
                        f.facing = Some(now);
                        if now == *goal {
                            f.done = true;
                        }
                    }
                }
            }
            Part::Fall { state, d1, d2, y2, shake } => match *state {
                // FallWarpEffect_1 and _2: he is hidden (the weather is not fading in: no wait).
                1 => {
                    f.hidden = true;
                    f.rise_px = FALL_FROM_PX as f32;
                    *state = 3;
                }
                // FallWarpEffect_3: he is put above the screen, shown, SE_FALL.
                3 => {
                    f.sound = Some(SOUND_FALL);
                    f.rise_px = -(*y2) as f32;
                    *state = 4;
                }
                // FallWarpEffect_4: down by d1 a frame; d1 doubles while it is under 8 and the running sum has a bit in its low four.
                4 => {
                    *y2 += *d1;
                    if *d1 < 8 {
                        *d2 += *d1;
                        if *d2 & 0xf != 0 {
                            *d1 <<= 1;
                        }
                    }
                    if *y2 >= 0 {
                        *y2 = 0;
                        f.sound = Some(SOUND_LAND);
                        *state = 6;
                        *d1 = 4;
                        *d2 = 0;
                    }
                    f.rise_px = -(*y2) as f32;
                }
                // FallWarpEffect_6: the camera panned d1, then -d1, halved every fourth frame, until it is 0.
                6 => {
                    f.shake_px = *shake as f32;
                    *shake = -*shake;
                    *d2 += 1;
                    if *d2 & 3 == 0 {
                        *shake >>= 1;
                    }
                    if *shake == 0 {
                        *state = 7;
                    }
                }
                // FallWarpEffect_7: controls come back.
                _ => f.done = true,
            },
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut e: Effect, limit: usize) -> Vec<Frame> {
        let mut frames = Vec::new();
        while frames.len() < limit {
            let f = e.step();
            let done = f.done;
            frames.push(f);
            if done {
                return frames;
            }
        }
        panic!("the effect never ended in {limit} frames");
    }

    #[test]
    fn the_turn_goes_south_west_north_east() {
        assert_eq!([Cell(0, 1), Cell(-1, 0), Cell(0, -1), Cell(1, 0)].map(turned), [Cell(-1, 0), Cell(0, -1), Cell(1, 0), Cell(0, 1)]);
    }

    /// Out: SE_WARP_IN first, a quarter turn every 8 frames, rising 1, 4, 7 ... sixteenths a frame until 112 pixels up; it ends the frame after.
    #[test]
    fn the_teleport_out_spins_and_rises_faster_every_frame() {
        let frames = run(Effect::out(Cell(0, 1)), 200);
        assert_eq!(frames[0].sound, Some(SOUND_OUT));
        assert_eq!(frames[0].rise_px, 1. / 16.);
        assert_eq!(frames[1].rise_px, 5. / 16.);
        let turns: Vec<usize> = (1..frames.len()).filter(|&i| frames[i].facing != frames[i - 1].facing).collect();
        assert_eq!(turns[0], 7, "the first quarter turn is the eighth call: {turns:?}");
        assert!(turns.windows(2).all(|w| w[1] - w[0] == 8), "a quarter turn every 8 frames: {turns:?}");
        assert_eq!(frames[7].facing, Some(Cell(-1, 0)), "south, then west");
        let last = frames.last().unwrap();
        assert!(last.done && last.rise_px == 112.);
        // The rise is the sum 1, 4, 7 ... sixteenths: 112 px is passed on the 35th frame (n(3n - 1) / 2 >= 1792).
        let n = frames.iter().position(|f| f.rise_px >= 112.).unwrap() + 1;
        assert_eq!(n, 35, "frames to the top of the screen");
        assert!(frames.iter().filter(|f| f.sound.is_some()).count() == 1);
    }

    /// In: SE_WARP_OUT first; down from 112 px at 116 sixteenths a frame, 3 less each frame to 4; 9 frames still; turning on until the goal.
    #[test]
    fn the_teleport_in_comes_down_spinning_and_ends_facing_the_way_he_went_in() {
        for goal in [Cell(0, 1), Cell(-1, 0), Cell(0, -1), Cell(1, 0)] {
            let frames = run(Effect::into(goal), 400);
            assert_eq!(frames[0].sound, Some(SOUND_IN));
            assert_eq!(frames[0].rise_px, 112. - 116. / 16.);
            let landed = frames.iter().position(|f| f.rise_px == 0.).unwrap();
            // The deltas are 116, 113, 110 ...: their sum first reaches 112 * 16 = 1792 sixteenths on the 21st frame (20 give 1750).
            assert_eq!(landed, 20, "lands on the 21st frame");
            let last = frames.last().unwrap();
            assert!(last.done);
            assert_eq!(last.facing, Some(goal), "he ends facing the way he went in");
            // 9 frames on the ground still turning (a turn is every 8 calls), then on to the goal.
            assert!(frames.len() > landed + 9);
        }
    }

    /// The fall: hidden, SE_FALL, 1 2 4 8 pixels a frame, SE_M_STRENGTH on the ground, then the camera's shake 4 2 1.
    #[test]
    fn the_fall_hides_him_drops_him_with_a_sound_and_shakes_the_screen_as_he_lands() {
        let frames = run(Effect::fall(Cell(0, 1)), 200);
        assert!(frames[0].hidden && frames[1].sound == Some(SOUND_FALL));
        // 1, 2, 4, then 8 a frame from 88 px up.
        let rises: Vec<f32> = frames[2..].iter().map(|f| f.rise_px).take_while(|r| *r > 0.).collect();
        assert_eq!(&rises[..4], &[87., 85., 81., 73.]);
        assert!(rises.windows(2).all(|w| w[0] > w[1]));
        let land = frames.iter().position(|f| f.sound == Some(SOUND_LAND)).unwrap();
        assert_eq!(frames[land].rise_px, 0.);
        let shakes: Vec<f32> = frames[land + 1..].iter().map(|f| f.shake_px).take_while(|s| *s != 0.).collect();
        assert_eq!(shakes, [4., -4., 4., -4., 2., -2., 2., -2., 1., -1., 1., -1.]);
        assert!(frames.last().unwrap().done);
    }
}
