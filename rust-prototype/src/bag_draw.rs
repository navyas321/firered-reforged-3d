//! Draws the BAG (step L4; mock-up 3): a sky header with the pockets as tabs between LB and RB, the
//! pocket's items as list rows with their counts on the left, and on the right the highlighted item on a
//! big disc with its name, FireRed's description and USE / TOSS / CANCEL. Toss's questions and the
//! messages come up as a centred dialog. What was drawn is kept in `Shown` for the Team smoke.
use super::bag_screen::{self, BagScreen, Mode, POCKETS};
use firered_native_prototype::tm_case;
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::Data;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub pocket: String,
    /// The list: name and count.
    pub rows: Vec<(String, u16)>,
    pub highlighted: Option<String>,
    pub description: String,
    pub actions: Vec<String>,
    /// A question or message on top, if any.
    pub dialog: Option<String>,
    pub prompts: Vec<(String, String)>,
}

#[derive(Resource, Default)]
pub(super) struct BagDraw {
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

/// The picture file an item shows (D-592: Let's Go's render, Let's Go's icon, FireRed's icon, in that order), loaded; None when none of the
/// three is in the assets and the drawn family picture is used.
pub(super) fn item_image(server: &AssetServer, data: &Data, id: u16) -> Option<Handle<Image>> {
    let root = super::models::asset_root();
    match firered_native_prototype::item_picture::pick(&bag_screen::item_name(data, id), &|f| root.join(f).is_file()) {
        firered_native_prototype::item_picture::Pick::File(f) => Some(server.load(f)),
        firered_native_prototype::item_picture::Pick::Drawn => None,
    }
}

/// The drawn icon for an item: its family (D-61 note: one drawn picture per family until E1).
fn icon_for(data: &Data, id: u16, pocket: usize) -> Icon {
    match pocket {
        1 => Icon::KeyItem,
        2 => Icon::Ball,
        3 => super::ui_icons::machine_icon(data, id),
        _ => match data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) {
            Some("FieldUseFunc_Medicine") => Icon::Potion,
            _ => Icon::Item,
        },
    }
}

fn prompts(bag: &BagScreen, pad_ui: bool, pad: &super::gamepad::Pad) -> Vec<(String, String)> {
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (a, b, lb, rb) = if pad_ui {
        (pad.name(Gb::South), pad.name(Gb::East), pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger))
    } else {
        (super::prompt_keys::OK, super::prompt_keys::BACK, "Q", "E")
    };
    match bag.mode {
        _ if bag_screen::in_pouch(bag.pocket) && !matches!(bag.mode, Mode::Message(_) | Mode::TossCount(_) | Mode::TossConfirm(..)) => vec![p(a, "OK"), p(b, "BACK")],
        Mode::Message(_) | Mode::Mail => vec![p(a, "OK")],
        // GIVE from a card's ITEM menu: A gives the highlighted item at once.
        Mode::List if bag.give.is_some() => vec![p(a, "GIVE"), p(b, "BACK"), p(&format!("{lb} {rb}"), "POCKET")],
        Mode::TossCount(_) => vec![p(if pad_ui { "D-pad" } else { "Arrows" }, "AMOUNT"), p(a, "OK"), p(b, "BACK")],
        Mode::TossConfirm(..) => vec![p(firered_native_prototype::list_move::YES_NO.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "NO")],
        Mode::Actions(_) => vec![p(bag_screen::ACTIONS_SHAPE.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "BACK"), p(&format!("{lb} {rb}"), "POCKET")],
        _ => vec![p(a, "OK"), p(b, "BACK"), p(&format!("{lb} {rb}"), "POCKET")],
    }
}

