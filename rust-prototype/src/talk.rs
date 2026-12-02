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

    #[test]
    fn a_very_long_page_and_an_empty_one_are_bounded() {
        assert_eq!(printing_secs(&"x".repeat(5000), SLOW), MAX_SECS);
        assert_eq!(printing_secs("", MID), 0.);
        let mut t = Talk::default();
        assert_eq!(t.advance(0.1, Some((1, "")), MID), None);
    }
}
