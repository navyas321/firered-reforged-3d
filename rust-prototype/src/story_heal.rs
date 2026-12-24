//! D-1014: the story walker plays as a player does when its lead is hurt. In a battle, with the lead under half its HP and a healing item in
//! the bag, it uses the item through the game's own BAG screen (7 opens it, a digit takes the row of the page, the team screen asks who);
//! no shortcut sets an HP. These are the walker's decisions, kept apart from the screens so a made bag and a made Mart list can test them.
use super::battle_screen::BAG_PAGE;

/// An item of the ITEMS pocket as the walker weighs it: its id, its price, and whether it restores HP (a potion, not a revive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Heal {
    pub id: u16,
    pub price: u32,
}

/// The lead needs a healing item now: under half its HP (still up: a fainted lead is the game's own switch, not an item).
pub(super) fn lead_hurt(hp: u16, max: u16) -> bool {
    hp > 0 && u32::from(hp) * 2 < u32::from(max)
}

/// The best of the healing items: the dearest (a dearer potion restores more), the lower id on a tie.
pub(super) fn best_heal(items: &[Heal]) -> Option<Heal> {
    items.iter().copied().max_by_key(|h| (h.price, std::cmp::Reverse(h.id)))
}

/// The digit (0..BAG_PAGE) that takes `item` from the battle BAG's list while the cursor stands on `cursor`: the page the cursor is on shows
/// BAG_PAGE rows (the game's own `BagItem(i)` takes row `i` of that page). None when the item is on another page.
pub(super) fn row_on_page(list: &[(u16, u16)], item: u16, cursor: usize) -> Option<usize> {
    let start = cursor.min(list.len().saturating_sub(1)) / BAG_PAGE * BAG_PAGE;
    let at = list.iter().position(|(id, _)| *id == item)?;
    (at >= start && at < start + BAG_PAGE).then(|| at - start)
}

/// What a Mart visit buys: the dearest healing item it sells that the money pays for at least once, as many as bring the bag to `want` of
/// healing items (the ones already held count). None when the bag already holds `want`, or nothing sold is affordable.
pub(super) fn buy_plan(sells: &[Heal], money: u32, held: u32, want: u32) -> Option<(u16, u32)> {
    let missing = want.checked_sub(held).filter(|m| *m > 0)?;
    let best = best_heal(&sells.iter().copied().filter(|h| h.price > 0 && h.price <= money).collect::<Vec<_>>())?;
    Some((best.id, missing.min(money / best.price)))
}

