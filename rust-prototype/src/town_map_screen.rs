//! The town map screen (0.15.0 R-8): the Kanto map FireRed's wall maps show (`special ShowTownMap`, field_specials.c 182-186,
//! region_map.c InitRegionMapWithExitCB) and the map FLY chooses on (Task_FlyMap, region_map.c 3880-4000). The rules are
//! town_map.rs. The picture is FireRed's own, read from the player's file (import_battle_art.py town_map_art: assets/battle/town_map.png,
//! the cursor's two frames and the player's icon), three times the GBA's size, each pixel sharp. Without it (the files were added before this
//! picture was) the same 22 by 15 grid of map sections is drawn as plain blocks (green: a town visited, red: not visited, tan: a route,
//! blue: sea). The name of the section under the cursor is under the picture.
//!
//! Wall map: B or A closes it and the script goes on (`waitstate`). FLY: A on a visited town starts FLY's scene (the Pokemon comes out
//! and carries RED up and away, the landing at the town's heal location: field.fx and field.dig, escape_scene.rs); on a town not visited A does nothing, as in
//! FireRed. B leaves the map with nothing used up and goes back to the party menu, as FireRed does (FreeFlyMap).
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{Simulation, field_screen};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::town_map::{self, Kind};

const CELL: f32 = 28.;
/// FireRed's picture is 240 by 160 pixels of the GBA; it is drawn three times as large, each pixel a sharp block.
const SCALE: f32 = 3.;
const PICTURE: &str = "battle/town_map.png";

/// Whether the player's file gave the region map's pictures (the importer's town_map_art): without them the plain blocks are drawn.
fn has_picture() -> bool {
    super::models::asset_root().join(PICTURE).is_file()
}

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
    mut team: ResMut<super::team_screen::Team>,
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
        if let Some(slot) = screen.fly {
            // Back to the party menu as FireRed does (FreeFlyMap: CB2_ReturnToPartyMenuFromFlyMap).
            s.game.script_locked = false;
            team.reopen_at(slot);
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
        let standing = town_map::section_of(&s.world, &s.game.map).unwrap_or_else(|| panic!("map {}: no region_map_section, so no page to open the map on", s.game.map)).to_string();
        match town_map::fly_destination(&s.world, &standing, &section, |f| session.state.events.flag_get(f)) {
            Ok(dest) => {
                // `slot` is the card FLY was chosen on. Who flies you (FH-17, FH-18): that card's Pokemon when it knows FLY, else the first
                // team Pokemon on FLY's learner list, else the lent PIDGEOT.
                let fly = firered_native_prototype::field_move::FLY;
                let who = firered_native_prototype::field_move::doer_from_card(&session.data, &session.state, fly, slot);
                let Some((who, species)) = who.and_then(|d| d.species(&session.state.party).map(|sp| (d, sp))) else {
                    s.game.script_locked = false;
                    close(&mut screen, &mut field, &mut hand);
                    return;
                };
                // D-585: its line first ("{MON} used FLY!" / "A wild PIDGEOT came to help!"), then the Pokemon takes him up and away (field_move_use.rs).
                if session.state.rules().no_hms() {
                    if !super::field_move_use::begin(&mut field, &mut s, &session, fly, who, super::field_move_use::Then::Fly(dest)) {
                        s.game.script_locked = false;
                    }
                } else {
                    // FireRed original: no line of ours; the scene starts at once.
                    let target = s.game.position.offset(s.game.facing);
                    let move_id = firered_native_prototype::field_move::move_id(&session.data, fly);
                    field.fx = Some(field_screen::FieldMoveFx::flying(who.slot(), species, move_id, target));
                    field.dig = Some(dest);
                }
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
    server: Res<AssetServer>,
    time: Res<Time>,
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
    let kinds: Vec<Vec<Kind>> = map.grid().iter().map(|row| row.iter().map(|sec| map.kind(sec, fly, |f| session.state.events.flag_get(f))).collect()).collect();
    let here = town_map::section_of(&s.world, &s.game.map).map(str::to_string);
    let pad_ui = pad.shows_pad();
    // FL-19: the sections whose sky is open to him are tinted (only while he has FLY).
    let sky = firered_native_prototype::flight::open_sections(&s.world, &s.game.sky_pass);
    let mut sky_list: Vec<&String> = sky.iter().collect();
    sky_list.sort();
    let picture = has_picture();
    // The cursor's two frames, 20 game frames each (sAnim_MapCursor).
    let blink = if picture { (time.elapsed_secs() * 3.) as u32 % 2 } else { 0 };
    // The fly icon's two pictures (sAnim_FlyIcon: 30 frames, then 60).
    let flap = if picture && fly { town_map::fly_icon_frame((time.elapsed_secs() * 60.) as u32) } else { 0 };
    let state = format!("{:?} {fly} {pad_ui} {kinds:?} {here:?} {picture} {blink} {flap} {sky_list:?}", screen.cursor);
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
                if picture {
                    // FireRed's own map, the cursor and the player's icon where CreateMapCursor and CreatePlayerIcon put them: a sprite's
                    // centre is 8 * x + 36 pixels, so its 16 by 16 corner is 8 * x + 28.
                    let at = |x: i32, y: i32| (px((8. * x as f32 + 28.) * SCALE), px((8. * y as f32 + 28.) * SCALE));
                    body.spawn((ImageNode::new(server.load(PICTURE)), Node { width: px(240. * SCALE), height: px(160. * SCALE), ..default() })).with_children(|p| {
                        // FL-19: a light tint over each cell of an open sky, under the icons.
                        for (y, row) in map.grid().iter().enumerate() {
                            for (x, sec) in row.iter().enumerate() {
                                if sky.contains(sec) {
                                    p.spawn((Node { position_type: PositionType::Absolute, left: px((8. * x as f32 + 32.) * SCALE), top: px((8. * y as f32 + 32.) * SCALE), width: px(8. * SCALE), height: px(8. * SCALE), ..default() }, BackgroundColor(Color::srgba(1., 1., 0.7, 0.35))));
                                }
                            }
                        }
                        // CreateFlyIcons: on FLY's map an icon on every visited town's cell, under the player's icon and the cursor.
                        for (ix, iy) in map.fly_icons(fly, |f| session.state.events.flag_get(f)) {
                            let (left, top) = at(ix, iy);
                            p.spawn((ImageNode::new(server.load(format!("battle/town_map_fly_{flap}.png"))), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                        }
                        if let Some(sec) = here.as_deref() {
                            if let Some((hx, hy)) = map.cell_of(sec) {
                                let (left, top) = at(hx, hy);
                                p.spawn((ImageNode::new(server.load("battle/town_map_player_red.png")), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                            }
                        }
                        let (left, top) = at(cx, cy);
                        p.spawn((ImageNode::new(server.load(format!("battle/town_map_cursor_{blink}.png"))), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                    });
                } else {
                parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, ..default() }, |p| {
                    for (y, row) in map.grid().iter().enumerate() {
                        p.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).with_children(|r| {
                            for (x, sec) in row.iter().enumerate() {
                                let mut cell = r.spawn((Node { width: px(CELL), height: px(CELL), ..default() }, BackgroundColor(if sky.contains(sec) { Color::srgb_u8(0xF3, 0xF0, 0xA8) } else { colour(kinds[y][x]) })));
                                if (x as i32, y as i32) == (cx, cy) {
                                    cell.insert(Outline::new(px(3), Val::ZERO, t::INK));
                                } else if here.as_deref() == Some(sec.as_str()) {
                                    cell.insert(Outline::new(px(3), Val::ZERO, accent.main()));
                                }
                            }
                        });
                    }
                });
                }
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
