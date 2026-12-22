//! The menus' sounds (W-3, Z-5): FireRed makes one sound for the cursor, A and B alike (`SE_SELECT`), a window opening
//! (`SE_WIN_OPEN`) and, where a choice is refused, `SE_FAILURE`. Every screen built from the menu parts is covered here, by
//! its keys, in one place: the start menu, the bag, the team and its pages, the trainer card, the Pokedex, the boxes, the
//! launcher and OPTION. The controller's buttons arrive as the same key presses (`gamepad.rs`), so one system hears both.
//! Which sound each is comes from the hook table (`firered_native_prototype::sound_hooks`), never from here.
use super::*;
use super::sound_device::SoundPlayer;

/// The hook a key press on an open menu asks for: a confirm (Space, Enter) or a back (Escape, Tab, Backspace). The
/// cursor is not here: its sound follows a changed selection (`moved`), not a key.
pub(super) fn hook_for(key: KeyCode) -> Option<&'static str> {
    match key {
        KeyCode::Space | KeyCode::Enter | KeyCode::NumpadEnter => Some("menu.confirm"),
        KeyCode::Escape | KeyCode::Tab | KeyCode::Backspace => Some("menu.back"),
        _ => None,
    }
}

/// FireRed's ListMenuChangeSelection plays the cursor sound when the selection CHANGED: a press that moves nothing (the
/// end of a list that does not wrap, a refused move) is silent. One rule for every screen made of the menu parts: the
/// screen's selection as text, this frame against the last, while the same windows are open, and not on the frame after
/// a confirm or back (that press has its own sound).
pub(super) fn moved(before: &str, now: &str, same_windows: bool, covered: bool) -> bool {
    same_windows && !covered && before != now
}

/// The sound of a cursor move: the Bag's rows and pockets have their own (SE_BAG_CURSOR, SE_BAG_POCKET: item_menu.c:681, :1134, :1141), every other screen's is SE_SELECT. The
/// selection text's second part is the Bag's `pocket/cursors/mode`: the pocket changed is a pocket sound, the cursors changed a row sound; the bag's mode alone changing, or any
/// other screen's selection, is the common cursor.
pub(super) fn cursor_hook(before: &str, now: &str) -> &'static str {
    let bag = |s: &str| s.split('|').nth(1).map(|b| b.split('/').map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
    let (a, b) = (bag(before), bag(now));
    if a.len() == 3 && b.len() == 3 && a != b {
        if a[0] != b[0] {
            return "bag.pocket";
        }
        if a[1] != b[1] {
            return "bag.cursor";
        }
    }
    "menu.cursor"
}

/// What every screen has selected, as one text: the start menu, the bag (pocket, cursors, mode), the team (cursor, mode),
/// the Pokedex (cursor, tab), the boxes (with ITEM's small menu), OPTION's row and the launcher.
#[allow(clippy::too_many_arguments)]
pub(super) fn selection(
    menu: &super::start_menu::StartMenu,
    bag: &super::bag_screen::BagScreen,
    team: &super::team_screen::Team,
    dex: &super::pokedex_screen::PokedexScreen,
    boxes: &super::boxes_screen::BoxesScreen,
    shop: &firered_native_prototype::shops::Shop,
    row: usize,
    launcher: &super::launcher::Launcher,
) -> String {
    format!(
        "{}|{}/{:?}/{:?}|{}/{:?}/{:?}|{}/{}|{}/{:?}/{:?}/{:?}|{}/{:?}/{}/{}/{:?}|{}|{}",
        menu.selection(),
        bag.pocket,
        bag.cursors,
        bag.mode,
        team.cursor,
        team.picked,
        team.mode,
        dex.cursor,
        dex.tab,
        boxes.box_id,
        boxes.cursor,
        boxes.actions,
        boxes.item_menu,
        shop.menu_cursor,
        shop.mode,
        shop.buy_cursor,
        shop.pocket,
        shop.sell_cursors,
        row,
        launcher.selection()
    )
}

/// The BAG as the menu sounds hear it: the TEACHY TV's demonstration bag is not heard (its script plays its own sounds), any other is.
pub(super) fn heard<'a>(bag: &'a super::bag_screen::BagScreen, quiet: &'a super::bag_screen::BagScreen) -> &'a super::bag_screen::BagScreen {
    if bag.demo.is_some() { quiet } else { bag }
}

