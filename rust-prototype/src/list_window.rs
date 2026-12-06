//! One rule for every list screen (bag pockets, Mart, Fame Checker): the rows shown are the rows that fit fully
//! above the text box at the current window size, the list scrolls so the cursor row is always inside, and
//! "N more above" / "N more below" say what is hidden. Pure arithmetic over the layout tokens, so one test can
//! walk every cursor position at any window size.

use super::ui_tokens as t;

/// A "N more above/below" line: its text height.
pub const HINT_H: f32 = 22.;

/// The height of the UI in layout pixels for a window `w` x `h` (the HUD scale keeps 1280 x 720 whole).
pub fn layout_height(w: f32, h: f32) -> f32 {
    h / super::display::ui_scale(w, h)
}

/// Where a list's first row starts, from the top of the screen.
pub fn list_top() -> f32 {
    t::HEADER_H + t::SCREEN_TOP_GAP
}

/// The top edge of the text box (the help line), from the top of the screen.
pub fn text_box_top(height: f32) -> f32 {
    height - t::HELP_BOTTOM - t::HELP_H
}

fn fit(room: f32, row: f32, gap: f32) -> usize {
    if room < row {
        0
    } else {
        ((room + gap) / (row + gap)).floor() as usize
    }
}

/// How many rows of `len` are shown at once: all of them when they fit, else what fits with a hint line above and below.
pub fn rows_shown(height: f32, len: usize, row_h: f32, gap: f32) -> usize {
    let room = text_box_top(height) - list_top();
    let all = fit(room, row_h, gap);
    if len <= all {
        return len.max(1);
    }
    fit(room - 2. * (HINT_H + gap), row_h, gap).max(1)
}

/// The first row shown: the window slides only as far as the cursor needs.
pub fn window_top(cursor: usize, rows: usize, len: usize) -> usize {
    let top = (cursor + 1).saturating_sub(rows);
    top.min(len.saturating_sub(rows))
}

/// The rect (top, bottom) of row `i` from the top of the screen, with `top` the first row shown and a hint line
/// above when rows are hidden above.
pub fn row_span(i: usize, top: usize, row_h: f32, gap: f32) -> (f32, f32) {
    let hint = if top > 0 { HINT_H + gap } else { 0. };
    let y = list_top() + hint + (i - top) as f32 * (row_h + gap);
    (y, y + row_h)
}

/// The two hint lines for a window over `len` rows: (above, below).
pub fn hints(top: usize, rows: usize, len: usize) -> (Option<String>, Option<String>) {
    let end = (top + rows).min(len);
    ((top > 0).then(|| format!("{top} more above")), (end < len).then(|| format!("{} more below", len - end)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// For every cursor position of every list length, at 16:9 and at narrower windows, the cursor row lies inside
    /// the screen's list area, wholly above the text box, with its "more below" line also above it.
    #[test]
    fn the_cursor_row_is_always_above_the_text_box() {
        for (w, h) in [(1280., 720.), (1920., 1080.), (1024., 768.), (800., 600.), (1366., 768.), (1280., 1024.)] {
            let height = layout_height(w, h);
            let limit = text_box_top(height);
            for len in 1..=60 {
                let rows = rows_shown(height, len, t::ROW_H, t::GAP_CARDS);
                assert!(rows >= 1);
                for cursor in 0..len {
                    let top = window_top(cursor, rows, len);
                    assert!(cursor >= top && cursor < top + rows, "{w}x{h} len {len} cursor {cursor}: row outside window");
                    let (a, b) = row_span(cursor, top, t::ROW_H, t::GAP_CARDS);
                    assert!(a >= list_top() && b <= limit, "{w}x{h} len {len} cursor {cursor}: row {a}..{b} over text box at {limit}");
                    let (up, down) = hints(top, rows, len);
                    assert_eq!(up.is_some(), top > 0);
                    if down.is_some() {
                        let last = row_span(top + rows - 1, top, t::ROW_H, t::GAP_CARDS).1;
                        assert!(last + t::GAP_CARDS + HINT_H <= limit, "{w}x{h} len {len}: the hint below runs over the text box");
                    }
                }
            }
        }
    }
}
