//! The TOWN MAP (0.10.4), FireRed's region map as a screen of the game: the 22 x 15 grid of FireRed's own sections drawn in the
//! game's style (towns as marks, routes as bands, caves and buildings as diamonds, the sea), the cursor on FireRed's cells,
//! the name of the section under it as FireRed names it, the player's place marked, A on CANCEL or B closes. It opens from
//! the BAG's USE (item_use.c FieldUseFunc_TownMap, type NORMAL: closing gives the BAG back) and from the Pokemon Center's
//! wall map (EventScript_WallTownMap, `special ShowTownMap`, type WALL: the script goes on). Rules: townmap.rs.
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::Simulation;
use bevy::prelude::*;
use firered_native_prototype::townmap::{self, Cursor, Data, Kind, Outcome, Press, HEIGHT, WIDTH};

/// The side of one cell of the grid on the screen (logical px).
const CELL: f32 = 30.;

/// What the screen shows (and what the strip's stills and the smoke read).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    /// The section's name under the cursor ("" when none) and the cave or building's under it.
    pub name: String,
    pub dungeon: String,
    pub cursor: (i32, i32),
    pub here: (i32, i32),
    pub wall: bool,
}

#[derive(Resource, Default)]
pub(super) struct TownMapScreen {
    pub open: bool,
    pub just_closed: bool,
    /// Opened by the wall map (REGIONMAP_TYPE_WALL), not the BAG.
    wall: bool,
    from_bag: bool,
    cursor: Cursor,
    here: (i32, i32),
    root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

impl TownMapScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
    /// Opens the map with the cursor on the player's place. `wall`: the Pokemon Center's wall map; else the BAG's USE.
    pub fn open_at(&mut self, s: &Simulation, wall: bool) {
        let data = Data::source();
        let map = s.world.maps.iter().find(|m| m.id == s.game.map);
        let escape = townmap::escape_of(&s.world, &s.game.map);
        let escape = escape.as_ref().and_then(|(id, c)| s.world.maps.iter().find(|m| m.id == *id).map(|m| (m.source.as_str(), *c)));
        let (x, y) = map.map_or((0, 0), |m| data.start(&m.source, s.game.position, escape));
        *self = Self { open: true, wall, from_bag: !wall, cursor: Cursor { x, y }, here: (x, y), ..Default::default() };
    }
    /// The cell the cursor is on.
    pub fn shown_cursor(&self) -> (i32, i32) {
        (self.cursor.x, self.cursor.y)
    }
    /// The way it was opened: from the BAG (closing gives the BAG back).
    pub fn from_bag(&self) -> bool {
        self.from_bag
    }
}

/// Arrows or WASD move the cursor a cell; A (Space, Enter) on CANCEL and B (Shift, Backspace, Esc) close.
pub(super) fn controls(
    mut town: ResMut<TownMapScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    mut hand: ResMut<super::hand_back::HandBack>,
    mut bag: ResMut<super::bag_screen::BagScreen>,
) {
    town.just_closed = false;
    if !town.open || hand.keys_used() {
        return;
    }
    let presses = [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::ArrowLeft, Press::Left),
        (KeyCode::KeyA, Press::Left),
        (KeyCode::ArrowRight, Press::Right),
        (KeyCode::KeyD, Press::Right),
        (KeyCode::Space, Press::A),
        (KeyCode::Enter, Press::A),
        (KeyCode::ShiftLeft, Press::B),
        (KeyCode::Backspace, Press::B),
        (KeyCode::Escape, Press::B),
    ];
    for (key, press) in presses {
        if !keys.just_pressed(key) {
            continue;
        }
        let mut cursor = town.cursor;
        if cursor.press(Data::source(), press) == Outcome::Close {
            town.open = false;
            town.just_closed = true;
            hand.by_key();
            if town.from_bag {
                // The BAG was waiting behind the map (FieldUseFunc_TownMap's CB2_BagMenuFromStartMenu).
                bag.hidden = false;
            }
        } else {
            town.cursor = cursor;
        }
        break;
    }
}

/// What is under the cursor, as FireRed's boxes say it.
fn shown(town: &TownMapScreen) -> Shown {
    let data = Data::source();
    let (x, y) = (town.cursor.x, town.cursor.y);
    let name = data.section_at(false, x, y).map(|id| data.name(id).to_string()).unwrap_or_default();
    let dungeon = data.section_at(true, x, y).map(|id| data.name(id).to_string()).unwrap_or_default();
    Shown { name, dungeon, cursor: (x, y), here: town.here, wall: town.wall }
}

