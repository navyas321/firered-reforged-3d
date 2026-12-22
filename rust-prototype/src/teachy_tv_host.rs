//! The POKe DUDE host's walk and the tall grass he wades through on the TEACHY TV's screen, one step a game frame, as teachy_tv.c runs it (the TTVcmd_ steps of
//! sBattleScript and its kin: TransitionRenderBg2... for the title and his first position, ClearBg2..., NpcMoveAndSetupTextPrinter for his walk in,
//! StartAnimNpcWalkIntoGrass, DudeMoveUp, DudeMoveRight, DudeTurnLeft and DudeMoveLeft after the battle). Pure: no window, no sprites here; teachy_tv_art.rs
//! holds the pictures (data/teachy_tv.json) and teachy_tv_screen.rs draws what this says.
//!
//! Coordinates are FireRed's: the host's `x2`, `y2` are the offsets of his sprite's centre from the screen's top left corner (a 16 x 32 sprite), the BG's scroll
//! the hardware's (a screen pixel `p` shows BG pixel `p + scroll`).

/// The host's sheet frames the C names by animation number (sAnimTable_Standard: 0 face south, 1 north, 2 west, 3 east, 4 to 7 go south, north, west, east).
pub const ANIM_FACE_SOUTH: u8 = 0;
pub const ANIM_FACE_EAST: u8 = 3;
pub const ANIM_GO_NORTH: u8 = 5;
pub const ANIM_GO_WEST: u8 = 6;
pub const ANIM_GO_EAST: u8 = 7;

/// Where the host stands when he talks (TeachyTvSetSpriteCoordsAndSwitchFrame(…, 0x78, 0x38, 0)) and where he first shows (8, 0x38).
pub const TALK_X: i32 = 0x78;
pub const ROW_Y: i32 = 0x38;
pub const START_X: i32 = 8;
/// BG3's scroll when the screen is set up (TeachyTvSetupBg: ChangeBgX(3, 0x1000, 2) takes 16 away, ChangeBgY(3, 0x2800, 1) adds 40).
pub const START_SCROLL: (i32, i32) = (-16, 40);
/// The frames of each step (data[2] counts them in the C).
pub const TITLE_FRAMES: u32 = 64;
pub const CLEAR_TITLE_FRAMES: u32 = 134;
pub const WAIT_BEFORE_WALKING_IN: u32 = 35;
pub const WALK_FRAMES: u32 = 48;
/// TTVcmd_End: the static fills the screen 64 frames after a lesson's last words before the list comes back (data[2] > 63).
pub const SETTLE_FRAMES: u32 = 64;
/// TTVcmd_RenderAndRemoveBg1EndGraphic: the end card (8 x 2 tiles of BG1 at tile (20, 10), over the TV's frame) shows 127 frames after the host is home.
pub const END_CARD_AT: (i32, i32) = (160, 80);
pub const END_CARD_FRAMES: u32 = 127;
/// BG2's static (TeachyTvBg2AnimController): its cells are columns 2 to 27 of rows 1 to 12, so it covers the screen from pixel (16, 8), 26 x 12 tiles of 8 pixels.
pub const NOISE_AT: (i32, i32) = (16, 8);
pub const NOISE_COLUMNS: u32 = 26;
pub const NOISE_ROWS: u32 = 12;
/// The game's Random() (rng.c: `seed = 1103515245 * seed + 24691`, the high 16 bits).
pub fn random(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1103515245).wrapping_add(24691);
    *state >> 16
}
/// The flips of the static's cell `i` (row by row) when the frame began with generator state `seed`: Random() & 3, bit 0 across and bit 1 down (a tilemap entry's bits 10 and 11).
pub fn noise_flips(seed: u32, i: u32) -> (bool, bool) {
    let mut state = seed;
    let mut r = 0;
    for _ in 0..=i {
        r = random(&mut state) & 3;
    }
    (r & 1 != 0, r & 2 != 0)
}

