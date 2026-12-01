//! The controls guide drawn (BL-3250, 0.10.5): FireRed's look for its controls guide (oak_speech.c `ControlsGuide_*`): a
//! blue screen with a darker bar at the top carrying the title at the left and "A NEXT" at the right, the text in windows
//! on the blue, and a picture of the buttons beside it. The picture is the player's own device drawn with the game's own
//! shapes (no download): an Xbox or a PlayStation controller by what is in his hands, the keyboard and mouse when there is
//! none; the buttons of the page are lit on it. The words are `controls_guide.rs`'s table, FireRed's where it has them;
//! the keys and buttons are `bindings.rs`'s, the game's own.
//! Used by the welcome (`welcome_screen.rs`) and by OPTION's HELP, which opens the same pages again.
use super::bindings::{self, Pad as Way};
use super::gamepad::{Pad, Style, button_name};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens as t;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::controls_guide::{self as guide, Role, Words};
use firered_native_prototype::intro::Intro;

/// FireRed's blue behind the pages (the controls guide's background tiles) and the darker bar over it.
pub(super) const BLUE: Color = Color::srgb(0.16, 0.30, 0.62);
const BAR_BLUE: Color = Color::srgb(0.08, 0.16, 0.40);
const BODY: Color = Color::srgb(0.90, 0.93, 0.97);
const KEY: Color = Color::srgb(0.78, 0.83, 0.91);
const LIT: Color = t::GOLD;
const LIT_INK: Color = t::INK;
const SOON_CHIP: Color = Color::srgb(0.55, 0.62, 0.78);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Device {
    Xbox,
    PlayStation,
    Keyboard,
}

/// The device in the player's hands: the controller last used (Xbox or PlayStation names), else keyboard and mouse.
pub(super) fn device(pad: &Pad) -> Device {
    if pad.shows_pad() {
        match pad.style_in_use() {
            Style::PlayStation => Device::PlayStation,
            Style::Xbox => Device::Xbox,
        }
    } else {
        Device::Keyboard
    }
}

fn pad_name(d: Device, b: Gb) -> &'static str {
    button_name(if d == Device::PlayStation { Style::PlayStation } else { Style::Xbox }, b)
}

/// What the player presses for a role on this device: from the game's own binding of it (`bindings::GUIDE`); "—" for what is
/// not built yet (no button is promised).
pub(super) fn button(role: Role, d: Device) -> String {
    let Some(b) = bindings::of(role) else { return "—".into() };
    if d == Device::Keyboard {
        let keys = bindings::keys_label(b.keys);
        return if role == Role::Run { format!("Hold {keys}") } else { keys };
    }
    let n = |button: Gb| pad_name(d, button);
    match b.pad {
        Way::Dpad => format!("{} / Left stick", n(Gb::DPadUp)),
        Way::Buttons(buttons, separator) => buttons.iter().map(|x| n(*x)).collect::<Vec<_>>().join(separator),
        Way::Hold(x) => format!("Hold {}", n(x)),
        Way::Tap(x) => format!("Tap {}", n(x)),
        Way::Words(words) => words.into(),
    }
}

/// The words of a line: FireRed's by label, or the table's own.
pub(super) fn words(intro: &Intro, w: Words) -> String {
    match w {
        Words::FireRed(label) => intro.pages(label, "", "").map(|p| p.join(" ").replace('\n', " ")).unwrap_or_default(),
        Words::Own(s) => s.to_string(),
    }
}

/// One shape of the drawing, absolutely placed in its box.
fn shape(root: &mut ChildSpawnerCommands, kit: &Kit, (x, y, w, h): (f32, f32, f32, f32), radius: f32, fill: Color, label: Option<(&str, Color)>) {
    let mut e = root.spawn((
        Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
        BackgroundColor(fill),
        BorderRadius::all(px(radius)),
    ));
    if let Some((text, ink)) = label {
        e.with_child(kit.text(t::BODY_SMALL, text, ink));
    }
}

