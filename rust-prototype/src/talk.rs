//! When a person speaks: the talking move plays while the line they say is being printed, and they stand in their Idle
//! while the line waits for the button and after it (0.10.4).
//!
//! FireRed's printer (text.c RenderText, RENDER_STATE_HANDLE_CHAR) is ported in `Typed`: a letter prints, then `textSpeed` frames of delay
//! pass, so a letter takes textSpeed + 1 frames (SLOW 9, MID 5, FAST 2); a fresh A or B press while a line prints only speeds it up
//! (`hasPrintBeenSpedUp`), after which holding A or B takes the delay away (a letter every frame).

/// FireRed's text-speed delays, the `textSpeed` the printer is given (new_menu_helpers.c sTextSpeedFrameDelays). A letter takes this + 1 frames.
pub const SLOW: f32 = 8.;
pub const MID: f32 = 4.;
pub const FAST: f32 = 1.;

/// Seconds FireRed's printer takes to print `page` when the delay after a letter is `delay` frames (a letter takes `delay + 1` frames).
pub fn printing_secs(page: &str, delay: f32) -> f32 {
    let letters = page.chars().filter(|c| *c != '\n').count() as f32;
    letters * (delay.max(0.) + 1.) / crate::TICK_HZ as f32
}

/// The OPTIONS row TEXT SPEED (`Rules::text_speed`): 0 SLOW, 1 MID, 2 FAST, 3 INSTANT. Frames a letter takes at each (FireRed's
/// sTextSpeedFrameDelays; INSTANT prints a page at once).
pub const SPEEDS: [(&str, f32); 4] = [("SLOW", SLOW), ("MID", MID), ("FAST", FAST), ("INSTANT", 0.)];

/// The delay after a letter at a TEXT SPEED value (a value past the last is INSTANT: 0, and the page is printed at once).
pub fn frames_per_letter(speed: u8) -> f32 {
    SPEEDS[usize::from(speed).min(SPEEDS.len() - 1)].1
}

/// Whether a TEXT SPEED value prints the page at once (INSTANT).
pub fn instant(speed: u8) -> bool {
    usize::from(speed) >= SPEEDS.len() - 1
}

/// Letters a second at a TEXT SPEED value: a letter takes delay + 1 frames (the whole page at once when INSTANT: infinite).
pub fn letters_per_sec(speed: u8) -> f32 {
    if instant(speed) { f32::INFINITY } else { crate::TICK_HZ as f32 / (frames_per_letter(speed) + 1.) }
}

/// The row's label for a TEXT SPEED value.
pub fn speed_label(speed: u8) -> &'static str {
    SPEEDS[usize::from(speed).min(SPEEDS.len() - 1)].0
}

/// What the boxes are doing now, for the parts that must agree with them: the TEXT SPEED in force (set by the game each frame from the rule), and
/// whether the field's box or the battle's is still printing a line. A smoke's picture of a box waits for `printing()` to be false (the
/// printer's own done state), never for a frame count.
static SPEED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
static FIELD_PRINTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static BATTLE_PRINTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_speed(speed: u8) {
    SPEED.store(speed, std::sync::atomic::Ordering::Relaxed);
}
pub fn speed() -> u8 {
    SPEED.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_printing(field: bool, now: bool) {
    let flag = if field { &FIELD_PRINTING } else { &BATTLE_PRINTING };
    flag.store(now, std::sync::atomic::Ordering::Relaxed);
}
/// Whether the field's box is still printing a line: a press then only speeds it up (text.c), it never turns the page.
pub fn field_printing() -> bool {
    FIELD_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}
/// The same for the battle's message box.
pub fn battle_printing() -> bool {
    BATTLE_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}
/// Whether a box is still printing a line.
pub fn printing() -> bool {
    FIELD_PRINTING.load(std::sync::atomic::Ordering::Relaxed) || BATTLE_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}

/// A page being printed as FireRed's printer prints it (text.c RenderText, RENDER_STATE_HANDLE_CHAR), a frame at a time. A new page starts again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    page: String,
    /// Letters printed so far (a line break is none).
    printed: usize,
    /// `textPrinter->delayCounter`.
    counter: u32,
    /// `subStruct->hasPrintBeenSpedUp`: a fresh A or B press came while this page was printing.
    sped_up: bool,
    /// Seconds not yet run as frames.
    owed: f32,
    /// A press that came between frames, for the next one.
    pending: bool,
}

