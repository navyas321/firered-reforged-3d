//! The HELP SYSTEM's screen (help_system.c), step H4, in this game's own look: the header, paper panels and the prompt bar of every screen. It draws what `help_flow::Flow` says (the welcome, the main topics, a
//! topic's questions, the answer's pages) and feeds it the keys (the controller's buttons arrive as the same keys, gamepad.rs). L or R in the field, and the START menu's
//! HELP row, open it (`open`); B in the main list closes it. The words are FireRed's (help_texts.rs).
use super::help_flow::{self as flow, Flow, Key, Know, Level, Step};
use super::persistence;
use super::gamepad::Pad;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self, Kit};
use super::ui_tokens::{self as t, Accent, Fonts, MENU_Z};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;

/// How many rows the submenu shows at once (FireRed's list shows seven).
const SHOWN: usize = 7;

/// FireRed's words round the list (strings.c: gString_Help in the corner, gText_HelpSystemControls_* under it; up/down is its D-pad sign).
const TITLE: &str = "HELP";
const PICK_OK_END: &str = "up/down: PICK  A: OK  B: END";
const PICK_OK_CANCEL: &str = "up/down: PICK  A: OK  B: CANCEL";

/// What the save tells the help system: flags and items by their C names.
pub(super) struct SaveKnows<'a>(pub &'a persistence::Session);
impl Know for SaveKnows<'_> {
    fn flag(&self, name: &str) -> bool {
        self.0.data.ids.get(name).is_some_and(|&id| self.0.state.events.flag_get(id))
    }
    fn item(&self, name: &str) -> bool {
        super::story_smoke::has_item(self.0, name)
    }
    fn any_hm(&self) -> bool {
        (1..=8).any(|n| super::story_smoke::has_item(self.0, &format!("ITEM_HM0{n}")))
    }
}

/// The screen: the flow while it is open, what was drawn, and whether the player has seen the welcome.
#[derive(Resource, Default)]
pub(super) struct HelpScreen {
    pub flow: Option<Flow>,
    pub seen_welcome: bool,
    /// Opened over a screen: it holds every key until it closes (`hold`).
    over: bool,
    root: Option<Entity>,
    drawn: Option<String>,
}

impl HelpScreen {
    /// Opens the help in `context` (help_system.rs), on the welcome the first time.
    pub(super) fn open(&mut self, context: u8) {
        self.over = false;
        self.flow = Some(Flow::open(context, !self.seen_welcome));
        self.seen_welcome = true;
    }
    pub(super) fn is_open(&self) -> bool {
        self.flow.is_some()
    }
}

/// What is shown: a title, the rows (the cursor's marked), and the body text of the welcome or the answer.
#[derive(Debug, PartialEq)]
pub(super) struct Shown {
    pub title: String,
    pub rows: Vec<(String, bool)>,
    pub body: String,
    pub footer: &'static str,
}

/// The window of `SHOWN` rows round the cursor.
pub(super) fn window(total: usize, cursor: usize) -> std::ops::Range<usize> {
    let start = cursor.saturating_sub(SHOWN - 1).min(total.saturating_sub(SHOWN));
    start..(start + SHOWN).min(total)
}

pub(super) fn shown(f: &Flow) -> Shown {
    match f.level {
        // BUG-60070986: the welcome is FireRed's Help_Text_Greetings (help_system.inc), not words of our own.
        Level::Welcome => Shown { title: TITLE.into(), rows: vec![], body: flow::pages(super::help_texts::HELP_TEXT_GREETINGS).join("\n"), footer: "A: NEXT" },
        Level::Main => {
            let rows = f.main().iter().enumerate().map(|(i, (_, label))| (label.to_string(), i == f.main_cursor)).collect();
            Shown { title: TITLE.into(), rows, body: String::new(), footer: PICK_OK_END }
        }
        Level::Submenu => {
            let all = f.sub();
            let rows = window(all.len(), f.sub_cursor).map(|i| (all[i].label.to_string(), i == f.sub_cursor)).collect();
            Shown { title: f.main().iter().find(|(t, _)| *t == f.topic).map_or(String::new(), |(_, l)| l.to_string()), rows, body: String::new(), footer: PICK_OK_CANCEL }
        }
        Level::Answer => {
            let (t, id) = f.answer.unwrap_or((0, 0));
            let pages = flow::pages(flow::answer_of(t, id));
            let footer = if f.page + 1 < pages.len() { "A: NEXT  B: CANCEL" } else { "A/B: CANCEL" };
            Shown { title: String::new(), rows: vec![], body: pages.get(f.page).cloned().unwrap_or_default(), footer }
        }
    }
}

