//! The shops (0.10.0 S-6, BL-2964 E3, E-3, E-4): FireRed's marts, prices and words, and the shop's rules, from the
//! decompilation by `tools/import_shops.py` (data/shops.json) and the items' prices in core.json. Nothing here is typed
//! in by hand: every mart's list, every price, every line the clerk says and every limit is the source's (src/shop.c,
//! src/item_menu.c, src/menu_helpers.c, data/maps/*/scripts.inc), and one rule serves every mart of the game: the shop
//! opens on whatever list the script's `pokemart` command names.
//!
//! `Shop` is the whole transaction as a state machine without a window: BUY, SELL and SEE YA!, the list, how many, the
//! question, FireRed's lines, the money and the bag. The screens (shop_screen.rs, shop_draw.rs) turn keys into
//! `Press`es and draw what `Shop` holds.
use crate::core::{Data, State};
use crate::list_move::{Shape, Wrap, YES_NO, answer};
use serde::Deserialize;
use std::collections::BTreeMap;

/// One mart: where its script is (the map's folder in the decompilation) and its items in FireRed's order.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Mart {
    pub map: String,
    pub items: Vec<String>,
}

/// FireRed's numbers for the shop, read from the source by the importer.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Limits {
    /// Most of an item bought or sold at once (shop.c: maxQuantity 99; item_menu.c: data[2] 99).
    pub max_quantity: u16,
    /// The quantity box's big step (menu_helpers.c AdjustQuantityAccordingToDPadInput: 10).
    pub step: u16,
    /// A sale pays the price divided by this (item_menu.c: ItemId_GetPrice / 2 * quantity).
    pub sell_divisor: u32,
    /// Rows the buy list shows at once, and in a TM mart (shop.c BuyMenuBuildListMenuTemplate: 6, 5).
    pub list_rows: usize,
    pub tm_list_rows: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Shops {
    /// Every mart the scripts use, by the label of its item list.
    pub marts: BTreeMap<String, Mart>,
    /// The words of strings.c the shop says, by label.
    pub words: BTreeMap<String, String>,
    /// The clerk's greeting and goodbye as the source writes them (Text_MayIHelpYou, Text_PleaseComeAgain).
    pub greeting: String,
    pub goodbye: String,
    pub limits: Limits,
    /// The move of each machine in FireRed's order (party_menu.c sTMHMMoves: TM01 to TM50, HM01 to HM08), the item that
    /// machines are numbered from (shop.c: item - ITEM_DEVON_SCOPE) and the item the table starts at (ITEM_TM01).
    pub tm_moves: Vec<String>,
    pub tm_origin: String,
    pub tm_first: String,
}

impl Shops {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = crate::made(&std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?);
        let mut shops: Self = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        crate::own_scenes::merge_marts(&mut shops);
        Ok(shops)
    }
    /// A word of strings.c by its label; the label itself when the import does not hold it (the tests check that every
    /// one the shop says is there).
    pub fn word<'a>(&'a self, label: &'a str) -> &'a str {
        self.words.get(label).map_or(label, String::as_str)
    }
    /// A word with its placeholders filled in ({STR_VAR_1} to {STR_VAR_3} from `vars`) and its control codes made
    /// plain: see `plain`.
    pub fn say(&self, label: &str, vars: &[&str]) -> String {
        plain(self.word(label), vars)
    }
    /// The mart whose list is at this script address (the `pokemart` command's operand): the label of its list, found
    /// through the script archive's own labels.
    pub fn mart_at(&self, field: &crate::field::Data, address: u32) -> Option<&str> {
        self.marts.keys().map(String::as_str).find(|label| field.labels.get(*label) == Some(&address))
    }
    /// shop.c LoadTmHmNameInMart: a machine's number as the box writes it ("No.39") and its move's name ("ROCK TOMB");
    /// None for anything that is not a TM or an HM.
    pub fn machine(&self, data: &Data, item: u16) -> Option<(String, String)> {
        if data.pocket(item) != Some(3) {
            return None;
        }
        let first = data.id(&self.tm_first).ok()?;
        let origin = data.id(&self.tm_origin).ok()?;
        let move_id = data.id(self.tm_moves.get(usize::from(item.checked_sub(first)?))?).ok()?;
        let number = format!("{:02}", item.checked_sub(origin)?);
        Some((self.say("gText_NumberClear01", &[]) + &number, data.text.move_names.get(&move_id.to_string())?.clone()))
    }
    /// A mart's items as item numbers. An item the game does not know is an error naming it.
    pub fn stock(&self, label: &str, data: &Data) -> Result<Vec<u16>, String> {
        let mart = self.marts.get(label).ok_or_else(|| format!("No mart {label}"))?;
        mart.items.iter().map(|name| data.id(name)).collect()
    }
}

/// A source text made plain: the placeholders filled, the line breaks real, FireRed's closing "$" and the codes that
/// only pace the text (a wait for a press, the small font) dropped.
pub fn plain(text: &str, vars: &[&str]) -> String {
    let mut out = text.to_string();
    for (i, v) in vars.iter().enumerate() {
        out = out.replace(&format!("{{STR_VAR_{}}}", i + 1), v);
    }
    for code in ["{PAUSE_UNTIL_PRESS}", "{FONT_SMALL}", "{FONT_NORMAL}"] {
        out = out.replace(code, "");
    }
    out.replace("{NO}", "No.").replace("{CLEAR 0x01}", "").replace("\\n", "\n").replace("\\p", "\n").replace("\\l", "\n").trim_end_matches('$').to_string()
}

/// An item's name as FireRed writes it.
pub fn item_name(data: &Data, id: u16) -> String {
    data.items.get(&id).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("?").to_string()
}

/// ItemId_GetPrice: what the item costs; 0 for an item no shop sells or buys.
pub fn price(data: &Data, id: u16) -> u32 {
    data.items.get(&id).and_then(|i| i.fields.get("price")).and_then(|v| v.as_u64()).unwrap_or(0) as u32
}

/// What a clerk pays for one of an item (item_menu.c: the price divided by two, rounded down).
pub fn sell_price(data: &Data, shops: &Shops, id: u16) -> u32 {
    price(data, id) / shops.limits.sell_divisor.max(1)
}

/// How many of an item the bag holds (item.c BagGetQuantityByItemId: the first stack).
pub fn in_bag(data: &Data, state: &State, id: u16) -> u16 {
    data.pocket(id).and_then(|p| state.bag.pockets[p].iter().find(|s| s.item == id)).map_or(0, |s| s.quantity)
}

