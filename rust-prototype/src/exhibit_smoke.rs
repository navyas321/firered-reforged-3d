//! `--exhibit-smoke --field-scripts --actor-scenes` (0.10.5), hidden and silent, a Story game with FireRed's scripts on: the Pewter
//! Museum's two fossil exhibits read as a player reads them (A on the sign): the close view of the exhibit's own model opens at
//! FireRed's OpenMuseumFossilPic, FireRed's text runs under it, the view closes at CloseMuseumFossilPic and the camera is the world's
//! again. Six pictures exhibit-*.png next to the exe (the strip); the result to exhibit-smoke-result.json; exit 1 on failure.
use super::{Preferences, Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::Play;
use std::path::PathBuf;

const SIGNS: [(&str, &str); 2] = [
    ("PewterCity_Museum_1F_EventScript_AerodactylFossil", "AERODACTYL Fossil"),
    ("PewterCity_Museum_1F_EventScript_KabutopsFossil", "KABUTOPS Fossil"),
];
/// Frames the view stands before each picture (the model's scene loads and the text writes out first).
const OPEN_SHOTS: [u32; 2] = [40, 150];

#[derive(Resource, Default)]
pub(super) struct ExhibitSmoke {
    result: Option<PathBuf>,
    /// The exhibit being read (0 AERODACTYL, 1 KABUTOPS), frames in this stage, and whether A was pressed on the sign.
    which: usize,
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    talked: bool,
    started: bool,
    /// The frame the view opened and closed on (this exhibit).
    opened: Option<u32>,
    closed: Option<u32>,
    said_open: bool,
    had_closeup: bool,
    shots_taken: u32,
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    done: bool,
}

impl ExhibitSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[exhibit-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

/// Plays the keys and checks (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<ExhibitSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    view: Res<super::exhibit::View>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space] {
        keys.release(k);
    }
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).cloned().unwrap_or_default().replace('\n', " ");
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut ExhibitSmoke, c: &mut Commands, name: String| {
        crate::flat_check::shoot(c, path.with_file_name(format!("{name}.png")));
        sm.shots.push(format!("{name}.png"));
        sm.shots_taken += 1;
    };
    if sm.frames > 20_000 {
        sm.check("finishes in time", false, format!("exhibit {} lines {:?}", sm.which, sm.lines));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    if !sm.started {
        if sm.t < 30 {
            return;
        }
        session.state.play = Some(Play::Story);
        sm.check("scripts and map scenes are on (a Story game)", p.field_scripts && p.actor_scenes, format!("{} {}", p.field_scripts, p.actor_scenes));
        sm.started = true;
        place(&mut s, sm.which);
        sm.t = 0;
        return;
    }
    // The people's and the room's models are brought in as the room is entered.
    if sm.t < 300 {
        return;
    }
    if !sm.talked {
        if sm.which == 0 {
            shot(sm, &mut c, "exhibit-0-before".into());
        }
        keys.press(KeyCode::Space);
        sm.talked = true;
        sm.t = 301;
        return;
    }
    let open = field.exhibit().is_some();
    if open && sm.opened.is_none() {
        sm.opened = Some(sm.t);
        sm.check(&format!("exhibit {}: the view opens while the script runs", sm.which), true, String::new());
    }
    if open {
        sm.had_closeup |= view.closeup.is_some();
        let since = sm.t - sm.opened.unwrap_or(sm.t);
        sm.said_open |= sm.lines.iter().any(|l| l.contains(SIGNS[sm.which].1));
        // The pictures: the first exhibit's view as its text writes, and with it written; the second's with it written.
        let pictures: &[u32] = if sm.which == 0 { &OPEN_SHOTS } else { &OPEN_SHOTS[1..] };
        if let Some(i) = pictures.iter().position(|f| since == *f) {
            let name = if sm.which == 0 { ["exhibit-1-open", "exhibit-2-text"][i] } else { "exhibit-4-second" };
            shot(sm, &mut c, name.into());
        }
        // Hold the keys until the last picture of this exhibit is taken, so the text stays up.
        if since < *pictures.last().unwrap() + 20 {
            return;
        }
        if sm.t % 20 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if sm.opened.is_some() && sm.closed.is_none() {
        sm.closed = Some(sm.t);
        sm.check(&format!("exhibit {}: the view closes at FireRed's command and the camera is the world's again", sm.which), view.closeup.is_none(), format!("{:?}", view.closeup));
        sm.check(&format!("exhibit {}: FireRed's line is said under it, and the close view was framed", sm.which), sm.said_open && sm.had_closeup, format!("said {} closeup {} {:?}", sm.said_open, sm.had_closeup, sm.lines));
    }
    let after = sm.t - sm.closed.unwrap_or(sm.t);
    if sm.closed.is_none() {
        // Before the view: A reads the sign, the next line goes on with A.
        if sm.t % 20 == 0 {
            keys.press(KeyCode::Space);
        }
        return;
    }
    if after == 70 {
        shot(sm, &mut c, if sm.which == 0 { "exhibit-3-closed" } else { "exhibit-5-closed" }.into());
    }
    if after > 90 {
        if sm.which == 0 {
            sm.which = 1;
            sm.t = 0;
            sm.talked = false;
            sm.opened = None;
            sm.closed = None;
            sm.said_open = false;
            sm.had_closeup = false;
            sm.lines.clear();
            place(&mut s, 1);
        } else {
            finish(sm, &path, &session, &mut exit);
        }
    }
}

/// Stands the player where the exhibit's sign is read from, facing it.
fn place(s: &mut Simulation, which: usize) {
    let map = s.world.map("pewter_museum");
    let sign = map.signs.iter().find(|x| x.script == SIGNS[which].0).expect("the exhibit's sign").at;
    let spot = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
        .into_iter()
        .map(|d| (Cell(sign.0 + d.0, sign.1 + d.1), Cell(-d.0, -d.1)))
        .find(|(c, face)| {
            let mut probe = firered_native_prototype::Game::new(&s.world, "pewter_museum");
            (probe.position, probe.facing, probe.field_scripts) = (*c, *face, true);
            probe.interact(&s.world);
            map.walkable(*c) && probe.pending_script.as_ref().is_some_and(|x| x.0 == SIGNS[which].0)
        })
        .expect("a cell to read it from");
    s.place("pewter_museum", spot.0, Some(spot.1));
}

fn finish(sm: &mut ExhibitSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 7 && sm.shots_taken == 6;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("exhibit smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.done = true;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
