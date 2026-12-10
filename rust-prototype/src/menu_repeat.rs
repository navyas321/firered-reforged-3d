//! One held-key repeat rule for every list (BL-3025 point 8): the start menu, LOAD GAME, the POKéMON
//! screen, the BAG, BOXES, the POKéDEX, the shop and OPTION. Up or down held moves once, then again after
//! REPEAT_AFTER, then every REPEAT_EVERY; held past FAST_AFTER it runs every FAST_EVERY, so a long list
//! (the POKéDEX's 151 rows) is crossed in a few seconds and a short one stays easy to stop on.
//!
//! It works by pressing the held key again (released and pressed in the same frame), so each screen keeps
//! reading `just_pressed` and needs no repeat code of its own. A controller's D-pad and stick hold the same
//! keys (gamepad.rs), so it repeats the same way. A held key repeats along the shape of the set on screen
//! (list_move.rs): up and down on a column, left and right on a row of choices (the POKéMON screen's SUMMARY row, the
//! YES / NO). Left and right never repeat on a column: on OPTION they change a row.
//! Battles keep their own controls.
use bevy::prelude::*;
use firered_native_prototype::list_move::{Dir, Shape};

pub(super) const REPEAT_AFTER: f32 = 0.4;
pub(super) const REPEAT_EVERY: f32 = 0.08;
pub(super) const FAST_AFTER: f32 = 1.5;
pub(super) const FAST_EVERY: f32 = 0.025;

/// The keys that repeat on a column, in the order they are looked at, and on a row of choices.
const COLUMN_KEYS: [KeyCode; 4] = [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::KeyW, KeyCode::KeyS];
const ROW_KEYS: [KeyCode; 4] = [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyA, KeyCode::KeyD];

/// The arrow pressed this frame (the one place the arrow keys are read as `Dir`s outside the screens' own tables).
pub(super) fn arrow(keys: &ButtonInput<KeyCode>) -> Option<Dir> {
    [(KeyCode::ArrowUp, Dir::Up), (KeyCode::ArrowDown, Dir::Down), (KeyCode::ArrowLeft, Dir::Left), (KeyCode::ArrowRight, Dir::Right)]
        .into_iter()
        .find(|(key, _)| keys.just_pressed(*key))
        .map(|(_, d)| d)
}

#[derive(Resource, Default)]
pub(super) struct MenuRepeat {
    key: Option<KeyCode>,
    held: f32,
    /// This frame's press is a repeat, not the player's own: a list's end stops it instead of wrapping.
    pub repeated: bool,
}

/// The repeats due by `t` seconds of holding (the first press itself not counted).
fn due(t: f32) -> u32 {
    if t < REPEAT_AFTER {
        return 0;
    }
    let slow = ((FAST_AFTER - REPEAT_AFTER) / REPEAT_EVERY).ceil() as u32;
    if t < FAST_AFTER {
        ((t - REPEAT_AFTER) / REPEAT_EVERY) as u32 + 1
    } else {
        slow + ((t - FAST_AFTER) / FAST_EVERY) as u32 + 1
    }
}

impl MenuRepeat {
    /// The key the game holds as a list's repeat key (it repeats it after REPEAT_AFTER of holding).
    pub(super) fn holds(&self, key: KeyCode) -> bool {
        self.key == Some(key)
    }
}

/// How many times to press again when a hold goes from `before` to `after` seconds.
pub(super) fn repeats(before: f32, after: f32) -> u32 {
    due(after).saturating_sub(due(before))
}

/// A list is on screen: one of the menus that stop the field.
#[allow(clippy::too_many_arguments)]
pub(super) fn repeat(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut r: ResMut<MenuRepeat>,
    p: Res<super::Preferences>,
    menu: Option<Res<super::start_menu::StartMenu>>,
    team: Option<Res<super::team_screen::Team>>,
    bag: Option<Res<super::bag_screen::BagScreen>>,
    shop: Option<Res<super::shop_screen::ShopScreen>>,
    boxes: Option<Res<super::boxes_screen::BoxesScreen>>,
    dex: Option<Res<super::pokedex_screen::PokedexScreen>>,
    launcher: Option<Res<super::launcher::Launcher>>,
    field: Option<Res<super::field_screen::Field>>,
) {
    // The set on screen decides which keys repeat: a row of choices repeats on left and right, anything else on up and down.
    let row = team.as_ref().is_some_and(|t| t.shape() == Some(Shape::Row))
        || bag.as_ref().is_some_and(|b| b.shape() == Some(Shape::Row))
        || shop.as_ref().is_some_and(|s| s.shop.shape() == Some(Shape::Row));
    let list = p.menu
        || menu.is_some_and(|m| m.blocks_field())
        || team.is_some_and(|t| t.blocks_field())
        || bag.is_some_and(|b| b.blocks_field())
        || shop.is_some_and(|s| s.blocks_field())
        || boxes.is_some_and(|b| b.blocks_field())
        || dex.is_some_and(|d| d.blocks_field())
        || launcher.is_some_and(|l| l.blocks_field())
        // A list a script asks (choice_screen.rs, LP-6).
        || field.is_some_and(|f| f.wants_choice() || f.item_pc_asking());
    r.repeated = false;
    let held = (if row { ROW_KEYS } else { COLUMN_KEYS }).into_iter().find(|k| keys.pressed(*k));
    if !list || held.is_none() || held != r.key || keys.just_pressed(held.unwrap()) {
        *r = MenuRepeat { key: if list { held } else { None }, held: 0., repeated: false };
        return;
    }
    let key = held.unwrap();
    let before = r.held;
    r.held += time.delta_secs();
    // One press per frame at most: a screen reads one step per just_pressed.
    if repeats(before, r.held) > 0 {
        keys.release(key);
        keys.press(key);
        r.repeated = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_repeats_slowly_then_fast() {
        // Nothing before the delay; one at it.
        assert_eq!(repeats(0., 0.39), 0);
        assert_eq!(repeats(0.39, 0.41), 1);
        // About 12 a second until FAST_AFTER (14 in all), then 40 a second.
        assert_eq!(repeats(0., 1.49), 14);
        assert_eq!(repeats(1.49, 2.49), 40);
        // A frame never owes a step it already gave.
        let (mut t, mut n) = (0f32, 0);
        while t < 1.0 {
            n += repeats(t, t + 1. / 60.);
            t += 1. / 60.;
        }
        assert_eq!(n, 8, "0.4, 0.48 ... 0.96: eight repeats in the first second");
    }
}