/// The picture of the device with the buttons of `lit` lit.
pub(super) fn controller(root: &mut ChildSpawnerCommands, kit: &Kit, d: Device, lit: &[Role]) {
    let on = |roles: &[Role]| roles.iter().any(|r| lit.contains(r));
    let colour = |l: bool| if l { LIT } else { KEY };
    let ink = |l: bool| if l { LIT_INK } else { t::INK_SOFT };
    root.spawn(Node { width: px(420.), height: px(240.), ..default() }).with_children(|b| match d {
        Device::Keyboard => {
            let cap = |b: &mut ChildSpawnerCommands, at: (f32, f32, f32, f32), label: &str, l: bool| shape(b, kit, at, 6., colour(l), Some((label, ink(l))));
            let wasd = on(&[Role::Move]);
            let turn = on(&[Role::Tabs, Role::CameraTurn]);
            cap(b, (10., 8., 44., 38.), "Q", turn);
            cap(b, (60., 8., 44., 38.), "W", wasd);
            cap(b, (110., 8., 44., 38.), "E", turn);
            for (x, s) in [(10., "A"), (60., "S"), (110., "D")] {
                cap(b, (x, 52., 44., 38.), s, wasd);
            }
            cap(b, (230., 8., 44., 38.), "Up", wasd);
            cap(b, (184., 52., 44., 38.), "Left", wasd);
            cap(b, (230., 52., 44., 38.), "Down", wasd);
            cap(b, (276., 52., 44., 38.), "Right", wasd);
            shape(b, kit, (340., 8., 62., 84.), 30., colour(on(&[Role::Camera])), Some(("Mouse", ink(on(&[Role::Camera])))));
            cap(b, (10., 100., 150., 38.), "Shift", on(&[Role::B, Role::Run]));
            cap(b, (170., 100., 150., 38.), "Space", on(&[Role::A]));
            cap(b, (330., 100., 72., 38.), "Enter", on(&[Role::Menu]));
            cap(b, (10., 146., 50., 38.), "Esc", on(&[Role::B]));
            cap(b, (70., 146., 90., 38.), "1 2 3 4", on(&[Role::BattleMoves]));
            cap(b, (170., 146., 44., 38.), "5", on(&[Role::BattleRun]));
            cap(b, (220., 146., 44., 38.), "6", on(&[Role::BattleTeam]));
            cap(b, (270., 146., 44., 38.), "7", on(&[Role::BattleBag]));
            cap(b, (320., 146., 44., 38.), "C", on(&[Role::BattleBall]));
            let row = [("Tab", Role::Option), ("T", Role::Team), ("R", Role::CameraReset), ("Z", Role::GameSpeed), ("F1", Role::TextBox), ("F5", Role::Save), ("F11", Role::Fullscreen), ("F12", Role::Fullscreen)];
            for (i, (label, role)) in row.into_iter().enumerate() {
                cap(b, (10. + 50. * i as f32, 192., 44., 38.), label, on(&[role]));
            }
        }
        Device::Xbox | Device::PlayStation => {
            let ps = d == Device::PlayStation;
            let o = 40.;
            shape(b, kit, (o, 36., 340., 170.), 76., BODY, None);
            let (lb, rb) = (pad_name(d, Gb::LeftTrigger), pad_name(d, Gb::RightTrigger));
            let turn = on(&[Role::Tabs, Role::CameraTurn]);
            let (lt, rt) = (pad_name(d, Gb::LeftTrigger2), pad_name(d, Gb::RightTrigger2));
            shape(b, kit, (o + 24., 12., 92., 24.), 10., colour(turn || on(&[Role::BattleRun])), Some((lb, ink(turn || on(&[Role::BattleRun])))));
            shape(b, kit, (o + 224., 12., 92., 24.), 10., colour(turn || on(&[Role::BattleBall])), Some((rb, ink(turn || on(&[Role::BattleBall])))));
            shape(b, kit, (o + 124., 8., 44., 24.), 10., colour(on(&[Role::BattleBag])), Some((lt, ink(on(&[Role::BattleBag])))));
            shape(b, kit, (o + 172., 8., 44., 24.), 10., colour(on(&[Role::BattleTeam])), Some((rt, ink(on(&[Role::BattleTeam])))));
            let mv = on(&[Role::Move]);
            let ls = mv || on(&[Role::GameSpeed]);
            shape(b, kit, (o + 40., 54., 52., 52.), 26., colour(ls), Some(("L", ink(ls))));
            shape(b, kit, (o + 56., 120., 52., 16.), 4., colour(mv), None);
            shape(b, kit, (o + 74., 102., 16., 52.), 4., colour(mv), None);
            let cam = on(&[Role::Camera, Role::CameraReset]);
            shape(b, kit, (o + 178., 120., 52., 52.), 26., colour(cam), Some(("R", ink(cam))));
            let moves = on(&[Role::BattleMoves]);
            let face = |b: &mut ChildSpawnerCommands, at: (f32, f32), button: Gb, l: bool| {
                let label = if ps { ["Tri", "Sq", "O", "X"][[Gb::North, Gb::West, Gb::East, Gb::South].iter().position(|x| *x == button).unwrap_or(0)] } else { pad_name(d, button) };
                shape(b, kit, (o + at.0, at.1, 32., 32.), 16., colour(l), Some((label, ink(l))));
            };
            face(b, (248., 50.), Gb::North, moves);
            face(b, (216., 82.), Gb::West, moves || on(&[Role::Team]));
            face(b, (280., 82.), Gb::East, moves || on(&[Role::B, Role::Run]));
            face(b, (248., 114.), Gb::South, moves || on(&[Role::A]));
            shape(b, kit, (o + 196., 72., 30., 14.), 7., colour(on(&[Role::Menu])), None);
            shape(b, kit, (o + 112., 72., 30., 14.), 7., colour(on(&[Role::Fullscreen, Role::TextBox])), None);
        }
    });
}

