//! `--launcher-smoke` (BL-3014 T2d, design LAUNCHER-title-and-files.md section 7, test 6), hidden and silent,
//! in a fresh folder of its own: NEW GAME, SAVE (SAVE 1), a new area (the autosave), RETURN TO TITLE,
//! CONTINUE (the autosave, newest, still saving to SAVE 1), RETURN TO TITLE, NEW GAME, SAVE with E then Q
//! (SAVE 2, proposed as the first empty one), RETURN TO TITLE, LOAD GAME SAVE 1, RETURN TO TITLE, then the
//! delete key on LOAD GAME (H-18): NO keeps SAVE 2; YES moves it to the SAVE RECYCLE BIN byte for byte; PUT BACK
//! restores it; a copy deleted for good is gone; the key does nothing on an empty card. It checks the place,
//! the save in use and the files after each step, and never touches the player's saves.
//!
//! Pictures launcher-fresh.png, launcher-save-box.png, launcher-continue.png, launcher-picker.png and
//! launcher-card.png next to the exe; the result to launcher-smoke-result.json; exit 1 on failure.
use super::files::{self, Slot};
use super::{Simulation, launcher, persistence, start_menu};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

type Texts<'w, 's> = Query<'w, 's, (&'static bevy::text::TextLayoutInfo, &'static TextFont, &'static ChildOf)>;

/// Texts under `root` wider than their box or wrapped onto a second line (Fable's review: every row one line).
fn misfits(root: Option<Entity>, texts: &Texts, nodes: &Query<&ComputedNode>, children: &Query<&Children>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(root) = root else { return vec!["nothing drawn".into()] };
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if let (Ok((info, font, parent)), Ok(own)) = (texts.get(e), nodes.get(e)) {
            let height = info.size.y * own.inverse_scale_factor;
            if height > font.font_size * 1.9 {
                out.push(format!("two lines: {:.0} high at size {:.0}", height, font.font_size));
            }
            if let Ok(node) = nodes.get(parent.parent()) {
                if info.size.x > node.size().x + 1. {
                    out.push(format!("too wide: {:.0} > {:.0}", info.size.x, node.size().x));
                }
            }
        }
        if let Ok(c) = children.get(e) {
            stack.extend(c.iter());
        }
    }
    out
}

