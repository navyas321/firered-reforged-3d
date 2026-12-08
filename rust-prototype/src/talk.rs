//! FireRed's text printer and the TEXT SPEED option, for the field's box and the battle's message box; and who is talking: a person's
//! talking move plays while the page they say is printing, and they stand in their Idle while it waits for the button and after it (0.10.4).
//!
//! `Typed` is FireRed's printer (pokefirered src/text_printer.c AddTextPrinter 68-108, RenderFont 145-154; src/text.c RenderText's
//! RENDER_STATE_HANDLE_CHAR 638-668), run one game frame (TICK_HZ) at a time:
//! - The option's value is sTextSpeedFrameDelays (new_menu_helpers.c 27-32: SLOW 8, MID 4, FAST 1), and AddTextPrinter lowers it by one
//!   (text_printer.c 91-94), so the printer's `textSpeed` is 7, 3 or 0.
//! - A letter is printed and `delayCounter = textSpeed`; each later frame lowers the counter, and the next character is read once it is 0.
//!   So a letter takes textSpeed + 1 frames: SLOW 8, MID 4, FAST 1.
//! - A line break sets the counter too and returns RENDER_REPEAT; RenderFont calls RenderText again in the same frame, which starts the
//!   delay at once. So a line break takes `textSpeed` frames: SLOW 7, MID 3, FAST 0.
//! - After the last letter the delay runs out, then the end of the string is read and the printer is done (IsTextPrinterActive false).
//! - A fresh A or B press (JOY_NEW) while the delay runs sets hasPrintBeenSpedUp and clears the counter; from then on a held A or B
//!   (JOY_HELD) clears it every frame. A held button alone, with no fresh press on the page, speeds nothing.
//! - INSTANT (this game's fourth value) is AddTextPrinter's speed 0 (text_printer.c 96-108): the page is all rendered at once.

/// The option values handed to AddTextPrinter (new_menu_helpers.c 27-32, sTextSpeedFrameDelays).
pub const SLOW: u32 = 8;
pub const MID: u32 = 4;
pub const FAST: u32 = 1;

/// The OPTIONS row TEXT SPEED (`Rules::text_speed`): 0 SLOW, 1 MID, 2 FAST, 3 INSTANT, with the value AddTextPrinter is given (None: INSTANT,
/// the page at once).
pub const SPEEDS: [(&str, Option<u32>); 4] = [("SLOW", Some(SLOW)), ("MID", Some(MID)), ("FAST", Some(FAST)), ("INSTANT", None)];
/// OPTIONS_TEXT_SPEED_MID.
pub const MID_SETTING: u8 = 1;

/// GetTextSpeedSetting (new_menu_helpers.c 658-664): a saved value past the last is set back to MID.
pub fn setting(saved: u8) -> u8 {
    if usize::from(saved) < SPEEDS.len() { saved } else { MID_SETTING }
}

/// The row's label for a TEXT SPEED value.
pub fn speed_label(speed: u8) -> &'static str {
    SPEEDS[usize::from(setting(speed))].0
}

/// The printer's `textSpeed` at a TEXT SPEED value: the option's frame delay less one (AddTextPrinter, text_printer.c 91-94); None for INSTANT.
fn printer_speed(speed: u8) -> Option<u32> {
    SPEEDS[usize::from(setting(speed))].1.map(|delay| delay - 1)
}

/// What the boxes are doing now, for the parts that must agree with them: the TEXT SPEED in force (set by the game each frame from the rule),
/// whether the field's box or the battle's is still printing a line, and how far the field's page is printed. A smoke's picture of a box waits
/// for `printing()` to be false (the printer's own done state).
static SPEED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(MID_SETTING);
static FIELD_PRINTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static BATTLE_PRINTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FIELD_SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static FIELD_LETTERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn set_speed(speed: u8) {
    SPEED.store(speed, std::sync::atomic::Ordering::Relaxed);
}
pub fn speed() -> u8 {
    SPEED.load(std::sync::atomic::Ordering::Relaxed)
}
/// The field's box this frame: printing or not, and the letters on it of the page's letters.
pub fn set_field(printing: bool, shown: usize, letters: usize) {
    FIELD_PRINTING.store(printing, std::sync::atomic::Ordering::Relaxed);
    FIELD_SHOWN.store(shown, std::sync::atomic::Ordering::Relaxed);
    FIELD_LETTERS.store(letters, std::sync::atomic::Ordering::Relaxed);
}
/// The battle's message box this frame: printing or not.
pub fn set_battle_printing(now: bool) {
    BATTLE_PRINTING.store(now, std::sync::atomic::Ordering::Relaxed);
}
/// Whether the field's box is still printing a line: a press then only speeds it up (text.c), it never turns the page.
pub fn field_printing() -> bool {
    FIELD_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}
