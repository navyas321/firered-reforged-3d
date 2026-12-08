//! Draws the shop (0.10.0 S-6; BL-2964 section 7, the parts of BL-2961): a header with the money box (and, in SELL,
//! the Bag's pockets as tabs); the list on the left (the mart's stock and its prices, or a pocket's items and what the
//! clerk pays); on the right the highlighted item on a big disc with FireRed's description and what is in the bag, or
//! the clerk's line and BUY, SELL, SEE YA!. How many, the questions and the clerk's lines come up in the middle. What
//! was drawn is kept in `Shown` for the shop smoke.
use super::shop_screen::{Hit, ShopScreen};
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::{Data, State};
use firered_native_prototype::shops::{self, Mode, Shop, Shops, MENU, POCKETS};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    /// The mode, as a word (menu, buy, sell, count, confirm, message).
    pub mode: String,
    /// The list: name and what is on its right (the price, or the count and what the clerk pays).
    pub rows: Vec<(String, String)>,
    /// The highlighted row's place among `rows`, if any.
    pub cursor: Option<usize>,
    pub highlighted: Option<String>,
    /// "IN BAG: n" for the highlighted item.
    pub in_bag: Option<String>,
    pub description: String,
    /// A TM mart's box for the highlighted row: the number ("No.39") and the move's name; CANCEL's dashes.
    pub machine: Option<(String, String)>,
    pub buttons: Vec<String>,
    /// The clerk's line beside the menu.
    pub line: String,
    /// A question or a message on top, with the quantity's "×nn  ¥price" where one is asked.
    pub dialog: Option<String>,
    pub quantity: Option<String>,
    pub money: String,
    pub tabs: Vec<String>,
    pub prompts: Vec<(String, String)>,
}

#[derive(Resource, Default)]
pub(super) struct ShopDraw {
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

/// The drawn picture for an item: its family (one per family until E1's ROM pictures).
fn icon_for(data: &Data, id: u16) -> Icon {
    match data.pocket(id) {
        Some(1) => Icon::KeyItem,
        Some(2) => Icon::Ball,
        Some(3) => super::ui_icons::machine_icon(data, id),
        Some(4) => Icon::Berry,
        _ => match data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) {
            Some("FieldUseFunc_Medicine") => Icon::Potion,
            _ => Icon::Item,
        },
    }
}

fn prompts(shop: &Shop, pad_ui: bool, pad: &super::gamepad::Pad) -> Vec<(String, String)> {
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (a, b, lb, rb) = if pad_ui {
        (pad.name(Gb::South), pad.name(Gb::East), pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger))
    } else {
        (super::prompt_keys::OK, super::prompt_keys::BACK, "Q", "E")
    };
    match shop.mode {
        Mode::Message(..) => vec![p(a, "OK")],
        Mode::BuyCount { .. } | Mode::SellCount { .. } => vec![p(if pad_ui { "D-pad" } else { "Arrows" }, "AMOUNT"), p(a, "OK"), p(b, "BACK")],
        Mode::BuyConfirm { .. } | Mode::SellConfirm { .. } => vec![p(firered_native_prototype::list_move::YES_NO.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "NO")],
        Mode::Menu => vec![p(shops::MENU_SHAPE.keys(pad_ui), "CHOOSE"), p(a, "OK"), p(b, "BACK")],
        Mode::Sell => vec![p(a, "OK"), p(b, "BACK"), p(&format!("{lb} {rb}"), "POCKET")],
        _ => vec![p(a, "OK"), p(b, "BACK")],
    }
}

