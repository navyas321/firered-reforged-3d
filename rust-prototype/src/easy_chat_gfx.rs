//! The Easy Chat screen's interface commands (easy_chat_3.c 637-1290, EasyChatInterfaceCommand_Setup and _Run): after each action the
//! screen's task waits in its state 2 until the command it set up is over (easy_chat_2.c 177-186), so the frames a command takes are the
//! frames the player's keys are not read. A command is over by the game's own signals, as FireRed's are: a window's copy reaching VRAM
//! (IsDma3ManagerBusyWithBgCopy), the group window's frame resized step by step (StartWin2FrameAnim, AnimateFrameResize 1714-1760), the
//! word window scrolled (ScheduleBg2VerticalScroll, AnimateBg2VerticalScroll 1883-1915), the MODE window's sprite animation ended and the
//! help window slid in or out 8 pixels a frame (2138-2229, sprite.c BeginAnim and ContinueAnim 905-993).
//!
//! A copy requested in a frame is in VRAM by that frame's VBlank (dma3_manager.c ProcessDma3Requests): the largest one frame asks is the
//! group window's pixels with its tilemap and the frame's tilemap (28 KiB + 2 KiB + 2 KiB, easy_chat_3.c 1541-1558, 1836), under the 40 KiB a
//! VBlank moves (dma3_manager.c 48). The order inside a frame is FireRed's CB2_EasyChatScreen (easy_chat_2.c 120-125): the task (the command
//! runs), then the sprites' animations, then the palette fade; the copies land at the VBlank after.

/// sAnim_ModeWindow_* (easy_chat_3.c 415-441): each frame's duration.
const MODE_HIDDEN: &[u8] = &[0];
const MODE_SHOWN: &[u8] = &[4, 4];
const MODE_TO_HIDDEN: &[u8] = &[4, 0];
const MODE_TRANSITION: &[u8] = &[4];

/// A sprite's frame animation (sprite.c 905-993): BeginAnim on the first AnimateSprites after StartSpriteAnim, then ContinueAnim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Anim {
    durations: &'static [u8],
    beginning: bool,
    index: usize,
    delay: u8,
    ended: bool,
}

impl Anim {
    /// StartSpriteAnim.
    fn start(durations: &'static [u8]) -> Self {
        Self { durations, beginning: true, index: 0, delay: 0, ended: false }
    }

    /// AnimateSprite: BeginAnim, or ContinueAnim (AnimCmd_frame, AnimCmd_end).
    fn animate(&mut self) {
        if self.beginning {
            self.index = 0;
            self.ended = false;
            self.beginning = false;
            self.delay = self.durations[0].saturating_sub(1);
        } else if self.delay > 0 {
            self.delay -= 1;
        } else {
            self.index += 1;
            if self.index >= self.durations.len() {
                self.index -= 1;
                self.ended = true;
            } else {
                self.delay = self.durations[self.index].saturating_sub(1);
            }
        }
    }
}

/// What a command reads of the screen's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursors {
    /// IsEasyChatAlphaMode.
    pub alpha: bool,
    /// GetECSelectGroupRowsAbove.
    pub group_rows_above: i32,
    /// GetECSelectWordRowsAbove.
    pub word_rows_above: i32,
}

/// sEasyChatGraphicsResources: the command running and what its steps wait on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gfx {
    id: u16,
    state: u8,
    frame_anim_idx: i32,
    frame_anim_target: i32,
    frame_anim_delta: i32,
    /// BG2's y (in 1/256 pixels), the row it is scrolled to and the scroll under way.
    bg_y: i32,
    bg2_scroll_row: i32,
    tgt_bg_y: i32,
    delta_bg_y: i32,
    /// The MODE window's sprite and the help window's slide (x2), while they are on screen.
    mode: Option<Anim>,
    help_x2: Option<i32>,
    mode_icon_state: u8,
    /// A copy to VRAM asked this frame, not yet moved (IsDma3ManagerBusyWithBgCopy).
    copying: bool,
}

impl Gfx {
    fn copy(&mut self) {
        self.copying = true;
    }

    fn dma_busy(&self) -> bool {
        self.copying
    }

    /// The help window's slide, while the group window is up: -64 out of sight to 0 in place.
    pub fn help_x2(&self) -> Option<i32> {
        self.help_x2
    }

