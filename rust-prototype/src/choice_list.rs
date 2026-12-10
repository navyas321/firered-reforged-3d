//! One list part for every choice a script asks (0.10.1, design LISTS-one-part-for-every-choice.md, LP-1 to LP-12):
//! FireRed's `multichoice`, `multichoicedefault`, `multichoicegrid`, `yesnobox` and `special ListMenu`. The rows come
//! from FireRed's own files through the importer (tools/import_core.py, `choice_lists` in data/core.json); the rules are
//! in `ChoiceList`, one state type for all of them; the drawing (ui_parts.rs `choice_panel`, choice_screen.rs) only reads
//! it. Nothing about a list is written by hand here: the rows, the counts and the places are FireRed's.
//!
//! Where each rule comes from (D = the decompilation, src/):
//! - multichoice, multichoicedefault: script_menu.c 695-711 (the commands), 713-752 (DrawVerticalMultichoiceMenu: the
//!   cursor starts on `initPos`, 0 when it is not a row), 803-843 (Task_MultichoiceMenu_HandleInput: wrap only when the set
//!   has more than 3 rows, B answers 127 unless the flag's bit 0 is set), scrcmd.c 1427-1462.
//! - multichoicegrid: script_menu.c 915-975, menu.c 654-713 (MultichoiceGrid_MoveCursorIfValid) and 753-792
//!   (Menu_ProcessInputGridLayout).
//! - yesnobox: script_menu.c 864-912, new_menu_helpers.c 48-57 and 648-651 (the window is fixed), menu.c 531-552.
//! - special ListMenu and ReturnToListMenu: field_specials.c 1164-1255, 1407-1482, list_menu.c 166-214 and 438-556.
use serde::Deserialize;

/// SCR_MENU_CANCEL (constants/menu.h 4): what B answers.
pub const SCR_MENU_CANCEL: u16 = 127;
/// VAR_RESULT: where every list writes its answer.
pub const VAR_RESULT: u16 = 0x800d;
/// VAR_0x8004: the list `special ListMenu` shows.
pub const VAR_0X8004: u16 = 0x8004;

/// FireRed's screen is 30 by 20 tiles of 8 pixels; the scripts' places and the clamps are in tiles.
pub const TILES_ACROSS: f32 = 30.;
pub const TILES_DOWN: f32 = 20.;
/// The right edge no list's window passes: `if (left + width > 28) left = 28 - width` for a multichoice (its window is one
/// tile in, script_menu.c 739-740, 1193-1198) and `if (left + width > 29) left = 29 - width` for a ListMenu
/// (field_specials.c 1349-1350): both end at tile 29.
pub const RIGHT_EDGE_TILE: f32 = 29.;
/// The yes / no window's place (new_menu_helpers.c 48-57: tilemapLeft 21, tilemapTop 9). `yesnobox x, y` reads its two
/// numbers and `ScriptMenu_YesNo(unused, stuff)` ignores them (script_menu.c 864-875).
pub const YES_NO_AT: (u8, u8) = (21, 9);

/// A row: the text at its left and, where FireRed moves the pen with `{CLEAR_TO n}`, the text at its right (a price, the
/// coins). tools/import_core.py splits it (LP-2).
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub left: String,
    #[serde(default)]
    pub right: String,
}

/// A multichoice set (sMultichoiceLists, script_menu.c 497-567).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Set {
    pub id: u8,
    pub name: String,
    pub rows: Vec<Row>,
}

/// A ListMenu list (ListMenu, field_specials.c 1164-1255): rows shown at once, the total, the window's tile left and top,
/// and whether it stays open after a pick (the list is then suspended, not closed).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Menu {
    pub id: u8,
    pub name: String,
    pub shown: u8,
    pub total: u8,
    pub left: u8,
    pub top: u8,
    pub stays_open: bool,
    pub rows: Vec<Row>,
}

/// Every list, as the importer wrote them.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Lists {
    #[serde(default)]
    pub multichoice: Vec<Set>,
    #[serde(default)]
    pub list_menu: Vec<Menu>,
}

impl Lists {
    pub fn set(&self, id: u8) -> Option<&Set> {
        self.multichoice.iter().find(|s| s.id == id)
    }
    pub fn menu(&self, id: u16) -> Option<&Menu> {
        self.list_menu.iter().find(|m| u16::from(m.id) == id)
    }
}

/// What a script asks, as the runner hands it to the field (LP-12): one request for all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// `multichoice` (default row 0) and `multichoicedefault`: the script's place, the set, the row the cursor starts on and
    /// the flag byte (only its bit 0 decides whether B answers, script_menu.c 724-727).
    Multichoice { left: u8, top: u8, id: u8, default: u8, flag: u8 },
    /// `multichoicegrid`: the set laid out in `columns` columns; the flag is a plain bool here (script_menu.c 915-975).
    Grid { left: u8, top: u8, id: u8, columns: u8, flag: u8 },
    /// `yesnobox`: its two numbers are read and not used (see `YES_NO_AT`).
    YesNo { left: u8, top: u8 },
    /// `special ListMenu` with VAR_0x8004's list.
    ListMenu { id: u16 },
    /// `special ReturnToListMenu`: the suspended list takes its input again.
    ReturnToListMenu,
    /// `special CreatePCMenu`: the PC's list, whose rows the flags decide (pc_menu.rs); the field makes it.
    PcMenu,
    /// `special ShowDaycareLevelMenu`: the two Pokemon of Four Island's Day Care and their levels, and EXIT (daycare.c 1531); the field makes it.
    DaycareMenu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Multichoice,
    Grid,
    YesNo,
    ListMenu,
}

/// Open: takes the input. Suspended: stays drawn without its arrows and takes none while the script speaks (LP-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Open,
    Suspended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
}

/// What a press did to the list's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// The script's answer (VAR_RESULT). `closes`: the list goes (false: it is suspended and stays drawn).
    Answer { value: u16, closes: bool },
}

/// What the prompt bar names while the list is open (LP-6): Choose, and Back only when B is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hints {
    pub choose: bool,
    pub back: bool,
}

/// What opening a request gives: a list, or at once an answer (an id FireRed does not know answers 127, LP-11).
#[derive(Clone, Debug, PartialEq)]
pub enum Opened {
    List(ChoiceList),
    Answer(u16),
}