/// What the screen shows for the shop as it stands.
pub(super) fn shown(shop: &Shop, shops: &Shops, data: &Data, state: &State, money: u32, pad_ui: bool, pad: &super::gamepad::Pad) -> Shown {
    let name = |id: u16| shops::item_name(data, id);
    let dollars = |n: u32| shops.say("gText_PokedollarVar1", &[&firered_native_prototype::thousands(n)]);
    let mut s = Shown {
        money: firered_native_prototype::money(money),
        prompts: prompts(shop, pad_ui, pad),
        line: shop.line.clone(),
        dialog: shop.question(shops, data),
        ..Shown::default()
    };
    s.mode = match &shop.mode {
        Mode::Menu => "menu",
        Mode::Buy => "buy",
        Mode::Sell => "sell",
        Mode::BuyCount { .. } | Mode::SellCount { .. } => "count",
        Mode::BuyConfirm { .. } | Mode::SellConfirm { .. } => "confirm",
        Mode::Message(..) => "message",
    }
    .into();
    let selling = matches!(shop.mode, Mode::Sell | Mode::SellCount { .. } | Mode::SellConfirm { .. }) || matches!(&shop.mode, Mode::Message(_, shops::Then::Sell));
    if selling {
        s.tabs = POCKETS.iter().map(|l| shops.say(l, &[])).collect();
        let list = shop.sell_items(state, shop.pocket);
        s.rows = list
            .iter()
            .map(|&(id, q)| {
                let pay = shops::sell_price(data, shops, id);
                (name(id), if pay == 0 { format!("×{q}") } else { format!("×{q}   {}", dollars(pay)) })
            })
            .collect();
        let at = shop.sell_cursors[shop.pocket].min(list.len().saturating_sub(1));
        if let Some(&(id, q)) = list.get(at) {
            s.cursor = Some(at);
            s.highlighted = Some(name(id));
            s.in_bag = Some(shops.say("gText_InBagVar1", &[&q.to_string()]));
            s.description = super::bag_screen::item_description(data, id, false);
        }
    } else {
        s.rows = shop.stock.iter().map(|&id| (name(id), dollars(shops::price(data, id)))).collect();
        let buying = !matches!(shop.mode, Mode::Menu) && !matches!(&shop.mode, Mode::Message(_, shops::Then::Close | shops::Then::Menu));
        if buying {
            s.rows.push((shops.say("gFameCheckerText_Cancel", &[]), String::new()));
            s.cursor = Some(shop.buy_cursor.min(s.rows.len() - 1));
            match shop.buy_item() {
                Some(id) => {
                    s.highlighted = Some(name(id));
                    s.in_bag = Some(shops.say("gText_InBagVar1", &[&shops::in_bag(data, state, id).to_string()]));
                    s.description = super::bag_screen::item_description(data, id, false);
                    s.machine = shops.machine(data, id).filter(|_| shop.tm);
                }
                None => {
                    s.description = shops.say("gText_QuitShopping", &[]);
                    s.machine = shop.tm.then(|| (shops.say("gText_ThreeHyphens", &[]), shops.say("gText_SevenHyphens", &[])));
                }
            }
        }
    }
    s.buttons = MENU.iter().map(|l| shops.say(l, &[])).collect();
    // How many: FireRed's box, "×01" and what it comes to.
    s.quantity = match &shop.mode {
        Mode::BuyCount { item, n, .. } => Some(format!("{}   {}", shops.say("gText_TimesStrVar1", &[&format!("{n:02}")]), dollars(shops::price(data, *item) * u32::from(*n)))),
        Mode::SellCount { item, n, .. } => Some(format!("{}   {}", shops.say("gText_TimesStrVar1", &[&format!("{n:02}")]), dollars(shops::sell_price(data, shops, *item) * u32::from(*n)))),
        _ => None,
    };
    s
}

