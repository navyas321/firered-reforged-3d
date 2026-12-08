//! When a person speaks: the talking move plays while the line they say is being printed, and they stand in their Idle
//! while the line waits for the button and after it (0.10.4).
//!
//! The field's box shows a page whole, so how long FireRed's printer would take for it is worked out here: one letter
//! every MID text-speed frames (a parameter) (new_menu_helpers.c sTextSpeedFrameDelays: SLOW 8, MID 4, FAST 1; MID is the
//! default), at most `MAX_SECS`. A new page starts the move again.

/// FireRed's frames for one letter at each text speed (new_menu_helpers.c sTextSpeedFrameDelays). The game has no
/// text-speed setting for the field's box yet (it shows a page whole): MID, FireRed's default, is used until it has;
/// the speed is a parameter so that the Talk clip stops when the printing would.
pub const SLOW: f32 = 8.;
pub const MID: f32 = 4.;
pub const FAST: f32 = 1.;
/// The longest a page is counted as printing (a page is two lines of the dialogue type).
pub const MAX_SECS: f32 = 4.;

/// Seconds FireRed's printer takes to print `page` at `frames_per_letter`.
pub fn printing_secs(page: &str, frames_per_letter: f32) -> f32 {
    let letters = page.chars().filter(|c| *c != '\n').count() as f32;
    (letters * frames_per_letter.max(0.) / crate::TICK_HZ as f32).min(MAX_SECS)
}

/// The OPTIONS row TEXT SPEED (`Rules::text_speed`): 0 SLOW, 1 MID, 2 FAST, 3 INSTANT. Frames a letter takes at each (FireRed's
/// sTextSpeedFrameDelays; INSTANT prints a page at once).
pub const SPEEDS: [(&str, f32); 4] = [("SLOW", SLOW), ("MID", MID), ("FAST", FAST), ("INSTANT", 0.)];

/// The frames one letter takes at a TEXT SPEED value (a value past the last is INSTANT).
pub fn frames_per_letter(speed: u8) -> f32 {
    SPEEDS[usize::from(speed).min(SPEEDS.len() - 1)].1
}

/// Letters a second at a TEXT SPEED value (the whole page at once when INSTANT: infinite).
pub fn letters_per_sec(speed: u8) -> f32 {
    let frames = frames_per_letter(speed);
    if frames <= 0. { f32::INFINITY } else { crate::TICK_HZ as f32 / frames }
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
/// Whether a box is still printing a line.
pub fn printing() -> bool {
    FIELD_PRINTING.load(std::sync::atomic::Ordering::Relaxed) || BATTLE_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}

/// A page being printed a letter at a time (the field's talk box and the battle's message box): `show` gives what is on the box now. A
/// new page starts again; holding A prints at FAST at least, as FireRed's A or B held does.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    page: String,
    secs: f32,
}

impl Typed {
    /// One frame of `dt` seconds on `page` at TEXT SPEED `speed`; `held`: the confirm button is held.
    pub fn show(&mut self, page: &str, dt: f32, speed: u8, held: bool) -> String {
        if self.page != page {
            self.page = page.to_string();
            self.secs = 0.;
        }
        let rate = letters_per_sec(speed).max(if held { letters_per_sec(2) } else { 0. });
        if rate.is_infinite() {
            return page.to_string();
        }
        self.secs += dt.max(0.) * rate;
        let mut letters = 0.;
        let mut out = String::new();
        for c in page.chars() {
            if c != '\n' {
                letters += 1.;
                if letters > self.secs {
                    break;
                }
            }
            out.push(c);
        }
        out
    }
    /// Whether the whole page is on the box.
    pub fn done(&self, speed: u8) -> bool {
        letters_per_sec(speed).is_infinite() || self.secs >= self.page.chars().filter(|c| *c != '\n').count() as f32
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
        let page = "Hello there!\nWelcome to the world of POKeMON!"; // 44 letters: 176 frames, 2.9 s
        let mut talking = 0.;
        for _ in 0..600 {
            if t.advance(0.01, Some((3, page)), MID) == Some(3) {
                talking += 0.01;
            }
        }
        assert!((talking - 44. * MID / crate::TICK_HZ as f32).abs() < 0.05, "{talking}");
        // The next page starts it again; the box closing ends it at once.
        assert_eq!(t.advance(0.01, Some((3, "Take care.")), MID), Some(3));
        assert_eq!(t.advance(0.01, None, MID), None);
        assert_eq!(t.advance(0.01, Some((0, "A sign says.")), MID), None);
    }

    /// TEXT SPEED: SLOW, MID and FAST print a letter every 8, 4 and 1 frames; INSTANT prints the page at once; holding A prints at FAST.
    #[test]
    fn the_three_text_speeds_print_at_firereds_rates_and_instant_prints_at_once() {
        let tick = crate::TICK_HZ as f32;
        assert!((letters_per_sec(0) - tick / 8.).abs() < 1e-3 && (letters_per_sec(1) - tick / 4.).abs() < 1e-3 && (letters_per_sec(2) - tick).abs() < 1e-3);
        assert!(letters_per_sec(3).is_infinite());
        assert_eq!([speed_label(0), speed_label(1), speed_label(2), speed_label(3)], ["SLOW", "MID", "FAST", "INSTANT"]);
        let page = "Hello there!\nWelcome!";
        // One second at MID shows tick / 4 letters; the line break is no letter.
        let mut t = Typed::default();
        assert_eq!(t.show(page, 0., 1, false), "");
        let mid = t.show(page, 1., 1, false);
        assert_eq!(mid.chars().filter(|c| *c != '\n').count(), (tick / 4.) as usize);
        assert!(!t.done(1));
        // SLOW shows fewer, FAST (and a held A at SLOW) more; INSTANT shows all of it on the first frame.
        let slow = Typed::default().show(page, 1., 0, false);
        assert!(slow.len() < mid.len());
        assert_eq!(Typed::default().show(page, 1., 0, true), Typed::default().show(page, 1., 2, false));
        assert_eq!(Typed::default().show(page, 0., 3, false), page);
        // A new page starts again; a printed one is done.
        assert_eq!(t.show("Next.", 0., 1, false), "");
        let mut f = Typed::default();
        assert_eq!(f.show(page, 2., 2, false), page);
        assert!(f.done(2));
    }

    #[test]
    fn a_very_long_page_and_an_empty_one_are_bounded() {
        assert_eq!(printing_secs(&"x".repeat(5000), SLOW), MAX_SECS);
        assert_eq!(printing_secs("", MID), 0.);
        let mut t = Talk::default();
        assert_eq!(t.advance(0.1, Some((1, "")), MID), None);
    }
}
