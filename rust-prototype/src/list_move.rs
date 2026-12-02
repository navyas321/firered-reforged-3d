//! The one rule for moving the highlight of a set of choices (BL-3244): a set of choices gets its SHAPE once, where it is
//! built and drawn (`Shape::Row`, `Shape::Column`, `Shape::ValueColumn`, `Shape::Grid`), and `Shape::step` turns an arrow
//! into its move. A row is moved by LEFT and RIGHT, a column by UP and DOWN, a grid by all four along its cells; the other
//! pair does nothing on a row or a column. A value column (OPTION's rows) is a column whose LEFT and RIGHT are not a move
//! but a change of the highlighted row's value (`Shape::changes`). The keyboard's arrows, the d-pad and the stick all
//! arrive as the arrow keys, so one rule covers all three; a held key repeats along the shape (`Shape::repeats`); the
//! bottom bar names the keys the shape moves by (`Shape::keys`), so no screen shows keys that do not move it.
//!
//! Wrap is FireRed's one rule (`Wrap`): the party's action list and every YES / NO stop at their ends (party_menu.c and
//! menu.c: the NoWrap menu inputs); the lists FireRed wraps (script lists with more than three rows, never on a held
//! repeat) keep theirs in choice_list.rs.
//!
//! What this is not: the battle's command bar is not a cursor set. Each of its buttons has its own key (1 to 4, the
//! controller's face buttons) and the bar is chosen by pressing that key, so there is no highlight to move; the bar's
//! left and right only step the selected ball (CH-5). It stays as it is.

/// An arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// How a set of choices is laid out, and so how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Side by side: SUMMARY, SWITCH, NICKNAME, CANCEL; YES and NO.
    Row,
    /// One under the other.
    Column,
    /// One under the other, each with a value that left and right change (OPTION): up and down move, left and right do
    /// not move but change the highlighted row (`changes`).
    ValueColumn,
    /// Cells in rows of `columns`: left and right along a row (never onto the next one), up and down by a row.
    Grid(usize),
}

/// What an end of the set does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Wraps,
    Stops,
}

/// The two answers of every YES / NO: side by side, stopping at their ends (FireRed's NoWrap yes / no menu).
pub const YES_NO: Shape = Shape::Row;

/// One step along a line of `len` cells (`back` or forward by `by`), wrapping or stopping at the ends.
fn along(cursor: usize, len: usize, back: bool, by: usize, wrap: Wrap) -> usize {
    match wrap {
        Wrap::Wraps => {
            if back {
                (cursor + len - by % len) % len
            } else {
                (cursor + by) % len
            }
        }
        Wrap::Stops => {
            if back {
                if cursor >= by { cursor - by } else { cursor }
            } else if cursor + by < len {
                cursor + by
            } else {
                cursor
            }
        }
    }
}

impl Shape {
    /// Whether the arrow moves the highlight of a set of this shape.
    pub fn moves(self, d: Dir) -> bool {
        match self {
            Shape::Row => matches!(d, Dir::Left | Dir::Right),
            Shape::Column | Shape::ValueColumn => matches!(d, Dir::Up | Dir::Down),
            Shape::Grid(_) => true,
        }
    }
    /// -1 or +1 when the arrow changes the highlighted row's value instead of moving (a value column), else None.
    pub fn changes(self, d: Dir) -> Option<i32> {
        match (self, d) {
            (Shape::ValueColumn, Dir::Left) => Some(-1),
            (Shape::ValueColumn, Dir::Right) => Some(1),
            _ => None,
        }
    }
    /// The cursor of `len` choices after the arrow; unchanged by an arrow the shape does not move by, and at an end where
    /// the set stops.
    pub fn step(self, cursor: usize, len: usize, d: Dir, wrap: Wrap) -> usize {
        let len = len.max(1);
        let cursor = cursor.min(len - 1);
        match (self, d) {
            (Shape::Grid(columns), Dir::Left | Dir::Right) => {
                let columns = columns.max(1);
                let start = cursor / columns * columns;
                let row = (len - start).min(columns);
                start + along(cursor - start, row, d == Dir::Left, 1, wrap)
            }
            (Shape::Grid(columns), Dir::Up | Dir::Down) => along(cursor, len, d == Dir::Up, columns.max(1), wrap),
            (Shape::Row, Dir::Left | Dir::Right) => along(cursor, len, d == Dir::Left, 1, wrap),
            (Shape::Column | Shape::ValueColumn, Dir::Up | Dir::Down) => along(cursor, len, d == Dir::Up, 1, wrap),
            _ => cursor,
        }
    }
    /// What a bottom bar names for the keys that change a row's value in a value column.
    pub fn change_keys(self, pad_ui: bool) -> Option<&'static str> {
        (self == Shape::ValueColumn).then_some(if pad_ui { "D-pad" } else { "Left / Right" })
    }
    /// The arrows a held key repeats along: the ones the shape moves by.
    pub fn repeats(self, d: Dir) -> bool {
        self.moves(d)
    }
    /// What a bottom bar names for the keys that move a set of this shape.
    pub fn keys(self, pad_ui: bool) -> &'static str {
        match (pad_ui, self) {
            (true, _) => "D-pad",
            (false, Shape::Row) => "Left / Right",
            (false, Shape::Column | Shape::ValueColumn) => "Up / Down",
            (false, Shape::Grid(_)) => "Arrows",
        }
    }
}