/// Draws the shop while it is open; redraws when what it shows changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut draw: ResMut<ShopDraw>,
    screen: Res<ShopScreen>,
    session: Res<super::persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    (server, balls): (Option<Res<AssetServer>>, Option<Res<super::item_balls::ItemPictures>>),
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let draw = &mut *draw;
    let balls = balls.as_deref();
    if !screen.shop.open {
        if let Some(root) = draw.root.take() {
            c.entity(root).despawn();
        }
        draw.drawn = None;
        draw.shown = Shown::default();
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let (shop, shops_data, data, state) = (&screen.shop, &screen.shops, &session.data, &session.state);
    let shown = shown(shop, shops_data, data, state, screen.shown(), pad.shows_pad(), &pad);
    let height = super::list_window::layout_height(window.width(), window.height());
    let fits = super::list_window::rows_shown(height, shown.rows.len(), t::ROW_H, t::GAP_CARDS);
    let signature = format!("{shown:?} {:?} {} {fits}", shop.mode, shop.menu_cursor);
    if draw.drawn.as_ref() == Some(&signature) {
        return;
    }
    if let Some(root) = draw.root.take() {
        c.entity(root).despawn();
    }
    draw.drawn = Some(signature);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Teal;
    let rows_at_once = shop.rows(shops_data).max(1).min(fits);
    let cursor = shown.cursor;
    let top = super::list_window::window_top(cursor.unwrap_or(0), rows_at_once, shown.rows.len());
    // The id behind a row, for its picture.
    let selling = !shown.tabs.is_empty();
    let sell_list = shop.sell_items(state, shop.pocket);
    let ids: Vec<Option<u16>> = if selling { sell_list.iter().map(|&(id, _)| Some(id)).collect() } else { shop.stock.iter().map(|&id| Some(id)).chain(std::iter::once(None)).collect() };
    let lb_rb: Vec<&str> = shown.prompts.last().map(|p| p.0.split(' ').collect()).unwrap_or_default();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Coin, "POKé MART", |r| {
                if selling {
                    let (l, rr) = if lb_rb.len() == 2 { (lb_rb[0], lb_rb[1]) } else { ("Q", "E") };
                    let names: Vec<&str> = shown.tabs.iter().map(String::as_str).collect();
                    parts::tabs(r, &kit, accent, &names, shop.pocket, l, rr);
                }
                parts::info_chip(r, &kit, Icon::Coin, &shown.money, None);
            });
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                // The list.
                body.spawn(Node { width: px(t::CARD_W), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), ..default() }).with_children(|col| {
                    if shown.rows.is_empty() {
                        col.spawn(kit.text(t::BODY, "There are no items.", t::INK_SOFT));
                    }
                    let end = (top + rows_at_once).min(shown.rows.len());
                    if top > 0 {
                        col.spawn(kit.text(t::BODY_SMALL, format!("{top} more above"), t::INK_SOFT));
                    }
                    for i in top..end {
                        let (name, right) = &shown.rows[i];
                        let icon = ids.get(i).copied().flatten().map_or(Icon::Exit, |id| icon_for(data, id));
                        let own = server.as_deref().zip(ids.get(i).copied().flatten()).and_then(|(s, id)| super::bag_draw::item_image(s, balls, data, id));
                        parts::list_row_item_with(col, &kit, icon, own, name, right, cursor == Some(i), accent, t::CARD_W, (Button, Hit::Row(i)));
                    }
                    if end < shown.rows.len() {
                        col.spawn(kit.text(t::BODY_SMALL, format!("{} more below", shown.rows.len() - end), t::INK_SOFT));
                    }
                });
                // The right: the highlighted item, or the clerk and the three choices.
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        if shown.mode == "menu" || (shown.mode == "message" && cursor.is_none() && shown.highlighted.is_none()) {
                            p.spawn(Node { flex_grow: 1., ..default() }).with_child(kit.text(t::DETAIL_NAME, shown.line.clone(), t::INK));
                            p.spawn(parts::choice_node(shops::MENU_SHAPE)).with_children(|r| {
                                for (i, label) in shown.buttons.iter().enumerate() {
                                    parts::panel_button_with(r, &kit, label, shop.menu_cursor == i && shown.mode == "menu", accent, (Button, Hit::Button(i)));
                                }
                            });
                            return;
                        }
                        let picture = match (cursor, selling) {
                            (Some(i), _) => ids.get(i).copied().flatten().map_or(Icon::Exit, |id| icon_for(data, id)),
                            _ => Icon::Item,
                        };
                        p.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                            let own = server.as_deref().zip(cursor.and_then(|i| ids.get(i).copied().flatten())).and_then(|(s, id)| super::bag_draw::item_image(s, balls, data, id));
                            parts::big_disc(top, &kit, Some(Portrait::Item(own.unwrap_or_else(|| kit.icons.get(picture)))));
                            top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), flex_grow: 1., ..default() }).with_children(|n| {
                                let title = shown.highlighted.clone().unwrap_or_else(|| shops_data.say("gFameCheckerText_Cancel", &[]));
                                match &shown.machine {
                                    // FireRed's TM box: the number, then the move.
                                    Some((number, name)) => {
                                        n.spawn(kit.text(t::DETAIL_NAME, name.clone(), t::INK));
                                        n.spawn(kit.text(t::DETAIL_NUMBER, format!("{title}  {number}"), t::INK_SOFT));
                                    }
                                    None => {
                                        n.spawn(kit.text(t::DETAIL_NAME, title, t::INK));
                                    }
                                }
                                if let Some(i) = cursor.filter(|_| shown.highlighted.is_some()) {
                                    n.spawn(kit.text(t::DETAIL_NUMBER, shown.rows[i].1.clone(), t::INK_SOFT));
                                }
                                if let Some(bag) = &shown.in_bag {
                                    n.spawn(kit.text(t::DETAIL_NUMBER, bag.clone(), t::INK));
                                }
                            });
                        });
                        p.spawn(Node { flex_grow: 1., ..default() }).with_child(kit.text(t::BODY, shown.description.clone(), t::INK));
                    },
                );
            });
            // How many, the questions and the clerk's lines, in the middle of the screen.
            if let Some(question) = shown.dialog.clone().filter(|_| shown.mode != "menu") {
                // A clerk's line that waits for the button (not a choice) shows it in the box's corner.
                let cue = matches!(shop.mode, Mode::Message(..)).then(|| shown.prompts.first().map(|(g, _)| g.as_str())).flatten();
                // The screen dims behind the question, so no line the player is reading shows through it.
                parts::dim(root);
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                    .with_children(|q| match &shop.mode {
                        Mode::BuyCount { n, .. } | Mode::SellCount { n, .. } => count_dialog(q, &kit, &question, *n, shown.quantity.as_deref().unwrap_or(""), shown.in_bag.as_deref()),
                        Mode::BuyConfirm { yes, .. } | Mode::SellConfirm { yes, .. } => parts::dialog(q, &kit, &question, *yes, None, accent),
                        _ => parts::question_box(q, &kit, &question, t::DIALOG_W, cue),
                    });
            }
            let help = match shown.mode.as_str() {
                "menu" => "Choose what you would like to do.",
                "buy" => "Choose an item to buy.",
                "sell" if shown.rows.is_empty() => "There is nothing in this pocket.",
                "sell" => "Choose an item to sell.",
                _ => "",
            };
            parts::help_line(root, &kit, if help.is_empty() { shown.highlighted.as_deref().map_or("", |_| "The clerk is waiting.") } else { help });
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    draw.root = Some(root);
    draw.shown = shown;
}

