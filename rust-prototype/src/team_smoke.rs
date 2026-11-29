//! `--team-smoke` (BL-2861 T7, decision D-40), hidden and silent: the Team screen end to end at
//! 1280x720. Opens it with T for a one-Pokemon team, then for a six-Pokemon team with the lead fainted
//! (greyed, and the next one goes first) and one more in the PC; picks slot 1 up and swaps it with slot 3; picks a slot up and puts it back with
//! B; holds Down and checks that only the cursor moved, not the player; checks that it does not open
//! during text; closes it with Esc (which, reaching the field, would close the game) and takes a step.
//! Checks every text box line fits without wrapping. Then opens the start menu (BL-2977), checks each
//! card's picture, opens POKeMON from it, closes it (the menu comes back) and closes the menu with B.
//! With --no-models (as without Let's Go files) or --hide-model caterpie (one kind missing among five
//! with models), the cards show FireRed's battle picture or the letter disc instead (D-71).
//! Pictures: team-one, team-six, team-menu and team-menu-pokemon (.png, with -no-models or -one-missing
//! added in those runs) next to the exe; the result to team-smoke-result.json; exit 1 on failure.
use super::ui_parts::Portrait;
use super::{HUD_GREY, Hud, HudLine, Simulation, battle_screen, models, persistence, portraits, start_menu, team_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::text::TextLayoutInfo;
use bevy::window::PrimaryWindow;
use firered_native_prototype::Cell;
use std::path::PathBuf;

#[derive(Resource, Default)]
pub(super) struct TeamSmoke {
    result: Option<PathBuf>,
    step: u32,
    wait: u32,
    frames: u32,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    order_before: Vec<u16>,
    position: Option<(Cell, [f32; 2])>,
    step_frames: u32,
    done: bool,
    /// Kinds run without their model (--no-models: all of them; --hide-model a,b: those).
    no_models: bool,
    hidden: Vec<String>,
    /// Added to every picture's name in those runs.
    suffix: String,
}

impl TeamSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let no_models = args.iter().any(|a| a == "--no-models");
        let hidden: Vec<String> = args.iter().position(|a| a == "--hide-model").and_then(|i| args.get(i + 1)).map(|l| l.split(',').map(String::from).collect()).unwrap_or_default();
        let suffix = if no_models { "-no-models" } else if hidden.is_empty() { "" } else { "-one-missing" }.to_string();
        Self { result: enabled.then_some(result), no_models, hidden, suffix, ..default() }
    }
    /// What a card should show for a kind in this run: its model, else FireRed's battle picture when the
    /// ROM provided one, else its first letter.
    fn expected(&self, kind: &str) -> &'static str {
        if !self.no_models && !self.hidden.iter().any(|h| h == kind) {
            "model"
        } else if models::asset_root().join(battle_screen::sprite_path(kind, true)).is_file() {
            "battle picture"
        } else {
            "letter"
        }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[team-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

/// Lines drawn in the text box against lines written: more drawn means a line wrapped.
fn wrapped(text: &str, layout: &TextLayoutInfo) -> (usize, usize) {
    let written = text.lines().count();
    let drawn = layout.glyphs.iter().map(|g| g.line_index + 1).max().unwrap_or(0);
    (written, drawn)
}

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<TeamSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    team: Res<team_screen::Team>,
    (hud, spans): (Query<(&Text, &TextLayoutInfo), With<Hud>>, Query<(&HudLine, &TextSpan, &TextColor)>),
    window: Query<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    (menu, pictures): (Res<start_menu::StartMenu>, Res<portraits::Portraits>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    for k in [KeyCode::Digit1, KeyCode::KeyT, KeyCode::Space, KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Enter, KeyCode::Backspace, KeyCode::ArrowRight] {
        keys.release(k);
    }
    // Down is held on purpose in two steps; a tap everywhere else.
    if !matches!(sm.step, 12 | 15) {
        keys.release(KeyCode::ArrowDown);
    }
    if sm.wait > 0 {
        sm.wait -= 1;
        return;
    }
    // The text box as drawn: its text, then the coloured lines after it.
    let (mut text, layout) = hud.single().map(|(t, l)| (t.0.clone(), l.clone())).unwrap_or_default();
    let mut tail: Vec<(usize, String, bool)> = spans.iter().map(|(i, s, c)| (i.0, s.0.clone(), c.0 == HUD_GREY)).collect();
    tail.sort_by_key(|t| t.0);
    for (_, line, _) in &tail {
        text.push_str(line);
    }
    let greyed: Vec<String> = tail.iter().filter(|t| t.2 && !t.1.is_empty()).map(|t| t.1.trim().to_string()).collect();
    let species = |session: &persistence::Session| session.state.party.iter().map(|m| m.species).collect::<Vec<_>>();
    let finish = sm.frames > 20_000 || sm.step == 99;
    if finish {
        if sm.frames > 20_000 {
            let step = sm.step;
            sm.check("finishes in time", false, format!("stopped at step {step}"));
        }
        let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.step == 99;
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
        println!("team smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
        return;
    }
    let shot = |sm: &mut TeamSmoke, c: &mut Commands, name: &str| {
        let name = format!("{name}{}.png", sm.suffix);
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(&name)));
        sm.shots.push(name);
    };
    let fits = |sm: &mut TeamSmoke, what: &str, text: &str, layout: &TextLayoutInfo| {
        let (written, drawn) = wrapped(text, layout);
        sm.check(&format!("{what}: every line fits"), written > 0 && drawn == written, format!("{written} lines written, {drawn} drawn"));
    };
    match sm.step {
        // Pick the starter, go to Route 1.
        0 => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            s.place("route1", Cell(10, 6), None);
            sm.step = 1;
            // Long enough for the route's scenery to load before the first picture.
            sm.wait = 240;
        }
        // The field prompt names T; open the screen with one Pokemon.
        1 => {
            let ok = text.contains("T: Team");
            sm.check("the field prompt names T: Team", ok, text.lines().nth(1).unwrap_or("").to_string());
            fits(sm, "field prompt", &text, &layout);
            keys.press(KeyCode::KeyT);
            sm.step = 2;
            sm.wait = 20;
        }
        2 => {
            let one = text.lines().filter(|l| l.contains(" Lv ")).count();
            sm.check("opens with T", team.open, format!("open = {}", team.open));
            sm.check(
                "one-Pokemon team: one slot, goes first, no PC line while the PC is empty",
                one == 1 && text.contains("goes first") && !text.contains("in the PC"),
                text.replace('\n', " | "),
            );
            fits(sm, "one-Pokemon team", &text, &layout);
            shot(sm, &mut c, "team-one");
            sm.step = 3;
            sm.wait = 30;
        }
        3 => {
            keys.press(KeyCode::KeyT);
            sm.step = 4;
            sm.wait = 10;
        }
        // Closed with T; fill the team (one fainted, a nickname) and one more for the PC.
        4 => {
            sm.check("closes with T", !team.open, format!("open = {}", team.open));
            let persistence::Session { data, state, .. } = &mut *session;
            for (name, level) in [("PIDGEY", 4), ("RATTATA", 3), ("CATERPIE", 5), ("WEEDLE", 4), ("SPEAROW", 6), ("MANKEY", 5)] {
                match firered_native_prototype::encounter::create_land_mon(data, state, name, level) {
                    Ok(m) => {
                        let _ = state.give_mon(data, m);
                    }
                    Err(e) => eprintln!("[team-smoke] {name}: {e}"),
                }
            }
            // The lead has fainted: it stays in slot 1, greyed; slot 2 goes first.
            if let Some(m) = state.party.get_mut(0) {
                m.hp = 0;
            }
            if let Some(m) = state.party.get_mut(1) {
                m.nickname = Some("SKY".into());
            }
            sm.order_before = species(&session);
            keys.press(KeyCode::KeyT);
            sm.step = 5;
            sm.wait = 20;
        }
        5 => {
            let slots = text.lines().filter(|l| l.contains(" Lv ")).count();
            sm.check(
                "six-Pokemon team: six slots, fainted, nickname, PC line",
                team.open && slots == 6 && text.contains("fainted") && text.contains("SKY") && text.contains("1 in the PC"),
                text.replace('\n', " | "),
            );
            fits(sm, "six-Pokemon team", &text, &layout);
            sm.check(
                "the fainted Pokemon, and only it, is greyed",
                greyed.len() == 1 && greyed[0].contains("BULBASAUR") && greyed[0].contains("fainted"),
                format!("{greyed:?}"),
            );
            let first = text.lines().filter(|l| l.contains("goes first")).collect::<Vec<_>>();
            sm.check("a fainted slot 1: the first healthy one goes first", first.len() == 1 && first[0].contains("SKY"), format!("{first:?}"));
            shot(sm, &mut c, "team-six");
            sm.position = Some((s.game.position, s.free.position));
            sm.step = 50;
            sm.wait = 10;
        }
        // A on slot 1 picks it up (after the picture, so it shows the team as it opens).
        50 => {
            keys.press(KeyCode::Space);
            sm.step = 6;
            sm.wait = 4;
        }
        6 | 7 => {
            keys.press(KeyCode::ArrowDown);
            sm.step += 1;
            sm.wait = 4;
        }
        // Released between presses.
        8 => {
            keys.release(KeyCode::ArrowDown);
            sm.check("A picks slot 1 up", team.picked == Some(0) && team.cursor == 2, format!("picked {:?}, cursor {}", team.picked, team.cursor));
            keys.press(KeyCode::Space);
            sm.step = 9;
            sm.wait = 4;
        }
        // A on slot 3 swaps the two.
        9 => {
            let now = species(&session);
            let b = &sm.order_before;
            let swapped = now.len() == 6 && b.len() == 6 && now[0] == b[2] && now[2] == b[0] && now[1..2] == b[1..2] && now[3..] == b[3..];
            sm.check("A on slot 3 swaps slots 1 and 3", swapped && team.picked.is_none(), format!("before {b:?}, after {now:?}"));
            let first = text.lines().filter(|l| l.contains("goes first")).collect::<Vec<_>>();
            sm.check("the healthy new slot 1 goes first", first.len() == 1 && first[0].contains("RATTATA"), format!("{first:?}"));
            keys.press(KeyCode::Space);
            sm.step = 10;
            sm.wait = 4;
        }
        // B with a slot picked up puts it back; the screen stays open.
        10 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 11;
            sm.wait = 4;
        }
        11 => {
            sm.check("B puts a picked-up slot back", team.open && team.picked.is_none(), format!("open {}, picked {:?}", team.open, team.picked));
            // Hold Down for half a second: the cursor moves once, the player does not.
            keys.press(KeyCode::ArrowDown);
            sm.step = 12;
            sm.wait = 30;
        }
        12 => {
            keys.release(KeyCode::ArrowDown);
            let still = sm.position.is_some_and(|(cell, free)| cell == s.game.position && free == s.free.position);
            sm.check("the world stands still: Down moved the cursor, not the player", still && team.cursor == 3, format!("cursor {}, player {:?}", team.cursor, s.game.position));
            // Esc closes; reaching the field it would close the game.
            keys.press(KeyCode::Escape);
            sm.step = 13;
            sm.wait = 10;
        }
        13 => {
            sm.check("Esc closes", !team.open, format!("open = {}", team.open));
            // Not during text.
            s.game.dialogue = Some(("SIGN".into(), vec!["A test line.".into()], 0));
            keys.press(KeyCode::KeyT);
            sm.step = 14;
            sm.wait = 6;
        }
        14 => {
            sm.check("does not open during text", !team.open, format!("open = {}", team.open));
            s.game.dialogue = None;
            sm.position = Some((s.game.position, s.free.position));
            sm.step_frames = 0;
            sm.step = 15;
            sm.wait = 10;
        }
        // A step afterwards.
        15 => {
            keys.press(KeyCode::ArrowDown);
            sm.step_frames += 1;
            let moved = sm.position.is_some_and(|(cell, _)| cell != s.game.position);
            if moved || sm.step_frames > 120 {
                keys.release(KeyCode::ArrowDown);
                sm.check("the player can walk after it closes", moved, format!("{} frames, at {:?}", sm.step_frames, s.game.position));
                sm.step = 16;
                sm.wait = 5;
            }
        }
        // The start menu (BL-2977): Enter opens it; the cards' pictures, once the models are drawn.
        16 => {
            keys.press(KeyCode::Enter);
            sm.step_frames = 0;
            sm.step = 17;
            sm.wait = 20;
        }
        17 => {
            sm.step_frames += 1;
            if !pictures.done && sm.step_frames < 900 {
                return;
            }
            sm.check("Enter opens the start menu", menu.open, format!("open = {}", menu.open));
            let kinds: Vec<String> = session.state.party.iter().map(|m| models::species_key(&session.data, m.species)).collect();
            let shown: Vec<String> = kinds
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let got = match pictures.picture(i) {
                        Portrait::Model(_) => "model",
                        Portrait::Battle(_) => "battle picture",
                        Portrait::Letter(_) => "letter",
                        Portrait::Item(_) => "item",
                    };
                    format!("{k}: {got} (expected {})", sm.expected(k))
                })
                .collect();
            let right = kinds.iter().enumerate().all(|(i, k)| shown[i].starts_with(&format!("{k}: {} ", sm.expected(k))));
            sm.check("each card shows its model, else its battle picture, else its letter", right && kinds.len() == 6, shown.join("; "));
            shot(sm, &mut c, "team-menu");
            sm.step = 18;
            sm.wait = 30;
        }
        // POKeMON (the cursor starts on it) opens the Team screen.
        18 => {
            keys.press(KeyCode::Space);
            sm.step = 19;
            sm.wait = 20;
        }
        19 => {
            sm.check("POKeMON in the start menu opens the Team screen", team.open && !menu.open, format!("team {}, start menu {}", team.open, menu.open));
            shot(sm, &mut c, "team-menu-pokemon");
            sm.step = 20;
            sm.wait = 30;
        }
        20 => {
            keys.press(KeyCode::KeyT);
            sm.step = 21;
            sm.wait = 20;
        }
        21 => {
            sm.check("closing the Team screen returns to the start menu", !team.open && menu.open, format!("team {}, start menu {}", team.open, menu.open));
            keys.press(KeyCode::Backspace);
            sm.step = 22;
            sm.wait = 20;
        }
        22 => {
            sm.check("B closes the start menu", !menu.open, format!("open = {}", menu.open));
            keys.press(KeyCode::Enter);
            sm.step = 23;
            sm.wait = 20;
        }
        // SAVE asks FireRed's question first: NO goes back to the menu, YES saves (test runs never save:
        // the game says so) and closes the menu.
        23 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 24;
            sm.wait = 6;
        }
        24 => {
            keys.press(KeyCode::Space);
            sm.step = 25;
            sm.wait = 20;
        }
        25 => {
            sm.check("SAVE asks first, YES highlighted", menu.open && menu.asking == Some(true), format!("open {}, asking {:?}", menu.open, menu.asking));
            shot(sm, &mut c, "team-menu-save");
            sm.step = 26;
            sm.wait = 30;
        }
        26 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 27;
            sm.wait = 6;
        }
        27 => {
            sm.check("right moves to NO", menu.asking == Some(false), format!("asking {:?}", menu.asking));
            keys.press(KeyCode::Space);
            sm.step = 28;
            sm.wait = 10;
        }
        28 => {
            let notice = session.notice.as_ref().map(|n| n.0.clone());
            sm.check("NO goes back to the menu without saving", menu.open && menu.asking.is_none() && notice.is_none(), format!("open {}, asking {:?}, notice {notice:?}", menu.open, menu.asking));
            keys.press(KeyCode::Space);
            sm.step = 29;
            sm.wait = 10;
        }
        29 => {
            sm.check("SAVE again asks again", menu.asking == Some(true), format!("asking {:?}", menu.asking));
            // Enter on YES answers YES (the usual keyboard key for yes).
            keys.press(KeyCode::Enter);
            sm.step = 30;
            sm.wait = 10;
        }
        30 => {
            let notice = session.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
            sm.check("Enter on YES saves and closes the menu", !menu.open && notice.contains("Saving is off for this run"), format!("open {}, notice {notice:?}", menu.open));
            sm.step = 99;
            sm.wait = 5;
        }
        _ => {}
    }
}