/// The Trainer Card's own sounds (trainer_card.c) in seconds from the frame that asks: the card opens with SE_CARD_OPEN (state 8, once its fade is done), and a flip to its
/// other side plays SE_CARD_FLIP on the press (540-642), SE_CARD_FLIPPING when the flip task has turned the card down and drawn the other side (Task_SetCardFlipped, frame 14
/// of the task: 1 begin, 11 of the card turning down at +7 to 77, 1 drawing) and SE_CARD_OPEN when the task is over (frame 14 + 16 turning up at -5, + 1 end, + 1 for the
/// state that sees the task gone). `opened` and `flipped`: this frame's card opened, its side changed.
pub(super) fn card_sounds(opened: bool, flipped: bool) -> Vec<(f32, &'static str)> {
    const FRAME: f32 = 1. / 60.;
    let mut out = Vec::new();
    if opened {
        out.push((0., "card.open"));
    }
    if flipped {
        out.extend([(0., "card.flip"), (14. * FRAME, "card.flipping"), (32. * FRAME, "card.open")]);
    }
    out
}

/// What the system saw last frame.
#[derive(Default)]
pub(super) struct Seen {
    card: bool,
    card_back: bool,
    /// The card's sounds still to play: seconds left, the hook.
    later: Vec<(f32, &'static str)>,
    windows: bool,
    shape: [bool; 11],
    selection: String,
    /// A confirm or back was pressed last frame.
    covered: bool,
}

/// Runs ahead of the input handlers, so a screen is still open on the frame its closing key arrives.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    pad: Res<super::gamepad::Pad>,
    (menu, bag, team, card, dex, boxes, launcher, shop, fame): (
        Res<super::start_menu::StartMenu>,
        Res<super::bag_screen::BagScreen>,
        Res<super::team_screen::Team>,
        Res<super::trainer_card::TrainerCard>,
        Res<super::pokedex_screen::PokedexScreen>,
        Res<super::boxes_screen::BoxesScreen>,
        Res<super::launcher::Launcher>,
        Res<super::shop_screen::ShopScreen>,
        Res<super::fame_screen::FameScreen>,
    ),
    field: Res<super::field_screen::Field>,
    mut seen: Local<Seen>,
    time: Res<Time>,
    mut sound: ResMut<SoundPlayer>,
    gate: Option<Res<super::title_gate::TitleGate>>,
    mut battle: Option<ResMut<super::battle_screen::Screen>>,
    mut session: Option<ResMut<super::persistence::Session>>,
    mut battle_seen: Local<(String, String, usize)>,
) {
    // Under the loading screen nothing is heard (ST-3): a press then makes no sound.
    if !super::title_gate::allows(gate.as_deref()) {
        return;
    }
    // The TEACHY TV's BAG demonstration makes the sounds of its own script (tv_step pushes `Demo::tick`'s hooks): here its screen counts as closed.
    let quiet = super::bag_screen::BagScreen::default();
    let bag: &super::bag_screen::BagScreen = heard(&bag, &quiet);
    // A save the player asked for: SE_SAVE as "saved the game" is printed, SE_BOO when it failed (start_menu.c 821, 841).
    if let Some(session) = session.as_deref_mut() {
        for hook in std::mem::take(&mut session.sounds) {
            sound.sounds.hook(hook);
        }
    }
    // The battle's own menus (battle_controller_player.c: SE_SELECT on every cursor move and choice; the BAG's cursor and pocket sounds).
    if let Some(screen) = battle.as_deref_mut() {
        for hook in screen.heard(&mut battle_seen) {
            sound.sounds.hook(hook);
        }
    }
    // The windows that open on the field (the launcher is the title: FireRed's makes no opening sound).
    let windows = menu.open || bag.open || team.open || card.open || dex.open || boxes.open || shop.shop.open || fame.open || p.menu;
    // A list a script asks (choice_screen.rs, LP-6): FireRed plays SE_SELECT at its cursor, its confirm and its back, and no
    // opening sound; a press that answers nothing (B where B is ignored) is silent.
    let list = field.choice().filter(|_| field.wants_choice());
    let choice = list.is_some();
    let shape = [menu.open, bag.open, team.open, card.open, dex.open, boxes.open, p.menu, launcher.open, shop.shop.open, choice, fame.open];
    let now = format!("{}|{}|{}", selection(&menu, &bag, &team, &dex, &boxes, &shop.shop, pad.row, &launcher), list.map_or(String::new(), |l| l.selection()), if fame.open { format!("{}:{}:{:?}", fame.cursor, fame.slot, fame.page) } else { String::new() });
    // The Trainer Card opens and turns with its own sounds, not the window's and the confirm's.
    let (opened, flipped) = (card.open && !seen.card, card.open && seen.card && card.back != seen.card_back);
    for (secs, hook) in card_sounds(opened, flipped) {
        if secs <= 0. {
            sound.sounds.hook(hook);
        } else {
            seen.later.push((secs, hook));
        }
    }
    let dt = time.delta_secs();
    let mut due = Vec::new();
    seen.later.retain_mut(|(left, hook)| {
        *left -= dt;
        if *left <= 0. {
            due.push(*hook);
        }
        *left > 0.
    });
    for hook in due {
        sound.sounds.hook(hook);
    }
    seen.card = card.open;
    seen.card_back = card.back;
    if windows && !seen.windows {
        if !card.open {
            sound.sounds.hook("menu.open");
        }
    } else if moved(&seen.selection, &now, shape == seen.shape && (windows || launcher.open || choice), seen.covered) {
        sound.sounds.hook(cursor_hook(&seen.selection, &now));
    }
    let mut pressed = false;
    if windows || launcher.open || choice {
        for key in keys.get_just_pressed() {
            if let Some(hook) = hook_for(*key) {
                if choice && !windows && hook == "menu.back" && !list.is_some_and(|l| l.b_answers()) {
                    continue;
                }
                pressed = true;
                // A press the screen answers with its own sound, or with none as FireRed does (the boxes' ITEM menu and its lines, a
                // refusal in the BAG while it picks for a GIVE): no SE_SELECT here, and the next frame's change is still that press's.
                if boxes.answers_itself(hook) || bag.answers_itself(hook) || (card.open && hook == "menu.confirm") {
                    continue;
                }
                sound.sounds.hook(hook);
            }
        }
        // A two-row list's direct keys answer at once: the confirm's sound.
        if choice && !windows && list.is_some_and(|l| l.direct_keys()) && (keys.just_pressed(KeyCode::Digit1) || keys.just_pressed(KeyCode::Digit2)) {
            sound.sounds.hook("menu.confirm");
            pressed = true;
        }
    }
    seen.windows = windows;
    seen.shape = shape;
    seen.selection = now;
    seen.covered = pressed;
}

