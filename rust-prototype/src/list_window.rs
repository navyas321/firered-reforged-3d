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
    rows_in(text_box_top(height) - list_top(), len, row_h, gap)
}

/// The room a list inside a panel has, from the panel's own padding to the text box: what is left of the screen's list area after the panel's
/// two paddings and `fixed` (what else stands in the panel: the picture, the description). Zero at the least.
pub fn panel_room(height: f32, fixed: f32) -> f32 {
    (text_box_top(height) - list_top() - 2. * t::PANEL_PAD - fixed).max(0.)
}

/// A row of the move lists in the Pokemon panel (type chip, name, PP) with its padding.
pub fn move_row_h() -> f32 {
    t::TYPE_CHIP_H.max(t::ROW_NAME.size * 1.3) + 2. * t::MOVE_ROW_PAD.1
}

/// The least picture the move reminder's panel keeps, and the rows it always shows (D-590: the list wins the space).
pub const REMINDER_DISC_MIN: f32 = 96.;
pub const REMINDER_ROWS_MIN: usize = 4;

/// What stands in the Pokemon panel besides the move reminder's rows, for a picture of `disc`: the picture (its name and types beside it; the
/// stats lines are folded away), the description's two lines and the gaps.
pub fn reminder_fixed_with(disc: f32) -> f32 {
    disc + t::PANEL_ROW_GAP + 2. * t::BODY_SMALL.size * 1.3 + 2. * t::CARD_ROW_GAP
}

/// The reminder's picture: as large as COMPACT_DISC when the window is tall, shrinking (never under REMINDER_DISC_MIN) so that
/// REMINDER_ROWS_MIN rows and their hint lines still fit.
pub fn reminder_disc(height: f32) -> f32 {
    let rows = REMINDER_ROWS_MIN as f32 * t::ROW_H + (REMINDER_ROWS_MIN - 1) as f32 * t::CARD_ROW_GAP + 2. * (HINT_H + t::CARD_ROW_GAP);
    let total = text_box_top(height) - list_top() - 2. * t::PANEL_PAD;
    (total - rows - reminder_fixed_with(0.)).clamp(REMINDER_DISC_MIN, t::COMPACT_DISC)
}

pub fn reminder_fixed(height: f32) -> f32 {
    reminder_fixed_with(reminder_disc(height))
}

/// What stands in the Pokemon panel besides the forget list's rows: the name, and the compare panel (FORGET and LEARN columns: the
/// heading, the name with its chip, the numbers, FireRed's two-line description, the gaps).
pub fn forget_fixed() -> f32 {
    let compare = t::CARD_ROW_GAP + t::NUMBER.size * 1.3 + t::TYPE_CHIP_H.max(t::ROW_NAME.size * 1.3) + t::NUMBER.size * 1.3 + 2. * t::BODY_SMALL.size * 1.3 + 3. * t::CARD_ROW_GAP;
    t::DETAIL_NAME.size * 1.3 + 2. * t::PANEL_ROW_GAP + compare
}

