//! The BAG (menu look step L4, BL-2979; designs BL-2961 section 5 mock-up 3, BL-2871 5.2; decision D-61).
//! FireRed's three pockets as tabs (ITEMS, KEY ITEMS, POKé BALLS); a list with counts; the highlighted item
//! on a big disc with FireRed's description; USE, TOSS, CANCEL. TOSS is FireRed's flow (item_menu.c): how
//! many, "Throw away N of this item?", "Threw away N ITEM(s)."; Key Items have no TOSS. GIVE (0.16.0, held items): the
//! item goes to a Pokémon to hold (item_flow.rs `begin_give`); and opened from a card's ITEM menu the BAG only picks (`give`). USE (D-98): an item FireRed itself refuses in the field gets FireRed's own
//! line (Oak's); an item FireRed lets you use does it (medicine, Repels, flutes, the POWDER JAR, stones, TMs).
//! No item is used up by USE alone. LB and RB (Q and E), or left and right, change the pocket (D-97).
//! Opened from the start menu's BAG; the world stands still while it is open. Drawn by bag_draw.rs.
use super::persistence;
use bevy::prelude::*;
use firered_native_prototype::core::Data;
use firered_native_prototype::list_move::{Shape, Wrap, YES_NO, answer};

/// The pockets shown, in FireRed's order (TM Case and Berry Pouch are their own screens later, E-11).
pub(super) const POCKETS: [&str; 3] = ["ITEMS", "KEY ITEMS", "POKé BALLS"];

/// The title of a pocket's screen: the three pockets by name, and the TM CASE (3) and the BERRY POUCH (4), the key items
/// that open their own list (item.c: the first TM or berry puts the case or the pouch among the key items).
pub(super) fn pocket_title(pocket: usize) -> &'static str {
    match pocket {
        3 => "TM CASE",
        4 => "BERRY POUCH",
        p => POCKETS[p],
    }
}

/// A pouch's list (the TM CASE or the BERRY POUCH) is shown, not one of the three pockets.
pub(super) fn in_pouch(pocket: usize) -> bool {
    pocket >= POCKETS.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Use,
    /// GIVE: the item is held by a Pokemon (item_menu.c ITEMMENUACTION_GIVE).
    Give,
    Toss,
    Cancel,
    /// The TM CASE's own word for leaving the context menu (gOtherText_Exit).
    Exit,
    /// A key item's REGISTER and DESELECT (item_menu.c ITEMMENUACTION_REGISTER, _DESELECT): the item goes to or off SELECT.
    Register,
    Deselect,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Use => "USE",
            Action::Give => "GIVE",
            Action::Toss => "TOSS",
            Action::Cancel => "CANCEL",
            Action::Exit => "EXIT",
            Action::Register => "REGISTER",
            Action::Deselect => "DESELECT",
        }
    }
}

/// REGISTER with SELECT full (D-565's four slots; FireRed has one, so the line is the game's own). It names SELECT as the device in use
/// names it (`ride_field::select_name`, BUG-5cc668d8): View or Create on a controller, N on the keyboard.
pub(super) fn select_full(select: &str) -> String {
    format!("{select} already holds four items.\nDESELECT one first.")
}

/// The actions for an item in a pocket: Key Items cannot be tossed (D-61); they are used, registered and left (item_menu.c, the key
/// items' context menu: USE, REGISTER, CANCEL).
pub(super) fn actions(pocket: usize) -> Vec<Action> {
    match pocket {
        1 => vec![Action::Use, Action::Register, Action::Cancel],
        // The TM CASE's context menu: USE, GIVE and EXIT (tm_case.c sMenuActions).
        3 => vec![Action::Use, Action::Give, Action::Exit],
        // POKé BALLS: GIVE, TOSS, CANCEL (item_menu.c sContextMenuItems_BallsPocket): no USE.
        2 => vec![Action::Give, Action::Toss, Action::Cancel],
        // ITEMS and the BERRY POUCH: USE, GIVE, TOSS, CANCEL (sContextMenuItems_ItemsPocket, _BerryPouch).
        _ => vec![Action::Use, Action::Give, Action::Toss, Action::Cancel],
    }
}

/// Where TOSS stands in a pocket's actions (the menu comes back on it).
fn toss_at(pocket: usize) -> usize {
    actions(pocket).iter().position(|a| *a == Action::Toss).unwrap_or(1)
}

/// Actions, with DESELECT in REGISTER's place for the item that is on SELECT already.
pub(super) fn actions_for(pocket: usize, registered: bool) -> Vec<Action> {
    actions(pocket).into_iter().map(|a| if registered && a == Action::Register { Action::Deselect } else { a }).collect()
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(super) enum Mode {
    #[default]
    List,
    Actions(usize),
    /// "Toss out how many ITEM(s)?": the amount.
    TossCount(u16),
    /// "Throw away N of this item?": the amount and whether YES is highlighted.
    TossConfirm(u16, bool),
    /// A line shown until A or B.
    Message(String),
    /// A mail's card (FieldUseFunc_Mail, mail.c ReadMail), shown until A or B.
    Mail,
}

#[derive(Resource, Default)]
pub(super) struct BagScreen {
    pub open: bool,
    pub pocket: usize,
    /// The cursor in each pocket (FireRed keeps one per pocket).
    pub cursors: [usize; 5],
    pub mode: Mode,
    /// Closed this frame: the key that closed it must not also act on the field or the menu.
    pub just_closed: bool,
    /// An item is being used on the POKéMON screen (item_flow.rs): the BAG waits, not drawn, and comes back.
    pub hidden: bool,
    /// The highlighted item is the one on SELECT (set each frame by `controls`): its menu says DESELECT.
    pub registered_here: bool,
    /// Opened from a card's ITEM menu, GIVE (party_menu.c CursorCB_Give: the BAG in PARTY_GIVE mode): A on an item gives it to the
    /// Pokemon in this slot at once, no menu; B goes back to the card.
    pub give: Option<usize>,
    /// Opened from the boxes' ITEM menu, GIVE (the PC's MENU_TEXT_GIVE2 -> GoToBagMenu): A on an item gives it to the Pokémon at this
    /// place at once; B goes back to the boxes.
    pub pc_give: Option<firered_native_prototype::held_items::At>,
    /// SELECT's move: the place in the list the lifted item came from (it is carried up and down, A or SELECT puts it down, B puts it back).
    pub moving: Option<usize>,
    /// The TEACHY TV's demonstration bag is on screen (teachy_tv_bag.rs): its rows for each pocket, drawn in place of the player's own. The player's bag is never
    /// touched (nothing here takes the session's state), so no exit and no save can leave the demonstration items in it; the keys do nothing meanwhile.
    pub demo: Option<Vec<Vec<(u16, u16)>>>,
    /// The TM CASE demonstration's description window is shaded (tm_case.c SetDescriptionWindowShade).
    pub demo_shade: bool,
}

/// One press on the open screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Press {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    PrevTab,
    NextTab,
}

firered_native_prototype::directional_press!(Press);

/// USE, TOSS and CANCEL (and the toss question's YES / NO, `YES_NO`) are drawn side by side.
pub(super) const ACTIONS_SHAPE: Shape = Shape::Row;

impl BagScreen {
    /// Whether the BAG answers this frame's press itself, so menu_sounds plays no SE_SELECT for it: B on a refusal said while the BAG picks
    /// for a GIVE does nothing (Task_WaitAButtonAndCloseContextMenu, item_menu.c 1639-1644, reads only A). Read before the keys are.
    pub(super) fn answers_itself(&self, hook: &str) -> bool {
        self.open && hook == "menu.back" && (self.give.is_some() || self.pc_give.is_some()) && matches!(self.mode, Mode::Message(_))
    }
    /// The shape of what is on screen to choose from, when the BAG is open.
    pub(super) fn shape(&self) -> Option<Shape> {
        self.open.then_some(()).and_then(|_| match self.mode {
            Mode::Actions(_) => Some(ACTIONS_SHAPE),
            Mode::TossConfirm(..) => Some(YES_NO),
            Mode::List => Some(Shape::Column),
            _ => None,
        })
    }
}

/// What a press asks the bag to do.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Effect {
    None,
    /// Remove this many of the highlighted item.
    Toss(u16),
    /// USE on an item that goes to a Pokemon: the chooser opens (item_flow.rs).
    Choose,
    /// GIVE on the highlighted item: the BAG waits and the POKéMON screen opens to choose who holds it (item_flow::begin_give).
    Give,
    /// REGISTER or DESELECT on the highlighted key item: the one on SELECT is this one, or none (Task_ItemMenuAction_ToggleSelect).
    Register,
}

/// An item's name as FireRed writes it.
pub(super) fn item_name(data: &Data, id: u16) -> String {
    data.items.get(&id).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("?").to_string()
}

/// ES-4 (D-297): an owned EXP. SHARE's Bag line while the EXP. SHARE row is ON (the item does nothing then).
pub(super) const EXP_SHARE_ON_LINE: &str = "The whole team already shares EXP. (OPTION, RULES)";

