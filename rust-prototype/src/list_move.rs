//! The one rule for moving the highlight of a drawn list of choices (BL-3244): a list is moved along the direction it is
//! DRAWN in. A row (SUMMARY, SWITCH, NICKNAME, CANCEL side by side; YES and NO side by side) is moved by LEFT and RIGHT;
//! a column by UP and DOWN. The other pair does nothing there. The keyboard's arrows, the d-pad and the stick all arrive
//! as the arrow keys, so each screen turns its press into a `Dir` and asks this part; none keeps its own rule.
//! (A grid, FireRed's `multichoicegrid`, moves both ways by its own cells: choice_list.rs.)

/// A direction press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// The way a list is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Row,
    Column,
}

impl Along {
    /// Back (-1) or forward (+1) for the pair that belongs to this direction; None for the other pair.
    pub fn delta(self, d: Dir) -> Option<i32> {
        match (self, d) {
            (Along::Row, Dir::Left) | (Along::Column, Dir::Up) => Some(-1),
            (Along::Row, Dir::Right) | (Along::Column, Dir::Down) => Some(1),
            _ => None,
        }
    }
    /// The cursor of `n` choices after the press, wrapping round; unchanged by the other pair.
    pub fn wrap(self, cursor: usize, n: usize, d: Dir) -> usize {
        let n = n.max(1);
        match self.delta(d) {
            Some(step) => (cursor as i32 + step).rem_euclid(n as i32) as usize,
            None => cursor.min(n - 1),
        }
    }
    /// The cursor after the press, stopping at the ends.
    pub fn clamp(self, cursor: usize, n: usize, d: Dir) -> usize {
        let n = n.max(1);
        match self.delta(d) {
            Some(step) => (cursor as i32 + step).clamp(0, n as i32 - 1) as usize,
            None => cursor.min(n - 1),
        }
    }
    /// Two choices (YES / NO): the highlighted answer after the press. `yes` is the first choice.
    pub fn toggle(self, yes: bool, d: Dir) -> bool {
        self.wrap(usize::from(!yes), 2, d) == 0
    }
    /// What a bottom bar names for the keys that move this list.
    pub fn keys(self, pad_ui: bool) -> &'static str {
        match (pad_ui, self) {
            (true, _) => "D-pad",
            (false, Along::Row) => "Left / Right",
            (false, Along::Column) => "Up / Down",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule through a four-choice row and column: only the drawn pair moves, with wrap; two choices toggle on it.
    #[test]
    fn a_list_moves_along_the_way_it_is_drawn() {
        for (along, back, forward, other) in [(Along::Row, Dir::Left, Dir::Right, [Dir::Up, Dir::Down]), (Along::Column, Dir::Up, Dir::Down, [Dir::Left, Dir::Right])] {
            assert_eq!(along.wrap(0, 4, forward), 1);
            assert_eq!(along.wrap(3, 4, forward), 0);
            assert_eq!(along.wrap(0, 4, back), 3);
            assert_eq!(along.clamp(0, 4, back), 0);
            assert_eq!(along.clamp(3, 4, forward), 3);
            for d in other {
                assert_eq!((along.wrap(2, 4, d), along.clamp(2, 4, d), along.delta(d)), (2, 2, None), "{along:?} {d:?}");
                assert!(along.toggle(true, d));
            }
            assert!(!along.toggle(true, forward));
            assert!(along.toggle(false, back));
        }
    }
}