    /// StartWin2FrameAnim.
    fn start_frame_anim(&mut self, anim: u8) {
        let (from, to) = match anim {
            0 => (0, 10),
            1 => (9, 0),
            2 => (11, 17),
            3 => (17, 0),
            4 => (17, 10),
            5 => (18, 22),
            _ => (22, 18),
        };
        self.frame_anim_idx = from;
        self.frame_anim_target = to;
        self.frame_anim_delta = if from < to { 1 } else { -1 };
    }

    /// AnimateFrameResize: one step of the frame (RedrawFrameByIndex copies the frame's tilemap); true while it has not reached its target.
    fn animate_frame_resize(&mut self) -> bool {
        if self.frame_anim_idx == self.frame_anim_target {
            return false;
        }
        self.frame_anim_idx += self.frame_anim_delta;
        self.copy();
        self.frame_anim_idx != self.frame_anim_target
    }

    /// InitBg2Scroll.
    fn init_bg2_scroll(&mut self) {
        self.bg_y = 0x800;
        self.bg2_scroll_row = 0;
    }

    /// ScheduleBg2VerticalScroll.
    fn schedule_bg2_scroll(&mut self, direction: i32, speed: i32) {
        self.bg2_scroll_row += direction;
        let total = direction * 16;
        let y = self.bg_y + (total << 8);
        if speed != 0 {
            self.tgt_bg_y = y;
            self.delta_bg_y = if total < 0 { -speed * 256 } else { speed * 256 };
        } else {
            self.bg_y = y;
        }
    }

    /// AnimateBg2VerticalScroll.
    fn animate_bg2_scroll(&mut self) -> bool {
        if self.bg_y == self.tgt_bg_y {
            return false;
        }
        self.bg_y += self.delta_bg_y;
        true
    }

    /// PrintECMenuById(0 or 1) for the groups or the letters (PrintECGroupsMenu scrolls BG2 at once to the rows above).
    fn print_group_or_alpha_menu(&mut self, c: Cursors) {
        self.init_bg2_scroll();
        if !c.alpha {
            self.schedule_bg2_scroll(c.group_rows_above, 0);
        }
        self.copy();
    }

    /// CreateSelectGroupHelpSprite.
    fn create_help_sprite(&mut self) {
        self.help_x2 = Some(-64);
        self.mode = Some(Anim::start(MODE_HIDDEN));
        self.mode_icon_state = 0;
    }

    /// AnimateSeletGroupModeAndHelpSpriteEnter.
    fn help_enter(&mut self) -> bool {
        match self.mode_icon_state {
            0 => {
                let x2 = self.help_x2.get_or_insert(-64);
                *x2 += 8;
                if *x2 >= 0 {
                    *x2 = 0;
                    self.mode = Some(Anim::start(MODE_SHOWN));
                    self.mode_icon_state += 1;
                }
                true
            }
            1 => {
                if self.mode.is_some_and(|m| m.ended) {
                    self.mode_icon_state = 2;
                    return false;
                }
                true
            }
            _ => false,
        }
    }

    /// StartModeIconHidingAnimation.
    fn start_hiding(&mut self) {
        self.mode_icon_state = 0;
        self.mode = Some(Anim::start(MODE_TO_HIDDEN));
    }

    /// RunModeIconHidingAnimation.
    fn run_hiding(&mut self) -> bool {
        match self.mode_icon_state {
            0 => {
                if self.mode.is_some_and(|m| m.ended) {
                    self.mode_icon_state = 1;
                }
                true
            }
            1 => {
                let x2 = self.help_x2.get_or_insert(0);
                *x2 -= 8;
                if *x2 <= -64 {
                    self.mode = None;
                    self.help_x2 = None;
                    self.mode_icon_state += 1;
                    return false;
                }
                true
            }
            _ => false,
        }
    }

    fn mode_ended(&self) -> bool {
        self.mode.is_some_and(|m| m.ended)
    }

    /// EasyChatInterfaceCommand_Setup: the command `id` starts and runs its first step at once.
    pub fn setup(&mut self, id: u16, c: Cursors) {
        self.id = id;
        self.state = 0;
        self.run(c);
    }