/// One state type for every list: its rows, columns, rows shown, cursor, scroll, wrap, B and whether it is open (LP-3).
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceList {
    pub kind: Kind,
    pub rows: Vec<Row>,
    /// What each row answers: its index, except YES (1) and NO (0) of `yesnobox`.
    answers: Vec<u16>,
    pub columns: usize,
    /// Rows shown at once: all of them, but for a ListMenu list that scrolls.
    pub shown: usize,
    /// The first row shown (a ListMenu's `cursorPos`) and the cursor's row in the window (`itemsAbove`); for the lists that
    /// do not scroll `scroll` is 0 and `above` is the cursor.
    scroll: usize,
    above: usize,
    /// The cursor goes round at the ends (a multichoice of more than 3 rows).
    pub wrap: bool,
    /// What B answers; None when B is ignored.
    back: Option<u16>,
    stays_open: bool,
    pub phase: Phase,
    /// The window's top left in tiles of FireRed's 30 by 20 screen.
    pub at: (u8, u8),
}

impl ChoiceList {
    /// Opens what a script asked. `ReturnToListMenu` is the field's (it needs the list that is suspended).
    pub fn open(request: &Request, lists: &Lists) -> Result<Opened, String> {
        match *request {
            Request::Multichoice { left, top, id, default, flag } => {
                let set = lists.set(id).ok_or_else(|| format!("Unknown multichoice set {id}"))?;
                let n = set.rows.len();
                // Menu_InitCursorInternal (menu.c 266-282): a row that is not one starts on the first.
                let start = if usize::from(default) < n { usize::from(default) } else { 0 };
                Ok(Opened::List(Self {
                    kind: Kind::Multichoice,
                    rows: set.rows.clone(),
                    answers: (0..n as u16).collect(),
                    columns: 1,
                    shown: n,
                    scroll: 0,
                    above: start,
                    // CreateMCMenuInputHandlerTask (script_menu.c 792-796): wrap only when count > 3.
                    wrap: n > 3,
                    // `ignoreBpress &= 1`: only bit 0 decides (script_menu.c 724-727).
                    back: (flag & 1 == 0).then_some(SCR_MENU_CANCEL),
                    stays_open: false,
                    phase: Phase::Open,
                    at: (left.saturating_add(1), top.saturating_add(1)),
                }))
            }
            Request::Grid { left, top, id, columns, flag } => {
                let set = lists.set(id).ok_or_else(|| format!("Unknown multichoice set {id}"))?;
                let columns = usize::from(columns).max(1);
                // rowCount = count / columnCount (script_menu.c 932): a row that does not fill a line is not shown.
                let n = set.rows.len() / columns * columns;
                Ok(Opened::List(Self {
                    kind: Kind::Grid,
                    rows: set.rows[..n].to_vec(),
                    answers: (0..n as u16).collect(),
                    columns,
                    shown: n,
                    scroll: 0,
                    above: 0,
                    wrap: false,
                    back: (flag == 0).then_some(SCR_MENU_CANCEL),
                    stays_open: false,
                    phase: Phase::Open,
                    at: (left.saturating_add(1), top.saturating_add(1)),
                }))
            }
            Request::YesNo { .. } => {
                // gText_Yes and gText_No: the first two rows of the YES_NO set (script_menu.c 33-36).
                let set = lists.set(0).ok_or("Missing the YES_NO set")?;
                Ok(Opened::List(Self {
                    kind: Kind::YesNo,
                    rows: set.rows.clone(),
                    // YES answers TRUE and NO answers FALSE (script_menu.c 899-909), the other way round to set 0.
                    answers: vec![1, 0],
                    columns: 1,
                    shown: set.rows.len(),
                    scroll: 0,
                    above: 0,
                    wrap: false,
                    back: Some(0),
                    stays_open: false,
                    phase: Phase::Open,
                    at: YES_NO_AT,
                }))
            }
            Request::ListMenu { id } => {
                let Some(menu) = lists.menu(id) else { return Ok(Opened::Answer(SCR_MENU_CANCEL)) };
                Ok(Opened::List(Self {
                    kind: Kind::ListMenu,
                    rows: menu.rows.clone(),
                    answers: (0..menu.rows.len() as u16).collect(),
                    columns: 1,
                    shown: usize::from(menu.shown).min(menu.rows.len()).max(1),
                    scroll: 0,
                    above: 0,
                    wrap: false,
                    back: Some(SCR_MENU_CANCEL),
                    stays_open: menu.stays_open,
                    phase: Phase::Open,
                    at: (menu.left, menu.top),
                }))
            }
            Request::ReturnToListMenu => Err("ReturnToListMenu has no list of its own".into()),
            Request::PcMenu => Err("the PC's list is made by the field (pc_menu.rs)".into()),
            Request::DaycareMenu => Err("the Day Care's level list is made by the field (breeding.rs)".into()),
        }
    }

    /// A list of rows made at run time (the Centers' PC menu, the Seagallop's list: later pieces, LP-3): one column, B as
    /// given, the cursor on `start`.
    pub fn from_rows(rows: Vec<Row>, start: usize, back: Option<u16>, at: (u8, u8)) -> Self {
        let n = rows.len();
        Self {
            kind: Kind::Multichoice,
            rows,
            answers: (0..n as u16).collect(),
            columns: 1,
            shown: n,
            scroll: 0,
            above: if start < n { start } else { 0 },
            wrap: n > 3,
            back,
            stays_open: false,
            phase: Phase::Open,
            at,
        }
    }

    /// A list of rows made at run time that scrolls (the item storage's lists): `shown` rows at once, the cursor on `start`, the
    /// arrows at the ends; it never goes round (the ListMenu's rule), B as given.
    pub fn scrolling(rows: Vec<Row>, start: usize, back: Option<u16>, shown: usize, at: (u8, u8)) -> Self {
        let n = rows.len();
        let start = if start < n { start } else { 0 };
        let shown = shown.min(n).max(1);
        let scroll = (start + 1).saturating_sub(shown).min(n.saturating_sub(shown));
        Self {
            kind: Kind::ListMenu,
            rows,
            answers: (0..n as u16).collect(),
            columns: 1,
            shown,
            scroll,
            above: start - scroll,
            wrap: false,
            back,
            stays_open: false,
            phase: Phase::Open,
            at,
        }
    }