/// The highlighted answer of a YES / NO after the arrow: YES is the left one, NO the right one, and the ends stop.
pub fn answer(yes: bool, d: Dir) -> bool {
    YES_NO.step(usize::from(!yes), 2, d, Wrap::Stops) == 0
}

/// Gives a press enum with the four arrows (`Up`, `Down`, `Left`, `Right`) its `dir()`: the one place the mapping is written.
#[macro_export]
macro_rules! directional_press {
    ($press:ident) => {
        impl $press {
            /// The arrow this press is, for the shared rule of moving a set of choices (list_move.rs).
            pub fn dir(self) -> Option<$crate::list_move::Dir> {
                use $crate::list_move::Dir;
                match self {
                    $press::Up => Some(Dir::Up),
                    $press::Down => Some(Dir::Down),
                    $press::Left => Some(Dir::Left),
                    $press::Right => Some(Dir::Right),
                    _ => None,
                }
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row and a column through every arrow: only the shape's pair moves; the ends stop or wrap as asked; a grid moves by
    /// its cells and never carries a row's end onto the next row; a value column moves by up and down and changes by left
    /// and right.
    #[test]
    fn a_set_moves_along_its_shape_and_stops_at_its_ends() {
        for (shape, back, forward, other) in [(Shape::Row, Dir::Left, Dir::Right, [Dir::Up, Dir::Down]), (Shape::Column, Dir::Up, Dir::Down, [Dir::Left, Dir::Right])] {
            assert_eq!((shape.step(0, 4, forward, Wrap::Stops), shape.step(3, 4, forward, Wrap::Stops)), (1, 3), "{shape:?} stops at its end");
            assert_eq!((shape.step(0, 4, back, Wrap::Stops), shape.step(3, 4, back, Wrap::Stops)), (0, 2));
            assert_eq!((shape.step(3, 4, forward, Wrap::Wraps), shape.step(0, 4, back, Wrap::Wraps)), (0, 3));
            for d in other {
                assert!(!shape.moves(d) && !shape.repeats(d) && shape.changes(d).is_none());
                assert_eq!((shape.step(2, 4, d, Wrap::Stops), shape.step(2, 4, d, Wrap::Wraps)), (2, 2), "{shape:?} {d:?}");
            }
        }
        // Two rows of three: left and right along a row only, up and down by a row.
        let grid = Shape::Grid(3);
        assert_eq!((grid.step(1, 6, Dir::Right, Wrap::Stops), grid.step(1, 6, Dir::Down, Wrap::Stops), grid.step(4, 6, Dir::Up, Wrap::Stops)), (2, 4, 1));
        assert_eq!((grid.step(4, 6, Dir::Down, Wrap::Stops), grid.step(0, 6, Dir::Up, Wrap::Stops), grid.step(1, 6, Dir::Up, Wrap::Stops)), (4, 0, 1), "no row above or below");
        assert_eq!((grid.step(2, 6, Dir::Right, Wrap::Stops), grid.step(3, 6, Dir::Left, Wrap::Stops), grid.step(2, 6, Dir::Right, Wrap::Wraps)), (2, 3, 0), "a row's end is not the next row");
        // OPTION's rows.
        let rows = Shape::ValueColumn;
        assert_eq!((rows.step(1, 5, Dir::Down, Wrap::Wraps), rows.step(1, 5, Dir::Left, Wrap::Wraps), rows.changes(Dir::Left), rows.changes(Dir::Right), rows.changes(Dir::Up)), (2, 1, Some(-1), Some(1), None));
    }

    /// FireRed's yes / no: YES on the left, NO on the right, neither wraps.
    #[test]
    fn a_yes_no_answers_left_and_right_and_stops() {
        assert!(answer(true, Dir::Left) && !answer(true, Dir::Right) && !answer(false, Dir::Right) && answer(false, Dir::Left));
        assert!(answer(true, Dir::Up) && answer(true, Dir::Down) && !answer(false, Dir::Up) && !answer(false, Dir::Down));
    }
}
