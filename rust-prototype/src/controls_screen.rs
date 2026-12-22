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
        Way::LookStick => "Right stick".into(),
        Way::Words(words) => words.into(),
    }
}

/// The words of a line: FireRed's by label, or the table's own, which name SELECT as the device in use does (`select`, from
/// `ride_field::select_name`; BUG-5cc668d8).
pub(super) fn words(intro: &Intro, w: Words, select: &str) -> String {
    match w {
        Words::FireRed(label) => intro.pages(label, "", "").map(|p| p.join(" ").replace('\n', " ")).unwrap_or_default(),
        Words::Own(s) => guide::naming_select(s, select),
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
        // A label never wraps: a name wider than its shape is a fault the layout test catches, not a second line ("D-" over "pad").
        e.with_child((kit.text(t::BODY_SMALL, text, ink), bevy::text::TextLayout::new_with_linebreak(bevy::text::LineBreak::NoWrap)));
    }
}

/// The keyboard's drawing: each keycap's key(s) and where it stands. Its label is the key's name and it is lit when a binding of
/// the page has that key; the test checks the caps against the bindings both ways.
const CAPS: [(&[KeyCode], (f32, f32, f32, f32)); 32] = [
    (&[KeyCode::KeyQ], (10., 8., 44., 38.)),
    (&[KeyCode::KeyM], (170., 8., 44., 38.)),
    (&[KeyCode::KeyW], (60., 8., 44., 38.)),
    (&[KeyCode::KeyE], (110., 8., 44., 38.)),
    (&[KeyCode::KeyA], (10., 52., 44., 38.)),
    (&[KeyCode::KeyS], (60., 52., 44., 38.)),
    (&[KeyCode::KeyD], (110., 52., 44., 38.)),
    (&[KeyCode::KeyF], (157., 52., 26., 38.)),
    (&[KeyCode::KeyX], (176., 8., 44., 38.)),
    (&[KeyCode::ArrowUp], (230., 8., 44., 38.)),
    (&[KeyCode::ArrowLeft], (184., 52., 44., 38.)),
    (&[KeyCode::ArrowDown], (230., 52., 44., 38.)),
    (&[KeyCode::ArrowRight], (276., 52., 44., 38.)),
    (&[], (340., 8., 62., 84.)),
    (&[KeyCode::ShiftLeft], (10., 100., 150., 38.)),
    (&[KeyCode::Space], (170., 100., 150., 38.)),
    (&[KeyCode::Enter], (330., 100., 72., 38.)),
    (&[KeyCode::Escape], (10., 146., 50., 38.)),
    (&[KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4], (70., 146., 90., 38.)),
    (&[KeyCode::Digit5], (170., 146., 44., 38.)),
    (&[KeyCode::Digit6], (220., 146., 44., 38.)),
    (&[KeyCode::Digit7], (270., 146., 44., 38.)),
    (&[KeyCode::KeyC], (320., 146., 44., 38.)),
    (&[KeyCode::KeyN], (370., 146., 34., 38.)),
    (&[KeyCode::Tab], (10., 192., 44., 38.)),
    (&[KeyCode::KeyT], (60., 192., 44., 38.)),
    (&[KeyCode::KeyR], (110., 192., 44., 38.)),
    (&[KeyCode::KeyZ], (160., 192., 44., 38.)),
    (&[KeyCode::F1], (210., 192., 44., 38.)),
    (&[KeyCode::F5], (260., 192., 44., 38.)),
    (&[KeyCode::F11], (310., 192., 44., 38.)),
    (&[KeyCode::F12], (360., 192., 44., 38.)),
];

/// The controller's buttons as drawn: where each stands and its roundness. The label is the button's name on the device.
const PAD_SHAPES: [(Gb, (f32, f32, f32, f32), f32); 13] = [
    (Gb::LeftTrigger, (24., 12., 92., 24.), 10.),
    (Gb::RightTrigger, (224., 12., 92., 24.), 10.),
    (Gb::LeftTrigger2, (124., 8., 44., 24.), 10.),
    (Gb::RightTrigger2, (172., 8., 44., 24.), 10.),
    (Gb::LeftThumb, (40., 54., 52., 52.), 26.),
    (Gb::RightThumb, (178., 120., 52., 52.), 26.),
    (Gb::North, (248., 50., 32., 32.), 16.),
    (Gb::West, (216., 82., 32., 32.), 16.),
    (Gb::East, (280., 82., 32., 32.), 16.),
    (Gb::South, (248., 114., 32., 32.), 16.),
    (Gb::Start, (184., 72., 30., 14.), 7.),
    (Gb::Select, (112., 72., 30., 14.), 7.),
    (Gb::DPadUp, (116., 126., 58., 24.), 6.),
];