    /// The row the cursor is on.
    pub fn cursor(&self) -> usize {
        self.scroll + self.above
    }
    /// The first row shown and how many are shown (the window).
    pub fn window(&self) -> (usize, usize) {
        (self.scroll, self.shown)
    }
    pub fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }
    /// A grid's rows.
    pub fn grid_rows(&self) -> usize {
        self.rows.len() / self.columns.max(1)
    }
    /// Whether B answers.
    pub fn b_answers(&self) -> bool {
        self.back.is_some()
    }
    pub fn hints(&self) -> Hints {
        Hints { choose: self.is_open(), back: self.is_open() && self.back.is_some() }
    }
    /// The list's selection as one text, for the sound rule (menu_sounds.rs): the cursor sounds when it changes.
    pub fn selection(&self) -> String {
        format!("{}/{}/{:?}", self.scroll, self.above, self.phase)
    }
    /// Whether this is a two-row list with its direct keys: key 1 and key 2 answer YES and NO as before (LP-6).
    pub fn direct_keys(&self) -> bool {
        matches!(self.kind, Kind::Multichoice | Kind::YesNo) && self.rows.len() == 2
    }
    /// A key that names the list's layout and not where the cursor is: the same list drawn again keeps its place.
    pub fn layout(&self) -> String {
        format!("{:?}/{}/{:?}/{:?}", self.kind, self.columns, self.at, self.rows)
    }

    /// The arrows (LP-5; Task_CreateMenuRemoveScrollIndicatorArrowPair, field_specials.c 1485-1505): only for a list that
    /// shows fewer rows than it has, the up arrow when rows are above (the scroll is not 0) and the down arrow when rows are
    /// below (the scroll is less than total - shown); none while the list is suspended.
    pub fn arrows(&self) -> (bool, bool) {
        if self.kind != Kind::ListMenu || !self.is_open() || self.shown >= self.rows.len() {
            return (false, false);
        }
        (self.scroll > 0, self.scroll < self.rows.len() - self.shown)
    }

    /// The list takes its input again (`special ReturnToListMenu`, Task_SuspendListMenu 1456-1467): at the same row and
    /// scroll. False when the list was not suspended.
    pub fn resume(&mut self) -> bool {
        let was = self.phase == Phase::Suspended;
        self.phase = Phase::Open;
        was
    }

    /// The mouse points at a row of the window: the cursor goes there. True when it moved.
    pub fn point(&mut self, row: usize) -> bool {
        if !self.is_open() {
            return false;
        }
        let before = self.cursor();
        let row = row.min(self.rows.len().saturating_sub(1));
        match self.kind {
            // A list's window: the row is the one counted from its top.
            Kind::ListMenu => self.above = row.saturating_sub(self.scroll).min(self.shown - 1),
            _ => self.above = row,
        }
        self.cursor() != before
    }

    /// Key 1 or key 2 on a two-row list: that row answers at once (the direct keys the Yes/No had before, LP-6).
    pub fn direct(&mut self, row: usize) -> Outcome {
        if !self.is_open() || !self.direct_keys() || row >= self.rows.len() {
            return Outcome::Nothing;
        }
        self.above = row;
        self.press(Press::Confirm, false)
    }

    /// One press. `repeated`: the press is the held key's repeat, which stops at the end of a list that goes round (the
    /// repeat rule of menu_repeat.rs).
    pub fn press(&mut self, press: Press, repeated: bool) -> Outcome {
        if !self.is_open() {
            return Outcome::Nothing;
        }
        match press {
            Press::Confirm => {
                let at = self.cursor();
                let value = self.answers[at];
                // A list that stays open (BADGES, the wireless lecture's) is suspended by a pick that is not its last row;
                // its last row closes it (Task_ListMenuHandleInput, field_specials.c 1407-1439).
                let closes = !(self.kind == Kind::ListMenu && self.stays_open && at != self.rows.len() - 1);
                if !closes {
                    self.phase = Phase::Suspended;
                }
                Outcome::Answer { value, closes }
            }
            Press::Back => match self.back {
                Some(value) => Outcome::Answer { value, closes: true },
                None => Outcome::Nothing,
            },
            Press::Up | Press::Down | Press::Left | Press::Right => {
                match self.kind {
                    Kind::Grid => self.move_in_grid(press),
                    Kind::ListMenu => {
                        if matches!(press, Press::Up | Press::Down) {
                            self.move_in_list(press == Press::Down);
                        }
                    }
                    Kind::Multichoice | Kind::YesNo => {
                        if matches!(press, Press::Up | Press::Down) {
                            self.move_in_column(press == Press::Down, repeated);
                        }
                    }
                }
                Outcome::Nothing
            }
        }
    }

    /// Menu_MoveCursor and Menu_MoveCursorNoWrapAround (menu.c 306-334): the cursor goes round at the ends only when the
    /// list wraps (and not on a held key's repeat); otherwise it stays at the end.
    fn move_in_column(&mut self, down: bool, repeated: bool) {
        let last = self.rows.len().saturating_sub(1);
        let at = self.above;
        self.above = match (down, at) {
            (true, a) if a >= last => if self.wrap && !repeated { 0 } else { last },
            (true, a) => a + 1,
            (false, 0) => if self.wrap && !repeated { last } else { 0 },
            (false, a) => a - 1,
        };
    }

    /// MultichoiceGrid_MoveCursorIfValid (menu.c 688-713), through Menu_ProcessInputGridLayout (menu.c 753-792): a step
    /// that would leave the grid is not taken, and so is not one onto a place past the last (cols * rows - 1).
    fn move_in_grid(&mut self, press: Press) {
        let (columns, rows) = (self.columns, self.grid_rows());
        let at = self.above;
        let moved = match press {
            Press::Left if at % columns > 0 => at - 1,
            Press::Right if at % columns + 1 < columns => at + 1,
            Press::Up if at / columns > 0 => at - columns,
            Press::Down if at / columns + 1 < rows => at + columns,
            _ => at,
        };
        if moved < self.rows.len() {
            self.above = moved;
        }
    }

    /// ListMenuChangeSelection with one step (list_menu.c 556-596) through ListMenuUpdateSelectedRowIndexAndScrollOffset
    /// (438-518): the cursor moves in the window until the middle row, then the list scrolls; it never goes round. These
    /// lists have no header rows, so the rule's header loops end at once.
    fn move_in_list(&mut self, down: bool) {
        let (max, total) = (self.shown, self.rows.len());
        if down {
            let new_row = if max == 1 { 0 } else { max / 2 + max % 2 };
            if self.scroll == total - max {
                if self.above < max - 1 {
                    self.above += 1;
                }
            } else if self.above < new_row {
                self.above += 1;
            } else {
                self.scroll += 1;
                self.above = new_row;
            }
        } else {
            let new_row = if max == 1 { 0 } else { max - (max / 2 + max % 2) - 1 };
            if self.scroll == 0 {
                self.above = self.above.saturating_sub(1);
            } else if self.above > new_row {
                self.above -= 1;
            } else {
                self.scroll -= 1;
                self.above = new_row;
            }
        }
    }
}