#[cfg(test)]
mod tests {
    use super::super::bag_screen::{BagScreen, Press};
    use super::*;

    /// trainer_card.c: the card opens with SE_CARD_OPEN; A turns it with SE_CARD_FLIP on the press, SE_CARD_FLIPPING once it has turned down and SE_CARD_OPEN when it is over.
    #[test]
    fn the_trainer_card_opens_and_turns_with_its_own_sounds() {
        assert_eq!(card_sounds(true, false), [(0., "card.open")]);
        assert_eq!(card_sounds(false, false), []);
        let flip = card_sounds(false, true);
        assert_eq!(flip.iter().map(|(_, h)| *h).collect::<Vec<_>>(), ["card.flip", "card.flipping", "card.open"]);
        assert!(flip[0].0 == 0. && flip[0].0 < flip[1].0 && flip[1].0 < flip[2].0);
        for hook in ["card.open", "card.flip", "card.flipping"] {
            assert!(firered_native_prototype::sound_hooks::lookup(hook).is_some(), "{hook}");
        }
    }

    #[test]
    fn a_confirm_or_a_back_has_its_sound_and_the_cursor_follows_the_selection() {
        for k in [KeyCode::Space, KeyCode::Enter, KeyCode::NumpadEnter] {
            assert_eq!(hook_for(k), Some("menu.confirm"), "{k:?}");
        }
        for k in [KeyCode::Escape, KeyCode::Tab, KeyCode::Backspace] {
            assert_eq!(hook_for(k), Some("menu.back"), "{k:?}");
        }
        // No key makes the cursor sound by itself.
        for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::KeyW, KeyCode::KeyZ, KeyCode::F25, KeyCode::F26, KeyCode::F27, KeyCode::F28] {
            assert_eq!(hook_for(k), None, "{k:?}");
        }
        assert!(moved("a", "b", true, false));
        assert!(!moved("a", "a", true, false));
        assert!(!moved("a", "b", false, false), "a screen opening or closing is not a move");
        assert!(!moved("a", "b", true, true), "the frame after a confirm or back has that press's sound");
    }

    /// The rule on a real screen: a press at the end of a list that does not move the cursor changes nothing the sound
    /// rule looks at; a real move changes it (the bag's list with one item cannot move; with three it can).
    #[test]
    fn a_press_that_moves_nothing_is_silent_and_a_real_move_sounds() {
        let menu = super::super::start_menu::StartMenu::default();
        let team = super::super::team_screen::Team::default();
        let dex = super::super::pokedex_screen::PokedexScreen::default();
        let launcher = super::super::launcher::Launcher::default();
        let boxes = super::super::boxes_screen::BoxesScreen::default();
        let mut bag = BagScreen::default();
        bag.open_bag();
        let item = Some(("POTION", 5));
        let shop = firered_native_prototype::shops::Shop::default();
        let sel = |b: &BagScreen| selection(&menu, b, &team, &dex, &boxes, &shop, 0, &launcher);
        let before = sel(&bag);
        bag.press(Press::Down, 1, item, "");
        assert!(!moved(&before, &sel(&bag), true, false), "one item: the cursor cannot move, nothing sounds");
        bag.press(Press::Down, 3, item, "");
        assert!(moved(&before, &sel(&bag), true, false), "three items: a real move sounds");
        // The cursor sound is the table's SE_SELECT, and a move asks the player for exactly one.
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        sounds.hook("menu.cursor");
        assert_eq!(sounds.requests().len(), 1);
    }

    /// Every hook this module asks for is in the table and is FireRed's SE_SELECT or SE_WIN_OPEN: no sound of its own.
    #[test]
    fn the_menu_hooks_are_in_the_table() {
        use firered_native_prototype::sound_hooks::{Sound, lookup};
        for hook in ["menu.cursor", "menu.confirm", "menu.back", "menu.open", "menu.refuse"] {
            assert!(lookup(hook).is_some(), "{hook}");
        }
        assert_eq!(lookup("menu.cursor"), Some(Sound::Effect("SE_SELECT")));
        assert_eq!(lookup("menu.confirm"), lookup("menu.cursor"));
        assert_eq!(lookup("menu.back"), lookup("menu.cursor"));
        assert_eq!(lookup("menu.refuse"), Some(Sound::Effect("SE_FAILURE")));
    }

    /// The system itself, on an open Bag (items_menu: FireRed's ListMenuChangeSelection in item_menu.c): a row moved plays SE_BAG_CURSOR (item_menu.c:681), a pocket changed
    /// SE_BAG_POCKET (item_menu.c:1134, :1141), not the plain SE_SELECT of the other menus.
    #[test]
    fn the_bags_rows_and_pockets_have_their_own_sounds() {
        use firered_native_prototype::sound::{song_number, Request};
        let mut app = App::new();
        app.insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<Time>()
            .insert_resource(Preferences::load(Default::default()))
            .init_resource::<super::super::gamepad::Pad>()
            .init_resource::<super::super::start_menu::StartMenu>()
            .init_resource::<BagScreen>()
            .init_resource::<super::super::team_screen::Team>()
            .init_resource::<super::super::trainer_card::TrainerCard>()
            .init_resource::<super::super::pokedex_screen::PokedexScreen>()
            .init_resource::<super::super::boxes_screen::BoxesScreen>()
            .init_resource::<super::super::launcher::Launcher>()
            .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
            .init_resource::<super::super::fame_screen::FameScreen>()
            .insert_resource(super::super::field_screen::Field::new(0))
            .insert_resource(SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
            .add_systems(Update, update);
        app.world_mut().resource_mut::<BagScreen>().open_bag();
        app.update();
        let _ = app.world_mut().resource_mut::<SoundPlayer>().sounds.take_requests();
        let asked = |app: &mut App| app.world_mut().resource_mut::<SoundPlayer>().sounds.take_requests();
        let item = Some(("POTION", 5));
        app.world_mut().resource_mut::<BagScreen>().press(Press::Down, 3, item, "");
        app.update();
        assert_eq!(asked(&mut app), [Request::Effect(song_number("SE_BAG_CURSOR").unwrap())], "a row moved");
        app.world_mut().resource_mut::<BagScreen>().press(Press::Right, 3, item, "");
        app.update();
        assert_eq!(asked(&mut app), [Request::Effect(song_number("SE_BAG_POCKET").unwrap())], "a pocket changed");
    }

    /// The table: the two hooks are FireRed's own two sounds.
    #[test]
    fn the_bag_hooks_are_firered_s_two_sounds() {
        use firered_native_prototype::sound_hooks::{lookup, Sound};
        assert_eq!(lookup("bag.cursor"), Some(Sound::Effect("SE_BAG_CURSOR")));
        assert_eq!(lookup("bag.pocket"), Some(Sound::Effect("SE_BAG_POCKET")));
    }

    /// The TEACHY TV's demonstration bag is not heard by the menu sounds (its script plays its own: no doubled sound, no window-open sound); a player's bag is.
    #[test]
    fn the_demonstration_bag_is_not_heard_but_the_players_is() {
        use super::super::bag_screen::BagScreen;
        let quiet = BagScreen::default();
        let own = BagScreen { open: true, pocket: 1, ..Default::default() };
        let demo = BagScreen { open: true, pocket: 1, demo: Some(vec![]), ..Default::default() };
        assert!(heard(&own, &quiet).open && heard(&own, &quiet).pocket == 1, "the player's bag is heard as it is");
        assert!(!heard(&demo, &quiet).open && heard(&demo, &quiet).pocket == 0, "the demonstration's is heard as a closed bag");
    }
}
