//! The field's own look (D-102): the place as a chip at the top left, a prompt bar along the bottom with
//! the keys a player needs while walking (move, run, talk, menu, team, and look when the camera follows
//! the mouse or stick), named for the device in use (D-47), and, in Free play, the map's hint as a help
//! line for six seconds after entering a map. The text box (main.rs `hud`) shows only while there is
//! something to read; the bar and the hint step aside while it does. F1, or a tap of View, hides the chip,
//! the bar and the hint together. The rest of the game's keys live in OPTION, its CONTROLS group and the
//! README. Where the old box's lines went: the game speed badge stays at the top right and its hint
//! ("Game speed 2x...") shows in the text box; saving, "I'm stuck" and errors show in the text box as
//! notices; the starter choice and the start question are things to read, so they use the text box.
use super::gamepad::Pad;
use firered_native_prototype::choice_list::ChoiceList;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Fonts};
use super::{Preferences, Simulation};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;

/// How long the map's hint shows after entering a map.
pub(super) const HINT_SECS: f32 = 6.;

/// The field's dialogue box printer (TEXT SPEED): FireRed's printer (talk.rs `Typed`) on the page the box shows, kept in one place that every
/// system which must agree with the box reads. The hud prints with it; the field's script and the item PC turn a page only once it is printed
/// (field_screen::update), as the player's press does (main.rs `input`); the person spoken to talks while it prints (models.rs); the talk
/// stills read it. Those systems run before the hud in the frame, so they see the box as it was last drawn: what the player sees when pressing.
#[derive(Resource, Default)]
pub(super) struct BoxPrinter {
    typed: firered_native_prototype::talk::Typed,
    /// Which message is on the box: one script text, its pages as the field gave them, is one message with one printer (AddTextPrinter).
    serial: u64,
    pages: Vec<String>,
    /// The field's message count when the message on the box began (`Field::messages`).
    message: u64,
    /// The page of the message on the box.
    index: usize,
    /// The printer has not yet typed the whole page (the letters still to come; not IsTextPrinterActive, which stays up to the message's end), and the letters on the box of the page's letters; nothing while no
    /// dialogue is shown.
    printing: bool,
    progress: (usize, usize),
}

impl BoxPrinter {
    /// Whether the box is still printing its page: a press then only speeds it up (text.c), it never turns the page.
    pub(super) fn printing(&self) -> bool {
        self.printing
    }
    /// The letters on the box, and the page's letters.
    pub(super) fn progress(&self) -> (usize, usize) {
        self.progress
    }
    /// Prints page `index` of the dialogue `pages`, shown on the box as `page` (its speaker's name taken off), for `dt` seconds of the field's
    /// clock at TEXT SPEED `speed`; `new_press`/`held` are A or B (JOY_NEW / JOY_HELD). Other pages than the last ones printed are a new
    /// message. Returns what is on the box.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn print(&mut self, pages: &[String], index: usize, page: &str, dt: f32, speed: u8, new_press: bool, held: bool) -> String {
        self.print_message(0, pages, index, page, dt, speed, new_press, held)
    }
    /// `print`, with the field's message count: a count that has moved is a new message even where the pages are the same ones again (the same
    /// text shown twice in a row, the same item PC line twice), as AddTextPrinter is called again for each.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn print_message(&mut self, message: u64, pages: &[String], index: usize, page: &str, dt: f32, speed: u8, new_press: bool, held: bool) -> String {
        // The press that turned the page was the printed page's answer (text.c RENDER_STATE_CLEAR's TextPrinterWaitWithDownArrow takes it);
        // JOY_NEW is over by the next page's first frame, so it does not speed the next page up.
        let turned = self.pages == pages && index != self.index;
        if self.pages != pages || self.message != message {
            self.serial += 1;
            self.pages = pages.to_vec();
            self.message = message;
        }
        self.index = index;
        let printed = self.typed.show(self.serial, index, page, dt, speed, new_press && !turned, held);
        self.printing = !self.typed.done();
        self.progress = self.typed.progress();
        printed
    }
    /// No dialogue on the box: the next one shown is a new message.
    pub(super) fn clear(&mut self) {
        self.pages.clear();
        self.printing = false;
        self.progress = (0, 0);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    /// Chip, bar and hint are on screen at all (no screen over the field, not hidden with F1 / View).
    pub visible: bool,
    /// A script's list stands over the field (open or suspended): the place name is not drawn under a menu (LP-4a).
    pub list: bool,
    pub place: String,
    /// The prompt bar's items; empty while the text box has something to read.
    pub prompts: Vec<(String, String)>,
    pub hint: Option<String>,
    /// The lift's current-floor window (DrawElevatorCurrentFloorWindow): the floor it names, at the top right as FireRed's is.
    pub floor: Option<String>,
    /// The money box and the coins box a script has up (showmoneybox, showcoinsbox), with what they hold.
    pub money: Option<u32>,
    pub coins: Option<u16>,
    /// The berry powder vendor's POWDER window, with the powder the player holds.
    pub powder: Option<u32>,
    /// The sun or the moon beside the place name (TD-14), none under ALWAYS DAY.
    pub mark: Option<Icon>,
    /// D-565: SELECT's picker while it is open: the name of the item on each of the D-pad's up, right, down and left (none where nothing is).
    pub picker: Option<[Option<String>; 4]>,
}

