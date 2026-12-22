//! The keys and buttons the controls guide names (BL-3250), taken from the game's own bindings: each line of `GUIDE` points at
//! the row of `controller_routes.rs`'s `ACTIONS` table it presents (the keys the game reads for an action and the
//! controller's way to it), and the tests there fail when a page names a key that row does not have, a controller button
//! that is not its route, or when a player-facing row has no line here. `controls_screen.rs` draws the pages from this
//! table alone, naming each button for the device in use.
use super::gamepad::{BATTLE_BALL_BUTTON, BATTLE_RUN_BUTTON};
use bevy::input::gamepad::GamepadButton as B;
use bevy::prelude::KeyCode as K;
use firered_native_prototype::controls_guide::Role;

/// The controller's way to a role, by what it is: buttons by their names on the device (joined by the separator), a hold or
/// a tap of one, or plain words for what is no button (a stick, the MENU).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pad {
    Dpad,
    Buttons(&'static [B], &'static str),
    Hold(B),
    Tap(B),
    /// The right stick (the camera).
    LookStick,
    Words(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bind {
    pub role: Role,
    /// The ACTIONS row it presents: the screen's source file and the action's name; None for what has no key (the mouse).
    pub row: Option<(&'static str, &'static str)>,
    /// The keys the guide names (in the order it names them): a subset of the row's keys.
    pub keys: &'static [K],
    pub pad: Pad,
}

pub(super) const WALK: [K; 8] = [K::ArrowUp, K::ArrowDown, K::ArrowLeft, K::ArrowRight, K::KeyW, K::KeyS, K::KeyA, K::KeyD];
const OK: [K; 2] = [K::Space, K::Enter];
const BACK: [K; 2] = [K::Escape, K::ShiftLeft];
pub(super) const FULLSCREEN: [K; 4] = [K::F11, K::F12, K::AltLeft, K::Enter];

const fn bind(role: Role, row: (&'static str, &'static str), keys: &'static [K], pad: Pad) -> Bind {
    Bind { role, row: Some(row), keys, pad }
}

pub(super) const GUIDE: [Bind; 24] = [
    bind(Role::Move, ("main.rs", "walk"), &WALK, Pad::Dpad),
    bind(Role::A, ("main.rs", "talk, interact"), &OK, Pad::Buttons(&[B::South], "")),
    bind(Role::B, ("start_menu.rs", "back"), &BACK, Pad::Buttons(&[B::East], "")),
    bind(Role::Run, ("main.rs", "run"), &[K::ShiftLeft], Pad::Hold(B::East)),
    bind(Role::Menu, ("start_menu.rs", "open the start menu"), &[K::Enter], Pad::Buttons(&[B::Start], "")),
    bind(Role::Option, ("main.rs", "open and close OPTION"), &[K::Tab], Pad::Words("MENU, then OPTION")),
    bind(Role::Save, ("main.rs", "save"), &[K::F5], Pad::Words("MENU, then SAVE")),
    bind(Role::TextBox, ("main.rs", "hide or show the text box"), &[K::F1], Pad::Buttons(&[B::LeftTrigger2], "")),
    bind(Role::Help, ("main.rs", "open the help system"), &[K::KeyF], Pad::Buttons(&[B::RightTrigger2], "")),
    bind(Role::Team, ("team_screen.rs", "open the team; party order"), &[K::KeyT], Pad::Buttons(&[B::West], "")),
    bind(Role::Ride, ("ride_field.rs", "ride"), &[K::KeyX], Pad::Buttons(&[B::North], "")),
    Bind { role: Role::Camera, row: None, keys: &[], pad: Pad::LookStick },
    bind(Role::CameraTurn, ("main.rs", "turn the camera"), &[K::KeyQ, K::KeyE], Pad::Buttons(&[B::LeftTrigger, B::RightTrigger], " / ")),
    bind(Role::CameraReset, ("main.rs", "reset the camera"), &[K::KeyR], Pad::Buttons(&[B::RightThumb], "")),
    bind(Role::GameSpeed, ("main.rs", "game speed"), &[K::KeyZ], Pad::Hold(B::LeftThumb)),
    bind(Role::Tabs, ("team_screen.rs", "change the tab; step through the team"), &[K::KeyQ, K::KeyE], Pad::Buttons(&[B::LeftTrigger, B::RightTrigger], " / ")),
    bind(Role::BattleMoves, ("battle_screen.rs", "a move"), &[K::Digit1, K::Digit2, K::Digit3, K::Digit4], Pad::Buttons(&[B::South, B::East, B::West, B::North], " ")),
    bind(Role::BattleBall, ("battle_screen.rs", "throw the selected ball"), &[K::KeyC], Pad::Buttons(&[BATTLE_BALL_BUTTON], "")),
    bind(Role::BattleRun, ("battle_screen.rs", "run"), &[K::Digit5], Pad::Buttons(&[BATTLE_RUN_BUTTON], "")),
    bind(Role::BattleTeam, ("battle_screen.rs", "the team chooser"), &[K::Digit6], Pad::Buttons(&[B::RightTrigger2], "")),
    bind(Role::BattleBag, ("battle_screen.rs", "the BAG"), &[K::Digit7], Pad::Buttons(&[B::LeftTrigger2], "")),
    bind(Role::BattleMega, ("battle_screen.rs", "MEGA EVOLUTION"), &[K::KeyM], Pad::Buttons(&[super::gamepad::BATTLE_MEGA_BUTTON], "")),
    bind(Role::Select, ("ride_field.rs", "use the item on SELECT"), &[K::KeyN], Pad::Tap(B::Select)),
    bind(Role::Fullscreen, ("display.rs", "fullscreen"), &FULLSCREEN, Pad::Hold(B::Select)),
];

/// The buttons of the controller a binding names (for the drawing and its test).
pub(super) fn buttons(b: &Bind) -> Vec<B> {
    match b.pad {
        Pad::Buttons(named, _) => named.to_vec(),
        Pad::Hold(x) | Pad::Tap(x) => vec![x],
        Pad::Dpad | Pad::LookStick | Pad::Words(_) => vec![],
    }
}

pub(super) fn of(role: Role) -> Option<&'static Bind> {
    GUIDE.iter().find(|b| b.role == role)
}