/// FireRed's words with the Game Boy's buttons named as the player has them: L or R is the help's own key (or button), A is OK,
/// B is BACK (BUG-5e1a7bb8).
pub(super) fn keyed(words: &str, pad: Option<&Pad>) -> String {
    let (help, ok, back) = match pad {
        Some(p) => (p.name(Gb::RightTrigger2), p.name(Gb::South), p.name(Gb::East)),
        None => ("F", super::prompt_keys::OK, super::prompt_keys::BACK),
    };
    let kind = if pad.is_some() { "Button" } else { "Key" };
    let mut out = words.to_string();
    for (theirs, ours) in [("L or R", help), ("A", ok), ("B", back)] {
        // (a line may end between the letter and "Button")
        for gap in [" ", "\n"] {
            out = out.replace(&format!("the {theirs}{gap}Button"), &format!("the {ours}{gap}{kind}"));
        }
    }
    out
}

/// The prompt bar's pairs for a footer of FireRed's words ("up/down: PICK  A: OK  B: END").
pub(super) fn bar_items(footer: &str, pad: Option<&Pad>) -> Vec<(String, String)> {
    let glyph = |g: &str| -> String {
        match (g, pad) {
            ("up/down", Some(_)) => "D-pad".into(),
            ("up/down", None) => "Up / Down".into(),
            ("A", Some(p)) => p.name(Gb::South).into(),
            ("A", None) => super::prompt_keys::OK.into(),
            ("B", Some(p)) => p.name(Gb::East).into(),
            ("B", None) => super::prompt_keys::BACK.into(),
            ("A/B", Some(p)) => format!("{} / {}", p.name(Gb::South), p.name(Gb::East)),
            ("A/B", None) => format!("{} / {}", super::prompt_keys::OK, super::prompt_keys::BACK),
            (other, _) => other.into(),
        }
    };
    footer.split("  ").filter_map(|pair| pair.split_once(": ")).map(|(g, action)| (glyph(g), action.to_string())).collect()
}

/// The keys of the screen: up, down, A (Enter, Space, Z), B (Escape, Backspace, X).
fn key_of(k: KeyCode) -> Option<Key> {
    match k {
        KeyCode::ArrowUp => Some(Key::Up),
        KeyCode::ArrowDown => Some(Key::Down),
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::KeyZ => Some(Key::A),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::KeyX => Some(Key::B),
        _ => None,
    }
}

/// Opens the help when the START menu's HELP row was chosen: in the context of the map the player stands in (SetHelpContextForMap).
pub(super) fn open_from_menu(mut screen: ResMut<HelpScreen>, mut menu: ResMut<super::start_menu::StartMenu>, s: Res<super::Simulation>, session: Res<persistence::Session>) {
    // The field reads this to stand still while the help is up (after `input`, so the key that opened it is not also the help's first press).
    menu.help_showing = screen.is_open();
    if !std::mem::take(&mut menu.help_request) {
        return;
    }
    let map = s.world.map(&s.game.map);
    let tanoby = session.state.events.flag_get(firered_native_prototype::encounter::FLAG_SYS_UNLOCKED_TANOBY_RUINS);
    screen.open(super::help_system::context_for_map(&map.source, map.indoor, s.game.surf.is_some(), tanoby));
    menu.help_showing = true;
}

/// The HELP key that every screen leaves free (LT on a controller): the only one on the team's list, the OPTION panel and the naming screen, where
/// F and RT already do something (NICKNAME, FULLSCREEN, a letter).
pub(super) const HELP_KEY: KeyCode = KeyCode::F1;

/// The help's button over a screen: opens the help in that screen's context and takes the press. Returns whether it opened.
pub(super) fn open_over(screen: &mut HelpScreen, keys: &mut ButtonInput<KeyCode>, up: &super::help_system::Screens) -> bool {
    // on the team's list, the OPTION panel and a naming screen F and RT are the screen's own: the HELP key alone there
    let theirs = up.team_list || up.options || up.naming;
    let button = if keys.just_pressed(HELP_KEY) { HELP_KEY } else { super::team_screen::NICKNAME_KEY };
    if screen.is_open() || !keys.just_pressed(button) || (theirs && button != HELP_KEY) {
        return false;
    }
    let Some(context) = super::help_system::screen_context(up) else { return false };
    screen.open(context);
    screen.over = true;
    keys.clear_just_pressed(button);
    hold(screen, keys);
    true
}

