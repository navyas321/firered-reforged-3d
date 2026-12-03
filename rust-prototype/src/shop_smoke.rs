//! `--shop-smoke --field-scripts` (S-6), hidden and silent, a Story game with FireRed's scripts on:
//! - the Viridian clerk talked to across her counter: her greeting, then the shop opens on the script's own `pokemart`
//!   list (FireRed's four items at FireRed's prices); BUY two POTIONs through how many and FireRed's question, the
//!   money box counting down; "You don't have enough money." with too little; SELL them back at half, FireRed's lines;
//!   SEE YA!, and the script's own "Please come again!";
//! - a full ITEMS pocket: "You have no more room for this item." and nothing paid;
//! - the five-ball net: a player with no POKe BALLS and no money leaves with five.
//!
//! Pictures shop-*.png next to the exe; the result to shop-smoke-result.json; exit 1 on failure.
use super::shop_draw::ShopDraw;
use super::shop_screen::ShopScreen;
use super::{Preferences, Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::Play;
use firered_native_prototype::shops::in_bag;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Start,
    /// Buy, fail to afford, sell, leave.
    Visit,
    /// A full pocket.
    Full,
    /// No balls and no money.
    Net,
    /// B-14, with `--trainer-music` (the smokes' own row, `trainer-music-smoke`): only this stage runs. A trainer of the Viridian
    /// Forest spots the player, a battle follows: the songs asked for.
    Spot,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct ShopSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    /// Frames in this stage, and since the shop opened (None before).
    t: u32,
    open_t: Option<u32>,
    /// The frame the trainer's battle began (the Spot stage).
    battle_from: Option<u32>,
    frames: u32,
    talked: bool,
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl ShopSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[shop-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.open_t = None;
        self.talked = false;
        self.lines.clear();
    }
}

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<ShopSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    (mut battle, music): (ResMut<super::battle_screen::Screen>, Res<super::music::Music>),
    mut exit: MessageWriter<AppExit>,
    (screen, draw): (Res<ShopScreen>, Res<ShopDraw>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.stage == Stage::Done {
        return;
    }
    sm.frames += 1;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowRight, KeyCode::ShiftLeft] {
        keys.release(k);
    }
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).cloned().unwrap_or_default().replace('\n', " ");
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut ShopSmoke, c: &mut Commands, name: &str| {
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
        sm.shots.push(format!("{name}.png"));
    };
    if sm.frames > 20_000 {
        let stage = sm.stage;
        sm.check("finishes in time", false, format!("stopped in {stage:?}"));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    let shop = &screen.shop;
    let money = session.state.money;
    let potion = session.data.ids["ITEM_POTION"];
    let ball = session.data.ids["ITEM_POKE_BALL"];
    // The clerk across the counter: A talks, A reads each line until the shop opens.
    let talk = |sm: &mut ShopSmoke, keys: &mut ButtonInput<KeyCode>| {
        if !sm.talked {
            if sm.t >= 60 {
                keys.press(KeyCode::Space);
                sm.talked = true;
            }
        } else if sm.t % 20 == 0 {
            keys.press(KeyCode::Space);
        }
    };
    match sm.stage {
        Stage::Start => {
            if sm.t < 30 {
                return;
            }
            if std::env::args().any(|a| a == "--trainer-music") {
                session.state.play = Some(Play::Story);
                sm.next(Stage::Spot);
                return;
            }
            // A Story game (the scripts are on by --field-scripts): the money to buy with, an empty bag, the clerk.
            session.state.play = Some(Play::Story);
            session.state.money = 3000;
            session.state.bag = Default::default();
            s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
            sm.check("scripts are on", p.field_scripts, format!("{}", p.field_scripts));
            sm.next(Stage::Visit);
        }
        Stage::Visit | Stage::Full | Stage::Net => {
            if shop.open && sm.open_t.is_none() {
                sm.open_t = Some(sm.t);
            }
            let Some(open_t) = sm.open_t else {
                // Before the shop: the clerk's own greeting, read.
                if sm.t < 3000 {
                    talk(sm, &mut keys);
                } else {
                    sm.check("the shop opens", false, format!("lines {:?}", sm.lines));
                    finish(sm, &path, &session, &mut exit);
                }
                return;
            };
            let u = sm.t - open_t;
            let press = |keys: &mut ButtonInput<KeyCode>, k: KeyCode| keys.press(k);
            let sh = &draw.shown;
            let dialog = sh.dialog.clone().unwrap_or_default();
            match sm.stage {
                Stage::Visit => match u {
                    8 => {
                        let greeted = sm.lines.iter().any(|l| l.contains("May I help you?"));
                        sm.check(
                            "the clerk greets, then the shop opens on the script's own list",
                            greeted && sh.mode == "menu" && sh.buttons == ["BUY", "SELL", "SEE YA!"] && sh.line == "Hi, there!\nMay I help you?",
                            format!("{:?}; {sh:?}", sm.lines),
                        );
                    }
                    12 => shot(sm, &mut c, "shop-menu"),
                    20 => press(&mut keys, KeyCode::Space),
                    32 => {
                        let want = [("POKé BALL", "\u{e000}200"), ("POTION", "\u{e000}300"), ("ANTIDOTE", "\u{e000}100"), ("PARLYZ HEAL", "\u{e000}200"), ("CANCEL", "")];
                        let rows: Vec<(&str, &str)> = sh.rows.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                        sm.check("BUY lists FireRed's four items and CANCEL at FireRed's prices", sh.mode == "buy" && rows == want, format!("{rows:?}"));
                        shot(sm, &mut c, "shop-buy");
                    }
                    40 => press(&mut keys, KeyCode::ArrowDown),
                    52 => press(&mut keys, KeyCode::Space),
                    64 => {
                        sm.check("how many: FireRed's question", sh.mode == "count" && dialog == "POTION? Certainly.\nHow many would you like?", format!("{dialog:?}"));
                        press(&mut keys, KeyCode::ArrowUp);
                    }
                    76 => {
                        sm.check("how many: two POTIONs come to \u{e000}600", sh.quantity.as_deref() == Some("×02   \u{e000}600"), format!("{:?}", sh.quantity));
                        shot(sm, &mut c, "shop-count");
                    }
                    84 => press(&mut keys, KeyCode::Space),
                    96 => {
                        sm.check("the question: FireRed's, with the total", dialog == "POTION, and you want 2.\nThat will be \u{e000}600. Okay?", format!("{dialog:?}"));
                        shot(sm, &mut c, "shop-confirm");
                    }
                    104 => press(&mut keys, KeyCode::Space),
                    // BL-3245: the money pill while it counts down (the pill is rebuilt as its number changes): three pictures with
                    // the one at 124 below.
                    107 => shot(sm, &mut c, "shop-counting-1"),
                    112 => shot(sm, &mut c, "shop-counting-2"),
                    116 => {
                        sm.check("YES: FireRed's line, the POTIONs in the bag, the money paid", dialog == "Here you are!\nThank you!" && in_bag(&session.data, &session.state, potion) == 2 && money == 2400, format!("{dialog:?}, {} POTION, money {money}", in_bag(&session.data, &session.state, potion)));
                    }
                    124 => shot(sm, &mut c, "shop-bought"),
                    132 => press(&mut keys, KeyCode::Space),
                    // Too little money for a POTION (300).
                    140 => {
                        session.state.money = 250;
                        press(&mut keys, KeyCode::Space);
                    }
                    152 => {
                        sm.check("with too little money: FireRed's line, nothing bought", dialog == "You don't have enough money." && sh.mode == "message", format!("{dialog:?}"));
                        shot(sm, &mut c, "shop-no-money");
                    }
                    160 => press(&mut keys, KeyCode::Space),
                    168 => {
                        session.state.money = 2400;
                        press(&mut keys, KeyCode::ShiftLeft);
                    }
                    180 => {
                        sm.check("B from the list: FireRed's question again", sh.mode == "menu" && sh.line == "Is there anything else I can do?", format!("{:?}", sh.line));
                        press(&mut keys, KeyCode::ArrowRight);
                    }
                    192 => press(&mut keys, KeyCode::Space),
                    204 => {
                        let first = sh.rows.first().cloned().unwrap_or_default();
                        sm.check("SELL lists the bag's POTIONs and what the clerk pays, half", sh.mode == "sell" && first.0 == "POTION" && first.1 == "×2   \u{e000}150", format!("{:?}", sh.rows));
                    }
                    210 => shot(sm, &mut c, "shop-sell"),
                    216 => press(&mut keys, KeyCode::Space),
                    228 => press(&mut keys, KeyCode::ArrowUp),
                    240 => press(&mut keys, KeyCode::Space),
                    252 => {
                        sm.check("SELL asks: I can pay \u{e000}300", dialog == "I can pay \u{e000}300.\nWould that be okay?", format!("{dialog:?}"));
                        shot(sm, &mut c, "shop-sell-confirm");
                    }
                    260 => press(&mut keys, KeyCode::Space),
                    272 => {
                        sm.check(
                            "YES: FireRed's line, the POTIONs gone, the money in",
                            dialog == "Turned over the POTION(S)\nworth \u{e000}300." && in_bag(&session.data, &session.state, potion) == 0 && money == 2700,
                            format!("{dialog:?}, {} POTION, money {money}", in_bag(&session.data, &session.state, potion)),
                        );
                    }
                    280 => shot(sm, &mut c, "shop-sold"),
                    288 => press(&mut keys, KeyCode::Space),
                    300 => press(&mut keys, KeyCode::ShiftLeft),
                    312 => press(&mut keys, KeyCode::ArrowRight),
                    324 => press(&mut keys, KeyCode::ArrowRight),
                    336 => press(&mut keys, KeyCode::Space),
                    348 => sm.check("SEE YA! closes the shop (a ball and the money for one: no net)", !shop.open && in_bag(&session.data, &session.state, ball) == 0, format!("open {}", shop.open)),
                    // The script goes on to its own closing line.
                    _ if u > 348 => {
                        if field.active() || s.game.dialogue.is_some() {
                            if u % 20 == 0 {
                                press(&mut keys, KeyCode::Space);
                            }
                        } else if u > 400 {
                            sm.check("the script goes on: Please come again!", sm.lines.iter().any(|l| l.contains("Please come again!")), format!("{:?}", sm.lines));
                            session.state.money = 3000;
                            let rope = session.data.ids["ITEM_ESCAPE_ROPE"];
                            for slot in session.state.bag.pockets[0].iter_mut() {
                                slot.item = rope;
                                slot.quantity = 1;
                            }
                            s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
                            sm.next(Stage::Full);
                        }
                    }
                    _ => {}
                },
                Stage::Full => match u {
                    20 => press(&mut keys, KeyCode::Space),
                    32 => press(&mut keys, KeyCode::ArrowDown),
                    44 => press(&mut keys, KeyCode::Space),
                    56 => press(&mut keys, KeyCode::Space),
                    68 => press(&mut keys, KeyCode::Space),
                    80 => {
                        sm.check(
                            "a full pocket: FireRed's line, nothing paid",
                            dialog == "You have no more room for this\nitem." && money == 3000 && in_bag(&session.data, &session.state, potion) == 0,
                            format!("{dialog:?}, money {money}"),
                        );
                    }
                    86 => shot(sm, &mut c, "shop-full"),
                    94 => press(&mut keys, KeyCode::Space),
                    106 => press(&mut keys, KeyCode::ShiftLeft),
                    118 => press(&mut keys, KeyCode::ShiftLeft),
                    _ if u > 118 => {
                        if field.active() || s.game.dialogue.is_some() || shop.open {
                            if u % 20 == 0 && !shop.open {
                                press(&mut keys, KeyCode::Space);
                            }
                        } else if u > 200 {
                            // No balls, no money.
                            session.state.money = 0;
                            session.state.bag = Default::default();
                            s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
                            sm.next(Stage::Net);
                        }
                    }
                    _ => {}
                },
                _ => match u {
                    12 => press(&mut keys, KeyCode::ShiftLeft),
                    24 => {
                        sm.check("no balls and no money: the clerk gives five", shop.open && dialog.starts_with("You have no POKé BALLS?") && in_bag(&session.data, &session.state, ball) == 5, format!("{dialog:?}, {} balls", in_bag(&session.data, &session.state, ball)));
                    }
                    30 => shot(sm, &mut c, "shop-net"),
                    38 => press(&mut keys, KeyCode::Space),
                    _ if u > 38 => {
                        if field.active() || s.game.dialogue.is_some() {
                            if u % 20 == 0 {
                                press(&mut keys, KeyCode::Space);
                            }
                        } else if u > 100 {
                            sm.check("the shop closes after the net", !shop.open, String::new());
                            finish(sm, &path, &session, &mut exit);
                        }
                    }
                    _ => {}
                },
            }
        }
        // B-14: the Viridian Forest's trainer who sees two or more cells. The player is set in his sight with a strong team; his "!"
        // asks for his song, the battle for the battle's, and the field's song is asked for again when it ends.
        Stage::Spot => {
            if sm.t == 1 {
                p.actor_scenes = true;
                p.field_scripts = true;
                let persistence::Session { data, state, .. } = &mut *session;
                let mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, 4, 40, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
                state.party.insert(0, mon);
                s.place("viridian_forest", Cell(1, 1), None);
                return;
            }
            if sm.t == 60 {
                // The people of the forest are made: the player goes where one of them sees two cells.
                let found = field.actors.actors.iter().find(|a| a.present && a.object.trainer_type != 0 && a.object.trainer_sight >= 2).map(|a| (a.at, a.facing, a.object.trainer_sight as i32));
                let Some((at, facing, sight)) = found else {
                    sm.check("a trainer of the forest stands where he can see the player", false, "none found".into());
                    finish(sm, &path, &session, &mut exit);
                    return;
                };
                s.place("viridian_forest", Cell(at.0 + facing.0 * sight, at.1 + facing.1 * sight), Some(Cell(-facing.0, -facing.1)));
                return;
            }
            if sm.t > 60 {
                if battle.active {
                    sm.talked = true;
                    // The battle runs for a while; then the player wins it, as the grass smoke's whiteout loses one: the result is set
                    // and the field's script goes on (the battle's own turns are the battle smokes').
                    if sm.battle_from.is_none() {
                        shot(sm, &mut c, "shop-trainer-spot");
                    }
                    let from = *sm.battle_from.get_or_insert(sm.t);
                    if sm.t >= from + 120 {
                        battle.battle.winner = Some(0);
                        battle.active = false;
                    }
                } else if sm.t % 12 == 0 {
                    // The trainer's first line, and the pages after it, until his battle begins; and, once he is beaten, his
                    // words after it (the script waits for a button at each, as FireRed's does) until the map's song is back
                    // (`fadedefaultbgm` follows the last of them).
                    keys.press(KeyCode::Space);
                }
                let ended = sm.talked && !battle.active;
                if ended && sm.open_t.is_none() {
                    sm.open_t = Some(sm.t);
                }
                if sm.open_t.is_some_and(|at| sm.t > at + 600) || sm.t > 6000 {
                    let line: Vec<&str> = music.timeline.iter().map(|(_, t)| t.as_str()).collect();
                    let spotted = line.iter().position(|t| t.starts_with("encounter song-28"));
                    let fights = line.iter().position(|t| *t == "theme battle_trainer");
                    let after = fights.and_then(|f| line.iter().skip(f + 1).find(|t| t.starts_with("theme") && **t != "theme battle_trainer"));
                    let log: Vec<String> = music.timeline.iter().map(|(at, t)| format!("{at:.2}s {t}")).collect();
                    eprintln!("[trainer-music] {}", log.join("; "));
                    sm.check(
                        "a trainer who spots the player asks for his song, the battle for its own, the field for its own again",
                        matches!((spotted, fights), (Some(a), Some(b)) if a < b) && after.is_some(),
                        log.join("; "),
                    );
                    finish(sm, &path, &session, &mut exit);
                }
            }
        }
        Stage::Done => {}
    }
}

fn finish(sm: &mut ShopSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let only_music = std::env::args().any(|a| a == "--trainer-music");
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= if only_music { 1 } else { 15 };
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("{}: {}", if only_music { "trainer music smoke" } else { "shop smoke" }, if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