/// An item's description, its GBA line breaks as spaces; an EXP. SHARE's says so while the EXP. SHARE row is ON
/// (`team_share`).
pub(super) fn item_description(data: &Data, id: u16, team_share: bool) -> String {
    if team_share && data.ids.get("ITEM_EXP_SHARE") == Some(&id) {
        return EXP_SHARE_ON_LINE.into();
    }
    data.items
        .get(&id)
        .and_then(|i| i.fields.get("description_english"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .replace("\\n", " ")
        .replace('\n', " ")
}

/// The items in a pocket, as (item, quantity), in the bag's order.
pub(super) fn items(session: &persistence::Session, pocket: usize) -> Vec<(u16, u16)> {
    // The two pouches are listed in the order their screens sort them (tm_case::listed).
    if in_pouch(pocket) {
        return firered_native_prototype::tm_case::listed(&session.data, &session.state, pocket);
    }
    let held: Vec<(u16, u16)> = session
        .state
        .bag
        .pockets
        .get(pocket)
        .map(|slots| slots.iter().filter(|s| s.holds()).map(|s| (s.item, s.quantity)).collect())
        .unwrap_or_default();
    sorted(&session.data, &session.state.bag, pocket, held)
}

/// The pocket's sort (X): 0 the player's own order (the slots', which SELECT's move changes), 1 recently got, 2 last used (the newest
/// first; an item never got or used since the notes began is as old as the others, so those keep the player's order), 3 name, 4 type
/// (the item's use, then name). A sort only changes what is shown; the slots stay as the player put them.
pub(super) fn sorted(data: &Data, bag: &firered_native_prototype::core::Bag, pocket: usize, mut list: Vec<(u16, u16)>) -> Vec<(u16, u16)> {
    use std::cmp::Reverse;
    let by = |m: &std::collections::BTreeMap<u16, u64>, id: &u16| Reverse(m.get(id).copied().unwrap_or(0));
    match bag.meta.sort.get(pocket).copied().unwrap_or(0) {
        1 => list.sort_by_key(|(id, _)| by(&bag.meta.got, id)),
        2 => list.sort_by_key(|(id, _)| by(&bag.meta.used, id)),
        3 => list.sort_by_key(|(id, _)| item_name(data, *id)),
        4 => list.sort_by_key(|(id, _)| (item_type(data, *id), item_name(data, *id))),
        _ => {}
    }
    list
}

/// An item's type for the TYPE sort: its field use as the data names it (medicine, balls, stones...), items with none last.
fn item_type(data: &Data, id: u16) -> String {
    data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()).filter(|s| *s != "NULL").map_or("~".to_string(), |s| s.to_string())
}

/// SELECT and X in the list (and, while an item is lifted, the arrows, A and B): true when the frame's key was theirs.
fn reorder(bag: &mut BagScreen, session: &mut persistence::Session, keys: &ButtonInput<KeyCode>) -> bool {
    let pocket = bag.pocket;
    // FireRed moves an item with SELECT only in the BAG opened from the field (item_menu.c 1059: ITEMMENULOCATION_FIELD): never while it
    // picks an item for GIVE, a card's or the boxes'.
    if bag.give.is_some() || bag.pc_give.is_some() || in_pouch(pocket) || !matches!(bag.mode, Mode::List) {
        bag.moving = None;
        return false;
    }
    let len = items(session, pocket).len();
    let cursor = bag.cursors[pocket].min(len.saturating_sub(1));
    let any = |ks: &[KeyCode]| ks.iter().any(|k| keys.just_pressed(*k));
    let select = keys.just_pressed(super::team_screen::SELECT_KEY);
    if let Some(origin) = bag.moving {
        if any(&[KeyCode::ArrowUp, KeyCode::KeyW]) && cursor > 0 && session.state.bag.move_held(pocket, cursor, cursor - 1) {
            bag.cursors[pocket] = cursor - 1;
        } else if any(&[KeyCode::ArrowDown, KeyCode::KeyS]) && cursor + 1 < len && session.state.bag.move_held(pocket, cursor, cursor + 1) {
            bag.cursors[pocket] = cursor + 1;
        } else if select || any(&[KeyCode::Space, KeyCode::Enter]) {
            bag.moving = None;
        } else if any(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]) {
            session.state.bag.move_held(pocket, cursor, origin);
            bag.cursors[pocket] = origin;
            bag.moving = None;
        } else if !any(&[KeyCode::ArrowUp, KeyCode::KeyW, KeyCode::ArrowDown, KeyCode::KeyS]) && !any(&[KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyX]) {
            return false;
        }
        return true;
    }
    if select && len >= 2 {
        if session.state.bag.meta.sort[pocket] == 0 {
            bag.moving = Some(cursor);
        } else {
            super::sound_device::ask("menu.refuse");
            bag.mode = Mode::Message(SORT_FIRST.to_string());
        }
        return true;
    }
    if keys.just_pressed(KeyCode::KeyX) {
        let id = items(session, pocket).get(cursor).map(|(id, _)| *id);
        let sort = &mut session.state.bag.meta.sort[pocket];
        *sort = (*sort + 1) % firered_native_prototype::core::BAG_SORTS.len() as u8;
        if let Some(at) = id.and_then(|id| items(session, pocket).iter().position(|(i, _)| *i == id)) {
            bag.cursors[pocket] = at;
        }
        return true;
    }
    false
}

/// SELECT's move is on the player's own order only.
pub(super) const SORT_FIRST: &str = "Set the sort to YOUR ORDER first.\n(Press X until it says so.)";

/// Whether this press is USE on the TOWN MAP in the BAG: FireRed opens the town map (FieldUseFunc_TownMap) where the other key items say they cannot
/// be used yet (K02, BUG-c2b79893).
pub(super) fn uses_town_map(press: Press, mode: &Mode, pocket: usize, registered_here: bool, item: Option<u16>, town_map: Option<u16>) -> bool {
    press == Press::Confirm && matches!(mode, Mode::Actions(i) if actions_for(pocket, registered_here)[*i] == Action::Use) && item.is_some() && item == town_map
}

/// FireRed's line for an item used where it can't be (item_menu.c gText_OakForbidsUseOfItemHere).
pub(super) fn cant_use_line(player: &str) -> String {
    format!("OAK: {player}! This isn't the time to use that!")
}

/// One field use of an item, beyond the chooser: what USE does with it where FireRed has a use function of its own. A row is the
/// use function's name in the item data and the function that does it; `true` ends the BAG (the effect has begun), `false` is
/// FireRed's refusal ("not the time"). A new field use is a new row here (the fishing rods' is one: FieldUseFunc_Rod).
type FieldUse = fn(&mut persistence::Session, &super::Simulation, &mut FieldScenes, u16) -> bool;
const FIELD_USES: &[(&str, FieldUse)] = &[("ItemUseOutOfBattle_EscapeRope", use_escape_rope), ("FieldUseFunc_Rod", use_rod), ("ItemUseOutOfBattle_Itemfinder", use_itemfinder), ("FieldUseFunc_VsSeeker", use_vs_seeker)];

/// What a field use can start: the scenes it hands the effect to, and whether a roaming touch has begun.
struct FieldScenes<'a> {
    escape: &'a mut super::escape_scene::EscapeScene,
    fishing: &'a mut super::fishing_scene::FishingScene,
    itemfinder: &'a mut super::itemfinder_scene::ItemfinderScene,
    seeker: &'a mut super::vs_seeker_scene::VsSeekerScene,
    roaming_touched: bool,
}

/// ItemUseOutOfBattle_Itemfinder (item_use.c 330): the search is made on the field (itemfinder_scene.rs); the ITEMFINDER is not used up.
fn use_itemfinder(_: &mut persistence::Session, _: &super::Simulation, scenes: &mut FieldScenes, _: u16) -> bool {
    scenes.itemfinder.begin();
    true
}

/// FieldUseFunc_VsSeeker (item_use.c 712-730): works on a route, in a town or a city (not in four places); the use is played on the field
/// (vs_seeker_scene.rs). Anywhere else FireRed's "not the time" refusal.
fn use_vs_seeker(session: &mut persistence::Session, sim: &super::Simulation, scenes: &mut FieldScenes, _: u16) -> bool {
    super::vs_seeker_scene::use_it(session, sim, scenes.seeker)
}

/// FieldUseFunc_Rod (item_use.c 286-295): used facing water it starts fishing (all three rods are this one part, fishing_scene.rs);
/// anywhere else FireRed's own refusal.
fn use_rod(session: &mut persistence::Session, sim: &super::Simulation, scenes: &mut FieldScenes, id: u16) -> bool {
    let busy = scenes.fishing.busy() || scenes.roaming_touched;
    match super::fishing_scene::rod_use(&session.data, &sim.world, &sim.game, id, busy) {
        Some(super::fishing_scene::RodUse::Cast(rod)) => {
            scenes.fishing.start = Some(rod);
            true
        }
        _ => false,
    }
}

/// ItemUseOutOfBattle_EscapeRope (item_use.c 622-632): used where the map allows it and there is an escape warp to go to, the rope
/// is used up and the effect begins (escape_scene.rs); anywhere else FireRed's refusal and the rope is kept.
fn use_escape_rope(session: &mut persistence::Session, sim: &super::Simulation, scenes: &mut FieldScenes, id: u16) -> bool {
    let escape = &mut *scenes.escape;
    if escape.busy() {
        return false;
    }
    let persistence::Session { data, state, .. } = session;
    match firered_native_prototype::escape::use_rope(data, &sim.world, &sim.game, state) {
        Ok(dest) => {
            firered_native_prototype::quest_log_uses::queue_bag_use(&mut state.quest_events, id, super::quest_tell::map_sec(sim));
            let line = format!("{} used the {}.", state.player_name(), item_name(data, id));
            escape.begin(super::escape_scene::Begin { dest, line: Some(line), fly: false });
            true
        }
        Err(_) => false,
    }
}

/// What the BAG says after a REPEL: gText_UsedVar2WildRepelled ("{PLAYER} used the\n{STR_VAR_2}.\pWild POKéMON will be repelled.",
/// strings.c 200; its two pages are one box here) or gText_RepelEffectsLingered (strings.c 198).
pub(super) fn repel_line(used: firered_native_prototype::item_use::RepelUse, player: &str, item: &str) -> String {
    match used {
        firered_native_prototype::item_use::RepelUse::Used { .. } => format!("{player} used the\n{item}.\nWild POK\u{e9}MON will be repelled."),
        firered_native_prototype::item_use::RepelUse::Lingered => "But the effects of a REPEL\nlingered from earlier.".to_string(),
    }
}