/// GetMartTypeFromItemList: a list with any TM or HM in it is a TM mart (a shorter list, the machine's number).
pub fn is_tm_mart(data: &Data, stock: &[u16]) -> bool {
    stock.iter().any(|&id| data.pocket(id) == Some(3))
}

/// The most of an item a player can ask to buy (shop.c Task_BuyHowManyDialogueInit): what the money pays for, to 99.
pub fn max_buy(shops: &Shops, money: u32, price: u32) -> u16 {
    if price == 0 {
        return 0;
    }
    (money / price).min(u32::from(shops.limits.max_quantity)) as u16
}

/// menu_helpers.c AdjustQuantityAccordingToDPadInput: up and down by one (up past the most wraps to 1, down past 1
/// wraps to the most), right and left by ten (stopping at the most and at 1). The new quantity.
pub fn adjust_quantity(shops: &Shops, n: u16, max: u16, press: Press) -> u16 {
    let step = shops.limits.step.max(1);
    let max = max.max(1);
    match press {
        Press::Up => if n + 1 > max { 1 } else { n + 1 },
        Press::Down => if n <= 1 { max } else { n - 1 },
        Press::Right => (n + step).min(max),
        Press::Left => if n <= step { 1 } else { n - step },
        _ => n,
    }
}

/// Why a purchase did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    /// The money does not pay for it (the list refuses before this; the rule checks anyway).
    NoMoney,
    /// AddBagItem refused: the pocket is full, or the stack would pass 999.
    NoRoom,
}

/// shop.c BuyMenuTryMakePurchase and BuyMenuSubtractMoney: the item goes into the bag, and only then does the money
/// leave. Nothing changes when the bag refuses.
pub fn buy(data: &Data, state: &mut State, item: u16, n: u16) -> Result<u32, BuyError> {
    buy_counted(data, state, item, n).map(|(total, _)| total)
}

/// The PREMIER BALLS a purchase throws in (BL-3276): under the FREE PREMIER BALL rule (Modern's; FireRed's shop.c adds only what
/// was bought), one for every ten POKé BALLS bought in one purchase.
pub fn throw_in(data: &Data, state: &State, item: u16, n: u16) -> u16 {
    if state.rules().premier_ball_bonus() && data.ids.get("ITEM_POKE_BALL") == Some(&item) { n / 10 } else { 0 }
}

/// `buy`, and how many PREMIER BALLS were thrown in with it (none when the bag has no room for them: the purchase stands).
pub fn buy_counted(data: &Data, state: &mut State, item: u16, n: u16) -> Result<(u32, u16), BuyError> {
    let total = price(data, item).saturating_mul(u32::from(n));
    if n == 0 || state.money < total {
        return Err(BuyError::NoMoney);
    }
    let State { bag, events, .. } = &mut *state;
    if !bag.add(data, events, item, n) {
        return Err(BuyError::NoRoom);
    }
    state.remove_money(total);
    let extra = throw_in(data, state, item, n);
    let mut given = 0;
    if let (true, Some(&premier)) = (extra > 0, data.ids.get("ITEM_PREMIER_BALL")) {
        let State { bag, events, .. } = &mut *state;
        if bag.add(data, events, premier, extra) {
            given = extra;
        }
    }
    Ok((total, given))
}

/// The clerk's line for the free PREMIER BALL (today's games').
pub const THROW_IN_LINE: &str = "I'll throw in a PREMIER BALL, too.";

/// Why a sale did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SellError {
    /// A price of 0: the clerk cannot buy it (key items, HMs).
    CantBuy,
    /// The bag does not hold that many.
    NotEnough,
}

/// item_menu.c Task_FinalizeSaleToShop: the items leave the bag and the money comes in (to the cap, money.c).
pub fn sell(data: &Data, shops: &Shops, state: &mut State, item: u16, n: u16) -> Result<u32, SellError> {
    let each = sell_price(data, shops, item);
    if price(data, item) == 0 {
        return Err(SellError::CantBuy);
    }
    if n == 0 || !state.bag.remove(data, item, n) {
        return Err(SellError::NotEnough);
    }
    let pay = each.saturating_mul(u32::from(n));
    state.add_money(pay);
    Ok(pay)
}

/// E-4 (the newer rule over O-13): the one safety net that stays when the shop works. A player with no POKé BALLS and
/// not the money for one is given five.
pub const NET_BALLS: u16 = 5;

/// The net is due: no POKé BALL in the bag and less money than one costs.
pub fn net_due(data: &Data, state: &State) -> bool {
    let Some(&ball) = data.ids.get("ITEM_POKE_BALL") else { return false };
    in_bag(data, state, ball) == 0 && state.money < price(data, ball)
}

/// Gives the net's balls; the clerk's lines, or the bag's refusal.
pub fn give_net(data: &Data, state: &mut State) -> String {
    let Some(&ball) = data.ids.get("ITEM_POKE_BALL") else { return String::new() };
    let State { bag, events, .. } = &mut *state;
    if bag.add(data, events, ball, NET_BALLS) {
        format!("You have no POKé BALLS?\nHere, take {NET_BALLS} to catch POKéMON with.")
    } else {
        "Your BAG has no room for POKé BALLS.".to_string()
    }
}

/// One press on the open shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    PrevTab,
    NextTab,
}

crate::directional_press!(Press);

/// BUY, SELL and EXIT are drawn side by side.
pub const MENU_SHAPE: Shape = Shape::Row;

impl Shop {
    /// The shape of what is on screen to choose from, when the shop is open.
    pub fn shape(&self) -> Option<Shape> {
        if !self.open {
            return None;
        }
        match self.mode {
            Mode::Menu => Some(MENU_SHAPE),
            Mode::BuyConfirm { .. } | Mode::SellConfirm { .. } => Some(YES_NO),
            Mode::Buy | Mode::Sell => Some(Shape::Column),
            _ => None,
        }
    }
}

/// Where a message goes when it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// The free PREMIER BALL's line follows (BL-3276).
    ThrowIn,
    Menu,
    Buy,
    Sell,
    Close,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Mode {
    /// BUY, SELL, SEE YA! (the highlighted one).
    #[default]
    Menu,
    Buy,
    /// "How many would you like?": the item, the quantity and the most.
    BuyCount { item: u16, n: u16, max: u16 },
    BuyConfirm { item: u16, n: u16, yes: bool },
    Sell,
    SellCount { item: u16, n: u16, max: u16 },
    SellConfirm { item: u16, n: u16, yes: bool },
    /// A line shown until A or B, and where it goes then.
    Message(String, Then),
}