/// Over a screen the help holds every key: what it did not use reaches nothing under it.
pub(super) fn hold(screen: &HelpScreen, keys: &mut ButtonInput<KeyCode>) {
    if screen.over && screen.is_open() {
        keys.reset_all();
    }
}

/// Feeds the open help the keys pressed this frame.
pub(super) fn input(mut screen: ResMut<HelpScreen>, mut keys: ResMut<ButtonInput<KeyCode>>, mut typed: ResMut<Messages<KeyboardInput>>, session: Res<persistence::Session>) {
    let know = SaveKnows(&session);
    // (the press that closes it is held too: the screen under it never sees it)
    let held = screen.over && screen.is_open();
    take_keys(&mut screen.flow, &mut keys, &know);
    if held {
        keys.reset_all();
        // a naming screen reads the typed letters themselves, not the keys held
        typed.clear();
    }
}

/// What is up over the field this frame (help_system::Screens), and the help's button over it (help_system.c's SetHelpContext calls in the screens).
#[allow(clippy::too_many_arguments)]
pub(super) fn over_screens(
    mut screen: ResMut<HelpScreen>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut typed: ResMut<Messages<KeyboardInput>>,
    p: Res<super::Preferences>,
    mut menu: ResMut<super::start_menu::StartMenu>,
    s: Res<super::Simulation>,
    session: Res<persistence::Session>,
    field: Res<super::field_screen::Field>,
    battle: Res<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    team: Res<super::team_screen::Team>,
    bag: Res<super::bag_screen::BagScreen>,
    boxes: Res<super::boxes_screen::BoxesScreen>,
    dex: Res<super::pokedex_screen::PokedexScreen>,
    card: Res<super::trainer_card::TrainerCard>,
    welcome: Res<super::welcome_screen::WelcomeScreen>,
) {
    use super::help_system as h;
    let waiting = battle.active && battle.battle.winner.is_none() && battle.learn.is_empty() && battle.use_next.is_none() && director.player.idle_or_done();
    // a battle that is not at the player's choice has no help, whatever is up
    if battle.active && !waiting {
        return;
    }
    let up = h::Screens {
        summary: match team.mode {
            super::team_screen::Mode::Summary(page) if team.open => Some(page),
            _ => None,
        },
        team_menu: team.open && matches!(team.mode, super::team_screen::Mode::Actions(_) | super::team_screen::Mode::ItemMenu(_) | super::team_screen::Mode::MailMenu(_) | super::team_screen::Mode::HmMenu(_)),
        bag: bag.open,
        pokedex: dex.open,
        card_back: card.open.then_some(card.back),
        save: menu.open && menu.asking.is_some(),
        boxes: boxes.open,
        item_pc: field.item_pc.is_some(),
        mailbox: {
            use firered_native_prototype::item_pc::Phase;
            field.item_pc.as_ref().is_some_and(|f| matches!(f.phase, Phase::Mailbox(..) | Phase::MailMenu(..) | Phase::MailMove(..) | Phase::MailRead(..) | Phase::MailGive(..)))
        },
        // "Which PC should be accessed?": the list up is the PC's own (pc_menu::menu), by its rows
        pc_menu: field.choice().is_some_and(|list| list.rows == firered_native_prototype::pc_menu::menu(&session.state).rows),
        home: s.world.map(&s.game.map).source.starts_with("PalletTown_PlayersHouse"),
        team_list: team.open && matches!(team.mode, super::team_screen::Mode::List),
        options: p.menu,
        naming: team.naming() || welcome.welcome.as_ref().is_some_and(|w| w.entry.is_some()),
        new_game: welcome.welcome.is_some(),
        battle: waiting.then(|| if battle.battle.safari.is_some() { h::SAFARI_BATTLE } else if battle.battle.double { h::TRAINER_BATTLE_DOUBLE } else if battle.battle.is_wild { h::WILD_BATTLE } else { h::TRAINER_BATTLE_SINGLE }),
    };
    if open_over(&mut screen, &mut keys, &up) {
        typed.clear();
        menu.help_showing = true;
    }
}