/// The two arms of the D-pad's cross, relative to the controller's body (the left stick stands above it and does not touch it).
const CROSS: [(f32, f32, f32, f32); 2] = [(56., 130., 52., 16.), (74., 112., 16., 52.)];

/// The controller's body, absolute in the drawing's 420 x 240 box.
const BODY_AT: (f32, f32, f32, f32) = (40., 36., 340., 170.);

/// The roles of `lit` whose binding has this key; with no key (the mouse) the roles that have none.
fn key_lit(lit: &[Role], keys: &[KeyCode]) -> bool {
    lit.iter().filter_map(|r| bindings::of(*r)).any(|b| if keys.is_empty() { b.keys.is_empty() } else { b.keys.iter().any(|k| keys.contains(k)) })
}

/// Whether a lit role's binding has this controller button.
fn button_lit(lit: &[Role], button: Gb) -> bool {
    lit.iter().filter_map(|r| bindings::of(*r)).any(|b| bindings::buttons(b).contains(&button))
}

/// The picture of the device with the buttons of `lit` lit.
pub(super) fn controller(root: &mut ChildSpawnerCommands, kit: &Kit, d: Device, lit: &[Role]) {
    let colour = |l: bool| if l { LIT } else { KEY };
    let ink = |l: bool| if l { LIT_INK } else { t::INK_SOFT };
    // The drawing is 420 x 240 whatever the window: it never shrinks (a narrow window wraps the panels under it, it does not squeeze it).
    root.spawn(Node { width: px(420.), height: px(240.), flex_shrink: 0., ..default() }).with_children(|b| match d {
        Device::Keyboard => {
            for (keys, at) in CAPS.iter() {
                let l = key_lit(lit, keys);
                let radius = if keys.is_empty() { 30. } else { 6. };
                shape(b, kit, *at, radius, colour(l), Some((bindings::keys_label(keys).as_str(), ink(l))));
            }
        }
        Device::Xbox | Device::PlayStation => {
            let o = BODY_AT.0;
            shape(b, kit, BODY_AT, 76., BODY, None);
            // The D-pad and the left stick are the walking's; the right stick is the camera's.
            let walk = lit.iter().filter_map(|r| bindings::of(*r)).any(|x| x.pad == Way::Dpad);
            let look = lit.iter().filter_map(|r| bindings::of(*r)).any(|x| x.pad == Way::LookStick);
            for (x, y, w, h) in CROSS {
                shape(b, kit, (o + x, y, w, h), 4., colour(walk), None);
            }
            for (button, (x, y, w, h), radius) in PAD_SHAPES {
                let l = button_lit(lit, button) || (button == Gb::LeftThumb && walk) || (button == Gb::RightThumb && look);
                let name = pad_name(d, button);
                // A face button's name on a PlayStation controller is long: its first letters, as far as the circle holds.
                let label = if matches!(button, Gb::Start | Gb::Select) { None } else if d == Device::PlayStation && radius == 16. { Some(name.chars().take(3).collect::<String>()) } else { Some(name.to_string()) };
                shape(b, kit, (o + x, y, w, h), radius, colour(l), label.as_deref().map(|s| (s, ink(l))));
            }
        }
    });
}