/// The three entries of the shop menu (shop.c sShopMenuActions_BuySellQuit), by the words' labels.
pub const MENU: [&str; 3] = ["gText_ShopBuy", "gText_ShopSell", "gText_ShopQuit"];
/// The Bag's five pockets' names, by the words' labels.
pub const POCKETS: [&str; 5] = ["gText_Items", "gText_KeyItems", "gText_PokeBalls", "gText_TMCase", "gText_BerryPouch"];

#[derive(Clone, Debug, Default)]
pub struct Shop {
    pub open: bool,
    /// Closed this frame: the key that closed it must not also act on the field.
    pub just_closed: bool,
    pub mode: Mode,
    pub menu_cursor: usize,
    /// What this mart sells, in FireRed's order, and whether it is a TM mart.
    pub stock: Vec<u16>,
    pub tm: bool,
    pub buy_cursor: usize,
    pub pocket: usize,
    pub sell_cursors: [usize; 5],
    /// The clerk's line beside the menu.
    pub line: String,
    /// What this visit has bought and sold (items, for the quest log FireRed keeps).
    pub bought: u32,
    pub sold: u32,
    /// What the visit bought and sold, added up as shop.c RecordItemTransaction does, for the quest log (`quest_events`).
    pub visit: crate::quest_log_events::ShopVisit,
}