/// Where a list's panel stands, in the screen's own units (LP-4): its top left at the script's place (tiles of the 30 by 20
/// screen), moved left only as far as its right edge stays within tile 29 (FireRed's clamp) and up only as far as needed to
/// be clear of the text box at the bottom, never past the screen's left or top. `size` is the panel's width and height,
/// `clear_bottom` the height the text box takes from the bottom.
pub fn place(at: (u8, u8), size: (f32, f32), screen: (f32, f32), clear_bottom: f32) -> (f32, f32) {
    let want = (f32::from(at.0) / TILES_ACROSS * screen.0, f32::from(at.1) / TILES_DOWN * screen.1);
    let right = RIGHT_EDGE_TILE / TILES_ACROSS * screen.0;
    let x = want.0.min(right - size.0).max(0.);
    let y = want.1.min(screen.1 - clear_bottom - size.1).max(0.);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{Data as Field, Host, Step, Vm};

    fn lists() -> Lists {
        crate::core::Data::source().choice_lists
    }
    fn list(request: &Request) -> ChoiceList {
        match ChoiceList::open(request, &lists()).unwrap() {
            Opened::List(l) => l,
            Opened::Answer(a) => panic!("{request:?} answered {a} at once"),
        }
    }
    fn set_request(id: u8, flag: u8) -> Request {
        Request::Multichoice { left: 0, top: 0, id, default: 0, flag }
    }

    /// LP-1 and LP-2 as the game holds them: 65 sets, 210 rows, 7 lists, and the rows' two texts.
    #[test]
    fn every_set_and_list_is_in_the_data_with_its_rows_split() {
        let lists = lists();
        // 65 are FireRed's; the 66th is the game's own (PX-4, added_items::add_prize_list: set 14 with PINSIR, one row more).
        assert_eq!(lists.multichoice.len(), 66);
        assert_eq!(lists.multichoice.iter().map(|s| s.rows.len()).sum::<usize>(), 217);
        let both = lists.set(crate::added_items::PRIZES_BOTH_SET).unwrap();
        let names: Vec<&str> = both.rows.iter().map(|r| r.left.as_str()).collect();
        assert_eq!(&names[..6], ["ABRA", "CLEFAIRY", "DRATINI", "PINSIR", "SCYTHER", "PORYGON"]);
        assert_eq!(lists.list_menu.len(), 7);
        for (i, set) in lists.multichoice.iter().enumerate() {
            assert_eq!(usize::from(set.id), i);
        }
        let row = |set: u8, i: usize| lists.set(set).unwrap().rows[i].clone();
        assert_eq!(row(0, 0), Row { left: "YES".into(), right: String::new() });
        assert_eq!(row(13, 0), Row { left: "BICYCLE".into(), right: "\u{e000}1,000,000".into() });
        assert_eq!(row(14, 4), Row { left: "PORYGON".into(), right: "9,999 COINS".into() });
        assert_eq!(row(27, 0), Row { left: "50 COINS".into(), right: "\u{e000}1,000".into() });
        assert_eq!(lists.menu(5).unwrap().rows[0], Row { left: "ENERGYPOWDER".into(), right: "50".into() });
        for text in lists.multichoice.iter().flat_map(|s| &s.rows).chain(lists.list_menu.iter().flat_map(|m| &m.rows)) {
            for part in [&text.left, &text.right] {
                assert!(!part.contains(['{', '}']) && part.trim() == part, "{text:?}");
            }
        }
    }

    /// LP-13 (b): every set. The cursor reaches every row and each row answers its own index; B answers 127 exactly where
    /// the flag's bit 0 allows; the cursor goes round exactly when the set has more than 3 rows.
    #[test]
    fn every_set_reaches_every_row_and_follows_the_wrap_and_b_rules() {
        let lists = lists();
        for set in &lists.multichoice {
            let n = set.rows.len();
            for flag in [0u8, 1, 2, 3] {
                let mut l = list(&set_request(set.id, flag));
                assert_eq!((l.cursor(), l.wrap), (0, n > 3), "{} {flag}", set.name);
                // Down through the rows, then once more: round to the first, or the last again.
                for row in 0..n {
                    assert_eq!(l.cursor(), row, "{} reaches row {row}", set.name);
                    let mut c = l.clone();
                    assert_eq!(c.press(Press::Confirm, false), Outcome::Answer { value: row as u16, closes: true }, "{} row {row}", set.name);
                    l.press(Press::Down, false);
                }
                assert_eq!(l.cursor(), if n > 3 { 0 } else { n - 1 }, "{} goes round only when it has more than 3 rows", set.name);
                l.press(Press::Up, false);
                let up_from_end = if n > 3 { n - 1 } else { n.saturating_sub(2) };
                assert_eq!(l.cursor(), up_from_end, "{} up", set.name);
                // B: 127 unless bit 0 of the flag is set (bit 1, the Quest Log's, means nothing here).
                let back = l.press(Press::Back, false);
                if flag & 1 == 0 {
                    assert_eq!(back, Outcome::Answer { value: 127, closes: true }, "{} flag {flag}", set.name);
                } else {
                    assert_eq!(back, Outcome::Nothing, "{} flag {flag}", set.name);
                }
                // A held key's repeat stops at the end instead of going round.
                let mut r = list(&set_request(set.id, flag));
                r.press(Press::Up, true);
                assert_eq!(r.cursor(), 0, "{} a repeat does not wrap", set.name);
            }
        }
    }

    /// A multichoice's cursor starts on the script's row, held inside the list.
    #[test]
    fn the_cursor_starts_on_the_default_row() {
        for (set, default, want) in [(31u8, 4u8, 4usize), (31, 0, 0), (42, 2, 2), (20, 1, 1), (31, 9, 0), (31, 6, 0)] {
            let l = list(&Request::Multichoice { left: 0, top: 0, id: set, default, flag: 0 });
            assert_eq!(l.cursor(), want, "set {set} default {default}");
        }
    }

    /// LP-9: the school blackboard is 3 by 2; the cursor's moves are menu.c's MoveCursorIfValid (no wrap), the answer is
    /// the index counted row by row; B answers 127 unless the flag says no.
    #[test]
    fn the_blackboard_is_three_by_two_and_moves_as_the_grid_does() {
        let request = Request::Grid { left: 7, top: 1, id: 15, columns: 3, flag: 0 };
        let mut l = list(&request);
        assert_eq!((l.columns, l.grid_rows(), l.rows.len(), l.at), (3, 2, 6, (8, 2)));
        // Every place is reached and answers its own index.
        let mut seen = Vec::new();
        for want in 0..6usize {
            let mut walk = list(&request);
            let (row, col) = (want / 3, want % 3);
            for _ in 0..row {
                walk.press(Press::Down, false);
            }
            for _ in 0..col {
                walk.press(Press::Right, false);
            }
            assert_eq!(walk.cursor(), want);
            seen.push(walk.press(Press::Confirm, false));
        }
        assert_eq!(seen, (0..6).map(|v| Outcome::Answer { value: v, closes: true }).collect::<Vec<_>>());
        // No wrap: left of the first column, right of the last, above the first row and below the last stay.
        l.press(Press::Left, false);
        l.press(Press::Up, false);
        assert_eq!(l.cursor(), 0);
        for _ in 0..5 {
            l.press(Press::Right, false);
            l.press(Press::Down, false);
        }
        assert_eq!(l.cursor(), 5);
        assert_eq!(l.press(Press::Back, false), Outcome::Answer { value: 127, closes: true });
        assert_eq!(list(&Request::Grid { left: 7, top: 1, id: 15, columns: 3, flag: 1 }).press(Press::Back, false), Outcome::Nothing);
        // A set that does not fill its lines shows only the full ones (rowCount = count / columnCount).
        let odd = list(&Request::Grid { left: 0, top: 0, id: 1, columns: 2, flag: 0 });
        assert_eq!((odd.rows.len(), odd.grid_rows()), (4, 2));
    }

    /// LP-10: the yes / no is FireRed's YES and NO rows with the cursor on YES; YES answers 1, NO 0, and B answers NO. Set
    /// 0 as a multichoice answers the other way round (YES 0, NO 1, B 127) and both are kept.
    #[test]
    fn the_yes_no_and_set_zero_keep_their_two_orders() {
        let mut yes = list(&Request::YesNo { left: 20, top: 8 });
        assert_eq!((yes.rows[0].left.as_str(), yes.rows[1].left.as_str(), yes.cursor(), yes.at), ("YES", "NO", 0, YES_NO_AT));
        assert_eq!(yes.clone().press(Press::Confirm, false), Outcome::Answer { value: 1, closes: true });
        assert_eq!(yes.clone().direct(1), Outcome::Answer { value: 0, closes: true });
        assert_eq!(yes.clone().direct(0), Outcome::Answer { value: 1, closes: true });
        yes.press(Press::Down, false);
        assert_eq!(yes.clone().press(Press::Confirm, false), Outcome::Answer { value: 0, closes: true });
        assert_eq!(yes.press(Press::Back, false), Outcome::Answer { value: 0, closes: true });
        let mut set0 = list(&set_request(0, 0));
        assert_eq!(set0.clone().press(Press::Confirm, false), Outcome::Answer { value: 0, closes: true });
        assert_eq!(set0.press(Press::Back, false), Outcome::Answer { value: 127, closes: true });
        // The nurse's flag is 2: B answers (127), as FireRed's own goodbye branch is reached by it.
        assert_eq!(list(&set_request(0, 2)).press(Press::Back, false), Outcome::Answer { value: 127, closes: true });
        // Only a two-row list has the direct keys.
        assert!(list(&set_request(0, 0)).direct_keys() && !list(&set_request(15, 0)).direct_keys());
        assert_eq!(list(&set_request(15, 0)).direct(1), Outcome::Nothing);
    }

    /// LP-11: every ListMenu list. The cursor reaches every row, the list scrolls from the middle row and never goes round,
    /// a pick answers its index, B answers 127, an unknown id answers 127 at once.
    #[test]
    fn every_list_menu_reaches_every_row_and_scrolls_from_the_middle() {
        let lists = lists();
        for menu in &lists.list_menu {
            let request = Request::ListMenu { id: u16::from(menu.id) };
            let mut l = list(&request);
            let (shown, total) = (usize::from(menu.shown), menu.rows.len());
            assert_eq!((l.shown, l.at, l.wrap), (shown, (menu.left, menu.top), false), "{}", menu.name);
            // Up at the top does nothing: no going round.
            l.press(Press::Up, false);
            assert_eq!(l.cursor(), 0, "{}", menu.name);
            for row in 0..total {
                assert_eq!(l.cursor(), row, "{} reaches row {row}", menu.name);
                let (scroll, count) = l.window();
                assert!(scroll <= row && row < scroll + count && scroll + count <= total, "{} row {row} is in its window {scroll}+{count}", menu.name);
                let mut c = l.clone();
                let closes = !menu.stays_open || row == total - 1;
                assert_eq!(c.press(Press::Confirm, false), Outcome::Answer { value: row as u16, closes }, "{} row {row}", menu.name);
                assert_eq!(c.phase, if closes { Phase::Open } else { Phase::Suspended }, "{} row {row}", menu.name);
                l.press(Press::Down, false);
            }
            l.press(Press::Down, false);
            assert_eq!(l.cursor(), total - 1, "{} does not go round at the end", menu.name);
            assert_eq!(l.press(Press::Back, false), Outcome::Answer { value: 127, closes: true }, "{}", menu.name);
            // Back up: the same walk the other way, never past the top.
            for row in (0..total - 1).rev() {
                l.press(Press::Up, false);
                assert_eq!(l.cursor(), row, "{} up to row {row}", menu.name);
            }
        }
        assert_eq!(ChoiceList::open(&Request::ListMenu { id: 99 }, &lists).unwrap(), Opened::Answer(127));
        assert_eq!(ChoiceList::open(&Request::ListMenu { id: 7 }, &lists).unwrap(), Opened::Answer(127));
    }

    /// The scroll's rule on BADGES (4 of 9 rows): the cursor moves to the middle row, then the list scrolls (list_menu.c
    /// 438-556): rows shown 4, so the cursor stops at the 3rd row of the window while the list moves under it.
    #[test]
    fn the_list_scrolls_with_the_cursor_on_the_middle_row() {
        let mut l = list(&Request::ListMenu { id: 0 });
        let at = |l: &ChoiceList| (l.window().0, l.cursor() - l.window().0);
        let mut walk = vec![at(&l)];
        for _ in 0..8 {
            l.press(Press::Down, false);
            walk.push(at(&l));
        }
        assert_eq!(walk, [(0, 0), (0, 1), (0, 2), (1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (5, 3)]);
        let mut back = vec![at(&l)];
        for _ in 0..8 {
            l.press(Press::Up, false);
            back.push(at(&l));
        }
        assert_eq!(back, [(5, 3), (5, 2), (5, 1), (4, 1), (3, 1), (2, 1), (1, 1), (0, 1), (0, 0)]);
    }

    /// LP-5: the arrows of a list that shows fewer rows than it has: up when rows are above, down when rows are below,
    /// none for a list that shows all its rows and none while the list is suspended.
    #[test]
    fn a_list_that_goes_on_shows_arrows() {
        let mut l = list(&Request::ListMenu { id: 0 });
        assert_eq!(l.arrows(), (false, true));
        for _ in 0..5 {
            l.press(Press::Down, false);
        }
        assert_eq!(l.arrows(), (true, true));
        for _ in 0..3 {
            l.press(Press::Down, false);
        }
        assert_eq!(l.arrows(), (true, false));
        // A pick that is not the last row suspends it: no arrows, no input; ReturnToListMenu brings both back at its row.
        let mut l = list(&Request::ListMenu { id: 0 });
        l.press(Press::Down, false);
        assert_eq!(l.press(Press::Confirm, false), Outcome::Answer { value: 1, closes: false });
        assert_eq!((l.arrows(), l.press(Press::Down, false), l.cursor()), ((false, false), Outcome::Nothing, 1));
        assert!(l.resume());
        assert_eq!((l.arrows(), l.cursor()), ((false, true), 1));
        // A set of 6 rows shows them all, so has none; the 4 of 4 list neither.
        assert_eq!(list(&set_request(31, 0)).arrows(), (false, false));
        assert_eq!(list(&Request::ListMenu { id: 4 }).arrows(), (false, false));
    }

    /// LP-4: the places. A multichoice and a grid stand one tile in from the script's numbers, a ListMenu at its own, the
    /// yes / no at FireRed's window; the right edge stops at tile 29 and the text box stays clear.
    #[test]
    fn a_panel_stands_where_firered_puts_it_and_stays_whole_and_clear() {
        assert_eq!(list(&set_request(0, 2)).at, (1, 1));
        assert_eq!(list(&Request::Multichoice { left: 19, top: 8, id: 0, default: 0, flag: 2 }).at, (20, 9));
        assert_eq!(list(&Request::Grid { left: 7, top: 1, id: 15, columns: 3, flag: 0 }).at, (8, 2));
        assert_eq!(list(&Request::ListMenu { id: 5 }).at, (16, 1));
        assert_eq!(list(&Request::YesNo { left: 20, top: 8 }).at, (21, 9));
        let screen = (1280., 720.);
        // Whole on the screen: a wide panel at the right goes left to tile 29, not past the edge.
        let (x, y) = place((20, 9), (500., 160.), screen, 150.);
        assert!((x - (29. / 30. * 1280. - 500.)).abs() < 0.01 && (y - 324.).abs() < 0.01, "{x} {y}");
        // A narrow one stays where the script puts it.
        let (x, y) = place((8, 2), (200., 100.), screen, 150.);
        assert!((x - 8. / 30. * 1280.).abs() < 0.01 && (y - 72.).abs() < 0.01, "{x} {y}");
        // Clear of the text box: a tall panel low on the screen goes up as far as needed, never past the top.
        let (_, y) = place((8, 15), (200., 200.), screen, 150.);
        assert!((y - (720. - 150. - 200.)).abs() < 0.01, "{y}");
        assert_eq!(place((8, 15), (200., 900.), screen, 150.).1, 0.);
    }

    /// The hints: Choose, and Back only where B answers.
    #[test]
    fn the_prompt_hints_follow_the_list() {
        assert_eq!(list(&set_request(15, 0)).hints(), Hints { choose: true, back: true });
        assert_eq!(list(&set_request(15, 1)).hints(), Hints { choose: true, back: false });
        assert_eq!(list(&Request::YesNo { left: 0, top: 0 }).hints().back, true);
        let mut l = list(&Request::ListMenu { id: 0 });
        l.press(Press::Confirm, false);
        assert_eq!(l.hints(), Hints { choose: false, back: false });
    }

    /// A script's own list and its own request: run each script until its first list request and return it.
    fn first_request(label: &str) -> Request {
        let field = Field::source();
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut vm = Vm::start(&field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
        for _ in 0..64 {
            match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                Step::End => break,
                Step::Host(Host::Choice(request)) => return request,
                Step::Host(Host::Special { destination, .. }) => {
                    state.events.var_set(destination.unwrap_or(VAR_RESULT), 0).unwrap();
                }
                _ => {}
            }
        }
        panic!("{label} asked no list")
    }

    /// LP-13 (b): the ten `multichoicedefault` uses of FireRed's scripts start on their row.
    #[test]
    fn the_ten_multichoicedefault_uses_start_on_their_row() {
        let uses = [
            ("CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom5F", 31u8, 0u8),
            ("CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom4F", 31, 1),
            ("CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom3F", 31, 2),
            ("CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom2F", 31, 3),
            ("CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom1F", 31, 4),
            ("RocketHideout_Elevator_EventScript_FloorSelectFromB1F", 42, 0),
            ("RocketHideout_Elevator_EventScript_FloorSelectFromB2F", 42, 1),
            ("RocketHideout_Elevator_EventScript_FloorSelectFromB4F", 42, 2),
            ("TrainerTower_Elevator_EventScript_FloorSelectFromRoof", 20, 0),
            ("TrainerTower_Elevator_EventScript_FloorSelectFromLobby", 20, 1),
        ];
        for (label, set, row) in uses {
            let request = first_request(label);
            assert_eq!(request, Request::Multichoice { left: 0, top: 0, id: set, default: row, flag: 0 }, "{label}");
            assert_eq!(list(&request).cursor(), usize::from(row), "{label}");
        }
    }

    /// LP-13 (c): the nurse's multichoice (flag 2) answers B with 127, which her script takes to her goodbye; the school
    /// blackboard's request is a 3-column grid at (7, 1).
    #[test]
    fn firereds_own_scripts_ask_the_lists_the_part_opens() {
        assert_eq!(
            first_request("ViridianCity_PokemonCenter_1F_EventScript_Nurse"),
            Request::Multichoice { left: 19, top: 8, id: 0, default: 0, flag: 2 }
        );
        assert_eq!(first_request("ViridianCity_School_EventScript_ChooseBlackboardTopic"), Request::Grid { left: 7, top: 1, id: 15, columns: 3, flag: 0 });
        assert_eq!(first_request("Route4_PokemonCenter_1F_EventScript_MagikarpSalesman"), Request::YesNo { left: 20, top: 8 });
        assert_eq!(first_request("CeruleanCity_House1_EventScript_BadgeGuy"), Request::ListMenu { id: 0 });
    }

    /// Runs a script the way the field runs it for its lists (field_screen.rs): each request opens the list through the part;
    /// `choose(n, list)` presses on the n-th list asked until it answers; the answer goes into VAR_RESULT; a list that stays
    /// open is suspended and `special ReturnToListMenu` gives it back. Returns the texts shown (their addresses), the lists
    /// asked (the row the cursor was on and the answer) and whether the script reached its end.
    fn run_lists(label: &str, choose: impl FnMut(usize, &mut ChoiceList) -> Outcome) -> (Vec<u32>, Vec<(usize, u16)>, bool) {
        let (shown, _, asked, ended) = run_lists_under(crate::core::Rules::firered(), label, choose);
        (shown, asked, ended)
    }

    /// The same under the rules given; also returns the text each message showed (the script's own, or the one a rule put in its place).
    fn run_lists_under(
        rules: crate::core::Rules,
        label: &str,
        mut choose: impl FnMut(usize, &mut ChoiceList) -> Outcome,
    ) -> (Vec<u32>, Vec<String>, Vec<(usize, u16)>, bool) {
        let (field, core) = (Field::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        state.rules = Some(rules);
        let mut vm = Vm::start(&field, label).unwrap();
        let (mut shown, mut texts, mut asked, mut suspended) = (Vec::new(), Vec::new(), Vec::new(), None::<ChoiceList>);
        for _ in 0..2048 {
            match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                Step::End => return (shown, texts, asked, true),
                Step::Budget => {}
                Step::Host(Host::Message(a)) => {
                    shown.push(a);
                    texts.push(match &vm.text_override {
                        Some((at, line)) if *at == a => line.clone(),
                        _ => field.text(a).unwrap_or_default().to_string(),
                    });
                }
                Step::Host(Host::Choice(request)) => {
                    let mut list = match request {
                        Request::ReturnToListMenu => {
                            let mut l = suspended.take().expect("a list is suspended");
                            assert!(l.resume());
                            l
                        }
                        _ => match ChoiceList::open(&request, &core.choice_lists).unwrap() {
                            Opened::List(l) => l,
                            Opened::Answer(v) => {
                                state.events.var_set(VAR_RESULT, v).unwrap();
                                continue;
                            }
                        },
                    };
                    let n = asked.len();
                    let Outcome::Answer { value, closes } = choose(n, &mut list) else { panic!("{label}: list {n} did not answer") };
                    state.events.var_set(VAR_RESULT, value).unwrap();
                    asked.push((list.cursor(), value));
                    if !closes {
                        suspended = Some(list);
                    }
                }
                Step::Host(Host::Special { destination, .. }) => {
                    state.events.var_set(destination.unwrap_or(VAR_RESULT), 0).unwrap();
                }
                Step::Host(_) => {}
            }
        }
        panic!("{label} did not end")
    }

    /// Moves the cursor to `row` with the list's own presses (down and up the rows, then along the line in a grid) and chooses.
    fn pick(list: &mut ChoiceList, row: usize) -> Outcome {
        let columns = list.columns.max(1);
        for _ in 0..64 {
            let at = list.cursor();
            if at == row {
                break;
            }
            let press = match (at / columns).cmp(&(row / columns)) {
                std::cmp::Ordering::Less => Press::Down,
                std::cmp::Ordering::Greater => Press::Up,
                std::cmp::Ordering::Equal if at < row => Press::Right,
                std::cmp::Ordering::Equal => Press::Left,
            };
            list.press(press, false);
        }
        assert_eq!(list.cursor(), row);
        list.press(Press::Confirm, false)
    }

    fn text(label: &str) -> u32 {
        Field::source().label(label).unwrap_or_else(|e| panic!("{e}"))
    }

    /// LP-13 (c): the Pokemon Center nurse. Her multichoice carries flag 2, so B answers 127 and her script says goodbye (and
    /// heals nobody); YES (row 0) heals, NO (row 1) says goodbye.
    #[test]
    fn the_nurse_with_b_says_goodbye_and_with_yes_heals() {
        let nurse = "ViridianCity_PokemonCenter_1F_EventScript_Nurse";
        let goodbye = text("Text_WeHopeToSeeYouAgain");
        let ask = |choose: &mut dyn FnMut(&mut ChoiceList) -> Outcome| {
            let (field, core) = (Field::source(), crate::core::Data::source());
            let mut state = crate::core::State::new(&core, 1, 2);
            let mut vm = Vm::start(&field, nurse).unwrap();
            let (mut shown, mut healed) = (Vec::new(), false);
            for _ in 0..512 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => break,
                    Step::Budget => {}
                    Step::Host(Host::Message(a)) => shown.push(a),
                    Step::Host(Host::Choice(request)) => {
                        let Opened::List(mut list) = ChoiceList::open(&request, &core.choice_lists).unwrap() else { panic!() };
                        let Outcome::Answer { value, .. } = choose(&mut list) else { panic!("no answer") };
                        state.events.var_set(VAR_RESULT, value).unwrap();
                    }
                    Step::Host(Host::Special { name, destination }) => {
                        healed |= name == "HealPlayerParty";
                        state.events.var_set(destination.unwrap_or(VAR_RESULT), 1).unwrap();
                    }
                    Step::Host(_) => {}
                }
            }
            (shown, healed)
        };
        let (shown, healed) = ask(&mut |l| l.press(Press::Back, false));
        assert!(shown.contains(&goodbye) && !healed, "B reaches her goodbye and heals nobody: {shown:?}");
        let (shown, healed) = ask(&mut |l| l.press(Press::Confirm, false));
        assert!(healed && shown.contains(&goodbye), "YES heals: {shown:?}");
        let (shown, healed) = ask(&mut |l| pick(l, 1));
        assert!(!healed && shown.contains(&goodbye), "NO says goodbye: {shown:?}");
    }

    /// LP-13 (c): the school blackboard. Each of its six rows reaches its own text and EXIT ends; B ends too.
    #[test]
    fn each_blackboard_row_reaches_its_own_text_and_exit_ends() {
        let start = "ViridianCity_School_EventScript_ChooseBlackboardTopic";
        let texts = ["ExplainSleep", "ExplainPoison", "ExplainParalysis", "ExplainBurn", "ExplainFreeze"];
        for (row, name) in texts.iter().enumerate() {
            let (shown, asked, ended) = run_lists(start, |n, l| if n == 0 { pick(l, row) } else { pick(l, 5) });
            assert!(ended, "{name}");
            assert!(shown.contains(&text(&format!("ViridianCity_School_Text_{name}"))), "row {row} reaches {name}: {shown:?}");
            assert_eq!(asked, [(row, row as u16), (5, 5)], "{name}: the board comes back, then EXIT");
        }
        let (shown, asked, ended) = run_lists(start, |_, l| pick(l, 5));
        assert!(ended && asked == [(5, 5)], "EXIT ends at once: {asked:?}");
        assert!(!texts.iter().any(|t| shown.contains(&text(&format!("ViridianCity_School_Text_{t}")))));
        let (_, asked, ended) = run_lists(start, |_, l| l.press(Press::Back, false));
        assert!(ended && asked == [(0, 127)], "B ends it: {asked:?}");
    }

    /// LP-13 (c): the badge guide. A badge is described, the list comes back at its row (suspended, then given back by
    /// ReturnToListMenu), another badge is described, EXIT ends; B ends it too.
    #[test]
    fn the_badge_guide_describes_a_badge_gets_the_list_back_and_exit_ends() {
        let start = "CeruleanCity_House1_EventScript_BadgeGuy";
        let (shown, asked, ended) = run_lists(start, |n, l| match n {
            0 => pick(l, 2),
            1 => {
                assert_eq!(l.cursor(), 2, "the list comes back at the same row");
                pick(l, 4)
            }
            _ => pick(l, 8),
        });
        assert!(ended);
        assert_eq!(asked, [(2, 2), (4, 4), (8, 8)]);
        assert!(shown.contains(&text("CeruleanCity_House1_Text_SpeedStatFly")), "THUNDERBADGE is described");
        assert!(shown.contains(&text("CeruleanCity_House1_Text_ComeVisitAnytime")), "EXIT ends with the guide's goodbye");
        let (_, asked, ended) = run_lists(start, |_, l| l.press(Press::Back, false));
        assert!(ended && asked == [(0, 127)]);
    }

    /// The badge guide under both rule sets, through the real script and list: FireRed's rules (BADGE STAT BOOSTS on) tell all eight badges in
    /// FireRed's own words; Modern's (off) drop the stat line of the four badges that raised a stat, which holds no longer, and keep the
    /// move each tells of, and FireRed's own words for the four that tell of obedience (the owner: a disobedience rule is built to hold them).
    #[test]
    fn the_badge_guide_tells_a_badge_by_the_rules_firereds_words_or_without_the_stat_lines() {
        let start = "CeruleanCity_House1_EventScript_BadgeGuy";
        let all = |n: usize, l: &mut ChoiceList| pick(l, if n < 8 { n } else { 8 });
        let labels = ["AttackStatFlash", "ObeyLv30Cut", "SpeedStatFly", "ObeyLv50Strength", "DefenseStatSurf", "ObeyLv70RockSmash", "SpStatsWaterfall", "AllMonsWillObeyYou"];
        let told = |rules| {
            let (at, said, asked, ended) = run_lists_under(rules, start, all);
            assert!(ended && asked.len() == 9, "{asked:?}");
            labels
                .iter()
                .map(|l| {
                    let a = text(&format!("CeruleanCity_House1_Text_{l}"));
                    said.iter().zip(&at).find(|(_, x)| **x == a).map(|(t, _)| t.clone()).unwrap_or_else(|| panic!("{l} is told"))
                })
                .collect::<Vec<String>>()
        };
        let field = Field::source();
        let firered = told(crate::core::Rules::firered());
        for (line, label) in firered.iter().zip(labels) {
            let own = field.text(text(&format!("CeruleanCity_House1_Text_{label}"))).unwrap();
            assert_eq!(line, own, "FireRed's rules: {label} in FireRed's own words");
        }
        let modern = told(crate::core::Rules::modern());
        for (i, label) in labels.iter().enumerate() {
            let stat = matches!(i, 0 | 2 | 4 | 6);
            if stat {
                assert!(!modern[i].contains("stat") && !modern[i].contains("increase") && !modern[i].contains("rise"), "Modern's rules: no stat line: {:?}", modern[i]);
                assert!(modern[i].contains(&format!("move{}n", chr_backslash())), "{:?} tells the move", modern[i]);
            } else {
                assert_eq!(modern[i], firered[i], "Modern's rules: {label} is FireRed's own words (obedience stays)");
            }
        }
        let moves = ["FLASH", "FLY", "SURF", "WATERFALL"];
        for (i, mv) in [0, 2, 4, 6].into_iter().zip(moves) {
            assert!(modern[i].contains(mv) && modern[i].contains("outside of battle"), "{:?}", modern[i]);
        }
    }

    fn chr_backslash() -> String {
        "\\".to_string()
    }

    /// LP-13 (c): one elevator's multichoicedefault runs to its end: the Celadon Dept. Store's, from the 4F, with the cursor on
    /// its own floor (row 1); EXIT (row 5) and B end it without a ride (a ride itself needs setdynamicwarp, not built).
    #[test]
    fn an_elevators_multichoicedefault_runs_to_its_end() {
        let start = "CeladonCity_DepartmentStore_Elevator_EventScript_FloorSelectFrom4F";
        let (_, asked, ended) = run_lists(start, |_, l| {
            assert_eq!(l.cursor(), 1, "the cursor starts on the floor the car is at");
            pick(l, 5)
        });
        assert!(ended && asked == [(5, 5)]);
        let (_, asked, ended) = run_lists(start, |_, l| l.press(Press::Back, false));
        assert!(ended && asked == [(1, 127)]);
    }

    /// LP-13 (d): the stub's text exists nowhere in src. The needles are built here so this file does not hold them.
    #[test]
    fn the_old_stub_text_is_nowhere_in_src() {
        let needles = [format!("1: {}    2: No", "Yes"), format!("    Esc: {}", "Cancel"), "MULTI_".to_string() + "CANCEL"];
        let mut found = Vec::new();
        for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()) {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for needle in &needles {
                    if text.contains(needle.as_str()) {
                        found.push(format!("{}: {needle:?}", path.display()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }
}