/// A key's name on the keyboard, as the bars name it.
pub(super) fn key_name(k: K) -> String {
    match k {
        K::ArrowUp => "Up".into(),
        K::ArrowDown => "Down".into(),
        K::ArrowLeft => "Left".into(),
        K::ArrowRight => "Right".into(),
        K::Space => "Space".into(),
        K::Enter | K::NumpadEnter => "Enter".into(),
        K::Escape => "Esc".into(),
        K::ShiftLeft | K::ShiftRight => "Shift".into(),
        K::AltLeft | K::AltRight => "Alt".into(),
        K::Tab => "Tab".into(),
        K::Digit0 | K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4 | K::Digit5 | K::Digit6 | K::Digit7 | K::Digit8 | K::Digit9 => format!("{k:?}").trim_start_matches("Digit").to_string(),
        other => format!("{other:?}").trim_start_matches("Key").to_string(),
    }
}

/// The keys of a binding in words: the arrows and WASD as such, the four move keys as "1 2 3 4", fullscreen's as the three
/// ways it has, else the names joined by " / " (OK is "Space / Enter" and BACK "Esc / Shift", as every bar says).
pub(super) fn keys_label(keys: &[K]) -> String {
    if keys.is_empty() {
        return "Mouse".into();
    }
    if keys == WALK {
        return "Arrows / WASD".into();
    }
    if keys == FULLSCREEN {
        return "F11, F12 or Alt + Enter".into();
    }
    if keys.iter().all(|k| matches!(k, K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4)) && keys.len() > 1 {
        return keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(" ");
    }
    keys.iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages say what every bar says: OK is "Space / Enter", BACK "Esc / Shift", and the working fullscreen keys are the
    /// ones display.rs reads.
    #[test]
    fn the_pages_use_the_bars_words_for_keys() {
        assert_eq!(keys_label(&of(Role::A).unwrap().keys), super::super::prompt_keys::OK);
        assert_eq!(keys_label(&of(Role::B).unwrap().keys), super::super::prompt_keys::BACK);
        assert_eq!(keys_label(&of(Role::Fullscreen).unwrap().keys), "F11, F12 or Alt + Enter");
        assert_eq!(keys_label(&of(Role::BattleMoves).unwrap().keys), "1 2 3 4");
        assert_eq!(keys_label(&of(Role::Camera).unwrap().keys), "Mouse");
    }
}
