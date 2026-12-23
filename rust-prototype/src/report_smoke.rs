//! `--report-smoke`, hidden and silent, in a fresh folder of its own: the two ways a player reports a problem, through the real path, ending
//! at the address SEND IT opens and the text it copies. A seam (report.rs `set_send_seam`) writes both to files in the run's folder in place of
//! the browser and the clipboard; everything before it is the game's own code, driven by keys:
//!   1. the launcher after a run that did not end by itself: the cursor on REPORT A PROBLEM, A (Space) -> `report-smoke-launcher-address.txt`
//!      and `report-smoke-launcher-text.txt` (the crash log's newest entries, scrubbed);
//!   2. in the game: F8 -> the kind (STUCK OR CANNOT GO ON) -> the line (typed) -> DONE -> SEND IT -> `report-smoke-ingame-address.txt` and
//!      `report-smoke-ingame-text.txt` (report.txt as saved with the kind and the line).
//! It passes only if both pairs of files exist, each address starts with the project's issues/new page and fills the form (template, kind, version),
//! and each text is the report. Result: `report-smoke-result.json`; exit 1 on failure. Nothing is ever opened, copied or sent.
use super::{launcher, persistence, report};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use std::path::PathBuf;

const ISSUES: &str = "https://github.com/navyas321/firered-reforged-3d/issues/new";
/// The line typed on the report's own line page.
const LINE: &str = "report smoke";
/// What the crash log's entry the launcher copies says, so the text can be told from any other.
const CRASH_MESSAGE: &str = "the report smoke's own crash entry";

#[derive(Resource, Default)]
pub(super) struct ReportSmoke {
    result: Option<PathBuf>,
    /// The run's folder: the seam's files are in it.
    dir: PathBuf,
    /// The fresh folder the saves (and so the reports) go in.
    pub saves: PathBuf,
    step: u32,
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    checks: Vec<serde_json::Value>,
    typed: bool,
}

