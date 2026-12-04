//! The town map screen (0.15.0 R-8): the Kanto map FireRed's wall maps show (`special ShowTownMap`, field_specials.c 182-186,
//! region_map.c InitRegionMapWithExitCB) and the map FLY chooses on (Task_FlyMap, region_map.c 3880-4000). The rules are
//! town_map.rs. The picture is ours: FireRed's own region map tiles are not in the files the importer can read, so the same
//! 22 by 15 grid of map sections is drawn as plain blocks (green: a town visited, red: not visited, tan: a route, blue: sea), with
//! the name of the section under the cursor and a gold mark on the section the player is in.
//!
//! Wall map: B or A closes it and the script goes on (`waitstate`). FLY: A on a visited town starts the field move's scene and the
//! escape effect to the town's heal location (field.fx and field.dig, as DIG does); on a town not visited A does nothing, as in
//! FireRed. B leaves the map with nothing used up (FireRed goes back to the party menu; here the field is free again).
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{Simulation, field_screen};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::town_map::{self, Kind};

const CELL: f32 = 28.;

#[derive(Resource, Default)]
pub(super) struct TownMapScreen {
    pub open: bool,
    pub just_closed: bool,
    /// The party slot whose FLY this is; None for a wall map.
    pub fly: Option<usize>,
    pub cursor: (i32, i32),
    root: Option<Entity>,
    drawn: Option<String>,
}

impl TownMapScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

fn close(screen: &mut TownMapScreen, field: &mut field_screen::Field, hand: &mut super::hand_back::HandBack) {
    screen.open = false;
    screen.just_closed = true;
    field.town_map = 0;
    hand.by_key();
}

/// Opens when the field asks (a script's `ShowTownMap`, or FLY chosen in the party card), moves the cursor, and answers A and B.
pub(super) fn controls(
    mut screen: ResMut<TownMapScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    mut hand: ResMut<super::hand_back::HandBack>,
    session: Res<persistence::Session>,
    mut s: ResMut<Simulation>,
    mut field: ResMut<field_screen::Field>,
) {
    screen.just_closed = false;
    if !screen.open {
        if field.town_map == 1 {
            let fly = field.town_map_fly.take();
            let (start, has_map) = match s.world.town_map.as_ref() {
                Some(t) => (town_map::section_of(&s.world, &s.game.map).and_then(|sec| t.cell_of(sec)).unwrap_or((0, 0)), true),
                None => ((0, 0), false),
            };
            if !has_map {
                // Nothing imported to show: the script goes on, a FLY is not used.
                field.town_map = 0;
                if fly.is_some() {
                    s.game.script_locked = false;
                }
                return;
            }
            screen.open = true;
            screen.fly = fly;
            screen.cursor = start;
            field.town_map = 2;
        }
        return;
    }
    if hand.keys_used() {
        return;
    }
    let pressed = |codes: &[KeyCode]| codes.iter().any(|k| keys.just_pressed(*k));
    let (mut dx, mut dy) = (0, 0);
    if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
        dx -= 1;
    }
    if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
        dx += 1;
    }
    if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
        dy -= 1;
    }
    if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
        dy += 1;
    }
    if dx != 0 || dy != 0 {
        let (w, h) = s.world.town_map.as_ref().map_or((1, 1), |t| (t.width(), t.height()));
        screen.cursor = ((screen.cursor.0 + dx).clamp(0, w - 1), (screen.cursor.1 + dy).clamp(0, h - 1));
        hand.by_key();
        return;
    }
    if pressed(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]) {
        if screen.fly.is_some() {
            s.game.script_locked = false;
        }
        close(&mut screen, &mut field, &mut hand);
        return;
    }
    if pressed(&[KeyCode::Space, KeyCode::Enter]) {
        let Some(slot) = screen.fly else {
            // A wall map: the script goes on.
            close(&mut screen, &mut field, &mut hand);
            return;
        };
        let Some(t) = s.world.town_map.as_ref() else { return };
        let section = t.section(screen.cursor.0, screen.cursor.1).to_string();
        match town_map::fly_destination(&s.world, &section, |f| session.state.events.flag_get(f)) {
            Ok(dest) => {
                let Some(mon) = session.state.party.get(slot) else {
                    s.game.script_locked = false;
                    close(&mut screen, &mut field, &mut hand);
                    return;
                };
                let target = s.game.position.offset(s.game.facing);
                let move_id = firered_native_prototype::field_move::move_id(&session.data, firered_native_prototype::field_move::FLY);
                field.fx = Some(field_screen::FieldMoveFx::new(slot, mon.species, move_id, target));
                field.dig = Some(dest);
                close(&mut screen, &mut field, &mut hand);
            }
            Err(_) => {
                super::sound_device::ask("menu.refuse");
            }
        }
    }
}