/// The grass sprite's animation: frames 1, 2, 3, 4, 0 of tall_grass.png, 10 game frames each (sAnim_TallGrass); `Grass::seek` is SeekSpriteAnim(obj, 4).
pub const GRASS_FRAME_ORDER: [u8; 5] = [1, 2, 3, 4, 0];
pub const GRASS_FRAME_TICKS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// TransitionRenderBg2TeachyTvGraphicInitNpcPos: the title's noise for 64 frames; the host is not there yet.
    Title,
    /// ClearBg2TeachyTvGraphic: the title shows 134 more frames.
    TitleShown,
    /// NpcMoveAndSetupTextPrinter: 35 frames, then the host walks in one pixel a frame to x = 0x78.
    WalkIn,
    /// He has said hello and waits for the lesson's own choice (the text steps in teachy_tv.rs).
    Talk,
    /// DudeMoveUp: 48 frames, the BG moves one pixel a frame (the world goes by).
    Up,
    /// DudeMoveRight: 48 frames.
    Right,
    /// Waiting for the battle to end (the screen is away meanwhile).
    Battle,
    /// DudeMoveLeft: one pixel a frame to x = 8.
    Left,
    /// TTVcmd_RenderAndRemoveBg1EndGraphic: the end card for `END_CARD_FRAMES`, then `End`.
    EndCard,
    End,
    /// TTVcmd_End after a lesson: the static for 64 frames, then the list (the step is `Title` again: the list's own).
    Settle,
}

/// One tall grass sprite: where it is (centre offsets), how long it has been animating, and where its animation starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grass {
    pub x2: i32,
    pub y2: i32,
    pub age: u32,
    /// SeekSpriteAnim(obj, 4): the grass of TeachyTvSetupPostBattleWindowAndObj starts on its last frame (the standing grass), not the first.
    pub seek: bool,
}

impl Grass {
    /// The tall_grass.png frame it shows.
    pub fn frame(&self) -> u8 {
        GRASS_FRAME_ORDER[self.cmd()]
    }

    fn cmd(&self) -> usize {
        ((self.age / GRASS_FRAME_TICKS) as usize + if self.seek { 4 } else { 0 }).min(GRASS_FRAME_ORDER.len() - 1)
    }

    fn ended(&self) -> bool {
        self.age / GRASS_FRAME_TICKS + if self.seek { 4 } else { 0 } >= GRASS_FRAME_ORDER.len() as u32
    }

    /// In its first frame the grass is split (sSubspriteArray, table 1): its top half stands behind the host, its bottom half in front; after it, whole and in front.
    pub fn split(&self) -> bool {
        !self.seek && self.cmd() == 0
    }
}

pub struct Choreo {
    pattern: Vec<u8>,
    pub step: Step,
    frames: u32,
    pub host_x: i32,
    pub host_y: i32,
    pub visible: bool,
    pub anim: u8,
    /// Game frames since the animation was started (StartSpriteAnim restarts it).
    anim_age: u32,
    pub scroll: (i32, i32),
    counter_lo: i32,
    counter_hi: i32,
    /// data[4], data[5]: how far the grass moves a frame (the world going by under the host).
    drift: (i32, i32),
    pub grass_off: bool,
    pub grass: Vec<Grass>,
    /// The game's Random() state, moved on by the static's 26 x 12 cells each game frame it is redrawn.
    rng: u32,
}

impl Choreo {
    /// `pattern`: sGrassAnimArray's 144 cells (data/teachy_tv.json `sprites.grass_pattern`).
    pub fn new(pattern: Vec<u8>) -> Self {
        Choreo { pattern, step: Step::Title, frames: 0, host_x: 0, host_y: 0, visible: false, anim: ANIM_FACE_SOUTH, anim_age: 0, scroll: START_SCROLL, counter_lo: 0, counter_hi: 3, drift: (0, 0), grass_off: false, grass: vec![], rng: 0 }
    }

    /// TeachyTvGrassAnimationCheckIfNeedsToGenerateGrassObj: whether a grass sprite is made for a host at (x, y) (the C passes x - 0x10).
    pub fn needs_grass(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let high = ((y >> 4) + self.counter_hi) << 4;
        let low = (x >> 4) + self.counter_lo;
        high >= 0 && self.pattern.get((high + low) as usize).is_some_and(|&c| c == 1)
    }

