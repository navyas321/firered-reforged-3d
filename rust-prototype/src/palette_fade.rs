//! FireRed's normal palette fade (palette.c 151-190 BeginNormalPaletteFade, 393-469 UpdateNormalPaletteFade, 757-777
//! IsSoftwarePaletteFadeFinishing), frame by frame: the background palettes are blended on one call and the sprite palettes on the next,
//! y steps by deltaY (2, plus the size of a negative delay) after each pair, and the fade stays active four more calls after y reaches its
//! target. A screen reads `bg_y` (how far toward the colour its background is, in sixteenths) and waits on `active`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NormalFade {
    delay: u8,
    delay_counter: u8,
    delta_y: u8,
    y: u8,
    target: u8,
    y_dec: bool,
    obj_toggle: bool,
    finishing: bool,
    finishing_counter: u8,
    /// gPaletteFade.active.
    pub active: bool,
    /// The y last blended into the background palettes.
    pub bg_y: u8,
}

impl NormalFade {
    /// A screen held at `y` (BlendPalettes with no fade running).
    pub fn held(y: u8) -> Self {
        Self { y, target: y, bg_y: y, ..Self::default() }
    }

    /// BeginNormalPaletteFade(.., delay, start, target, ..): it runs its first update at once.
    pub fn begin(delay: i8, start: u8, target: u8) -> Self {
        let (delta_y, delay) = if delay < 0 { (2 + delay.unsigned_abs(), 0) } else { (2, delay as u8) };
        let mut f = Self { delay, delay_counter: delay, delta_y, y: start, target, y_dec: start >= target, active: true, bg_y: start, ..Self::default() };
        f.update();
        f
    }

    /// One UpdatePaletteFade of a normal fade.
    pub fn update(&mut self) {
        if !self.active {
            return;
        }
        if self.finishing {
            if self.finishing_counter == 4 {
                self.active = false;
                self.finishing = false;
                self.finishing_counter = 0;
            } else {
                self.finishing_counter += 1;
            }
            return;
        }
        if !self.obj_toggle {
            if self.delay_counter < self.delay {
                self.delay_counter += 1;
                return;
            }
            self.delay_counter = 0;
            self.bg_y = self.y;
        }
        self.obj_toggle = !self.obj_toggle;
        if !self.obj_toggle {
            if self.y == self.target {
                self.finishing = true;
            } else if !self.y_dec {
                self.y = (self.y + self.delta_y).min(self.target);
            } else {
                self.y = self.y.saturating_sub(self.delta_y).max(self.target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From black at delay -1 (deltaY 3): the background is blended at 16, 13, 10, 7, 4, 1, 0 on every second call from the begin, and the
    /// fade is no longer active six calls after the last blend.
    #[test]
    fn a_fade_at_a_negative_delay_steps_by_three() {
        let mut f = NormalFade::begin(-1, 16, 0);
        let mut seen = vec![f.bg_y];
        let mut calls = 0;
        while f.active {
            f.update();
            calls += 1;
            seen.push(f.bg_y);
        }
        seen.dedup();
        assert_eq!(seen, [16, 13, 10, 7, 4, 1, 0]);
        // The begin's own call (call 0) blends 16; calls 2, 4, .., 12 blend 13 to 0; call 13 finds y at its target; call 18 ends the fade.
        assert_eq!(calls, 18);
    }
}