/// Draws the map while it is open.
pub(super) fn draw(
    mut c: Commands,
    mut town: ResMut<TownMapScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
) {
    let town = &mut *town;
    if !town.open {
        if let Some(root) = town.root.take() {
            c.entity(root).despawn();
        }
        town.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let shown = shown(town);
    let pad_ui = pad.shows_pad();
    let state = format!("{shown:?} {pad_ui}");
    if town.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = town.root.take() {
        c.entity(root).despawn();
    }
    town.drawn = Some(state);
    let data = Data::source();
    let flag = |f: u16| session.state.events.flag_get(f);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let back = if pad_ui { "B" } else { super::prompt_keys::BACK };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, Accent::Sky, Icon::Place, "TOWN MAP", |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Start,
                flex_direction: FlexDirection::Column,
                row_gap: px(10.),
                ..default()
            })
            .with_children(|body| {
                // FireRed's two name boxes: the section under the cursor, and the cave or building under it.
                body.spawn(Node { width: px(CELL * WIDTH as f32), min_height: px(58.), flex_direction: FlexDirection::Column, align_self: AlignSelf::Center, ..default() }).with_children(|names| {
                    names.spawn(kit.text(t::DETAIL_NUMBER, shown.name.clone(), t::INK));
                    names.spawn(kit.text(t::ROW_NAME, shown.dungeon.clone(), t::INK_SOFT));
                });
                // The grid: the sea, then each section's cells.
                body.spawn((
                    Node { width: px(CELL * WIDTH as f32), height: px(CELL * HEIGHT as f32), align_self: AlignSelf::Center, position_type: PositionType::Relative, ..default() },
                    BackgroundColor(Color::srgb_u8(0xCF, 0xE6, 0xF7)),
                    BorderRadius::all(px(14.)),
                ))
                .with_children(|grid| {
                    let place = |x: i32, y: i32, pad: f32| Node {
                        position_type: PositionType::Absolute,
                        left: px(x as f32 * CELL + pad),
                        top: px(y as f32 * CELL + pad),
                        width: px(CELL - 2. * pad),
                        height: px(CELL - 2. * pad),
                        ..default()
                    };
                    for y in 0..HEIGHT {
                        for x in 0..WIDTH {
                            let sec = data.section_at(false, x, y);
                            match data.kind(false, sec, &flag) {
                                // A route is a band across its cells.
                                Kind::Route => {
                                    grid.spawn((place(x, y, 4.), BackgroundColor(Color::srgb_u8(0xE7, 0xC9, 0x8E)), BorderRadius::all(px(3.))));
                                }
                                // A town or a place he has been to is a gold mark, one he has not is grey (the same cell).
                                Kind::Visited | Kind::NotVisited => {
                                    let fill = if data.kind(false, sec, &flag) == Kind::Visited { t::GOLD } else { t::TRACK };
                                    grid.spawn((place(x, y, 2.), BackgroundColor(fill), BorderRadius::all(px(7.))));
                                }
                                Kind::None => {}
                            }
                            // Caves and buildings: a small slate diamond on their cell.
                            if let Some(d) = data.section_at(true, x, y) {
                                let fill = if data.kind(true, Some(d), &flag) == Kind::Visited { t::SKY_DARK } else { t::SLATE };
                                let mut n = place(x, y, 9.);
                                n.border = UiRect::all(px(1.));
                                grid.spawn((n, BackgroundColor(fill), BorderColor::all(t::PAPER), Transform::from_rotation(Quat::from_rotation_z(0.785))));
                            }
                        }
                    }
                    // CANCEL: the button cell FireRed puts at the bottom right.
                    let [cx, cy] = data.cancel;
                    grid.spawn((
                        Node { position_type: PositionType::Absolute, left: px(cx as f32 * CELL - 18.), top: px(cy as f32 * CELL + 2.), width: px(CELL + 16.), height: px(CELL - 4.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        BackgroundColor(t::PAPER),
                        BorderRadius::all(px(8.)),
                    ))
                    .with_children(|b| {
                        b.spawn(kit.text(t::SMALL_CHIP, "CANCEL", t::INK));
                    });
                    // The player's place: a flame disc with an R, on his cell.
                    let (px_, py_) = shown.here;
                    let mut disc = place(px_, py_, 5.);
                    (disc.justify_content, disc.align_items) = (JustifyContent::Center, AlignItems::Center);
                    grid.spawn((disc, BackgroundColor(t::FLAME), BorderRadius::all(px(CELL / 2.)))).with_children(|d| {
                        d.spawn(kit.text(t::SMALL_CHIP, "R", t::ON_ACCENT));
                    });
                    // The cursor: a thick outline on its cell.
                    let (kx, ky) = shown.cursor;
                    let mut n = place(kx, ky, 0.);
                    n.border = UiRect::all(px(3.));
                    grid.spawn((n, BorderColor::all(t::INK), BorderRadius::all(px(6.))));
                });
            });
            parts::help_line(root, &kit, if shown.wall { "A TOWN MAP." } else { "The map of the region." });
            parts::prompt_bar(root, &kit, &[("Arrows", "MOVE"), (back, "BACK")]);
        })
        .id();
    town.root = Some(root);
    town.shown = shown;
}
