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
    /// Opened from the main menu while FLY is usable here (owner D-1056): choosing a visited place flies there.
    pub menu_fly: bool,
    /// The page shown, the cursor on it, the START snap and the switch menu (town_map::Nav).
    pub nav: town_map::Nav,
    /// Frames until the opening's second sound (0: none waiting).
    gate_in: u8,
    root: Option<Entity>,
    drawn: Option<String>,
}

/// Which kind of map was asked for: a FLY chosen in a party card (a slot), the Town Map item in the bag, else a script's wall map.
fn map_type(fly_slot: Option<usize>, item: bool) -> town_map::MapType {
    if fly_slot.is_some() {
        town_map::MapType::Fly
    } else if item {
        town_map::MapType::Item
    } else {
        town_map::MapType::Wall
    }
}

/// The player's icon on the town map.
fn icon_picture(girl: bool) -> &'static str {
    if girl { "battle/town_map_player_leaf.png" } else { "battle/town_map_player_red.png" }
}

#[cfg(test)]
mod tests {
    /// region_map.c sPlayerIcon_Red and sPlayerIcon_Leaf: the icon on the town map is the save's player's.
    #[test]
    fn the_town_map_s_icon_is_the_save_s_player() {
        assert_eq!(super::icon_picture(false), "battle/town_map_player_red.png");
        assert_eq!(super::icon_picture(true), "battle/town_map_player_leaf.png");
    }

    use super::*;
    use town_map::MapType;

    /// The three askers (party card FLY, the bag's Town Map, a wall script) get their own kind, and only the item's has the switch button.
    #[test]
    fn each_way_to_the_map_gets_its_own_kind() {
        assert_eq!(map_type(Some(0), false), MapType::Fly);
        assert_eq!(map_type(Some(3), true), MapType::Fly, "FLY wins whatever the item flag was");
        assert_eq!(map_type(None, true), MapType::Item);
        assert_eq!(map_type(None, false), MapType::Wall);
    }
}

impl TownMapScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// Task_MapOpenAnim: SE_CARD_OPEN as the edges start (region_map.c 2389), SE_ROTATING_GATE when they stand open (2434): 28 frames of
/// MoveMapEdgesOutward over the edges' 104 pixels and the five steps after it.
const GATE_AFTER: u8 = 34;

/// Only the item's map opens and closes with sounds (sRegionMapPermissions, MAPPERM_HAS_OPEN_ANIM: not the wall map, not FLY's).
fn animates(screen: &TownMapScreen) -> bool {
    screen.nav.ty == town_map::MapType::Item
}