#[derive(Resource, Default)]
pub(super) struct FieldHud {
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    /// The map last entered and when (real seconds), for the hint.
    map: String,
    entered: f32,
    /// D-565: the party the ride hint was last worked out for (`ride_field::party_key`), and whether any of it could carry him: the hint is
    /// worked out again only when the party changes, never every frame.
    ride_party: Option<Vec<(u16, u8, bool)>>,
    ride_ok: bool,
}

/// The map's hint in Free play: only where there is something true to say.
pub(super) fn hint(s: &Simulation) -> Option<&'static str> {
    let map = s.world.map(&s.game.map);
    if map.indoor {
        Some("Explore the rooms. Doors and stairs connect the original maps.")
    } else if s.game.map == "route1" {
        Some("South: Pallet Town. Talk to the Mart clerk. Jump ledges heading south.")
    } else if s.game.map == "pallet" {
        Some("North: Route 1. Enter the houses and lab. Read signs and talk to neighbours.")
    } else {
        None
    }
}

/// The prompt bar's items while walking. `ride`: None where riding is not allowed (no item), Some(false) on foot (the ride button: a
/// rides, D-565: only that), Some(true) while he rides (the same button gets off).
pub(super) fn prompts(pad_ui: bool, pad: &Pad, look: bool, ride: Option<bool>, shoes: bool) -> Vec<(String, String)> {
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let mut v = if pad_ui {
        vec![p("L-stick", "MOVE"), p(pad.name(Gb::East), "RUN"), p(pad.name(Gb::South), "TALK"), p(pad.name(Gb::Start), "MENU"), p(pad.name(Gb::West), "TEAM")]
    } else {
        vec![p("WASD", "MOVE"), p("Shift", "RUN"), p("Space", "TALK"), p("Enter", "MENU"), p("T", "TEAM")]
    };
    // FireRed has no run prompt: the aide's words are its only hint, so the bar names RUN once the RUNNING SHOES are his.
    if !shoes {
        v.retain(|(_, a)| a != "RUN");
    }
    if let Some(riding) = ride {
        let action = if riding { "GET OFF" } else { "RIDE" };
        v.push(if pad_ui { p(pad.name(Gb::North), action) } else { p("X", action) });
    }
    if look {
        v.push(if pad_ui { p("R-stick", "LOOK") } else { p("Mouse", "LOOK") });
    }
    // D-1271: the screen switch is on the bar like MENU and the rest: the first of the working keys, or holding View, as the pages say it.
    v.push(if pad_ui { p(&format!("Hold {}", pad.name(Gb::Select)), FULLSCREEN_ACTION) } else { p(&super::bindings::key_name(super::bindings::FULLSCREEN[0]), FULLSCREEN_ACTION) });
    v
}
/// The prompt bar's name for the screen switch.
pub(super) const FULLSCREEN_ACTION: &str = "FULLSCREEN";

/// The prompt bar's items while a list is open (LP-6): Choose, and Back only when B is allowed, read from the list's own
/// state and named for the device in use (D-103). None while no list takes input.
pub(super) fn list_items(choice: Option<&ChoiceList>, pad_ui: bool, pad: &Pad) -> Option<Vec<(String, String)>> {
    let hints = choice.map(ChoiceList::hints).filter(|h| h.choose)?;
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (a, b) = if pad_ui { (pad.name(Gb::South), pad.name(Gb::East)) } else { (super::prompt_keys::OK, super::prompt_keys::BACK) };
    let mut items = vec![p(a, "CHOOSE")];
    if hints.back {
        items.push(p(b, "BACK"));
    }
    Some(items)
}

