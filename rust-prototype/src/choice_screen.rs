//! The lists a script asks, on the field (choice_list.rs; design LP-4 to LP-6 and LP-12): the one function that draws a list
//! (ui_parts.rs `choice_panel`), where its panel stands, and the player's input: the game's list input (the arrows or the
//! stick, a held key's repeat, A to choose, B to back out where the list lets B answer) and the mouse as on the shop's list
//! (pointing moves the cursor, a click chooses, a right click is B). The text page that is open stays shown under it.
use super::field_screen::Field;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit, ListView};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{sound_device::SoundPlayer, Preferences};
use bevy::prelude::*;
use firered_native_prototype::choice_list::{self, ChoiceList, Outcome, Press};

/// A row's mouse target: its place in the whole list.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hit(pub usize);

/// The list's panel, and the full-screen node it stands in.
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) struct Root;

#[derive(Resource, Default)]
pub(super) struct ChoiceDraw {
    root: Option<Entity>,
    drawn: Option<String>,
    /// Where the panel of the list with this layout stands (the screen's design pixels), measured once it was laid out.
    placed: Option<(String, Vec2)>,
    /// The mouse was the camera's before the list took it.
    was_captured: Option<bool>,
}

/// The keys a list reads, in the order they are looked at (a controller sends the same keys, gamepad.rs).
const KEYS: [(KeyCode, Press); 15] = [
    (KeyCode::ArrowUp, Press::Up),
    (KeyCode::KeyW, Press::Up),
    (KeyCode::ArrowDown, Press::Down),
    (KeyCode::KeyS, Press::Down),
    (KeyCode::ArrowLeft, Press::Left),
    (KeyCode::KeyA, Press::Left),
    (KeyCode::ArrowRight, Press::Right),
    (KeyCode::KeyD, Press::Right),
    (KeyCode::Space, Press::Confirm),
    (KeyCode::Enter, Press::Confirm),
    (KeyCode::ShiftLeft, Press::Back),
    (KeyCode::Backspace, Press::Back),
    (KeyCode::Escape, Press::Back),
    (KeyCode::Digit1, Press::Confirm),
    (KeyCode::Digit2, Press::Confirm),
];