impl ReportSmoke {
    pub fn new(enabled: bool, result: PathBuf, saves: PathBuf, dir: PathBuf) -> Self {
        if enabled {
            let _ = std::fs::remove_dir_all(&saves);
            let _ = std::fs::create_dir_all(&saves);
            for who in ["launcher", "ingame"] {
                let _ = std::fs::remove_file(dir.join(format!("report-smoke-{who}-address.txt")));
                let _ = std::fs::remove_file(dir.join(format!("report-smoke-{who}-text.txt")));
            }
            // The crash log the launcher's entry puts on the clipboard: one entry, as a run that did not end by itself leaves.
            firered_native_prototype::crash_log::record_in_with_log(&dir, "closed unexpectedly", "main", CRASH_MESSAGE, "", &["a line of the crashed run".to_string()]);
        }
        Self { result: enabled.then_some(result), saves, dir, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[report-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self) {
        self.step += 1;
        self.t = 0;
    }
    fn read(&self, who: &str, what: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(format!("report-smoke-{who}-{what}.txt"))).ok()
    }
    /// The address and text of one way: both files there, the address the issues page filled in, the text said to be the report.
    fn check_pair(&mut self, who: &str, text_has: &[&str]) {
        let (address, text) = (self.read(who, "address"), self.read(who, "text"));
        self.check(&format!("{who}: the address and the text were written"), address.is_some() && text.as_ref().is_some_and(|t| !t.trim().is_empty()), format!("address {address:?}, {} letters of text", text.as_ref().map_or(0, String::len)));
        let address = address.unwrap_or_default();
        self.check(
            &format!("{who}: the address is the issues/new page with the form, a kind and the version filled in"),
            address.starts_with(&format!("{ISSUES}?template=problem.yml&title=")) && address.contains("&kind=") && address.contains("&version="),
            address,
        );
        let text = text.unwrap_or_default();
        self.check(&format!("{who}: the text is the report"), text_has.iter().all(|w| text.contains(w)), format!("wants {text_has:?}; {} letters", text.len()));
    }
}

fn typed_key(key: KeyCode, text: &str) -> KeyboardInput {
    KeyboardInput { key_code: key, logical_key: Key::Character(text.into()), state: ButtonState::Pressed, text: Some(text.into()), repeat: false, window: Entity::PLACEHOLDER }
}

/// Plays the keys and checks each step (PreUpdate, after the controller translation, before the report screen reads its keys).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut sm: ResMut<ReportSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut title: ResMut<launcher::Launcher>,
    screen: Res<report::ReportScreen>,
    session: Res<persistence::Session>,
    mut typing: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::Enter, KeyCode::ArrowDown, KeyCode::F8] {
        keys.release(k);
    }
    match sm.step {
        // The launcher, with the last run's crash noticed: the cursor on REPORT A PROBLEM, then A.
        0 => {
            if sm.t == 90 {
                let found = title.select_report();
                sm.check("the launcher offers REPORT A PROBLEM after a run that did not end by itself", found, String::new());
                if !found {
                    sm.step = 98;
                    sm.t = 0;
                }
            } else if sm.t == 100 {
                keys.press(KeyCode::Space);
            } else if sm.t > 100 && !title.sent.is_empty() {
                sm.check("the launcher's entry made an address", title.sent[0].starts_with(ISSUES), title.sent[0].clone());
                sm.check_pair("launcher", &[CRASH_MESSAGE]);
                title.open = false;
                title.just_changed = false;
                sm.next();
            } else if sm.t > 400 {
                sm.check("the launcher's entry was chosen", false, "nothing sent after 300 frames".into());
                sm.step = 98;
                sm.t = 0;
            }
        }
        // In the game: F8 opens the report's own screen on the kind.
        1 => {
            if sm.t > 30 && !screen.open && sm.t % 20 == 0 {
                keys.press(KeyCode::F8);
            }
            if screen.open {
                sm.next();
            } else if sm.t > 600 {
                sm.check("F8 opens the report screen", false, format!("the screen stayed closed (session active: {})", session.active));
                sm.step = 98;
                sm.t = 0;
            }
        }
        // The kind: one Down (STUCK OR CANNOT GO ON), then A.
        2 => {
            if sm.t % 6 == 1 {
                match (screen.page, screen.cursor) {
                    (report::Page::Kind, 0) => keys.press(KeyCode::ArrowDown),
                    (report::Page::Kind, _) => keys.press(KeyCode::Space),
                    (report::Page::Line, _) => sm.next(),
                    _ => {}
                }
            }
            if sm.t > 300 {
                sm.check("the kind page goes on to the line", false, format!("{:?} cursor {}", screen.page, screen.cursor));
                sm.step = 98;
                sm.t = 0;
            }
        }
        // The line: typed letter by letter as a keyboard gives them, then Enter.
        3 => {
            if sm.t % 4 == 1 && !sm.typed {
                let at = screen.line.chars().count();
                match LINE.chars().nth(at) {
                    Some(ch) => {
                        let s = ch.to_string();
                        typing.write(typed_key(if ch == ' ' { KeyCode::Space } else { KeyCode::KeyA }, &s));
                    }
                    None => sm.typed = true,
                }
            } else if sm.typed && screen.line == LINE && sm.t % 4 == 1 {
                sm.check("SEND IT is under the cursor", screen.cursor == 0, format!("cursor {}", screen.cursor));
                keys.press(KeyCode::Enter);
            }
            if screen.page == report::Page::Done {
                sm.check("the typed line is the line", screen.line == LINE, screen.line.clone());
                sm.next();
            } else if sm.t > 400 {
                sm.check("SEND IT under the line goes to the last page", false, format!("line {:?}", screen.line));
                sm.step = 98;
                sm.t = 0;
            }
        }
        // Sent (in a smoke: recorded).
        4 => {
            if sm.t > 6 && !screen.sent.is_empty() {
                let saved = std::fs::read_dir(sm.saves.join("reports")).into_iter().flatten().flatten().map(|e| e.path().join("report.txt")).find(|p| p.exists());
                let saved = saved.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
                sm.check("the report on disk holds the kind and the line", saved.contains("Kind: STUCK OR CANNOT GO ON") && saved.contains(&format!("The player's line: {LINE}")), format!("{} letters", saved.len()));
                sm.check_pair("ingame", &["Kind: STUCK OR CANNOT GO ON", &format!("The player's line: {LINE}"), "The game's last"]);
                let (a, t) = (sm.read("ingame", "address").unwrap_or_default(), sm.read("ingame", "text").unwrap_or_default());
                sm.check("the recorded text is report.txt as saved, whole", t == saved, format!("{} and {} letters", t.len(), saved.len()));
                let files = sm.read("ingame", "files").unwrap_or_default();
                sm.check("the clipboard would hold the picture and the report, never the state", files.lines().any(|f| f == "report.txt") && !files.contains("state.json"), files);
                sm.check("the address holds the report, with the kind and the place", a.contains("&kind=STUCK+OR+CANNOT+GO+ON&") && a.contains("&report=Kind%3A+STUCK+OR+CANNOT+GO+ON") && a.contains("Where%3A+"), a);
                sm.step = 98;
                sm.t = 0;
            } else if sm.t > 300 {
                sm.check("SEND IT sends", false, "nothing recorded after 300 frames".into());
                sm.step = 98;
                sm.t = 0;
            }
        }
        98 | 99 => {
            if sm.t < 20 {
                return;
            }
            let passed = sm.checks.iter().all(|c| c["passed"] == true) && !sm.checks.is_empty() && sm.step == 98;
            let json = serde_json::json!({ "passed": passed, "checks": sm.checks, "frames": sm.frames });
            let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
            let _ = std::fs::remove_dir_all(&sm.saves);
            exit.write(if passed { AppExit::Success } else { AppExit::from_code(1) });
            sm.result = None;
        }
        _ => {}
    }
}
