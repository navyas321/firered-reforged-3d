//! The controls guide drawn (BL-3250, 0.10.5): FireRed's look for its controls guide (oak_speech.c `ControlsGuide_*`): a
//! blue screen with a darker bar at the top carrying the title at the left and "A NEXT" at the right, the text in windows
//! on the blue, and a picture of the buttons beside it. The picture is the player's own device drawn with the game's own
//! shapes (no download): an Xbox or a PlayStation controller by what is in his hands, the keyboard and mouse when there is
//! none; the buttons of the page are lit on it. The words are `controls_guide.rs`'s table, FireRed's where it has them.
//! Used by the welcome (`welcome_screen.rs`) and by OPTION's HELP, which opens the same pages again.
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

/// What the player presses for a role on this device, in the words the bars use.
pub(super) fn button(role: Role, d: Device) -> String {
    use Device::Keyboard;
    let n = |b: Gb| pad_name(d, b);
    match (role, d == Keyboard) {
        (Role::Move, true) => "Arrows / WASD".into(),
        (Role::Move, false) => format!("{} / Left stick", n(Gb::DPadUp)),
        (Role::A, true) => super::prompt_keys::OK.into(),
        (Role::A, false) => n(Gb::South).into(),
        (Role::B, true) => super::prompt_keys::BACK.into(),
        (Role::B, false) => n(Gb::East).into(),
        (Role::Run, true) => "Hold Shift".into(),
        (Role::Run, false) => format!("Hold {}", n(Gb::East)),
        (Role::Menu, true) => "Enter".into(),
        (Role::Menu, false) => n(Gb::Start).into(),
        (Role::Camera, true) => "Mouse".into(),
        (Role::Camera, false) => "Right stick".into(),
        (Role::Tabs, true) => "Q / E".into(),
        (Role::Tabs, false) => format!("{} / {}", n(Gb::LeftTrigger), n(Gb::RightTrigger)),
        (Role::BattleMoves, true) => "1 2 3 4".into(),
        (Role::BattleMoves, false) => format!("{} {} {} {}", n(Gb::South), n(Gb::East), n(Gb::West), n(Gb::North)),
        (Role::BattleBallRun, true) => "C ball, 5 run".into(),
        (Role::BattleBallRun, false) => format!("{} ball, {} run", n(super::gamepad::BATTLE_BALL_BUTTON), n(super::gamepad::BATTLE_RUN_BUTTON)),
        (Role::Fullscreen, true) => "F".into(),
        (Role::Fullscreen, false) => format!("Hold {}", n(Gb::Select)),
        (Role::Select, true) => "—".into(),
        (Role::Select, false) => n(Gb::Select).into(),
        // Not built: no button is promised.
        (Role::Ride | Role::Fly | Role::TownMap, _) => "—".into(),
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
    root.spawn(Node { width: px(400.), height: px(200.), ..default() }).with_children(|b| match d {
        Device::Keyboard => {
            let cap = |b: &mut ChildSpawnerCommands, at: (f32, f32, f32, f32), label: &str, l: bool| shape(b, kit, at, 6., colour(l), Some((label, ink(l))));
            let wasd = on(&[Role::Move]);
            for (x, y, s) in [(10., 8., "Q"), (110., 8., "E")] {
                cap(b, (x, y, 44., 38.), s, on(&[Role::Tabs]));
            }
            cap(b, (60., 8., 44., 38.), "W", wasd);
            for (x, s) in [(10., "A"), (60., "S"), (110., "D")] {
                cap(b, (x, 52., 44., 38.), s, wasd);
            }
            cap(b, (230., 8., 44., 38.), "Up", wasd);
            cap(b, (184., 52., 44., 38.), "Left", wasd);
            cap(b, (230., 52., 44., 38.), "Down", wasd);
            cap(b, (276., 52., 44., 38.), "Right", wasd);
            shape(b, kit, (330., 8., 56., 84.), 28., colour(on(&[Role::Camera])), Some(("Mouse", ink(on(&[Role::Camera])))));
            cap(b, (10., 100., 150., 38.), "Shift", on(&[Role::B, Role::Run]));
            cap(b, (170., 100., 150., 38.), "Space", on(&[Role::A]));
            cap(b, (330., 100., 56., 38.), "Enter", on(&[Role::Menu]));
            cap(b, (10., 146., 60., 38.), "Esc", on(&[Role::B]));
            cap(b, (80., 146., 44., 38.), "F", on(&[Role::Fullscreen]));
            cap(b, (134., 146., 90., 38.), "1 2 3 4", on(&[Role::BattleMoves]));
            cap(b, (234., 146., 44., 38.), "C", on(&[Role::BattleBallRun]));
            cap(b, (288., 146., 44., 38.), "5", on(&[Role::BattleBallRun]));
        }
        Device::Xbox | Device::PlayStation => {
            let ps = d == Device::PlayStation;
            let o = 30.;
            shape(b, kit, (o, 26., 340., 150.), 70., BODY, None);
            let (lb, rb) = (pad_name(d, Gb::LeftTrigger), pad_name(d, Gb::RightTrigger));
            let tabs = on(&[Role::Tabs]);
            shape(b, kit, (o + 24., 4., 92., 24.), 10., colour(tabs || on(&[Role::BattleBallRun])), Some((lb, ink(tabs || on(&[Role::BattleBallRun])))));
            shape(b, kit, (o + 224., 4., 92., 24.), 10., colour(tabs || on(&[Role::BattleBallRun])), Some((rb, ink(tabs || on(&[Role::BattleBallRun])))));
            let mv = on(&[Role::Move]);
            shape(b, kit, (o + 40., 44., 52., 52.), 26., colour(mv), Some(("L", ink(mv))));
            shape(b, kit, (o + 56., 108., 52., 16.), 4., colour(mv), None);
            shape(b, kit, (o + 74., 90., 16., 52.), 4., colour(mv), None);
            let cam = on(&[Role::Camera]);
            shape(b, kit, (o + 178., 108., 52., 52.), 26., colour(cam), Some(("R", ink(cam))));
            let moves = on(&[Role::BattleMoves]);
            let face = |b: &mut ChildSpawnerCommands, at: (f32, f32), button: Gb, l: bool| {
                let label = if ps { ["Tri", "Sq", "O", "X"][[Gb::North, Gb::West, Gb::East, Gb::South].iter().position(|x| *x == button).unwrap_or(0)] } else { pad_name(d, button) };
                shape(b, kit, (o + at.0, at.1, 32., 32.), 16., colour(l), Some((label, ink(l))));
            };
            face(b, (248., 40.), Gb::North, moves);
            face(b, (216., 72.), Gb::West, moves);
            face(b, (280., 72.), Gb::East, moves || on(&[Role::B, Role::Run]));
            face(b, (248., 104.), Gb::South, moves || on(&[Role::A]));
            shape(b, kit, (o + 196., 62., 30., 14., ), 7., colour(on(&[Role::Menu])), None);
            shape(b, kit, (o + 112., 62., 30., 14.), 7., colour(on(&[Role::Fullscreen])), None);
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

    /// Every role of the game has a name on each of the three devices, and a role that works never shows the dash a
    /// role not built yet may show.
    #[test]
    fn every_control_is_named_on_every_device() {
        for d in [Device::Xbox, Device::PlayStation, Device::Keyboard] {
            for role in guide::roles() {
                let name = button(role, d);
                assert!(!name.is_empty() && !name.contains('?'), "{role:?} on {d:?}: {name}");
                let works = guide::PAGES.iter().flat_map(|p| p.controls).any(|c| c.role == role && !c.soon);
                if works {
                    assert_ne!(name, "—", "{role:?} works on {d:?}");
                }
            }
        }
        // The pages' buttons are the bars' buttons: A and B are the prompt bars' own words.
        assert_eq!(button(Role::A, Device::Keyboard), super::super::prompt_keys::OK);
        assert_eq!(button(Role::A, Device::PlayStation), "Cross");
        assert_eq!(button(Role::Tabs, Device::Xbox), "LB / RB");
        assert_eq!(button(Role::BattleBallRun, Device::Xbox), "RB ball, LB run");
    }
}