/// The button a line waiting for its press names, for the device in use: the controller's A (its own name for it), or Space.
/// The prompt bar's Continue and the box's corner cue (ui_parts::wait_cue) both show it.
pub(super) fn confirm_key(pad_ui: bool, pad: &Pad) -> String {
    if pad_ui { pad.name(Gb::South).to_string() } else { "Space".to_string() }
}

/// A line the text box shows while someone speaks, and the prompt bar's items for it: Continue, or, while a list is open
/// under the text, the list's own (`list_items`), named for the device in use (D-103).
pub(super) fn reading(line: &str, pad_ui: bool, pad: &Pad, choice: Option<&ChoiceList>) -> (String, Vec<(String, String)>) {
    let items = list_items(choice, pad_ui, pad).unwrap_or_else(|| vec![(confirm_key(pad_ui, pad), "CONTINUE".to_string())]);
    (line.trim_end().to_string(), items)
}

/// The speaker's chip and the body of one shown page. FireRed's lines carry their speaker as a prefix ("{RIVAL}: ..." resolves to "GARY: ...",
/// "MOM: ..."): a page that starts with "<NAME>: " takes NAME as its chip and drops the prefix from the body, so the speaker is shown once.
/// A chip that is FireRed's default rival or player name (the map's person is named BLUE or RED) shows the save's own name instead; a page
/// with no prefix keeps the script's speaker.
pub(super) fn speaker_split(chip: &str, line: &str, player: &str, rival: &str) -> (String, String) {
    use firered_native_prototype::core::{DEFAULT_PLAYER_NAME, DEFAULT_RIVAL_NAME};
    let own = |name: &str| -> String {
        if name == DEFAULT_RIVAL_NAME { rival.to_string() } else if name == DEFAULT_PLAYER_NAME { player.to_string() } else { name.to_string() }
    };
    if let Some((prefix, rest)) = line.split_once(": ") {
        let name_like = !prefix.is_empty()
            && prefix.chars().count() <= 12
            && !prefix.contains('\n')
            && (prefix == player || prefix == rival || prefix.chars().all(|c| c.is_uppercase() || c.is_ascii_digit() || matches!(c, ' ' | '-' | '.' | '\'')));
        if name_like {
            return (own(prefix), rest.to_string());
        }
    }
    (own(chip), line.to_string())
}

/// TD-14: the mark for the hour the game is kept by now (the game's clock or the PC's); none under ALWAYS DAY. The hidden `--hour` switch
/// writes the game's clock, so a picture run shows the mark of the hour it holds.
fn day_mark(session: &super::persistence::Session) -> Option<Icon> {
    use firered_native_prototype::daynight::{self, DayNight, Mark};
    let mode = session.state.rules().day_night();
    let pc = if mode == DayNight::PcClock { super::persistence::pc_clock_secs() } else { 0 };
    daynight::mark(mode, daynight::hour(mode, session.state.day_time, pc)).map(|m| match m {
        Mark::Sun => Icon::Sun,
        Mark::Moon => Icon::Moon,
    })
}

