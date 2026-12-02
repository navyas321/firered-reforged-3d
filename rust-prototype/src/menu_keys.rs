//! The one place a key becomes an arrow (`Dir`) for the menus (BL-3244): the arrow keys and, in the menus that take them,
//! W A S D. Every screen that moves a set of choices (list_move.rs) reads its keys through these, so no screen has its own
//! table of which key is which arrow; a screen's own presses (A, B, Q, E ...) are its own.
use bevy::prelude::*;
use firered_native_prototype::list_move::Dir;

/// The arrow a key is: the arrow keys, or W A S D (the keyboard's other hand).
pub(super) fn dir(key: KeyCode) -> Option<Dir> {
    match key {
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Dir::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Dir::Down),
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(Dir::Left),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(Dir::Right),
        _ => None,
    }
}

/// The arrow pressed this frame, from the arrow keys only (the battle's choosers, which have no W A S D).
pub(super) fn arrow(keys: &ButtonInput<KeyCode>) -> Option<Dir> {
    [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight].into_iter().find(|k| keys.just_pressed(*k)).and_then(dir)
}

/// The arrow pressed this frame, from the arrow keys or W A S D.
pub(super) fn pressed(keys: &ButtonInput<KeyCode>) -> Option<Dir> {
    [KeyCode::ArrowUp, KeyCode::KeyW, KeyCode::ArrowDown, KeyCode::KeyS, KeyCode::ArrowLeft, KeyCode::KeyA, KeyCode::ArrowRight, KeyCode::KeyD]
        .into_iter()
        .find(|k| keys.just_pressed(*k))
        .and_then(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BL-3244, through key events: one key sequence moves a row, a column and a grid, each by its own shape, and the pair a
    /// shape does not move by does nothing.
    #[test]
    fn a_key_event_moves_a_row_a_column_and_a_grid_by_their_shapes() {
        use firered_native_prototype::list_move::{Shape, Wrap};
        let mut keys = ButtonInput::<KeyCode>::default();
        let (mut row, mut column, mut grid) = (0, 0, 0);
        for key in [KeyCode::ArrowRight, KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::ArrowRight, KeyCode::ArrowDown, KeyCode::ArrowLeft] {
            keys.reset_all();
            keys.press(key);
            let d = pressed(&keys).expect("an arrow");
            row = Shape::Row.step(row, 4, d, Wrap::Stops);
            column = Shape::Column.step(column, 4, d, Wrap::Stops);
            grid = Shape::Grid(3).step(grid, 6, d, Wrap::Stops);
        }
        // right, down, down, right, down, left: the row moved right, right, left; the column down three times; the grid right,
        // down a row to the second row, stays there (no row below), right along it, left along it again.
        assert_eq!((row, column, grid), (1, 3, 4));
    }

    #[test]
    fn a_key_is_one_arrow_everywhere() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyA);
        assert_eq!((pressed(&keys), arrow(&keys)), (Some(Dir::Left), None), "A is left in the menus that take it, not in the battle's choosers");
        keys.reset_all();
        keys.press(KeyCode::ArrowDown);
        assert_eq!((pressed(&keys), arrow(&keys), dir(KeyCode::KeyS)), (Some(Dir::Down), Some(Dir::Down), Some(Dir::Down)));
    }
}
