//! The one rule for moving the highlight of a set of choices (BL-3244): a set of choices gets its SHAPE once, where it is
//! built and drawn (`Shape::Row`, `Shape::Column`, `Shape::Grid`), and `Shape::step` turns an arrow into its move. A row is
//! moved by LEFT and RIGHT, a column by UP and DOWN, a grid by all four along its cells; the other pair does nothing on a
//! row or a column. The keyboard's arrows, the d-pad and the stick all arrive as the arrow keys, so one rule covers all
//! three; a held key repeats along the shape (`Shape::repeats`); the bottom bar names the keys the shape moves by
//! (`Shape::keys`), so no screen shows keys that do not move it.
//!
//! Wrap is FireRed's one rule (`Wrap`): the party's action list and every YES / NO stop at their ends (party_menu.c and
//! menu.c: the NoWrap menu inputs); the lists FireRed wraps (script lists with more than three rows, never on a held
//! repeat) keep theirs in choice_list.rs.

/// An arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Cells in rows of `columns`: left and right along a row, up and down by a row.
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

impl Shape {
    /// Whether the arrow moves a set of this shape.
    pub fn moves(self, d: Dir) -> bool {
        match self {
            Shape::Row => matches!(d, Dir::Left | Dir::Right),
            Shape::Column => matches!(d, Dir::Up | Dir::Down),
            Shape::Grid(_) => true,
        }
    }
    /// The cursor of `len` choices after the arrow; unchanged by an arrow the shape does not move by, and at an end where
    /// the set stops.
    pub fn step(self, cursor: usize, len: usize, d: Dir, wrap: Wrap) -> usize {
        let len = len.max(1);
        let cursor = cursor.min(len - 1);
        let (back, by) = match (self, d) {
            (Shape::Row, Dir::Left) | (Shape::Column, Dir::Up) | (Shape::Grid(_), Dir::Left) => (true, 1),
            (Shape::Row, Dir::Right) | (Shape::Column, Dir::Down) | (Shape::Grid(_), Dir::Right) => (false, 1),
            (Shape::Grid(columns), Dir::Up) => (true, columns.max(1)),
            (Shape::Grid(columns), Dir::Down) => (false, columns.max(1)),
            _ => return cursor,
        };
        match wrap {
            Wrap::Wraps => {
                let moved = if back { (cursor + len - by % len) % len } else { (cursor + by) % len };
                moved
            }
            Wrap::Stops => {
                if back {
                    if cursor >= by { cursor - by } else { cursor }
                } else {
                    let to = cursor + by;
                    if to < len { to } else { cursor }
                }
            }
        }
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
            (false, Shape::Column) => "Up / Down",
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
    /// its cells.
    #[test]
    fn a_set_moves_along_its_shape_and_stops_at_its_ends() {
        for (shape, back, forward, other) in [(Shape::Row, Dir::Left, Dir::Right, [Dir::Up, Dir::Down]), (Shape::Column, Dir::Up, Dir::Down, [Dir::Left, Dir::Right])] {
            assert_eq!((shape.step(0, 4, forward, Wrap::Stops), shape.step(3, 4, forward, Wrap::Stops)), (1, 3), "{shape:?} stops at its end");
            assert_eq!((shape.step(0, 4, back, Wrap::Stops), shape.step(3, 4, back, Wrap::Stops)), (0, 2));
            assert_eq!((shape.step(3, 4, forward, Wrap::Wraps), shape.step(0, 4, back, Wrap::Wraps)), (0, 3));
            for d in other {
                assert!(!shape.moves(d) && !shape.repeats(d));
                assert_eq!((shape.step(2, 4, d, Wrap::Stops), shape.step(2, 4, d, Wrap::Wraps)), (2, 2), "{shape:?} {d:?}");
            }
        }
        // Two rows of three: left and right along a row, up and down by a row.
        let grid = Shape::Grid(3);
        assert_eq!((grid.step(1, 6, Dir::Right, Wrap::Stops), grid.step(1, 6, Dir::Down, Wrap::Stops), grid.step(4, 6, Dir::Up, Wrap::Stops)), (2, 4, 1));
        assert_eq!((grid.step(4, 6, Dir::Down, Wrap::Stops), grid.step(0, 6, Dir::Up, Wrap::Stops), grid.step(1, 6, Dir::Up, Wrap::Stops)), (4, 0, 1), "no row above or below");
    }

    /// FireRed's yes / no: YES on the left, NO on the right, neither wraps.
    #[test]
    fn a_yes_no_answers_left_and_right_and_stops() {
        assert!(answer(true, Dir::Left) && !answer(true, Dir::Right) && !answer(false, Dir::Right) && answer(false, Dir::Left));
        assert!(answer(true, Dir::Up) && answer(true, Dir::Down) && !answer(false, Dir::Up) && !answer(false, Dir::Down));
    }
}