/// What the BAG says after the POKe FLUTE (item_use.c 359-405): "Played the POKe FLUTE." and, after the fanfare, "The POKe FLUTE
/// awakened sleeping POKeMON." when somebody was woken; else "Played the POKe FLUTE. Now, that's a catchy tune!".
pub(super) fn poke_flute_line(data: &Data, woke: bool) -> String {
    use firered_native_prototype::item_use as iu;
    if woke {
        format!("{} {}", iu::expand(iu::word(data, "gText_PlayedPokeFlute"), "", ""), iu::expand(iu::word(data, "gText_PokeFluteAwakenedMon"), "", ""))
    } else {
        iu::expand(iu::word(data, "gText_PlayedPokeFluteCatchy"), "", "")
    }
}

/// The picture file of a mail's card (made by tools/import_battle_art.py from the player's own file): FieldUseFunc_Mail is the item's
/// own field use, and the card is the one of its name ("RETRO MAIL" is mail_retro.png). None for an item that is not a mail.
pub(super) fn mail_card(data: &Data, id: u16) -> Option<String> {
    let uses = data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) == Some("FieldUseFunc_Mail");
    let name = item_name(data, id);
    let word = name.strip_suffix(" MAIL")?;
    uses.then(|| format!("battle/mail_{}.png", word.to_lowercase()))
}

/// What the COIN CASE says when used (FieldUseFunc_CoinCase, item_use.c 337-346; gText_CoinCase, strings.c 193): the coins held.
/// The wait for a button (PAUSE_UNTIL_PRESS) is the message's own here.
pub(super) fn coin_case_line(coins: u16) -> String {
    format!("Your COINS:
{coins}")
}

/// What USE says for an item (D-98): FireRed's own refusal where FireRed refuses it in the field (no field
/// use, or FieldUseFunc_OakStopsYou); FireRed's refusal for the rest.
pub(super) fn use_line(data: &Data, id: u16, player: &str) -> String {
    // The BICYCLE (FieldUseFunc_Bike) is used on the field itself: no line here, the riding answers (ride_field.rs).
    if data.ids.get("ITEM_BICYCLE") == Some(&id) {
        return String::new();
    }
    // The COIN CASE shows the coins held (coin_case_line), said where the state is known: no line here.
    if data.ids.get("ITEM_COIN_CASE") == Some(&id) {
        return String::new();
    }
    // An item for a Pokemon (medicine, PP, RARE CANDY, stones, SACRED ASH) opens the chooser: no line (item_flow.rs).
    if matches!(firered_native_prototype::item_use::field_use(data, id), firered_native_prototype::item_use::FieldUse::Party | firered_native_prototype::item_use::FieldUse::Pouch(_)) {
        return String::new();
    }
    // The flutes, the POWDER JAR and the TEACHY TV are said in the BAG (use_rest): no line here.
    match data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) {
        Some("FieldUseFunc_BlackWhiteFlute" | "FieldUseFunc_PowderJar" | "FieldUseFunc_TeachyTv") => String::new(),
        // The MACH BIKE and the ACRO BIKE are not in FireRed's play (nothing gives them, bag_uses_rest_census), the ENIGMA BERRY has no
        // effect without the e-Reader (OakStopsYou): FireRed's refusal, never a "can't be used yet".
        _ => cant_use_line(player),
    }
}

fn demo_qty(name: &str) -> u16 {
    super::teachy_tv::DEMO_BAG.iter().find(|(n, _)| *n == name).map_or(1, |(_, q)| *q)
}

/// The demonstration's rows: pockets 0 to 2 as item_menu.c InitPokedudeBag fills them, and (index 3, the TM CASE's pocket) the four TMs tm_case.c Pokedude_InitTMCase adds.
fn demo_rows(data: &Data, qty: fn(&str) -> u16) -> Vec<Vec<(u16, u16)>> {
    use super::teachy_tv_bag::{POCKET_ROWS, TM_ROWS};
    let ids = |names: &[&str]| names.iter().filter_map(|n| data.ids.get(*n).map(|id| (*id, qty(n)))).collect::<Vec<_>>();
    let mut rows: Vec<Vec<(u16, u16)>> = POCKET_ROWS.iter().map(|p| ids(p)).collect();
    rows.push(ids(&TM_ROWS));
    rows
}

/// The TM CASE of the TMs lesson on the screen (the BAG's TM CASE list, drawn from the demonstration's four TMs): the cursor where the script has put it.
pub(super) fn show_tm_case(bag: &mut BagScreen, cursor: usize, shaded: bool, data: &Data) {
    bag.demo_shade = shaded;
    bag.open = true;
    bag.hidden = false;
    bag.pocket = firered_native_prototype::tm_case::TM_POCKET;
    bag.cursors = [0; 5];
    bag.cursors[bag.pocket] = cursor;
    bag.mode = Mode::List;
    bag.registered_here = false;
    bag.give = None;
    bag.pc_give = None;
    bag.moving = None;
    bag.demo = Some(demo_rows(data, demo_qty));
}

/// Whichever of the two screens the demonstration is on.
pub(super) fn show_shown(bag: &mut BagScreen, shown: &super::teachy_tv_bag::Shown, data: &Data) {
    match shown {
        super::teachy_tv_bag::Shown::Bag(view) => show_demo(bag, view, data),
        super::teachy_tv_bag::Shown::TmCase { cursor, shaded } => show_tm_case(bag, *cursor, *shaded, data),
    }
}

/// The TEACHY TV's demonstration (`view`) on the BAG screen: the screen is opened on the demo's pocket, cursor and item menu, with the seven demo items as the rows
/// (item_menu.c InitPokedudeBag). Reads only the game's data: the player's bag is not an argument.
pub(super) fn show_demo(bag: &mut BagScreen, view: &super::teachy_tv_bag::View, data: &Data) {
    use super::teachy_tv_bag::POCKET_ROWS;
    let qty = demo_qty;
    let rows = demo_rows(data, qty);
    bag.open = true;
    bag.hidden = false;
    bag.pocket = view.pocket;
    bag.cursors = [0; 5];
    bag.cursors[view.pocket] = view.cursor;
    bag.mode = view.menu.as_ref().map_or(Mode::List, |m| Mode::Actions(m.cursor));
    bag.registered_here = view.registered.is_some_and(|r| super::teachy_tv_bag::POCKET_ROWS[view.pocket].get(view.cursor) == Some(&r));
    bag.give = None;
    bag.pc_give = None;
    bag.moving = None;
    bag.demo = Some(rows);
}

/// Each frame: the BAG shows the TEACHY TV's demonstration while the TV runs one, and is closed when it stops.
pub(super) fn demo_sync(field: Res<super::field_screen::Field>, session: Res<persistence::Session>, mut bag: ResMut<BagScreen>) {
    match field.tv_bag_view() {
        Some(shown) => show_shown(&mut bag, &shown, &session.data),
        None => end_demo(&mut bag),
    }
}

/// The demonstration is over: the screen closes (the keys that ended it act on nothing, as for any close).
pub(super) fn end_demo(bag: &mut BagScreen) {
    if bag.demo.take().is_some() {
        bag.demo_shade = false;
        bag.open = false;
        bag.just_closed = true;
        bag.mode = Mode::List;
        bag.registered_here = false;
        bag.cursors = [0; 5];
        bag.pocket = 0;
    }
}