/// Draws the Bag while it is open; redraws when what it shows changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut draw: ResMut<BagDraw>,
    bag: Res<BagScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    shops: Res<super::shop_screen::ShopScreen>,
    server: Res<AssetServer>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let draw = &mut *draw;
    if !bag.open || bag.hidden {
        if let Some(root) = draw.root.take() {
            c.entity(root).despawn();
        }
        draw.drawn = None;
        draw.shown = Shown::default();
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let data = &session.data;
    let list = bag_screen::items(&session, bag.pocket);
    let cursor = bag.cursors[bag.pocket].min(list.len().saturating_sub(1));
    let current = list.get(cursor).copied();
    let actions = bag_screen::actions_for(bag.pocket, bag.registered_here);
    // A TM as the TM CASE writes it ("No.39 ROCK TOMB"; an HM "HM No.01 CUT"); every other item by its name.
    let name_of = |id: u16| if bag.pocket == tm_case::TM_POCKET { let l = tm_case::line(data, &shops.shops, id); if tm_case::is_hm_item(data, id) { format!("HM {l}") } else { l } } else { bag_screen::item_name(data, id) };
    let dialog = match &bag.mode {
        Mode::TossCount(_) => current.map(|(id, _)| format!("Toss out how many {}(s)?", name_of(id))),
        Mode::TossConfirm(n, _) => Some(format!("Throw away {n} of this item?")),
        Mode::Message(m) => Some(m.clone()),
        _ => None,
    };
    let shown = Shown {
        pocket: bag_screen::pocket_title(bag.pocket).to_string(),
        rows: list.iter().map(|(id, q)| (name_of(*id), *q)).collect(),
        highlighted: current.map(|(id, _)| name_of(id)),
        description: current
            .map(|(id, _)| match data.tm_hm_move(id).filter(|_| bag.pocket == tm_case::TM_POCKET) {
                // A machine says its move's own line.
                Some(mv) => data.text.move_description(mv).unwrap_or_default().to_string(),
                None => bag_screen::item_description(data, id, session.state.rules().exp_share()),
            })
            .unwrap_or_default(),
        actions: actions.iter().map(|a| a.label().to_string()).collect(),
        dialog,
        prompts: prompts(&bag, pad.shows_pad(), &pad),
    };
    let height = super::list_window::layout_height(window.width(), window.height());
    let rows_at_once = super::list_window::rows_shown(height, list.len(), t::ROW_H, t::GAP_CARDS);
    let state = format!("{shown:?} {:?} {cursor} {:?} {rows_at_once}", bag.mode, bag.give);
    if draw.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = draw.root.take() {
        c.entity(root).despawn();
    }
    draw.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Sky;
    let (lb, rb) = (shown.prompts.last().map(|p| p.0.clone()).unwrap_or_default(), String::new());
    let tab_glyphs: Vec<&str> = lb.split(' ').collect();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Bag, if bag_screen::in_pouch(bag.pocket) { bag_screen::pocket_title(bag.pocket) } else { "BAG" }, |r| {
                // A pouch is one list: no tabs.
                if !bag_screen::in_pouch(bag.pocket) {
                    let (l, rr) = if tab_glyphs.len() == 2 { (tab_glyphs[0], tab_glyphs[1]) } else { ("Q", "E") };
                    parts::tabs(r, &kit, accent, &POCKETS, bag.pocket, l, rr);
                }
            });
            let _ = &rb;
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                // The pocket's items.
                body.spawn(Node { width: px(t::CARD_W), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), ..default() }).with_children(|col| {
                    if list.is_empty() {
                        col.spawn(kit.text(t::BODY, "There are no items.", t::INK_SOFT));
                    }
                    let top = super::list_window::window_top(cursor, rows_at_once, list.len());
                    let (above, below) = super::list_window::hints(top, rows_at_once, list.len());
                    if let Some(h) = above {
                        col.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                    }
                    for (i, (id, q)) in list.iter().enumerate().skip(top).take(rows_at_once) {
                        let count = if bag.pocket == 1 || (bag.pocket == tm_case::TM_POCKET && tm_case::is_hm_item(data, *id)) { String::new() } else { format!("×{q}") };
                        parts::list_row_item(col, &kit, icon_for(data, *id, bag.pocket), item_image(&server, data, *id), &name_of(*id), &count, i == cursor, accent, t::CARD_W);
                    }
                    if let Some(h) = below {
                        col.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                    }
                });
                // The highlighted item.
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        let Some((id, q)) = current else { return };
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            parts::big_disc(top, &kit, Some(Portrait::Item(item_image(&server, data, id).unwrap_or_else(|| kit.icons.get(icon_for(data, id, bag.pocket))))));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|n| {
                                n.spawn(kit.text(t::DETAIL_NAME, name_of(id), t::INK));
                                if bag.pocket != 1 && !(bag.pocket == tm_case::TM_POCKET && tm_case::is_hm_item(data, id)) {
                                    n.spawn(kit.text(t::DETAIL_NUMBER, format!("×{q}"), t::INK_SOFT));
                                }
                            });
                        });
                        p.spawn(Node { flex_grow: 1., ..default() }).with_child(kit.text(t::BODY, shown.description.clone(), t::INK));
                        p.spawn(parts::choice_node(bag_screen::ACTIONS_SHAPE)).with_children(|r| {
                            for (i, a) in actions.iter().enumerate() {
                                parts::panel_button(r, &kit, a.label(), bag.mode == Mode::Actions(i), accent);
                            }
                        });
                    },
                );
            });
            // A mail's card (FieldUseFunc_Mail): FireRed's own picture over the whole screen, as ReadMail draws it, until A or B; where the
            // picture has not been made (Setup's FireRed import is older), a plain box says so.
            if bag.mode == Mode::Mail {
                let card = current.and_then(|(id, _)| bag_screen::mail_card(data, id));
                root.spawn((
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BackgroundColor(Color::BLACK),
                    GlobalZIndex(t::MENU_Z + 1),
                ))
                .with_children(|m| match card.filter(|c| super::models::asset_root().join(c).exists()) {
                    Some(file) => {
                        // 240 x 160 as the screen is: the whole height, in FireRed's 3 : 2.
                        m.spawn((ImageNode::new(server.load(file)), Node { height: percent(100.), aspect_ratio: Some(1.5), ..default() }));
                    }
                    None => parts::question_box(m, &kit, "There is nothing to read on this MAIL.", t::DIALOG_W, None),
                });
            }
            // Toss's questions and the messages, in the middle of the screen.
            if let Some(question) = &shown.dialog {
                let cue = matches!(bag.mode, Mode::Message(_)).then(|| shown.prompts.first().map(|(g, _)| g.as_str())).flatten();
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                    .with_children(|q| match &bag.mode {
                        Mode::TossCount(n) => parts::dialog(q, &kit, question, true, Some(*n), accent),
                        Mode::TossConfirm(_, yes) => parts::dialog(q, &kit, question, *yes, None, accent),
                        _ => parts::question_box(q, &kit, question, t::DIALOG_W, cue),
                    });
            }
            let help = match &bag.mode {
                Mode::Actions(_) | Mode::TossCount(_) | Mode::TossConfirm(..) | Mode::Message(_) => {
                    current.map(|(id, _)| format!("{} is selected.", name_of(id))).unwrap_or_default()
                }
                _ if list.is_empty() => String::new(),
                _ => "Choose an item.".to_string(),
            };
            parts::help_line(root, &kit, if help.is_empty() { "Equipped with pockets for storing items you bought, received, or found." } else { &help });
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    draw.root = Some(root);
    draw.shown = shown;
}