/// What a key does on `list`: the list's own press, or the direct key of a two-row list (key 1 and key 2 answer their row).
fn press_for(list: &ChoiceList, key: KeyCode, press: Press) -> Option<Direct> {
    match key {
        KeyCode::Digit1 | KeyCode::Digit2 => list.direct_keys().then_some(Direct::Row(usize::from(key == KeyCode::Digit2))),
        _ => Some(Direct::Press(press)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direct {
    Press(Press),
    Row(usize),
}

/// Before the field's update: the player's input on the open list. The mouse is free while a list takes input and goes back to
/// the camera as it was; the answer is left in the field, which writes it for the script (field_screen.rs `Host::Choice`).
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut field: ResMut<Field>,
    mut draw: ResMut<ChoiceDraw>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    repeat: Res<super::menu_repeat::MenuRepeat>,
    mut prefs: ResMut<Preferences>,
    mut sound: ResMut<SoundPlayer>,
    mut cursor: Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    hits: Query<(&Interaction, &Hit), Changed<Interaction>>,
) {
    let moving = moved.read().count() > 0;
    if !field.wants_choice() {
        if let Some(was) = draw.was_captured.take() {
            prefs.captured = was;
        }
        return;
    }
    if draw.was_captured.is_none() {
        draw.was_captured = Some(prefs.captured);
    }
    prefs.captured = false;
    cursor.visible = true;
    cursor.grab_mode = bevy::window::CursorGrabMode::None;
    let Some(list) = field.choice_mut() else { return };
    let mut outcome = Outcome::Nothing;
    let mut by_mouse = false;
    // The keys: the first pressed this frame, as every list reads them.
    if let Some(action) = KEYS.iter().filter(|(key, _)| keys.just_pressed(*key)).find_map(|(key, press)| press_for(list, *key, *press)) {
        outcome = match action {
            Direct::Press(press) => list.press(press, repeat.repeated),
            Direct::Row(row) => list.direct(row),
        };
    }
    // The mouse: pointing moves the cursor, a left click is A, a right click is B.
    if outcome == Outcome::Nothing {
        for (interaction, hit) in &hits {
            if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
                continue;
            }
            list.point(hit.0);
            if *interaction == Interaction::Pressed && outcome == Outcome::Nothing {
                outcome = list.press(Press::Confirm, false);
                by_mouse = true;
            }
        }
        if outcome == Outcome::Nothing && buttons.just_pressed(MouseButton::Right) {
            outcome = list.press(Press::Back, false);
            by_mouse = outcome != Outcome::Nothing;
        }
    }
    if let Outcome::Answer { value, closes } = outcome {
        // The keys' confirm and back sounds are heard by menu_sounds.rs; a click makes its own (FireRed: SE_SELECT at each).
        if by_mouse {
            sound.sounds.hook("menu.confirm");
        }
        field.answer_choice(value, closes);
    }
}

/// What the list shows, from its state.
fn texts(list: &ChoiceList) -> Vec<(String, String)> {
    list.rows.iter().map(|r| (r.left.clone(), r.right.clone())).collect()
}

/// Draws the open or suspended list over the field; redraws when what it shows changes.
pub(super) fn draw(mut c: Commands, mut d: ResMut<ChoiceDraw>, field: Res<Field>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>) {
    let d = &mut *d;
    let Some(list) = field.choice() else {
        if let Some(root) = d.root.take() {
            c.entity(root).despawn();
        }
        d.drawn = None;
        d.placed = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let layout = list.layout();
    let at = d.placed.as_ref().filter(|(key, _)| *key == layout).map(|(_, at)| *at);
    let signature = format!("{list:?} {at:?}");
    if d.drawn.as_ref() == Some(&signature) {
        return;
    }
    if let Some(root) = d.root.take() {
        c.entity(root).despawn();
    }
    d.drawn = Some(signature);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let rows = texts(list);
    let (first, shown) = list.window();
    let view = ListView { rows: &rows, columns: list.columns, first, shown, cursor: list.cursor(), arrows: list.arrows() };
    // Until the panel has been laid out its size is not known: it is built out of sight, and `place` puts it where it goes.
    let (place, visibility) = match at {
        Some(at) => ((px(at.x), px(at.y)), Visibility::Inherited),
        None => ((px(0.), px(0.)), Visibility::Hidden),
    };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(t::CHOICE_Z),
            Root,
        ))
        .with_children(|root| {
            parts::choice_panel(root, &kit, &view, Accent::Teal, place, (Panel, visibility), |i| (Button, Hit(i)));
        })
        .id();
    d.root = Some(root);
}

/// After the first layout of a list: where its panel stands (LP-4). The panel's top left is at the script's place, moved left
/// only as far as it is whole on the screen and up only as far as it is clear of the text box; its size is measured here
/// because it is the rows' own widths.
pub(super) fn place(
    mut d: ResMut<ChoiceDraw>,
    field: Res<Field>,
    root: Query<&ComputedNode, With<Root>>,
    mut panel: Query<(&ComputedNode, &mut Node, &mut Visibility), With<Panel>>,
) {
    let Some(list) = field.choice() else { return };
    let layout = list.layout();
    if d.placed.as_ref().is_some_and(|(key, _)| *key == layout) {
        return;
    }
    let (Ok(root), Ok((panel_size, mut node, mut visibility))) = (root.single(), panel.single_mut()) else { return };
    // The nodes' sizes are physical pixels; the layout's own units are what the tokens are written in.
    let design = |n: &ComputedNode| n.size() * n.inverse_scale_factor();
    let (screen, size) = (design(root), design(panel_size));
    if screen.x <= 0. || size.x <= 0. || size.y <= 0. {
        return;
    }
    let clear = t::TEXT_BOX_BOTTOM + t::TEXT_BOX_H + t::CHOICE_CLEAR_GAP;
    let (x, y) = choice_list::place(list.at, (size.x, size.y), (screen.x, screen.y), clear);
    node.left = px(x);
    node.top = px(y);
    *visibility = Visibility::Inherited;
    d.placed = Some((layout, Vec2::new(x, y)));
    // The panel stays as drawn: the next frame's redraw (the signature changed) puts it again at this place.
}
