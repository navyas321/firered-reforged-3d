//! The Easy Chat screen's picture (easy_chat_2.c, easy_chat_3.c): the title, the four places and the footer on the left; on the right the
//! groups (a grid of two columns, four rows at a time, with the blue box's MODE, DELETE and CANCEL beside it, or the ABC letters) or the
//! words of the group or letter (two columns, four rows at a time, with the scroll arrows). The cursor is FireRed's; what is drawn follows
//! `easy_chat_flow::View`, redrawn whenever it changes: the question in the instruction line with its YES/NO menu, and the screen's fade to
//! and from black over all of it.
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{field_screen, persistence, team_screen};
use bevy::prelude::*;
use firered_native_prototype::easy_chat_flow::{Phase, View};

/// The rows a grid shows at once (FireRed's four).
const SHOWN_ROWS: usize = 4;
const CELL_H: f32 = 44.;

#[derive(Resource, Default)]
pub(super) struct EasyChatDraw {
    root: Option<Entity>,
    drawn: Option<View>,
}

/// One cell of a grid: its text on the accent when the cursor is on it.
fn cell(p: &mut ChildSpawnerCommands, kit: &Kit, text: &str, selected: bool, soft: bool, width: f32) {
    let colour = if selected {
        Accent::Gold.main()
    } else if soft {
        t::TRACK
    } else {
        Color::NONE
    };
    p.spawn((
        Node { width: px(width), height: px(CELL_H), align_items: AlignItems::Center, padding: UiRect::horizontal(px(14.)), ..default() },
        BackgroundColor(colour),
        BorderRadius::all(px(CELL_H / 2.)),
    ))
    .with_children(|c| {
        c.spawn(kit.text(t::ROW_NAME, text.to_string(), t::INK));
    });
}

