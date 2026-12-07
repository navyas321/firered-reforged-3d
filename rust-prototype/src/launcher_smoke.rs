//! `--launcher-smoke` (BL-3014 T2d, design LAUNCHER-title-and-files.md section 7, test 6), hidden and silent,
//! in a fresh folder of its own: NEW GAME, SAVE (SAVE 1), a new area (the autosave), RETURN TO TITLE,
//! CONTINUE (the autosave, newest, still saving to SAVE 1), RETURN TO TITLE, NEW GAME, SAVE's menu (V3-7: it
//! opens on SAVE 2, the first empty one; Down and Up), RETURN TO TITLE, LOAD GAME SAVE 1, RETURN TO TITLE, then
//! the delete key on LOAD GAME (V3-2): NO keeps SAVE 2; YES deletes it for good, no file of it left; the key does
//! nothing on an empty card. It checks the place,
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
    /// Frames the first screen's picture has waited for its place to be drawn.
    fresh_wait: u32,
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
    /// Frames to hold before the next press on Oak's welcome (a picture waits for the stage to be drawn).
    hold: u32,
    /// The welcome's pictures already waited for.
    waited: Vec<String>,
    /// The songs the opening asked for, in order (Music::asked), checked when OAK's first line is up.
    songs_checked: bool,
    /// The welcome's own page with the longest line (Y-16's picture), found when the welcome opens.
    longest: String,
    /// Started as a player starts (ST-12): the title drawn under the cover, the launcher's selection when a key was pressed under it, and
    /// whether the numbers of the lift have been checked.
    under_cover: Option<(bool, String)>,
    /// The sounds asked for when the key went down under the cover (a press there must make none).
    sounds_then: usize,
    lift_checked: bool,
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

/// The check that Oak's welcome named the player and the rival.
const WELCOME_NAMES: &str = "Oak's welcome names the player (typed) and the rival (GARY, the second preset)";

/// The page of the welcome's own texts (OAK's and the adventure pages; none with a name in it) whose longest line has the
/// most letters.
fn longest_page(w: &super::welcome::Welcome) -> String {
    let intro = w.intro();
    let letters = |p: &String| p.split('\n').map(|l| l.chars().count()).max().unwrap_or(0);
    intro
        .texts
        .iter()
        .filter(|(k, raw)| (k.starts_with("gOakSpeech_Text_") || k.starts_with("gPikachuIntro_Text_")) && !raw.contains('{'))
        .filter_map(|(k, _)| intro.pages(k, "", "").ok())
        .flatten()
        .max_by_key(|p| letters(p))
        .unwrap_or_default()
}