/// Draws the chip, the bar and the hint over the field.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut hud: ResMut<FieldHud>,
    (p, s, session, field, pad): (Res<Preferences>, Res<Simulation>, Res<super::persistence::Session>, Res<super::field_screen::Field>, Res<Pad>),
    (menu, team, bag, card, dex, battle, boxes): (
        Res<super::start_menu::StartMenu>,
        Res<super::team_screen::Team>,
        Res<super::bag_screen::BagScreen>,
        Res<super::trainer_card::TrainerCard>,
        Res<super::pokedex_screen::PokedexScreen>,
        Res<super::battle_screen::Screen>,
        Res<super::boxes_screen::BoxesScreen>,
    ),
    (fonts, icons, time): (Option<Res<Fonts>>, Option<Res<Icons>>, Res<Time<Real>>),
    shop: Res<super::shop_screen::ShopScreen>,
    (catalog, picker): (Option<Res<super::models::Catalog>>, Res<super::ride_field::SelectPicker>),
) {
    let hud = &mut *hud;
    // D-565: the ride hint reads RIDE only while the party holds a Pokemon that could carry him; worked out when the party changes.
    let key = super::ride_field::party_key(&session.state.party);
    if hud.ride_party.as_ref() != Some(&key) {
        if let Some(catalog) = &catalog {
            hud.ride_ok = super::ride_field::any_rideable(&session.data, &|dex| catalog.land_mount(dex).map(|r| r.speed), &session.state.party);
            hud.ride_party = Some(key);
        }
    }
    if hud.map != s.game.map {
        hud.map = s.game.map.clone();
        hud.entered = time.elapsed_secs();
    }
    let screen_over = p.menu || p.title || menu.open || team.open || bag.open || card.open || dex.open || battle.active || boxes.open || shop.shop.open;
    let visible = !screen_over && !p.hud_hidden;
    let free = super::field_free(&p, &s, &session, &field);
    let pad_ui = pad.shows_pad();
    // While someone speaks the bar carries Continue or the answers, under the box, even with F1.
    let speaking = s
        .game
        .dialogue
        .as_ref()
        .filter(|_| !screen_over && field.waits_for_button())
        .map(|(_, lines, i)| reading(&lines[*i], pad_ui, &pad, field.choice()).1)
        .or_else(|| list_items(field.choice(), pad_ui, &pad).filter(|_| !screen_over));
    let shown = Shown {
        visible,
        list: field.choice().is_some(),
        place: super::start_menu::place(&s),
        prompts: match speaking {
            Some(items) => items,
            None if visible && free => {
                let ride = (s.game.mount.is_some() || (hud.ride_ok && s.game.can_ride_here(&s.world))).then_some(s.game.mount.is_some());
                let mut items = prompts(pad_ui, &pad, p.third_person, ride, s.game.running_shoes);
                // A flyer under him: the ride button rises and lands (flight.rs FL-6).
                if let Some(word) = firered_native_prototype::flight::prompt(&s.game, &s.world) {
                    if let Some(item) = items.iter_mut().find(|(_, action)| action == "GET OFF") {
                        item.1 = word.to_string();
                    }
                }
                items
            }
            None => Vec::new(),
        },
        hint: hint(&s)
            .filter(|_| visible && free && !p.field_scripts && time.elapsed_secs() - hud.entered < HINT_SECS)
            .map(str::to_string),
        floor: field.lift_floor.filter(|_| !screen_over).map(str::to_string),
        money: field.money_box.then_some(session.state.money).filter(|_| !screen_over),
        coins: field.coins_box.then_some(session.state.coins).filter(|_| !screen_over),
        powder: field.powder_box.then_some(session.state.berry_powder).filter(|_| !screen_over),
        mark: day_mark(&session),
        picker: picker.open.then(|| {
            let name = |i: usize| picker.items.get(i).map(|id| super::bag_screen::item_name(&session.data, *id));
            [name(0), name(1), name(2), name(3)]
        }),
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let state = format!("{shown:?}");
    if hud.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = hud.root.take() {
        c.entity(root).despawn();
    }
    hud.drawn = Some(state);
    hud.shown = shown.clone();
    if !shown.visible && shown.prompts.is_empty() && shown.floor.is_none() && shown.money.is_none() && shown.coins.is_none() && shown.powder.is_none() {
        return;
    }
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(t::FIELD_HUD_Z),
        ))
        .with_children(|root| {
            if shown.visible && !shown.list {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(t::MARGIN), top: px(t::FIELD_CHIP_TOP), ..default() })
                    .with_children(|x| parts::info_chip_marked(x, &kit, Icon::Place, &shown.place, None, shown.mark));
            }
            if let Some(floor) = &shown.floor {
                root.spawn(Node { position_type: PositionType::Absolute, right: px(t::MARGIN), top: px(t::FIELD_CHIP_TOP), ..default() })
                    .with_children(|x| parts::info_chip(x, &kit, Icon::Place, &format!("Now on: {floor}"), None));
            }
            // The boxes a script put up, one under the other below the place chip: the money box, then the coins box.
            if shown.money.is_some() || shown.coins.is_some() || shown.powder.is_some() {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: px(t::MARGIN),
                    top: px(t::FIELD_CHIP_TOP + t::CHIP_H + 8.),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8.),
                    ..default()
                })
                .with_children(|x| {
                    if let Some(m) = shown.money {
                        parts::info_chip(x, &kit, Icon::Coin, &firered_native_prototype::money(m), None);
                    }
                    if let Some(c) = shown.coins {
                        parts::info_chip(x, &kit, Icon::Coin, &format!("{c} COINS"), None);
                    }
                    // DrawPlayerPowderAmount (berry_powder.c 100-106): "POWDER" and the amount, five digits right aligned.
                    if let Some(p) = shown.powder {
                        parts::info_chip(x, &kit, Icon::Coin, &format!("POWDER {p:>5}"), None);
                    }
                });
            }
            // D-565: SELECT's picker, the D-pad's four directions around the middle of the screen.
            if let Some(names) = &shown.picker {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: percent(50.),
                    top: percent(45.),
                    margin: UiRect { left: px(-160.), top: px(-90.), ..default() },
                    width: px(320.),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(8.),
                    ..default()
                })
                .with_children(|x| {
                    let chip = |x: &mut ChildSpawnerCommands, arrow: &str, name: &Option<String>| {
                        if let Some(n) = name {
                            parts::info_chip(x, &kit, Icon::Place, &format!("{arrow} {n}"), None);
                        }
                    };
                    chip(x, "UP", &names[0]);
                    x.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(24.), ..default() }).with_children(|r| {
                        chip(r, "LEFT", &names[3]);
                        chip(r, "RIGHT", &names[1]);
                    });
                    chip(x, "DOWN", &names[2]);
                });
            }
            if let Some(h) = &shown.hint {
                parts::help_line(root, &kit, h);
            }
            if !shown.prompts.is_empty() {
                let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
                parts::prompt_bar(root, &kit, &pr);
            }
        })
        .id();
    hud.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::speaker_split;

    /// The owner's photo (S.S. ANNE 2F): the chip said BLUE and the text "GARY: Bonjour!" for a rival named GARY. A prefixed page gives its
    /// name as the chip with the body free of it; a page without keeps the script's speaker; the default names show the save's.
    #[test]
    fn the_speaker_is_shown_once_and_by_the_saves_names() {
        let table: [(&str, &str, &str, &str); 7] = [
            ("BLUE", "GARY: Bonjour!\nASH!", "GARY", "Bonjour!\nASH!"),
            ("BLUE", "Bonjour!\nASH!", "GARY", "Bonjour!\nASH!"),
            ("MOM", "MOM: Right.\nAll boys leave home.", "MOM", "Right.\nAll boys leave home."),
            ("RED", "Hello there!", "ASH", "Hello there!"),
            ("OAK", "Ah, so you are ASH?", "OAK", "Ah, so you are ASH?"),
            ("BLUE", "ASH: Smell you later!", "ASH", "Smell you later!"),
            ("SAILOR", "It is a ship: big.", "SAILOR", "It is a ship: big."),
        ];
        for (chip, line, want_chip, want_body) in table {
            assert_eq!(speaker_split(chip, line, "ASH", "GARY"), (want_chip.to_string(), want_body.to_string()), "{line}");
        }
    }

    /// The census's one rule, over some script strings and a way to split a page into (chip, body): the pages checked, and the bodies that start
    /// with their own chip name.
    fn bodies_with_their_own_chip<'a>(texts: impl Iterator<Item = &'a String>, split: impl Fn(&str) -> (String, String)) -> (usize, Vec<String>) {
        let (mut checked, mut bad) = (0, Vec::new());
        for text in texts {
            let text = text.replace("{PLAYER}", "ASH").replace("{RIVAL}", "GARY");
            for page in text.split("\\p") {
                let page = page.replace("\\n", "\n");
                let (chip, body) = split(&page);
                assert!(!chip.is_empty());
                if body.starts_with(&format!("{chip}: ")) {
                    bad.push(format!("{chip}: {body}"));
                }
                checked += 1;
            }
        }
        (checked, bad)
    }

    /// A census over every script string: none shows a body that starts with its own chip name, whoever the rival and the player are.
    #[test]
    fn no_shown_body_starts_with_its_own_chip_name() {
        let field = firered_native_prototype::field::Data::source();
        let (checked, bad) = bodies_with_their_own_chip(field.texts.values(), |page| speaker_split("X", page, "ASH", "GARY"));
        assert!(bad.is_empty(), "{bad:#?}");
        assert!(checked > 1000, "{checked} pages");
    }

    /// W10 (the chip census's two cases): a line "ASH: Smell you later!" through the game's splitter has no body that starts with its chip (the
    /// census says 0); through a splitter that leaves the chip in the body, the census says more than 0.
    #[test]
    fn the_chip_census_says_zero_for_a_good_split_and_more_for_a_bad_one() {
        let texts = vec!["ASH: Smell you later!".to_string()];
        let (n, good) = bodies_with_their_own_chip(texts.iter(), |page| speaker_split("X", page, "ASH", "GARY"));
        assert!(n == 1 && good.is_empty(), "the game's own split: {good:?}");
        let (_, bad) = bodies_with_their_own_chip(texts.iter(), |page| ("ASH".to_string(), page.to_string()));
        assert_eq!(bad.len(), 1, "a split that leaves the chip in the body: the census must say so");
    }

    use super::*;

    #[test]
    fn the_bar_names_the_device_in_use() {
        let keys = prompts(false, &Pad::default(), true, None, true);
        assert_eq!(keys.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["MOVE", "RUN", "TALK", "MENU", "TEAM", "LOOK", "FULLSCREEN"]);
        // D-1271: the screen switch is on the bar: a working key on the keyboard (one of the pages' three), holding View on a pad.
        assert_eq!(keys.last().unwrap(), &("F11".to_string(), "FULLSCREEN".to_string()));
        assert!(super::super::bindings::FULLSCREEN.contains(&KeyCode::F11));
        let pad_bar = prompts(true, &Pad::default(), false, None, true);
        assert_eq!(pad_bar.last().unwrap(), &("Hold View".to_string(), "FULLSCREEN".to_string()));
        assert_eq!(pad_bar.last().unwrap().0, format!("Hold {}", Pad::default().name(Gb::Select)), "named as the pad names it");
        assert_eq!(keys[2].0, "Space");
        let buttons = prompts(true, &Pad::default(), false, None, true);
        assert_eq!(buttons.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["L-stick", "B", "A", "Menu", "X", "Hold View"]);
        for (g, _) in &buttons {
            assert!(super::super::gamepad::keyboard_keys_named(g).is_empty(), "{g}");
        }
        // The ride button where riding is allowed (D-261): X on the keyboard, Y on the controller; GET OFF while he rides.
        let riding = |pad_ui: bool, on: bool| prompts(pad_ui, &Pad::default(), false, Some(on), true).into_iter().find(|x| x.1 == "RIDE" || x.1 == "GET OFF").unwrap(); // D-1271: FULLSCREEN is now the bar's last item, so the ride item is found by name
        assert_eq!(riding(false, false), ("X".to_string(), "RIDE".to_string()));
        assert_eq!(riding(true, false), ("Y".to_string(), "RIDE".to_string()));
        assert_eq!(riding(true, true).1, "GET OFF");
    }

    /// LP-6: the bar's items come from the open list's state: Choose, and Back only where B answers; Continue when no list
    /// is open (or one is suspended); never read from a text's tail.
    #[test]
    fn a_speaking_line_puts_continue_or_the_open_lists_hints_in_the_bar() {
        use firered_native_prototype::choice_list::{ChoiceList, Lists, Opened, Press, Request, Row};
        let pad = Pad::default();
        let rows = |n: usize| (0..n).map(|i| Row { left: format!("row {i}"), right: String::new() }).collect::<Vec<_>>();
        let lists = Lists { multichoice: vec![firered_native_prototype::choice_list::Set { id: 0, name: "X".into(), rows: rows(2) }], list_menu: vec![] };
        let open = |flag| match ChoiceList::open(&Request::Multichoice { left: 0, top: 0, id: 0, default: 0, flag }, &lists).unwrap() {
            Opened::List(l) => l,
            Opened::Answer(_) => unreachable!(),
        };
        let b_ok = open(2);
        let (text, items) = reading("Heal?\n", true, &pad, Some(&b_ok));
        assert_eq!(text, "Heal?");
        assert_eq!(items, [("A".to_string(), "CHOOSE".to_string()), ("B".into(), "BACK".into())]);
        let (_, items) = reading("Heal?", false, &pad, Some(&b_ok));
        assert_eq!(items.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["CHOOSE", "BACK"]);
        let (_, items) = reading("Which?", true, &pad, Some(&open(1)));
        assert_eq!(items, [("A".to_string(), "CHOOSE".to_string())]);
        // Controller prompts name no keyboard key.
        for (g, _) in reading("x", true, &pad, Some(&b_ok)).1 {
            assert!(super::super::gamepad::keyboard_keys_named(&g).is_empty(), "{g}");
        }
        // A suspended list takes no input: the text is read on.
        let mut stopped = b_ok.clone();
        stopped.phase = firered_native_prototype::choice_list::Phase::Suspended;
        let _ = Press::Confirm;
        assert_eq!(reading("Hello!", false, &pad, Some(&stopped)), ("Hello!".to_string(), vec![("Space".to_string(), "CONTINUE".to_string())]));
        assert_eq!(reading("Hello!", false, &pad, None), ("Hello!".to_string(), vec![("Space".to_string(), "CONTINUE".to_string())]));
    }
}