    /// TeachyTvGrassAnimationMain: makes the grass at (x, y + 8) when the pattern has some there. `standing`: mode 1.
    fn make_grass(&mut self, x: i32, y: i32, standing: bool) {
        if !self.grass_off && self.needs_grass(x - 0x10, y) {
            self.grass.push(Grass { x2: x, y2: y + 8, age: 0, seek: standing });
        }
    }

    /// StartSpriteAnim: the animation `anim`, from its first frame.
    fn set_anim(&mut self, anim: u8) {
        self.anim = anim;
        self.anim_age = 0;
    }

    fn show(&mut self, x: i32, y: i32, anim: u8) {
        self.host_x = x;
        self.host_y = y;
        self.visible = true;
        self.set_anim(anim);
    }

    /// The screen after a lesson's last words (the host is home): the static for `SETTLE_FRAMES`, after which `step` is `Title` (the list's).
    pub fn settling(pattern: Vec<u8>) -> Self {
        Choreo { step: Step::Settle, ..Choreo::new(pattern) }
    }

    /// A game frame of the static alone (the list: TeachyTvOptionListController draws it each frame and nothing else moves).
    pub fn noise_tick(&mut self) {
        for _ in 0..NOISE_COLUMNS * NOISE_ROWS {
            random(&mut self.rng);
        }
    }

    /// Whether BG2 shows the static: while the list is up and for the title's first 64 frames (the title replaces it after).
    pub fn noisy(&self) -> bool {
        matches!(self.step, Step::Title | Step::Settle)
    }

    /// The talk is over and the host steps into the grass (the A or B press after the lesson's words: TTVcmd_StartAnimNpcWalkIntoGrass).
    pub fn walk_into_grass(&mut self) {
        assert_eq!(self.step, Step::Talk, "he walks into the grass from his talk");
        self.set_anim(ANIM_GO_NORTH);
        self.frames = 0;
        self.drift = (0, 1);
        self.step = Step::Up;
    }

    /// The battle is over: TeachyTvSetupPostBattleWindowAndObj for the battle, status, matchups and catching lessons (the BG is put back 48 pixels over and the
    /// grass counters are moved on by 3), then the host is turned to walk back (TTVcmd_DudeTurnLeft).
    pub fn battle_over(&mut self) {
        assert_eq!(self.step, Step::Battle, "the battle is over after the walk");
        self.show(TALK_X, ROW_Y, ANIM_FACE_SOUTH);
        self.scroll = (self.scroll.0 + 0x30, self.scroll.1 - 0x30);
        self.counter_lo += 3;
        self.counter_hi -= 3;
        self.drift = (0, 0);
        self.make_grass(self.host_x, self.host_y, true);
    }

    /// The host turns and goes back (TTVcmd_DudeTurnLeft, then DudeMoveLeft).
    pub fn walk_back(&mut self) {
        self.set_anim(ANIM_GO_WEST);
        self.drift = (0, 0);
        self.make_grass(self.host_x, self.host_y, false);
        self.step = Step::Left;
    }

    /// B on the list (TeachyTvRenderMsgAndSwitchClusterFuncs): the grass is turned off and the host put away.
    pub fn switch_off(&mut self) {
        self.grass_off = true;
        self.host_x = 0;
        self.host_y = 0;
        self.set_anim(ANIM_FACE_SOUTH);
        self.visible = true;
        self.step = Step::End;
    }

