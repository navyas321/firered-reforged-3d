//! The menus' sounds (W-3, Z-5): FireRed makes one sound for the cursor, A and B alike (`SE_SELECT`), a window opening
//! (`SE_WIN_OPEN`) and, where a choice is refused, `SE_FAILURE`. Every screen built from the menu parts is covered here, by
//! its keys, in one place: the start menu, the bag, the team and its pages, the trainer card, the Pokedex, the boxes, the
//! launcher and OPTION. The controller's buttons arrive as the same key presses (`gamepad.rs`), so one system hears both.
//! Which sound each is comes from the hook table (`firered_native_prototype::sound_hooks`), never from here.
use super::*;
use super::sound_device::SoundPlayer;

/// The hook a key press on an open menu asks for: the cursor (arrows, W A S D, the group and tab keys), a confirm
/// (Space, Enter) or a back (Escape, Tab, Backspace). None for every other key.
pub(super) fn hook_for(key: KeyCode) -> Option<&'static str> {
    match key {
        KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::KeyW | KeyCode::KeyA | KeyCode::KeyS | KeyCode::KeyD | KeyCode::KeyQ | KeyCode::KeyE => Some("menu.cursor"),
        KeyCode::Space | KeyCode::Enter | KeyCode::NumpadEnter => Some("menu.confirm"),
        KeyCode::Escape | KeyCode::Tab | KeyCode::Backspace => Some("menu.back"),
        _ => None,
    }
}

/// What the system saw last frame.
#[derive(Default)]
pub(super) struct Seen {
    windows: bool,
}

/// Runs ahead of the input handlers, so a screen is still open on the frame its closing key arrives.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    (menu, bag, team, card, dex, boxes, launcher): (
        Res<super::start_menu::StartMenu>,
        Res<super::bag_screen::BagScreen>,
        Res<super::team_screen::Team>,
        Res<super::trainer_card::TrainerCard>,
        Res<super::pokedex_screen::PokedexScreen>,
        Res<super::boxes_screen::BoxesScreen>,
        Res<super::launcher::Launcher>,
    ),
    mut seen: Local<Seen>,
    mut sound: ResMut<SoundPlayer>,
) {
    // The windows that open on the field (the launcher is the title: FireRed's makes no opening sound).
    let windows = menu.open || bag.open || team.open || card.open || dex.open || boxes.open || p.menu;
    if windows && !seen.windows {
        sound.sounds.hook("menu.open");
    }
    seen.windows = windows;
    if windows || launcher.open {
        for key in keys.get_just_pressed() {
            if let Some(hook) = hook_for(*key) {
                sound.sounds.hook(hook);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_a_menu_are_the_cursor_a_confirm_or_a_back() {
        for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyQ, KeyCode::KeyE] {
            assert_eq!(hook_for(k), Some("menu.cursor"), "{k:?}");
        }
        for k in [KeyCode::Space, KeyCode::Enter, KeyCode::NumpadEnter] {
            assert_eq!(hook_for(k), Some("menu.confirm"), "{k:?}");
        }
        for k in [KeyCode::Escape, KeyCode::Tab, KeyCode::Backspace] {
            assert_eq!(hook_for(k), Some("menu.back"), "{k:?}");
        }
        assert_eq!(hook_for(KeyCode::KeyZ), None);
        assert_eq!(hook_for(KeyCode::F25), None);
    }

    /// Every hook this module asks for is in the table and is FireRed's SE_SELECT or SE_WIN_OPEN: no sound of its own.
    #[test]
    fn the_menu_hooks_are_in_the_table() {
        use firered_native_prototype::sound_hooks::{Sound, lookup};
        for hook in ["menu.cursor", "menu.confirm", "menu.back", "menu.open", "menu.refuse"] {
            assert!(lookup(hook).is_some(), "{hook}");
        }
        assert_eq!(lookup("menu.cursor"), Some(Sound::Effect("SE_SELECT")));
        assert_eq!(lookup("menu.confirm"), lookup("menu.cursor"));
        assert_eq!(lookup("menu.back"), lookup("menu.cursor"));
        assert_eq!(lookup("menu.refuse"), Some(Sound::Effect("SE_FAILURE")));
    }
}
