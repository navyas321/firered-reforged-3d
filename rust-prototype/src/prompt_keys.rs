//! The keyboard's names for OK and BACK on every menu's prompt bar (BL-3025 point 7): every menu takes
//! Space or Enter as OK and Esc or Shift as BACK (Shift is the field's B, as on a controller), so each bar
//! names both instead of one. Backspace also goes back; it is the naming screen's DELETE, so the bars leave
//! it out rather than teach it for two things.

/// OK (A) on the keyboard.
pub(super) const OK: &str = "Space / Enter";
/// BACK (B) on the keyboard.
pub(super) const BACK: &str = "Esc / Shift";