/// `rows_shown` for any `room` (a list in a panel): the same one rule, so every list screen scrolls the same way.
pub fn rows_in(room: f32, len: usize, row_h: f32, gap: f32) -> usize {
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
    /// Every list screen, with the longest list each can hold, at every window size: the list's last row (and its hint lines) ends above the
    /// text box (the message box and the hint bar stand from there down), and no row is taller than its panel's room unless it is the one row
    /// always shown (the panel clips). Each line is the screen's own row height, gap and what else stands in its panel, as its draw code gives
    /// them to `rows_in` / `rows_shown`.
    #[test]
    fn every_list_screen_ends_above_the_text_box_with_its_longest_list() {
        // (screen, row height, gap, what else stands in its panel (None: the list stands on the screen), longest list)
        let screens: [(&str, f32, f32, Option<fn(f32) -> f32>, usize); 8] = [
            ("move reminder", t::ROW_H, t::CARD_ROW_GAP, Some(reminder_fixed), 120),
            ("forget a move", move_row_h(), t::CARD_ROW_GAP, Some(|_| forget_fixed()), 5),
            ("BAG pockets and TM case", t::ROW_H, t::GAP_CARDS, None, 99),
            ("shop", t::ROW_H, t::GAP_CARDS, None, 99),
            ("fame checker", t::ROW_H, t::GAP_CARDS, None, 40),
            ("party cards", t::CARD_H, t::GAP_CARDS, None, 30),
            ("PC box list", t::CARD_H, t::GAP_CARDS, None, 30),
            ("pokedex page", t::ROW_H, t::GAP_DEX_ROWS, None, 8),
        ];
        for (w, h) in [(1280., 720.), (1920., 1080.), (1024., 768.), (800., 600.), (1366., 768.), (1280., 1024.), (1920., 800.)] {
            let height = layout_height(w, h);
            for (name, row_h, gap, fixed, longest) in screens {
                for len in 1..=longest {
                    let (rows, start) = match fixed {
                        Some(fixed_for) => {
                            let f = fixed_for(height);
                            (rows_in(panel_room(height, f), len, row_h, gap), list_top() + 2. * t::PANEL_PAD + f)
                        }
                        None => (rows_in(text_box_top(height) - list_top(), len, row_h, gap), list_top()),
                    };
                    let hints = if len > rows { 2. * (HINT_H + gap) } else { 0. };
                    let end = start + rows as f32 * row_h + (rows - 1) as f32 * gap + hints;
                    if name == "move reminder" && len >= REMINDER_ROWS_MIN {
                        assert!(rows >= REMINDER_ROWS_MIN || reminder_disc(height) <= REMINDER_DISC_MIN, "{w}x{h}: the reminder shows {rows} rows");
                        if (w, h) == (1280., 720.) {
                            assert!(rows >= REMINDER_ROWS_MIN, "1280x720 shows at least four reminder rows, not {rows}");
                        }
                    }
                    assert!(end <= text_box_top(height) + 0.01 || rows == 1, "{name} at {w}x{h}, {len} rows: the list ends at {end}, the text box starts at {}", text_box_top(height));
                }
            }
        }
    }

    #[test]
    fn a_list_in_a_panel_never_runs_past_its_room() {
        for room in [120., 200., 330., 480., 700.] {
            for len in 1..=60 {
                let rows = rows_in(room, len, t::ROW_H, t::GAP_CARDS);
                assert!(rows >= 1);
                let hints = if len > rows { 2. * (HINT_H + t::GAP_CARDS) } else { 0. };
                let used = rows as f32 * t::ROW_H + (rows - 1) as f32 * t::GAP_CARDS + hints;
                // One row at least is always shown, even in a room too small for it: the panel clips it, it never grows.
                assert!(used <= room + 0.01 || rows == 1, "room {room} len {len}: {rows} rows need {used}");
            }
        }
    }

    /// The move reminder (owner 2026-12-07, a long list ran under the message box and the hint bar): at every window size and list length
    /// the picture, the rows with their hint lines and the description end above the text box.
    #[test]
    fn the_move_reminder_s_rows_end_above_the_text_box_at_every_size() {
        for (w, h) in [(1280., 720.), (1920., 1080.), (1024., 768.), (800., 600.), (1366., 768.), (1280., 1024.)] {
            let height = layout_height(w, h);
            let fixed = reminder_fixed(height);
            let room = panel_room(height, fixed);
            for len in 1..=60 {
                let rows = rows_in(room, len, t::ROW_H, t::CARD_ROW_GAP);
                let hints = if len > rows { 2. * (HINT_H + t::CARD_ROW_GAP) } else { 0. };
                let end = list_top() + 2. * t::PANEL_PAD + fixed + rows as f32 * t::ROW_H + (rows - 1) as f32 * t::CARD_ROW_GAP + hints;
                assert!(end <= text_box_top(height) + 0.01 || rows == 1, "{w}x{h} len {len}: the list ends at {end}, the text box starts at {}", text_box_top(height));
            }
        }
    }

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