impl Shop {
    /// CreatePokemartMenu: the shop opens on this stock, the clerk's greeting beside the menu.
    pub fn open_with(&mut self, data: &Data, shops: &Shops, stock: Vec<u16>) {
        *self = Shop { open: true, tm: is_tm_mart(data, &stock), stock, line: plain(&shops.greeting, &[]), ..Shop::default() };
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
    /// RecordTransactionForQuestLog: the events of this visit (what was bought, what was sold) for the shop's door in map section `map_sec`, to tell the quest log.
    pub fn quest_events(&self, map_sec: u8) -> Vec<(u16, Vec<u16>)> {
        self.visit.events(map_sec)
    }
    /// The rows of the buy list: the stock and CANCEL.
    pub fn buy_len(&self) -> usize {
        self.stock.len() + 1
    }
    /// The highlighted item in the buy list (None on CANCEL).
    pub fn buy_item(&self) -> Option<u16> {
        self.stock.get(self.buy_cursor).copied()
    }
    /// A pocket's items as (item, quantity), in the bag's order.
    pub fn sell_items(&self, state: &State, pocket: usize) -> Vec<(u16, u16)> {
        state.bag.pockets.get(pocket).map(|slots| slots.iter().filter(|s| s.holds()).map(|s| (s.item, s.quantity)).collect()).unwrap_or_default()
    }
    pub fn sell_item(&self, state: &State) -> Option<(u16, u16)> {
        let list = self.sell_items(state, self.pocket);
        list.get(self.sell_cursors[self.pocket].min(list.len().saturating_sub(1))).copied()
    }
    /// How many rows the buy list shows at once.
    pub fn rows(&self, shops: &Shops) -> usize {
        if self.tm { shops.limits.tm_list_rows } else { shops.limits.list_rows }
    }
    fn close(&mut self) {
        self.open = false;
        self.just_closed = true;
        self.mode = Mode::Menu;
    }
    /// Leaving (SEE YA! or B on the menu): the net first when it is due, then the shop closes.
    fn leave(&mut self, data: &Data, state: &mut State) {
        if net_due(data, state) {
            let line = give_net(data, state);
            self.mode = Mode::Message(line, Then::Close);
        } else {
            self.close();
        }
    }
    fn again(&mut self, shops: &Shops) {
        self.line = shops.say("gText_AnythingElseICanHelp", &[]);
        self.mode = Mode::Menu;
    }
    /// Every machine in this mart has its number and its move's name.
    pub fn machines_ok(&self, shops: &Shops, data: &Data) -> bool {
        self.stock.iter().all(|&i| data.pocket(i) != Some(3) || shops.machine(data, i).is_some())
    }
    /// The line a mode asks (the how-many and the yes-no questions, and messages).
    pub fn question(&self, shops: &Shops, data: &Data) -> Option<String> {
        match &self.mode {
            Mode::BuyCount { item, .. } => Some(shops.say("gText_Var1CertainlyHowMany", &[&item_name(data, *item)])),
            Mode::BuyConfirm { item, n, .. } => {
                let total = price(data, *item) * u32::from(*n);
                Some(shops.say("gText_Var1AndYouWantedVar2", &[&item_name(data, *item), &n.to_string(), &crate::thousands(total)]))
            }
            Mode::SellCount { item, .. } => Some(shops.say("gText_HowManyWouldYouLikeToSell", &[&item_name(data, *item)])),
            Mode::SellConfirm { item, n, .. } => {
                let pay = sell_price(data, shops, *item) * u32::from(*n);
                Some(shops.say("gText_ICanPayThisMuch_WouldThatBeOkay", &["", "", &crate::thousands(pay)]))
            }
            Mode::Message(line, _) => Some(line.clone()),
            _ => None,
        }
    }
    /// Applies one press.
    pub fn press(&mut self, press: Press, shops: &Shops, data: &Data, state: &mut State) {
        if !self.open {
            return;
        }
        let wrap = |c: usize, len: usize, back: bool| if len == 0 { 0 } else if back { (c + len - 1) % len } else { (c + 1) % len };
        match self.mode.clone() {
            Mode::Menu => match press {
                // BUY, SELL and EXIT are drawn side by side: left and right move them (BL-3244).
                Press::Up | Press::Down | Press::Left | Press::Right => {
                    if let Some(d) = press.dir() {
                        self.menu_cursor = MENU_SHAPE.step(self.menu_cursor, MENU.len(), d, Wrap::Stops);
                    }
                }
                Press::Confirm => match self.menu_cursor {
                    0 => {
                        self.buy_cursor = 0;
                        self.mode = Mode::Buy;
                    }
                    1 => self.mode = Mode::Sell,
                    _ => self.leave(data, state),
                },
                Press::Back => self.leave(data, state),
                _ => {}
            },
            Mode::Buy => match press {
                Press::Up => self.buy_cursor = wrap(self.buy_cursor, self.buy_len(), true),
                Press::Down => self.buy_cursor = wrap(self.buy_cursor, self.buy_len(), false),
                Press::Back => self.again(shops),
                Press::Confirm => match self.buy_item() {
                    None => self.again(shops),
                    Some(item) => {
                        let each = price(data, item);
                        if state.money < each {
                            self.mode = Mode::Message(shops.say("gText_YouDontHaveMoney", &[]), Then::Buy);
                        } else {
                            self.mode = Mode::BuyCount { item, n: 1, max: max_buy(shops, state.money, each) };
                        }
                    }
                },
                _ => {}
            },
            Mode::BuyCount { item, n, max } => match press {
                Press::Up | Press::Down | Press::Left | Press::Right => self.mode = Mode::BuyCount { item, n: adjust_quantity(shops, n, max, press), max },
                Press::Confirm => self.mode = Mode::BuyConfirm { item, n, yes: true },
                Press::Back => self.mode = Mode::Buy,
                _ => {}
            },
            Mode::BuyConfirm { item, n, yes } => match press {
                Press::Up | Press::Down | Press::Left | Press::Right => self.mode = Mode::BuyConfirm { item, n, yes: press.dir().map_or(yes, |d| answer(yes, d)) },
                Press::Confirm if yes => {
                    self.mode = match buy_counted(data, state, item, n) {
                        Ok((_, given)) => {
                            self.bought += u32::from(n);
                            self.visit.record(item, n, crate::quest_log_events::BOUGHT, price(data, item));
                            // shop.c 999: the clerk's thanks, when the money has changed hands.
                            crate::sound::ask("shop");
                            Mode::Message(shops.say("gText_HereYouGoThankYou", &[]), if given > 0 { Then::ThrowIn } else { Then::Buy })
                        }
                        Err(BuyError::NoRoom) => {
                            Mode::Message(shops.say("gText_NoMoreRoomForThis", &[]), Then::Buy)
                        }
                        Err(BuyError::NoMoney) => {
                            Mode::Message(shops.say("gText_YouDontHaveMoney", &[]), Then::Buy)
                        }
                    };
                }
                Press::Confirm | Press::Back => self.mode = Mode::Buy,
                _ => {}
            },
            Mode::Sell => {
                let list = self.sell_items(state, self.pocket);
                let p = self.pocket;
                match press {
                    Press::Up => self.sell_cursors[p] = wrap(self.sell_cursors[p].min(list.len().saturating_sub(1)), list.len(), true),
                    Press::Down => self.sell_cursors[p] = wrap(self.sell_cursors[p].min(list.len().saturating_sub(1)), list.len(), false),
                    Press::Left | Press::PrevTab => self.pocket = (p + POCKETS.len() - 1) % POCKETS.len(),
                    Press::Right | Press::NextTab => self.pocket = (p + 1) % POCKETS.len(),
                    Press::Back => self.again(shops),
                    Press::Confirm => {
                        let Some((item, have)) = self.sell_item(state) else { return };
                        if price(data, item) == 0 {
                            self.mode = Mode::Message(shops.say("gText_OhNoICantBuyThat", &[&item_name(data, item)]), Then::Sell);
                        } else if have == 1 {
                            self.mode = Mode::SellConfirm { item, n: 1, yes: true };
                        } else {
                            self.mode = Mode::SellCount { item, n: 1, max: have.min(shops.limits.max_quantity) };
                        }
                    }
                }
            }
            Mode::SellCount { item, n, max } => match press {
                Press::Up | Press::Down | Press::Left | Press::Right => self.mode = Mode::SellCount { item, n: adjust_quantity(shops, n, max, press), max },
                Press::Confirm => self.mode = Mode::SellConfirm { item, n, yes: true },
                Press::Back => self.mode = Mode::Sell,
                _ => {}
            },
            Mode::SellConfirm { item, n, yes } => match press {
                Press::Up | Press::Down | Press::Left | Press::Right => self.mode = Mode::SellConfirm { item, n, yes: press.dir().map_or(yes, |d| answer(yes, d)) },
                Press::Confirm if yes => {
                    self.mode = match sell(data, shops, state, item, n) {
                        Ok(pay) => {
                            self.sold += u32::from(n);
                            self.visit.record(item, n, crate::quest_log_events::SOLD, price(data, item));
                            // item_menu.c 1931: the same sound for a sale.
                            crate::sound::ask("shop");
                            Mode::Message(shops.say("gText_TurnedOverItemsWorthYen", &[&item_name(data, item), "", &crate::thousands(pay)]), Then::Sell)
                        }
                        Err(SellError::CantBuy) => {
                            Mode::Message(shops.say("gText_OhNoICantBuyThat", &[&item_name(data, item)]), Then::Sell)
                        }
                        Err(SellError::NotEnough) => Mode::Sell,
                    };
                    // The list may have shrunk: keep the cursor on an item.
                    let len = self.sell_items(state, self.pocket).len();
                    let p = self.pocket;
                    self.sell_cursors[p] = self.sell_cursors[p].min(len.saturating_sub(1));
                }
                Press::Confirm | Press::Back => self.mode = Mode::Sell,
                _ => {}
            },
            Mode::Message(_, then) => {
                if matches!(press, Press::Confirm | Press::Back) {
                    match then {
                        Then::ThrowIn => self.mode = Mode::Message(THROW_IN_LINE.into(), Then::Buy),
                        Then::Menu => self.again(shops),
                        Then::Buy => self.mode = Mode::Buy,
                        Then::Sell => self.mode = Mode::Sell,
                        Then::Close => self.close(),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shops() -> Shops {
        Shops::load(&crate::game_data("shops.json")).unwrap()
    }
    fn state(data: &Data) -> State {
        State::new(data, 1, 0)
    }
    fn open(shops: &Shops, data: &Data, label: &str) -> Shop {
        let mut shop = Shop::default();
        shop.open_with(data, shops, shops.stock(label, data).unwrap());
        shop
    }
    fn keys(shop: &mut Shop, shops: &Shops, data: &Data, st: &mut State, presses: &[Press]) {
        for p in presses {
            shop.press(*p, shops, data, st);
        }
    }
    fn say(shop: &Shop, shops: &Shops, data: &Data) -> String {
        shop.question(shops, data).unwrap_or_default()
    }
    use Press::*;

    /// Every mart the scripts use has a list, every listed item is one the game knows with a price, no list repeats an
    /// item, and every list is where the script archive says it is, with the same items in the same order.
    #[test]
    fn every_mart_has_a_list_and_every_listed_item_a_price() {
        let (shops, data, field) = (shops(), Data::source(), crate::field::Data::source());
        assert!(shops.marts.len() >= 20, "{} marts", shops.marts.len());
        for label in ["ViridianCity_Mart_Items", "PewterCity_Mart_Items", "CeladonCity_DepartmentStore_2F_TMs", "TwoIsland_Items_ShopInitial"] {
            assert!(shops.marts.contains_key(label), "{label}");
        }
        let provenance: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("shops-provenance.json")).unwrap()).unwrap();
        assert_eq!(provenance["marts"].as_u64(), Some(shops.marts.keys().filter(|l| !l.starts_with("OwnScene_")).count() as u64), "the import's marts: the game's own are added after");
        let (mut absent, mut run) = (Vec::new(), 0);
        for (label, mart) in &shops.marts {
            assert!(!mart.items.is_empty(), "{label} has no list");
            let stock = shops.stock(label, &data).unwrap_or_else(|e| panic!("{label}: {e}"));
            let mut seen = std::collections::BTreeSet::new();
            for &item in &stock {
                assert!(price(&data, item) > 0, "{label}: {} has no price", item_name(&data, item));
                assert!(seen.insert(item), "{label} lists {} twice", item_name(&data, item));
                assert!(data.pocket(item).is_some(), "{label}: {} has no pocket", item_name(&data, item));
            }
            // The script's own bytes: .2byte item numbers up to ITEM_NONE, at the label the `pokemart` command names. A mart
            // whose whole map is outside the script archive has no clerk to run it yet (the game does not hold that map).
            let Some(&at) = field.labels.get(label) else {
                let prefix = format!("{}_", mart.map);
                assert!(!field.labels.keys().any(|k| k.starts_with(&prefix)), "{label}: its map's scripts are in the archive but not its list");
                absent.push(label.clone());
                continue;
            };
            let at = at as usize;
            let words: Vec<u16> = field.bytes[at..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take(stock.len() + 1).collect();
            assert_eq!(&words[..stock.len()], &stock[..], "{label}: the archive's list differs from the import");
            assert_eq!(words[stock.len()], 0, "{label}: the list does not end with ITEM_NONE");
            assert_eq!(shops.mart_at(&field, at as u32), Some(label.as_str()));
            run += 1;
        }
        assert!(run >= 2, "only {run} marts run");
        eprintln!("{run} marts have clerks in the archive; {absent:?} are on maps the game does not hold yet");
    }

    /// Every word the shop says is in the import, and FireRed's own lines come out as FireRed writes them.
    #[test]
    fn the_shop_says_firered_s_own_words() {
        let shops = shops();
        for label in [MENU.as_slice(), POCKETS.as_slice(), &["gText_Yes", "gText_No", "gFameCheckerText_Cancel", "gText_QuitShopping", "gText_AnythingElseICanHelp", "gText_YouDontHaveMoney", "gText_Var1CertainlyHowMany", "gText_InBagVar1", "gText_Var1AndYouWantedVar2", "gText_HereYouGoThankYou", "gText_NoMoreRoomForThis", "gText_TimesStrVar1", "gText_PokedollarVar1", "gText_OhNoICantBuyThat", "gText_HowManyWouldYouLikeToSell", "gText_ICanPayThisMuch_WouldThatBeOkay", "gText_TurnedOverItemsWorthYen"]].concat() {
            assert!(shops.words.contains_key(label), "{label}");
        }
        assert_eq!(MENU.map(|l| shops.say(l, &[])), ["BUY", "SELL", "SEE YA!"]);
        assert_eq!(shops.say("gText_YouDontHaveMoney", &[]), "You don't have enough money.");
        assert_eq!(shops.say("gText_Var1CertainlyHowMany", &["POTION"]), "POTION? Certainly.\nHow many would you like?");
        assert_eq!(shops.say("gText_Var1AndYouWantedVar2", &["POTION", "2", "600"]), "POTION, and you want 2.\nThat will be \u{e000}600. Okay?");
        assert_eq!(shops.say("gText_HereYouGoThankYou", &[]), "Here you are!\nThank you!");
        assert_eq!(shops.say("gText_NoMoreRoomForThis", &[]), "You have no more room for this\nitem.");
        assert_eq!(shops.say("gText_AnythingElseICanHelp", &[]), "Is there anything else I can do?");
        assert_eq!(shops.say("gText_OhNoICantBuyThat", &["TOWN MAP"]), "TOWN MAP? Oh, no.\nI can't buy that.");
        assert_eq!(shops.say("gText_ICanPayThisMuch_WouldThatBeOkay", &["", "", "150"]), "I can pay \u{e000}150.\nWould that be okay?");
        assert_eq!(shops.say("gText_TurnedOverItemsWorthYen", &["POTION", "", "150"]), "Turned over the POTION(S)\nworth \u{e000}150.");
        assert_eq!(plain(&shops.greeting, &[]), "Hi, there!\nMay I help you?");
        assert_eq!(plain(&shops.goodbye, &[]), "Please come again!");
    }

    /// Viridian's and Pewter's lists and prices are FireRed's (data/maps/ViridianCity_Mart, PewterCity_Mart; the items'
    /// prices in src/data/items.json).
    #[test]
    fn viridian_and_pewter_sell_what_firered_sells_at_firered_s_prices() {
        let (shops, data) = (shops(), Data::source());
        let names = |label: &str| shops.stock(label, &data).unwrap().iter().map(|&i| (item_name(&data, i), price(&data, i))).collect::<Vec<_>>();
        let s = |n: &str, p: u32| (n.to_string(), p);
        assert_eq!(names("ViridianCity_Mart_Items"), [s("POKé BALL", 200), s("POTION", 300), s("ANTIDOTE", 100), s("PARLYZ HEAL", 200)]);
        assert_eq!(
            names("PewterCity_Mart_Items"),
            [s("POKé BALL", 200), s("POTION", 300), s("ANTIDOTE", 100), s("PARLYZ HEAL", 200), s("AWAKENING", 250), s("BURN HEAL", 250), s("ESCAPE ROPE", 550), s("REPEL", 350)]
        );
    }

    #[test]
    fn the_quantity_box_is_firered_s() {
        let shops = shops();
        let a = |n, max, p| adjust_quantity(&shops, n, max, p);
        // Up past the most wraps to 1; down past 1 wraps to the most; ten steps stop at the ends.
        assert_eq!((a(1, 3, Up), a(3, 3, Up), a(1, 3, Down), a(2, 3, Down)), (2, 1, 3, 1));
        assert_eq!((a(1, 99, Right), a(95, 99, Right), a(99, 99, Right), a(15, 99, Left), a(10, 99, Left), a(3, 99, Left)), (11, 99, 99, 5, 1, 1));
        // One at most: nothing moves.
        assert_eq!((a(1, 1, Up), a(1, 1, Down), a(1, 1, Right), a(1, 1, Left)), (1, 1, 1, 1));
        assert_eq!(max_buy(&shops, 3000, 300), 10);
        assert_eq!(max_buy(&shops, 99_999, 100), 99, "never more than 99");
        assert_eq!(max_buy(&shops, 299, 300), 0);
    }

    fn bag_count(data: &Data, st: &State, name: &str) -> u16 {
        in_bag(data, st, data.ids[name])
    }

    /// BUY: the list (ending in CANCEL), how many, the total, the question, FireRed's line, the money paid and the items
    /// in the bag; then the list again, and SEE YA! closes.
    #[test]
    fn buying_follows_the_list_how_many_the_question_and_the_money() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.money = 3000;
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        assert_eq!(shop.line, "Hi, there!\nMay I help you?");
        assert!(shop.open && !shop.tm);
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Buy);
        // POTION is the second row. A asks how many (3000 buys ten); up twice makes three.
        keys(&mut shop, &shops, &data, &mut st, &[Down, Confirm]);
        let potion = data.ids["ITEM_POTION"];
        assert_eq!(shop.mode, Mode::BuyCount { item: potion, n: 1, max: 10 });
        assert_eq!(say(&shop, &shops, &data), "POTION? Certainly.\nHow many would you like?");
        keys(&mut shop, &shops, &data, &mut st, &[Up, Up, Confirm]);
        assert_eq!(shop.mode, Mode::BuyConfirm { item: potion, n: 3, yes: true });
        assert_eq!(say(&shop, &shops, &data), "POTION, and you want 3.\nThat will be \u{e000}900. Okay?");
        // NO goes back to the list and spends nothing.
        keys(&mut shop, &shops, &data, &mut st, &[Right, Confirm]);
        assert_eq!((shop.mode.clone(), st.money, bag_count(&data, &st, "ITEM_POTION")), (Mode::Buy, 3000, 0));
        // YES.
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Up, Up, Confirm, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "Here you are!\nThank you!");
        assert_eq!((st.money, bag_count(&data, &st, "ITEM_POTION")), (2100, 3));
        // shop.c 999: SE_SHOP once, when the purchase completed; the NO before it, and everything else here, were silent.
        assert_eq!(crate::sound::asked_here(), ["shop"]);
        // A reads the line and the list is back, the cursor where it was.
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!((shop.mode.clone(), shop.buy_cursor), (Mode::Buy, 1));
        // B leaves the list for the menu with FireRed's question; SEE YA! closes.
        keys(&mut shop, &shops, &data, &mut st, &[Back]);
        assert_eq!((shop.mode.clone(), shop.line.as_str()), (Mode::Menu, "Is there anything else I can do?"));
        keys(&mut shop, &shops, &data, &mut st, &[Right, Right, Confirm]);
        assert!(!shop.open && shop.just_closed && shop.blocks_field());
    }

    /// The last row is CANCEL ("Quit shopping.") and goes back to the menu; a price over the money says FireRed's line
    /// and spends nothing; the most a player can ask for is what the money pays for.
    #[test]
    fn cancel_no_money_and_the_most_the_money_pays_for() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.money = 250;
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Down, Confirm]);
        // POTION costs 300: not enough.
        assert_eq!(say(&shop, &shops, &data), "You don't have enough money.");
        // FireRed's shop.c plays nothing for a refusal: no refusal sound (and no purchase sound: nothing was paid).
        assert!(crate::sound::asked_here().is_empty());
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!((shop.mode.clone(), st.money), (Mode::Buy, 250));
        // ANTIDOTE (100) at 250: two at most; ten steps stop at two.
        keys(&mut shop, &shops, &data, &mut st, &[Down, Confirm]);
        assert_eq!(shop.mode, Mode::BuyCount { item: data.ids["ITEM_ANTIDOTE"], n: 1, max: 2 });
        keys(&mut shop, &shops, &data, &mut st, &[Right]);
        assert!(matches!(shop.mode, Mode::BuyCount { n: 2, .. }));
        keys(&mut shop, &shops, &data, &mut st, &[Back]);
        assert_eq!(shop.mode, Mode::Buy);
        // CANCEL is the row after the stock.
        shop.buy_cursor = shop.stock.len();
        assert!(shop.buy_item().is_none());
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Menu);
    }

    /// CH-8 withdrawn (FireRed's code decides): BuyMenuTryMakePurchase (pokefirered src/shop.c 978-993) adds what was
    /// bought (AddBagItem(tItemId, tItemCount)) and nothing else, and BuyMenuSubtractMoney (995-1002) takes the price
    /// of that alone. The PREMIER BALL bonus is Emerald's; FireRed's `gText_ThrowInPremierBall` (strings.c 232) is a
    /// Japanese line that no code uses. So ten POKe BALLS are ten POKe BALLS, at ten times the price.
    #[test]
    fn ten_poke_balls_are_ten_poke_balls_and_nothing_else() {
        let data = Data::source();
        let mut st = state(&data);
        st.rules = Some(crate::core::Rules::firered());
        st.money = 10_000;
        let (ball, premier) = (data.ids["ITEM_POKE_BALL"], data.ids["ITEM_PREMIER_BALL"]);
        let before: Vec<_> = st.bag.pockets.iter().map(|p| p.iter().filter(|s| s.item != 0).count()).collect();
        assert_eq!(buy(&data, &mut st, ball, 10), Ok(2000));
        assert_eq!((in_bag(&data, &st, ball), in_bag(&data, &st, premier), st.money), (10, 0, 8000));
        let after: Vec<_> = st.bag.pockets.iter().map(|p| p.iter().filter(|s| s.item != 0).count()).collect();
        assert_eq!(after.iter().sum::<usize>(), before.iter().sum::<usize>() + 1, "one stack more, no other item");
    }

    /// BL-3276, Modern's rule (the FREE PREMIER BALL row, on in Modern): ten POKé BALLS in one purchase throw in one PREMIER BALL,
    /// twenty two, nine none; the money is the POKé BALLS' alone; the clerk says so in her own line.
    #[test]
    fn modern_throws_in_a_premier_ball_for_every_ten_poke_balls() {
        let data = Data::source();
        let (ball, premier) = (data.ids["ITEM_POKE_BALL"], data.ids["ITEM_PREMIER_BALL"]);
        let mut st = state(&data);
        st.rules = Some(crate::core::Rules::modern());
        st.money = 100_000;
        assert_eq!(buy_counted(&data, &mut st, ball, 9), Ok((1800, 0)));
        assert_eq!(in_bag(&data, &st, premier), 0, "nine: none");
        assert_eq!(buy_counted(&data, &mut st, ball, 10), Ok((2000, 1)));
        assert_eq!((in_bag(&data, &st, ball), in_bag(&data, &st, premier), st.money), (19, 1, 96_200), "ten: one, paid for the ten alone");
        assert_eq!(buy_counted(&data, &mut st, ball, 25), Ok((5000, 2)));
        assert_eq!(in_bag(&data, &st, premier), 3);
        // Another item is not a POKé BALL.
        assert_eq!(throw_in(&data, &st, data.ids["ITEM_GREAT_BALL"], 10), 0);
        // The row off is FireRed's purchase.
        st.rules = Some(crate::core::Rules { premier_bonus: Some(false), ..crate::core::Rules::modern() });
        assert_eq!(buy_counted(&data, &mut st, ball, 10), Ok((2000, 0)));
        // At the counter: the thanks, then the clerk's line, then the list.
        let (shops, mut st) = (shops(), state(&data));
        st.rules = Some(crate::core::Rules::modern());
        st.money = 10_000;
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        shop.mode = Mode::BuyConfirm { item: ball, n: 10, yes: true };
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert!(matches!(&shop.mode, Mode::Message(line, Then::ThrowIn) if line == "Here you are!
Thank you!"), "{:?}", shop.mode);
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Message(THROW_IN_LINE.into(), Then::Buy));
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Buy);
    }

    /// A full pocket or a stack that would pass 999 refuses with FireRed's line, and nothing is paid.
    #[test]
    fn a_full_bag_refuses_and_nothing_is_paid() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.money = 100_000;
        // Fill every slot of the ITEMS pocket with other items.
        let filler = data.ids["ITEM_ESCAPE_ROPE"];
        for slot in st.bag.pockets[0].iter_mut() {
            *slot = crate::core::Slot { item: filler, quantity: 1 };
        }
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Down, Confirm, Confirm, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "You have no more room for this\nitem.");
        assert_eq!((st.money, bag_count(&data, &st, "ITEM_POTION")), (100_000, 0));
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Buy);
        // A stack of 990 and ten more passes 999 (FireRed looks at the one stack only).
        let mut st = state(&data);
        st.money = 100_000;
        let ball = data.ids["ITEM_POKE_BALL"];
        let State { bag, events, .. } = &mut st;
        assert!(bag.add(&data, events, ball, 990));
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Confirm, Right, Confirm, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "You have no more room for this\nitem.");
        assert_eq!((st.money, in_bag(&data, &st, ball)), (100_000, 990));
        // Nine more fit.
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Confirm]);
        assert!(matches!(shop.mode, Mode::BuyCount { .. }));
        let n = 9;
        assert_eq!(buy(&data, &mut st, ball, n), Ok(1800));
        assert_eq!(in_bag(&data, &st, ball), 999);
    }

    /// SELL: the bag's pockets as tabs, the price offered is half, one item asks no quantity, many ask how many (to 99),
    /// the question, FireRed's line, the money in and the items out; a key item is refused.
    #[test]
    fn selling_pays_half_and_asks_as_firered_does() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.money = 100;
        let potion = data.ids["ITEM_POTION"];
        let State { bag, events, .. } = &mut st;
        bag.add(&data, events, potion, 5);
        bag.add(&data, events, data.ids["ITEM_TOWN_MAP"], 1);
        bag.add(&data, events, data.ids["ITEM_ANTIDOTE"], 1);
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        keys(&mut shop, &shops, &data, &mut st, &[Right, Confirm]);
        assert_eq!(shop.mode, Mode::Sell);
        assert_eq!(shop.sell_items(&st, 0), [(potion, 5), (data.ids["ITEM_ANTIDOTE"], 1)]);
        assert_eq!(sell_price(&data, &shops, potion), 150);
        // Five POTIONs: how many, then the question with the pay.
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::SellCount { item: potion, n: 1, max: 5 });
        assert_eq!(say(&shop, &shops, &data), "POTION?\nHow many would you like to sell?");
        keys(&mut shop, &shops, &data, &mut st, &[Up, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "I can pay \u{e000}300.\nWould that be okay?");
        // NO keeps everything.
        keys(&mut shop, &shops, &data, &mut st, &[Right, Confirm]);
        assert_eq!((shop.mode.clone(), st.money, in_bag(&data, &st, potion)), (Mode::Sell, 100, 5));
        // YES.
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Up, Confirm, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "Turned over the POTION(S)\nworth \u{e000}300.");
        // item_menu.c 1931: SE_SHOP once, for the completed sale only.
        assert_eq!(crate::sound::asked_here(), ["shop"]);
        assert_eq!((st.money, in_bag(&data, &st, potion)), (400, 3));
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert_eq!(shop.mode, Mode::Sell);
        // The ANTIDOTE is one: no quantity, the question at once; selling it takes the slot out of the list.
        keys(&mut shop, &shops, &data, &mut st, &[Down, Confirm]);
        assert_eq!(shop.mode, Mode::SellConfirm { item: data.ids["ITEM_ANTIDOTE"], n: 1, yes: true });
        assert_eq!(say(&shop, &shops, &data), "I can pay \u{e000}50.\nWould that be okay?");
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Confirm]);
        assert_eq!((st.money, in_bag(&data, &st, data.ids["ITEM_ANTIDOTE"])), (450, 0));
        assert_eq!(shop.sell_items(&st, 0), [(potion, 3)]);
        // KEY ITEMS: the TOWN MAP is refused; B goes back to the menu with FireRed's question.
        keys(&mut shop, &shops, &data, &mut st, &[NextTab, Confirm]);
        assert_eq!(say(&shop, &shops, &data), "TOWN MAP? Oh, no.\nI can't buy that.");
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Back]);
        assert_eq!((shop.mode.clone(), st.money), (Mode::Menu, 450));
        assert_eq!(shop.line, "Is there anything else I can do?");
    }

    /// What a visit buys and sells reaches the quest log as FireRed adds it up (RecordItemTransaction): a bought record and a sold one, apart.
    #[test]
    fn a_visit_tells_the_quest_log_what_it_bought_and_sold() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.rules = Some(crate::core::Rules::firered());
        st.money = 5000;
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        assert!(shop.quest_events(3).is_empty(), "a visit that did nothing tells nothing");
        let first = shop.stock[0];
        keys(&mut shop, &shops, &data, &mut st, &[Confirm, Confirm, Confirm, Confirm]);
        assert_eq!(st.money, 5000 - price(&data, first), "one was bought");
        let events = shop.quest_events(3);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, crate::quest_log::ev::BOUGHT_ITEM);
        assert_eq!(events[0].1[..2], [first, 1]);
        assert_eq!(events[0].1[4] & 0xFF, 3, "the map section of the door");
    }

    /// Money stops at its cap, and a stack of more than 99 sells 99 at a time.
    #[test]
    fn selling_stops_at_the_money_cap_and_at_99() {
        let (shops, data) = (shops(), Data::source());
        let mut st = state(&data);
        st.money = 999_900;
        let potion = data.ids["ITEM_POTION"];
        let State { bag, events, .. } = &mut st;
        bag.add(&data, events, potion, 300);
        assert_eq!(sell(&data, &shops, &mut st, potion, 99), Ok(14_850));
        assert_eq!((st.money, in_bag(&data, &st, potion)), (999_999, 201));
        let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
        keys(&mut shop, &shops, &data, &mut st, &[Right, Confirm, Confirm]);
        assert_eq!(shop.mode, Mode::SellCount { item: potion, n: 1, max: 99 });
        assert_eq!(sell(&data, &shops, &mut st, potion, 202), Err(SellError::NotEnough));
        assert_eq!(sell(&data, &shops, &mut st, data.ids["ITEM_TOWN_MAP"], 1), Err(SellError::CantBuy));
    }

    /// A TM mart is the one whose list holds a TM (Celadon's second floor, the TMs), with fewer rows.
    #[test]
    fn tm_and_hm_boxes_are_firered_s() {
        let (shops, data) = (shops(), Data::source());
        // TM39 is ROCK TOMB; TM01 FOCUS PUNCH; HM01 CUT is numbered 51 (item - ITEM_DEVON_SCOPE).
        assert_eq!(shops.machine(&data, data.ids["ITEM_TM39"]), Some(("No.39".into(), "ROCK TOMB".into())));
        assert_eq!(shops.machine(&data, data.ids["ITEM_TM01"]), Some(("No.01".into(), "FOCUS PUNCH".into())));
        assert_eq!(shops.machine(&data, data.ids["ITEM_HM01"]), Some(("No.51".into(), "CUT".into())));
        assert_eq!(shops.machine(&data, data.ids["ITEM_POTION"]), None);
        assert_eq!(shops.say("gText_ThreeHyphens", &[]), "---");
        assert_eq!(shops.say("gText_SevenHyphens", &[]), "-------");
        for item in (data.ids["ITEM_TM01"]..=data.ids["ITEM_HM08"]).filter(|i| data.pocket(*i) == Some(3)) {
            assert!(shops.machine(&data, item).is_some(), "{}", item_name(&data, item));
        }
        for label in shops.marts.keys() {
            assert!(open(&shops, &data, label).machines_ok(&shops, &data), "{label}");
        }
    }

    #[test]
    fn a_tm_mart_is_known_by_its_list() {
        let (shops, data) = (shops(), Data::source());
        let tm = open(&shops, &data, "CeladonCity_DepartmentStore_2F_TMs");
        let regular = open(&shops, &data, "PewterCity_Mart_Items");
        assert!(tm.tm && !regular.tm);
        assert_eq!((tm.rows(&shops), regular.rows(&shops)), (5, 6));
    }

    fn drop_balls(data: &Data, st: &mut State) {
        let ball = data.ids["ITEM_POKE_BALL"];
        for slot in st.bag.pockets[2].iter_mut().filter(|s| s.item == ball) {
            *slot = crate::core::Slot::default();
        }
    }

    /// E-4: a player with no POKé BALLS and not the money for one is given five on the way out; with the money, or with
    /// a ball, nothing. The newer rule: the free top-up to 10 is gone.
    #[test]
    fn the_five_ball_net_is_for_none_and_no_money_only() {
        let (shops, data) = (shops(), Data::source());
        let ball = data.ids["ITEM_POKE_BALL"];
        let leave = |st: &mut State| {
            let mut shop = open(&shops, &data, "ViridianCity_Mart_Items");
            keys(&mut shop, &shops, &data, st, &[Back]);
            shop
        };
        // None and 199 (a ball costs 200): five.
        let mut st = state(&data);
        drop_balls(&data, &mut st);
        st.money = 199;
        assert!(net_due(&data, &st));
        let mut shop = leave(&mut st);
        assert!(shop.open, "the clerk speaks first");
        assert_eq!(say(&shop, &shops, &data), "You have no POKé BALLS?\nHere, take 5 to catch POKéMON with.");
        assert_eq!(in_bag(&data, &st, ball), 5);
        keys(&mut shop, &shops, &data, &mut st, &[Confirm]);
        assert!(!shop.open);
        // None but the money for one: nothing is given.
        let mut st = state(&data);
        drop_balls(&data, &mut st);
        st.money = 200;
        assert!(!net_due(&data, &st));
        let shop = leave(&mut st);
        assert!(!shop.open);
        assert_eq!(in_bag(&data, &st, ball), 0);
        // A ball and no money: nothing is given, and a visit never tops up to 10.
        let mut st = state(&data);
        drop_balls(&data, &mut st);
        let State { bag, events, .. } = &mut st;
        bag.add(&data, events, ball, 1);
        st.money = 0;
        let shop = leave(&mut st);
        assert!(!shop.open);
        assert_eq!(in_bag(&data, &st, ball), 1);
    }

    /// The clerks' free balls end in a Story game: no mart rule gives balls for nothing, and a visit that buys and sells
    /// gives none either; only the net does, once.
    #[test]
    fn a_visit_never_tops_the_balls_up() {
        let (shops, data) = (shops(), Data::source());
        let ball = data.ids["ITEM_POKE_BALL"];
        let mut st = state(&data);
        st.money = 5000;
        let State { bag, events, .. } = &mut st;
        bag.add(&data, events, ball, 3);
        for label in shops.marts.keys() {
            let mut shop = open(&shops, &data, label);
            keys(&mut shop, &shops, &data, &mut st, &[Right, Right, Confirm]);
            assert!(!shop.open, "{label}");
            assert_eq!(in_bag(&data, &st, ball), 3, "{label}");
        }
    }
}