pub(super) fn draw(mut c: Commands, mut state: ResMut<EasyChatDraw>, field: Res<field_screen::Field>, team: Res<team_screen::Team>, session: Res<persistence::Session>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>) {
    let state = &mut *state;
    // The screen a script asked for, or the one that writes a mail the POKéMON screen gave (Team::mail_job).
    let Some(view) = field.easy_chat_view(&session).or_else(|| team.mail_view()) else {
        if let Some(root) = state.root.take() {
            c.entity(root).despawn();
        }
        state.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    if state.drawn.as_ref() == Some(&view) {
        return;
    }
    if let Some(root) = state.root.take() {
        c.entity(root).despawn();
    }
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Gold;
    let editing = matches!(view.phase, Phase::Group | Phase::Word);
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z + 1),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Trainer, &view.title, |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Start,
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                // The places and the footer.
                parts::panel(body, Node { width: px(470.), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                    for r in 0..view.rows {
                        p.spawn(Node { column_gap: px(8.), ..default() }).with_children(|row| {
                            for col in 0..view.columns {
                                // The MAIL's tenth place is not there (nine words in two columns by five rows).
                                if r * view.columns + col >= view.places.len() {
                                    row.spawn(Node { width: px(205.), height: px(CELL_H), ..default() });
                                    continue;
                                }
                                let text = view.places.get(r * view.columns + col).map(String::as_str).unwrap_or("");
                                let here = view.row == r as i32 && view.col == col as i32;
                                let shown = if text.is_empty() { "----------" } else { text };
                                cell(row, &kit, shown, here && view.phase == Phase::Field, here && editing, 205.);
                            }
                        });
                    }
                    p.spawn(Node { column_gap: px(8.), padding: UiRect::top(px(t::CARD_ROW_GAP)), ..default() }).with_children(|row| {
                        for (i, label) in ["DELETE ALL", "CANCEL", "OK"].iter().enumerate() {
                            parts::panel_button(row, &kit, label, view.phase == Phase::Footer && view.col == i as i32, accent);
                        }
                    });
                });
                // The YES/NO menu (CreateYesNoMenu, easy_chat_3.c 1403-1406): its cursor where the question put it.
                if let Some(cursor) = view.yes_no {
                    parts::panel(body, Node { width: px(150.), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                        for (i, label) in ["YES", "NO"].iter().enumerate() {
                            parts::panel_button(p, &kit, label, cursor == i as u8, accent);
                        }
                    });
                }
                if view.phase == Phase::Group {
                    // The blue box (MODE, DELETE, CANCEL) and the groups or the letters.
                    parts::panel(body, Node { width: px(150.), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                        let mode = if view.alpha { "GROUP" } else { "ABC" };
                        for (i, label) in [mode, "DELETE", "CANCEL"].iter().enumerate() {
                            parts::panel_button(p, &kit, label, view.gx == -1 && view.gy == i as i32, accent);
                        }
                    });
                    parts::panel(body, Node { width: px(if view.alpha { 560. } else { 420. }), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(6.), ..default() }, |p| {
                        let per_row = if view.alpha { 7 } else { 2 };
                        let width = if view.alpha { 70. } else { 190. };
                        for r in 0..SHOWN_ROWS {
                            let first = (r + if view.alpha { 0 } else { view.g_above.max(0) as usize }) * per_row;
                            if first >= view.cells.len() {
                                break;
                            }
                            p.spawn(Node { column_gap: px(8.), ..default() }).with_children(|row| {
                                for col in 0..per_row {
                                    let text = view.cells.get(first + col).map(String::as_str).unwrap_or("");
                                    cell(row, &kit, text, view.gx == col as i32 && view.gy == r as i32, false, width);
                                }
                            });
                        }
                        // The scroll arrows are the game's own pointer sprite on its disc, on the panel's edge (field_specials.c 1485-1505), not a font glyph.
                        if view.up_arrow {
                            parts::choice_arrow(p, &kit, accent, true);
                        }
                        if view.down_arrow {
                            parts::choice_arrow(p, &kit, accent, false);
                        }
                    });
                }
                if view.phase == Phase::Word {
                    parts::panel(body, Node { width: px(470.), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(6.), ..default() }, |p| {
                        for r in 0..SHOWN_ROWS {
                            let first = (r + view.w_above.max(0) as usize) * 2;
                            if first >= view.words.len() {
                                break;
                            }
                            p.spawn(Node { column_gap: px(8.), ..default() }).with_children(|row| {
                                for col in 0..2 {
                                    let text = view.words.get(first + col).map(String::as_str).unwrap_or("");
                                    cell(row, &kit, text, view.wx == col as i32 && view.wy == r as i32, false, 205.);
                                }
                            });
                        }
                        // The scroll arrows are the game's own pointer sprite on its disc, on the panel's edge (field_specials.c 1485-1505), not a font glyph.
                        if view.up_arrow {
                            parts::choice_arrow(p, &kit, accent, true);
                        }
                        if view.down_arrow {
                            parts::choice_arrow(p, &kit, accent, false);
                        }
                    });
                }
            });
            let line = format!("{}\n{}", view.instructions[0], view.instructions[1]);
            parts::help_line(root, &kit, &line);
            let keys: Vec<(&str, &str)> = match view.phase {
                Phase::Word => vec![("A", "PUT"), ("B", "BACK"), ("START", "PAGE UP"), ("SELECT", "PAGE DOWN")],
                Phase::Group => vec![("A", "CHOOSE"), ("B", "BACK"), ("SELECT", "MODE")],
                Phase::Quit | Phase::DeleteAll | Phase::Confirm => vec![("A", "CHOOSE"), ("B", "NO")],
                _ => vec![("A", "CHOOSE"), ("B", "QUIT"), ("START", "OK")],
            };
            parts::prompt_bar(root, &kit, &keys);
            // The screen's palette fade (palette.c): every colour blended toward black by black/16, as one black layer over the screen.
            if view.black > 0 {
                root.spawn((
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
                    BackgroundColor(Color::srgba(0., 0., 0., f32::from(view.black) / 16.)),
                ));
            }
        })
        .id();
    state.root = Some(root);
    state.drawn = Some(view);
}