impl BagScreen {
    pub fn open_bag(&mut self) {
        self.open = true;
        self.moving = None;
        self.mode = Mode::List;
    }
    fn cursor(&self) -> usize {
        self.cursors[self.pocket]
    }
    /// Applies a press, given the highlighted item's name and quantity (None for an empty pocket) and what
    /// USE says for it.
    pub fn press(&mut self, press: Press, len: usize, item: Option<(&str, u16)>, use_says: &str) -> Effect {
        let pocket = self.pocket;
        let step = |c: usize, back: bool| if len == 0 { 0 } else if back { (c + len - 1) % len } else { (c + 1) % len };
        // The pocket: LB / RB in the list or the actions, left / right in the list.
        let tab = match (&self.mode, press) {
            // A pouch is one list: no tabs (B goes back to the key items).
            _ if in_pouch(pocket) => None,
            (Mode::List, Press::Left) | (Mode::List | Mode::Actions(_), Press::PrevTab) => Some(POCKETS.len() - 1),
            (Mode::List, Press::Right) | (Mode::List | Mode::Actions(_), Press::NextTab) => Some(1),
            _ => None,
        };
        if let Some(d) = tab {
            self.pocket = (pocket + d) % POCKETS.len();
            self.mode = Mode::List;
            return Effect::None;
        }
        let acts = actions_for(pocket, self.registered_here);
        match (&mut self.mode, press) {
            (Mode::List, Press::Up) => self.cursors[pocket] = step(self.cursor(), true),
            (Mode::List, Press::Down) => self.cursors[pocket] = step(self.cursor(), false),
            (Mode::List, Press::Confirm) if item.is_some() => self.mode = Mode::Actions(0),
            // B on a pouch's list closes the pouch: the KEY ITEMS list is back, on the TM CASE or the BERRY POUCH.
            (Mode::List, Press::Back) if in_pouch(pocket) => self.pocket = 1,
            (Mode::List, Press::Back) => {
                self.open = false;
                self.just_closed = true;
            }
            // USE, TOSS and CANCEL are drawn side by side: left and right move them (BL-3244).
            (Mode::Actions(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let Some(d) = press.dir() {
                    *i = ACTIONS_SHAPE.step(*i, acts.len(), d, Wrap::Stops);
                }
            }
            (Mode::Actions(i), Press::Confirm) => match acts[*i] {
                // An item for a Pokemon says nothing here: the POKéMON screen opens to choose one (0.10.0 S-7).
                Action::Use if use_says.is_empty() => {
                    self.mode = Mode::List;
                    return Effect::Choose;
                }
                Action::Use => {
                    // FireRed's refusal in the field (Oak's line) or "can't be used yet": the refusal sound.
                    super::sound_device::ask("menu.refuse");
                    self.mode = Mode::Message(use_says.to_string());
                }
                Action::Give => {
                    self.mode = Mode::List;
                    return Effect::Give;
                }
                Action::Toss => self.mode = Mode::TossCount(1),
                // The toggle, and the list is back (Task_ItemMenuAction_ToggleSelect ends in Task_ItemMenuAction_Cancel).
                Action::Register | Action::Deselect => {
                    self.mode = Mode::List;
                    return Effect::Register;
                }
                Action::Cancel | Action::Exit => self.mode = Mode::List,
            },
            (Mode::Actions(_), Press::Back) => self.mode = Mode::List,
            // How many: up and down by one, right and left by ten (FireRed's quantity box), 1 to the count.
            (Mode::TossCount(n), Press::Up | Press::Down | Press::Left | Press::Right) => {
                let max = item.map_or(1, |(_, q)| q.max(1));
                let v = i32::from(*n)
                    + match press {
                        Press::Up => 1,
                        Press::Down => -1,
                        Press::Right => 10,
                        _ => -10,
                    };
                // Past either end it wraps, as FireRed's box does for one step; ten steps stop at the ends.
                *n = if v > i32::from(max) {
                    if press == Press::Up { 1 } else { max }
                } else if v < 1 {
                    if press == Press::Down { max } else { 1 }
                } else {
                    v as u16
                };
            }
            (Mode::TossCount(n), Press::Confirm) => self.mode = Mode::TossConfirm(*n, true),
            (Mode::TossCount(_), Press::Back) => self.mode = Mode::Actions(toss_at(pocket)),
            (Mode::TossConfirm(_, yes), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let Some(d) = press.dir() {
                    *yes = answer(*yes, d);
                }
            }
            (Mode::TossConfirm(n, true), Press::Confirm) => {
                let n = *n;
                let name = item.map_or(String::new(), |(name, _)| name.to_string());
                self.mode = Mode::Message(format!("Threw away {n} {name}(s)."));
                return Effect::Toss(n);
            }
            (Mode::TossConfirm(..), Press::Confirm | Press::Back) => self.mode = Mode::Actions(toss_at(pocket)),
            (Mode::Message(_) | Mode::Mail, Press::Confirm | Press::Back) => self.mode = Mode::List,
            _ => {}
        }
        Effect::None
    }
    /// The screen is open, or closed this frame: the field leaves the keys alone.
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// Before the input system: moves the cursor, changes the pocket, and tosses.
pub(super) fn controls(
    mut bag: ResMut<BagScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<persistence::Session>,
    mut team: ResMut<super::team_screen::Team>,
    evolution: Res<super::evolution_screen::Evolution>,
    mut hand: ResMut<super::hand_back::HandBack>,
    mut ride: ResMut<super::ride_field::RideAsk>,
    (sim, mut escape, mut fishing, roamers, mut itemfinder, mut seeker): (Res<super::Simulation>, ResMut<super::escape_scene::EscapeScene>, ResMut<super::fishing_scene::FishingScene>, Res<super::roaming::Roamers>, ResMut<super::itemfinder_scene::ItemfinderScene>, ResMut<super::vs_seeker_scene::VsSeekerScene>),
    mut menu: ResMut<super::start_menu::StartMenu>,
    mut fame: ResMut<super::fame_screen::FameScreen>,
    mut field: ResMut<super::field_screen::Field>,
    mut boxes: Option<ResMut<super::boxes_screen::BoxesScreen>>,
    pad: Option<Res<super::gamepad::Pad>>,
) {
    bag.just_closed = false;
    // GIVE in the boxes' ITEM menu: the boxes step aside and the BAG opens to pick the item.
    if let Some(at) = boxes.as_mut().and_then(|b| b.want_bag.take()) {
        bag.open_bag();
        bag.pocket = 0;
        bag.pc_give = Some(at);
        if let Some(b) = boxes.as_mut() {
            b.open = false;
            b.bag_pick = true;
        }
        hand.by_key();
        return;
    }
    if !bag.open || bag.hidden || bag.demo.is_some() || evolution.run.is_some() {
        return;
    }
    // The screen that gave the BAG back spent this frame's key (hand_back.rs).
    if hand.keys_used() {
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
        (KeyCode::Space, Press::Confirm),
        (KeyCode::Enter, Press::Confirm),
        (KeyCode::ShiftLeft, Press::Back),
        (KeyCode::Backspace, Press::Back),
        (KeyCode::Escape, Press::Back),
        (KeyCode::KeyQ, Press::PrevTab),
        (KeyCode::KeyE, Press::NextTab),
    ];
    if reorder(&mut bag, &mut session, &keys) {
        return;
    }
    for (key, press) in presses {
        if !keys.just_pressed(key) {
            continue;
        }
        let list = items(&session, bag.pocket);
        let cursor = bag.cursors[bag.pocket].min(list.len().saturating_sub(1));
        let current = list.get(cursor).copied();
        bag.registered_here = current.is_some_and(|(id, _)| session.state.registered().contains(&id));
        let name = current.map(|(id, _)| item_name(&session.data, id)).unwrap_or_default();
        let says = current.map(|(id, _)| use_line(&session.data, id, session.state.player_name())).unwrap_or_default();
        // A REPEL (FieldUseFunc_Repel, item_use.c 550-571): its line is said in the BAG, which stays open.
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions(bag.pocket)[*i] == Action::Use) {
            if let Some((id, _)) = current {
                let used = {
                    let persistence::Session { data, state, .. } = &mut *session;
                    firered_native_prototype::item_use::use_repel(data, state, id)
                };
                if let Some(used) = used {
                    let player = session.state.player_name().to_string();
                    bag.mode = Mode::Message(repel_line(used, &player, &name));
                    if matches!(used, firered_native_prototype::item_use::RepelUse::Used { .. }) {
                        firered_native_prototype::quest_log_uses::queue_bag_use(&mut session.state.quest_events, id, 0xFF);
                        super::sound_device::ask("item.repel");
                    }
                    break;
                }
            }
        }
        // The POKe FLUTE (FieldUseFunc_PokeFlute, item_use.c 359-385): everyone on the team who sleeps wakes, said in the BAG, which stays
        // open; the flute is a key item and is never used up.
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) {
            if let Some((id, _)) = current {
                if firered_native_prototype::item_use::is_poke_flute(&session.data, id) {
                    let woke = {
                        let persistence::Session { data, state, .. } = &mut *session;
                        firered_native_prototype::item_use::use_poke_flute(data, &mut state.party)
                    };
                    bag.mode = Mode::Message(poke_flute_line(&session.data, woke));
                    if woke {
                        firered_native_prototype::quest_log_uses::queue_bag_use(&mut session.state.quest_events, id, 0xFF);
                        super::sound_device::ask("item.flute");
                    }
                    break;
                }
            }
        }
        // A mail (FieldUseFunc_Mail): ReadMail shows its card, with no message (the bag's mail has none to read), until A or B.
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) && current.is_some_and(|(id, _)| mail_card(&session.data, id).is_some()) {
            bag.mode = Mode::Mail;
            break;
        }
        // The flutes, the POWDER JAR, the ENIGMA BERRY and the TEACHY TV (item_use.c; item_use::use_rest), said in the BAG, which stays open.
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) {
            if let Some((id, _)) = current {
                let used = {
                    let persistence::Session { data, state, .. } = &mut *session;
                    firered_native_prototype::item_use::use_rest(data, state, id)
                };
                if let Some((line, flute)) = used {
                    firered_native_prototype::quest_log_uses::queue_bag_use(&mut session.state.quest_events, id, 0xFF);
                    if flute {
                        super::sound_device::ask("item.flute");
                    }
                    bag.mode = Mode::Message(line);
                    break;
                }
            }
        }
        // The COIN CASE (FieldUseFunc_CoinCase): the coins the player holds, said in the BAG, which stays open.
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) {
            if current.is_some_and(|(id, _)| session.data.ids.get("ITEM_COIN_CASE") == Some(&id)) {
                let case = session.data.ids["ITEM_COIN_CASE"];
                firered_native_prototype::quest_log_uses::queue_bag_use(&mut session.state.quest_events, case, 0xFF);
                bag.mode = Mode::Message(coin_case_line(session.state.coins));
                break;
            }
        }
        // The FAME CHECKER (FieldUseFunc_FameChecker, item_use.c 680): its screens open and the BAG waits behind them, to come back as
        // FireRed's UseFameCheckerFromBag returns to the bag menu (fame_screen.rs).
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) {
            let fame_use = current.is_some_and(|(id, _)| session.data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) == Some("FieldUseFunc_FameChecker"));
            if fame_use {
                if let Some((id, _)) = current {
                    firered_native_prototype::quest_log_uses::queue_bag_use(&mut session.state.quest_events, id, 0xFF);
                }
                fame.begin(true);
                bag.hidden = true;
                bag.mode = Mode::List;
                hand.by_key();
                break;
            }
        }
        // The TOWN MAP (FieldUseFunc_TownMap, item_use.c): USE opens the town map screen; the BAG and the menu close, B on the map is the field.
        if uses_town_map(press, &bag.mode, bag.pocket, bag.registered_here, current.map(|(id, _)| id), session.data.ids.get("ITEM_TOWN_MAP").copied()) {
            field.town_map = 1;
            field.town_map_item = true;
            menu.leave_for_field();
            bag.open = false;
            bag.just_closed = true;
            bag.mode = Mode::List;
            hand.by_key();
            break;
        }
        // The TEACHY TV (FieldUseFunc_TeachyTv, item_use.c 518-546): USE opens its list; the BAG and the menu close, the lesson ends on the field.
        if uses_town_map(press, &bag.mode, bag.pocket, bag.registered_here, current.map(|(id, _)| id), session.data.ids.get("ITEM_TEACHY_TV").copied()) {
            field.tv_open = true;
            field.tv_from_bag = true;
            menu.leave_for_field();
            bag.open = false;
            bag.just_closed = true;
            bag.mode = Mode::List;
            hand.by_key();
            break;
        }
        // An item with a field use of its own: the use-function table (FIELD_USES).
        if press == Press::Confirm && matches!(&bag.mode, Mode::Actions(i) if actions_for(bag.pocket, bag.registered_here)[*i] == Action::Use) {
            let row = current.and_then(|(id, _)| {
                let name = session.data.items.get(&id).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str())?;
                FIELD_USES.iter().find(|(n, _)| *n == name).map(|(_, f)| (id, *f))
            });
            if let Some((id, field_use)) = row {
                let mut scenes = FieldScenes { escape: &mut escape, fishing: &mut fishing, itemfinder: &mut itemfinder, seeker: &mut seeker, roaming_touched: roamers.touched() };
                if field_use(&mut session, &sim, &mut scenes, id) {
                    menu.leave_for_field();
                    bag.open = false;
                    bag.just_closed = true;
                    bag.mode = Mode::List;
                    hand.by_key();
                } else {
                    super::sound_device::ask("menu.refuse");
                    bag.mode = Mode::Message(cant_use_line(session.state.player_name()));
                }
                break;
            }
        }
        // GIVE from the boxes' ITEM menu (Task_ItemContext_PcBoxGive, item_menu.c 1743-1770): the BAG only picks. B goes back to the boxes;
        // A on an item the Pokémon can hold gives it at once.
        if let Some(at) = bag.pc_give {
            if matches!(bag.mode, Mode::Message(_)) {
                // Task_WaitAButtonAndCloseContextMenu (item_menu.c 1639-1644): only A closes a refusal (its SE_SELECT is menu_sounds'), and
                // the list is back; the pick goes on.
                if press == Press::Confirm {
                    bag.mode = Mode::List;
                }
                break;
            } else if press == Press::Back && !in_pouch(bag.pocket) {
                bag.open = false;
                bag.pc_give = None;
                bag.just_closed = true;
                bag.mode = Mode::List;
                if let Some(b) = boxes.as_mut() {
                    b.resume();
                }
                hand.by_key();
                break;
            } else if press == Press::Confirm && matches!(bag.mode, Mode::List) {
                if let Some((id, _)) = current {
                    if let Some(pouch) = firered_native_prototype::tm_case::pouch_of(&session.data, id).filter(|_| bag.pocket == 1) {
                        bag.pocket = pouch;
                        bag.cursors[pouch] = 0;
                        break;
                    }
                    match firered_native_prototype::held_items::offer(&session.data, id) {
                        firered_native_prototype::held_items::Offer::Hold => {
                            bag.open = false;
                            bag.pc_give = None;
                            bag.just_closed = true;
                            bag.mode = Mode::List;
                            // GiveChosenBagItem (pokemon_storage_system_tasks.c 2086-2100): the item is set on the Pokemon and leaves the
                            // BAG, and the boxes reopen without a line. It has no failure branch: the boxes offer GIVE only to a Pokemon
                            // holding nothing, and the BAG offers only what it holds, so a refused give is a broken rule, said as an error.
                            let persistence::Session { data, state, error, .. } = &mut *session;
                            if !firered_native_prototype::held_items::give_at(data, state, at, id) {
                                *error = format!("GIVE in the boxes could not put item {id} on the Pokemon at {at:?}: it is an EGG, holds an item already, or the BAG lacks it.");
                            }
                            if let Some(b) = boxes.as_mut() {
                                b.resume();
                            }
                            hand.by_key();
                        }
                        // Task_PrintItemCantBeHeld and gText_CantWriteMailHere (item_menu.c 1632-1636, 1705, 1749): said with no sound of
                        // their own (DisplayItemMessageInBag 1018-1025; the list's A made SE_SELECT).
                        firered_native_prototype::held_items::Offer::CantBeHeld => {
                            bag.mode = Mode::Message(firered_native_prototype::held_items::cant_be_held_line(&name));
                        }
                        firered_native_prototype::held_items::Offer::Mail => {
                            bag.mode = Mode::Message(firered_native_prototype::held_items::MAIL_LINE.to_string());
                        }
                    }
                }
                break;
            } else if press == Press::Confirm {
                break;
            }
        }
        // GIVE from a card's ITEM menu: the BAG only picks (PARTY_GIVE). B goes back to the card; A on an item gives it at once.
        if let Some(slot) = bag.give {
            if matches!(bag.mode, Mode::Message(_)) {
                // Task_WaitAButtonAndCloseContextMenu (item_menu.c 1639-1644): only A closes a refusal (its SE_SELECT is menu_sounds'), and
                // the list is back; the pick goes on.
                if press == Press::Confirm {
                    bag.mode = Mode::List;
                }
                break;
            } else if press == Press::Back && !in_pouch(bag.pocket) {
                bag.open = false;
                bag.give = None;
                bag.just_closed = true;
                bag.mode = Mode::List;
                team.reopen_at(slot);
                team.mode = super::team_screen::Mode::ItemMenu(0);
                hand.by_key();
                break;
            } else if press == Press::Confirm && matches!(bag.mode, Mode::List) {
                if let Some((id, _)) = current {
                    // The TM CASE and the BERRY POUCH are key items that open their own lists, where the pick goes on.
                    if let Some(pouch) = firered_native_prototype::tm_case::pouch_of(&session.data, id).filter(|_| bag.pocket == 1) {
                        bag.pocket = pouch;
                        bag.cursors[pouch] = 0;
                        break;
                    }
                    match firered_native_prototype::held_items::offer(&session.data, id) {
                        // A MAIL is given as any item is: the Easy Chat screen writes it once the Pokemon is chosen (item_menu.c
                        // Task_ItemMenuAction_Give lets it through; only a link or the Union Room refuses it, IsWritingMailAllowed).
                        firered_native_prototype::held_items::Offer::Hold | firered_native_prototype::held_items::Offer::Mail => {
                            bag.open = false;
                            bag.give = None;
                            bag.mode = Mode::List;
                            let persistence::Session { data, state, .. } = &mut *session;
                            super::item_flow::give_chosen(&mut team, state, data, id, slot);
                            hand.by_key();
                        }
                        // Task_PrintItemCantBeHeld and gText_CantWriteMailHere (item_menu.c 1632-1636, 1705, 1749): said with no sound of
                        // their own (DisplayItemMessageInBag 1018-1025; the list's A made SE_SELECT).
                        firered_native_prototype::held_items::Offer::CantBeHeld => {
                            bag.mode = Mode::Message(firered_native_prototype::held_items::cant_be_held_line(&name));
                        }
                                            }
                }
                break;
            } else if press == Press::Confirm {
                break;
            }
        }
        let effect = bag.press(press, list.len(), current.map(|(_, q)| (name.as_str(), q)), &says);
        // GIVE (item_menu.c Task_ItemMenuAction_Give): a key item or an item that has no holding use is refused (a MAIL is written on the
        // Easy Chat screen once the Pokemon is chosen), and with no Pokemon there is nobody to give it to; else the POKéMON screen opens to choose.
        if let (Effect::Give, Some((id, _))) = (effect.clone(), current) {
            let refusal = match firered_native_prototype::held_items::offer(&session.data, id) {
                firered_native_prototype::held_items::Offer::CantBeHeld => Some(firered_native_prototype::held_items::cant_be_held_line(&name)),
                firered_native_prototype::held_items::Offer::Hold | firered_native_prototype::held_items::Offer::Mail if session.state.party.is_empty() => Some(firered_native_prototype::held_items::NO_POKEMON_LINE.to_string()),
                firered_native_prototype::held_items::Offer::Hold | firered_native_prototype::held_items::Offer::Mail => None,
            };
            match refusal {
                Some(line) => {
                    super::sound_device::ask("menu.refuse");
                    bag.mode = Mode::Message(line);
                }
                None => {
                    let persistence::Session { data, state, .. } = &mut *session;
                    super::item_flow::begin_give(&mut team, state, data, id);
                    bag.hidden = true;
                }
            }
        }
        if let (Effect::Register, Some((id, _))) = (effect.clone(), current) {
            // The item is on SELECT or off it (D-565: up to four); with four on it already, the BAG says so and nothing changes.
            if !session.state.toggle_registered(id) {
                let no_pad = super::gamepad::Pad::default();
                bag.mode = Mode::Message(select_full(super::ride_field::select_name(pad.as_deref().unwrap_or(&no_pad))));
            }
        }
        if let (Effect::Toss(n), Some((id, _))) = (effect.clone(), current) {
            let persistence::Session { data, state, .. } = &mut *session;
            state.bag.remove(data, id, n);
        }
        if let (Effect::Choose, Some((id, _))) = (effect, current) {
            // The BICYCLE leaves the menus and asks the field to get RED on or off (FieldUseFunc_Bike, ride_field.rs).
            if session.data.ids.get("ITEM_BICYCLE") == Some(&id) {
                ride.0 = Some(super::ride_field::Ask::Bicycle);
                bag.open = false;
                bag.just_closed = true;
                bag.mode = Mode::List;
            // The POKéMON screen opens as the chooser; the BAG waits behind it (item_flow.rs).
            } else if let Some(pouch) = firered_native_prototype::tm_case::pouch_of(&session.data, id) {
                // The TM CASE and the BERRY POUCH open their own list (FieldUseFunc_TmCase, _BerryPouch).
                bag.pocket = pouch;
                bag.mode = Mode::List;
                bag.cursors[pouch] = 0;
            } else if session.state.party.is_empty() {
                bag.mode = Mode::Message(cant_use_line(session.state.player_name()));
            } else {
                let persistence::Session { data, state, .. } = &mut *session;
                super::item_flow::begin(&mut team, state, data, id);
                bag.hidden = true;
            }
        }
        if bag.just_closed {
            hand.by_key();
        }
        // The list may have shrunk: keep the cursor on an item.
        let len = items(&session, bag.pocket).len();
        let p = bag.pocket;
        bag.cursors[p] = bag.cursors[p].min(len.saturating_sub(1));
        break;
    }
}

