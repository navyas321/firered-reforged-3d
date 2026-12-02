//! `--held-smoke` (0.10.5, held items: GIVE and TAKE), hidden and silent: the player's own keys end to end. From the field, the
//! start menu's BAG; A on an item and GIVE (USE, GIVE, TOSS, CANCEL as FireRed lists them); the POKéMON screen as the chooser
//! ("Give to which POKéMON?"); A on a card: "X was given the Y to hold." and the BAG back with one less; the same again for a
//! Pokemon already holding something: FireRed's switch question (NO keeps, YES switches and the old one goes back into the BAG);
//! the summary's ITEM line; the card's ITEM menu, TAKE with the BAG's pocket full (FireRed's refusal, nothing changes), and
//! TAKE with room ("Received the Y from X."); the save written and read back keeps what is held. Pictures held-*.png next to the
//! exe; the result to held-smoke-result.json; exit 1 on failure.
use super::{bag_draw, bag_screen, persistence, pokemon_screen, start_menu, team_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::PrimaryWindow;
use firered_native_prototype::Cell;
use firered_native_prototype::core::{Data, OtId, State};
use std::path::PathBuf;

#[derive(Resource, Default)]
pub(super) struct HeldSmoke {
    result: Option<PathBuf>,
    step: u32,
    wait: u32,
    frames: u32,
    done: bool,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    /// The fillers put into the ITEMS pocket to make it full: the first of them is taken out again to make room.
    fillers: Vec<u16>,
    /// The key and the step that follow a picture (step 1000).
    after: Option<(KeyCode, u32)>,
}

impl HeldSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[held-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

/// How many of an item the BAG holds.
fn in_bag(state: &State, data: &Data, item: u16) -> u16 {
    data.pocket(item).and_then(|p| state.bag.pockets[p].iter().find(|s| s.item == item)).map_or(0, |s| s.quantity)
}

/// Plays the keys and checks each step (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<HeldSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<super::Simulation>,
    mut session: ResMut<persistence::Session>,
    team: Res<team_screen::Team>,
    menu: Res<start_menu::StartMenu>,
    bag: Res<bag_screen::BagScreen>,
    (bag_shown, screen): (Res<bag_draw::BagDraw>, Res<pokemon_screen::PokemonScreen>),
    window: Query<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    for k in [KeyCode::Space, KeyCode::ShiftLeft, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::Digit1] {
        keys.release(k);
    }
    if sm.wait > 0 {
        sm.wait -= 1;
        return;
    }
    let limit = 6_000;
    if sm.frames > limit || sm.step == 99 {
        if sm.frames > limit {
            let step = sm.step;
            sm.check("finishes in time", false, format!("stopped at step {step}"));
        }
        let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.step == 99 && sm.checks.len() >= 28;
        let size = window.single().map(|w| (w.width(), w.height())).unwrap_or_default();
        let json = serde_json::json!({
            "passed": passed,
            "checks": sm.checks,
            "pictures": sm.shots,
            "window": [size.0, size.1],
            "frames": sm.frames,
            "error": (!session.error.is_empty()).then(|| session.error.clone()),
        });
        let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("held smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
        return;
    }
    let shot = |sm: &mut HeldSmoke, c: &mut Commands, name: &str| {
        let name = format!("{name}.png");
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(&name)));
        sm.shots.push(name);
    };
    let ids = |name: &str| session.data.ids[name];
    let (potion, antidote) = (ids("ITEM_POTION"), ids("ITEM_ANTIDOTE"));
    let held = |slot: usize| session.state.party.get(slot).map_or(0, |m| m.held_item);
    let count = |item: u16| in_bag(&session.state, &session.data, item);
    let help = screen.shown.help.clone();
    let list: Vec<String> = bag_shown.shown.rows.iter().map(|r| format!("{} x{}", r.0, r.1)).collect();
    // One key, then the next step after `wait` frames (the screens take one press a frame and draw the next).
    macro_rules! go {
        ($key:expr, $next:expr) => {{
            keys.press($key);
            sm.step = $next;
            sm.wait = 14;
        }};
    }
    match sm.step {
        // The starter is picked, the team and the BAG are set (the state under test, not the flow under test), the player stands on Route 1.
        0 => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            let persistence::Session { data, state, .. } = &mut *session;
            let mut rng = firered_native_prototype::core::Rng { state: 9, calls: 0 };
            let mut mon = |name: &str, level: u8| {
                let mut m = firered_native_prototype::core::Pokemon::create(data, &mut rng, data.ids[name], level, 15, Some(0x2222), OtId::Player, 1).expect("a Pokemon");
                m.hp = m.stats[0];
                m
            };
            state.party = vec![mon("SPECIES_CHARMANDER", 8), mon("SPECIES_PIDGEY", 5)];
            state.bag = Default::default();
            let firered_native_prototype::core::State { bag, events, .. } = state;
            assert!(bag.add(data, events, potion, 1) && bag.add(data, events, antidote, 1));
            s.place("route1", Cell(10, 6), None);
            sm.step = 1;
            sm.wait = 240;
        }
        // The player's own keys: Enter opens the start menu on POKéMON; down, A: the BAG, on its ITEMS pocket.
        1 => go!(KeyCode::Enter, 2),
        2 => {
            sm.check("Enter opens the start menu", menu.open, format!("{}", menu.open));
            sm.step = 3;
        }
        // Down to BAG (where it stands among the entries the save has), then A.
        3 => {
            let entries = start_menu::menu_entries(true, session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG));
            let at = entries.iter().position(|e| e.label() == "BAG").unwrap_or(0);
            if menu.highlighted() < at {
                go!(KeyCode::ArrowDown, 3)
            } else {
                go!(KeyCode::Space, 4)
            }
        }
        4 => {
            sm.check("BAG opens on ITEMS with the POTION and the ANTIDOTE", bag.open && list == ["POTION x1", "ANTIDOTE x1"], format!("{:?} {list:?}", bag.open));
            go!(KeyCode::Space, 5)
        }
        // A on the POTION: FireRed's ITEMS menu, GIVE highlighted by one press down.
        5 => {
            sm.check("A on an item: USE, GIVE, TOSS, CANCEL", bag.mode == bag_screen::Mode::Actions(0) && bag_shown.shown.actions == ["USE", "GIVE", "TOSS", "CANCEL"], format!("{:?} {:?}", bag.mode, bag_shown.shown.actions));
            go!(KeyCode::ArrowRight, 6)
        }
        6 => {
            sm.check("GIVE is highlighted", bag.mode == bag_screen::Mode::Actions(1), format!("{:?}", bag.mode));
            shot(sm, &mut c, "held-1-bag-give");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::Space, 7));
            sm.step = 1000;
            sm.wait = 10
        }
        // GIVE: the POKéMON screen is the chooser.
        7 => {
            sm.check("GIVE opens the POKéMON screen as the chooser: Give to which POKéMON?", team.open && team.giving == Some(team_screen::Giving::Bag) && help == "Give to which POKéMON?", format!("open {}, {:?}, {help:?}", team.open, team.giving));
            shot(sm, &mut c, "held-2-chooser");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::Space, 8));
            sm.step = 1000;
            sm.wait = 10
        }
        // A on CHARMANDER: given, one less in the BAG.
        8 => {
            let ok = held(0) == potion && count(potion) == 0;
            sm.check("CHARMANDER holds the POTION and the BAG has none left", ok, format!("held {}, bag {}", held(0), count(potion)));
            sm.check("FireRed's line: CHARMANDER was given the POTION to hold.", help == "CHARMANDER was given the POTION to hold.", help.clone());
            shot(sm, &mut c, "held-3-given");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::Space, 9));
            sm.step = 1000;
            sm.wait = 10
        }
        9 => {
            sm.check("A: the BAG is back with the ANTIDOTE only", !team.open && bag.open && !bag.hidden && list == ["ANTIDOTE x1"], format!("team {}, bag {}, {list:?}", team.open, bag.open));
            go!(KeyCode::Space, 10)
        }
        // The ANTIDOTE to the same Pokemon: the switch question, NO first.
        10 => go!(KeyCode::ArrowRight, 11),
        11 => go!(KeyCode::Space, 12),
        12 => go!(KeyCode::Space, 13),
        13 => {
            sm.check("a Pokemon holding something says so first", help == "CHARMANDER is already holding one POTION.", help.clone());
            go!(KeyCode::Space, 14)
        }
        14 => {
            sm.check("then asks FireRed's question, YES highlighted", team.mode == team_screen::Mode::GiveAsk(true) && help == "Would you like to switch the two items?", format!("{:?} {help:?}", team.mode));
            shot(sm, &mut c, "held-5-swap-question");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::ArrowRight, 15));
            sm.step = 1000;
            sm.wait = 10
        }
        15 => {
            sm.check("down: NO is highlighted", team.mode == team_screen::Mode::GiveAsk(false), format!("{:?}", team.mode));
            go!(KeyCode::Space, 16)
        }
        16 => {
            let ok = held(0) == potion && count(antidote) == 1 && team.mode == team_screen::Mode::UseItem;
            sm.check("NO keeps both as they were and goes back to choosing", ok, format!("held {}, antidote in bag {}, {:?}", held(0), count(antidote), team.mode));
            go!(KeyCode::Space, 17)
        }
        17 => go!(KeyCode::Space, 18),
        18 => {
            sm.check("the question is asked again", team.mode == team_screen::Mode::GiveAsk(true), format!("{:?}", team.mode));
            go!(KeyCode::Space, 19)
        }
        19 => {
            sm.check("YES switches: the line says what was taken and what replaced it", help == "The POTION was taken and replaced with the ANTIDOTE.", help.clone());
            let ok = held(0) == antidote && count(potion) == 1 && count(antidote) == 0;
            sm.check("CHARMANDER holds the ANTIDOTE, the POTION is back in the BAG (one each, nothing lost or doubled)", ok, format!("held {}, potion {}, antidote {}", held(0), count(potion), count(antidote)));
            go!(KeyCode::Space, 20)
        }
        20 => {
            sm.check("A: the BAG is back", !team.open && bag.open && list == ["POTION x1"], format!("{:?} {list:?}", team.open));
            // B closes the BAG (the start menu is back); the menu's POKéMON, A, A: the card's menu; SUMMARY.
            go!(KeyCode::ShiftLeft, 21)
        }
        21 => {
            sm.check("B closes the BAG", !bag.open && menu.open, format!("bag {}, menu {}", bag.open, menu.open));
            go!(KeyCode::ArrowUp, 22)
        }
        22 => go!(KeyCode::Space, 23),
        23 => go!(KeyCode::Space, 24),
        24 => go!(KeyCode::Space, 25),
        25 => {
            sm.check("the summary is open on INFO", team.mode == team_screen::Mode::Summary(0), format!("{:?}", team.mode));
            shot(sm, &mut c, "held-4-summary-item");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::ShiftLeft, 26));
            sm.step = 1000;
            sm.wait = 10
        }
        // The card's ITEM menu: down to ITEM, A, down to TAKE. The pocket is made full first (the state under test).
        26 => {
            let persistence::Session { data, state, .. } = &mut *session;
            let free: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && i != potion && i != antidote && data.pocket(i) == Some(0)).collect();
            let firered_native_prototype::core::State { bag, events, .. } = state;
            let mut put = Vec::new();
            for item in free {
                if bag.pockets[0].iter().all(|slot| slot.item != 0) {
                    break;
                }
                if bag.add(data, events, item, 1) {
                    put.push(item);
                }
            }
            sm.fillers = put;
            sm.check("the ITEMS pocket is full", state.bag.pockets[0].iter().all(|slot| slot.item != 0), format!("{} fillers", sm.fillers.len()));
            sm.check("the card's actions have ITEM", team.mode == team_screen::Mode::Actions(0), format!("{:?}", team.mode));
            go!(KeyCode::ArrowRight, 27)
        }
        27 => go!(KeyCode::ArrowRight, 28),
        28 => go!(KeyCode::ArrowRight, 29),
        29 => {
            sm.check("down three times: ITEM", team.mode == team_screen::Mode::Actions(3), format!("{:?}", team.mode));
            go!(KeyCode::Space, 30)
        }
        30 => {
            sm.check("A on ITEM: GIVE, TAKE, CANCEL", team.mode == team_screen::Mode::ItemMenu(0), format!("{:?}", team.mode));
            go!(KeyCode::ArrowRight, 31)
        }
        31 => go!(KeyCode::Space, 32),
        32 => {
            sm.check("TAKE with the pocket full: FireRed's refusal", help == "The BAG is full. The POK\u{e9}MON's item could not be removed.", help.clone());
            sm.check("and nothing changed", held(0) == antidote && count(antidote) == 0, format!("held {}, bag {}", held(0), count(antidote)));
            go!(KeyCode::Space, 33)
        }
        // Room made (the first filler out): TAKE again, from the card's actions.
        33 => {
            let persistence::Session { data, state, .. } = &mut *session;
            if let Some(&first) = sm.fillers.first() {
                state.bag.remove(data, first, 1);
            }
            sm.check("A on the line: the card list is back", team.mode == team_screen::Mode::List, format!("{:?}", team.mode));
            go!(KeyCode::Space, 34)
        }
        34 => go!(KeyCode::ArrowRight, 35),
        35 => go!(KeyCode::ArrowRight, 36),
        36 => go!(KeyCode::ArrowRight, 37),
        37 => go!(KeyCode::Space, 38),
        38 => go!(KeyCode::ArrowRight, 39),
        39 => go!(KeyCode::Space, 40),
        40 => {
            sm.check("TAKE: FireRed's line", help == "Received the ANTIDOTE from CHARMANDER.", help.clone());
            sm.check("the ANTIDOTE is back in the BAG and the hand is empty", held(0) == 0 && count(antidote) == 1, format!("held {}, bag {}", held(0), count(antidote)));
            shot(sm, &mut c, "held-6-take");
            // The key goes in a step of its own: the picture is of this screen, not of what the key does next.
            sm.after = Some((KeyCode::Space, 41));
            sm.step = 1000;
            sm.wait = 10
        }
        // What is held is saved and read back: PIDGEY is given the first item of the BAG (the POTION) from the card's ITEM, GIVE (the BAG
        // picks, no menu), then the save is read.
        41 => go!(KeyCode::ArrowRight, 42),
        42 => go!(KeyCode::Space, 43),
        43 => go!(KeyCode::ArrowRight, 44),
        44 => go!(KeyCode::ArrowRight, 45),
        45 => go!(KeyCode::ArrowRight, 46),
        46 => go!(KeyCode::Space, 47),
        47 => {
            sm.check("PIDGEY's card: ITEM menu", team.cursor == 1 && team.mode == team_screen::Mode::ItemMenu(0), format!("{} {:?}", team.cursor, team.mode));
            go!(KeyCode::Space, 48)
        }
        48 => {
            sm.check("ITEM, GIVE opens the BAG to pick, the POKéMON screen waits", bag.open && bag.give_to == Some(1) && team.away, format!("bag {}, {:?}, away {}", bag.open, bag.give_to, team.away));
            sm.check("the BAG lists the POTION first", list.first().map(String::as_str) == Some("POTION x1"), format!("{list:?}"));
            go!(KeyCode::Space, 49)
        }
        49 => {
            sm.check("A on an item gives it to the card's Pokemon (PIDGEY)", held(1) == potion && held(0) == 0 && count(potion) == 0, format!("{} {} bag {}", held(0), held(1), count(potion)));
            sm.check("FireRed's line, on the card list's screen", team.open && !team.away && help == "PIDGEY was given the POTION to hold.", format!("{help:?}"));
            go!(KeyCode::Space, 50)
        }
        50 => {
            sm.check("A: the card list is back, nothing left to give", team.open && team.mode == team_screen::Mode::List && team.giving.is_none() && team.item.is_none(), format!("{:?}", team.mode));
            let saved = serde_json::to_string(&session.state).unwrap_or_default();
            let loaded: Result<State, _> = serde_json::from_str(&saved);
            let back = loaded.as_ref().map_or(0, |l| l.party.get(1).map_or(0, |m| m.held_item));
            sm.check("saved and loaded, PIDGEY still holds it", back == held(1) && back != 0, format!("{back}"));
            sm.step = 99;
        }
        1000 => {
            if let Some((key, next)) = sm.after.take() {
                go!(key, next)
            }
        }
        _ => {}
    }
}
