//! `mod text_tests` of `field_screen.rs`, moved out of it whole (tools/split_hot_files.py): nothing here changed.
/// Script text reaches the screen as the decompilation has it: POKéMON keeps its accent, and the
/// ellipsis and the male and female signs stay as they are (the font has them all).
/// The owner's 0.17.4 find ("it says player ... in a lot of places"): every text of the field's scripts, signs, mail, the PC and the
/// rest that holds {PLAYER} says the save's own name (ASH) when it is shown, never "PLAYER", "Player" or the placeholder.
#[test]
fn every_field_text_with_the_player_in_it_says_the_saves_name() {
    let field = firered_native_prototype::field::Data::source();
    let names = ["ASH".to_string(), "GARY".to_string()];
    let (mut held, mut shown) = (0, 0);
    for (address, raw) in &field.texts {
        if !raw.contains("{PLAYER}") {
            continue;
        }
        held += 1;
        // A text with a control code the field does not port is not shown at all (decode_pages says so); the rest say the name.
        if let Ok(pages) = super::decode_pages(raw, &[], &names) {
            shown += 1;
            let said = pages.join(" ");
            assert!(said.contains("ASH"), "text {address}: {said}");
            assert!(!said.contains("PLAYER") && !said.contains("Player") && !said.contains("{PLAYER}"), "text {address}: {said}");
        }
    }
    assert!(held >= 10 && shown * 2 >= held, "the census saw {held} texts, {shown} shown");
}

#[test]
fn script_text_keeps_the_accent_the_ellipsis_and_the_gender_signs() {
    let field = firered_native_prototype::field::Data::source();
    for mark in ["POK\u{e9}MON", "\u{2026}", "\u{2642}", "\u{2640}"] {
        let (address, raw) = field.texts.iter().find(|(_, raw)| raw.contains(mark) && super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).is_ok()).expect(mark);
        let pages = super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).unwrap();
        assert!(pages.iter().any(|p| p.contains(mark)), "text {address}: {mark} lost in {pages:?}");
    }
}
