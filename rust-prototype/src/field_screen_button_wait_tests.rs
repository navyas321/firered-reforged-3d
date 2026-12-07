//! `mod button_wait_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
use super::*;

/// FireRed's waitmessage is not a button wait: only a script's wait for the button (or no wait) puts the wait mark and
/// Continue on a line; a line held up by an effect, a sound or a cry shows neither.
#[test]
fn a_line_waits_for_a_button_only_where_the_script_does() {
    assert!(button_wait(None) && button_wait(Some(&Host::WaitMessage)) && button_wait(Some(&Host::WaitButton)));
    assert!(!button_wait(Some(&Host::WaitFieldEffect(FLDEFF_POKECENTER_HEAL))));
    assert!(!button_wait(Some(&Host::WaitCry)));
}