#[cfg(test)]
mod tests {
    /// The TEACHY TV opens its lessons from the BAG (USE on it in the KEY ITEMS pocket, the branch after `use_rest`) and from SELECT (ride_field.rs matches the
    /// same item by name): `use_rest` has no line for it, so neither path is answered with a refusal, and its field use is FireRed's.
    #[test]
    fn the_teachy_tv_opens_its_lessons_from_the_bag_and_select_never_a_refusal() {
        let data = firered_native_prototype::core::Data::source();
        let tv = *data.ids.get("ITEM_TEACHY_TV").expect("the item exists");
        assert_eq!(data.items.get(&tv).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()), Some("FieldUseFunc_TeachyTv"));
        let mut state = firered_native_prototype::core::State::new(&data, 1, 2);
        assert!(firered_native_prototype::item_use::use_rest(&data, &mut state, tv).is_none(), "no line: the lessons open");
        let mut b = BagScreen::default();
        b.open_bag();
        b.pocket = 1;
        b.press(Press::Confirm, 1, Some(("TEACHY TV", tv)), "RED");
        assert!(uses_town_map(Press::Confirm, &b.mode, b.pocket, b.registered_here, Some(tv), Some(tv)), "USE on it is the branch that raises the field's tv_open");
        assert_eq!(use_line(&data, tv, "RED"), "", "and the BAG has no line of its own for it");
    }

    /// K02 (BUG-c2b79893): through the BAG's own states, USE on the TOWN MAP in the KEY ITEMS pocket is the town map's use, and the same press on any other
    /// item or a different button is not.
    #[test]
    fn use_on_the_town_map_in_the_key_items_pocket_opens_the_town_map() {
        let mut b = BagScreen::default();
        b.open_bag();
        b.pocket = 1;
        let map = Some(("TOWN MAP", 9));
        b.press(Press::Confirm, 1, map, "RED");
        assert_eq!(b.mode, Mode::Actions(0), "A on a key item opens USE, REGISTER, CANCEL");
        assert!(uses_town_map(Press::Confirm, &b.mode, b.pocket, b.registered_here, Some(9), Some(9)));
        assert!(!uses_town_map(Press::Confirm, &b.mode, b.pocket, b.registered_here, Some(8), Some(9)), "another item");
        assert!(!uses_town_map(Press::Right, &b.mode, b.pocket, b.registered_here, Some(9), Some(9)), "another button");
        assert!(!uses_town_map(Press::Confirm, &b.mode, b.pocket, b.registered_here, Some(9), None), "no town map in the data");
        b.press(Press::Right, 1, map, "RED");
        assert!(!uses_town_map(Press::Confirm, &b.mode, b.pocket, b.registered_here, Some(9), Some(9)), "REGISTER is not USE");
    }

    use super::*;

    #[test]
    fn toss_asks_how_many_then_confirms_and_key_items_have_no_toss() {
        assert_eq!(actions(1), vec![Action::Use, Action::Register, Action::Cancel]);
        assert_eq!(actions(0), vec![Action::Use, Action::Give, Action::Toss, Action::Cancel]);
        assert_eq!(actions(2), vec![Action::Give, Action::Toss, Action::Cancel], "a ball has no USE");
        assert_eq!(actions(3), vec![Action::Use, Action::Give, Action::Exit]);
    assert_eq!(actions_for(1, true), vec![Action::Use, Action::Deselect, Action::Cancel]);
        let mut b = BagScreen::default();
        b.open_bag();
        let potion = Some(("POTION", 3));
        b.press(Press::Confirm, 1, potion, "RED");
        assert_eq!(b.mode, Mode::Actions(0));
        b.press(Press::Down, 1, potion, "RED");
        assert_eq!(b.mode, Mode::Actions(0), "USE, GIVE, TOSS and CANCEL are side by side: down does nothing");
        b.press(Press::Right, 1, potion, "RED");
        b.press(Press::Right, 1, potion, "RED");
        b.press(Press::Confirm, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossCount(1));
        // Up to 2; up twice more wraps past 3 to 1; down from 1 wraps to 3; right by ten stops at 3.
        b.press(Press::Up, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossCount(2));
        b.press(Press::Up, 1, potion, "RED");
        b.press(Press::Up, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossCount(1));
        b.press(Press::Down, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossCount(3));
        b.press(Press::Left, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossCount(1));
        b.press(Press::Up, 1, potion, "RED");
        // A asks; NO goes back; YES tosses and says so.
        b.press(Press::Confirm, 1, potion, "RED");
        assert_eq!(b.mode, Mode::TossConfirm(2, true));
        b.press(Press::Right, 1, potion, "RED");
        assert_eq!(b.press(Press::Confirm, 1, potion, "RED"), Effect::None);
        assert_eq!(b.mode, Mode::Actions(2));
        b.press(Press::Confirm, 1, potion, "RED");
        b.press(Press::Up, 1, potion, "RED");
        b.press(Press::Confirm, 1, potion, "RED");
        assert_eq!(b.press(Press::Confirm, 1, potion, "RED"), Effect::Toss(2));
        assert_eq!(b.mode, Mode::Message("Threw away 2 POTION(s).".into()));
        b.press(Press::Confirm, 1, potion, "RED");
        assert_eq!(b.mode, Mode::List);
    }

    /// A key item's menu is USE, REGISTER, CANCEL; REGISTER is the toggle (item_menu.c): the list is back and the bag is asked to put the item on SELECT, and
    /// on the item that is on SELECT the same place reads DESELECT and does the same.
    #[test]
    fn register_is_the_second_choice_of_a_key_item_and_deselect_takes_its_place() {
        let mut b = BagScreen::default();
        b.open_bag();
        b.pocket = 1;
        b.press(Press::Confirm, 1, Some(("BICYCLE", 1)), "");
        assert_eq!(b.mode, Mode::Actions(0));
        b.press(Press::Right, 1, Some(("BICYCLE", 1)), "");
        assert_eq!(b.press(Press::Confirm, 1, Some(("BICYCLE", 1)), ""), Effect::Register);
        assert_eq!(b.mode, Mode::List);
        b.registered_here = true;
        b.press(Press::Confirm, 1, Some(("BICYCLE", 1)), "");
        b.press(Press::Right, 1, Some(("BICYCLE", 1)), "");
        assert_eq!(actions_for(1, true)[1].label(), "DESELECT");
        assert_eq!(b.press(Press::Confirm, 1, Some(("BICYCLE", 1)), ""), Effect::Register);
    }

    /// BUG-5cc668d8: REGISTER with SELECT full says the button as the device in use names it (`ride_field::select_name`): N on the keyboard,
    /// View on a controller, Create on a PlayStation one; never the word SELECT. DESELECT, FireRed's menu word, stays.
    #[test]
    fn the_select_full_line_names_the_button_of_the_device_in_use() {
        use super::super::gamepad::{Pad, Style};
        let keyboard = Pad::default();
        let mut xbox = Pad::default();
        xbox.active = true;
        xbox.connected = true;
        let mut playstation = Pad::default();
        playstation.active = true;
        playstation.connected = true;
        playstation.style = Style::PlayStation;
        for (pad, name) in [(&keyboard, "N"), (&xbox, "View"), (&playstation, "Create")] {
            let line = select_full(super::super::ride_field::select_name(pad));
            assert_eq!(line, format!("{name} already holds four items.\nDESELECT one first."));
            assert!(!line.replace("DESELECT", "").contains("SELECT"), "{line}");
        }
    }

    /// FieldUseFunc_Mail: USE on any of the twelve mails shows that mail's card, its own picture file (tools/import_battle_art.py), until
    /// A or B; an item that is not a mail has none.
    #[test]
    fn a_mail_shows_its_own_card_until_a_or_b() {
        let data = Data::source();
        let card = |name: &str| mail_card(&data, data.ids[name]);
        assert_eq!(card("ITEM_RETRO_MAIL").as_deref(), Some("battle/mail_retro.png"));
        assert_eq!(card("ITEM_ORANGE_MAIL").as_deref(), Some("battle/mail_orange.png"));
        assert_eq!(card("ITEM_POTION"), None);
        let mails: Vec<&String> = data.ids.keys().filter(|k| k.starts_with("ITEM_") && k.ends_with("_MAIL")).collect();
        assert_eq!(mails.len(), 12);
        assert!(mails.iter().all(|k| card(k).is_some()), "every mail has a card");
        let mut b = BagScreen::default();
        b.open_bag();
        let mail = Some(("RETRO MAIL", 1));
        for key in [Press::Confirm, Press::Back] {
            b.mode = Mode::Mail;
            assert_eq!(b.press(key, 1, mail, ""), Effect::None);
            assert_eq!(b.mode, Mode::List, "{key:?} closes the card and the BAG is back");
        }
    }

    /// Every item a player can hold has a field use, a battle use, a hold effect or FireRed's own refusal: none says "can't be used yet"
    /// (the constant is gone). An item with a field use of its own is on the list of the ones this game does; the list is checked
    /// against the items' own fieldUseFunc, so a new one in the data fails here until it is built.
    #[test]
    fn every_item_has_a_use_or_firereds_refusal_and_none_is_not_yet() {
        const DONE: [&str; 25] = [
            "NULL", "FieldUseFunc_OakStopsYou", "FieldUseFunc_Medicine", "FieldUseFunc_Ether", "FieldUseFunc_PpUp", "FieldUseFunc_RareCandy",
            "FieldUseFunc_EvoItem", "FieldUseFunc_SacredAsh", "FieldUseFunc_TmCase", "FieldUseFunc_BerryPouch", "FieldUseFunc_BlackWhiteFlute",
            "FieldUseFunc_PowderJar", "FieldUseFunc_TeachyTv", "FieldUseFunc_Mail", "FieldUseFunc_Bike", "FieldUseFunc_CoinCase", "FieldUseFunc_Rod",
            "FieldUseFunc_PokeFlute", "FieldUseFunc_Repel", "FieldUseFunc_TownMap", "FieldUseFunc_VsSeeker", "FieldUseFunc_FameChecker",
            "ItemUseOutOfBattle_EscapeRope", "ItemUseOutOfBattle_Itemfinder", "ItemUseOutOfBattle_EnigmaBerry",
        ];
        let data = Data::source();
        for (id, item) in &data.items {
            let func = item.fields.get("fieldUseFunc").and_then(|v| v.as_str()).unwrap_or("NULL");
            assert!(DONE.contains(&func), "item {id} has {func}, which no screen does");
            let says = use_line(&data, *id, "RED");
            assert!(!says.contains("can't be used yet"), "item {id}: {says}");
        }
        // The two bikes FireRed's play never gives get its refusal.
        for bike in ["ITEM_MACH_BIKE", "ITEM_ACRO_BIKE"] {
            assert_eq!(use_line(&data, data.ids[bike], "RED"), cant_use_line("RED"), "{bike}");
        }
    }

    #[test]
    fn use_says_oak_s_line_tabs_wrap_and_b_closes() {
        // D-98: FireRed refuses a POKé BALL in the field (its line); it would use a POTION (not built yet).
        let data = Data::source();
        assert_eq!(use_line(&data, data.ids["ITEM_POKE_BALL"], "RED"), "OAK: RED! This isn't the time to use that!");
        assert_eq!(use_line(&data, data.ids["ITEM_POTION"], "RED"), "", "a POTION opens the POKéMON screen to choose who");
        // A REPEL is built (repel_line; the BAG's own branch before this line is asked); the COIN CASE says the coins (coin_case_line).
        assert_eq!(use_line(&data, data.ids["ITEM_COIN_CASE"], "RED"), "");
        // B-4: a berry that is no medicine (a POMEG) has FieldUseFunc_OakStopsYou, which is OAK's refusal, never a use.
        assert_eq!(use_line(&data, data.ids["ITEM_POMEG_BERRY"], "RED"), cant_use_line("RED"));
        assert_eq!(coin_case_line(1250), "Your COINS:
1250");
        use firered_native_prototype::item_use::RepelUse;
        assert_eq!(repel_line(RepelUse::Used { steps: 100 }, "RED", "REPEL"), "RED used the\nREPEL.\nWild POK\u{e9}MON will be repelled.");
        assert_eq!(repel_line(RepelUse::Lingered, "RED", "REPEL"), "But the effects of a REPEL\nlingered from earlier.");
        let mut b = BagScreen::default();
        b.open_bag();
        let ball = Some(("POKé BALL", 5));
        let says = cant_use_line("RED");
        b.press(Press::Confirm, 1, ball, &says);
        // USE never asks the bag to remove anything.
        assert_eq!(b.press(Press::Confirm, 1, ball, &says), Effect::None);
        assert_eq!(b.mode, Mode::Message("OAK: RED! This isn't the time to use that!".into()));
        // The refusal has FireRed's refusal sound (the hook table's SE_FAILURE).
        assert!(crate::sound_device::take_asked().contains(&"menu.refuse"));
        b.press(Press::Back, 1, ball, "RED");
        // LB from ITEMS wraps to POKé BALLS; RB back; left and right too in the list.
        b.press(Press::PrevTab, 1, ball, "RED");
        assert_eq!(b.pocket, 2);
        b.press(Press::NextTab, 1, ball, "RED");
        assert_eq!(b.pocket, 0);
        b.press(Press::Right, 1, ball, "RED");
        assert_eq!(b.pocket, 1);
        // An empty pocket: A does nothing; B closes.
        b.press(Press::Confirm, 0, None, "RED");
        assert_eq!(b.mode, Mode::List);
        b.press(Press::Back, 0, None, "RED");
        assert!(!b.open && b.just_closed);
    }
}