#[derive(Resource, Default)]
pub(super) struct LauncherSmoke {
    result: Option<PathBuf>,
    /// The fresh folder the saves go in.
    pub saves: PathBuf,
    step: u32,
    /// Frames in this step, and in all.
    t: u32,
    frames: u32,
    /// SAVE 1 as game A saved it, and game A's place then.
    save1: Vec<u8>,
    place1: String,
    /// Frames since SAVE's question came up (None until it does).
    asked: Option<u32>,
    /// The delete walk's sub-step, and SAVE 2 as game B saved it.
    sub: u32,
    save2: Vec<u8>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl LauncherSmoke {
    pub fn new(enabled: bool, result: PathBuf, saves: PathBuf) -> Self {
        if enabled {
            let _ = std::fs::remove_dir_all(&saves);
            let _ = std::fs::create_dir_all(&saves);
        }
        Self { result: enabled.then_some(result), saves, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[launcher-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self) {
        self.step += 1;
        self.t = 0;
        self.asked = None;
    }
}

/// Plays the keys and checks each step (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<LauncherSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut title: ResMut<launcher::Launcher>,
    session: Res<persistence::Session>,
    menu: Res<start_menu::StartMenu>,
    mut exit: MessageWriter<AppExit>,
    (targets, mut window, mut moved, mut clicks): (
        Query<(&launcher::Hit, &ComputedNode, &bevy::ui::UiGlobalTransform)>,
        Query<(Entity, &mut Window), With<bevy::window::PrimaryWindow>>,
        MessageWriter<bevy::window::CursorMoved>,
        MessageWriter<bevy::input::mouse::MouseButtonInput>,
    ),
    (texts, nodes, children, report): (Texts, Query<&ComputedNode>, Query<&Children>, Res<crate::report::ReportScreen>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    sm.frames += 1;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::KeyE, KeyCode::KeyQ, KeyCode::Digit1, KeyCode::Delete] {
        keys.release(k);
    }
    let shot = |sm: &mut LauncherSmoke, c: &mut Commands, name: &str| {
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
        sm.shots.push(format!("{name}.png"));
    };
    let saves = sm.saves.clone();
    let file = |n: usize| files::path(&saves, Slot::Manual(n));
    let autosave = files::path(&saves, Slot::Autosave);
    // Gives up on a step that waits too long, with what it was waiting for.
    if sm.t > 1800 {
        let step = sm.step;
        sm.check(&format!("step {step} finished in time"), false, format!("launcher open {}, menu open {}, map {}", title.open, menu.open, s.game.map));
        sm.step = 99;
    }
    match sm.step {
        // The first start in a fresh folder: NEW GAME, OPTION and QUIT only.
        0 => {
            if sm.t == 60 {
                let entries = launcher::entries(title.newest, false);
                sm.check("a first start shows NEW GAME, OPTION and QUIT", title.open && entries == [launcher::Entry::New, launcher::Entry::Option, launcher::Entry::Quit], format!("open {}, {entries:?}", title.open));
                shot(sm, &mut c, "launcher-fresh");
            } else if sm.t == 80 {
                // The mouse (H-14): over NEW GAME, the first entry here, then a left click.
                let target = targets.iter().find(|(h, _, _)| **h == launcher::Hit::Entry(0)).map(|(_, n, g)| (g.translation, n.inverse_scale_factor()));
                if let (Some((at, inv)), Ok((w, mut win))) = (target, window.single_mut()) {
                    win.set_cursor_position(Some(at * inv));
                    moved.write(bevy::window::CursorMoved { window: w, position: at * inv, delta: None });
                }
                sm.check("the mouse finds NEW GAME on the launcher", target.is_some(), format!("{target:?}"));
            } else if sm.t == 90 || sm.t == 93 {
                if let Ok((w, _)) = window.single() {
                    let state = if sm.t == 90 { bevy::input::ButtonState::Pressed } else { bevy::input::ButtonState::Released };
                    clicks.write(bevy::input::mouse::MouseButtonInput { button: MouseButton::Left, state, window: w });
                }
            } else if sm.t > 90 && !title.open {
                sm.check("a left click on NEW GAME starts a new game", true, "launcher closed".into());
                sm.next();
            }
        }
        // Game A: a team, then SAVE from the start menu. SAVE proposes the first empty save, SAVE 1.
        1 | 6 => {
            if session.state.party.is_empty() {
                if sm.t % 30 == 0 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            let want = if sm.step == 1 { 1 } else { 2 };
            if !menu.open && menu.asking.is_none() && !file(want).exists() {
                if sm.t % 20 == 0 {
                    keys.press(KeyCode::Enter);
                }
            } else if menu.open && menu.asking.is_none() {
                if sm.t % 10 == 0 {
                    if menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)) == Some(start_menu::Entry::Save) {
                        keys.press(KeyCode::Space);
                    } else {
                        keys.press(KeyCode::ArrowDown);
                    }
                }
            } else if menu.asking.is_some() {
                // The save box: proposed save, then (game B) E and Q move it and back; then YES (and YES to
                // FireRed's overwrite question if it comes).
                let a = sm.asked.map_or(0, |a| a + 1);
                sm.asked = Some(a);
                match a {
                    20 => {
                        let proposed = session.manual();
                        sm.check(&format!("SAVE proposes SAVE {want}, the first empty save"), proposed == Some(want), format!("{proposed:?}, file {}", session.folder().display()));
                        if sm.step == 1 {
                            let bad = misfits(menu.root(), &texts, &nodes, &children);
                            sm.check("SAVE's question: every text on one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                            shot(sm, &mut c, "launcher-save-box");
                        }
                    }
                    50 if sm.step == 6 => keys.press(KeyCode::KeyE),
                    70 if sm.step == 6 => {
                        let moved = session.manual();
                        sm.check("E moves SAVE's save to SAVE 3", moved == Some(3), format!("{moved:?}"));
                        keys.press(KeyCode::KeyQ);
                    }
                    100 | 130 => keys.press(KeyCode::Space),
                    _ => {}
                }
            } else if file(want).exists() && !menu.open {
                let ok = sm.step == 1 || std::fs::read(file(1)).ok().as_deref() == Some(&sm.save1[..]);
                sm.check(&format!("SAVE writes SAVE {want}"), ok, if sm.step == 1 { "written".into() } else { "SAVE 1 untouched by game B".into() });
                if sm.step == 1 {
                    sm.save1 = std::fs::read(file(1)).unwrap_or_default();
                    sm.place1 = s.game.map.clone();
                    sm.next();
                } else {
                    // Game B saved: back to the title for LOAD GAME.
                    sm.step = 9;
                    sm.t = 0;
                }
            }
        }
        // A new area: the autosave is written, and remembers SAVE 1.
        2 => {
            if sm.t == 10 {
                let spawn = s.world.map("route1").spawn;
                s.place("route1", spawn, None);
            } else if std::fs::read(&autosave).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["exploration_fixture"]["map"] == "route1") {
                let manual = std::fs::read(&autosave).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["manual"].as_u64());
                sm.check("a new area writes the autosave, which remembers SAVE 1", manual == Some(1), format!("manual {manual:?}"));
                sm.next();
            }
        }
        // RETURN TO TITLE, answering NO to FireRed's save question (steps 3, 7 and 9 alike).
        3 | 7 | 9 => {
            if sm.t == 20 {
                title.ask_return();
            } else if sm.t == 40 {
                keys.press(KeyCode::ArrowDown);
            } else if sm.t == 60 {
                keys.press(KeyCode::Space);
            } else if sm.t > 60 && title.open {
                if sm.step == 3 {
                    sm.check("CONTINUE is the autosave, the newest save", title.newest == Some(Slot::Autosave), format!("{:?}", title.newest));
                }
                sm.next();
            }
        }
        // CONTINUE: the autosave's game, saving to SAVE 1.
        4 => {
            if sm.t == 30 {
                shot(sm, &mut c, "launcher-continue");
            } else if sm.t == 50 {
                keys.press(KeyCode::Space);
            } else if sm.t > 50 && !title.open {
                sm.check("CONTINUE loads the autosave, which saves to SAVE 1", s.game.map == "route1" && session.manual() == Some(1), format!("map {}, save {:?}", s.game.map, session.manual()));
                sm.step = 7;
                sm.t = 0;
            }
        }
        // (Step 7 returns to the title, then:) NEW GAME, after its question.
        8 => {
            match sm.t {
                20 | 30 => keys.press(KeyCode::ArrowDown),
                50 => keys.press(KeyCode::Space),
                70 => {
                    let asking = title.asking();
                    sm.check("NEW GAME asks first when saves exist", asking, format!("{asking}"));
                    keys.press(KeyCode::ArrowUp);
                }
                90 => keys.press(KeyCode::Space),
                t if t > 90 && !title.open => {
                    sm.step = 6;
                    sm.t = 0;
                }
                _ => {}
            }
        }
        // (Step 9 returns to the title, then:) LOAD GAME, SAVE 1.
        10 => {
            match sm.t {
                20 => keys.press(KeyCode::ArrowDown),
                40 => keys.press(KeyCode::Space),
                60 => keys.press(KeyCode::ArrowUp),
                80 => {
                    let bad = misfits(title.root(), &texts, &nodes, &children);
                    sm.check("LOAD GAME: every row one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                    shot(sm, &mut c, "launcher-picker");
                }
                100 => keys.press(KeyCode::Space),
                120 => shot(sm, &mut c, "launcher-card"),
                140 => keys.press(KeyCode::Space),
                t if t > 140 && !title.open => {
                    sm.check("LOAD GAME SAVE 1 brings back game A", s.game.map == sm.place1 && session.manual() == Some(1), format!("map {} (A at {}), save {:?}", s.game.map, sm.place1, session.manual()));
                    sm.step = 11;
                    sm.t = 0;
                }
                _ => {}
            }
        }
        // EXIT the way a player leaves (BL-3060), one press per sub-step: MENU, up to EXIT, "Leave the game?";
        // QUIT THE GAME asks about saving first and B there keeps playing; then TO THE TITLE SCREEN, NO.
        11 => {
            if sm.t < 15 {
                return;
            }
            sm.t = 0;
            let sub = sm.sub;
            sm.sub += 1;
            let exit_at = start_menu::menu_entries(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)).len() - 1;
            match sub {
                0 | 13 => keys.press(KeyCode::Enter),
                1..=8 | 14..=21 => {
                    if menu.highlighted() != exit_at {
                        keys.press(KeyCode::ArrowUp);
                    }
                }
                9 | 22 => {
                    sm.check("MENU opens and reaches EXIT", menu.open && menu.highlighted() == exit_at, format!("open {}, row {}", menu.open, menu.highlighted()));
                    keys.press(KeyCode::Space);
                }
                10 => {
                    sm.check("EXIT asks \"Leave the game?\" instead of closing the menu", menu.open && menu.leaving == Some(0), format!("open {}, {:?}", menu.open, menu.leaving));
                    shot(sm, &mut c, "start-exit");
                    keys.press(KeyCode::ArrowDown);
                }
                11 => keys.press(KeyCode::Space),
                12 => {
                    sm.check("QUIT THE GAME asks FireRed's save question first", !menu.open && title.asking() && !title.open, format!("menu {}, asking {}", menu.open, title.asking()));
                    keys.press(KeyCode::Escape);
                }
                23 => {
                    sm.check("B on that question keeps playing; TO THE TITLE SCREEN is first", !title.asking() && menu.leaving == Some(0), format!("asking {}, {:?}", title.asking(), menu.leaving));
                    keys.press(KeyCode::Space);
                }
                24 => {
                    sm.check("TO THE TITLE SCREEN asks FireRed's save question", title.asking(), format!("{}", title.asking()));
                    keys.press(KeyCode::ArrowDown);
                }
                25 => keys.press(KeyCode::Space),
                _ if title.open => {
                    sm.sub = 0;
                    sm.next();
                }
                _ if sub > 40 => {
                    sm.check("NO goes to the title screen", false, "title not open".into());
                    sm.sub = 0;
                    sm.next();
                }
                _ => {}
            }
        }
        // (Step 11 returns to the title, then:) LOAD GAME and the delete key (H-18), one press per sub-step.
        12 => {
            if sm.t < 15 {
                return;
            }
            sm.t = 0;
            let sub = sm.sub;
            sm.sub += 1;
            let copies = || files::earlier_copies(&saves, Slot::Manual(2));
            match sub {
                0 => keys.press(KeyCode::ArrowDown),
                1 => keys.press(KeyCode::Space),
                2..=7 => {
                    let cur = title.card_cursor();
                    if cur < 2 {
                        keys.press(KeyCode::ArrowDown);
                    } else if cur > 2 {
                        keys.press(KeyCode::ArrowUp);
                    }
                }
                8 => {
                    let cur = title.card_cursor();
                    sm.check("the picker reaches SAVE 2", cur == 2, format!("card {cur}"));
                    sm.save2 = std::fs::read(file(2)).unwrap_or_default();
                    keys.press(KeyCode::Delete);
                }
                9 => {
                    let asking = title.asking();
                    sm.check("Delete on a save asks first", asking, format!("{asking}"));
                    keys.press(KeyCode::Space);
                }
                10 => {
                    sm.check("NO keeps the save", !title.asking() && file(2).exists(), format!("file {}", file(2).exists()));
                    keys.press(KeyCode::Delete);
                }
                11 => keys.press(KeyCode::ArrowUp),
                12 => keys.press(KeyCode::Space),
                13 => {
                    let kept = copies();
                    let same = kept.first().and_then(|c| std::fs::read(&c.path).ok()).as_deref() == Some(&sm.save2[..]);
                    sm.check("YES moves SAVE 2 to the SAVE RECYCLE BIN, byte for byte", !file(2).exists() && kept.len() == 1 && same, format!("file {}, copies {}", file(2).exists(), kept.len()));
                    keys.press(KeyCode::Space);
                }
                14 => keys.press(KeyCode::Space),
                15 => {
                    let bad = misfits(title.root(), &texts, &nodes, &children);
                    sm.check("SAVE RECYCLE BIN: every row one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                    shot(sm, &mut c, "launcher-copies");
                }
                16 => keys.press(KeyCode::Space),
                17 => keys.press(KeyCode::ArrowUp),
                18 => keys.press(KeyCode::Space),
                19 => {
                    let back = std::fs::read(file(2)).ok().as_deref() == Some(&sm.save2[..]);
                    sm.check("PUT BACK restores SAVE 2 byte for byte", back, format!("file {}", file(2).exists()));
                    keys.press(KeyCode::Delete);
                }
                20 => keys.press(KeyCode::ArrowUp),
                21 => keys.press(KeyCode::Space),
                22 | 23 => keys.press(KeyCode::Space),
                24 => keys.press(KeyCode::Delete),
                25 => {
                    let asking = title.asking();
                    sm.check("Delete on a copy asks first", asking, format!("{asking}"));
                    keys.press(KeyCode::ArrowUp);
                }
                26 => keys.press(KeyCode::Space),
                27 => {
                    let left = copies();
                    sm.check("a copy deleted for good is gone from the folder", left.is_empty() && !file(2).exists(), format!("copies {}", left.len()));
                    keys.press(KeyCode::ArrowDown);
                }
                28 => keys.press(KeyCode::Delete),
                _ => {
                    let asking = title.asking();
                    sm.check("Delete does nothing on an empty card", title.card_cursor() == 3 && !asking, format!("card {}, asking {asking}", title.card_cursor()));
                    sm.step = 13;
                    sm.t = 0;
                }
            }
        }
        // RP1: F8 saves a report beside the saves, with its three files and nothing personal in it; the small
        // screen asks the kind, takes a line, and DONE's OPEN THE FOLDER is only recorded in a test run.
        13 => {
            match sm.t {
                10 => keys.press(KeyCode::F8),
                40 => {
                    sm.check("F8 opens the report screen on its kinds", report.open && report.page == crate::report::Page::Kind, format!("open {}, {:?}", report.open, report.page));
                    shot(sm, &mut c, "report-kind");
                }
                50 => keys.press(KeyCode::ArrowDown),
                60 => keys.press(KeyCode::Space),
                75 => {
                    sm.check("A on STUCK OR CANNOT GO ON goes to the line", report.page == crate::report::Page::Line && report.kind == Some(1), format!("{:?}, kind {:?}", report.page, report.kind));
                    keys.press(KeyCode::Enter);
                }
                90 => shot(sm, &mut c, "report-done"),
                100 => keys.press(KeyCode::Space),
                104 => {
                    let sent = report.sent.clone();
                    sm.check(
                        "SEND IT is only recorded in a test run (no browser opens), with the form's address",
                        sent.len() == 1 && sent[0].starts_with(crate::report::SEND_PAGE) && sent[0].contains("kind=STUCK") && report.open,
                        format!("recorded {sent:?}"),
                    );
                    keys.press(KeyCode::ArrowDown);
                }
                108 => keys.press(KeyCode::Space),
                115 => {
                    let opened = report.opened.len();
                    sm.check("OPEN THE FOLDER is only recorded in a test run (nothing opens)", opened == 1 && report.open, format!("recorded {opened}"));
                    keys.press(KeyCode::Escape);
                }
                140 => {
                    let reports = session.folder().join("reports");
                    let dirs: Vec<std::path::PathBuf> = std::fs::read_dir(&reports).into_iter().flatten().flatten().map(|e| e.path()).collect();
                    let files: Vec<String> = dirs.first().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
                    let mut sorted = files.clone();
                    sorted.sort();
                    sm.check("the report has its three files and the screen closed", !report.open && dirs.len() == 1 && sorted == crate::report::FILES, format!("open {}, {} folder(s): {files:?}", report.open, dirs.len()));
                    let text = dirs.first().and_then(|d| std::fs::read_to_string(d.join("report.txt")).ok()).unwrap_or_default();
                    let named = [std::env::var("USERNAME").ok(), std::env::var("COMPUTERNAME").ok()].into_iter().flatten().filter(|n| n.len() >= 2).any(|n| text.to_lowercase().contains(&n.to_lowercase()));
                    sm.check("report.txt holds the kind, names no user and no PC, and says where", !named && text.contains("Kind: STUCK OR CANNOT GO ON") && text.contains("Where: ") && text.contains("The game's last"), format!("{} letters; names the user or PC: {named}", text.len()));
                    sm.step = 98;
                    sm.t = 0;
                }
                _ => {}
            }
        }
        98 | 99 => {
            if sm.t < 30 {
                return;
            }
            let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.step == 98;
            let json = serde_json::json!({
                "passed": passed,
                "checks": sm.checks,
                "pictures": sm.shots,
                "frames": sm.frames,
                "error": (!session.error.is_empty()).then(|| session.error.clone()),
            });
            let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
            // The report the F8 step made stays readable after the run (RP-6 review): its text beside the result.
            if let Some(report) = std::fs::read_dir(sm.saves.join("reports")).into_iter().flatten().flatten().map(|e| e.path().join("report.txt")).find(|p| p.exists()) {
                let _ = std::fs::copy(report, path.with_file_name("launcher-smoke-report.txt"));
            }
            let _ = std::fs::remove_dir_all(&sm.saves);
            exit.write(if passed { AppExit::Success } else { AppExit::from_code(1) });
            sm.result = None;
        }
        _ => {}
    }
}