impl Typed {
    fn letters(&self) -> usize {
        self.page.chars().filter(|c| *c != '\n').count()
    }
    /// One game frame of the printer. `new_press`: A or B newly pressed this frame (JOY_NEW); `held`: held (JOY_HELD).
    fn frame(&mut self, delay: u32, new_press: bool, held: bool) {
        if self.printed >= self.letters() {
            return;
        }
        if held && self.sped_up {
            self.counter = 0;
        }
        if self.counter != 0 && delay != 0 {
            self.counter -= 1;
            // gTextFlags.canABSpeedUpPrint: the dialogue and battle boxes allow it.
            if new_press {
                self.sped_up = true;
                self.counter = 0;
            }
            return;
        }
        self.counter = delay;
        self.printed += 1;
    }
    /// `dt` seconds on `page` at TEXT SPEED `speed`. `new_press`: A or B was newly pressed in this stretch; `held`: held.
    /// Returns what is on the box now.
    pub fn show(&mut self, page: &str, dt: f32, speed: u8, new_press: bool, held: bool) -> String {
        if self.page != page {
            *self = Self { page: page.to_string(), ..Self::default() };
        }
        if instant(speed) {
            self.printed = self.letters();
            return page.to_string();
        }
        let delay = frames_per_letter(speed) as u32;
        self.owed += dt.max(0.) * crate::TICK_HZ as f32;
        self.pending |= new_press;
        while self.owed >= 1. {
            self.owed -= 1.;
            let press = std::mem::take(&mut self.pending);
            self.frame(delay, press, held);
        }
        let mut letters = 0;
        let mut out = String::new();
        for c in page.chars() {
            if c != '\n' {
                letters += 1;
                if letters > self.printed {
                    break;
                }
            }
            out.push(c);
        }
        out
    }
    /// Whether the whole page is on the box (the printer is done).
    pub fn done(&self, speed: u8) -> bool {
        instant(speed) || self.printed >= self.letters()
    }
}

/// Who is talking now, from the page shown to whom (the person a script is speaking for).
#[derive(Clone, Debug, Default)]
pub struct Talk {
    who: u16,
    page: String,
    left: f32,
}