#[cfg(test)]
mod exp_share_line_tests {
    /// D-297 ES-4: while the EXP. SHARE row is ON an owned EXP. SHARE's Bag line says the team already shares; OFF it is
    /// FireRed's own description; other items are unchanged either way.
    #[test]
    fn an_owned_exp_share_says_the_team_already_shares() {
        let data = firered_native_prototype::core::Data::source();
        let (share, egg) = (data.ids["ITEM_EXP_SHARE"], data.ids["ITEM_LUCKY_EGG"]);
        assert_eq!(super::item_description(&data, share, true), super::EXP_SHARE_ON_LINE);
        assert!(super::item_description(&data, share, false).starts_with("An item to be held by a POK"));
        assert_eq!(super::item_description(&data, egg, true), super::item_description(&data, egg, false));
    }
}

#[cfg(test)]
mod order_and_sort_tests {
    use firered_native_prototype::core::{Bag, Data, Events};

    fn bag_with(data: &Data, names: &[&str]) -> Bag {
        let mut bag = Bag::default();
        let mut events = Events::default();
        for n in names {
            assert!(bag.add(data, &mut events, data.ids[&format!("ITEM_{n}")], 1), "{n}");
        }
        bag
    }
    fn names(data: &Data, bag: &Bag, pocket: usize) -> Vec<String> {
        let list: Vec<(u16, u16)> = bag.pockets[pocket].iter().filter(|s| s.holds()).map(|s| (s.item, s.quantity)).collect();
        super::sorted(data, bag, pocket, list).iter().map(|(id, _)| super::item_name(data, *id)).collect()
    }