/// One page of the guide, on FireRed's blue: the bar, the picture of the device, the lines.
pub(super) fn page(root: &mut ChildSpawnerCommands, kit: &Kit, intro: &Intro, pad: &Pad, n: usize) {
    let d = device(pad);
    let pages = guide::PAGES;
    let n = n.min(pages.len() - 1);
    let p = &pages[n];
    let (a, b) = if d == Device::Keyboard { (super::prompt_keys::OK, super::prompt_keys::BACK) } else { (pad_name(d, Gb::South), pad_name(d, Gb::East)) };
    let prompt = if n == 0 { format!("{a} NEXT") } else { format!("{a} NEXT   {b} BACK") };
    // The top bar: the title at the left, the page, and the buttons.
    root.spawn((
        Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), top: px(0.), height: px(52.), padding: UiRect::horizontal(px(28.)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() },
        BackgroundColor(BAR_BLUE),
    ))
    .with_children(|bar| {
        bar.spawn(kit.text(t::TITLE, p.title, Color::WHITE));
        bar.spawn(kit.text(t::BODY, format!("{} / {}", n + 1, pages.len()), Color::WHITE));
        bar.spawn(kit.text(t::BODY, prompt, Color::WHITE));
    });
    root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), top: px(52.), bottom: px(0.), padding: UiRect::all(px(28.)), column_gap: px(28.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: px(20.), ..default() })
        .with_children(|body| {
            parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(10.), align_items: AlignItems::Center, ..default() }, |pn| {
                controller(pn, kit, d, &guide::lit(n));
                pn.spawn(kit.text(t::BODY_SMALL, match d { Device::Keyboard => "Keyboard and mouse", Device::Xbox => "Xbox controller", Device::PlayStation => "PlayStation controller" }, t::INK_SOFT));
            });
            parts::panel(body, Node { width: px(t::CONTROLS_PAGE_W.min(560.)), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |pn| {
                if let Some(w) = p.intro {
                    pn.spawn(kit.text(t::DIALOGUE, words(intro, w), t::INK));
                    pn.spawn(kit.text(t::BODY_SMALL, "The buttons lit on the picture are the ones that do something.", t::INK_SOFT));
                }
                for c in p.controls {
                    pn.spawn(Node { column_gap: px(t::PANEL_PAD), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                        row.spawn(Node { width: px(190.), flex_shrink: 0., ..default() }).with_child(kit.text(t::TAB, button(c.role, d), if c.soon { t::INK_SOFT } else { t::INK }));
                        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4.), ..default() }).with_children(|col| {
                            col.spawn(kit.text(t::BODY, words(intro, c.words), if c.soon { t::INK_SOFT } else { t::INK }));
                            if c.soon {
                                col.spawn((Node { padding: UiRect::axes(px(8.), px(2.)), align_self: AlignSelf::FlexStart, ..default() }, BackgroundColor(SOON_CHIP), BorderRadius::all(px(8.)))).with_child(kit.text(t::BODY_SMALL, "soon", Color::WHITE));
                            }
                        });
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every role that works has a name on each of the three devices from the game's own binding; a role not built yet shows
    /// the dash and no button.
    #[test]
    fn every_control_is_named_on_every_device_from_its_binding() {
        for d in [Device::Xbox, Device::PlayStation, Device::Keyboard] {
            for role in guide::roles() {
                let name = button(role, d);
                let works = guide::PAGES.iter().flat_map(|p| p.controls).any(|c| c.role == role && !c.soon);
                assert!(!name.is_empty() && !name.contains('?'), "{role:?} on {d:?}: {name}");
                assert_eq!(works, bindings::of(role).is_some(), "{role:?}: a role that works has a binding, one that does not has none");
                assert_eq!(name == "—", !works, "{role:?} on {d:?}: {name}");
            }
        }
        assert_eq!(button(Role::A, Device::Keyboard), super::super::prompt_keys::OK);
        assert_eq!(button(Role::A, Device::PlayStation), "Cross");
        assert_eq!(button(Role::Tabs, Device::Xbox), "LB / RB");
        assert_eq!(button(Role::BattleBall, Device::Xbox), "RB");
        assert_eq!(button(Role::BattleRun, Device::Xbox), "LB");
        assert_eq!(button(Role::Fullscreen, Device::Keyboard), "F11, F12 or Alt + Enter");
        assert_eq!(button(Role::GameSpeed, Device::PlayStation), "Hold L3");
        assert_eq!(button(Role::CameraReset, Device::Xbox), "RS");
    }
}