    /// One game frame.
    pub fn tick(&mut self) {
        self.anim_age += 1;
        if self.noisy() {
            self.noise_tick();
        }
        let (dx, dy) = self.drift;
        let (hx, hy) = (self.host_x, self.host_y);
        // TeachyTvGrassAnimationObjCallback, for each grass sprite
        if self.grass_off {
            self.grass.clear();
        } else {
            for g in &mut self.grass {
                g.x2 += dx;
                g.y2 += dy;
                if g.ended() {
                    continue;
                }
                g.age += 1;
            }
            self.grass.retain(|g| {
                if !g.ended() {
                    return true;
                }
                let (diff1, diff2) = (g.x2 - hx, g.y2 - hy);
                !(diff1 <= -16 || diff1 >= 16 || diff2 <= -16 || diff2 >= 24)
            });
        }
        match self.step {
            Step::Title => {
                self.frames += 1;
                if self.frames > TITLE_FRAMES - 1 {
                    self.show(START_X, ROW_Y, ANIM_GO_EAST);
                    self.frames = 0;
                    self.step = Step::TitleShown;
                }
            }
            Step::TitleShown => {
                self.frames += 1;
                if self.frames == CLEAR_TITLE_FRAMES {
                    self.frames = 0;
                    self.step = Step::WalkIn;
                }
            }
            Step::WalkIn => {
                if self.frames != WAIT_BEFORE_WALKING_IN {
                    self.frames += 1;
                } else if self.host_x == TALK_X {
                    self.set_anim(ANIM_FACE_SOUTH);
                    self.frames = 0;
                    self.step = Step::Talk;
                } else {
                    self.host_x += 1;
                }
            }
            Step::EndCard => {
                self.frames += 1;
                if self.frames > END_CARD_FRAMES - 1 {
                    self.frames = 0;
                    self.step = Step::End;
                }
            }
            Step::Settle => {
                self.frames += 1;
                if self.frames >= SETTLE_FRAMES {
                    self.frames = 0;
                    self.step = Step::Title;
                }
            }
            Step::Talk | Step::Battle | Step::End => {}
            Step::Up => {
                self.scroll.1 -= 1;
                self.frames += 1;
                if self.frames & 0xF == 0 {
                    self.counter_hi -= 1;
                    self.make_grass(hx, hy, false);
                }
                if self.frames == WALK_FRAMES {
                    self.frames = 0;
                    self.drift = (-1, 0);
                    self.set_anim(ANIM_GO_EAST);
                    self.step = Step::Right;
                }
            }
            Step::Right => {
                self.scroll.0 += 1;
                self.frames += 1;
                if self.frames & 0xF == 0 {
                    self.counter_lo += 1;
                }
                if (self.frames + 8) & 0xF == 0 {
                    self.make_grass(hx + 8, hy, false);
                }
                if self.frames == WALK_FRAMES {
                    self.frames = 0;
                    self.drift = (0, 0);
                    self.set_anim(ANIM_FACE_EAST);
                    self.step = Step::Battle;
                }
            }
            Step::Left => {
                if self.host_x & 0xF == 0 {
                    self.make_grass(hx - 8, hy, false);
                }
                if self.host_x == START_X {
                    self.frames = 0;
                    self.step = Step::EndCard;
                } else {
                    self.host_x -= 1;
                }
            }
        }
    }

    /// The grass counters are put back when the screen is set up again after a lesson (TeachyTvSetupBg's: 0 and 3, the scroll as at the start).
    pub fn reset_grass_counters(&mut self) {
        self.counter_lo = 0;
        self.counter_hi = 3;
        self.scroll = START_SCROLL;
        self.grass_off = false;
    }

    /// Where the BG's picture (its top left corner) stands on the screen: the scroll taken the other way round.
    pub fn picture_origin(&self) -> (i32, i32) {
        (-self.scroll.0, -self.scroll.1)
    }
}

/// The host sheet frame and flip an animation shows `age` game frames after it started (sAnimTable_Standard: the faces hold one frame, the walks cycle four frames of 8
/// game frames each).
pub fn host_frame(anim: u8, age: u32) -> (u32, bool) {
    let step = |frames: [u32; 4], flip: bool| (frames[(age / 8 % 4) as usize], flip);
    match anim {
        0 => (0, false),
        1 => (1, false),
        2 => (2, false),
        3 => (2, true),
        4 => step([3, 0, 4, 0], false),
        5 => step([5, 1, 6, 1], false),
        6 => step([7, 2, 8, 2], false),
        _ => step([7, 2, 8, 2], true),
    }
}

/// One thing the screen draws, in the 240 x 160 picture's own pixels (its top left corner is `x`, `y`): back to front in the order `Choreo::draws` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// BG3's Route 1 picture.
    Route,
    /// BG2's static: every cell of tile 0x1F flipped as `noise_flips(seed, cell)` says.
    Noise { seed: u32 },
    /// The end card (BG1: over the TV's frame).
    EndCard,
    /// A frame of the host's sheet (16 x 32).
    Host { frame: u32, hflip: bool },
    /// A frame of the grass sheet (16 x 16), only its rows `rows.0` to `rows.1` (the split first frame: its top half behind the host, its bottom half in front).
    Grass { frame: u32, rows: (u32, u32) },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub piece: Piece,
    pub x: i32,
    pub y: i32,
}

