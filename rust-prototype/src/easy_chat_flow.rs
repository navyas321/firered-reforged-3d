//! The Easy Chat screen (easy_chat_2.c, easy_chat.c): `special ShowEasyChatScreen`, as FireRed has it, for the two phrases the story asks of the
//! player: the PROFILE the Mystery Event Club's woman in the Pewter Center wants and the QUESTIONNAIRE of the Viridian Mart (four words each,
//! both kept in the save and shown again on the next visit). It is FireRed's state machine and cursor moves, read from easy_chat_2.c:
//!
//! * the FIELDS (state 0): the four places in 2 columns by 2 rows, D-pad moves with wrap, A opens the groups, B asks "Quit editing?", START asks
//!   "(the phrase) is as shown. Okay?"; DOWN from the bottom row goes to the FOOTER (state 1): DELETE ALL, CANCEL, OK;
//! * the GROUPS (state 2): the groups in a grid of 2 columns, four rows at a time (the rows above scroll), and the blue box on the left with its
//!   three buttons, MODE (GROUP or ABC), DELETE (the place's word) and CANCEL; SELECT also changes the mode. In ABC mode the grid is the letters
//!   (sAlphabetLayout, six or seven to a row and OTHERS);
//! * the WORDS (state 3): the words of the group (or of the letter) in 2 columns, four rows at a time; A puts the word in the place, B goes back,
//!   START pages up and SELECT pages down by four rows.
//!
//! What it leaves for the script (easy_chat_2.c 683-710, 187-197): VAR_RESULT is 0 after CANCEL and, after OK, whether the phrase changed;
//! VAR_0x8004 is 0 when the four words are the story's passphrase ("MYSTERY EVENT IS EXCITING" for the profile, "LINK TOGETHER WITH ALL"
//! for the questionnaire, whichever way the screen was left) and 1 when they are not; the profile's flag is set. The three questions (quit, delete
//! all, OK) are the screen's own YES/NO menu, the question in its instruction window.
//!
//! It runs a frame at a time as Task_RunEasyChat does (easy_chat_2.c 155-200): a fade in from black, one action a frame from the keys as
//! ReadKeys gives them (`joypad.rs`: JOY_NEW, and JOY_REPT on the two lists only), SE_SELECT for each, the frames each interface command takes
//! (`easy_chat_gfx.rs`) with no key read meanwhile, and a fade out to black before the screen is left.
//!
//! The groups offered are FireRed's (easy_chat.c PopulateECGroups): POKéMON once any is seen, the sixteen word groups from TRAINER to
//! ADJECTIVES, EVENTS and both MOVE groups once the game is cleared, POKéMON2 with the National POKeDEX. A POKéMON word is listed only if
//! its Pokemon has been seen. Where it differs from FireRed, said plainly: the "enter a phrase" line is the game's own English.
use crate::core::{Data, State};
use crate::easy_chat::{EasyChat, EMPTY};
use crate::easy_chat_gfx::{Cursors, Gfx};
use crate::joypad::{Joypad, A_BUTTON, B_BUTTON, DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT, DPAD_UP, SELECT_BUTTON, START_BUTTON};
use crate::palette_fade::NormalFade;

/// include/constants/easy_chat.h EASY_CHAT_TYPE_*.
pub const TYPE_PROFILE: u16 = 0;
/// EASY_CHAT_TYPE_MAIL: the nine words of a MAIL (2 columns by 5 rows, the tenth place is not there), written into `State::mails`.
pub const TYPE_MAIL: u16 = 4;
pub const TYPE_QUESTIONNAIRE: u16 = 14;


/// include/constants/flags.h FLAG_SYS_SET_TRAINER_CARD_PROFILE (SYS_FLAGS + 0x2D), FLAG_SYS_GAME_CLEAR (+ 0x2C), FLAG_SYS_NATIONAL_DEX (+ 0x40).
pub const FLAG_PROFILE_SET: u16 = 0x82d;
const FLAG_GAME_CLEAR: u16 = 0x82c;
const FLAG_NATIONAL_DEX: u16 = 0x840;

/// easy_chat.c sEasyChatGroups numbers.
const GROUP_POKEMON_2: u16 = 0;
const GROUP_POKEMON: u16 = 0x15;
const FIRST_PLAIN: u16 = 1;
const LAST_ALWAYS: u16 = 0x10;
const GROUP_EVENTS: u16 = 0x11;
const GROUP_MOVE_1: u16 = 0x12;
const GROUP_MOVE_2: u16 = 0x13;

/// SE_SELECT (include/constants/songs.h): every action of the screen (Task_RunEasyChat, easy_chat_2.c 178) and the yes/no menu's own
/// A and cursor moves (menu.c 373-394 Menu_ProcessInputNoWrapAround).
pub const SE_SELECT: &str = "SE_SELECT";

/// Task_RunEasyChat's states (easy_chat_2.c 155-200), with the frame of Task_InitEasyChat before them and the screen left after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// Task_InitEasyChat: the screen is built in one frame (no link: its while loop runs every step), the palettes still black.
    Init,
    /// State 0: BlendPalettes to black and BeginNormalPaletteFade(-1, 16 -> 0).
    Begin,
    /// State 1: the keys are read (during the fade-in too: the state does not wait for it).
    Input,
    /// State 2: the interface command of the last action runs until it is over (EasyChatInterfaceCommand_Run).
    Command,
    /// State 3: the fade to black (-1, 0 -> 16) runs; the screen is left once it is no longer active.
    FadeOut,
    Done,
}

/// easy_chat_2.c's states: 0 FIELDS, 1 FOOTER, 2 GROUPS, 3 WORDS, and the three yes/no questions (4 quit, 5 delete all, 6 OK).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Field,
    Footer,
    Group,
    Word,
    Quit,
    DeleteAll,
    Confirm,
}

/// sAlphabetLayout (easy_chat_2.c 1120-1125): the letters (1 to 26 are A to Z, 0 the others) of each row of the ABC grid. Row 0 ends with
/// OTHERS; row 1 has six letters only (GetMaxGroupCursorXinAlphaMode: its last column is 5), its seventh cell is nothing.
pub const ALPHABET: [[u8; 7]; 4] = [[1, 2, 3, 4, 5, 6, 0], [7, 8, 9, 10, 11, 12, 0], [13, 14, 15, 16, 17, 18, 19], [20, 21, 22, 23, 24, 25, 26]];

#[derive(Clone, Debug)]
pub struct Flow {
    pub kind: u16,
    /// The slot of `State::mails` a MAIL screen writes (gSaveBlock1Ptr->mail[VAR_0x8005].words); None for every other screen.
    pub mail_slot: Option<usize>,
    pub table: EasyChat,
    /// The words in the places (ecWordBuffer, EMPTY for none) and the words the screen opened with (the save's, `words`).
    pub words: Vec<u16>,
    pub opened_with: Vec<u16>,
    pub run: Run,
    pub phase: Phase,
    /// The state a question goes back to when it is answered NO (stateBackup).
    back: Phase,
    /// The cursor of the fields and the footer: column and row (the footer is the row after the last).
    pub col: i32,
    pub row: i32,
    columns: i32,
    rows: i32,
    /// The numbers of the groups offered, in the order the screen lists them.
    pub groups: Vec<u16>,
    /// ABC mode.
    pub alpha: bool,
    /// The group grid's cursor: x (-1 in the blue box), y on the screen and the rows scrolled above.
    pub gx: i32,
    pub gy: i32,
    pub g_above: i32,
    /// The word list's cursor and the words it lists (values), as the group or the letter lists them.
    pub wx: i32,
    pub wy: i32,
    pub w_above: i32,
    pub list: Vec<u16>,
    /// The yes/no menu's cursor (0 YES, 1 NO) while a question is asked.
    pub yes_no: u8,
    /// The screen's fade (palette.c) and its interface commands (easy_chat_3.c).
    pub fade: NormalFade,
    pub gfx: Gfx,
    /// The words that make the story's passphrase for this screen.
    passphrase: Vec<u16>,
    /// What the screen leaves in VAR_RESULT, and whether the words were committed (OK answered YES).
    pub result: u16,
    pub committed: bool,
}