    /// SELECT's move: the lifted item goes to its new place among the held ones, the others shift by one, the empty slots stay; the order is
    /// the slots', so it is the save's, and an older save (no notes) opens in the player's own order.
    #[test]
    fn select_moves_an_item_within_its_pocket_and_the_order_is_in_the_save() {
        let data = Data::source();
        let mut bag = bag_with(&data, &["POTION", "ANTIDOTE", "REVIVE", "ESCAPE_ROPE"]);
        assert_eq!(names(&data, &bag, 0), ["POTION", "ANTIDOTE", "REVIVE", "ESCAPE ROPE"]);
        assert!(bag.move_held(0, 0, 2));
        assert_eq!(names(&data, &bag, 0), ["ANTIDOTE", "REVIVE", "POTION", "ESCAPE ROPE"], "the others shift up");
        assert!(bag.move_held(0, 3, 0));
        assert_eq!(names(&data, &bag, 0), ["ESCAPE ROPE", "ANTIDOTE", "REVIVE", "POTION"]);
        assert!(!bag.move_held(0, 0, 9) && !bag.move_held(9, 0, 1), "a place that is not there");
        // A hole (an item used up) stays a hole: the held ones move among themselves.
        let revive = data.ids["ITEM_REVIVE"];
        assert!(bag.remove(&data, revive, 1));
        assert!(bag.move_held(0, 2, 0));
        assert_eq!(names(&data, &bag, 0), ["POTION", "ESCAPE ROPE", "ANTIDOTE"]);
        // The save keeps the order, the notes and each pocket's sort; a save from before has none and loads.
        bag.meta.sort[0] = 3;
        let json = serde_json::to_string(&bag).unwrap();
        let back: Bag = serde_json::from_str(&json).unwrap();
        assert_eq!(back.pockets[0].iter().map(|s| s.item).collect::<Vec<_>>(), bag.pockets[0].iter().map(|s| s.item).collect::<Vec<_>>());
        assert_eq!(back.meta, bag.meta);
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old.as_object_mut().unwrap().remove("meta");
        let old: Bag = serde_json::from_value(old).unwrap();
        assert_eq!(old.meta, Default::default());
        assert_eq!(names(&data, &old, 0), ["POTION", "ESCAPE ROPE", "ANTIDOTE"], "an older save is in its own order");
    }

