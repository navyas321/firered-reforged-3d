//! D-1014 (b): a story leg's walker buys healing items at the first Mart its route passes, through the game's own SHOP screen. The key it
//! presses is read from the shop's own state (its mode, its cursors) and from the plan `story_heal::buy_plan` makes, so a made shop and a
//! made plan test it; the screen itself is the game's (shops.rs `Shop::press`).
use bevy::prelude::KeyCode;
use firered_native_prototype::shops::{Mode, Shop};

/// How many healing items the bag is brought to (D-1014).
pub(super) const WANT: u32 = 5;

/// The League's second run: its five rooms run back to back with no Center (the doors shut behind), so the bag is the only healing, and 5 is thin for about 20 Pokemon.
/// The plan still caps what is bought at money / price (27,000 buys 9 FULL RESTORE at 3000).
pub(super) const LEAGUE_WANT: u32 = 12;

/// How many healing items the Buy at `mart` brings the bag to.
pub(super) fn want_at(mart: &str) -> u32 {
    if mart == "indigo_center" { LEAGUE_WANT } else { WANT }
}

/// The key the shop is waiting for, given what the walker means to buy (`plan`: the item and how many, None when nothing more is to be bought).
/// MENU: BUY when there is a plan (the cursor to it first), else B leaves. BUY list: the cursor down to the item's row and A, else B. HOW MANY:
/// UP until the plan's count, then A. YES / NO: A (the answer stands on YES). A message: A.
pub(super) fn key(shop: &Shop, plan: Option<(u16, u32)>) -> KeyCode {
    match (&shop.mode, plan) {
        (Mode::Menu, None) => KeyCode::Escape,
        (Mode::Menu, Some(_)) if shop.menu_cursor != 0 => KeyCode::ArrowLeft,
        (Mode::Menu, Some(_)) => KeyCode::Space,
        (Mode::Buy, Some((item, _))) => match shop.stock.iter().position(|i| *i == item) {
            Some(row) if row != shop.buy_cursor => KeyCode::ArrowDown,
            Some(_) => KeyCode::Space,
            None => KeyCode::Escape,
        },
        (Mode::Buy, None) => KeyCode::Escape,
        (Mode::BuyCount { n, .. }, Some((_, want))) if u32::from(*n) < want => KeyCode::ArrowUp,
        _ => KeyCode::Space,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MART: [u16; 4] = [4, 13, 14, 15];

    fn shop(mode: Mode) -> Shop {
        Shop { open: true, mode, stock: MART.to_vec(), ..Shop::default() }
    }

    /// D-1014: the MENU opens BUY (the cursor first moved onto it), and leaves when nothing more is to be bought.
    #[test]
    fn the_menu_opens_buy_when_there_is_something_to_buy_and_leaves_when_not() {
        assert_eq!(key(&shop(Mode::Menu), Some((13, 5))), KeyCode::Space);
        assert_eq!(key(&Shop { menu_cursor: 2, ..shop(Mode::Menu) }, Some((13, 5))), KeyCode::ArrowLeft);
        assert_eq!(key(&shop(Mode::Menu), None), KeyCode::Escape);
    }

    /// D-1014: the BUY list's cursor goes down to the item's row (the Mart's own order) and A takes it; with no plan B goes back.
    #[test]
    fn the_buy_list_cursor_goes_to_the_items_row() {
        assert_eq!(key(&shop(Mode::Buy), Some((14, 3))), KeyCode::ArrowDown);
        assert_eq!(key(&Shop { buy_cursor: 1, ..shop(Mode::Buy) }, Some((14, 3))), KeyCode::ArrowDown);
        assert_eq!(key(&Shop { buy_cursor: 2, ..shop(Mode::Buy) }, Some((14, 3))), KeyCode::Space);
        assert_eq!(key(&shop(Mode::Buy), None), KeyCode::Escape);
        assert_eq!(key(&shop(Mode::Buy), Some((99, 3))), KeyCode::Escape);
    }

    /// D-1014: HOW MANY counts UP from one to the plan's number, then A; the question and the thanks are answered with A.
    #[test]
    fn how_many_counts_up_to_the_plans_number_and_the_questions_are_answered_yes() {
        let count = |n| shop(Mode::BuyCount { item: 14, n, max: 9 });
        assert_eq!(key(&count(1), Some((14, 3))), KeyCode::ArrowUp);
        assert_eq!(key(&count(2), Some((14, 3))), KeyCode::ArrowUp);
        assert_eq!(key(&count(3), Some((14, 3))), KeyCode::Space);
        assert_eq!(key(&shop(Mode::BuyConfirm { item: 14, n: 3, yes: true }), Some((14, 3))), KeyCode::Space);
    }
}
