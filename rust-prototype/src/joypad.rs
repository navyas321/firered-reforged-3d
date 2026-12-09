//! The GBA's keys as FireRed reads them once a frame (main.c 284-321, InitKeys and ReadKeys): the keys held, the keys new this frame
//! (JOY_NEW) and the keys new or repeated (JOY_REPT). A set of keys held unchanged repeats after 40 frames and then every 5
//! (gKeyRepeatStartDelay, gKeyRepeatContinueDelay); any change of the set held starts the wait again.

/// include/gba/io_reg.h KEY_* bits.
pub const A_BUTTON: u16 = 0x0001;
pub const B_BUTTON: u16 = 0x0002;
pub const SELECT_BUTTON: u16 = 0x0004;
pub const START_BUTTON: u16 = 0x0008;
pub const DPAD_RIGHT: u16 = 0x0010;
pub const DPAD_LEFT: u16 = 0x0020;
pub const DPAD_UP: u16 = 0x0040;
pub const DPAD_DOWN: u16 = 0x0080;

/// InitKeys (main.c 284-287).
pub const REPEAT_START_DELAY: u16 = 40;
pub const REPEAT_CONTINUE_DELAY: u16 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joypad {
    /// gMain.heldKeys.
    pub held: u16,
    /// gMain.newKeys (JOY_NEW).
    pub new: u16,
    /// gMain.newAndRepeatedKeys (JOY_REPT).
    pub repeated: u16,
    /// gMain.keyRepeatCounter.
    counter: u16,
}

impl Joypad {
    /// A pad whose keys `held` were already down before the screen that reads it began (they are not new to it).
    pub fn holding(held: u16) -> Self {
        Self { held, ..Self::default() }
    }

    /// ReadKeys (main.c 296-321) with `input` the keys down this frame.
    pub fn read(&mut self, input: u16) {
        self.new = input & !self.held;
        self.repeated = self.new;
        if input != 0 && self.held == input {
            self.counter = self.counter.wrapping_sub(1);
            if self.counter == 0 {
                self.repeated = input;
                self.counter = REPEAT_CONTINUE_DELAY;
            }
        } else {
            self.counter = REPEAT_START_DELAY;
        }
        self.held = input;
    }

    /// JOY_NEW(keys).
    pub fn new(&self, keys: u16) -> bool {
        self.new & keys != 0
    }

    /// JOY_REPT(keys).
    pub fn rept(&self, keys: u16) -> bool {
        self.repeated & keys != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key held from the frame it is pressed is new on that frame, repeats on the 40th frame after it and every 5th after that; a second
    /// key pressed while it is held starts the wait again, and a key held before the pad began is never new.
    #[test]
    fn a_held_key_repeats_after_40_frames_then_every_5() {
        let mut pad = Joypad::default();
        let mut repeats = Vec::new();
        for frame in 0..60 {
            pad.read(DPAD_DOWN);
            if pad.rept(DPAD_DOWN) {
                repeats.push(frame);
            }
            assert_eq!(pad.new(DPAD_DOWN), frame == 0);
        }
        assert_eq!(repeats, [0, 40, 45, 50, 55]);
        pad.read(DPAD_DOWN | A_BUTTON);
        assert!(pad.new(A_BUTTON) && !pad.new(DPAD_DOWN) && !pad.rept(DPAD_DOWN));
        let mut next = None;
        for frame in 1..=40 {
            pad.read(DPAD_DOWN | A_BUTTON);
            if pad.rept(DPAD_DOWN) {
                next.get_or_insert(frame);
            }
        }
        assert_eq!(next, Some(40), "the set changed: the wait starts again");
        let mut held = Joypad::holding(A_BUTTON);
        held.read(A_BUTTON);
        assert!(!held.new(A_BUTTON));
    }
}