    /// The TEACHY TV's demonstration bag is drawn in place of the player's, and the player's own never changes: every frame of both lessons, and after the demo's
    /// exit, the session's bag is what it was (so a save at any moment writes the player's items, never the demo's).
    #[test]
    fn the_demonstration_bag_never_touches_the_players_bag() {
        use super::{end_demo, show_demo, BagScreen, Mode};
        use super::super::teachy_tv::Lesson;
        use super::super::teachy_tv_bag::Demo;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let mut session = super::super::persistence::Session::open(Default::default(), false, &mut game, &world);
        let own = session.data.ids["ITEM_REVIVE"];
        {
            let super::super::persistence::Session { data, state, .. } = &mut session;
            state.bag.add(data, &mut state.events, own, 3);
        }
        let saved = |s: &super::super::persistence::Session| serde_json::to_string(&s.state.bag).unwrap();
        let before = saved(&session);
        for lesson in [Lesson::Tms, Lesson::Register] {
            let mut bag = BagScreen::default();
            let mut demo = Demo::new(lesson).unwrap();
            for _ in 0..800 {
                demo.tick();
                show_demo(&mut bag, demo.view(), &session.data);
                assert_eq!(saved(&session), before, "{lesson:?}: the player's bag stands as it was while the demonstration shows");
                let drawn = bag.demo.as_ref().unwrap();
                assert!(drawn.iter().flatten().all(|(id, _)| *id != own), "the demo's rows never hold the player's items");
                assert_eq!(drawn.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 3, 4], "the three pockets and the four TMs of the TM CASE");
                if demo.done() {
                    break;
                }
            }
            end_demo(&mut bag);
            assert!(!bag.open && bag.demo.is_none() && bag.mode == Mode::List && bag.just_closed, "the screen closes at the end");
            assert_eq!(saved(&session), before, "{lesson:?}: and after the exit");
            // B (or the TV closing) ends it anywhere in the middle too
            let mut bag = BagScreen::default();
            let mut demo = Demo::new(lesson).unwrap();
            for _ in 0..250 {
                demo.tick();
            }
            show_demo(&mut bag, demo.view(), &session.data);
            end_demo(&mut bag);
            assert!(!bag.open && bag.demo.is_none());
            assert_eq!(super::items(&session, 1), super::items(&session, 1));
            assert_eq!(saved(&session), before, "{lesson:?}: an exit in the middle too");
        }
    }

    /// The TM CASE of the TMs lesson: the game's own TM CASE list (pocket 3) with the demo's four TMs, the cursor where the script puts it, and the player's TMs left alone.
    #[test]
    fn the_tm_case_shows_the_demos_four_tms_and_follows_the_script() {
        use super::{show_tm_case, BagScreen};
        use super::super::teachy_tv_bag::{TmCase, TmEvent, TM_ROWS};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let mut session = super::super::persistence::Session::open(Default::default(), false, &mut game, &world);
        let own = session.data.ids["ITEM_TM39"];
        {
            let super::super::persistence::Session { data, state, .. } = &mut session;
            state.bag.add(data, &mut state.events, own, 1);
        }
        let saved = |s: &super::super::persistence::Session| serde_json::to_string(&s.state.bag).unwrap();
        let before = saved(&session);
        let mut bag = BagScreen::default();
        let mut tm = TmCase::new();
        show_tm_case(&mut bag, tm.cursor, tm.shaded(), &session.data);
        assert!(bag.demo_shade, "shaded at the start");
        let rows = bag.demo.clone().unwrap();
        assert_eq!(bag.pocket, firered_native_prototype::tm_case::TM_POCKET);
        assert_eq!(rows[3].iter().map(|r| r.0).collect::<Vec<_>>(), TM_ROWS.iter().map(|n| session.data.ids[*n]).collect::<Vec<_>>(), "TM01, TM03, TM09, TM35");
        assert!(rows[3].iter().all(|r| r.0 != own), "not the player's TM39");
        assert_eq!(bag.cursors[3], 0, "on the first");
        let mut seen = Vec::new();
        let mut shades = Vec::new();
        for _ in 0..1500 {
            let e = tm.tick();
            if e == TmEvent::Moved {
                show_tm_case(&mut bag, tm.cursor, tm.shaded(), &session.data);
                seen.push(bag.cursors[3]);
                shades.push(bag.demo_shade);
            }
            if matches!(e, TmEvent::Say(_)) {
                tm.ack();
            }
            assert_eq!(saved(&session), before, "the player's bag stands");
            if tm.done() {
                break;
            }
        }
        assert_eq!(seen, [1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0], "the cursor goes down the four and back up, twice");
        assert_eq!(shades, [true, true, true, true, true, true, false, false, false, false, false, false], "the window is dark for the first six moves (before the first text is closed) and light for the second six");
        super::end_demo(&mut bag);
        assert!(!bag.open && bag.demo.is_none() && !bag.demo_shade);
    }

    /// What the screen is set to at each act of the TMs lesson: the pocket, the cursor, the item menu and its cursor.
    #[test]
    fn the_screen_follows_the_tms_demonstration_act_by_act() {
        use super::{show_demo, BagScreen, Mode};
        use super::super::teachy_tv::Lesson;
        use super::super::teachy_tv_bag::Demo;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let session = super::super::persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut bag = BagScreen::default();
        let mut demo = Demo::new(Lesson::Tms).unwrap();
        let mut at = |frames: u32, bag: &mut BagScreen, demo: &mut Demo| {
            for _ in 0..frames {
                demo.tick();
            }
            show_demo(bag, demo.view(), &session.data);
            (bag.pocket, bag.cursors[bag.pocket], bag.mode.clone())
        };
        assert_eq!(at(102, &mut bag, &mut demo), (0, 0, Mode::List), "ITEMS, the POTION");
        assert_eq!(at(1, &mut bag, &mut demo), (1, 0, Mode::List), "KEY ITEMS at frame 102");
        assert_eq!(at(102, &mut bag, &mut demo), (1, 1, Mode::List), "the TM CASE at 204");
        assert_eq!(at(102, &mut bag, &mut demo), (1, 1, Mode::Actions(0)), "its menu at 306");
        let rows = bag.demo.clone().unwrap();
        assert_eq!(rows[1], [(session.data.ids["ITEM_TEACHY_TV"], 1), (session.data.ids["ITEM_TM_CASE"], 1)], "the key items of the demonstration bag");
        assert_eq!(rows[2][0], (session.data.ids["ITEM_POKE_BALL"], 5));
    }

    /// SELECT through the real path (`reorder`, the one the game's keys reach): it lifts the item under the cursor, the arrows carry it, A
    /// puts it down; B puts it back where it came from; a sort other than the player's order refuses SELECT; X cycles the sorts per pocket and
    /// the cursor stays on its item.
    #[test]
    fn select_lifts_the_arrows_carry_and_b_puts_it_back() {
        use super::{reorder, BagScreen, Mode};
        use bevy::prelude::{ButtonInput, KeyCode};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "route8");
        let mut session = super::super::persistence::Session::open(Default::default(), false, &mut game, &world);
        for n in ["POTION", "ANTIDOTE", "REVIVE"] {
            let id = session.data.ids[&format!("ITEM_{n}")];
            let super::super::persistence::Session { data, state, .. } = &mut session;
            state.bag.add(data, &mut state.events, id, 1);
        }
        let order = |s: &super::super::persistence::Session| super::items(s, 0).iter().map(|(id, _)| super::item_name(&s.data, *id)).collect::<Vec<_>>();
        let start = order(&session);
        let mut bag = BagScreen::default();
        bag.open_bag();
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut tap = |bag: &mut BagScreen, session: &mut super::super::persistence::Session, key: KeyCode| {
            keys.clear();
            keys.press(key);
            let used = reorder(bag, session, &keys);
            keys.release(key);
            used
        };
        // Lift the first, carry it two places down, put it down with A.
        assert!(tap(&mut bag, &mut session, super::super::team_screen::SELECT_KEY));
        assert_eq!(bag.moving, Some(0));
        assert!(tap(&mut bag, &mut session, KeyCode::ArrowDown) && tap(&mut bag, &mut session, KeyCode::ArrowDown));
        assert_eq!(bag.cursors[0], 2);
        assert!(tap(&mut bag, &mut session, KeyCode::Space));
        assert_eq!(bag.moving, None);
        let moved = order(&session);
        let mut want = start.clone();
        let first = want.remove(0);
        want.insert(2, first);
        assert_eq!(moved, want, "the first item is now third");
        // Lift it again and press B: it goes back where it was lifted from.
        assert!(tap(&mut bag, &mut session, super::super::team_screen::SELECT_KEY));
        assert!(tap(&mut bag, &mut session, KeyCode::ArrowUp));
        assert!(tap(&mut bag, &mut session, KeyCode::Escape));
        assert_eq!((order(&session), bag.cursors[0], bag.moving), (moved.clone(), 2, None));
        // X cycles the sort, the cursor stays on its item, and SELECT refuses a sort that is not the player's order.
        let on = moved[2].clone();
        assert!(tap(&mut bag, &mut session, KeyCode::KeyX));
        assert_eq!(session.state.bag.meta.sort[0], 1);
        assert_eq!(super::item_name(&session.data, super::items(&session, 0)[bag.cursors[0]].0), on, "the cursor stays on its item");
        assert!(tap(&mut bag, &mut session, super::super::team_screen::SELECT_KEY));
        assert!(matches!(bag.mode, Mode::Message(_)) && bag.moving.is_none(), "SELECT refuses while a sort is on");
        // The other pockets keep their own sort.
        assert_eq!(session.state.bag.meta.sort[1], 0);
    }

    /// X's sorts: recently got and last used are the newest first (an item with no note keeps its place after those that have one), name is
    /// alphabetical, type groups by use then name; none of them touches the slots.
    #[test]
    fn the_sorts_show_the_pocket_in_each_order_and_leave_the_slots_alone() {
        let data = Data::source();
        let mut bag = bag_with(&data, &["POTION", "ANTIDOTE", "REVIVE", "ESCAPE_ROPE"]);
        let slots: Vec<u16> = bag.pockets[0].iter().map(|s| s.item).collect();
        bag.meta.sort[0] = 1;
        assert_eq!(names(&data, &bag, 0), ["ESCAPE ROPE", "REVIVE", "ANTIDOTE", "POTION"], "the last got first");
        // Using the POTION puts it first under "last used"; the others never used keep the player's order after it.
        let potion = data.ids["ITEM_POTION"];
        assert!(bag.add(&data, &mut Events::default(), potion, 1));
        assert!(bag.remove(&data, potion, 1));
        bag.meta.sort[0] = 2;
        assert_eq!(names(&data, &bag, 0), ["POTION", "ANTIDOTE", "REVIVE", "ESCAPE ROPE"]);
        bag.meta.sort[0] = 3;
        assert_eq!(names(&data, &bag, 0), ["ANTIDOTE", "ESCAPE ROPE", "POTION", "REVIVE"]);
        bag.meta.sort[0] = 4;
        let by_type = names(&data, &bag, 0);
        assert_eq!(by_type.len(), 4);
        assert!(by_type.iter().position(|n| n == "POTION") < by_type.iter().position(|n| n == "REVIVE") || by_type.iter().position(|n| n == "REVIVE") < by_type.iter().position(|n| n == "POTION"));
        assert_eq!(bag.pockets[0].iter().map(|s| s.item).collect::<Vec<_>>(), slots, "a sort never moves a slot");
        assert_eq!(super::SORT_FIRST.lines().count(), 2);
    }
}