/// The letters on the field's box and the page's letters.
pub fn field_progress() -> (usize, usize) {
    (FIELD_SHOWN.load(std::sync::atomic::Ordering::Relaxed), FIELD_LETTERS.load(std::sync::atomic::Ordering::Relaxed))
}
/// The same for the battle's message box.
pub fn battle_printing() -> bool {
    BATTLE_PRINTING.load(std::sync::atomic::Ordering::Relaxed)
}
/// Whether a box is still printing a line.
pub fn printing() -> bool {
    field_printing() || battle_printing()
}

/// RenderText's answers that matter here (text.h RENDER_PRINT, RENDER_FINISH, RENDER_REPEAT, RENDER_UPDATE).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Render {
    Print,
    Finish,
    Repeat,
    Update,
}

/// The GBA's clock: 2^24 cycles a second, 280896 a frame (lib.rs TICK_HZ is their ratio). Seconds are counted in whole cycles, so a stretch of
/// whole frames' seconds (a frame is 280896 / 2^24 s, exact in binary) runs exactly that many frames.
const CYCLES_PER_SEC: f64 = 16_777_216.;
const CYCLES_PER_FRAME: u64 = 280_896;
/// One game frame in seconds, exact (280896 / 2^24).
pub const FRAME_SECS: f32 = 280_896. / 16_777_216.;

/// A message being printed as FireRed's printer prints it, a page at a time and a game frame at a time.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// Which message and which of its pages: the caller's counts. A new message is a new printer (AddTextPrinter); the next page of the same
    /// message goes on with the same printer after its "\p" (text.c CHAR_PROMPT_CLEAR, RENDER_STATE_CLEAR 863-871: the delay counter and
    /// hasPrintBeenSpedUp are kept); the same page with changed words (the prize counting up) keeps printing where it was.
    message: u64,
    page_no: usize,
    page: Vec<char>,
    /// `printerTemplate.currentChar` within the page: characters read so far.
    read: usize,
    /// `textPrinter->delayCounter`.
    counter: u32,
    /// `subStruct->hasPrintBeenSpedUp`.
    sped_up: bool,
    /// The page's end has been read (its "\p" or the string's end): the page is all on the box.
    done: bool,
    /// GBA cycles not yet run as a frame.
    cycles: u64,
    /// A fresh press that came in a stretch with no whole frame, for the next frame (JOY_NEW lasts one frame).
    pending: bool,
}

