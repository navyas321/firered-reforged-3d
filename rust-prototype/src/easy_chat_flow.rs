//! The Easy Chat screen (easy_chat_2.c, easy_chat.c): `special ShowEasyChatScreen`, as FireRed has it, for the two phrases the story asks of the
//! player: the PROFILE the Mystery Event Club's woman in the Pewter Center wants (four words, kept in the save), and the QUESTIONNAIRE of the
//! Viridian Mart (four words, kept nowhere). It is FireRed's state machine and cursor moves, read from easy_chat_2.c:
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
//! all, OK) are YES/NO lists as FireRed's yes/no menu.
//!
//! The groups offered are FireRed's (easy_chat.c PopulateECGroups): POKéMON once any is seen, the sixteen word groups from TRAINER to
//! ADJECTIVES, EVENTS and both MOVE groups once the game is cleared, POKéMON2 with the National POKeDEX. A POKéMON word is listed only if
//! its Pokemon has been seen. Where it differs from FireRed, said plainly: the "enter a phrase" line is the game's own English.
use crate::choice_list::Row;
use crate::core::{Data, State};
use crate::easy_chat::{EasyChat, EMPTY};
use crate::item_pc::Listing;

/// include/constants/easy_chat.h EASY_CHAT_TYPE_*.
pub const TYPE_PROFILE: u16 = 0;
pub const TYPE_QUESTIONNAIRE: u16 = 14;

/// Rows of a word list shown at once.
pub const SHOWN: usize = 7;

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

/// The keys of the screen (the D-pad repeats while held, as JOY_REPT does; the buttons act once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    Start,
    Select,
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
    /// The screen is left.
    Done,
}

/// sAlphabetLayout (easy_chat_2.c): the letters (1 to 26 are A to Z, 0 the others) of each row of the ABC grid.
pub const ALPHABET: [[u8; 7]; 4] = [[1, 2, 3, 4, 5, 6, 0], [7, 8, 9, 10, 11, 12, 0], [13, 14, 15, 16, 17, 18, 19], [20, 21, 22, 23, 24, 25, 26]];

#[derive(Clone, Debug)]
pub struct Flow {
    pub kind: u16,
    pub table: EasyChat,
    /// The words in the places (EMPTY for none) and the words the screen opened with.
    pub words: Vec<u16>,
    pub opened_with: Vec<u16>,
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
    /// The words that make the story's passphrase for this screen.
    passphrase: Vec<u16>,
    /// What the screen leaves in VAR_RESULT, and whether the words were committed (OK answered YES).
    pub result: u16,
    pub committed: bool,
    /// The save's profile is written by OK on the profile screen (needs the state when answered).
    pub changed: bool,
}

/// Everything the part that draws the screen needs (the cursors are FireRed's own numbers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub phase: Phase,
    pub title: String,
    pub instructions: [String; 2],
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
}

/// The default profile words (easy_chat.c sDefaultProfileWords): I AM A POKéMON FRIEND.
pub fn default_profile(table: &EasyChat) -> Vec<u16> {
    ["EC_WORD_I_AM", "EC_WORD_A", "EC_WORD_POKEMON", "EC_WORD_FRIEND"].iter().map(|n| table.value(n)).collect()
}