/// One press on Oak's welcome every 12 frames: A through the pages; on the name entry A types the highlighted
/// letter, then Enter finishes; on the rival's menu Down twice to GARY. Game A (`pictures`) takes a picture of the
/// controls page, of every page that shows a figure (OAK alone, OAK with NIDORAN F, the player, the rival: 0.10.1,
/// Y-13) and of the name entry, each once its stage is drawn (`ready`: every figure the page shows is on the stage).
fn walk_welcome(sm: &mut LauncherSmoke, c: &mut Commands, keys: &mut ButtonInput<KeyCode>, w: &super::welcome::Welcome, ready: bool, pictures: bool, path: &std::path::Path, (drawn, installed): (usize, usize), asked: &[&'static str]) {
    use super::welcome::Figure;
    if sm.hold > 0 {
        sm.hold -= 1;
        return;
    }
    if sm.longest.is_empty() {
        sm.longest = longest_page(w);
    }
    // BL-3250: the songs FireRed asks for through the opening, in its order, by OAK's first line.
    if w.figure() == Some(Figure::Oak) && !sm.songs_checked {
        sm.songs_checked = true;
        let want = ["new_game_instruct", "new_game_intro", "new_game_exit", "song-292"];
        sm.check("the opening asks for FireRed's songs in its order: the controls guide's, the adventure pages', the exit, OAK's (never a map's)", asked == want, format!("{asked:?}"));
    }
    let moment: Option<String> = if let Some(n) = w.guide_page() {
        Some(format!("welcome-guide-{n}"))
    } else if let Some(n) = w.adventure_page() {
        Some(format!("welcome-adventure-{n}"))
    } else if w.exiting() {
        Some("welcome-exit".into())
    } else if w.line == sm.longest {
        Some("welcome-longest".into())
    } else if w.nidoran_shown() {
        Some("welcome-oak".into())
    } else if w.entry.is_some() {
        Some("welcome-name".into())
    } else if w.asking().is_some() && w.figure() != Some(Figure::Rival) {
        None
    } else if w.figure() == Some(Figure::Oak) {
        Some("welcome-oak-alone".into())
    } else if w.figure() == Some(Figure::Player) {
        Some("welcome-player".into())
    } else if w.figure() == Some(Figure::Rival) {
        Some("welcome-rival".into())
    } else {
        None
    };
    if let Some(name) = moment.filter(|n| pictures && !sm.shots.iter().any(|s| s == &format!("{n}.png"))) {
        if !ready {
            // The figures take a moment to draw: wait for them (the step's own time limit ends a wait that never does).
            return;
        }
        if !sm.waited.contains(&name) {
            // Drawn: a few frames for the screen to show it, then the picture.
            sm.waited.push(name);
            sm.hold = 8;
            return;
        }
        // BL-3250: a page that should show a figure shows one on screen: counted from the drawn entities (the stage's
        // figures), whichever the page: OAK, the player, the rival, NIDORAN F, PIKACHU.
        // (The name entry is a page of its own: no stage under it.)
        // Counted over the figures whose model is in the run's assets: such a figure passes only as its real model, never as a
        // stand-in (a letter disc); the name entry is a page of its own.
        let should = if w.entry.is_some() { 0 } else { installed };
        if should > 0 {
            sm.check(&format!("{name}: the page's {should} figure(s) are on screen"), drawn >= should, format!("{drawn} drawn"));
        }
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
        sm.shots.push(format!("{name}.png"));
        sm.hold = 10;
        return;
    }
    if sm.t % 12 != 0 {
        return;
    }
    keys.press(super::welcome_screen::smoke_key(w));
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
    (texts, nodes, children, report, welcome): (Texts, Query<&ComputedNode>, Query<&Children>, Res<crate::report::ReportScreen>, Res<super::welcome_screen::WelcomeScreen>),
    (figures, music, catalog): (Query<&ComputedNode, With<super::welcome_screen::StageFigure>>, Res<super::music::Music>, Res<super::models::Catalog>),
    (residency, server, gate, start, sound): (Res<super::models::SceneResidency>, Res<AssetServer>, Option<Res<super::title_gate::TitleGate>>, Res<super::title_gate::StartLog>, Res<super::sound_device::SoundPlayer>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    sm.frames += 1;
    sm.t += 1;

    // The first screen is pictured once its place is drawn: the step's clock stays ten frames short of the picture
    // until the map's Let's Go scenery has loaded (a picture in the run's first second showed the buildings' shadows
    // only), ten seconds at most.
    // (Counted once each ten frames: 240 is 2400 frames, ten seconds at the run's 240 a second.)
    if sm.step == 0 && sm.t == 60 && sm.fresh_wait < 240 {
        let ready = residency.handles.get(&s.game.map).is_none_or(|scenes| scenes.iter().all(|h| server.is_loaded_with_dependencies(h)));
        if !ready {
            sm.t = 50;
            sm.fresh_wait += 1;
        }
    }
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyE, KeyCode::KeyQ, KeyCode::Digit1, KeyCode::Delete] {
        keys.release(k);
    }
    // Started as a player starts (ST-12): nothing is chosen or pictured while the title's gate is held, but the title is drawn under the cover
    // and a key pressed then must do nothing. The first step's clock starts once the numbers after the lift are in.
    if !super::title_gate::allows(gate.as_deref()) {
        if title.root().is_some() && sm.under_cover.is_none() {
            sm.under_cover = Some((true, title.selection()));
            sm.sounds_then = sound.sounds.requests().len();
            keys.press(KeyCode::Enter);
            keys.press(KeyCode::ArrowDown);
        }
        sm.t = 0;
        return;
    }
    if !sm.lift_checked {
        let Some(o) = start.outcome else {
            sm.t = 0;
            return;
        };
        sm.lift_checked = true;
        let (drawn, before) = sm.under_cover.clone().unwrap_or((false, String::new()));
        sm.check("the title is drawn under the cover, before the lift", drawn, "the launcher had a root while the gate was held".into());
        sm.check("a key pressed under the cover does nothing", title.open && title.pending.is_none() && title.selection() == before, format!("{} (was {before}), pending {:?}", title.selection(), title.pending.is_some()));
        let heard = sound.sounds.requests().len().saturating_sub(sm.sounds_then);
        sm.check("a key pressed under the cover makes no sound", heard == 0, format!("{heard} sound(s) asked for before the lift"));
        sm.check("at the lift no file or person is still loading", o.pending_at_lift == 0, format!("{} not over", o.pending_at_lift));
        sm.check("nothing arrives after the lift: 0 files, 0 pipelines, the same drawn count", o.files == 0 && o.pipeline_frames == 0 && o.drawn_then == o.drawn_now, format!("{o:?}"));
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
                // Y-8 (S-3): FREE PLAY under NEW GAME.
                sm.check("a first start shows NEW GAME, FREE PLAY, OPTION and QUIT", title.open && entries == [launcher::Entry::New, launcher::Entry::FreePlay, launcher::Entry::Option, launcher::Entry::Quit], format!("open {}, {entries:?}", title.open));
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
        // Game A: Oak's welcome (NEW GAME is a Story game, S-3), then SAVE from the start menu (a Story game has no
        // team yet; FireRed saves without one). SAVE proposes the first empty save, SAVE 1.
        1 | 6 => {
            if let Some(w) = &welcome.welcome {
                let drawn = figures.iter().filter(|n| n.size().x > 1. && n.size().y > 1.).count();
                let installed = welcome.shown_keys(Some(&catalog)).into_iter().filter(|k| catalog.has(k)).count();
                walk_welcome(sm, &mut c, &mut keys, w, welcome.stage_ready(), sm.step == 1, &path, (drawn, installed), &music.asked);
                return;
            }
            if sm.step == 1 && sm.t > 0 && !sm.checks.iter().any(|c| c["check"] == WELCOME_NAMES) {
                let names = (session.state.player_name.clone(), session.state.rival_name.clone());
                let ok = names.0.as_ref().is_some_and(|n| !n.is_empty() && n.chars().count() <= firered_native_prototype::intro::NAME_LENGTH)
                    && names.1.as_deref() == Some("GARY");
                sm.check(WELCOME_NAMES, ok, format!("{names:?}"));
            }
            if session.state.play() == firered_native_prototype::core::Play::Free && session.state.party.is_empty() {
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
            } else if menu.open && menu.asking.is_none() && menu.picking.is_none() {
                if sm.t % 10 == 0 {
                    if menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)) == Some(start_menu::Entry::Save) {
                        keys.press(KeyCode::Space);
                    } else {
                        keys.press(KeyCode::ArrowDown);
                    }
                }
            } else if menu.picking.is_some() && menu.asking.is_none() {
                // SAVE's menu (V3-7): it opens on the first empty save; (game B) Down moves to SAVE 3 and Up back;
                // A on an empty save writes it at once.
                let a = sm.asked.map_or(0, |a| a + 1);
                sm.asked = Some(a);
                match a {
                    20 => {
                        let picked = menu.picking;
                        sm.check(&format!("SAVE's menu opens on SAVE {want}, the first empty save"), picked == Some(want), format!("{picked:?}, file {}", session.folder().display()));
                        if sm.step == 1 {
                            let bad = misfits(menu.root(), &texts, &nodes, &children);
                            sm.check("SAVE's menu: every text on one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                            shot(sm, &mut c, "launcher-save-menu");
                        } else {
                            // Game B: SAVE 1 holds game A, with its facts (V3-7).
                            let bad = misfits(menu.root(), &texts, &nodes, &children);
                            sm.check("SAVE's menu with a filled save: every text on one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                            shot(sm, &mut c, "launcher-save-menu-filled");
                        }
                    }
                    50 if sm.step == 6 => keys.press(KeyCode::ArrowDown),
                    70 if sm.step == 6 => {
                        let moved = menu.picking;
                        sm.check("Down moves SAVE's menu to SAVE 3", moved == Some(3), format!("{moved:?}"));
                        keys.press(KeyCode::ArrowUp);
                    }
                    100 => keys.press(KeyCode::Space),
                    _ => {}
                }
            } else if menu.asking.is_some() {
                // A question would mean a save was not empty: answer it so the run ends, and say so.
                if sm.t % 30 == 0 {
                    sm.check("an empty save is written with no question", false, format!("{:?}", menu.save_ask));
                    keys.press(KeyCode::Space);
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
                title.ask_return(true);
            } else if sm.t == 40 {
                keys.press(KeyCode::ArrowRight);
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
                    keys.press(KeyCode::ArrowLeft);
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
                    keys.press(KeyCode::ArrowRight);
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
                11 => keys.press(KeyCode::ArrowLeft),
                12 => keys.press(KeyCode::Space),
                13 => {
                    // V3-2: YES deletes for good: no file of SAVE 2 is left beside the saves.
                    let left: Vec<String> = std::fs::read_dir(&saves)
                        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("native-state-2")).collect())
                        .unwrap_or_default();
                    sm.check("YES deletes SAVE 2 for good, no file of it left", !file(2).exists() && left.is_empty(), format!("left {left:?}"));
                    let bad = misfits(title.root(), &texts, &nodes, &children);
                    sm.check("LOAD GAME after DELETE: every row one line, inside its box", bad.is_empty(), format!("{bad:?}"));
                    shot(sm, &mut c, "launcher-deleted");
                    keys.press(KeyCode::Delete);
                }
                _ => {
                    let asking = title.asking();
                    sm.check("Delete does nothing on an empty card", title.card_cursor() == 2 && !asking, format!("card {}, asking {asking}", title.card_cursor()));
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
