//! text_tests: tests of `field_screen`, moved out of it whole (split-hot-files).
/// Script text reaches the screen as the decompilation has it: POKéMON keeps its accent, and the
/// ellipsis and the male and female signs stay as they are (the font has them all).
#[test]
fn script_text_keeps_the_accent_the_ellipsis_and_the_gender_signs() {
    let field = firered_native_prototype::field::Data::source();
    for mark in ["POK\u{e9}MON", "\u{2026}", "\u{2642}", "\u{2640}"] {
        let (address, raw) = field.texts.iter().find(|(_, raw)| raw.contains(mark) && super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).is_ok()).expect(mark);
        let pages = super::decode_pages(raw, &[], &["RED".to_string(), "BLUE".to_string()]).unwrap();
        assert!(pages.iter().any(|p| p.contains(mark)), "text {address}: {mark} lost in {pages:?}");
    }
}