/// One page of the guide, on FireRed's blue: the bar, the picture of the device, the lines.
pub(super) fn page(root: &mut ChildSpawnerCommands, kit: &Kit, intro: &Intro, pad: &Pad, n: usize) {
    let d = device(pad);
    let select = super::ride_field::select_name(pad);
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
            parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(10.), align_items: AlignItems::Center, flex_shrink: 0., ..default() }, |pn| {
                controller(pn, kit, d, &guide::lit(n));
                pn.spawn(kit.text(t::BODY_SMALL, match d { Device::Keyboard => "Keyboard and mouse", Device::Xbox => "Xbox controller", Device::PlayStation => "PlayStation controller" }, t::INK_SOFT));
            });
            parts::panel(body, Node { width: px(t::CONTROLS_PAGE_W.min(560.)), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |pn| {
                if let Some(w) = p.intro {
                    pn.spawn(kit.text(t::DIALOGUE, words(intro, w, select), t::INK));
                    pn.spawn(kit.text(t::BODY_SMALL, "The buttons lit on the picture are the ones that do something.", t::INK_SOFT));
                }
                for c in p.controls {
                    pn.spawn(Node { column_gap: px(t::PANEL_PAD), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                        row.spawn(Node { width: px(190.), flex_shrink: 0., ..default() }).with_child(kit.text(t::TAB, button(c.role, d), if c.soon { t::INK_SOFT } else { t::INK }));
                        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4.), ..default() }).with_children(|col| {
                            col.spawn(kit.text(t::BODY, words(intro, c.words, select), if c.soon { t::INK_SOFT } else { t::INK }));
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

    /// Every label on the drawing is a key or a button some binding has, and every key and button a binding has is drawn
    /// (the Alt of Alt + Enter is named in the words, not drawn).
    #[test]
    fn the_drawing_shows_the_bindings_and_only_them() {
        let bound: Vec<KeyCode> = bindings::GUIDE.iter().flat_map(|b| b.keys.iter().copied()).collect();
        for (keys, _) in CAPS {
            for k in keys {
                assert!(bound.contains(k), "{k:?} is drawn but no binding has it");
            }
        }
        for k in &bound {
            assert!(*k == KeyCode::AltLeft || CAPS.iter().any(|(keys, _)| keys.contains(k)), "{k:?} is bound but not drawn");
        }
        assert_eq!(CAPS.iter().any(|(keys, _)| keys.is_empty()), bindings::GUIDE.iter().any(|b| b.keys.is_empty()), "the mouse is drawn when a binding has no key");
        let named: Vec<Gb> = bindings::GUIDE.iter().flat_map(bindings::buttons).collect();
        for (button, _, _) in PAD_SHAPES {
            assert!(named.contains(&button), "{button:?} is drawn but no binding has it");
        }
        for button in &named {
            assert!(PAD_SHAPES.iter().any(|(b, _, _)| b == button), "{button:?} is bound but not drawn");
        }
    }

    /// The controller's drawing keeps its parts apart and every label inside its shape on one line (the owner's photo, 12-09: "D-pad" wrapped
    /// to "D-" over "pad", over a grey chip, and the left stick sat on the cross): no two parts overlap, each button stands on the body, and
    /// each label, measured with the embedded font, is narrower than its shape. The drawing is a fixed 420 x 240 box, so the same holds at
    /// 1280 x 720 and at a handheld's 1280 x 800 or 1920 x 1080: the window never changes it.
    #[test]
    fn the_controller_drawing_keeps_its_parts_apart_and_its_labels_on_one_line() {
        let o = BODY_AT.0;
        let mut parts: Vec<(String, (f32, f32, f32, f32))> = Vec::new();
        for (button, (x, y, w, h), _) in PAD_SHAPES {
            parts.push((format!("{button:?}"), (o + x, y, w, h)));
        }
        for (i, (x, y, w, h)) in CROSS.iter().enumerate() {
            parts.push((format!("cross arm {i}"), (o + x, *y, *w, *h)));
        }
        // The two arms of the cross are one part.
        let apart = |a: &(f32, f32, f32, f32), b: &(f32, f32, f32, f32)| a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                if parts[i].0.starts_with("cross") && parts[j].0.starts_with("cross") {
                    continue;
                }
                assert!(apart(&parts[i].1, &parts[j].1), "{} {:?} overlaps {} {:?}", parts[i].0, parts[i].1, parts[j].0, parts[j].1);
            }
        }
        // Every part but the four triggers (they stand over the body's top edge, as on the device) is on the body.
        for (name, r) in &parts {
            if name.contains("Trigger") {
                continue;
            }
            assert!(r.0 >= BODY_AT.0 && r.0 + r.2 <= BODY_AT.0 + BODY_AT.2 && r.1 >= BODY_AT.1 && r.1 + r.3 <= BODY_AT.1 + BODY_AT.3, "{name} {r:?} is off the body {BODY_AT:?}");
            assert!(r.0 + r.2 <= 420. && r.1 + r.3 <= 240., "{name} is outside the 420 x 240 drawing");
        }
        let measure = |text: &str| -> f32 {
            let face = ttf_parser::Face::parse(t::POPPINS_MEDIUM, 0).unwrap();
            let units = f32::from(face.units_per_em());
            text.chars().map(|c| f32::from(face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(0))).sum::<f32>() * t::BODY_SMALL.size / units
        };
        for d in [Device::Xbox, Device::PlayStation] {
            for (button, (_, _, w, _), radius) in PAD_SHAPES {
                if matches!(button, Gb::Start | Gb::Select) {
                    continue;
                }
                let name = pad_name(d, button);
                let shown: String = if d == Device::PlayStation && radius == 16. { name.chars().take(3).collect() } else { name.to_string() };
                let width = measure(&shown);
                assert!(width <= w, "{d:?} {button:?}: \"{shown}\" is {width:.0}px, its shape {w}px");
            }
        }
    }

    /// Every line of every page fits its box on the Xbox, PlayStation and keyboard variants, measured with the embedded fonts'
    /// own advances: the button's name in its column, the words wrapped in theirs, the rows of a page inside the screen's
    /// height, and the bar's three texts across its width.
    #[test]
    fn every_line_of_every_page_fits_its_box() {
        let intro = Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let measure = |ty: t::Type, text: &str| -> f32 {
            let font = if ty.bold { t::POPPINS_BOLD } else { t::POPPINS_MEDIUM };
            let face = ttf_parser::Face::parse(font, 0).unwrap();
            let units = f32::from(face.units_per_em());
            text.chars().map(|c| f32::from(face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(0))).sum::<f32>() * ty.size / units
        };
        // Lines a text takes in a column: words laid greedily (a word alone wider than the column is a failure).
        let lines = |ty: t::Type, text: &str, width: f32| -> usize {
            let (mut n, mut at) = (1, 0.);
            for word in text.split_whitespace() {
                let w = measure(ty, word);
                assert!(w <= width, "\"{word}\" ({w:.0}px) does not fit {width}px");
                let with = if at == 0. { w } else { at + measure(ty, " ") + w };
                if with > width {
                    n += 1;
                    at = w;
                } else {
                    at = with;
                }
            }
            n
        };
        let line_h = |ty: t::Type| ty.size * 1.3;
        let label_w = 190.;
        let panel = t::CONTROLS_PAGE_W.min(560.) - 2. * t::PANEL_PAD;
        let words_w = panel - label_w - t::PANEL_PAD;
        let (screen_w, screen_h) = (1280., 720.);
        let room = screen_h - 52. - 2. * 28. - 2. * t::PANEL_PAD;
        for d in [Device::Xbox, Device::PlayStation, Device::Keyboard] {
            // SELECT as the device names it (`ride_field::select_name`): its button on a controller, N on the keyboard.
            let select = if d == Device::Keyboard { "N" } else { pad_name(d, Gb::Select) };
            for (n, page) in guide::PAGES.iter().enumerate() {
                let mut height = 0.;
                if let Some(w) = page.intro {
                    height += lines(t::DIALOGUE, &words(&intro, w, select), panel) as f32 * line_h(t::DIALOGUE) + t::PANEL_ROW_GAP + line_h(t::BODY_SMALL) + t::PANEL_ROW_GAP;
                }
                for c in page.controls {
                    let label = lines(t::TAB, &button(c.role, d), label_w) as f32 * line_h(t::TAB);
                    let text = lines(t::BODY, &words(&intro, c.words, select), words_w) as f32 * line_h(t::BODY) + if c.soon { 24. } else { 0. };
                    height += label.max(text) + t::PANEL_ROW_GAP;
                }
                assert!(height <= room, "{d:?} page {n}: its lines are {height:.0}px high, the box has {room:.0}px");
                // The bar: the title, the page count and the buttons, side by side.
                let (a, b) = if d == Device::Keyboard { (super::super::prompt_keys::OK, super::super::prompt_keys::BACK) } else { (pad_name(d, Gb::South), pad_name(d, Gb::East)) };
                let bar = measure(t::TITLE, page.title) + measure(t::BODY, &format!("{} / {}", n + 1, guide::PAGES.len())) + measure(t::BODY, &format!("{a} NEXT   {b} BACK"));
                assert!(bar <= screen_w - 2. * 28. - 40., "{d:?} page {n}: the bar's texts are {bar:.0}px wide");
            }
        }
        // The picture's panel and the lines' panel stand side by side on a 1280 px screen.
        assert!(420. + 2. * t::PANEL_PAD + 28. + t::CONTROLS_PAGE_W.min(560.) <= screen_w);
    }
}