impl Choreo {
    /// What the screen shows now behind the TV's frame, back to front: the Route 1 picture where the scroll puts it; the grass sprites' halves that stand behind the host
    /// (the top half of a grass sprite in its first frame); the host (his sprite's centre is at `host_x`, `host_y`: a 16 x 32 picture); the rest of the grass in front of him.
    pub fn draws(&self) -> Vec<Draw> {
        let (ox, oy) = self.picture_origin();
        let mut out = vec![Draw { piece: Piece::Route, x: ox, y: oy }];
        if self.noisy() {
            out.push(Draw { piece: Piece::Noise { seed: self.rng }, x: NOISE_AT.0, y: NOISE_AT.1 });
        }
        let grass = |g: &Grass, rows: (u32, u32)| Draw { piece: Piece::Grass { frame: g.frame() as u32, rows }, x: g.x2 - 8, y: g.y2 - 8 + rows.0 as i32 };
        if !self.grass_off {
            out.extend(self.grass.iter().filter(|g| g.split()).map(|g| grass(g, (0, 8))));
        }
        if self.visible {
            let (frame, hflip) = host_frame(self.anim, self.anim_age);
            out.push(Draw { piece: Piece::Host { frame, hflip }, x: self.host_x - 8, y: self.host_y - 16 });
        }
        if !self.grass_off {
            out.extend(self.grass.iter().map(|g| if g.split() { grass(g, (8, 16)) } else { grass(g, (0, 16)) }));
        }
        if self.step == Step::EndCard {
            out.push(Draw { piece: Piece::EndCard, x: END_CARD_AT.0, y: END_CARD_AT.1 });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pattern that is grass everywhere in rows 0..9 (so every call that is asked makes one) and a plain lawn nowhere else.
    fn all_grass() -> Vec<u8> {
        vec![1; 144]
    }

    fn ticks(c: &mut Choreo, n: u32) {
        for _ in 0..n {
            c.tick();
        }
    }

    fn to_talk(c: &mut Choreo) {
        ticks(c, TITLE_FRAMES + CLEAR_TITLE_FRAMES + WAIT_BEFORE_WALKING_IN + 1 + (TALK_X - START_X) as u32 + 1);
    }

    #[test]
    fn the_host_is_not_there_for_the_titles_first_64_frames_and_then_stands_at_the_left_going_east() {
        let mut c = Choreo::new(all_grass());
        ticks(&mut c, TITLE_FRAMES - 1);
        assert!(!c.visible, "not yet on frame 63");
        c.tick();
        assert!(c.visible && (c.host_x, c.host_y, c.anim) == (START_X, ROW_Y, ANIM_GO_EAST), "{:?}", (c.host_x, c.host_y, c.anim));
    }

    #[test]
    fn he_waits_35_frames_after_the_title_goes_then_walks_one_pixel_a_frame_to_the_talking_place_and_faces_south() {
        let mut c = Choreo::new(all_grass());
        ticks(&mut c, TITLE_FRAMES + CLEAR_TITLE_FRAMES);
        assert_eq!(c.step, Step::WalkIn);
        ticks(&mut c, WAIT_BEFORE_WALKING_IN);
        assert_eq!(c.host_x, START_X, "still at the left after the 35 frames of waiting");
        ticks(&mut c, 1);
        assert_eq!(c.host_x, START_X + 1, "his first step");
        ticks(&mut c, 10);
        assert_eq!(c.host_x, START_X + 11);
        to_talk(&mut c);
        assert_eq!((c.step, c.host_x, c.anim), (Step::Talk, TALK_X, ANIM_FACE_SOUTH));
    }

    #[test]
    fn walking_up_moves_the_picture_one_pixel_a_frame_for_48_frames_then_he_turns_east() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        assert_eq!(c.scroll, START_SCROLL);
        c.walk_into_grass();
        assert_eq!(c.anim, ANIM_GO_NORTH);
        ticks(&mut c, WALK_FRAMES);
        assert_eq!(c.scroll, (-16, 40 - 48), "taken 0x100 a frame from y");
        assert_eq!((c.step, c.anim), (Step::Right, ANIM_GO_EAST));
        ticks(&mut c, WALK_FRAMES);
        assert_eq!(c.scroll, (-16 + 48, 40 - 48), "added 0x100 a frame to x");
        assert_eq!((c.step, c.anim), (Step::Battle, ANIM_FACE_EAST));
        assert_eq!(c.picture_origin(), (-32, 8), "the picture's corner is where the scroll puts it");
    }

    #[test]
    fn grass_is_made_every_16_frames_of_walking_up_and_the_grass_counter_moves_a_row_each_time() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 15);
        assert!(c.grass.is_empty());
        ticks(&mut c, 1);
        assert_eq!(c.grass.len(), 1, "the 16th frame");
        assert_eq!((c.grass[0].x2, c.grass[0].y2), (TALK_X, ROW_Y + 8), "at his feet: y + 8");
        ticks(&mut c, 32);
        assert_eq!(c.counter_hi, 0, "3 less one each 16 frames");
    }

    #[test]
    fn the_pattern_decides_where_grass_is_made_by_the_formula_of_the_c() {
        let mut pattern = vec![0u8; 144];
        // a host at (0x78, 0x38) is asked with x - 0x10 = 104 (column 6) and y = 56 (row 3); the counters start at (0, 3): the cell is (3 + 3) * 16 + 6
        pattern[(3 + 3) * 16 + 6] = 1;
        let c = Choreo::new(pattern);
        assert!(c.needs_grass(TALK_X - 0x10, ROW_Y));
        assert!(!c.needs_grass(TALK_X - 0x10 + 16, ROW_Y), "the next column is bare");
        assert!(!c.needs_grass(-1, ROW_Y), "off the left edge: none");
        assert!(!c.needs_grass(TALK_X - 0x10, -1), "above the top: none");
    }

    #[test]
    fn a_grass_sprite_runs_its_five_frames_ten_game_frames_each_and_goes_when_he_is_16_away() {
        let mut g = Grass { x2: 0, y2: 0, age: 0, seek: false };
        assert_eq!((g.frame(), g.split()), (1, true), "the first frame is the split one");
        g.age = 10;
        assert_eq!((g.frame(), g.split()), (2, false));
        g.age = 49;
        assert_eq!(g.frame(), 0, "its last frame is the standing grass");
        let standing = Grass { x2: 0, y2: 0, age: 0, seek: true };
        assert_eq!(standing.frame(), 0, "the grass made after a battle starts on its last frame");

        let mut c = Choreo::new(all_grass());
        c.host_x = 100;
        c.host_y = 56;
        c.grass.push(Grass { x2: 100, y2: 56, age: 0, seek: false });
        ticks(&mut c, 49);
        assert_eq!(c.grass.len(), 1, "still animating");
        ticks(&mut c, 1);
        assert_eq!(c.grass.len(), 1, "ended but still under him");
        c.host_x = 130;
        c.tick();
        assert!(c.grass.is_empty(), "ended and 30 away: gone");
    }

    #[test]
    fn grass_drifts_with_the_world_while_he_walks_up_and_east() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 16);
        let y0 = c.grass[0].y2;
        ticks(&mut c, 5);
        assert_eq!(c.grass[0].y2, y0 + 5, "down a pixel a frame as he goes up (data[5] = 1)");
        ticks(&mut c, WALK_FRAMES - 21);
        let x0 = c.grass[0].x2;
        ticks(&mut c, 4);
        assert_eq!(c.grass[0].x2, x0 - 4, "left a pixel a frame as he goes east (data[4] = -1)");
    }

    #[test]
    fn after_the_battle_he_stands_at_the_talking_place_with_the_bg_put_back_and_walks_home_to_x_8() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 2 * WALK_FRAMES);
        let scroll = c.scroll;
        c.battle_over();
        assert_eq!((c.host_x, c.host_y, c.anim), (TALK_X, ROW_Y, ANIM_FACE_SOUTH));
        assert_eq!(c.scroll, (scroll.0 + 48, scroll.1 - 48), "ChangeBgX(0x3000, 1) and ChangeBgY(0x3000, 2)");
        assert!(c.grass.iter().any(|g| g.seek), "standing grass under him");
        c.walk_back();
        assert_eq!(c.anim, ANIM_GO_WEST);
        ticks(&mut c, (TALK_X - START_X) as u32 + 1);
        // (this said `Step::End` here: after his walk the end card shows 127 frames first, TTVcmd_RenderAndRemoveBg1EndGraphic)
        assert_eq!((c.step, c.host_x), (Step::EndCard, START_X));
        assert!(c.draws().iter().any(|d| d.piece == Piece::EndCard && (d.x, d.y) == END_CARD_AT), "the end card is drawn at tile (20, 10)");
        ticks(&mut c, END_CARD_FRAMES - 1);
        assert_eq!(c.step, Step::EndCard, "still on frame 126");
        c.tick();
        assert_eq!(c.step, Step::End, "gone on the 127th");
        assert!(!c.draws().iter().any(|d| d.piece == Piece::EndCard));
    }

    #[test]
    fn b_on_the_list_puts_the_host_away_and_the_grass_with_him() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 20);
        c.switch_off();
        c.tick();
        assert!(c.grass.is_empty() && c.grass_off);
        assert_eq!((c.host_x, c.host_y), (0, 0));
    }

    #[test]
    fn the_host_walks_on_four_frames_eight_game_frames_each_and_the_east_ones_are_flipped() {
        assert_eq!((0..4).map(|k| host_frame(ANIM_GO_EAST, k * 8)).collect::<Vec<_>>(), [(7, true), (2, true), (8, true), (2, true)]);
        assert_eq!(host_frame(ANIM_GO_EAST, 32), (7, true), "the cycle goes round");
        assert_eq!((0..4).map(|k| host_frame(ANIM_GO_NORTH, k * 8)).collect::<Vec<_>>(), [(5, false), (1, false), (6, false), (1, false)]);
        assert_eq!(host_frame(ANIM_FACE_SOUTH, 99), (0, false));
        assert_eq!(host_frame(ANIM_FACE_EAST, 0), (2, true), "facing east is the west frame mirrored");
    }

    #[test]
    fn before_the_host_shows_only_the_route_picture_and_the_static_over_it_are_drawn_where_the_scroll_and_bg2_put_them() {
        // (this test said "only the route picture": the static of BG2 is drawn over it while the list is up and the title's first 64 frames)
        let c = Choreo::new(all_grass());
        assert_eq!(c.draws(), vec![Draw { piece: Piece::Route, x: 16, y: -40 }, Draw { piece: Piece::Noise { seed: 0 }, x: 16, y: 8 }]);
    }

    #[test]
    fn the_static_covers_columns_2_to_27_of_rows_1_to_12_and_is_the_games_random_flips() {
        assert_eq!((NOISE_AT, NOISE_COLUMNS, NOISE_ROWS), ((16, 8), 26, 12), "26 x 12 cells from (2, 1) in tiles");
        // Random(): 1103515245 * seed + 24691, the high half
        let mut state = 0;
        assert_eq!(random(&mut state), (24691u32 >> 16));
        assert_eq!(state, 24691);
        assert_eq!(random(&mut state), (24691u32.wrapping_mul(1103515245).wrapping_add(24691)) >> 16);
        // a cell's flips are Random() & 3 of the cell's own call: bit 0 across, bit 1 down
        let mut s = 7;
        let first = random(&mut s) & 3;
        assert_eq!(noise_flips(7, 0), (first & 1 != 0, first & 2 != 0));
        let second = random(&mut s) & 3;
        assert_eq!(noise_flips(7, 1), (second & 1 != 0, second & 2 != 0));
    }

    #[test]
    fn after_a_lessons_last_words_the_static_fills_the_screen_64_frames_then_the_list_comes_back() {
        let seed = |c: &Choreo| c.draws().iter().find_map(|d| if let Piece::Noise { seed } = d.piece { Some(seed) } else { None });
        let mut c = Choreo::settling(all_grass());
        assert!(seed(&c).is_some() && !c.visible, "static from the first frame, no host");
        ticks(&mut c, SETTLE_FRAMES - 1);
        assert_eq!(c.step, Step::Settle, "still waiting on frame 63");
        assert!(seed(&c).is_some());
        c.tick();
        assert_eq!(c.step, Step::Title, "frame 64: the list's own state");
        let before = seed(&c);
        c.noise_tick();
        assert_ne!(seed(&c), before, "and the list's static goes on moving");
    }

    #[test]
    fn the_static_moves_every_frame_of_the_list_and_of_the_titles_first_64_frames_then_the_title_takes_its_place() {
        let mut c = Choreo::new(all_grass());
        let seed = |c: &Choreo| c.draws().iter().find_map(|d| if let Piece::Noise { seed } = d.piece { Some(seed) } else { None });
        let a = seed(&c);
        c.noise_tick();
        let b = seed(&c);
        assert!(a.is_some() && b.is_some() && a != b, "the list's static changes each frame: {a:?} {b:?}");
        assert_eq!(c.step, Step::Title, "the list's frames do not run the title");
        ticks(&mut c, TITLE_FRAMES - 1);
        assert!(seed(&c).is_some(), "still static on frame 63");
        c.tick();
        assert_eq!(c.step, Step::TitleShown);
        assert!(seed(&c).is_none(), "the title is drawn over the cleared static, not the static");
    }

    #[test]
    fn the_host_is_drawn_by_his_centre_a_16_by_32_sprite_and_walks_the_picture_with_the_scroll() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        let d = c.draws();
        assert_eq!(d[1], Draw { piece: Piece::Host { frame: 0, hflip: false }, x: TALK_X - 8, y: ROW_Y - 16 });
        c.walk_into_grass();
        ticks(&mut c, 20);
        let d = c.draws();
        assert_eq!(d[0], Draw { piece: Piece::Route, x: 16, y: -40 + 20 }, "the picture goes down as he walks up");
        let host = d.iter().find(|d| matches!(d.piece, Piece::Host { .. })).unwrap();
        assert_eq!((host.x, host.y), (TALK_X - 8, ROW_Y - 16), "he stays where he is");
        assert_eq!(host.piece, Piece::Host { frame: host_frame(ANIM_GO_NORTH, 20).0, hflip: false }, "his walk north");
    }

    #[test]
    fn a_new_grass_sprite_is_split_round_the_host_its_top_half_behind_him_and_its_bottom_half_in_front() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 16);
        let d = c.draws();
        let at = |p: fn(&Piece) -> bool| d.iter().position(|d| p(&d.piece)).unwrap();
        let host = at(|p| matches!(p, Piece::Host { .. }));
        let top = d.iter().position(|d| matches!(d.piece, Piece::Grass { rows: (0, 8), .. })).unwrap();
        let bottom = d.iter().position(|d| matches!(d.piece, Piece::Grass { rows: (8, 16), .. })).unwrap();
        assert!(top < host && host < bottom, "top {top}, host {host}, bottom {bottom}");
        assert_eq!((d[bottom].x, d[bottom].y), (TALK_X - 8, ROW_Y + 8 - 8 + 8), "the sprite's centre at his feet, its lower half 8 rows down");
        ticks(&mut c, 10);
        let d = c.draws();
        assert!(d.iter().any(|d| matches!(d.piece, Piece::Grass { rows: (0, 16), .. })), "after its first frame the whole sprite is in front");
    }

    #[test]
    fn after_he_is_put_away_nothing_but_the_picture_is_drawn() {
        let mut c = Choreo::new(all_grass());
        to_talk(&mut c);
        c.walk_into_grass();
        ticks(&mut c, 20);
        c.switch_off();
        c.tick();
        let kinds: Vec<_> = c.draws().iter().map(|d| matches!(d.piece, Piece::Route)).collect();
        assert_eq!(kinds.iter().filter(|k| !**k).count(), 1, "only the host's own frame (he stands at 0, 0 on the list again)");
        assert!(!c.draws().iter().any(|d| matches!(d.piece, Piece::Grass { .. })));
    }
}
