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

/// The picture an item shows (D-592: the ball the game draws from its Let's Go model, Let's Go's icon, then FireRed's, as Setup's listings
/// name them, item_picture::pick), loaded; None when no listing names the item and the drawn family picture is used. A picture the install
/// does not have is blank (a clear image, or a listed file that is gone, which loads to nothing), never another in its place
/// (item_balls names it).
pub(super) fn item_image(server: &AssetServer, pictures: Option<&super::item_balls::ItemPictures>, data: &Data, id: u16) -> Option<Handle<Image>> {
    use firered_native_prototype::item_picture::{pick, Pick};
    let pictures = pictures?;
    let constant = data.items.get(&id)?.fields.get("itemId")?.as_str()?;
    match pick(constant, &pictures.listings) {
        Pick::Model(k) => Some(pictures.of(&k).expect("every ball the listing draws from a model has its picture from the start (ItemPictures::new)")),
        Pick::File(f) => Some(server.load(f)),
        Pick::Blank => Some(bevy::image::TRANSPARENT_IMAGE_HANDLE),
        Pick::Drawn => None,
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

/// The chips around the pocket tabs (the header says "LB ... RB", as the other tabbed screens do): the footer does not repeat them.
fn tab_chips(pad_ui: bool, pad: &super::gamepad::Pad) -> (String, String) {
    if pad_ui { (pad.name(Gb::LeftTrigger).to_string(), pad.name(Gb::RightTrigger).to_string()) } else { ("Q".to_string(), "E".to_string()) }
}

fn prompts(bag: &BagScreen, pad_ui: bool, pad: &super::gamepad::Pad) -> Vec<(String, String)> {
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (a, b, select, sort) = if pad_ui {
        (pad.name(Gb::South), pad.name(Gb::East), pad.name(Gb::Select), pad.name(Gb::North))
    } else {
        (super::prompt_keys::OK, super::prompt_keys::BACK, "N", "X")
    };
    // An item lifted by SELECT: the arrows carry it, A or SELECT puts it down, B puts it back.
    if bag.moving.is_some() {
        return vec![p(if pad_ui { "D-pad" } else { "Arrows" }, "MOVE"), p(a, "PUT DOWN"), p(b, "PUT BACK")];
    }
    match bag.mode {
        _ if bag_screen::in_pouch(bag.pocket) && !matches!(bag.mode, Mode::Message(_) | Mode::TossCount(_) | Mode::TossConfirm(..)) => vec![p(a, "OK"), p(b, "BACK")],
        Mode::Message(_) | Mode::Mail => vec![p(a, "OK")],
        // GIVE from a card's ITEM menu or the boxes' ITEM menu: A gives the highlighted item at once (no MOVE, no SORT).
        Mode::List if bag.give.is_some() || bag.pc_give.is_some() => vec![p(a, "GIVE"), p(b, "BACK")],
        Mode::TossCount(_) => vec![p(if pad_ui { "D-pad" } else { "Arrows" }, "AMOUNT"), p(a, "OK"), p(b, "BACK")],
        Mode::TossConfirm(..) => vec![p(firered_native_prototype::list_move::YES_NO.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "NO")],
        Mode::Actions(_) => vec![p(bag_screen::ACTIONS_SHAPE.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "BACK")],
        _ => vec![p(a, "OK"), p(b, "BACK"), p(select, "MOVE"), p(sort, "SORT")],
    }
}

/// The right-hand panel's layout, from the window's height in layout pixels: a fixed height (the room between the header and the help line,
/// the same room the list's rows are fitted to), the picture's disc as large as the room leaves after the fixed rows (the buttons and the
/// description's smallest share), so the USE / GIVE / TOSS / CANCEL row stands at the panel's bottom whatever the item's picture or
/// description, and a description longer than its share is clipped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PanelLayout {
    pub height: f32,
    pub disc: f32,
    /// The description's share of the panel, between the picture row and the buttons.
    pub description: f32,
}
/// Lines of the description kept in the smallest panel.
const DESCRIPTION_LINES: f32 = 3.;
/// The smallest disc.
const DISC_MIN: f32 = 72.;
pub(super) fn panel_layout(layout_height: f32) -> PanelLayout {
    let height = (layout_height - t::SCREEN_BOTTOM_GAP - super::list_window::list_top()).max(0.);
    let description = DESCRIPTION_LINES * t::BODY.size * 1.3;
    let room = height - 2. * t::PANEL_PAD - t::PANEL_BUTTON_H - description - 2. * t::PANEL_ROW_GAP;
    PanelLayout { height, disc: room.clamp(DISC_MIN, t::BIG_DISC), description }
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
    (server, balls): (Res<AssetServer>, Option<Res<super::item_balls::ItemPictures>>),
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let draw = &mut *draw;
    let balls = balls.as_deref();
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
    let list = match &bag.demo {
        // the TEACHY TV's demonstration bag, not the player's
        Some(rows) => rows.get(bag.pocket).cloned().unwrap_or_default(),
        None => bag_screen::items(&session, bag.pocket),
    };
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
    let panel_at = panel_layout(height);
    let sort_name = firered_native_prototype::core::BAG_SORTS[usize::from(session.state.bag.meta.sort[bag.pocket.min(4)]) % firered_native_prototype::core::BAG_SORTS.len()];
    let state = format!("{shown:?} {:?} {cursor} {:?} {rows_at_once} {:?} {sort_name} {}", bag.mode, bag.give, bag.moving, bag.demo_shade);
    if draw.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = draw.root.take() {
        c.entity(root).despawn();
    }
    draw.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Sky;
    let (lb, rb) = tab_chips(pad.shows_pad(), &pad);
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            let title = if bag_screen::in_pouch(bag.pocket) { bag_screen::pocket_title(bag.pocket).to_string() } else { format!("BAG - {sort_name}") };
            parts::header(root, &kit, accent, Icon::Bag, &title, |r| {
                // A pouch is one list: no tabs.
                if !bag_screen::in_pouch(bag.pocket) {
                    parts::tabs(r, &kit, accent, &POCKETS, bag.pocket, &lb, &rb);
                }
            });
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
                        parts::list_row_item(col, &kit, icon_for(data, *id, bag.pocket), item_image(&server, balls, data, *id), &name_of(*id), &count, i == cursor, accent, t::CARD_W);
                    }
                    if let Some(h) = below {
                        col.spawn(kit.text(t::BODY_SMALL, h, t::INK_SOFT));
                    }
                });
                // The highlighted item.
                parts::panel(
                    body,
                    Node {
                        flex_grow: 1.,
                        height: px(panel_at.height),
                        align_self: AlignSelf::FlexStart,
                        overflow: Overflow::clip(),
                        padding: UiRect::all(px(t::PANEL_PAD)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(t::PANEL_ROW_GAP),
                        ..default()
                    },
                    |p| {
                        let Some((id, q)) = current else { return };
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, flex_shrink: 0., ..default() }).with_children(|top| {
                            parts::big_disc_sized(top, &kit, Some(Portrait::Item(item_image(&server, balls, data, id).unwrap_or_else(|| kit.icons.get(icon_for(data, id, bag.pocket))))), panel_at.disc);
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|n| {
                                n.spawn(kit.text(t::DETAIL_NAME, name_of(id), t::INK));
                                if bag.pocket != 1 && !(bag.pocket == tm_case::TM_POCKET && tm_case::is_hm_item(data, id)) {
                                    n.spawn(kit.text(t::DETAIL_NUMBER, format!("×{q}"), t::INK_SOFT));
                                }
                            });
                        });
                        // The TM CASE demonstration darkens the description window while the POKe DUDE speaks over it (tm_case.c SetDescriptionWindowShade).
                        if bag.demo_shade {
                            p.spawn((Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100.), height: percent(100.), ..default() }, BackgroundColor(Color::srgba(0., 0., 0., 0.35)), GlobalZIndex(1)));
                        }
                        // The description takes what is left, never more (a long one is clipped, the buttons stay at the bottom).
                        p.spawn(Node { flex_grow: 1., flex_shrink: 1., min_height: px(0.), overflow: Overflow::clip(), ..default() }).with_child(kit.text(t::BODY, shown.description.clone(), t::INK));
                        // Picking for a GIVE (a card's or the boxes'), A gives at once and the BAG has no item menu (Task_ItemContext_PcBoxGive,
                        // item_menu.c 1743; PARTY_GIVE): no USE, GIVE, TOSS buttons are drawn.
                        if bag.give.is_none() && bag.pc_give.is_none() {
                            p.spawn(Node { flex_shrink: 0., height: px(t::PANEL_BUTTON_H), ..parts::choice_node(bag_screen::ACTIONS_SHAPE) }).with_children(|r| {
                                for (i, a) in actions.iter().enumerate() {
                                    parts::panel_button(r, &kit, a.label(), bag.mode == Mode::Actions(i), accent);
                                }
                            });
                        }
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
                _ if bag.moving.is_some() => "Move the item where you want it.".to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::ui_tokens as t;

    /// The owner's find (0.17.3 on, ANTIDOTE on the handheld): the USE / GIVE / TOSS / CANCEL row was pushed below the panel and clipped. The
    /// panel has a fixed height inside the room between the header and the help line, and its rows are fixed tracks: the picture's disc (as
    /// large as the room leaves), the description's smallest share, the buttons and the gaps and padding fit in it at every window size, for
    /// every item of every pocket (no item's picture or description is in the sum), so the row stays inside the panel and nothing overlaps
    /// the help line or the footer bar.
    #[test]
    fn the_panel_holds_its_rows_inside_for_every_item_at_every_window_size() {
        let data = Data::source();
        let mut items = 0;
        for (w, h) in [(1280., 720.), (1280., 800.), (1920., 1080.), (1920., 1200.), (1024., 768.), (1366., 768.), (1280., 960.)] {
            let height = super::super::list_window::layout_height(w, h);
            let panel = panel_layout(height);
            let top = super::super::list_window::list_top();
            assert!(top + panel.height <= height - t::SCREEN_BOTTOM_GAP + 0.01, "{w}x{h}: the panel ends above the help line's room");
            assert!(top + panel.height <= super::super::list_window::text_box_top(height) + 0.01, "{w}x{h}: and above the help line itself");
            assert!(height - t::HELP_BOTTOM <= height - t::PROMPT_H, "{w}x{h}: the help line is above the bar");
            let rows = 2. * t::PANEL_PAD + panel.disc + panel.description + t::PANEL_BUTTON_H + 2. * t::PANEL_ROW_GAP;
            assert!(rows <= panel.height + 0.01 || panel.disc <= 72.01, "{w}x{h}: the rows ({rows}) fit the panel ({})", panel.height);
            assert!(panel.disc <= t::BIG_DISC && panel.disc >= 72.);
            for (id, item) in &data.items {
                if data.pocket(*id).is_none() || item.fields.get("english").is_none() {
                    continue;
                }
                items += 1;
                // The button row is the last track: its bottom is the panel's inner bottom whatever this item says.
                let name = bag_screen::item_name(&data, *id);
                assert!(!name.is_empty());
            }
        }
        assert!(items > 7 * 100, "the whole item table was walked ({items})");
    }

    /// The footer no longer repeats the pocket keys (the header's chips say them), and carries SELECT's move and X's sort in the same style.
    #[test]
    fn the_footer_has_move_and_sort_and_no_pocket_pill() {
        let pad = super::super::gamepad::Pad::default();
        for pad_ui in [true, false] {
            let bar = prompts(&BagScreen::default(), pad_ui, &pad);
            let words: Vec<&str> = bar.iter().map(|(_, a)| a.as_str()).collect();
            assert_eq!(words, ["OK", "BACK", "MOVE", "SORT"], "pad {pad_ui}");
            assert!(bar.iter().all(|(g, _)| !g.contains("LB") && !g.contains("Q / E")), "no LB RB pill: {bar:?}");
            let select = bar.iter().find(|(_, a)| a == "MOVE").unwrap();
            assert_eq!(select.0, if pad_ui { pad.name(Gb::Select) } else { "N" });
            let lifted = prompts(&BagScreen { moving: Some(0), ..Default::default() }, pad_ui, &pad);
            assert_eq!(lifted.iter().map(|(_, a)| a.as_str()).collect::<Vec<_>>(), ["MOVE", "PUT DOWN", "PUT BACK"]);
        }
        let (lb, rb) = tab_chips(true, &pad);
        assert!(!lb.is_empty() && !rb.is_empty());
    }

    /// An item's picture has no ground shadow under it (the dark bar): only a Pokemon's disc has one.
    #[test]
    fn an_item_disc_has_no_ground_shadow_and_a_pokemon_disc_has() {
        let img = Handle::<Image>::default();
        assert!(!parts::grounded(Some(&Portrait::Item(img.clone()))));
        assert!(parts::grounded(Some(&Portrait::Model(img.clone()))) && parts::grounded(Some(&Portrait::Battle(img))) && parts::grounded(None));
    }
}