fn close(screen: &mut TownMapScreen, field: &mut field_screen::Field, hand: &mut super::hand_back::HandBack) {
    if animates(screen) {
        // Task_MapCloseAnim (region_map.c 2604).
        super::sound_device::ask("map.close");
    }
    screen.gate_in = 0;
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
    mut session: ResMut<persistence::Session>,
    mut s: ResMut<Simulation>,
    mut field: ResMut<field_screen::Field>,
    mut team: ResMut<super::team_screen::Team>,
) {
    screen.just_closed = false;
    if !screen.open {
        if field.town_map == 1 {
            let fly = field.town_map_fly.take();
            let menu_fly = std::mem::take(&mut field.town_map_menu_fly);
            let ty = if menu_fly { town_map::MapType::Fly } else { map_type(fly, field.town_map_item) };
            let (nav, has_map) = match s.world.town_map.as_ref() {
                Some(t) => {
                    let (section, icon) = town_map::player_icon(&s.world, &s.game.map, (s.game.position.0, s.game.position.1), s.game.escape_warp.as_ref(), s.game.dynamic_warp.as_ref())
                        .unwrap_or_else(|e| panic!("the town map cannot place the player's icon: {e}"));
                    (town_map::Nav::open(t, &section, icon, ty), true)
                }
                None => (town_map::Nav::default(), false),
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
            screen.menu_fly = menu_fly;
            screen.nav = nav;
            field.town_map = 2;
            screen.gate_in = 0;
            if animates(&screen) {
                super::sound_device::ask("map.open");
                screen.gate_in = GATE_AFTER;
            }
        }
        return;
    }
    if screen.gate_in > 0 {
        screen.gate_in -= 1;
        if screen.gate_in == 0 {
            super::sound_device::ask("map.open_gate");
        }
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
    let flag = |f: u16| session.state.events.flag_get(f);
    // The switch menu (Task_SwitchMapMenu): up and down pick a page, A keeps it, B goes back to the player's page.
    if screen.nav.menu.is_some() {
        if dy != 0 {
            let page = screen.nav.page;
            screen.nav.menu_step(dy > 0);
            if screen.nav.page != page {
                // Task_SwitchMapMenu (region_map.c 1796, 1802).
                super::sound_device::ask("map.turn");
            }
            hand.by_key();
        } else if pressed(&[KeyCode::Space, KeyCode::Enter]) {
            // (region_map.c 1808)
            super::sound_device::ask("map.page");
            screen.nav.menu_ok();
            hand.by_key();
        } else if pressed(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]) {
            screen.nav.menu_back();
            hand.by_key();
        }
        return;
    }
    if dx != 0 || dy != 0 {
        let from = screen.nav.cursor;
        screen.nav.step(dx, dy);
        if let Some(t) = s.world.town_map.as_ref().filter(|_| screen.nav.cursor != from) {
            let fly = screen.fly.is_some();
            let button = screen.nav.cursor == town_map::CANCEL_CELL || screen.nav.cursor == town_map::SWITCH_CELL && t.has_switch(screen.nav.ty, flag);
            let dungeon = t.dungeon_at(screen.nav.page, screen.nav.cursor.0, screen.nav.cursor.1, flag);
            if let Some(hook) = cursor_hook(t.kind(screen.nav.section(t, flag), fly, flag), fly, button, dungeon) {
                super::sound_device::ask(hook);
            }
        }
        hand.by_key();
        return;
    }
    // START (SnapToIconOrButton): the cursor to the player's icon, the switch button, the cancel button.
    if pressed(&[KeyCode::KeyX]) {
        if let Some(t) = s.world.town_map.as_ref() {
            screen.nav.snap(t, flag);
        }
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
        let Some(t) = s.world.town_map.as_ref() else { return };
        // A on the buttons (HandleRegionMapInput 2788-2806): the cancel button closes the map, the switch button opens its menu.
        match screen.nav.press_a(t, flag) {
            town_map::Pressed::Nothing => {
                if screen.nav.menu.is_some() {
                    // The switch button (region_map.c 2805).
                    super::sound_device::ask("map.press");
                }
                hand.by_key();
                return;
            }
            town_map::Pressed::Cancel => {
                // The cancel button (region_map.c 2798), then the map closes.
                super::sound_device::ask("map.press");
                if screen.fly.is_some() {
                    // As B does: back to the party menu (FreeFlyMap).
                    s.game.script_locked = false;
                    if let Some(slot) = screen.fly {
                        team.reopen_at(slot);
                    }
                }
                close(&mut screen, &mut field, &mut hand);
                return;
            }
            town_map::Pressed::Choose => {}
        }
        if screen.fly.is_none() && !screen.menu_fly {
            // A wall map: the script goes on.
            close(&mut screen, &mut field, &mut hand);
            return;
        }
        let section = screen.nav.section(t, flag).to_string();
        let (standing, _) = town_map::player_icon(&s.world, &s.game.map, (s.game.position.0, s.game.position.1), s.game.escape_warp.as_ref(), s.game.dynamic_warp.as_ref())
            .unwrap_or_else(|e| panic!("the town map cannot place the player: {e}"));
        match town_map::fly_destination(&s.world, &standing, &section, |f| session.state.events.flag_get(f)) {
            Ok(dest) => {
                // `slot` is the card FLY was chosen on. Who flies you (FH-17, FH-18): that card's Pokemon when it knows FLY, else the first
                // team Pokemon on FLY's learner list, else the lent PIDGEOT.
                let fly = firered_native_prototype::field_move::FLY;
                // From the main menu (owner D-1056) no card was chosen: the technique's own order, FLY usable where FireRed allows it.
                let who = match screen.fly {
                    Some(slot) => firered_native_prototype::field_move::doer_from_card(&session.data, &session.state, fly, slot),
                    None => firered_native_prototype::field_move::menu_fly(&session.data, &session.state, &s.world, &s.game.map),
                };
                let Some((who, species)) = who.and_then(|d| d.species(&session.state.party).map(|sp| (d, sp))) else {
                    s.game.script_locked = false;
                    close(&mut screen, &mut field, &mut hand);
                    return;
                };
                // the quest log: FLY is told with the town it goes to (party_menu.c SetUsedFlyQuestLogEvent)
                let section = firered_native_prototype::quest_log_mapsec::id_of(&s.world.map(&dest.map).region_section);
                session.state.quest_events.push(firered_native_prototype::quest_log_uses::field_move(species, fly, section));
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
    let fly = screen.fly.is_some() || screen.menu_fly;
    let page = screen.nav.page;
    let grid = map.pages.get(page).unwrap_or_else(|| panic!("the town map has no page {page}")).grid.as_slice();
    let kinds: Vec<Vec<Kind>> = grid.iter().map(|row| row.iter().map(|sec| map.kind(sec, fly, |f| session.state.events.flag_get(f))).collect()).collect();
    let pad_ui = pad.shows_pad();
    // FL-19: the sections whose sky is open to him are tinted (only while he has FLY).
    let sky = firered_native_prototype::flight::open_sections(&s.world, &s.game.sky_pass);
    let mut sky_list: Vec<&String> = sky.iter().collect();
    sky_list.sort();
    // The picture is FireRed's Kanto page; a Sevii page is drawn as the plain blocks of its own grid until its pictures are imported.
    let picture = has_picture() && page == 0;
    // The cursor's two frames, 20 game frames each (sAnim_MapCursor).
    let blink = if picture { (time.elapsed_secs() * 3.) as u32 % 2 } else { 0 };
    // The fly icon's two pictures (sAnim_FlyIcon: 30 frames, then 60).
    let flap = if picture && fly { town_map::fly_icon_frame((time.elapsed_secs() * 60.) as u32) } else { 0 };
    let state = format!("{:?} {fly} {pad_ui} {kinds:?} {picture} {blink} {flap} {sky_list:?}", screen.nav);
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let (cx, cy) = screen.nav.cursor;
    let under = screen.nav.section(map, |f| session.state.events.flag_get(f));
    let nav = screen.nav.clone();
    let kind = kinds.get(cy as usize).and_then(|r| r.get(cx as usize)).copied().unwrap_or(Kind::None);
    // The top bar's words by the button under the cursor (Task_RegionMap 1243-1262: AButtonSwitch, AButtonCancel).
    let line = match (map.name(under), kind) {
        _ if (cx, cy) == town_map::CANCEL_CELL => "CANCEL: A to close the map".to_string(),
        _ if (cx, cy) == town_map::SWITCH_CELL && map.has_switch(screen.nav.ty, |f| session.state.events.flag_get(f)) => "SWITCH: A to change the map".to_string(),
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
                        for (y, row) in grid.iter().enumerate() {
                            for (x, sec) in row.iter().enumerate() {
                                if sky.contains(sec) {
                                    p.spawn((Node { position_type: PositionType::Absolute, left: px((8. * x as f32 + 32.) * SCALE), top: px((8. * y as f32 + 32.) * SCALE), width: px(8. * SCALE), height: px(8. * SCALE), ..default() }, BackgroundColor(Color::srgba(1., 1., 0.7, 0.35))));
                                }
                            }
                        }
                        // CreateFlyIcons: on FLY's map an icon on every visited town's cell, under the player's icon and the cursor.
                        for (ix, iy) in map.fly_icons_on(page, fly, |f| session.state.events.flag_get(f)) {
                            let (left, top) = at(ix, iy);
                            p.spawn((ImageNode::new(server.load(format!("battle/town_map_fly_{flap}.png"))), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                        }
                        if page == nav.players_page {
                            {
                                let (hx, hy) = nav.icon;
                                let (left, top) = at(hx, hy);
                                p.spawn((ImageNode::new(server.load(icon_picture(session.state.girl))), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                            }
                        }
                        let (left, top) = at(cx, cy);
                        p.spawn((ImageNode::new(server.load(format!("battle/town_map_cursor_{blink}.png"))), Node { position_type: PositionType::Absolute, left, top, width: px(16. * SCALE), height: px(16. * SCALE), ..default() }));
                    });
                } else {
                parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, ..default() }, |p| {
                    for (y, row) in grid.iter().enumerate() {
                        p.spawn(Node { flex_direction: FlexDirection::Row, ..default() }).with_children(|r| {
                            for (x, sec) in row.iter().enumerate() {
                                let mut cell = r.spawn((Node { width: px(CELL), height: px(CELL), ..default() }, BackgroundColor(if sky.contains(sec) { Color::srgb_u8(0xF3, 0xF0, 0xA8) } else { colour(kinds[y][x]) })));
                                if (x as i32, y as i32) == (cx, cy) {
                                    cell.insert(Outline::new(px(3), Val::ZERO, t::INK));
                                } else if (x as i32, y as i32) == nav.icon && page == nav.players_page {
                                    cell.insert(Outline::new(px(3), Val::ZERO, accent.main()));
                                } else if (x as i32, y as i32) == town_map::SWITCH_CELL && map.has_switch(screen.nav.ty, |f| session.state.events.flag_get(f)) {
                                    cell.insert(BackgroundColor(accent.main()));
                                } else if (x as i32, y as i32) == town_map::CANCEL_CELL {
                                    cell.insert(BackgroundColor(t::INK));
                                }
                            }
                        });
                    }
                });
                }
            });
            if let Some(menu) = nav.menu {
                // Task_SwitchMapMenu: the list of pages the flags open, the cursor on one; the map behind it shows that page.
                parts::panel(root, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, align_self: AlignSelf::Center, ..default() }, |p| {
                    for (i, name) in ["KANTO", "SEVII ISLANDS 1 2 3", "SEVII ISLANDS 4 5", "SEVII ISLANDS 6 7"].iter().enumerate().take(menu.max + 1) {
                        let mut row = p.spawn((Node { padding: UiRect::all(px(6.)), ..default() }, BackgroundColor(if i == menu.selection { accent.main() } else { Color::NONE })));
                        row.with_children(|r| {
                            r.spawn(kit.text(t::BODY, *name, t::INK));
                        });
                    }
                });
            }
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

/// BUG-11adf03a: the sound of the cursor landing on a cell (PlaySEForSelectedMapsec): a place with a name, a place FLY goes to, one of the two
/// buttons, a route with a dungeon on it; any other route or the sea is silent.
fn cursor_hook(kind: town_map::Kind, fly: bool, button: bool, dungeon: bool) -> Option<&'static str> {
    use town_map::Kind;
    match kind {
        _ if button => Some("map.button"),
        Kind::Visited if fly => Some("map.fly_place"),
        Kind::Visited | Kind::NotVisited => Some("map.place"),
        Kind::Route | Kind::None => dungeon.then_some("map.place"),
    }
}

#[cfg(test)]
mod cursor_sounds {
    use super::*;
    use town_map::Kind;

    #[test]
    fn the_cursor_sounds_on_places_and_buttons_and_nowhere_else() {
        assert_eq!(cursor_hook(Kind::Visited, true, false, false), Some("map.fly_place"));
        assert_eq!(cursor_hook(Kind::Visited, false, false, false), Some("map.place"));
        assert_eq!(cursor_hook(Kind::NotVisited, true, false, false), Some("map.place"));
        assert_eq!(cursor_hook(Kind::None, false, true, false), Some("map.button"));
        assert_eq!(cursor_hook(Kind::Route, true, false, false), None);
        assert_eq!(cursor_hook(Kind::Route, false, false, true), Some("map.place"));
    }
}