impl Flow {
    /// The screen for `kind` (the script's VAR_0x8004): the profile starts with the words the save holds, the questionnaire empty.
    pub fn new(kind: u16, data: &Data, state: &State) -> Option<Self> {
        let table = EasyChat::source();
        let (words, passphrase) = match kind {
            TYPE_PROFILE => {
                let saved = if state.easy_chat_profile.len() == 4 { state.easy_chat_profile.clone() } else { default_profile(&table) };
                (saved, ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| table.value(n)).collect())
            }
            TYPE_QUESTIONNAIRE => (vec![EMPTY; 4], ["EC_WORD_LINK", "EC_WORD_TOGETHER", "EC_WORD_WITH", "EC_WORD_ALL"].iter().map(|n| table.value(n)).collect()),
            _ => return None,
        };
        let mut flow = Self {
            kind,
            table,
            opened_with: words.clone(),
            words,
            phase: Phase::Field,
            back: Phase::Field,
            col: 0,
            row: 0,
            columns: 2,
            rows: 2,
            groups: Vec::new(),
            alpha: false,
            gx: 0,
            gy: 0,
            g_above: 0,
            wx: 0,
            wy: 0,
            w_above: 0,
            list: Vec::new(),
            passphrase,
            result: 0,
            committed: false,
            changed: false,
        };
        flow.groups = flow.offered(data, state);
        Some(flow)
    }

    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    fn seen(&self, data: &Data, state: &State, mon: &Option<String>) -> bool {
        mon.as_ref().and_then(|m| data.ids.get(m)).is_some_and(|id| state.pokedex.seen(*id))
    }

    /// The groups the screen offers (easy_chat.c PopulateECGroups).
    fn offered(&self, data: &Data, state: &State) -> Vec<u16> {
        let mut groups = Vec::new();
        let any_seen = self.table.groups.get(&GROUP_POKEMON.to_string()).is_some_and(|g| g.words.iter().any(|w| self.seen(data, state, &w.mon)));
        if any_seen {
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
        let Some(g) = self.table.groups.get(&group.to_string()) else { return Vec::new() };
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
        let Some(lines) = self.table.by_letter.get(letter) else { return Vec::new() };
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
            TYPE_PROFILE => ["Combine four words or phrases".into(), "and make your profile.".into()],
            _ => ["Combine four words or phrases".into(), "and fill out the questionnaire.".into()],
        }
    }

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

    /// The question the screen asks (Confirm_CreateYesNoMenu: with nothing in any place OK asks to quit instead).
    fn ask(&mut self, phase: Phase) {
        self.back = self.phase;
        self.phase = phase;
    }

    fn ask_confirm(&mut self) {
        let phase = if self.words.iter().all(|w| *w == EMPTY) { Phase::Quit } else { Phase::Confirm };
        self.ask(phase);
    }

    /// One key on the screen (the D-pad's repeats come as more presses). A question is answered with `answer`.
    pub fn press(&mut self, key: Key, data: &Data, state: &State) {
        match self.phase {
            Phase::Field => self.press_field(key),
            Phase::Footer => self.press_footer(key),
            Phase::Group => self.press_group(key, data, state),
            Phase::Word => self.press_word(key),
            _ => {}
        }
    }

    /// HandleJoypad_SelectField.
    fn press_field(&mut self, key: Key) {
        match key {
            Key::A => {
                self.phase = Phase::Group;
                (self.gx, self.gy, self.g_above) = (0, 0, 0);
                return;
            }
            Key::B => return self.ask(Phase::Quit),
            Key::Start => return self.ask_confirm(),
            Key::Up => self.row -= 1,
            Key::Left => self.col -= 1,
            Key::Down => self.row += 1,
            Key::Right => self.col += 1,
            Key::Select => return,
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
            return;
        }
        if self.col < 0 {
            self.col = self.columns - 1;
        }
        if self.col >= self.columns {
            self.col = 0;
        }
    }

    /// HandleJoypad_SelectFooter.
    fn press_footer(&mut self, key: Key) {
        match key {
            Key::A => {
                match self.col {
                    0 => self.ask(Phase::DeleteAll),
                    1 => self.ask(Phase::Quit),
                    _ => self.ask_confirm(),
                }
                return;
            }
            Key::B => return self.ask(Phase::Quit),
            Key::Start => return self.ask_confirm(),
            Key::Up => self.row -= 1,
            Key::Left => self.col -= 1,
            Key::Down => self.row = 0,
            Key::Right => self.col += 1,
            Key::Select => return,
        }
        if self.row == self.rows {
            if self.col < 0 {
                self.col = 2;
            }
            if self.col >= 3 {
                self.col = 0;
            }
            return;
        }
        if self.col >= self.columns {
            self.col = self.columns - 1;
        }
        self.phase = Phase::Field;
    }

    fn selected_place(&self) -> usize {
        (self.row * self.columns + self.col) as usize
    }

    /// HandleJoypad_SelectGroup.
    fn press_group(&mut self, key: Key, data: &Data, state: &State) {
        match key {
            Key::B => return self.phase = Phase::Field,
            Key::A => {
                if self.gx != -1 {
                    return self.open_group(data, state);
                }
                match self.gy {
                    0 => return self.toggle_alpha(),
                    1 => {
                        // DeleteSelectedWord: the place is emptied and the groups stay.
                        let at = self.selected_place();
                        self.words[at] = EMPTY;
                        return;
                    }
                    2 => return self.phase = Phase::Field,
                    _ => {}
                }
            }
            Key::Select => return self.toggle_alpha(),
            Key::Up => self.group_cursor(2),
            Key::Down => self.group_cursor(3),
            Key::Left => self.group_cursor(1),
            Key::Right => self.group_cursor(0),
            Key::Start => {}
        }
    }

    fn toggle_alpha(&mut self) {
        (self.gx, self.gy, self.g_above) = (0, 0, 0);
        self.alpha = !self.alpha;
    }

    /// OpenSelectedGroup: the words of the group or letter under the cursor; none, and the screen stays on the groups.
    fn open_group(&mut self, data: &Data, state: &State) {
        let list: Vec<u16> = if !self.alpha {
            match usize::try_from(self.selected_group_index()).ok().and_then(|i| self.groups.get(i)).copied() {
                Some(group) => self.listed(group, data, state).into_iter().map(|(v, _)| v).collect(),
                None => Vec::new(),
            }
        } else {
            self.listed_by_letter(self.selected_letter(), data, state)
        };
        if list.is_empty() {
            return;
        }
        self.list = list;
        (self.wx, self.wy, self.w_above) = (0, 0, 0);
        self.phase = Phase::Word;
    }

    fn word_rows(&self) -> i32 {
        (self.list.len() as i32 - 1) / 2
    }

    /// SelectGroupCursorAction: 0 right, 1 left, 2 up, 3 down.
    fn group_cursor(&mut self, action: u8) {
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
            return;
        }
        if !self.alpha {
            // UpdateSelectGroupCursorPos_OutsideBlueBox_GroupMode
            match action {
                2 => {
                    if self.gy != -self.g_above {
                        if self.gy > 0 {
                            self.gy -= 1;
                        } else {
                            self.g_above -= 1;
                        }
                    }
                }
                3 => {
                    if self.gy + self.g_above < self.group_rows() - 1 {
                        if self.gy < 3 {
                            self.gy += 1;
                        } else {
                            self.g_above += 1;
                        }
                        self.move_group_x_to_max_col();
                    }
                }
                1 => {
                    if self.gx > 0 {
                        self.gx -= 1;
                    } else {
                        self.to_blue_box();
                    }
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
        }
    }

    /// GroupCursorMoveToBlueBox.
    fn to_blue_box(&mut self) {
        self.gx = -1;
        if self.gy > 0 {
            self.gy -= 1;
        }
    }

    /// HandleJoypad_SelectWord and SelectWordCursorAction.
    fn press_word(&mut self, key: Key) {
        let num_rows = self.word_rows();
        match key {
            Key::B => self.phase = Phase::Group,
            Key::A => {
                let at = usize::try_from(2 * (self.wy + self.w_above) + self.wx).unwrap_or(0);
                let word = self.list.get(at).copied().unwrap_or(EMPTY);
                let place = self.selected_place();
                self.words[place] = word;
                self.phase = Phase::Field;
            }
            Key::Up => {
                if self.wy + self.w_above > 0 {
                    if self.wy > 0 {
                        self.wy -= 1;
                    } else {
                        self.w_above -= 1;
                    }
                    self.move_word_x_to_max_col();
                }
            }
            Key::Down => {
                if self.wy + self.w_above < num_rows {
                    if self.wy < 3 {
                        self.wy += 1;
                    } else {
                        self.w_above += 1;
                    }
                    self.move_word_x_to_max_col();
                }
            }
            Key::Left => {
                self.wx = if self.wx > 0 { self.wx - 1 } else { 1 };
                self.move_word_x_to_max_col();
            }
            Key::Right => {
                if self.wx < 1 {
                    self.wx += 1;
                    if self.word_x_too_far_right() {
                        self.wx = 0;
                    }
                } else {
                    self.wx = 0;
                }
            }
            Key::Start => {
                if self.w_above > 0 {
                    self.w_above = if self.w_above > 3 { self.w_above - 4 } else { 0 };
                }
            }
            Key::Select => {
                if self.w_above <= num_rows - 4 {
                    self.w_above += 4;
                    if self.w_above > num_rows - 3 {
                        self.w_above = num_rows - 3;
                    }
                    self.move_word_x_to_max_col();
                }
            }
        }
    }

    /// What the player is shown now.
    pub fn out(&self, data: &Data, state: &State) -> Out {
        let row = |s: &str| Row { left: s.to_string(), right: String::new() };
        let yes_no = |line: String, back: usize| Out::List(Listing { rows: vec![row("YES"), row("NO")], start: 0, scrolls: false, back: Some(back as u16), lines: vec![line] });
        match self.phase {
            Phase::Done => Out::Done,
            Phase::Quit => yes_no("Quit editing?".into(), 1),
            Phase::DeleteAll => yes_no("All the text being edited will\nbe deleted. Is that okay?".into(), 1),
            Phase::Confirm => {
                let (first, second) = match self.kind {
                    TYPE_PROFILE => ("Your profile", "is as shown. Okay?"),
                    _ => ("The answer", "is as shown. Okay?"),
                };
                yes_no(format!("{first}\n{}\n{second}", self.phrase()), 1)
            }
            _ => Out::Screen(self.view(data, state)),
        }
    }

    /// The screen as the part that draws it needs it (ShouldDrawECUpArrow and ShouldDrawECDownArrow for the arrows).
    pub fn view(&self, data: &Data, state: &State) -> View {
        let _ = (data, state);
        let places: Vec<String> = self.words.iter().map(|w| if *w == EMPTY { String::new() } else { self.table.text_of(*w) }).collect();
        let cells: Vec<String> = if !self.alpha {
            self.groups.iter().map(|g| self.table.groups.get(&g.to_string()).map_or(String::new(), |g| g.name.clone())).collect()
        } else {
            let mut cells = Vec::new();
            for row in ALPHABET {
                for (x, l) in row.iter().enumerate() {
                    cells.push(match *l {
                        0 if x == 6 => "OTHERS".to_string(),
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
        View {
            phase: self.phase,
            title: if self.kind == TYPE_PROFILE { "PROFILE".into() } else { "QUESTIONNAIRE".into() },
            instructions: self.instructions(),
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
        }
    }

    /// A question was answered with its row (0 YES, 1 NO; B answers NO).
    pub fn answer(&mut self, value: u16, _data: &Data, state: &mut State) {
        let yes = value == 0;
        match self.phase {
            Phase::Confirm => {
                if yes {
                    // OK: the phrase is kept (the profile in the save); the answer is whether it changed.
                    self.result = u16::from(self.words != self.opened_with);
                    self.committed = true;
                    if self.kind == TYPE_PROFILE {
                        state.easy_chat_profile = self.words.clone();
                    }
                    self.phase = Phase::Done;
                } else {
                    self.phase = self.back;
                }
            }
            Phase::Quit => {
                if yes {
                    self.result = 0;
                    self.phase = Phase::Done;
                } else {
                    self.phase = self.back;
                }
            }
            Phase::DeleteAll => {
                if yes {
                    self.words = vec![EMPTY; self.words.len()];
                }
                self.phase = Phase::Footer;
            }
            _ => {}
        }
    }

    /// CompareProfileResponseWithPassphrase, CompareQuestionnaireResponseWithPassphrase: 0 when the places hold the story's words, else 1.
    pub fn passphrase_answer(&self) -> u16 {
        u16::from(self.words != self.passphrase)
    }
}

/// What the player is shown now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// A yes/no question: the field's own list.
    List(Listing),
    /// The screen itself (fields, footer, groups or words).
    Screen(View),
    Done,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(kind: u16) -> (Flow, Data, State) {
        let data = Data::source();
        let state = State::new(&data, 1, 1);
        (Flow::new(kind, &data, &state).unwrap(), data, state)
    }

    fn press(f: &mut Flow, keys: &[Key], data: &Data, state: &State) {
        for k in keys {
            f.press(*k, data, state);
        }
    }

    /// The groups offered follow FireRed's rules: with nothing seen and the game not cleared, the sixteen word groups TRAINER to ADJECTIVES
    /// (no POKéMON); a seen Pokemon adds POKéMON and lists only it; clearing the game adds EVENTS and the two MOVE groups; the National
    /// POKeDEX adds POKéMON2.
    #[test]
    fn the_groups_offered_follow_what_the_player_has_done() {
        let (mut f, data, mut state) = flow(TYPE_PROFILE);
        assert_eq!(f.groups, (1..=0x10).collect::<Vec<u16>>());
        let abra = data.ids["SPECIES_ABRA"];
        state.pokedex.set_seen(abra, 0).unwrap();
        state.events.flag_set(FLAG_GAME_CLEAR);
        state.events.flag_set(FLAG_NATIONAL_DEX);
        f.groups = f.offered(&data, &state);
        assert_eq!(f.groups.first(), Some(&GROUP_POKEMON));
        assert_eq!(&f.groups[f.groups.len() - 4..], [GROUP_EVENTS, GROUP_MOVE_1, GROUP_MOVE_2, GROUP_POKEMON_2]);
        assert_eq!(f.listed(GROUP_POKEMON, &data, &state), vec![(f.table.groups["21"].words[0].value, "ABRA".to_string())]);
    }

    /// HandleJoypad_SelectField and _SelectFooter: the four places in two columns and two rows wrap on every side, the row below the last
    /// is the footer (DELETE ALL, CANCEL, OK), which wraps sideways, goes up into the places and down to the first row.
    #[test]
    fn the_places_and_the_footer_move_as_firered_s_do() {
        let (mut f, data, state) = flow(TYPE_PROFILE);
        assert_eq!((f.phase, f.col, f.row), (Phase::Field, 0, 0));
        press(&mut f, &[Key::Left], &data, &state);
        assert_eq!((f.col, f.row), (1, 0), "left of the first column wraps to the last");
        press(&mut f, &[Key::Right], &data, &state);
        assert_eq!((f.col, f.row), (0, 0));
        press(&mut f, &[Key::Up], &data, &state);
        assert_eq!((f.phase, f.col, f.row), (Phase::Footer, 0, 2), "up from the top wraps to the footer");
        press(&mut f, &[Key::Left], &data, &state);
        assert_eq!(f.col, 2, "the footer wraps sideways: left of DELETE ALL is OK");
        press(&mut f, &[Key::Right], &data, &state);
        assert_eq!(f.col, 0);
        press(&mut f, &[Key::Down], &data, &state);
        assert_eq!((f.phase, f.row), (Phase::Field, 0), "down from the footer is the first row");
        press(&mut f, &[Key::Down, Key::Down], &data, &state);
        assert_eq!((f.phase, f.row), (Phase::Footer, 2), "down from the last row is the footer");
        press(&mut f, &[Key::Right, Key::Up], &data, &state);
        assert_eq!((f.phase, f.col, f.row), (Phase::Field, 1, 1), "up from the footer's CANCEL is the place above it");
    }

    /// The group grid (two columns, four rows at a time, the rows above scroll) and its blue box: with every group offered (22 here) the cursor
    /// scrolls after the fourth row, leaving the grid on the right or the left goes to the blue box (MODE, DELETE, CANCEL), which wraps in its
    /// three rows and re-enters the grid on the row below, and SELECT changes to ABC mode.
    #[test]
    fn the_group_grid_scrolls_and_the_blue_box_has_its_three_buttons() {
        let (mut f, data, mut state) = flow(TYPE_PROFILE);
        state.pokedex.set_seen(data.ids["SPECIES_ABRA"], 0).unwrap();
        state.events.flag_set(FLAG_GAME_CLEAR);
        state.events.flag_set(FLAG_NATIONAL_DEX);
        f.groups = f.offered(&data, &state);
        assert_eq!(f.groups.len(), 21);
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!((f.phase, f.gx, f.gy, f.g_above), (Phase::Group, 0, 0, 0));
        press(&mut f, &[Key::Down, Key::Down, Key::Down, Key::Down], &data, &state);
        assert_eq!((f.gy, f.g_above), (3, 1), "the fourth step down scrolls a row");
        press(&mut f, &[Key::Up, Key::Up, Key::Up, Key::Up], &data, &state);
        assert_eq!((f.gy, f.g_above), (0, 0), "and up again");
        // The last row (the 11th) holds one group: the cursor's column is pulled back to it.
        press(&mut f, &[Key::Down; 9], &data, &state);
        assert_eq!(f.gy + f.g_above, 9);
        f.gx = 1;
        f.press(Key::Down, &data, &state);
        assert_eq!(f.gy + f.g_above, 10);
        assert_eq!(f.gx, 0, "the eleventh row has one group, in the left column");
        // Left of the grid is the blue box, on the row above the one the cursor was on.
        let before = f.gy;
        press(&mut f, &[Key::Left], &data, &state);
        assert_eq!((f.gx, f.gy), (-1, before - 1));
        f.gy = 0;
        press(&mut f, &[Key::Up], &data, &state);
        assert_eq!(f.gy, 2, "the blue box wraps: up from MODE is CANCEL");
        press(&mut f, &[Key::Down], &data, &state);
        assert_eq!(f.gy, 0, "down from CANCEL is MODE");
        // A on MODE, and SELECT, change to ABC.
        press(&mut f, &[Key::A], &data, &state);
        assert!(f.alpha && (f.gx, f.gy, f.g_above) == (0, 0, 0));
        press(&mut f, &[Key::Select], &data, &state);
        assert!(!f.alpha);
        // A on CANCEL leaves the groups.
        f.gx = -1;
        f.gy = 2;
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Field);
    }

    /// ABC mode (sAlphabetLayout): A to F then OTHERS on the first row, G to L on the second (OTHERS' place is not reachable), M to S and T to Z
    /// below; a letter lists its words (each of its lines once); OTHERS lists the marks. A word is put in the place with A.
    #[test]
    fn abc_mode_lists_the_words_of_a_letter_and_others() {
        let (mut f, data, state) = flow(TYPE_PROFILE);
        press(&mut f, &[Key::A, Key::Select], &data, &state);
        assert!(f.alpha);
        // The letter A.
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Word);
        let a_words: Vec<String> = f.list.iter().map(|v| f.table.text_of(*v)).collect();
        assert!(a_words.iter().all(|w| w.starts_with('A') || w.starts_with('a')), "{a_words:?}");
        assert!(a_words.len() > 50, "{}", a_words.len());
        press(&mut f, &[Key::B], &data, &state);
        assert_eq!(f.phase, Phase::Group);
        // Right six times from A is OTHERS (row 0, column 6); row 1 stops at column 5.
        press(&mut f, &[Key::Right; 6], &data, &state);
        assert_eq!((f.gx, f.gy, f.selected_letter()), (6, 0, 0));
        press(&mut f, &[Key::Down], &data, &state);
        assert_eq!((f.gx, f.gy), (5, 1), "the second row has six letters");
        press(&mut f, &[Key::Down], &data, &state);
        assert_eq!((f.gx, f.gy, f.selected_letter()), (5, 2, 18));
        // The others: marks.
        f.gx = 6;
        f.gy = 0;
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Word);
        // FireRed's ten marks (sEasyChatWordsByLetter_Others), less EC_WORD_1_HIT_KO_EXCL: it is in EC_GROUP_TRENDY_SAYING, which IsECGroupUnlocked
        // never unlocks (easy_chat.c), so PopulateAlphabeticalGroups leaves it out in every state.
        assert!(f.list.iter().all(|v| v >> 9 != 20), "no word of TRENDY SAYING");
        assert_eq!(f.list.len(), 9, "OTHERS lists the marks of the groups offered");
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Field);
        assert_eq!(f.words[0], f.table.value("EC_WORD_EXCL"));
    }

    /// The word list: two columns, four rows at a time; DOWN scrolls after the fourth row; START and SELECT page up and down by four rows;
    /// the cursor's column is pulled back on a last row of one word; RIGHT from the second column wraps to the first.
    #[test]
    fn the_word_list_pages_by_four_rows() {
        let (mut f, data, state) = flow(TYPE_PROFILE);
        // GREETINGS (group 4): the row index of it in the offered groups is 3.
        press(&mut f, &[Key::A, Key::Down, Key::Down, Key::Down, Key::Right], &data, &state);
        assert_eq!((f.gx, f.gy), (1, 3));
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Word);
        let n = f.list.len() as i32;
        assert!(n > 20, "{n}");
        let rows = (n - 1) / 2;
        press(&mut f, &[Key::Down, Key::Down, Key::Down, Key::Down], &data, &state);
        assert_eq!((f.wy, f.w_above), (3, 1));
        press(&mut f, &[Key::Select], &data, &state);
        assert_eq!(f.w_above, (1 + 4).min(rows - 3));
        press(&mut f, &[Key::Start], &data, &state);
        assert_eq!(f.w_above, 1_i32.max(0), "START pages up by four, to the top at the least: {}", f.w_above);
        press(&mut f, &[Key::Start], &data, &state);
        assert_eq!(f.w_above, 0);
        f.wx = 1;
        press(&mut f, &[Key::Right], &data, &state);
        assert_eq!(f.wx, 0, "right of the second column is the first");
        press(&mut f, &[Key::Left], &data, &state);
        assert_eq!(f.wx, 1, "left of the first is the second");
    }

    /// The profile starts as FireRed's default words, a place is filled through its group and its word, START and YES keep it in the save
    /// (and answer that it changed), the passphrase is told from any other phrase, and B then YES keeps nothing; with every place empty OK
    /// asks "Quit editing?" (Confirm_CreateYesNoMenu); NO goes back to the state the question came from; DELETE ALL empties the places.
    #[test]
    fn a_profile_is_made_through_the_groups_and_kept_on_ok() {
        let (mut f, data, mut state) = flow(TYPE_PROFILE);
        assert_eq!(f.phrase(), "I AM A\nPOKéMON FRIEND");
        // The first place, the group MISC. (the 15th of the 16), its first word.
        press(&mut f, &[Key::A], &data, &state);
        for _ in 0..7 {
            press(&mut f, &[Key::Down], &data, &state);
        }
        // Row 7 holds MISC. in its right column (groups 15 and 16 are the 8th row).
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!(f.phase, Phase::Word);
        let first = f.list[0];
        press(&mut f, &[Key::A], &data, &state);
        assert_eq!((f.phase, f.words[0]), (Phase::Field, first));
        // START, YES.
        press(&mut f, &[Key::Start], &data, &state);
        assert_eq!(f.phase, Phase::Confirm);
        f.answer(1, &data, &mut state);
        assert_eq!(f.phase, Phase::Field, "NO goes back to the fields");
        press(&mut f, &[Key::Start], &data, &state);
        f.answer(0, &data, &mut state);
        assert!(f.done() && f.committed && f.result == 1 && f.passphrase_answer() == 1);
        assert_eq!(state.easy_chat_profile, f.words);
        // B, YES on a fresh screen: nothing changes and the answer is 0.
        let (mut g, data, mut state) = flow(TYPE_PROFILE);
        press(&mut g, &[Key::B], &data, &state);
        assert_eq!(g.phase, Phase::Quit);
        g.answer(0, &data, &mut state);
        assert!(g.done() && !g.committed && g.result == 0 && state.easy_chat_profile.is_empty());
        // DELETE ALL (footer, A, YES) empties the places and stays on the footer; OK then asks to quit.
        let (mut h, data, mut state) = flow(TYPE_PROFILE);
        press(&mut h, &[Key::Up, Key::A], &data, &state);
        assert_eq!(h.phase, Phase::DeleteAll);
        h.answer(0, &data, &mut state);
        assert!(h.words.iter().all(|w| *w == EMPTY) && h.phase == Phase::Footer);
        press(&mut h, &[Key::Start], &data, &state);
        assert_eq!(h.phase, Phase::Quit, "OK with nothing in any place asks to quit");
        h.answer(1, &data, &mut state);
        assert_eq!(h.phase, Phase::Footer, "NO goes back to the state it came from");
    }

    /// The passphrase is the story's four words, however the screen was left.
    #[test]
    fn the_passphrase_is_told_from_other_phrases() {
        let (mut f, _, _) = flow(TYPE_PROFILE);
        assert_eq!(f.passphrase_answer(), 1);
        f.words = ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| f.table.value(n)).collect();
        assert_eq!(f.passphrase_answer(), 0);
        assert_eq!(f.phrase(), "MYSTERY EVENT\nIS EXCITING");
    }
}