/// Everything the part that draws the screen needs (the cursors are FireRed's own numbers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub phase: Phase,
    pub title: String,
    /// Window 1's two lines: the instructions, or the question while one is asked (PrintECInterfaceTextById, easy_chat_3.c 1373-1401).
    pub instructions: [String; 2],
    /// The YES/NO menu's cursor while it is on the screen (CreateYesNoMenu; cleared on a choice, Menu_ProcessInputNoWrapClearOnChoose).
    pub yes_no: Option<u8>,
    /// How far toward black the screen is, in sixteenths (the fade's background y).
    pub black: u8,
    /// The places' texts ("" for an empty one) and their grid.
    pub places: Vec<String>,
    pub columns: usize,
    pub rows: usize,
    /// The fields' and the footer's cursor.
    pub col: i32,
    pub row: i32,
    pub alpha: bool,
    /// The group grid: its cells' texts in order (two to a row; in ABC mode the letters as a grid of seven), the cursor and the rows scrolled.
    pub cells: Vec<String>,
    pub gx: i32,
    pub gy: i32,
    pub g_above: i32,
    /// The word list and its cursor.
    pub words: Vec<String>,
    pub wx: i32,
    pub wy: i32,
    pub w_above: i32,
    /// The scroll arrows (ShouldDrawECUpArrow, ShouldDrawECDownArrow).
    pub up_arrow: bool,
    pub down_arrow: bool,
    /// The help window's slide (x2 from -64 to 0) while the group window is up.
    pub help_x2: Option<i32>,
}

/// The default profile words (easy_chat.c sDefaultProfileWords): I AM A POKéMON FRIEND.
pub fn default_profile(table: &EasyChat) -> Vec<u16> {
    ["EC_WORD_I_AM", "EC_WORD_A", "EC_WORD_POKEMON", "EC_WORD_FRIEND"].iter().map(|n| table.value(n)).collect()
}

/// The profile the game keeps (gSaveBlock1Ptr->easyChatProfile, four words), or FireRed's default before one is made (none saved); a
/// saved profile of another length is a fault of the save, named.
pub fn saved_profile(state: &State, table: &EasyChat) -> Vec<u16> {
    match state.easy_chat_profile.len() {
        4 => state.easy_chat_profile.clone(),
        0 => default_profile(table),
        n => panic!("the saved Easy Chat profile has {n} words; FireRed keeps 4"),
    }
}