/// The quantity box's own line: the amount with what it comes to, and how many the bag already holds (FireRed's "IN BAG" window beside the
/// quantity box), so the player sees it while choosing an amount.
pub(super) fn count_line(line: &str, in_bag: Option<&str>) -> String {
    match in_bag {
        Some(bag) => format!("{line}      {bag}"),
        None => line.to_string(),
    }
}

/// FireRed's quantity box: the question, the amount with what it comes to and "IN BAG xx", in a centred panel.
fn count_dialog(q: &mut ChildSpawnerCommands, kit: &Kit, question: &str, _n: u16, line: &str, in_bag: Option<&str>) {
    parts::panel(
        q,
        Node { width: px(t::DIALOG_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
        |d| {
            d.spawn(kit.text(t::BODY, question, t::INK));
            d.spawn(Node { justify_content: JustifyContent::Center, ..default() }).with_child(kit.text(t::DETAIL_NUMBER, count_line(line, in_bag), t::INK));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::count_line;
    use firered_native_prototype::shops::Shops;

    /// The amount popup says how many the bag already holds, beside the amount and its price (the owner, 12-05; FireRed's "IN BAG" window
    /// beside the quantity box), from the game's own line.
    #[test]
    fn the_amount_popup_says_how_many_are_in_the_bag() {
        let shops = Shops::load(&firered_native_prototype::game_data("shops.json")).unwrap();
        let bag = shops.say("gText_InBagVar1", &["5"]);
        assert!(bag.contains("IN BAG") && bag.contains('5'), "{bag}");
        let popup = count_line("×01   \u{E000}200", Some(&bag));
        assert!(popup.contains("×01") && popup.contains(&bag), "{popup}");
        assert_eq!(count_line("×01", None), "×01");
    }
}