impl Talk {
    /// One frame of `dt` game seconds. `line`: the person spoken to (a local id, 0 for none) and the page on the box, or
    /// None when no line is up. Returns the person whose line is printing, if any.
    pub fn advance(&mut self, dt: f32, line: Option<(u16, &str)>, frames_per_letter: f32) -> Option<u16> {
        match line.filter(|(who, _)| *who != 0) {
            None => {
                *self = Self::default();
                None
            }
            Some((who, page)) => {
                if self.who != who || self.page != page {
                    *self = Self { who, page: page.to_string(), left: printing_secs(page, frames_per_letter) };
                }
                let talking = self.left > 0.;
                self.left = (self.left - dt.max(0.)).max(0.);
                talking.then_some(who)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_talks_for_as_long_as_firereds_printer_takes_then_waits_standing() {
        let mut t = Talk::default();
        let page = "Hello there!\nWelcome to the world of POKeMON!"; // 44 letters: 220 frames at 5 a letter, 3.7 s
        let mut talking = 0.;
        for _ in 0..600 {
            if t.advance(0.01, Some((3, page)), MID) == Some(3) {
                talking += 0.01;
            }
        }
        assert!((talking - 44. * (MID + 1.) / crate::TICK_HZ as f32).abs() < 0.05, "{talking}");
        // The next page starts it again; the box closing ends it at once.
        assert_eq!(t.advance(0.01, Some((3, "Take care.")), MID), Some(3));
        assert_eq!(t.advance(0.01, None, MID), None);
        assert_eq!(t.advance(0.01, Some((0, "A sign says.")), MID), None);
    }

    /// text.c RenderText: a letter, then `textSpeed` frames of delay, so a letter takes 9, 5 and 2 frames at SLOW, MID and FAST; INSTANT prints the page at
    /// once. A fresh press mid-print only speeds it up (a letter a frame while A is then held); holding A on a new page without a fresh press does nothing.
    #[test]
    fn the_printer_is_firereds_a_letter_takes_textspeed_plus_one_frames() {
        let frame = 1. / crate::TICK_HZ as f32 + 1e-4;
        let run = |speed: u8, frames: usize| {
            let mut t = Typed::default();
            let mut out = String::new();
            for _ in 0..frames {
                out = t.show("ABCDEFGHIJ", frame, speed, false, false);
            }
            out.len()
        };
        // Frame 1 prints the first letter; the next one comes `delay + 1` frames after.
        assert_eq!((run(0, 1), run(0, 9), run(0, 10)), (1, 1, 2), "SLOW: 9 frames a letter");
        assert_eq!((run(1, 1), run(1, 5), run(1, 6)), (1, 1, 2), "MID: 5 frames a letter");
        assert_eq!((run(2, 1), run(2, 2), run(2, 3)), (1, 1, 2), "FAST: 2 frames a letter");
        let mut t = Typed::default();
        assert_eq!(t.show("ABC\nDEF", 0., 3, false, false), "ABC\nDEF", "INSTANT: the page at once");
        assert!(t.done(3));
        assert_eq!([speed_label(0), speed_label(1), speed_label(2), speed_label(3)], ["SLOW", "MID", "FAST", "INSTANT"]);
        // A line break is no letter and takes no frame.
        let mut t = Typed::default();
        assert_eq!(t.show("A\nB", frame, 2, false, false), "A\n");
    }

    /// text.c RenderText: only a fresh press (JOY_NEW) while a letter's delay runs sets hasPrintBeenSpedUp; from then on holding A takes the delay away
    /// (a letter every frame) for the rest of that page. Holding A with no fresh press on the page (the press that turned the page) speeds nothing.
    #[test]
    fn a_fresh_press_speeds_the_page_and_a_held_one_alone_does_not() {
        let frame = 1. / crate::TICK_HZ as f32 + 1e-4;
        let page = "ABCDEFGHIJKLMNOP";
        let letters = |t: &mut Typed, press: &[bool], held: bool, speed: u8| {
            let mut out = String::new();
            for p in press {
                out = t.show(page, frame, speed, *p, held);
            }
            out.chars().filter(|c| *c != '\n').count()
        };
        // Held from the first frame with no fresh press: SLOW still takes 9 frames a letter.
        let mut t = Typed::default();
        assert_eq!(letters(&mut t, &[false; 18], true, 0), 2);
        // A fresh press on the second frame, then held: a letter every frame.
        let mut t = Typed::default();
        let mut press = vec![false; 20];
        press[1] = true;
        let n = letters(&mut t, &press[..2], true, 0);
        assert_eq!(n, 1, "the press frame prints no letter itself");
        assert_eq!(letters(&mut t, &[false; 10], true, 0), 11, "then a letter a frame while held");
        // A press that is let go goes back to the setting's pace.
        let mut t = Typed::default();
        assert_eq!(letters(&mut t, &[false, true], false, 0), 1);
        let after = letters(&mut t, &[false; 9], false, 0);
        assert_eq!(after, 2, "a letter is printed after the delay the press cut short");
        // A new page forgets the press.
        assert_eq!(t.show("Next.", 0., 0, false, true), "");
        assert!(!t.done(0));
    }

    #[test]
    fn an_empty_page_prints_in_no_time() {
        assert_eq!(printing_secs("", MID), 0.);
        let mut t = Talk::default();
        assert_eq!(t.advance(0.1, Some((1, "")), MID), None);
    }
}