    /// EasyChatInterfaceCommand_Run: one step of the command; true while it is not over.
    pub fn run(&mut self, c: Cursors) -> bool {
        match self.id {
            // Cmd_01: the fields printed again (DeleteSelectedWord).
            1 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => self.dma_busy(),
                _ => true,
            },
            // Cmd_02, Cmd_03, Cmd_14, Cmd_17: a cursor moved.
            2 | 3 | 14 | 17 => false,
            // Cmd_04, Cmd_05, Cmd_06: a question's text in the instruction window and its YES/NO window.
            4..=6 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => self.dma_busy(),
                _ => true,
            },
            // Cmd_07: the instructions back.
            7 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => self.dma_busy(),
                _ => true,
            },
            // Cmd_08: the instructions back and the fields printed again (DELETE ALL answered YES).
            8 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    self.dma_busy()
                }
                1 => self.dma_busy(),
                _ => true,
            },
            // Cmd_09: the group window opens.
            9 => match self.state {
                0 => {
                    self.print_group_or_alpha_menu(c);
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.dma_busy() {
                        self.start_frame_anim(0);
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.dma_busy() && !self.animate_frame_resize() {
                        self.state = 3;
                    }
                    true
                }
                3 => {
                    if !self.dma_busy() {
                        self.create_help_sprite();
                        self.state = 4;
                    }
                    true
                }
                4 => {
                    if !self.help_enter() {
                        self.state = 5;
                        return false;
                    }
                    true
                }
                _ => false,
            },
            // Cmd_10: the group window closes.
            10 => {
                if self.state == 0 {
                    self.start_hiding();
                    self.state = 1;
                    return true;
                }
                if self.state == 1 {
                    if self.run_hiding() {
                        return true;
                    }
                    self.start_frame_anim(1);
                    self.state = 2;
                }
                match self.state {
                    2 => {
                        if !self.animate_frame_resize() {
                            self.state = 3;
                        }
                        true
                    }
                    3 => {
                        if !self.dma_busy() {
                            self.state = 4;
                        }
                        true
                    }
                    4 => false,
                    _ => true,
                }
            }
            // Cmd_11: the group window becomes the word window.
            11 => match self.state {
                0 => {
                    self.start_hiding();
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.run_hiding() {
                        self.copy();
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.dma_busy() {
                        self.start_frame_anim(2);
                        self.state = 3;
                    }
                    true
                }
                3 => {
                    if !self.animate_frame_resize() {
                        self.init_bg2_scroll();
                        self.copy();
                        self.state = 4;
                    }
                    true
                }
                4 => {
                    if !self.dma_busy() {
                        self.state = 5;
                        return false;
                    }
                    true
                }
                5 => false,
                _ => true,
            },
            // Cmd_12: a word was put in its place: the word window closes.
            12 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => {
                    self.copy();
                    self.state = 2;
                    true
                }
                2 => {
                    if !self.dma_busy() {
                        self.start_frame_anim(3);
                        self.state = 3;
                    }
                    true
                }
                3 => {
                    if !self.animate_frame_resize() {
                        self.state = 4;
                    }
                    true
                }
                4 => {
                    if !self.dma_busy() {
                        self.state = 5;
                        return false;
                    }
                    true
                }
                5 => false,
                _ => true,
            },
            // Cmd_13: back from the words to the groups.
            13 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.dma_busy() {
                        self.start_frame_anim(4);
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.animate_frame_resize() {
                        self.print_group_or_alpha_menu(c);
                        self.state = 3;
                    }
                    true
                }
                3 => {
                    if !self.dma_busy() {
                        self.create_help_sprite();
                        self.state = 4;
                    }
                    true
                }
                4 => {
                    if !self.help_enter() {
                        self.state = 5;
                        return false;
                    }
                    true
                }
                _ => true,
            },
            // Cmd_15: the group grid scrolls a row down.
            15 => {
                if self.state == 0 {
                    self.schedule_bg2_scroll(1, 2);
                    self.state = 1;
                }
                self.animate_bg2_scroll()
            }
            // Cmd_16: a row up.
            16 => {
                if self.state == 0 {
                    self.schedule_bg2_scroll(-1, 2);
                    self.state = 1;
                }
                match self.state {
                    1 => {
                        if !self.animate_bg2_scroll() {
                            self.state = 2;
                            return false;
                        }
                        true
                    }
                    _ => false,
                }
            }
            // Cmd_18, Cmd_19: the word list scrolls a row up or down (the new row printed first).
            18 | 19 => match self.state {
                0 => {
                    self.copy();
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.dma_busy() {
                        self.schedule_bg2_scroll(if self.id == 19 { 1 } else { -1 }, 2);
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.animate_bg2_scroll() {
                        self.state = 3;
                        return false;
                    }
                    true
                }
                _ => false,
            },
            // Cmd_20, Cmd_21: a page up or down (UpdateWin2PrintWordsScrollPage*: the rows printed when there are any to print).
            20 | 21 => match self.state {
                0 => {
                    let prints = if self.id == 20 { c.word_rows_above < self.bg2_scroll_row } else { true };
                    if prints {
                        self.copy();
                    }
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.dma_busy() {
                        let direction = c.word_rows_above - self.bg2_scroll_row;
                        self.schedule_bg2_scroll(direction, 4);
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.animate_bg2_scroll() {
                        self.state = 3;
                        return false;
                    }
                    true
                }
                _ => false,
            },
            // Cmd_22: GROUP and ABC change places.
            22 => match self.state {
                0 => {
                    self.mode = Some(Anim::start(MODE_TRANSITION));
                    self.start_frame_anim(5);
                    self.state = 1;
                    true
                }
                1 => {
                    if !self.animate_frame_resize() && self.mode_ended() {
                        self.print_group_or_alpha_menu(c);
                        self.state = 2;
                    }
                    true
                }
                2 => {
                    if !self.dma_busy() {
                        self.start_frame_anim(6);
                        self.mode = Some(Anim::start(MODE_SHOWN));
                        self.state = 3;
                    }
                    true
                }
                3 => {
                    if !self.animate_frame_resize() && self.mode_ended() {
                        self.state = 4;
                        return false;
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// AnimateSprites, after the task in the frame.
    pub fn animate_sprites(&mut self) {
        if let Some(m) = self.mode.as_mut() {
            m.animate();
        }
    }

    /// The VBlank: the copies asked this frame are in VRAM.
    pub fn vblank(&mut self) {
        self.copying = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frames from the press (frame 0: the task's state 1 sets the command up and runs its first step) until the task's state 2 finds
    /// it over; the keys are read again on the frame after that one.
    fn frames(id: u16, c: Cursors, gfx: &mut Gfx) -> u32 {
        gfx.setup(id, c);
        gfx.animate_sprites();
        gfx.vblank();
        let mut frame = 0;
        loop {
            frame += 1;
            let busy = gfx.run(c);
            gfx.animate_sprites();
            gfx.vblank();
            if !busy {
                return frame;
            }
            assert!(frame < 1000, "command {id} never ends");
        }
    }

    /// The commands' lengths, step by step from easy_chat_3.c: a cursor move is over on the next frame; a question's window is in VRAM the
    /// frame after; the group window prints (1 frame), resizes its frame 0 to 10 (10 frames, the last finding the target), waits for the copy,
    /// slides the help window in 8 frames and waits for the MODE sprite's two 4-frame frames to end; a word-list row scroll prints, waits a frame
    /// and scrolls 16 pixels 2 a frame.
    #[test]
    fn each_command_takes_firereds_frames() {
        let c = Cursors::default();
        let mut gfx = Gfx::default();
        assert_eq!(frames(14, c, &mut gfx), 1);
        assert_eq!(frames(5, c, &mut gfx), 1, "the question's window was copied at the press's VBlank");
        // Cmd_09: frame 1 state 1 starts the resize; frames 2..11 resize (the 10th step reaches 10); frame 12 makes the help sprite; frames
        // 13..20 slide it (x2 -56 .. 0, the 8th starts the MODE animation); the animation begins on frame 20's sprites and ends on frame 28's;
        // frame 29 sees it ended.
        assert_eq!(frames(9, c, &mut gfx), 29);
        assert_eq!(gfx.help_x2(), Some(0));
        // Cmd_11 from the group window: the MODE sprite's ToHidden (4 + 0) ends on frame 5's sprites, frame 6 sees it; frames 7..14 slide the help
        // window out; the window is cleared, the frame resizes 11 to 17, the word list is printed and its copy waited for.
        let to_words = frames(11, c, &mut gfx);
        assert_eq!(gfx.help_x2(), None);
        assert_eq!(to_words, 6 + 8 + 1 + 6 + 1);
        assert_eq!(frames(19, Cursors { word_rows_above: 1, ..c }, &mut gfx), 1 + 8 + 1);
    }
}
