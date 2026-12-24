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

