//! D-50 (BL-2957): every screen and every choice is fully usable with a controller alone. Each screen's
//! actions are listed here with the keys the game reads for them and the controller's way to do the same
//! thing; the tests check each way against the controller mapping itself (`keys_for`), and read each
//! screen's source so that a key read anywhere without a line here fails the build. Deliberate
//! keyboard-only actions are listed once, in `gamepad::KEYBOARD_ONLY`.
use crate::option_screen;
use super::{Ctx, Dir, KEYBOARD_ONLY, Source, keys_for};
use bevy::input::gamepad::GamepadButton as B;
use bevy::prelude::KeyCode as K;

/// The controller's way to an action.
#[derive(Clone, Copy, Debug)]
enum Route {
    /// In this context, this input sends one of the action's keys.
    Key(Ctx, Source),
    /// On OPTION, this input moves the cursor or changes the highlighted row itself (no key is sent).
    Option(Source),
    /// A gesture with its own test in gamepad.rs (View tap and hold, L3 hold, both sticks held).
    Gesture(&'static str),
    /// Done another way on the controller, named here.
    Via(&'static str),
    /// Listed in `gamepad::KEYBOARD_ONLY` (none since the launcher's NEW GAME, BL-3014).
    #[allow(dead_code)]
    KeyboardOnly,
}
use Route::*;

const fn b(b: B) -> Source {
    Source::Button(b)
}
const FIELD: Ctx = Ctx::Field;
const FIGHT: Ctx = Ctx::Battle { over: false };
const MOVE: [K; 8] = [K::ArrowUp, K::ArrowDown, K::ArrowLeft, K::ArrowRight, K::KeyW, K::KeyS, K::KeyA, K::KeyD];

/// (screen's source file, action, the keys the game reads for it, the controller's way).
const ACTIONS: &[(&str, &str, &[K], Route)] = &[
    // The POKéMON screen, Summary and the name entry (open with the start menu closed: the field's mapping).
    ("team_screen.rs", "move the cursor", &MOVE, Key(FIELD, b(B::DPadUp))),
    ("team_screen.rs", "choose; type the highlighted key", &[K::Space], Key(FIELD, b(B::South))),
    ("team_screen.rs", "back; delete a letter", &[K::ShiftLeft, K::Backspace], Key(FIELD, b(B::East))),
    ("team_screen.rs", "finish the name", &[K::Enter], Via("the OK key on the name entry")),
    ("team_screen.rs", "leave the name entry", &[K::Escape], Via("B deletes the letters, then OK with nothing typed keeps the old name (FireRed)")),
    ("team_screen.rs", "change the name entry's page", &[K::PageDown, K::KeyB], Key(FIELD, b(B::North))),
    ("team_screen.rs", "change the tab; step through the team", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::LeftTrigger))),
    ("team_screen.rs", "open the team; party order", &[K::KeyT], Key(FIELD, b(B::West))),
    ("team_screen.rs", "open the boxes", &[K::KeyX], Key(FIELD, b(B::North))),
    ("team_screen.rs", "nickname the highlighted Pokemon", &[K::KeyF], Key(FIELD, b(B::RightTrigger2))),
    // The POKéMON screen a script opened and waits on (its chooser, the move lists): its own buttons, not a line of words.
    ("team_screen.rs", "a script's chooser: choose", &[K::Space], Key(Ctx::Chooser, b(B::South))),
    ("team_screen.rs", "a script's chooser: nothing chosen", &[K::ShiftLeft, K::Backspace], Key(Ctx::Chooser, b(B::East))),
    ("team_screen.rs", "a trade's chooser: the boxes", &[K::KeyX], Key(Ctx::Chooser, b(B::North))),
    ("pokedex_screen.rs", "show the kind's next form (FV-8)", &[K::KeyX], Key(FIELD, b(B::North))),
    // The boxes.
    ("boxes_screen.rs", "move the cursor; the action buttons", &MOVE, Key(FIELD, b(B::DPadLeft))),
    ("boxes_screen.rs", "choose; put down", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("boxes_screen.rs", "back; put back", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    ("boxes_screen.rs", "change the box", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::LeftTrigger))),
    // The BAG.
    ("bag_screen.rs", "move the cursor", &MOVE, Key(FIELD, b(B::DPadDown))),
    ("bag_screen.rs", "choose", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("bag_screen.rs", "back", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    ("bag_screen.rs", "change the pocket", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::RightTrigger))),
    ("bag_screen.rs", "SELECT lifts an item to move it within its pocket", &[K::KeyN], Gesture("tap View")),
    ("bag_screen.rs", "X changes the pocket's sort", &[K::KeyX], Key(FIELD, b(B::North))),
    // The shop (S-6): the Bag's keys, through the same buttons.
    ("shop_screen.rs", "move the cursor; how many", &MOVE, Key(FIELD, b(B::DPadDown))),
    ("shop_screen.rs", "choose", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("shop_screen.rs", "back", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    ("shop_screen.rs", "change the pocket", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::RightTrigger))),
    // The Trainer Card.
    ("trainer_card.rs", "close", &[K::Backspace, K::Escape, K::ShiftLeft], Key(FIELD, b(B::East))),
    ("trainer_card.rs", "turn the card over", &[K::Enter, K::Space], Key(FIELD, b(B::South))),
    // The FAME CHECKER (the list of people, then a person's facts).
    ("fame_screen.rs", "move the cursor", &MOVE, Key(FIELD, b(B::DPadDown))),
    ("fame_screen.rs", "open a person's facts; the next page of a fact", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("fame_screen.rs", "back; close", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    // The town map (a wall map, and FLY's choice).
    ("town_map_screen.rs", "move the cursor", &MOVE, Key(FIELD, b(B::DPadDown))),
    ("town_map_screen.rs", "choose a town to FLY to", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("town_map_screen.rs", "back", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    ("town_map_screen.rs", "START: the cursor to the player's icon, the switch button, the cancel button", &[K::KeyX], Key(FIELD, b(B::North))),
    // The HALL OF FAME's record screen (a team entering it, and the PC's row).
    ("hall_of_fame_screen.rs", "turn to the other teams", &[K::ArrowLeft, K::KeyA, K::ArrowRight, K::KeyD], Key(FIELD, Source::Stick(Dir::Left))),
    ("hall_of_fame_screen.rs", "close", &[K::ShiftLeft, K::Backspace, K::Escape, K::Space, K::Enter], Key(FIELD, b(B::South))),
    // The POKéDEX.
    ("pokedex_screen.rs", "close", &[K::Backspace, K::Escape, K::ShiftLeft], Key(FIELD, b(B::East))),
    ("pokedex_screen.rs", "up and down the list", &[K::ArrowUp, K::KeyW, K::ArrowDown, K::KeyS], Key(FIELD, Source::Stick(Dir::Down))),
    ("pokedex_screen.rs", "jump a page", &[K::ArrowLeft, K::KeyA, K::ArrowRight, K::KeyD], Key(FIELD, b(B::DPadRight))),
    ("pokedex_screen.rs", "change the tab", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::LeftTrigger))),
    // OPTION.
    ("option_screen.rs", "move in the group", &[K::ArrowUp, K::ArrowDown], Option(b(B::DPadDown))),
    ("option_screen.rs", "change the group", &[K::KeyQ, K::KeyE], Option(b(B::RightTrigger))),
    ("option_screen.rs", "change the highlighted row", &[K::ArrowLeft, K::ArrowRight, K::Enter, K::NumpadEnter, K::Space], Option(b(B::South))),
    // The start menu and SAVE's question.
    ("start_menu.rs", "open the start menu", &[K::Enter], Key(FIELD, b(B::Start))),
    ("start_menu.rs", "move the cursor", &MOVE, Key(Ctx::StartMenu, b(B::DPadUp))),
    ("start_menu.rs", "choose", &[K::Space, K::Enter], Key(Ctx::StartMenu, b(B::South))),
    ("start_menu.rs", "back", &[K::Backspace, K::Escape, K::ShiftLeft], Key(Ctx::StartMenu, b(B::East))),
    ("start_menu.rs", "party order", &[K::KeyT], Key(Ctx::StartMenu, b(B::West))),
    // Reporting a problem (RP-1, RP-7): the gesture anywhere, and the report screen read as the start menu.
    ("report.rs", "report a problem", &[K::F8], Gesture("hold both sticks in for a second")),
    ("report.rs", "report screen: move", &MOVE, Key(Ctx::StartMenu, b(B::DPadUp))),
    ("report.rs", "report screen: choose, go on", &[K::Space, K::Enter], Key(Ctx::StartMenu, b(B::South))),
    ("report.rs", "report screen: keep it as it is", &[K::Escape, K::Backspace, K::ShiftLeft], Key(Ctx::StartMenu, b(B::East))),
    ("start_menu.rs", "choose the save SAVE writes", &[K::KeyQ, K::KeyE], Key(Ctx::SaveQuestion, b(B::RightTrigger))),
    ("launcher.rs", "move the cursor", &MOVE, Key(Ctx::Launcher, b(B::DPadUp))),
    ("launcher.rs", "choose", &[K::Space, K::Enter], Key(Ctx::Launcher, b(B::South))),
    ("launcher.rs", "back", &[K::Backspace, K::Escape, K::ShiftLeft], Key(Ctx::Launcher, b(B::East))),
    ("launcher.rs", "delete a save or a copy", &[K::Delete], Key(Ctx::Launcher, b(B::West))),
    // Battle.
    ("battle_screen.rs", "a move", &[K::Digit1, K::Digit2, K::Digit3, K::Digit4], Key(FIGHT, b(B::South))),
    ("battle_screen.rs", "run", &[K::Digit5], Key(FIGHT, b(super::BATTLE_RUN_BUTTON))),
    ("battle_screen.rs", "the team chooser", &[K::Digit6], Key(FIGHT, b(B::RightTrigger2))),
    ("battle_screen.rs", "the BAG", &[K::Digit7], Key(FIGHT, b(B::LeftTrigger2))),
    ("battle_screen.rs", "MEGA EVOLUTION", &[K::KeyM], Key(FIGHT, b(super::BATTLE_MEGA_BUTTON))),
    ("battle_screen.rs", "throw the selected ball", &[K::KeyC], Key(FIGHT, b(super::BATTLE_BALL_BUTTON))),
    ("battle_screen.rs", "step the selected ball", &[K::ArrowLeft, K::ArrowRight], Key(FIGHT, b(B::DPadLeft))),
    ("battle_screen.rs", "restart the practice battle (hidden runs only)", &[K::KeyR], Key(FIGHT, b(B::RightThumb))),
    ("battle_screen.rs", "leave the practice battle (hidden runs only)", &[K::Escape], Key(FIGHT, b(B::Select))),
    ("battle_director.rs", "pass a page that waits (a person's words in battle)", &[K::Space, K::Enter], Key(Ctx::BattlePage, b(B::South))),
    ("battle_screen.rs", "chooser and Forget which move?: move", &[K::ArrowUp, K::ArrowDown, K::ArrowLeft, K::ArrowRight], Key(Ctx::BattleTeam, b(B::DPadUp))),
    ("battle_screen.rs", "chooser and Forget which move?: choose", &[K::Enter, K::Space], Key(Ctx::BattleTeam, b(B::South))),
    ("battle_screen.rs", "chooser and Forget which move?: back", &[K::Escape, K::ShiftLeft], Key(Ctx::BattleTeam, b(B::East))),
    ("battle_screen.rs", "chooser: send in a Pokémon by its own button", &[K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6], Key(Ctx::BattleTeam, b(B::RightTrigger2))),
    ("battle_screen.rs", "chooser: the Pokémon that can be sent in, by the nth direct button", &[K::F15, K::F16, K::F17, K::F18, K::F19], Key(Ctx::BattleSend, b(B::West))),
    ("battle_screen.rs", "chooser: a Pokémon's stats, LT held with its button", &[K::KeyI], Key(Ctx::BattleTeam, b(B::LeftTrigger2))),
    ("battle_screen.rs", "Forget which move?: a move's own button", &[K::F21, K::F22, K::F23, K::F24], Key(Ctx::BattleLearn, b(B::West))),
    // The field: scripts, the start question, walking, the camera.
    ("field_screen.rs", "continue the text", &[K::Enter, K::Space], Key(Ctx::Dialogue, b(B::South))),
    // The player's PC's item storage asks how many (and YES / NO): the list context's keys.
    ("field_screen.rs", "item storage: how many; YES or NO", &MOVE, Key(Ctx::List { back: true, direct: false }, b(B::DPadUp))),
    ("field_screen.rs", "item storage: choose", &[K::Space, K::Enter], Key(Ctx::List { back: true, direct: false }, b(B::South))),
    ("field_screen.rs", "item storage: back", &[K::Escape, K::Backspace, K::ShiftLeft], Key(Ctx::List { back: true, direct: false }, b(B::East))),
    // The lists a script asks (choice_screen.rs, LP-6): the cursor, A chooses, B backs out where the list lets B answer, and a
    // two-row list keeps its direct keys (key 2 is X; key 1 is the cursor's own first row, A).
    ("choice_screen.rs", "move the cursor", &MOVE, Key(Ctx::List { back: true, direct: false }, b(B::DPadUp))),
    ("choice_screen.rs", "choose", &[K::Space, K::Enter], Key(Ctx::List { back: true, direct: false }, b(B::South))),
    ("choice_screen.rs", "back (where B answers)", &[K::Escape, K::Backspace, K::ShiftLeft], Key(Ctx::List { back: true, direct: false }, b(B::East))),
    ("choice_screen.rs", "a two-row list's direct keys", &[K::Digit1, K::Digit2], Key(Ctx::List { back: true, direct: true }, b(B::West))),
    ("main.rs", "open and close OPTION", &[K::Tab], Key(Ctx::Menu, b(B::East))),
    ("main.rs", "the volume rows of OPTION, SOUND", &[K::F21, K::F22], Option(b(B::South))),
    ("main.rs", "hide or show the text box", &[K::F1], Key(FIELD, b(B::LeftTrigger2))),
    ("main.rs", "open the help system", &[K::KeyF], Key(FIELD, b(B::RightTrigger2))),
    ("main.rs", "close OPTION; leave the practice battle", &[K::Escape], Key(FIGHT, b(B::Select))),
    ("main.rs", "game speed", &[K::KeyZ], Gesture("hold L3")),
    ("main.rs", "the practice battle (hidden runs only: battle_slice is off in a player's game)", &[K::KeyB], Key(FIELD, b(B::North))),
    ("main.rs", "save", &[K::F5], Via("SAVE in the start menu")),
    ("main.rs", "reset the camera", &[K::KeyR], Key(FIELD, b(B::RightThumb))),
    ("team_screen.rs", "SELECT starts a switch", &[K::KeyN], Gesture("tap View")),
    ("ride_field.rs", "use the item on SELECT", &[K::KeyN], Gesture("tap View")),
    ("ride_field.rs", "the SELECT picker: choose an item by its D-pad direction", &[K::ArrowUp, K::ArrowRight, K::ArrowDown, K::ArrowLeft], Key(FIELD, b(B::DPadUp))),
    ("ride_field.rs", "the SELECT picker: put away", &[K::Escape, K::ShiftLeft], Key(FIELD, b(B::East))),
    ("ride_field.rs", "ride", &[K::KeyX], Key(FIELD, b(B::North))),
    ("main.rs", "turn the camera", &[K::KeyQ, K::KeyE], Key(FIELD, b(B::RightTrigger))),
    ("main.rs", "talk, interact", &[K::Enter, K::Space], Key(FIELD, b(B::South))),
    ("main.rs", "walk", &MOVE, Key(FIELD, Source::Stick(Dir::Left))),
    ("main.rs", "run", &[K::ShiftLeft, K::ShiftRight], Key(FIELD, b(B::East))),
    ("display.rs", "fullscreen", &[K::AltLeft, K::AltRight, K::Enter, K::F11, K::F12], Gesture("hold View")),
    ("evolution_screen.rs", "go on after the lines", &[K::Space, K::Enter], Key(FIELD, b(B::South))),
    ("evolution_screen.rs", "stop the evolution", &[K::ShiftLeft, K::Backspace, K::Escape], Key(FIELD, b(B::East))),
    ("slice_start.rs", "choose a starter", &[K::Digit1, K::Digit2, K::Digit3], Key(Ctx::Starter, b(B::West))),
];

/// Each screen's source, read for the keys it uses.
const SOURCES: &[(&str, &str)] = &[
    ("team_screen.rs", include_str!("team_screen.rs")),
    ("name_entry.rs", include_str!("../app-base/src/name_entry.rs")),
    ("bag_screen.rs", include_str!("bag_screen.rs")),
    ("trainer_card.rs", include_str!("trainer_card.rs")),
    ("fame_screen.rs", include_str!("fame_screen.rs")),
    ("town_map_screen.rs", include_str!("town_map_screen.rs")),
    ("hall_of_fame_screen.rs", include_str!("hall_of_fame_screen.rs")),
    ("pokedex_screen.rs", include_str!("pokedex_screen.rs")),
    ("option_screen.rs", include_str!("option_screen.rs")),
    ("start_menu.rs", include_str!("start_menu.rs")),
    ("launcher.rs", include_str!("launcher.rs")),
    ("battle_screen.rs", include_str!("battle_screen.rs")),
    ("field_screen.rs", include_str!("field_screen.rs")),
    ("choice_screen.rs", include_str!("choice_screen.rs")),
    ("main.rs", include_str!("main.rs")),
    ("display.rs", include_str!("display.rs")),
    ("slice_start.rs", include_str!("slice_start.rs")),
    ("evolution_screen.rs", include_str!("evolution_screen.rs")),
    ("boxes_screen.rs", include_str!("boxes_screen.rs")),
    ("pokemon_screen.rs", include_str!("pokemon_screen.rs")),
    ("bag_draw.rs", include_str!("bag_draw.rs")),
    ("shop_screen.rs", include_str!("shop_screen.rs")),
    ("shop_draw.rs", include_str!("shop_draw.rs")),
    ("ride_field.rs", include_str!("ride_field.rs")),
];

/// The keys a source reads: every `KeyCode::X` outside its tests, except where the game presses, releases
/// or resets keys itself, and OPTION's rows (they are chosen on OPTION, not read as keys).
fn keys_read(src: &str) -> Vec<(usize, String)> {
    let body = src.split("#[cfg(test)]").next().unwrap_or(src);
    let mut out = Vec::new();
    for (n, line) in body.lines().enumerate() {
        let l = line.trim_start();
        if l.starts_with("//") || !l.contains("KeyCode::") {
            continue;
        }
        let skip = ["press(", "release(", "reset(", "pick == Some(", "row(KeyCode::", "const ACTIONS: [KeyCode", "=> p."];
        if skip.iter().any(|s| l.contains(s)) {
            continue;
        }
        let mut rest = l;
        while let Some(i) = rest.find("KeyCode::") {
            rest = &rest[i + "KeyCode::".len()..];
            let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            out.push((n + 1, name));
        }
    }
    out
}

#[test]
fn every_action_has_a_controller_route() {
    for (file, action, keys, route) in ACTIONS {
        match *route {
            Key(ctx, source) => {
                let sent = keys_for(ctx, source, true, &mut 0);
                assert!(keys.iter().any(|k| sent.contains(k)), "{file}: \"{action}\": {source:?} in {ctx:?} sends {sent:?}, none of {keys:?}");
            }
            Option(source) => {
                let mut row = 0;
                let sent = keys_for(Ctx::Menu, source, true, &mut row);
                let changes_row = sent.iter().any(|k| option_screen::all().any(|r| r.key == *k));
                assert!(row != 0 || changes_row, "{file}: \"{action}\": {source:?} on OPTION does nothing");
            }
            Gesture(why) | Via(why) => assert!(!why.is_empty(), "{file}: \"{action}\" names no way"),
            KeyboardOnly => {
                assert!(keys.iter().all(|k| KEYBOARD_ONLY.iter().any(|(e, _)| e == k)), "{file}: \"{action}\" is keyboard-only but not in gamepad::KEYBOARD_ONLY");
            }
        }
    }
    // The named exceptions are exactly the keyboard-only actions here.
    for (k, why) in KEYBOARD_ONLY {
        assert!(ACTIONS.iter().any(|(_, _, keys, r)| matches!(r, KeyboardOnly) && keys.contains(&k)), "KEYBOARD_ONLY lists {k:?} ({why}) but no action uses it");
    }
}

/// The owner's find (0.17.3 on, the party screen's hint row read "LT SWITCH"): every SELECT route (the party's switch, the BAG's move, the key
/// item on SELECT, any other switch or reorder, all on the game's SELECT key) is the controller's SELECT button (View, a tap), and no route puts
/// that key on another button. SELECT's key is read from `team_screen::SELECT_KEY`, never repeated here.
#[test]
fn every_select_route_is_the_pads_select_button() {
    use crate::bindings::{of, Pad as Way};
    use firered_native_prototype::controls_guide::Role;
    let select_key = crate::team_screen::SELECT_KEY;
    let mut seen = 0;
    for (file, action, keys, route) in ACTIONS {
        if !keys.contains(&select_key) {
            continue;
        }
        seen += 1;
        match *route {
            Gesture(why) => assert_eq!(why, "tap View", "{file}: \"{action}\""),
            Key(_, Source::Button(button)) => assert_eq!(button, B::Select, "{file}: \"{action}\" is on {button:?}, not SELECT"),
            other => panic!("{file}: \"{action}\": {other:?} is not the SELECT button"),
        }
    }
    assert!(seen >= 2, "the party's switch and the key item are both SELECT routes");
    // The guide's line, and what a tap of View sends outside battle.
    assert!(matches!(of(Role::Select).map(|b| b.pad), Some(Way::Tap(B::Select))), "the guide names View for SELECT");
    let (mut since, mut fired) = (None, false);
    assert_eq!(super::view_gesture(&mut since, &mut fired, true, true, false, 1.0), None);
    assert_eq!(super::view_gesture(&mut since, &mut fired, false, false, false, 1.1), Some(select_key), "a tap of View sends SELECT's key");
    // LT is not SELECT in any context any more.
    for ctx in [Ctx::Field, Ctx::Boxes, Ctx::Menu, Ctx::StartMenu, Ctx::List { back: true, direct: false }] {
        assert!(!keys_for(ctx, b(B::LeftTrigger2), true, &mut 0).contains(&select_key), "{ctx:?}: LT must not send SELECT");
    }
}

#[test]
fn every_key_a_screen_reads_has_a_line_in_the_table() {
    let mut missing = Vec::new();
    for (file, src) in SOURCES {
        for (line, name) in keys_read(src) {
            let listed = ACTIONS.iter().any(|(f, _, keys, _)| f == file && keys.iter().any(|k| format!("{k:?}") == name));
            if !listed {
                missing.push(format!("{file}:{line} reads KeyCode::{name}"));
            }
        }
    }
    assert!(missing.is_empty(), "keys read with no controller route listed (add the action to controller_routes.rs):\n{}", missing.join("\n"));
}

/// BL-3250: the controls guide names only what the game binds. Each line of `bindings::GUIDE` points at a row of this table: the
/// keys the page names are among the row's keys, and the controller's button it names is the row's own route.
#[test]
fn the_guide_names_only_bindings_the_game_has() {
    use crate::bindings::{GUIDE, Pad as Way};
    for bind in GUIDE {
        let Some((file, action)) = bind.row else {
            assert!(bind.keys.is_empty(), "{:?}: no row, so no keys", bind.role);
            continue;
        };
        let (_, _, keys, route) = ACTIONS.iter().find(|(f, a, _, _)| *f == file && *a == action).unwrap_or_else(|| panic!("{:?}: no row \"{action}\" of {file}", bind.role));
        for k in bind.keys {
            assert!(keys.contains(k), "{:?}: the page names {k:?}, the row \"{action}\" has {keys:?}", bind.role);
        }
        match (*route, bind.pad) {
            (Key(_, Source::Button(button)), Way::Buttons(named, _)) => assert!(named.contains(&button), "{:?}: the route is {button:?}, the page names {named:?}", bind.role),
            (Key(_, Source::Stick(_)), Way::Dpad) => {}
            (Gesture(_), Way::Hold(_) | Way::Tap(_)) | (Via(_), Way::Words(_)) => {}
            (Key(_, Source::Button(button)), Way::Hold(named)) => assert_eq!(button, named, "{:?}", bind.role),
            (Key(_, _), Way::Words(_)) => {}
            (route, pad) => panic!("{:?}: the row's way {route:?} does not match the page's {pad:?}", bind.role),
        }
    }
}

/// BL-3250: every player-facing binding of the field and the battle is on the guide, or named here with why it is not.
#[test]
fn every_player_facing_binding_is_on_the_guide() {
    use crate::bindings::GUIDE;
    const LEFT_OUT: &[(&str, &str)] = &[
        ("main.rs", "the volume rows of OPTION, SOUND"),
        ("main.rs", "close OPTION; leave the practice battle"),
        ("main.rs", "the practice battle (hidden runs only: battle_slice is off in a player's game)"),
        ("battle_screen.rs", "step the selected ball"),
        ("battle_screen.rs", "restart the practice battle (hidden runs only)"),
        ("battle_screen.rs", "leave the practice battle (hidden runs only)"),
        ("battle_director.rs", "pass a page that waits (a person's words in battle)"),
        ("battle_screen.rs", "chooser and Forget which move?: move"),
        ("battle_screen.rs", "chooser and Forget which move?: choose"),
        ("battle_screen.rs", "chooser and Forget which move?: back"),
        ("battle_screen.rs", "chooser: send in a Pok\u{e9}mon by its own button"),
        ("battle_screen.rs", "chooser: the Pok\u{e9}mon that can be sent in, by the nth direct button"),
        ("battle_screen.rs", "chooser: a Pok\u{e9}mon's stats, LT held with its button"),
        ("battle_screen.rs", "Forget which move?: a move's own button"),
    ];
    let mut missing = Vec::new();
    for (file, action, _, _) in ACTIONS {
        if !["main.rs", "display.rs", "battle_screen.rs"].contains(file) {
            continue;
        }
        let on_guide = GUIDE.iter().any(|b| b.row == Some((*file, *action)));
        if !on_guide && !LEFT_OUT.contains(&(*file, *action)) {
            missing.push(format!("{file}: \"{action}\""));
        }
    }
    assert!(missing.is_empty(), "bindings the controls guide should show (add them to bindings.rs, or to LEFT_OUT with why):\n{}", missing.join("\n"));
}

/// BL-3292 (the owner's photo: the Pokedex card after a catch showed "Space / Enter" on a controller): the button a line waits for is
/// named in the cue (`wait_cue`, and the `cue` of `text_box` and `question_box`) for the device in use, through `field_hud::confirm_key`;
/// no screen hands the cue a keyboard constant or a key word. Every source file is read, so a new screen that spawns a cue is covered.
#[test]
fn no_screen_gives_a_wait_cue_a_keyboard_label() {
    let mut bad = Vec::new();
    for entry in ["src", "app-base/src"].iter().flat_map(|d| std::fs::read_dir(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join(d)).unwrap()).flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        // The code before the file's own tests module.
        let src = src.replace("\r\n", "\n");
        let body = src.split("\n#[cfg(test)]\nmod tests").next().unwrap_or(&src);
        for (n, line) in body.lines().enumerate() {
            let l = line.trim_start();
            let cue_call = l.contains("wait_cue(") || l.contains("text_box(") || l.contains("question_box(");
            if l.starts_with("//") || l.contains("fn wait_cue") || !cue_call {
                continue;
            }
            if l.contains("prompt_keys::") || ["\"Space", "\"Enter", "\"Esc", "\"Shift"].iter().any(|k| l.contains(k)) {
                bad.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), n + 1, l));
            }
        }
    }
    assert!(bad.is_empty(), "a cue names a keyboard key on a controller; use field_hud::confirm_key(pad_ui, &pad):\n{}", bad.join("\n"));
}