impl Typed {
    /// RenderText's RENDER_STATE_HANDLE_CHAR for a printer of `text_speed` (text.c 638-668), the dialogue and battle boxes'
    /// gTextFlags (canABSpeedUpPrint on, autoScroll off).
    fn handle_char(&mut self, text_speed: u32, new_press: bool, held: bool) -> Render {
        if self.done {
            return Render::Finish;
        }
        if held && self.sped_up {
            self.counter = 0;
        }
        if self.counter != 0 && text_speed != 0 {
            self.counter -= 1;
            if new_press {
                self.sped_up = true;
                self.counter = 0;
            }
            return Render::Update;
        }
        self.counter = text_speed;
        match self.page.get(self.read) {
            None => {
                self.done = true;
                Render::Finish
            }
            Some('\n') => {
                self.read += 1;
                Render::Repeat
            }
            Some(_) => {
                self.read += 1;
                Render::Print
            }
        }
    }
    /// One game frame: RenderFont calls RenderText again while it answers RENDER_REPEAT (text_printer.c 145-154).
    fn frame(&mut self, text_speed: u32, new_press: bool, held: bool) {
        while self.handle_char(text_speed, new_press, held) == Render::Repeat {}
    }
    /// Puts page `page_no` of message `message` on the box and runs `frames` game frames of it at TEXT SPEED `speed`. `new_press`: A or B newly
    /// pressed (JOY_NEW, the first of the frames); `held`: held (JOY_HELD). Returns what is on the box now.
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, message: u64, page_no: usize, page: &str, frames: u32, speed: u8, new_press: bool, held: bool) -> String {
        if message != self.message {
            // AddTextPrinter: a new printer; the frame clock goes on.
            *self = Self { message, page_no, cycles: self.cycles, ..Self::default() };
        } else if page_no != self.page_no {
            // RENDER_STATE_CLEAR ends: the box is cleared and RENDER_STATE_HANDLE_CHAR goes on with the counter the "\p" set.
            self.page_no = page_no;
            self.read = 0;
            self.done = false;
        }
        self.page = page.chars().collect();
        self.read = self.read.min(self.page.len());
        match printer_speed(speed) {
            // AddTextPrinter's speed 0: every character rendered at once, and the printer is not left active.
            None => {
                self.read = self.page.len();
                self.done = true;
            }
            Some(text_speed) => {
                self.pending |= new_press;
                for _ in 0..frames {
                    let press = std::mem::take(&mut self.pending);
                    self.frame(text_speed, press, held);
                }
            }
        }
        self.page[..self.read].iter().collect()
    }
    /// The same for `dt` seconds of the game's clock, counted in whole GBA cycles and run as whole frames.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, message: u64, page_no: usize, page: &str, dt: f32, speed: u8, new_press: bool, held: bool) -> String {
        self.cycles += (f64::from(dt) * CYCLES_PER_SEC).round() as u64;
        let frames = self.cycles / CYCLES_PER_FRAME;
        self.cycles %= CYCLES_PER_FRAME;
        self.run(message, page_no, page, frames as u32, speed, new_press, held)
    }
    /// Whether the printer is done with the page (IsTextPrinterActive false).
    pub fn done(&self) -> bool {
        self.done
    }
    /// Letters on the box, and the page's letters (a line break is no letter).
    pub fn progress(&self) -> (usize, usize) {
        let letters = |c: &[char]| c.iter().filter(|c| **c != '\n').count();
        (letters(&self.page[..self.read]), letters(&self.page))
    }
}

/// Who is talking now: the person a script is speaking for (a local id, 0 for none), while the field's box is printing their page.
pub fn talking(spoken_to: Option<u16>, printing: bool) -> Option<u16> {
    spoken_to.filter(|who| *who != 0 && printing)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The printer's frames on a real FireRed page are tested in field_screen.rs (text_tests), through the field's own text decoding.

    /// GetTextSpeedSetting: a value past the last is MID.
    #[test]
    fn a_saved_value_past_the_last_is_mid() {
        assert_eq!((setting(3), setting(4), setting(255)), (3, MID_SETTING, MID_SETTING));
        assert_eq!([speed_label(0), speed_label(1), speed_label(2), speed_label(3), speed_label(9)], ["SLOW", "MID", "FAST", "INSTANT", "MID"]);
    }

    /// An empty page: the end of the string is read on the printer's first frame (RENDER_FINISH).
    #[test]
    fn an_empty_page_ends_on_its_first_frame() {
        let mut t = Typed::default();
        assert!(!t.done());
        assert_eq!(t.run(1, 0, "", 1, MID_SETTING, false, false), "");
        assert!(t.done());
    }

    /// The person spoken to talks while the box prints, and stands once it is printed or when no one is spoken to.
    #[test]
    fn the_person_talks_while_the_box_prints() {
        assert_eq!(talking(Some(3), true), Some(3));
        assert_eq!(talking(Some(3), false), None);
        assert_eq!(talking(Some(0), true), None);
        assert_eq!(talking(None, true), None);
    }
}