impl Flow {
    /// The screen for `kind` (the script's VAR_0x8004), opened on the save's words: the profile's (its default words while none was made),
    /// the questionnaire's (four empty places while none was given, InitQuestionnaireWords).
    pub fn new(kind: u16, data: &Data, state: &State) -> Option<Self> {
        let table = EasyChat::source();
        let (words, passphrase) = match kind {
            TYPE_PROFILE => {
                let saved = saved_profile(state, &table);
                (saved, ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| table.value(n)).collect())
            }
            TYPE_QUESTIONNAIRE => {
                // mysteryGift.questionnaireWords: four words, all EC_EMPTY_WORD before the questionnaire is first answered.
                let saved = match state.easy_chat_questionnaire.len() {
                    4 => state.easy_chat_questionnaire.clone(),
                    0 => vec![EMPTY; 4],
                    n => panic!("the saved questionnaire has {n} words; FireRed keeps 4"),
                };
                (saved, ["EC_WORD_LINK", "EC_WORD_TOGETHER", "EC_WORD_WITH", "EC_WORD_ALL"].iter().map(|n| table.value(n)).collect())
            }
            _ => return None,
        };
        Some(Self::build(kind, table, words, passphrase, 2, 2, None, data, state))
    }

    /// The MAIL screen (EASY_CHAT_TYPE_MAIL, easy_chat_2.c 351): nine places in 2 columns by 5 rows, opened on the words of the mail in
    /// `slot` of `State::mails` (empty ones for a mail just given), with no title and its own questions (Stop giving the POKéMON MAIL?).
    pub fn new_mail(data: &Data, state: &State, slot: usize) -> Self {
        let table = EasyChat::source();
        let words = crate::mail::at(state, slot).words.to_vec();
        Self::build(TYPE_MAIL, table, words, Vec::new(), 2, 5, Some(slot), data, state)
    }

    #[allow(clippy::too_many_arguments)]
    fn build(kind: u16, table: EasyChat, words: Vec<u16>, passphrase: Vec<u16>, columns: i32, rows: i32, mail_slot: Option<usize>, data: &Data, state: &State) -> Self {
        let _ = data;
        let mut flow = Self {
            kind,
            mail_slot,
            table,
            opened_with: words.clone(),
            words,
            run: Run::Init,
            phase: Phase::Field,
            back: Phase::Field,
            col: 0,
            row: 0,
            columns,
            rows,
            groups: Vec::new(),
            alpha: false,
            gx: 0,
            gy: 0,
            g_above: 0,
            wx: 0,
            wy: 0,
            w_above: 0,
            list: Vec::new(),
            yes_no: 0,
            fade: NormalFade::held(16),
            gfx: Gfx::default(),
            passphrase,
            result: 0,
            committed: false,
        };
        flow.groups = flow.offered(state);
        flow
    }

    pub fn done(&self) -> bool {
        self.run == Run::Done
    }

    /// One frame of the screen (CB2_EasyChatScreen, easy_chat_2.c 119-125): the task, the sprites' animations, the palette fade, then the
    /// VBlank. `pad` holds this frame's keys (ReadKeys has run). The sounds played this frame are returned.
    pub fn frame(&mut self, pad: &Joypad, data: &Data, state: &mut State) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        match self.run {
            Run::Init => self.run = Run::Begin,
            Run::Begin => {
                self.fade = NormalFade::begin(-1, 16, 0);
                self.run = Run::Input;
            }
            Run::Input => {
                let action = self.handle_joypad(pad, data, state, &mut sounds);
                if action == 23 {
                    self.fade = NormalFade::begin(-1, 0, 16);
                    self.run = Run::FadeOut;
                } else if action != 0 {
                    sounds.push(SE_SELECT);
                    self.gfx.setup(action, self.cursors());
                    self.run = Run::Command;
                }
            }
            Run::Command => {
                if !self.gfx.run(self.cursors()) {
                    self.run = Run::Input;
                }
            }
            Run::FadeOut => {
                if !self.fade.active {
                    self.run = Run::Done;
                }
            }
            Run::Done => return sounds,
        }
        self.gfx.animate_sprites();
        self.fade.update();
        self.gfx.vblank();
        sounds
    }

    fn cursors(&self) -> Cursors {
        Cursors { alpha: self.alpha, group_rows_above: self.g_above, word_rows_above: self.w_above }
    }

    /// Whether the POKeMON a word names is seen (a word that names none: false); a name the game's data lacks stops by name.
    fn seen(&self, data: &Data, state: &State, mon: &Option<String>) -> bool {
        mon.as_ref().is_some_and(|m| {
            let id = data.ids.get(m).unwrap_or_else(|| panic!("Easy Chat POKeMON word {m}: no species of that name in the game's data"));
            state.pokedex.seen(*id)
        })
    }

    /// The groups the screen offers (easy_chat.c PopulateECGroups 500-519): POKeMON once any species is seen
    /// (GetNationalPokedexCount(FLAG_GET_SEEN), pokedex.c 29-49, over the National POKeDEX).
    fn offered(&self, state: &State) -> Vec<u16> {
        let mut groups = Vec::new();
        if state.pokedex.count(false, true) > 0 {
            groups.push(GROUP_POKEMON);
        }
        groups.extend(FIRST_PLAIN..=LAST_ALWAYS);
        if state.events.flag_get(FLAG_GAME_CLEAR) {
            groups.extend([GROUP_EVENTS, GROUP_MOVE_1, GROUP_MOVE_2]);
        }
        if state.events.flag_get(FLAG_NATIONAL_DEX) {
            groups.push(GROUP_POKEMON_2);
        }
        groups
    }

    /// The words of a group as the screen lists them (easy_chat.c UnlockedECMonOrMove): a POKéMON must have been seen (POKéMON2 only for
    /// DEOXYS), a word of any other group is listed.
    pub fn listed(&self, group: u16, data: &Data, state: &State) -> Vec<(u16, String)> {
        let g = self.table.groups.get(&group.to_string()).unwrap_or_else(|| panic!("Easy Chat group {group} is not in the imported table (data/easy_chat.json)"));
        g.words
            .iter()
            .filter(|w| match group {
                GROUP_POKEMON => self.seen(data, state, &w.mon),
                GROUP_POKEMON_2 => w.mon.as_deref() != Some("SPECIES_DEOXYS") || self.seen(data, state, &w.mon),
                _ => true,
            })
            .map(|w| (w.value, w.text.clone()))
            .collect()
    }

    /// The words of a letter in ABC mode (easy_chat.c PopulateAlphabeticalGroups): each line of the letter's list is shown once, as the first
    /// of its words (IsWordUnlocked) that the player may use: its group offered and the word listed there.
    pub fn listed_by_letter(&self, letter: usize, data: &Data, state: &State) -> Vec<u16> {
        let lines = self.table.by_letter.get(letter).unwrap_or_else(|| panic!("Easy Chat ABC list {letter} is not in the imported table (data/easy_chat.json)"));
        lines
            .iter()
            .filter_map(|line| {
                line.iter().copied().find(|v| {
                    let group = v >> 9;
                    self.groups.contains(&group) && self.listed(group, data, state).iter().any(|(value, _)| value == v)
                })
            })
            .collect()
    }

    fn instructions(&self) -> [String; 2] {
        match self.kind {
            TYPE_MAIL => ["Combine nine words or phrases".into(), "and make a message.".into()],
            TYPE_PROFILE => ["Combine four words or phrases".into(), "and make your profile.".into()],
            _ => ["Combine four words or phrases".into(), "and fill out the questionnaire.".into()],
        }
    }

    /// The question's two lines (GetEasyChatConfirmCancelText, GetEasyChatConfirmDeletionText, GetEasyChatConfirmText: strings.c 697-719).
    fn question(&self) -> Option<[String; 2]> {
        match self.phase {
            Phase::Quit if self.kind == TYPE_MAIL => Some([crate::mail::STOP_GIVING_LINE.into(), String::new()]),
            Phase::Quit => Some(["Quit editing?".into(), String::new()]),
            Phase::DeleteAll => Some(["All the text being edited will".into(), "be deleted. Is that okay?".into()]),
            Phase::Confirm => Some([
                match self.kind {
                    TYPE_PROFILE => "Your profile",
                    TYPE_MAIL => "The MAIL message",
                    _ => "The answer",
                }
                .into(),
                "is as shown. Okay?".into(),
            ]),
            _ => None,
        }
    }

    #[cfg(test)]
    fn phrase(&self) -> String {
        self.table.phrase(&self.words, 2, 2)
    }

    fn group_count(&self) -> i32 {
        self.groups.len() as i32
    }

    fn group_rows(&self) -> i32 {
        (self.group_count() - 1) / 2 + 1
    }

    fn selected_group_index(&self) -> i32 {
        2 * (self.gy + self.g_above) + self.gx
    }

    /// GetMaxGroupCursorXinAlphaMode: the last column of a row of the ABC grid.
    fn max_alpha_x(row: i32) -> i32 {
        if row == 1 {
            5
        } else {
            6
        }
    }

    fn group_x_too_far_right(&self) -> bool {
        if !self.alpha {
            self.selected_group_index() >= self.group_count()
        } else {
            self.gx > Self::max_alpha_x(self.gy)
        }
    }

    fn move_group_x_to_max_col(&mut self) {
        while self.group_x_too_far_right() {
            if self.gx > 0 {
                self.gx -= 1;
            } else {
                break;
            }
        }
    }

    fn word_x_too_far_right(&self) -> bool {
        2 * (self.wy + self.w_above) + self.wx >= self.list.len() as i32
    }

    fn move_word_x_to_max_col(&mut self) {
        while self.word_x_too_far_right() {
            if self.wx > 0 {
                self.wx -= 1;
            } else {
                break;
            }
        }
    }

    /// GetSelectedLetter: the letter under the ABC grid's cursor (0 the others).
    fn selected_letter(&self) -> usize {
        let col = if (0..7).contains(&self.gx) { self.gx as usize } else { 0 };
        let row = if (0..4).contains(&self.gy) { self.gy as usize } else { 0 };
        usize::from(ALPHABET[row][col])
    }

    /// Cancel_CreateYesNoMenu, DelAll_CreateYesNoMenu, Confirm_CreateYesNoMenu (easy_chat_2.c 731-760): the state is kept to go back to, the
    /// question asked, its action returned. The menu starts on NO for quit and delete all, on YES for OK (easy_chat_3.c 760, 777, 794:
    /// EC_CreateYesNoMenuWithInitialCursorPos).
    fn ask(&mut self, phase: Phase) -> u16 {
        self.back = self.phase;
        self.phase = phase;
        let (cursor, action) = match phase {
            Phase::Quit => (1, 5),
            Phase::DeleteAll => (1, 4),
            _ => (0, 6),
        };
        self.yes_no = cursor;
        action
    }

    /// Confirm_CreateYesNoMenu: with nothing in any place OK asks to quit instead (IsEcWordBufferUninitialized).
    fn ask_confirm(&mut self) -> u16 {
        let phase = if self.words.iter().all(|w| *w == EMPTY) { Phase::Quit } else { Phase::Confirm };
        self.ask(phase)
    }

    /// EasyChatScreen_HandleJoypad (easy_chat_2.c 444-466): the action of this frame's keys, 0 for none.
    fn handle_joypad(&mut self, pad: &Joypad, data: &Data, state: &mut State, sounds: &mut Vec<&'static str>) -> u16 {
        match self.phase {
            Phase::Field => self.press_field(pad),
            Phase::Footer => self.press_footer(pad),
            Phase::Group => self.press_group(pad, data, state),
            Phase::Word => self.press_word(pad),
            Phase::Quit | Phase::DeleteAll | Phase::Confirm => self.press_yes_no(pad, state, sounds),
        }
    }

    /// HandleJoypad_SelectField (easy_chat_2.c 468-528): one key a frame, A, B, START then the D-pad, each on its press only (JOY_NEW).
    fn press_field(&mut self, pad: &Joypad) -> u16 {
        if pad.new(A_BUTTON) {
            self.phase = Phase::Group;
            (self.gx, self.gy, self.g_above) = (0, 0, 0);
            return 9;
        } else if pad.new(B_BUTTON) {
            return self.ask(Phase::Quit);
        } else if pad.new(START_BUTTON) {
            return self.ask_confirm();
        } else if pad.new(DPAD_UP) {
            self.row -= 1;
        } else if pad.new(DPAD_LEFT) {
            self.col -= 1;
        } else if pad.new(DPAD_DOWN) {
            self.row += 1;
        } else if pad.new(DPAD_RIGHT) {
            self.col += 1;
        } else {
            return 0;
        }
        if self.row < 0 {
            self.row = self.rows;
        }
        if self.row > self.rows {
            self.row = 0;
        }
        if self.row == self.rows {
            if self.col > 2 {
                self.col = 2;
            }
            self.phase = Phase::Footer;
            return 3;
        }
        if self.col < 0 {
            self.col = self.columns - 1;
        }
        if self.col >= self.columns {
            self.col = 0;
        }
        self.mail_corner();
        2
    }

    /// GetEasyChatScreenFrameId() == 2 (the MAIL's), cursor column 1 of row 4: the tenth place is not there, the cursor is in column 0.
    fn mail_corner(&mut self) {
        if self.kind == TYPE_MAIL && self.col == 1 && self.row == 4 {
            self.col = 0;
        }
    }

    /// HandleJoypad_SelectFooter (easy_chat_2.c 530-588): JOY_NEW only, as the fields.
    fn press_footer(&mut self, pad: &Joypad) -> u16 {
        if pad.new(A_BUTTON) {
            return match self.col {
                0 => self.ask(Phase::DeleteAll),
                1 => self.ask(Phase::Quit),
                _ => self.ask_confirm(),
            };
        }
        if pad.new(B_BUTTON) {
            return self.ask(Phase::Quit);
        } else if pad.new(START_BUTTON) {
            return self.ask_confirm();
        } else if pad.new(DPAD_UP) {
            self.row -= 1;
        } else if pad.new(DPAD_LEFT) {
            self.col -= 1;
        } else if pad.new(DPAD_DOWN) {
            self.row = 0;
        } else if pad.new(DPAD_RIGHT) {
            self.col += 1;
        } else {
            return 0;
        }
        if self.row == self.rows {
            if self.col < 0 {
                self.col = 2;
            }
            if self.col >= 3 {
                self.col = 0;
            }
            return 3;
        }
        if self.col >= self.columns {
            self.col = self.columns - 1;
        }
        self.mail_corner();
        self.phase = Phase::Field;
        2
    }

    fn selected_place(&self) -> usize {
        (self.row * self.columns + self.col) as usize
    }

    /// HandleJoypad_SelectGroup (easy_chat_2.c 590-643): B, A, SELECT on their press; the D-pad repeats while held (JOY_REPT).
    fn press_group(&mut self, pad: &Joypad, data: &Data, state: &State) -> u16 {
        if pad.new(B_BUTTON) {
            self.phase = Phase::Field;
            return 10;
        }
        if pad.new(A_BUTTON) {
            if self.gx != -1 {
                return self.open_group(data, state);
            }
            match self.gy {
                0 => return self.toggle_alpha(),
                1 => {
                    // DeleteSelectedWord: the place is emptied and the groups stay.
                    let at = self.selected_place();
                    self.words[at] = EMPTY;
                    return 1;
                }
                2 => {
                    self.phase = Phase::Field;
                    return 10;
                }
                _ => {}
            }
        }
        if pad.new(SELECT_BUTTON) {
            return self.toggle_alpha();
        }
        if pad.rept(DPAD_UP) {
            return self.group_cursor(2);
        }
        if pad.rept(DPAD_DOWN) {
            return self.group_cursor(3);
        }
        if pad.rept(DPAD_LEFT) {
            return self.group_cursor(1);
        }
        if pad.rept(DPAD_RIGHT) {
            return self.group_cursor(0);
        }
        0
    }

    /// ToggleGroupAlphaMode.
    fn toggle_alpha(&mut self) -> u16 {
        (self.gx, self.gy, self.g_above) = (0, 0, 0);
        self.alpha = !self.alpha;
        22
    }

    /// OpenSelectedGroup: the words of the group or letter under the cursor; none, and the screen stays on the groups (no action).
    fn open_group(&mut self, data: &Data, state: &State) -> u16 {
        let list: Vec<u16> = if !self.alpha {
            match usize::try_from(self.selected_group_index()).ok().and_then(|i| self.groups.get(i)).copied() {
                Some(group) => self.listed(group, data, state).into_iter().map(|(v, _)| v).collect(),
                None => Vec::new(),
            }
        } else {
            self.listed_by_letter(self.selected_letter(), data, state)
        };
        if list.is_empty() {
            return 0;
        }
        self.list = list;
        (self.wx, self.wy, self.w_above) = (0, 0, 0);
        self.phase = Phase::Word;
        11
    }

    fn word_rows(&self) -> i32 {
        (self.list.len() as i32 - 1) / 2
    }

    /// SelectGroupCursorAction (easy_chat_2.c 880-1036): 0 right, 1 left, 2 up, 3 down; 14 a move, 15 and 16 a scroll down and up, 0 none.
    fn group_cursor(&mut self, action: u8) -> u16 {
        if self.gx == -1 {
            // UpdateSelectGroupCursorPos_InsideBlueBox
            match action {
                2 => self.gy = if self.gy > 0 { self.gy - 1 } else { 2 },
                3 => self.gy = if self.gy < 2 { self.gy + 1 } else { 0 },
                1 => {
                    self.gy += 1;
                    if !self.alpha {
                        self.gx = 1;
                        self.move_group_x_to_max_col();
                    } else {
                        self.gx = Self::max_alpha_x(self.gy);
                    }
                }
                _ => {
                    self.gx = 0;
                    self.gy += 1;
                }
            }
            return 14;
        }
        if !self.alpha {
            // UpdateSelectGroupCursorPos_OutsideBlueBox_GroupMode
            match action {
                2 => {
                    if self.gy != -self.g_above {
                        if self.gy > 0 {
                            self.gy -= 1;
                            return 14;
                        }
                        self.g_above -= 1;
                        return 16;
                    }
                    0
                }
                3 => {
                    if self.gy + self.g_above < self.group_rows() - 1 {
                        let result = if self.gy < 3 {
                            self.gy += 1;
                            14
                        } else {
                            self.g_above += 1;
                            15
                        };
                        self.move_group_x_to_max_col();
                        return result;
                    }
                    0
                }
                1 => {
                    if self.gx > 0 {
                        self.gx -= 1;
                    } else {
                        self.to_blue_box();
                    }
                    14
                }
                _ => {
                    if self.gx < 1 {
                        self.gx += 1;
                        if self.group_x_too_far_right() {
                            self.to_blue_box();
                        }
                    } else {
                        self.to_blue_box();
                    }
                    14
                }
            }
        } else {
            // UpdateSelectGroupCursorPos_OutsideBlueBox_AlphaMode
            match action {
                2 => {
                    self.gy = if self.gy > 0 { self.gy - 1 } else { 3 };
                    self.move_group_x_to_max_col();
                }
                3 => {
                    self.gy = if self.gy < 3 { self.gy + 1 } else { 0 };
                    self.move_group_x_to_max_col();
                }
                0 => {
                    self.gx += 1;
                    if self.group_x_too_far_right() {
                        self.to_blue_box();
                    }
                }
                _ => {
                    self.gx -= 1;
                    if self.gx < 0 {
                        self.to_blue_box();
                    }
                }
            }
            14
        }
    }

    /// GroupCursorMoveToBlueBox.
    fn to_blue_box(&mut self) {
        self.gx = -1;
        if self.gy > 0 {
            self.gy -= 1;
        }
    }

    /// HandleJoypad_SelectWord (easy_chat_2.c 645-675) and SelectWordCursorAction (1043-1110): B, A, START, SELECT on their press, the
    /// D-pad repeating; 17 a move, 18 and 19 a scroll up and down, 20 and 21 a page up and down, 0 none.
    fn press_word(&mut self, pad: &Joypad) -> u16 {
        let num_rows = self.word_rows();
        if pad.new(B_BUTTON) {
            self.phase = Phase::Group;
            return 13;
        }
        if pad.new(A_BUTTON) {
            // PlaceSelectedWord.
            let at = usize::try_from(2 * (self.wy + self.w_above) + self.wx).unwrap_or(0);
            let word = self.list.get(at).copied().unwrap_or(EMPTY);
            let place = self.selected_place();
            self.words[place] = word;
            self.phase = Phase::Field;
            return 12;
        }
        if pad.new(START_BUTTON) {
            if self.w_above > 0 {
                self.w_above = if self.w_above > 3 { self.w_above - 4 } else { 0 };
                return 20;
            }
            return 0;
        }
        if pad.new(SELECT_BUTTON) {
            if self.w_above <= num_rows - 4 {
                self.w_above += 4;
                if self.w_above > num_rows - 3 {
                    self.w_above = num_rows - 3;
                }
                self.move_word_x_to_max_col();
                return 21;
            }
            return 0;
        }
        if pad.rept(DPAD_UP) {
            if self.wy + self.w_above > 0 {
                let result = if self.wy > 0 {
                    self.wy -= 1;
                    17
                } else {
                    self.w_above -= 1;
                    18
                };
                self.move_word_x_to_max_col();
                return result;
            }
            return 0;
        }
        if pad.rept(DPAD_DOWN) {
            if self.wy + self.w_above < num_rows {
                let result = if self.wy < 3 {
                    self.wy += 1;
                    17
                } else {
                    self.w_above += 1;
                    19
                };
                self.move_word_x_to_max_col();
                return result;
            }
            return 0;
        }
        if pad.rept(DPAD_LEFT) {
            self.wx = if self.wx > 0 { self.wx - 1 } else { 1 };
            self.move_word_x_to_max_col();
            return 17;
        }
        if pad.rept(DPAD_RIGHT) {
            if self.wx < 1 {
                self.wx += 1;
                if self.word_x_too_far_right() {
                    self.wx = 0;
                }
            } else {
                self.wx = 0;
            }
            return 17;
        }
        0
    }

    /// Cancel_HandleYesNoMenu, DelAll_HandleYesNoMenu, Confirm_HandleYesNoMenu (easy_chat_2.c 677-728) over
    /// Menu_ProcessInputNoWrapClearOnChoose (menu.c 369-396, 560-566): A chooses the row under the cursor (SE_SELECT), B is NO, UP and DOWN
    /// move the cursor without wrapping (SE_SELECT when it moved).
    fn press_yes_no(&mut self, pad: &Joypad, state: &mut State, sounds: &mut Vec<&'static str>) -> u16 {
        let chosen = if pad.new(A_BUTTON) {
            sounds.push(SE_SELECT);
            self.yes_no
        } else if pad.new(B_BUTTON) {
            1
        } else {
            if pad.new(DPAD_UP) && self.yes_no > 0 {
                self.yes_no -= 1;
                sounds.push(SE_SELECT);
            } else if pad.new(DPAD_DOWN) && !pad.new(DPAD_UP) && self.yes_no < 1 {
                self.yes_no += 1;
                sounds.push(SE_SELECT);
            }
            return 0;
        };
        let yes = chosen == 0;
        match self.phase {
            Phase::Quit => {
                if yes {
                    self.result = 0;
                    return 23;
                }
                self.phase = self.back;
                7
            }
            Phase::Confirm => {
                if yes {
                    // HasECMessageChanged, then CommitECWords: the words go to the save (the profile's or the questionnaire's).
                    self.result = u16::from(self.words != self.opened_with);
                    self.committed = true;
                    if let Some(slot) = self.mail_slot {
                        // CommitECWords on the mail's own words (numWords is 9).
                        if let Some(m) = state.mails.get_mut(slot) {
                            for (to, from) in m.words.iter_mut().zip(self.words.iter()) {
                                *to = *from;
                            }
                        }
                    } else if self.kind == TYPE_PROFILE {
                        state.easy_chat_profile = self.words.clone();
                    } else {
                        state.easy_chat_questionnaire = self.words.clone();
                    }
                    return 23;
                }
                self.phase = self.back;
                7
            }
            _ => {
                // DelAll: either answer goes back to the footer.
                self.phase = Phase::Footer;
                if yes {
                    self.words = vec![EMPTY; self.words.len()];
                    return 8;
                }
                7
            }
        }
    }

    /// The screen as the part that draws it needs it (ShouldDrawECUpArrow and ShouldDrawECDownArrow for the arrows).
    pub fn view(&self) -> View {
        let places: Vec<String> = self.words.iter().map(|w| if *w == EMPTY { String::new() } else { self.table.text_of(*w) }).collect();
        let cells: Vec<String> = if !self.alpha {
            self.groups.iter().map(|g| self.table.groups.get(&g.to_string()).unwrap_or_else(|| panic!("Easy Chat group {g} is not in the imported table (data/easy_chat.json)")).name.clone()).collect()
        } else {
            let mut cells = Vec::new();
            for (y, row) in ALPHABET.iter().enumerate() {
                for (x, l) in row.iter().enumerate() {
                    cells.push(match *l {
                        // OTHERS is the seventh cell of the first row only (sEasyChatKeyboardAlphabet, easy_chat_3.c 284-289).
                        0 if x == 6 && y == 0 => "OTHERS".to_string(),
                        0 => String::new(),
                        n => ((b'A' + n - 1) as char).to_string(),
                    });
                }
            }
            cells
        };
        let words: Vec<String> = self.list.iter().map(|v| self.table.text_of(*v)).collect();
        let (up_arrow, down_arrow) = match self.phase {
            Phase::Group => (!self.alpha && self.g_above != 0, !self.alpha && self.g_above + 4 <= self.group_rows() - 1),
            Phase::Word => (self.w_above != 0, self.w_above + 4 <= self.word_rows()),
            _ => (false, false),
        };
        let asked = self.question();
        let menu_up = asked.is_some() && !matches!(self.run, Run::FadeOut | Run::Done);
        View {
            phase: self.phase,
            title: match self.kind {
                TYPE_PROFILE => "PROFILE",
                TYPE_MAIL => "",
                _ => "QUESTIONNAIRE",
            }
            .into(),
            instructions: asked.unwrap_or_else(|| self.instructions()),
            yes_no: menu_up.then_some(self.yes_no),
            black: self.fade.bg_y,
            places,
            columns: self.columns as usize,
            rows: self.rows as usize,
            col: self.col,
            row: self.row,
            alpha: self.alpha,
            cells,
            gx: self.gx,
            gy: self.gy,
            g_above: self.g_above,
            words,
            wx: self.wx,
            wy: self.wy,
            w_above: self.w_above,
            up_arrow,
            down_arrow,
            help_x2: self.gfx.help_x2(),
        }
    }

    /// CompareProfileResponseWithPassphrase, CompareQuestionnaireResponseWithPassphrase: 0 when the places hold the story's words, else 1.
    pub fn passphrase_answer(&self) -> u16 {
        u16::from(self.words != self.passphrase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screen of `kind` run from its first frame to the first frame its keys are read (Init, then state 0 begins the fade).
    fn flow(kind: u16) -> (Flow, Data, State, Joypad) {
        let data = Data::source();
        let mut state = State::new(&data, 1, 1);
        let mut f = Flow::new(kind, &data, &state).unwrap();
        let mut pad = Joypad::default();
        for _ in 0..2 {
            pad.read(0);
            f.frame(&pad, &data, &mut state);
        }
        assert_eq!(f.run, Run::Input);
        (f, data, state, pad)
    }

    /// Each key pressed for one frame and let go, then frames with no key until the screen reads keys again (its command is over). The
    /// sounds of all those frames.
    fn press(f: &mut Flow, pad: &mut Joypad, keys: &[u16], data: &Data, state: &mut State) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        for k in keys {
            pad.read(*k);
            sounds.extend(f.frame(pad, data, state));
            let mut n = 0;
            loop {
                pad.read(0);
                sounds.extend(f.frame(pad, data, state));
                if matches!(f.run, Run::Input | Run::Done) {
                    break;
                }
                n += 1;
                assert!(n < 200, "the command never ended");
            }
        }
        sounds
    }

    /// The groups offered follow FireRed's rules: with nothing seen and the game not cleared, the sixteen word groups TRAINER to ADJECTIVES
    /// (no POKéMON); a seen Pokemon adds POKéMON and lists only it; clearing the game adds EVENTS and the two MOVE groups; the National
    /// POKeDEX adds POKéMON2.
    #[test]
    fn the_groups_offered_follow_what_the_player_has_done() {
        let (mut f, data, mut state, _) = flow(TYPE_PROFILE);
        assert_eq!(f.groups, (1..=0x10).collect::<Vec<u16>>());
        let abra = data.ids["SPECIES_ABRA"];
        state.pokedex.set_seen(abra, 0).unwrap();
        state.events.flag_set(FLAG_GAME_CLEAR);
        state.events.flag_set(FLAG_NATIONAL_DEX);
        f.groups = f.offered(&state);
        assert_eq!(f.groups.first(), Some(&GROUP_POKEMON));
        assert_eq!(&f.groups[f.groups.len() - 4..], [GROUP_EVENTS, GROUP_MOVE_1, GROUP_MOVE_2, GROUP_POKEMON_2]);
        assert_eq!(f.listed(GROUP_POKEMON, &data, &state), vec![(f.table.groups["21"].words[0].value, "ABRA".to_string())]);
    }

    /// The fade in (BeginNormalPaletteFade(-1, 16 -> 0) on the task's state 0, the frame after the screen is built) and the keys read from the
    /// frame after that, while it still runs: the screen is black on its first two frames and clears by 3 a step.
    #[test]
    fn the_screen_fades_in_from_black_and_reads_keys_while_it_does() {
        let data = Data::source();
        let mut state = State::new(&data, 1, 1);
        let mut f = Flow::new(TYPE_PROFILE, &data, &state).unwrap();
        let pad = Joypad::default();
        let mut black = Vec::new();
        for _ in 0..20 {
            f.frame(&pad, &data, &mut state);
            black.push(f.view().black);
        }
        assert_eq!(black, [16, 16, 13, 13, 10, 10, 7, 7, 4, 4, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(f.run, Run::Input, "keys are read from the frame after the fade began");
    }

    /// HandleJoypad_SelectField and _SelectFooter: the four places in two columns and two rows wrap on every side, the row below the last
    /// is the footer (DELETE ALL, CANCEL, OK), which wraps sideways, goes up into the places and down to the first row. Each move plays
    /// SE_SELECT.
    #[test]
    fn the_places_and_the_footer_move_as_firered_s_do() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        assert_eq!((f.phase, f.col, f.row), (Phase::Field, 0, 0));
        assert_eq!(press(&mut f, &mut pad, &[DPAD_LEFT], &data, &mut state), [SE_SELECT]);
        assert_eq!((f.col, f.row), (1, 0), "left of the first column wraps to the last");
        press(&mut f, &mut pad, &[DPAD_RIGHT], &data, &mut state);
        assert_eq!((f.col, f.row), (0, 0));
        press(&mut f, &mut pad, &[DPAD_UP], &data, &mut state);
        assert_eq!((f.phase, f.col, f.row), (Phase::Footer, 0, 2), "up from the top wraps to the footer");
        press(&mut f, &mut pad, &[DPAD_LEFT], &data, &mut state);
        assert_eq!(f.col, 2, "the footer wraps sideways: left of DELETE ALL is OK");
        press(&mut f, &mut pad, &[DPAD_RIGHT], &data, &mut state);
        assert_eq!(f.col, 0);
        press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state);
        assert_eq!((f.phase, f.row), (Phase::Field, 0), "down from the footer is the first row");
        press(&mut f, &mut pad, &[DPAD_DOWN, DPAD_DOWN], &data, &mut state);
        assert_eq!((f.phase, f.row), (Phase::Footer, 2), "down from the last row is the footer");
        press(&mut f, &mut pad, &[DPAD_RIGHT, DPAD_UP], &data, &mut state);
        assert_eq!((f.phase, f.col, f.row), (Phase::Field, 1, 1), "up from the footer's CANCEL is the place above it");
    }

    /// The D-pad's repeat (main.c 284-321: after 40 frames, then every 5) reaches the group grid and the word list only (JOY_REPT); on the
    /// places a held direction moves once (JOY_NEW). Several keys in one frame make one action, in the handler's order (A before the D-pad).
    #[test]
    fn a_held_direction_repeats_on_the_lists_only_and_one_action_a_frame() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        let mut hold = |f: &mut Flow, pad: &mut Joypad, key: u16, frames: u32, state: &mut State| {
            for _ in 0..frames {
                pad.read(key);
                f.frame(pad, &data, state);
            }
            pad.read(0);
            f.frame(pad, &data, state);
        };
        // The places: held for 60 frames, one move.
        hold(&mut f, &mut pad, DPAD_RIGHT, 60, &mut state);
        assert_eq!((f.phase, f.col), (Phase::Field, 1), "one move for a held key on the places");
        press(&mut f, &mut pad, &[DPAD_LEFT], &data, &mut state);
        // A and DOWN in one frame: A (the groups open), not DOWN.
        pad.read(A_BUTTON | DPAD_DOWN);
        f.frame(&pad, &data, &mut state);
        assert_eq!((f.phase, f.row), (Phase::Group, 0), "A goes first, and only it");
        while f.run != Run::Input {
            pad.read(A_BUTTON | DPAD_DOWN);
            f.frame(&pad, &data, &mut state);
        }
        pad.read(0);
        f.frame(&pad, &data, &mut state);
        // The groups: DOWN held 50 frames from its press moves on the press, on the 40th frame after it and on the 45th.
        hold(&mut f, &mut pad, DPAD_DOWN, 46, &mut state);
        assert_eq!(f.gy + f.g_above, 3, "the press and two repeats");
    }

    /// The group grid (two columns, four rows at a time, the rows above scroll) and its blue box: with every group offered (21 here) the cursor
    /// scrolls after the fourth row, leaving the grid on the right or the left goes to the blue box (MODE, DELETE, CANCEL), which wraps in its
    /// three rows and re-enters the grid on the row below, and SELECT changes to ABC mode.
    #[test]
    fn the_group_grid_scrolls_and_the_blue_box_has_its_three_buttons() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        state.pokedex.set_seen(data.ids["SPECIES_ABRA"], 0).unwrap();
        state.events.flag_set(FLAG_GAME_CLEAR);
        state.events.flag_set(FLAG_NATIONAL_DEX);
        f.groups = f.offered(&state);
        assert_eq!(f.groups.len(), 21);
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!((f.phase, f.gx, f.gy, f.g_above), (Phase::Group, 0, 0, 0));
        press(&mut f, &mut pad, &[DPAD_DOWN; 4], &data, &mut state);
        assert_eq!((f.gy, f.g_above), (3, 1), "the fourth step down scrolls a row");
        press(&mut f, &mut pad, &[DPAD_UP; 4], &data, &mut state);
        assert_eq!((f.gy, f.g_above), (0, 0), "and up again");
        // The last row (the 11th) holds one group: the cursor's column is pulled back to it.
        press(&mut f, &mut pad, &[DPAD_DOWN; 9], &data, &mut state);
        assert_eq!(f.gy + f.g_above, 9);
        f.gx = 1;
        press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state);
        assert_eq!(f.gy + f.g_above, 10);
        assert_eq!(f.gx, 0, "the eleventh row has one group, in the left column");
        // Left of the grid is the blue box, on the row above the one the cursor was on.
        let before = f.gy;
        press(&mut f, &mut pad, &[DPAD_LEFT], &data, &mut state);
        assert_eq!((f.gx, f.gy), (-1, before - 1));
        f.gy = 0;
        press(&mut f, &mut pad, &[DPAD_UP], &data, &mut state);
        assert_eq!(f.gy, 2, "the blue box wraps: up from MODE is CANCEL");
        press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state);
        assert_eq!(f.gy, 0, "down from CANCEL is MODE");
        // A on MODE, and SELECT, change to ABC.
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert!(f.alpha && (f.gx, f.gy, f.g_above) == (0, 0, 0));
        press(&mut f, &mut pad, &[SELECT_BUTTON], &data, &mut state);
        assert!(!f.alpha);
        // A on CANCEL leaves the groups.
        f.gx = -1;
        f.gy = 2;
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Field);
    }

    /// ABC mode (sAlphabetLayout): A to F then OTHERS on the first row, G to L on the second (six letters, nothing in its seventh cell), M to S
    /// and T to Z below; a letter lists its words (each of its lines once); OTHERS lists the marks. A word is put in the place with A.
    #[test]
    fn abc_mode_lists_the_words_of_a_letter_and_others() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        press(&mut f, &mut pad, &[A_BUTTON, SELECT_BUTTON], &data, &mut state);
        assert!(f.alpha);
        let cells = f.view().cells;
        assert_eq!(cells.iter().filter(|c| *c == "OTHERS").count(), 1, "OTHERS once, on the first row");
        assert_eq!((cells[6].as_str(), cells[13].as_str()), ("OTHERS", ""));
        // The letter A: its lines of sEasyChatWordsByLetter_A whose word is unlocked with the sixteen word groups offered.
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Word);
        let a_words: Vec<String> = f.list.iter().map(|v| f.table.text_of(*v)).collect();
        assert!(a_words.iter().all(|w| w.starts_with('A') || w.starts_with('a')), "{a_words:?}");
        let expected = f.table.by_letter[1].iter().filter(|line| line.iter().any(|v| (1..=0x10).contains(&(v >> 9)))).count();
        assert_eq!(a_words.len(), expected);
        press(&mut f, &mut pad, &[B_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Group);
        // Right six times from A is OTHERS (row 0, column 6); row 1 stops at column 5.
        press(&mut f, &mut pad, &[DPAD_RIGHT; 6], &data, &mut state);
        assert_eq!((f.gx, f.gy, f.selected_letter()), (6, 0, 0));
        press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state);
        assert_eq!((f.gx, f.gy), (5, 1), "the second row has six letters");
        press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state);
        assert_eq!((f.gx, f.gy, f.selected_letter()), (5, 2, 18));
        // The others: marks.
        f.gx = 6;
        f.gy = 0;
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Word);
        // FireRed's ten marks (sEasyChatWordsByLetter_Others), less EC_WORD_1_HIT_KO_EXCL: it is in EC_GROUP_TRENDY_SAYING, which IsECGroupUnlocked
        // never unlocks (easy_chat.c), so PopulateAlphabeticalGroups leaves it out in every state.
        assert!(f.list.iter().all(|v| v >> 9 != 20), "no word of TRENDY SAYING");
        assert_eq!(f.list.len(), 9, "OTHERS lists the marks of the groups offered");
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Field);
        assert_eq!(f.words[0], f.table.value("EC_WORD_EXCL"));
    }

    /// The word list: two columns, four rows at a time; DOWN scrolls after the fourth row; START and SELECT page up and down by four rows;
    /// RIGHT from the second column wraps to the first. GREETINGS has FireRed's 42 words (easy_chat_group_greetings.h).
    #[test]
    fn the_word_list_pages_by_four_rows() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        // GREETINGS (group 4) is the fourth of the offered groups: row 1, right column.
        press(&mut f, &mut pad, &[A_BUTTON, DPAD_DOWN, DPAD_RIGHT], &data, &mut state);
        assert_eq!((f.gx, f.gy), (1, 1));
        assert_eq!(f.groups[f.selected_group_index() as usize], 4);
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Word);
        assert_eq!(f.list.len(), 42);
        let rows = (42 - 1) / 2;
        press(&mut f, &mut pad, &[DPAD_DOWN; 4], &data, &mut state);
        assert_eq!((f.wy, f.w_above), (3, 1));
        press(&mut f, &mut pad, &[SELECT_BUTTON], &data, &mut state);
        assert_eq!(f.w_above, 5);
        assert!(5 <= rows - 3);
        press(&mut f, &mut pad, &[START_BUTTON], &data, &mut state);
        assert_eq!(f.w_above, 1, "START pages up by four");
        press(&mut f, &mut pad, &[START_BUTTON], &data, &mut state);
        assert_eq!(f.w_above, 0, "and to the top at the least");
        f.wx = 1;
        press(&mut f, &mut pad, &[DPAD_RIGHT], &data, &mut state);
        assert_eq!(f.wx, 0, "right of the second column is the first");
        press(&mut f, &mut pad, &[DPAD_LEFT], &data, &mut state);
        assert_eq!(f.wx, 1, "left of the first is the second");
    }

    /// The profile starts as FireRed's default words; a place is filled through its group and its word; START asks with YES first and its two
    /// lines in the instruction window; NO goes back; YES keeps it in the save, answers that it changed and fades the screen out. B asks to quit
    /// with NO first (B then A by reflex is NO); DELETE ALL also starts on NO; with every place empty OK asks to quit instead.
    #[test]
    fn a_profile_is_made_through_the_groups_and_kept_on_ok() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_PROFILE);
        assert_eq!(f.phrase(), "I AM A\nPOKéMON FRIEND");
        // The first place, the group MISC. (the 15th of the 16, row 7, left column), its first word.
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        press(&mut f, &mut pad, &[DPAD_DOWN; 7], &data, &mut state);
        assert_eq!(f.groups[f.selected_group_index() as usize], 15);
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Word);
        let first = f.list[0];
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!((f.phase, f.words[0]), (Phase::Field, first));
        // START: YES first, the two lines.
        press(&mut f, &mut pad, &[START_BUTTON], &data, &mut state);
        let v = f.view();
        assert_eq!((f.phase, v.yes_no, v.instructions.clone()), (Phase::Confirm, Some(0), ["Your profile".to_string(), "is as shown. Okay?".to_string()]));
        // DOWN to NO (a move: SE_SELECT), A: back to the fields (A's SE_SELECT and the action's).
        assert_eq!(press(&mut f, &mut pad, &[DPAD_DOWN], &data, &mut state), [SE_SELECT]);
        assert_eq!(press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state), [SE_SELECT, SE_SELECT]);
        assert_eq!(f.phase, Phase::Field, "NO goes back to the fields");
        assert_eq!(f.view().instructions[1], "and make your profile.");
        press(&mut f, &mut pad, &[START_BUTTON, A_BUTTON], &data, &mut state);
        assert!(f.done() && f.committed && f.result == 1 && f.passphrase_answer() == 1);
        assert_eq!(state.easy_chat_profile, f.words);
        // B, A on a fresh screen: the menu starts on NO, so A answers NO.
        let (mut g, data, mut state, mut pad) = flow(TYPE_PROFILE);
        press(&mut g, &mut pad, &[B_BUTTON], &data, &mut state);
        assert_eq!((g.phase, g.yes_no), (Phase::Quit, 1));
        press(&mut g, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(g.phase, Phase::Field, "B then A is NO");
        // B, UP to YES, A: the screen fades out and nothing is kept.
        press(&mut g, &mut pad, &[B_BUTTON, DPAD_UP, A_BUTTON], &data, &mut state);
        assert!(g.done() && !g.committed && g.result == 0 && state.easy_chat_profile.is_empty());
        assert_eq!(g.view().black, 16, "faded to black");
        // DELETE ALL (footer, A, UP to YES, A) empties the places and stays on the footer; OK then asks to quit.
        let (mut h, data, mut state, mut pad) = flow(TYPE_PROFILE);
        press(&mut h, &mut pad, &[DPAD_UP, A_BUTTON], &data, &mut state);
        assert_eq!((h.phase, h.yes_no), (Phase::DeleteAll, 1));
        press(&mut h, &mut pad, &[DPAD_UP, A_BUTTON], &data, &mut state);
        assert!(h.words.iter().all(|w| *w == EMPTY) && h.phase == Phase::Footer);
        press(&mut h, &mut pad, &[START_BUTTON], &data, &mut state);
        assert_eq!(h.phase, Phase::Quit, "OK with nothing in any place asks to quit");
        press(&mut h, &mut pad, &[B_BUTTON], &data, &mut state);
        assert_eq!(h.phase, Phase::Footer, "B is NO: back to the state it came from");
    }

    /// The questionnaire is kept in the save (mysteryGift.questionnaireWords): the next visit opens on the last answer, and OK on it unchanged
    /// answers 0 (HasECMessageChanged), as EventScript_Questionnaire reads it.
    #[test]
    fn the_questionnaire_is_kept_and_shown_again() {
        let (mut f, data, mut state, mut pad) = flow(TYPE_QUESTIONNAIRE);
        assert!(f.words.iter().all(|w| *w == EMPTY), "four empty places on the first visit");
        press(&mut f, &mut pad, &[A_BUTTON, A_BUTTON, A_BUTTON], &data, &mut state);
        let word = f.words[0];
        assert_ne!(word, EMPTY);
        press(&mut f, &mut pad, &[START_BUTTON, A_BUTTON], &data, &mut state);
        assert!(f.done() && f.result == 1);
        assert_eq!(state.easy_chat_questionnaire, f.words);
        let mut g = Flow::new(TYPE_QUESTIONNAIRE, &data, &state).unwrap();
        assert_eq!(g.words[0], word, "the next visit shows the last answer");
        for _ in 0..2 {
            pad.read(0);
            g.frame(&pad, &data, &mut state);
        }
        press(&mut g, &mut pad, &[START_BUTTON, A_BUTTON], &data, &mut state);
        assert!(g.done() && g.result == 0, "OK on it unchanged answers 0");
    }

    /// The passphrase is the story's four words, however the screen was left; an empty place adds no space (ConvertEasyChatWordsToString).
    #[test]
    fn the_passphrase_is_told_from_other_phrases() {
        let (mut f, _, _, _) = flow(TYPE_PROFILE);
        assert_eq!(f.passphrase_answer(), 1);
        f.words = ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| f.table.value(n)).collect();
        assert_eq!(f.passphrase_answer(), 0);
        assert_eq!(f.phrase(), "MYSTERY EVENT\nIS EXCITING");
        f.words[0] = EMPTY;
        assert_eq!(f.phrase(), "EVENT\nIS EXCITING");
    }

    /// The MAIL screen (easy_chat_2.c 351): nine places in 2 columns by 5 rows (the tenth is not there: the cursor in column 1 of row 4 is in
    /// column 0), no title, "Combine nine words or phrases / and make a message.", B asks "Stop giving the POKéMON MAIL?", START "The MAIL
    /// message / is as shown. Okay?", and OK writes the nine words into the mail's own slot and answers whether they changed.
    #[test]
    fn a_mail_is_written_into_its_own_slot() {
        let data = Data::source();
        let mut state = State::new(&data, 1, 1);
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        state.party = vec![crate::core::Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMANDER"], 8, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap()];
        let item = data.ids["ITEM_RETRO_MAIL"];
        let slot = crate::mail::give_mail_to_mon(&data, &mut state, 0, item).unwrap() as usize;
        let mut f = Flow::new_mail(&data, &state, slot);
        let mut pad = Joypad::default();
        for _ in 0..2 {
            pad.read(0);
            f.frame(&pad, &data, &mut state);
        }
        assert_eq!((f.kind, f.words.len(), f.view().columns, f.view().rows, f.view().title.as_str()), (TYPE_MAIL, 9, 2, 5, ""));
        assert_eq!(f.view().instructions, ["Combine nine words or phrases".to_string(), "and make a message.".to_string()]);
        // DOWN four times is the last row; RIGHT there is column 1, which is not there: the cursor is in column 0
        press(&mut f, &mut pad, &[DPAD_DOWN; 4], &data, &mut state);
        assert_eq!((f.row, f.col), (4, 0));
        press(&mut f, &mut pad, &[DPAD_RIGHT], &data, &mut state);
        assert_eq!((f.row, f.col), (4, 0), "the tenth place is not there");
        press(&mut f, &mut pad, &[DPAD_UP, DPAD_RIGHT, DPAD_DOWN], &data, &mut state);
        assert_eq!((f.row, f.col), (4, 0), "down from column 1 of row 3 lands in column 0");
        // B asks to stop giving the mail, NO goes back
        press(&mut f, &mut pad, &[B_BUTTON], &data, &mut state);
        assert_eq!((f.phase, f.view().instructions[0].as_str()), (Phase::Quit, "Stop giving the POK\u{e9}MON MAIL?"));
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert_eq!(f.phase, Phase::Field);
        // a word in the first place, then OK: the mail's slot has the nine words and the answer is TRUE
        f.row = 0;
        press(&mut f, &mut pad, &[A_BUTTON, A_BUTTON, A_BUTTON], &data, &mut state);
        let word = f.words[0];
        assert_ne!(word, EMPTY);
        press(&mut f, &mut pad, &[START_BUTTON], &data, &mut state);
        assert_eq!(f.view().instructions, ["The MAIL message".to_string(), "is as shown. Okay?".to_string()]);
        press(&mut f, &mut pad, &[A_BUTTON], &data, &mut state);
        assert!(f.done() && f.committed && f.result == 1);
        assert_eq!((crate::mail::at(&state, slot).words[0], crate::mail::at(&state, slot).words[1], crate::mail::at(&state, slot).item_id), (word, EMPTY, item));
        // CANCEL (B, YES) on a fresh screen writes nothing and answers FALSE
        let mut g = Flow::new_mail(&data, &state, slot);
        for _ in 0..2 {
            pad.read(0);
            g.frame(&pad, &data, &mut state);
        }
        press(&mut g, &mut pad, &[B_BUTTON, DPAD_UP, A_BUTTON], &data, &mut state);
        assert!(g.done() && !g.committed && g.result == 0);
    }
}