/// The open help takes the keys it uses and no one else sees them: a script's dialogue waiting for A (the help may open over one) never gets the press that
/// pages or closes the help. It runs first in the frame's chain, so what it takes is gone before the field reads the keys. Returns whether the help took any key.
pub(super) fn take_keys(flow: &mut Option<Flow>, keys: &mut ButtonInput<KeyCode>, know: &dyn Know) -> bool {
    let Some(f) = flow.as_mut() else { return false };
    let mut closed = false;
    let mut took = false;
    let pressed: Vec<KeyCode> = keys.get_just_pressed().copied().collect();
    for code in pressed {
        let Some(k) = key_of(code) else { continue };
        took = true;
        keys.clear_just_pressed(code);
        if !closed && f.press(k, know) == Step::Closed {
            closed = true;
        }
    }
    if closed {
        *flow = None;
    }
    took
}

/// Draws the help while it is open, takes it down when it closes.
pub(super) fn draw(mut c: Commands, mut screen: ResMut<HelpScreen>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>, pad: Option<Res<Pad>>) {
    let Some(f) = screen.flow.as_ref() else {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let view = shown(f);
    let pad = pad.as_deref().filter(|p| p.shows_pad());
    let body = keyed(&view.body, pad);
    let prompts = bar_items(view.footer, pad);
    let signature = format!("{view:?} {prompts:?}");
    if screen.drawn.as_deref() == Some(signature.as_str()) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let title = if view.title.is_empty() { TITLE } else { view.title.as_str() };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            BackgroundColor(t::PAPER_SOFT),
            GlobalZIndex(MENU_Z + 5),
            // a click on the help reaches nothing under it
            bevy::ui::FocusPolicy::Block,
        ))
        .with_children(|root| {
            ui_parts::header(root, &kit, Accent::Teal, Icon::Place, title, |_| {});
            let area = Node { flex_direction: FlexDirection::Column, margin: UiRect::all(px(t::MARGIN)), padding: UiRect::all(px(t::HELP_PAD)), row_gap: px(t::PROMPT_INNER_GAP), ..default() };
            ui_parts::panel(root, area, |panel| {
                for (label, on) in &view.rows {
                    let row = Node { padding: UiRect::axes(px(t::HELP_PAD), px(t::PROMPT_INNER_GAP)), ..default() };
                    let fill = if *on { Accent::Teal.fill().1 } else { t::PAPER };
                    let ink = if *on { kit.on_fill(Accent::Teal) } else { t::INK };
                    panel.spawn((row, BackgroundColor(fill), ui_parts::round(t::PANEL_RADIUS))).with_child(kit.text(t::BODY, label.clone(), ink));
                }
                if !body.is_empty() {
                    panel.spawn(kit.text(t::BODY, body.clone(), t::INK));
                }
            });
            let items: Vec<(&str, &str)> = prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            ui_parts::prompt_bar(root, &kit, &items);
        })
        .id();
    screen.root = Some(root);
    screen.drawn = Some(signature);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help_system as ctx;

    struct Nothing;
    impl Know for Nothing {
        fn flag(&self, _: &str) -> bool { false }
        fn item(&self, _: &str) -> bool { false }
        fn any_hm(&self) -> bool { false }
    }

    /// Help over a dialogue: a key the open help uses never reaches the script's dialogue (the field reads the keys after), also the key that closes it; a key it does not use
    /// is left for the game.
    #[test]
    fn a_key_pressed_while_the_help_is_open_never_reaches_the_script() {
        let mut s = HelpScreen::default();
        s.open(ctx::OVERWORLD);
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Space);
        keys.press(KeyCode::KeyW);
        assert!(take_keys(&mut s.flow, &mut keys, &Nothing));
        assert!(!keys.just_pressed(KeyCode::Space), "A was the help's: the script's dialogue does not see it");
        assert!(keys.just_pressed(KeyCode::KeyW), "a key the help does not use stays");
        // B closes it at once; that press is the help's too.
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Escape);
        assert!(take_keys(&mut s.flow, &mut keys, &Nothing));
        assert!(!keys.just_pressed(KeyCode::Escape));
        // Closed for good: the next press is the game's.
        s.flow = None;
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Space);
        assert!(!take_keys(&mut s.flow, &mut keys, &Nothing));
        assert!(keys.just_pressed(KeyCode::Space), "no help up: the script gets A");
    }

    #[test]
    fn the_help_opens_over_a_screen_and_the_screen_sees_no_key_while_it_is_up() {
        let bag = ctx::Screens { bag: true, ..Default::default() };
        let mut s = HelpScreen::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(crate::team_screen::NICKNAME_KEY);
        assert!(open_over(&mut s, &mut keys, &bag));
        assert!(s.is_open() && !keys.just_pressed(crate::team_screen::NICKNAME_KEY));
        // every key is the help's or nobody's: the bag under it moves nothing
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::ArrowRight);
        keys.press(KeyCode::ArrowDown);
        hold(&s, &mut keys);
        assert!(!keys.just_pressed(KeyCode::ArrowRight) && !keys.pressed(KeyCode::ArrowDown));
        // no screen up: nothing opens and the press is left for the field
        let mut s = HelpScreen::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(crate::team_screen::NICKNAME_KEY);
        assert!(!open_over(&mut s, &mut keys, &ctx::Screens::default()));
        assert!(keys.just_pressed(crate::team_screen::NICKNAME_KEY));
    }

    #[test]
    fn where_f_already_does_something_the_help_has_its_own_key() {
        for up in [ctx::Screens { team_list: true, ..Default::default() }, ctx::Screens { options: true, ..Default::default() }, ctx::Screens { naming: true, ..Default::default() }] {
            let mut s = HelpScreen::default();
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(crate::team_screen::NICKNAME_KEY);
            assert!(!open_over(&mut s, &mut keys, &up) && keys.just_pressed(crate::team_screen::NICKNAME_KEY), "F stays the screen's own: {up:?}");
            keys.press(HELP_KEY);
            assert!(open_over(&mut s, &mut keys, &up), "{up:?}");
        }
        let mut s = HelpScreen::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(HELP_KEY);
        assert!(open_over(&mut s, &mut keys, &ctx::Screens { bag: true, ..Default::default() }), "the HELP key works on the other screens too");
    }

    #[test]
    fn the_window_keeps_the_cursor_in_seven_rows() {
        assert_eq!(window(3, 2), 0..3);
        assert_eq!(window(20, 0), 0..7);
        assert_eq!(window(20, 9), 3..10);
        assert_eq!(window(20, 19), 13..20);
    }

    #[test]
    fn the_first_open_shows_the_welcome_then_the_main_topics_with_the_cursor_on_the_first() {
        let mut s = HelpScreen::default();
        s.open(ctx::OVERWORLD);
        let w = shown(s.flow.as_ref().unwrap());
        assert!(w.body.starts_with("Greetings! This is the HELP System.\nCall me up whenever and wherever you\nneed by pressing the L or R Button."), "{}", w.body);
        assert!(w.body.ends_with("situation, so check them often, please."), "{}", w.body);
        assert_eq!((w.title.as_str(), w.footer), ("HELP", "A: NEXT"));
        s.flow = None;
        s.open(ctx::OVERWORLD);          // the second time: no welcome
        let v = shown(s.flow.as_ref().unwrap());
        assert_eq!(v.rows.first().map(|r| r.1), Some(true));
        assert_eq!(v.rows.last().map(|r| r.0.as_str()), Some("EXIT"));
    }

    #[test]
    fn the_help_names_the_player_s_own_keys() {
        let said = keyed("by pressing the L or R Button.\nPress the A Button, the B\nButton.", None);
        assert_eq!(said, "by pressing the F Key.\nPress the Space / Enter Key, the Esc / Shift\nKey.");
        assert!(!keyed(super::super::help_texts::HELP_TEXT_GREETINGS, None).contains("L or R"));
        let bar = bar_items("up/down: PICK  A: OK  B: CANCEL", None);
        assert_eq!(bar.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect::<Vec<_>>(), [("Up / Down", "PICK"), ("Space / Enter", "OK"), ("Esc / Shift", "CANCEL")]);
        assert_eq!(bar_items("A/B: CANCEL", None), [("Space / Enter / Esc / Shift".to_string(), "CANCEL".to_string())]);
    }

    #[test]
    fn keys_mean_up_down_a_and_b() {
        assert_eq!(key_of(KeyCode::ArrowUp), Some(Key::Up));
        assert_eq!(key_of(KeyCode::Enter), Some(Key::A));
        assert_eq!(key_of(KeyCode::Escape), Some(Key::B));
        assert_eq!(key_of(KeyCode::KeyQ), None);
    }
}
