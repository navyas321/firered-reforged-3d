//! `--team-smoke` (BL-2861 T7, decision D-40), hidden and silent: the Team screen end to end at
//! 1280x720. Opens it with T for a one-Pokemon team, then for a six-Pokemon team with the lead fainted
//! (greyed, and the next one goes first) and one more in the PC; picks slot 1 up and swaps it with slot 3; picks a slot up and puts it back with
//! B; holds Down and checks that only the cursor moved, not the player; checks that it does not open
//! during text; closes it with Esc (which, reaching the field, would close the game) and takes a step.
//! Checks every text box line fits without wrapping. Pictures: team-one.png, team-six.png next to the
//! exe; the result to team-smoke-result.json; exit 1 on failure.
use super::{HUD_GREY, Hud, HudLine, Simulation, persistence, team_screen};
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
}

impl TeamSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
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
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    for k in [KeyCode::Digit1, KeyCode::KeyT, KeyCode::Space, KeyCode::ShiftLeft, KeyCode::Escape] {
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
        let file = path.with_file_name(format!("{name}.png"));
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        sm.shots.push(format!("{name}.png"));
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
                sm.step = 99;
                sm.wait = 5;
            }
        }
        _ => {}
    }
}