fn colour(kind: Kind) -> Color {
    match kind {
        Kind::None => Color::srgb_u8(0x9C, 0xC7, 0xE8),
        Kind::Route => Color::srgb_u8(0xE3, 0xD3, 0xA6),
        Kind::Visited => Color::srgb_u8(0x6F, 0xBF, 0x73),
        Kind::NotVisited => Color::srgb_u8(0xD9, 0x6B, 0x5F),
    }
}

/// Draws the map while it is open.
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<TownMapScreen>,
    session: Res<persistence::Session>,
    s: Res<Simulation>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
) {
    let screen = &mut *screen;
    if !screen.open {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let Some(map) = s.world.town_map.as_ref() else { return };
    let fly = screen.fly.is_some();
    let kinds: Vec<Vec<Kind>> = map.grid.iter().map(|row| row.iter().map(|sec| map.kind(sec, fly, |f| session.state.events.flag_get(f))).collect()).collect();
    let here = town_map::section_of(&s.world, &s.game.map).map(str::to_string);
    let pad_ui = pad.shows_pad();
    let state = format!("{:?} {fly} {pad_ui} {kinds:?} {here:?}", screen.cursor);
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let (cx, cy) = screen.cursor;
    let under = map.section(cx, cy);
    let kind = kinds.get(cy as usize).and_then(|r| r.get(cx as usize)).copied().unwrap_or(Kind::None);
    let line = match (map.name(under), kind) {
        ("", _) => String::new(),
        (name, Kind::Visited) if fly => format!("{name}: A to FLY here"),
        (name, Kind::NotVisited) => format!("{name}: not visited yet"),
        (name, _) => name.to_string(),
    };
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Gold;
    let back = if pad_ui { pad.name(Gb::East) } else { super::prompt_keys::BACK };
    let ok = if pad_ui { pad.name(Gb::South) } else { super::prompt_keys::OK };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Place, if fly { "FLY: WHERE TO?" } else { "TOWN MAP" }, |_| {});
            root.spawn(Node { flex_grow: 1., padding: UiRect::all(px(t::MARGIN)), justify_content: JustifyContent::Center, align_items: AlignItems::Start, ..default() }).with_children(|body| {
                parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, ..default() }, |p| {
                    for (y, row) in map.grid.iter().enumerate() {
                        p.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).with_children(|r| {
                            for (x, sec) in row.iter().enumerate() {
                                let mut cell = r.spawn((Node { width: px(CELL), height: px(CELL), ..default() }, BackgroundColor(colour(kinds[y][x]))));
                                if (x as i32, y as i32) == (cx, cy) {
                                    cell.insert(Outline::new(px(3), Val::ZERO, t::INK));
                                } else if here.as_deref() == Some(sec.as_str()) {
                                    cell.insert(Outline::new(px(3), Val::ZERO, accent.main()));
                                }
                            }
                        });
                    }
                });
            });
            parts::help_line(root, &kit, &line);
            let mut items = vec![(back, "BACK")];
            if fly {
                items.insert(0, (ok, "FLY"));
            }
            parts::prompt_bar(root, &kit, &items);
        })
        .id();
    screen.root = Some(root);
}
