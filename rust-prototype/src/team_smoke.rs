//! `--team-smoke` (BL-2861 T7, decision D-40; the POKéMON screen, BL-2978 L3), hidden and silent: the
//! POKéMON screen end to end at 1280x720. Opens it with T for a one-Pokemon team, then for a six-Pokemon team with the lead fainted
//! (greyed, and the next one goes first) and one more in the PC; picks slot 1 up and swaps it with slot 3; picks a slot up and puts it back with
//! B; holds Down and checks that only the cursor moved, not the player; checks that it does not open
//! during text; closes it with Esc (which, reaching the field, would close the game) and takes a step.
//! Checks every text box line fits without wrapping. Then opens the start menu (BL-2977), checks each
//! card's picture, opens POKeMON from it, closes it (the menu comes back) and closes the menu with B.
//! With --no-models (as without Let's Go files) or --hide-model caterpie (one kind missing among five
//! with models), the cards show FireRed's battle picture or the letter disc instead (D-71).
//! From the start menu's POKéMON it also opens the actions, the three Summary pages and the name entry,
//! renames a Pokémon with the controller's keys, and checks no text on the screen is wider than its box.
//! Then the BAG (BL-2979): tosses two POTIONs through FireRed's questions, turns the pockets, says Oak's
//! line for an item used where it can't be, and goes back to the menu.
//! Pictures: bag-items, bag-toss-count, bag-toss-confirm, bag-balls, bag-use, team-one, team-six, team-menu, team-menu-pokemon, team-actions, team-summary-info,
//! team-summary-skills, team-summary-moves and team-nickname (.png, with -no-models or -one-missing
//! added in those runs) next to the exe; the result to team-smoke-result.json; exit 1 on failure.
use super::ui_parts::Portrait;
use super::{Hud, Simulation, bag_draw, bag_screen, battle_screen, evolution_screen, models, option_screen, persistence, pokedex_screen, pokemon_screen, portraits, start_menu, team_screen, trainer_card};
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
    /// The extract count (`GpuUploads::extracts`) of the frame a key was pressed in or a change made: the next step runs once the game
    /// has taken it in and shown it (see the runner in `drive`). None: the step runs this frame.
    since: Option<u64>,
    /// A key pressed once the stills asked for are taken (a still is of the frame before the key, never of what the key does).
    then_press: Option<KeyCode>,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    /// The step as last seen by `drive` and the frame it began at: the hang guard says how long the run has stood at its step (`step_frames`
    /// is a step's own counter, and steps 150 and 161 keep a move id in it).
    step_seen: u32,
    step_began: u32,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    order_before: Vec<u16>,
    position: Option<(Cell, [f32; 2])>,
    step_frames: u32,
    /// The AREA tab's pictures (steps 2000 to 2002): a picture's name and the kind it is of, and which one is next.
    area_targets: Vec<(&'static str, u16)>,
    area_next: usize,
    /// Where the last key of steps 2000 and 2001 must lead: the tab, and the cursor (FireRed's rule for each key).
    area_expect: Option<(usize, usize)>,
    /// The Down hold of step 12 (BL-3111): the cursor as last seen, and how many times the game moved it.
    cursor_seen: usize,
    cursor_moves: u32,
    /// The game's own repeat of the held Down has come (`MenuRepeat::repeated`, its frame at menu_repeat::REPEAT_AFTER of holding).
    repeat_fired: bool,
    done: bool,
    /// Kinds run without their model (--no-models: all of them; --hide-model a,b: those).
    no_models: bool,
    hidden: Vec<String>,
    /// Step 30 to 34's save file: made ONCE and kept here (a TestPath dropped at the end of its step deleted the file before SAVE asked, and a second
    /// test_run_id() named another file for step 34 to read: BUG-853b795e).
    save_path: Option<PathBuf>,
    /// Added to every picture's name in those runs.
    suffix: String,
    /// `--evolution-strip`: after the evolution check, the evolution scene's pictures, step by step, for a few kinds and a stop.
    strip: bool,
    strip_case: usize,
    strip_shot: usize,
    /// The team slot the trade's ABRA stands in.
    trade_slot: usize,
    /// The old man's lesson through its own script (every run but one with `--no-old-man-lesson`): the state before it, the lines the battle showed, and
    /// the pictures taken (a bit each).
    lesson: bool,
    lesson_before: Option<firered_native_prototype::core::State>,
    lesson_lines: Vec<String>,
    lesson_stills: u32,
    lesson_battle: bool,
    /// The A-press proof: the people to try (map, the cell to stand on, the way to face, their script) and where it stands.
    a_cases: Vec<(String, firered_native_prototype::Cell, firered_native_prototype::Cell, String)>,
    a_try: usize,
    /// The boxes' ITEM GIVE: the item under the BAG's cursor and how many the BAG had.
    box_item: Option<(u16, u16)>,
    /// What the boxes showed (and whether they and the BAG were open) when the ITEM walk's last key was pressed (`box_key`).
    box_shown: Option<(super::boxes_screen::Shown, bool, bool)>,
}

/// The ITEM walk's key: pressed now, and the walk goes on at `next` once the boxes have drawn what it did (`box_key_read`).
fn box_key(sm: &mut TeamSmoke, keys: &mut ButtonInput<KeyCode>, key: KeyCode, boxes: &super::boxes_screen::BoxesScreen, bag: &bag_screen::BagScreen, next: u32, pressed_at: u64) {
    keys.press(key);
    sm.box_shown = Some((boxes.shown.clone(), boxes.open, bag.open));
    sm.step = next;
    // The next step also waits for the frame the key was read in to be settled, as every other key of the run does (see `drive`).
    sm.since = Some(pressed_at);
}

/// Whether the boxes (or the BAG over them) show something else than when the walk's last key was pressed: the key has been read and drawn.
fn box_key_read(sm: &TeamSmoke, boxes: &super::boxes_screen::BoxesScreen, bag: &bag_screen::BagScreen) -> bool {
    sm.box_shown.as_ref() != Some(&(boxes.shown.clone(), boxes.open, bag.open))
}

/// How many of `id` the ITEMS pocket holds: none left is 0 (the last one given).
fn bag_count(session: &persistence::Session, id: u16) -> u16 {
    bag_screen::items(session, 0).iter().filter(|(i, _)| *i == id).map(|(_, n)| *n).sum()
}

impl TeamSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let no_models = args.iter().any(|a| a == "--no-models");
        let hidden: Vec<String> = args.iter().position(|a| a == "--hide-model").and_then(|i| args.get(i + 1)).map(|l| l.split(',').map(String::from).collect()).unwrap_or_default();
        let suffix = if no_models { "-no-models" } else if hidden.is_empty() { "" } else { "-one-missing" }.to_string();
        let strip = args.iter().any(|a| a == "--evolution-strip");
        let lesson = !args.iter().any(|a| a == "--no-old-man-lesson");
        Self { result: enabled.then_some(result), no_models, hidden, suffix, strip, lesson, ..default() }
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

/// The evolution scene's pictures (--evolution-strip): the kind, what it evolves into, its level, whether the case is stopped.
const STRIP: [(&str, &str, usize, bool); 3] = [("SPECIES_WEEDLE", "KAKUNA", 7, false), ("SPECIES_CHARMANDER", "CHARMELEON", 16, false), ("SPECIES_WEEDLE", "KAKUNA", 7, true)];

/// The moments of an in-game trade the stills are taken at (seconds into its scene), then one more when "Take good care" waits for A:
/// the first line, the ball let go, the flash before the cable, the Pokemon pictures crossing, the other ball bouncing, the new one's line.
const TRADE_STILLS: [f32; 6] = [1.5, 2.9, 7.0, 11.7, 20.4, 21.7];
/// What the line of each of the seven stills says (FireRed's, evolution_screen::trade_line); empty where the cable part clears the window.
const TRADE_LINES: [&str; 7] = ["will be
sent to REYLEY.", "Bye-bye,", "", "", "", "REYLEY sent over MIMIEN.", "Take good care of MIMIEN!"];
/// With Let's Go's trade scene (the player's files): the first line, "Bye-bye", the scene's opening on the stage, the ball's change taking the
/// Pokemon in, the ball leaving, the pipes, the other ball landing, its opening, the new one's line; then "Take good care".
const LETS_STILLS: [f32; 13] = [1.5, 2.45, 4.0, 5.75, 7.6, 9.0, 10.5, 11.25, 12.0, 13.2, 14.9, 17.1, 18.1];
const LETS_LINES: [&str; 14] = ["will be
sent to REYLEY.", "Bye-bye,", "", "", "", "", "", "", "", "", "", "", "REYLEY sent over MIMIEN.", "Take good care of MIMIEN!"];

/// The stills of a trade by how it is shown: (the times, the lines).
fn trade_stills(m: super::trade_cable::Mode) -> (&'static [f32], &'static [&'static str]) {
    match m {
        super::trade_cable::Mode::Fire => (&TRADE_STILLS, &TRADE_LINES),
        super::trade_cable::Mode::Lets => (&LETS_STILLS, &LETS_LINES),
    }
}

/// The places two states differ (up to ten), by their JSON paths.
fn json_diff(path: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
    if out.len() >= 10 || a == b {
        return;
    }
    match (a, b) {
        (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
            for (k, v) in x {
                json_diff(&format!("{path}.{k}"), v, y.get(k).unwrap_or(&serde_json::Value::Null), out);
            }
            for k in y.keys().filter(|k| !x.contains_key(*k)) {
                out.push(format!("{path}.{k} (added)"));
            }
        }
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) if x.len() == y.len() => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                json_diff(&format!("{path}[{i}]"), v, w, out);
            }
        }
        _ => out.push(format!("{path}: {} -> {}", a.to_string().chars().take(40).collect::<String>(), b.to_string().chars().take(40).collect::<String>())),
    }
}

/// Whether `want` is among `heard`, in that order (other sounds may come between).
fn in_order<T: PartialEq>(heard: &[T], want: &[T]) -> bool {
    let mut at = 0;
    want.iter().all(|w| heard[at..].iter().position(|h| h == w).map(|i| at += i + 1).is_some())
}

/// Which picture of the case is due (a letter) once the scene is where it should be: the steps of the table by their seconds
/// (a start, b charge, c white, d ball, e burst, f reveal, g the line that waits); a stopped case has the white before the tap,
/// the old kind growing back, and its line.
fn strip_due(stop: bool, shot: usize, phase: evolution_screen::Phase) -> Option<&'static str> {
    use evolution_screen::Phase;
    use evolution_screen::{BALL_AT, BURST_AT, CHARGE_AT, REVEAL_AT, WHITE_AT};
    // BL-3262: by the table's steps (FireRed's own frame counts), not by seconds written here.
    let at: [(f32, &str); 6] = [(0.8, "a"), (CHARGE_AT + 1.7, "b"), (WHITE_AT + 0.9, "c"), (BALL_AT + 1.5, "d"), (BURST_AT + 0.1, "e"), (REVEAL_AT + 1.0, "f")];
    match (stop, shot, phase) {
        (false, 0..=5, Phase::Hold(t)) if t >= at[shot].0 => Some(at[shot].1),
        (false, 6, Phase::Done) => Some("g"),
        (true, 0, Phase::Hold(t)) if t >= WHITE_AT + 0.9 => Some("a"),
        (true, 1, Phase::Stopping(_, s)) if s >= 0.3 => Some("b"),
        (true, 2, Phase::Stopped) => Some("c"),
        _ => None,
    }
}

/// One frame of step 12: a cursor that differs from the one last seen is one move (the screen takes one press a
/// frame, team_screen.rs).
fn track_cursor(seen: &mut usize, moves: &mut u32, cursor: usize) {
    if cursor != *seen {
        *moves += 1;
        *seen = cursor;
    }
}

/// Step 12 holds Down until the game's own repeat of it has come (`MenuRepeat::repeated`, at menu_repeat::REPEAT_AFTER of holding on the
/// game clock), or the game no longer holds Down as a list key (then no repeat will ever come). The hold is as long as the game's own repeat
/// takes, never a count of frames; through all of it the world would move the player if it did not stand still.
fn hold_is_over(repeat_fired: bool, game_holds_down: bool) -> bool {
    repeat_fired || !game_holds_down
}

/// Step 12's verdict: the player did not move, and the game moved the cursor for the press and repeated it while Down was held.
fn held_down_passes(still: bool, cursor_moves: u32) -> bool {
    still && cursor_moves >= 2
}

/// Lines drawn in the text box against lines written: more drawn means a line wrapped.
fn wrapped(text: &str, layout: &TextLayoutInfo) -> (usize, usize) {
    let written = text.lines().count();
    let drawn = layout.glyphs.iter().map(|g| g.line_index + 1).max().unwrap_or(0);
    (written, drawn)
}

/// While the smoke waits (after a key, for the game to settle, for a still to be taken) the evolution and trade scene stands still
/// (`evolution_screen::ClockHeld`): a scene step looks at every frame it does not wait on, so its stills are of the moments their times name,
/// however long the PC takes to draw (the 0.18.x trade stills read the next line under load). PreUpdate, after `drive`, which sets the wait.
pub(super) fn hold_scene(sm: Res<TeamSmoke>, stills: Query<(), With<crate::flat_check::PendingShot>>, mut held: ResMut<super::evolution_screen::ClockHeld>) {
    held.0 = sm.result.is_some() && !sm.done && (sm.since.is_some() || !stills.is_empty());
}

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<TeamSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut team: ResMut<team_screen::Team>,
    (hud, screen, texts, nodes, children): (
        Query<(&Text, &TextLayoutInfo), With<Hud>>,
        Res<pokemon_screen::PokemonScreen>,
        Query<(&TextLayoutInfo, &ChildOf)>,
        Query<&ComputedNode>,
        Query<&Children>,
    ),
    window: Query<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
    (menu, pictures, bag, bag_shown, card, dex, live): (Res<start_menu::StartMenu>, Res<portraits::Portraits>, Res<bag_screen::BagScreen>, Res<bag_draw::BagDraw>, Res<trainer_card::TrainerCard>, Res<pokedex_screen::PokedexScreen>, Res<super::dex_model::DexModel>),
    (option, mut prefs, field_hud, chart_boxes, help_boxes): (Res<option_screen::OptionScreen>, ResMut<super::Preferences>, Res<super::field_hud::FieldHud>, Query<(&ComputedNode, &bevy::ui::UiGlobalTransform), With<pokemon_screen::EvChartBox>>, Query<(&ComputedNode, &bevy::ui::UiGlobalTransform), With<super::ui_parts::HelpBox>>),
    (mut fight, mut evo, mut boxes, sound, kept): (ResMut<battle_screen::Screen>, ResMut<evolution_screen::Evolution>, ResMut<super::boxes_screen::BoxesScreen>, Res<super::sound_device::SoundPlayer>, Res<portraits::BoxPortraits>),
    (mut field, director): (ResMut<super::field_screen::Field>, Res<super::battle_director::Director>),
    (residency, server, uploads, stills, never, repeat, waiting): (
        Res<models::SceneResidency>,
        Res<AssetServer>,
        Res<super::gpu_uploads::GpuUploads>,
        Query<(), With<crate::flat_check::PendingShot>>,
        Res<super::gpu_uploads::NeverDrawn>,
        Res<super::menu_repeat::MenuRepeat>,
        Res<super::gpu_uploads::StillLoading>,
    ),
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
    if sm.step != sm.step_seen {
        sm.step_seen = sm.step;
        sm.step_began = sm.frames;
    }
    for k in [KeyCode::Digit1, KeyCode::KeyT, KeyCode::Space, KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Enter, KeyCode::Backspace, KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::ArrowUp, KeyCode::KeyE, KeyCode::KeyQ, KeyCode::Tab, KeyCode::F1, KeyCode::KeyX, team_screen::SELECT_KEY, team_screen::NICKNAME_KEY] {
        keys.release(k);
    }
    // Down is held on purpose in three steps (12, 15, 98); a tap everywhere else. Not in the list above: released there every frame, the
    // game's own repeat (MenuRepeat) never came and step 12's hold moved the cursor once (Opus read 12-09).
    if !matches!(sm.step, 12 | 15 | 98) {
        keys.release(KeyCode::ArrowDown);
    }
    // A step after a key or a change runs once the game has taken it in and shown it: the render side's report of the frame the key was
    // read in (a key pressed here, in PreUpdate, is read by this frame's Update) says every mesh shown was drawn with its pipeline and every
    // material and picture is on the GPU, nothing shown is still loading (GpuUploads::settled_since), every still asked for has been taken,
    // and no HP bar of the POKeMON screen is still rising (FireRed's own frames). No count of frames.
    // Something shown can never be drawn (a picture, a mesh or a pipeline that failed): no wait would ever end, so the run stops here and
    // names it.
    if uploads.failed > 0 && sm.step != 99 {
        sm.check("nothing shown failed to load or to draw", false, never.0.join("; "));
        sm.step = 99;
        sm.since = None;
        sm.then_press = None;
    }
    // The run-wide hang guard is read before the wait: a wait that never ends is what it stops (12-08: a run sat 68 minutes at step 1's
    // wait, whose early return came before the guard, so the guard never ran).
    let limit = if sm.strip || sm.lesson { 60_000 } else { 20_000 };
    let hung = sm.frames > limit;
    if !hung {
        if let Some(since) = sm.since {
            if !uploads.settled_since(since) || !stills.is_empty() || screen.hp_rising() || (team.open && screen.hp_behind(&session.state.party.iter().map(|m| (m.species, m.hp)).collect::<Vec<_>>())) {
                return;
            }
            sm.since = None;
        }
        if let Some(k) = sm.then_press.take() {
            keys.press(k);
            sm.since = Some(uploads.extracts);
            return;
        }
    }
    let pressed_at = uploads.extracts;
    // The text box as drawn (the field prompt), and what the POKéMON screen shows.
    let (text, layout) = hud.single().map(|(t, l)| (t.0.clone(), l.clone())).unwrap_or_default();
    let shown = screen.shown.clone();
    let names: Vec<String> = shown.cards.iter().map(|c| c.0.clone()).collect();
    let greyed: Vec<String> = shown.cards.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
    let first: Vec<String> = shown.cards.iter().filter(|c| c.2).map(|c| c.0.clone()).collect();
    // Every text on the screen fits its box (design BL-2961 test 3): its laid-out width against its parent's.
    let overflow = |root: Option<Entity>| -> Vec<String> {
        let mut out = Vec::new();
        let Some(root) = root else { return out };
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if let Ok((info, parent)) = texts.get(e) {
                if let Ok(node) = nodes.get(parent.parent()) {
                    if info.size.x > node.size().x + 1. {
                        out.push(format!("{:.0} > {:.0}", info.size.x, node.size().x));
                    }
                }
            }
            if let Ok(c) = children.get(e) {
                stack.extend(c.iter());
            }
        }
        out
    };
    // Nothing covers the SKILLS page's chart: the text box's top edge is below the chart box's bottom (physical pixels), or there is no text box.
    let chart_clear = || -> (bool, String) {
        let Some(chart) = chart_boxes.iter().next() else { return (false, "no chart".into()) };
        let bottom = chart.1.translation.y + chart.0.size().y / 2.;
        let tops: Vec<f32> = help_boxes.iter().map(|(n, t)| t.translation.y - n.size().y / 2.).collect();
        (tops.iter().all(|top| *top >= bottom), format!("chart bottom {bottom:.0}, text boxes' tops {tops:?}"))
    };
    let species = |session: &persistence::Session| session.state.party.iter().map(|m| m.species).collect::<Vec<_>>();
    let finish = hung || sm.step == 99;
    if finish && sm.step == 99 {
        sm.check("no model of the team's or the boxes' pictures drew nothing in a frame drawn whole, over the whole run", pictures.errors.is_empty() && kept.errors().is_empty(), format!("{:?} {:?}", pictures.errors, kept.errors()));
    }
    if finish {
        if sm.frames > limit {
            let (step, in_step) = (sm.step, sm.frames - sm.step_began);
            sm.check(
                "finishes in time",
                false,
                format!(
                    "hang guard ({limit} frames: a wait on something still in progress that never ended; what can never be drawn stops the run earlier, by name): stuck at step {step} for {in_step} frames: settling since extract {:?} ({:?}; still loading: {:?}), stills waiting {}, script {:?}, waiting on {}, line {:?}, locked {}, pending {:?}, team open {} {:?}, trade scene {}, error {:?}, field scripts {}, stills {}",
                    sm.since,
                    *uploads,
                    waiting.0,
                    stills.iter().count(),
                    field.script_label,
                    field.waiting_on(),
                    s.game.dialogue.as_ref().map(|d| d.1.clone()),
                    s.game.script_locked,
                    s.game.pending_script,
                    team.open,
                    team.mode,
                    evo.run.is_some(),
                    session.error,
                    prefs.field_scripts,
                    sm.strip_shot
                ),
            );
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
        crate::flat_check::shoot_screen(c, path.with_file_name(&name));
        sm.shots.push(name);
    };
    let fits = |sm: &mut TeamSmoke, what: &str, text: &str, layout: &TextLayoutInfo| {
        let (written, drawn) = wrapped(text, layout);
        sm.check(&format!("{what}: every line fits"), written > 0 && drawn == written, format!("{written} lines written, {drawn} drawn"));
    };
    match sm.step {
        // Pick the starter, go to Route 1.
        0 => {
            // The quick start's choice is pressed for until the starter is in the party: slice_start::update takes the key the
            // first frame it asks for it (no dialogue, no menu, no battle), so a press before then is no press at all.
            if session.state.party.is_empty() {
                keys.press(KeyCode::Digit1);
                return;
            }
            s.place("route1", Cell(10, 6), None);
            sm.step = 1;
            // The route's scenery is waited for at step 1 by its own signal (the residency says the drawn map's scenes are in).
            sm.since = Some(pressed_at);
        }
        // The field prompt names T; open the screen with one Pokemon.
        1 => {
            if prefs.letsgo_scenery && !s.world.map(&s.game.map).indoor {
                // A scene whose file, or a file it needs, failed to load never loads: the run stops and names it.
                let failed = residency.failed(&|h| matches!(server.recursive_dependency_load_state(h), bevy::asset::RecursiveDependencyLoadState::Failed(_)));
                if !failed.is_empty() {
                    sm.check("the route's scenery loads", false, format!("{failed:?}"));
                    sm.step = 99;
                    return;
                }
                if residency.pending(&s.game.map, &|h| server.is_loaded_with_dependencies(h)) > 0 {
                    return;
                }
            }
            // The field (D-102): the place chip and the prompt bar, no text box while nothing is to read.
            let fh = &field_hud.shown;
            let ok = fh.visible && fh.prompts.iter().any(|x| x.0 == "T" && x.1 == "TEAM") && !fh.place.is_empty() && text.is_empty();
            sm.check("the field shows its place and a prompt bar naming T: TEAM, and no text box", ok, format!("{fh:?}; box text {text:?}"));
            let wide = overflow(field_hud.root);
            sm.check("the field's chip and bar: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "field-at-rest");
            sm.step = 200;
            sm.since = Some(pressed_at);
        }
        // F1 hides the chip and the bar together (D-102); F1 again shows them.
        200 => {
            keys.press(KeyCode::F1);
            sm.step = 201;
            sm.since = Some(pressed_at);
        }
        201 => {
            sm.check("F1 hides the field's chip and bar", !field_hud.shown.visible && field_hud.root.is_none(), format!("{:?}", field_hud.shown));
            shot(sm, &mut c, "field-hidden");
            sm.step = 202;
            sm.since = Some(pressed_at);
        }
        202 => {
            keys.press(KeyCode::F1);
            sm.step = 203;
            sm.since = Some(pressed_at);
        }
        203 => {
            sm.check("F1 again shows them", field_hud.shown.visible && field_hud.root.is_some(), format!("{:?}", field_hud.shown));
            keys.press(KeyCode::KeyT);
            sm.step = 2;
            sm.since = Some(pressed_at);
        }
        2 => {
            sm.check("opens with T", team.open, format!("open = {}", team.open));
            sm.check(
                "one-Pokemon team: one card",
                shown.cards.len() == 1,
                format!("{:?}", shown.cards),
            );
            shot(sm, &mut c, "team-one");
            sm.step = 3;
            sm.since = Some(pressed_at);
        }
        3 => {
            keys.press(KeyCode::KeyT);
            sm.step = 4;
            sm.since = Some(pressed_at);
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
            sm.since = Some(pressed_at);
        }
        5 => {
            // The pictures of the new team are drawn first (the cards show a letter until they are): the pictures below show models.
            if !pictures.settled() {
                return;
            }
            sm.check(
                "six-Pokemon team: six cards, the nickname",
                team.open && shown.cards.len() == 6 && names.iter().any(|n| n == "SKY"),
                format!("{names:?}"),
            );
            let wide = overflow(screen.root);
            sm.check("six-Pokemon team: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            sm.check("the fainted Pokemon, and only it, is greyed", greyed == ["BULBASAUR"], format!("{greyed:?}"));
            sm.check("a fainted slot 1: the first healthy one goes first", first == ["SKY"], format!("{first:?}"));
            shot(sm, &mut c, "team-six");
            sm.position = Some((s.game.position, s.free.position));
            sm.step = 50;
            sm.since = Some(pressed_at);
        }
        // A on slot 1 opens its actions (SUMMARY first); B back to the cards; SELECT (N) picks it up (after the picture, so it shows the team as it opens).
        50 => {
            keys.press(KeyCode::Space);
            sm.step = 36;
            sm.since = Some(pressed_at);
        }
        36 => {
            sm.check("A on a card focuses SUMMARY, it does not pick up", team.mode == team_screen::Mode::Actions(0) && team.picked.is_none(), format!("{:?}, picked {:?}", team.mode, team.picked));
            keys.press(KeyCode::ShiftLeft);
            sm.step = 37;
            sm.since = Some(pressed_at);
        }
        37 => {
            keys.release(KeyCode::ShiftLeft);
            sm.check("B on the row of choices goes back to the cards", team.mode == team_screen::Mode::List, format!("{:?}", team.mode));
            keys.press(team_screen::SELECT_KEY);
            sm.step = 6;
            sm.since = Some(pressed_at);
        }
        6 | 7 => {
            keys.press(KeyCode::ArrowDown);
            sm.step += 1;
            sm.since = Some(pressed_at);
        }
        // Released between presses.
        8 => {
            keys.release(KeyCode::ArrowDown);
            sm.check("SELECT picks slot 1 up", team.picked == Some(0) && team.cursor == 2, format!("picked {:?}, cursor {}", team.picked, team.cursor));
            // The picture of the screen mid-move: the picked card in its own halo, the selector ring on slot 3.
            shot(sm, &mut c, "team-move");
            sm.step = 54;
            sm.since = Some(pressed_at);
        }
        // The picture is taken before this A moves the card.
        54 => {
            keys.press(KeyCode::Space);
            sm.step = 9;
            sm.since = Some(pressed_at);
        }
        // A on slot 3 swaps the two.
        9 => {
            let now = species(&session);
            let b = &sm.order_before;
            let swapped = now.len() == 6 && b.len() == 6 && now[0] == b[2] && now[2] == b[0] && now[1..2] == b[1..2] && now[3..] == b[3..];
            sm.check("A on slot 3 swaps slots 1 and 3", swapped && team.picked.is_none(), format!("before {b:?}, after {now:?}"));
            sm.check("the healthy new slot 1 goes first", first == ["RATTATA"], format!("{first:?}"));
            keys.press(KeyCode::Space);
            sm.step = 10;
            sm.since = Some(pressed_at);
        }
        // B with a slot picked up puts it back; the screen stays open.
        10 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 11;
            sm.since = Some(pressed_at);
        }
        11 => {
            sm.check("B puts a picked-up slot back", team.open && team.picked.is_none(), format!("open {}, picked {:?}", team.open, team.picked));
            // Hold Down (BL-3111) until the game repeats it (hold_is_over): through all of it the world would move the
            // player if it did not stand still. The cursor's moves are counted frame by frame as the game makes
            // them, so a repeat that wraps the cursor past the last slot is read right; a final cursor position cannot.
            keys.press(KeyCode::ArrowDown);
            sm.cursor_seen = team.cursor;
            sm.cursor_moves = 0;
            sm.repeat_fired = false;
            sm.step_frames = 0;
            sm.step = 12;
        }
        12 => {
            sm.step_frames += 1;
            track_cursor(&mut sm.cursor_seen, &mut sm.cursor_moves, team.cursor);
            // Held until the game's first repeat of Down has come (its frame is the one before this look: the repeat runs in Update), or
            // the game no longer holds Down as a list key; then the cursor's moves decide.
            sm.repeat_fired |= repeat.repeated;
            if !hold_is_over(sm.repeat_fired, repeat.holds(KeyCode::ArrowDown)) {
                return;
            }
            keys.release(KeyCode::ArrowDown);
            let still = sm.position.is_some_and(|(cell, free)| cell == s.game.position && free == s.free.position);
            let (moves, frames) = (sm.cursor_moves, sm.step_frames);
            sm.check(
                "the world stands still: Down moved the cursor, not the player",
                held_down_passes(still, moves),
                format!("cursor moved {moves} times in {frames} frames (now {}), the game's repeat came {}, player {:?}", team.cursor, sm.repeat_fired, s.game.position),
            );
            // Esc closes; reaching the field it would close the game.
            keys.press(KeyCode::Escape);
            sm.step = 13;
            sm.since = Some(pressed_at);
        }
        13 => {
            sm.check("Esc closes", !team.open, format!("open = {}", team.open));
            // Not during text.
            // No speaker, as the field's own system lines have none (the SIGN tag on the prize line was this fixture's, not the game's).
            s.game.dialogue = Some((String::new(), vec!["You got \u{e000}3,608\nfor winning!".into()], 0));
            keys.press(KeyCode::KeyT);
            sm.step = 14;
            sm.since = Some(pressed_at);
        }
        14 => {
            // The picture is of the whole line: the box prints it a letter at a time (the first still of 12-10 06:22 caught "You"), so the step
            // waits for the box's own text to hold the line's last words (the hang guard above ends a wait that never comes).
            if !text.contains("for winning!") {
                return;
            }
            sm.check("does not open during text", !team.open, format!("open = {}", team.open));
            // BL-3245: FireRed's money character in a running line of the field's box is drawn as the Poke Dollar.
            shot(sm, &mut c, "money-field-box");
            sm.step = 141;
            sm.since = Some(pressed_at);
        }
        141 => {
            s.game.dialogue = None;
            sm.position = Some((s.game.position, s.free.position));
            sm.step_frames = 0;
            sm.step = 15;
            sm.since = Some(pressed_at);
        }
        // A step afterwards.
        15 => {
            keys.press(KeyCode::ArrowDown);
            sm.step_frames += 1;
            let moved = sm.position.is_some_and(|(cell, _)| cell != s.game.position);
            if moved {
                keys.release(KeyCode::ArrowDown);
                sm.check("the player can walk after it closes", moved, format!("{} frames, at {:?}", sm.step_frames, s.game.position));
                sm.step = 16;
                sm.since = Some(pressed_at);
            }
        }
        // The start menu (BL-2977): Enter opens it; the cards' pictures, once the models are drawn.
        16 => {
            // The step just taken must be over: the menu does not open while the player is moving, and a
            // wait of a few frames is not always long enough (seen 2026-11-29: Enter came mid-step).
            if s.game.busy() {
                return;
            }
            keys.press(KeyCode::Enter);
            sm.step = 17;
            sm.since = Some(pressed_at);
        }
        17 => {
            if !pictures.settled() {
                return;
            }
            sm.check("Enter opens the start menu", menu.open, format!("open = {}", menu.open));
            let kinds: Vec<String> = session.state.party.iter().map(|m| models::pokemon_key(&session.data, m)).collect();
            let shown: Vec<String> = kinds
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    // What the main menu's row i SHOWS (the party was swapped on the team screen: the set's slots are still in the old order), held
                    // against the kind of the member the row names: a model picture must be that kind's own.
                    let shown_pic = start_menu::card_portrait(&pictures, &server, &session.data, &session.state.party[i], i);
                    let got = match &shown_pic {
                        Portrait::Model(h) if pictures.kept_of(k) != Some(Portrait::Model(h.clone())) => "another kind's model",
                        Portrait::Model(_) => "model",
                        Portrait::Battle(_) => "battle picture",
                        Portrait::Letter(_) => "letter",
                        Portrait::Item(_) => "item",
                        Portrait::Icon(_) => "party icon",
                    };
                    format!("{k}: {got} (expected {})", sm.expected(k))
                })
                .collect();
            let right = kinds.iter().enumerate().all(|(i, k)| shown[i].starts_with(&format!("{k}: {} ", sm.expected(k))));
            sm.check("each card shows its model, else its battle picture, else its letter", right && kinds.len() == 6, shown.join("; "));
            sm.check("no team model drew nothing in a frame drawn whole, and none has a pipeline that cannot be made", pictures.errors.is_empty(), format!("{:?}", pictures.errors));
            shot(sm, &mut c, "team-menu");
            sm.step = 18;
            sm.since = Some(pressed_at);
        }
        // The menu opens on POKeDEX (the quick start gives the Pokédex, BL-2981): open it first.
        18 if menu.current(true, true) == Some(start_menu::Entry::Pokedex) => {
            keys.press(KeyCode::Space);
            sm.step = 90;
            sm.since = Some(pressed_at);
        }
        90 => {
            let d = &dex.shown;
            let ok = dex.open && !menu.open && d.rows.len() == pokedex_screen::ROWS && d.rows[0].0 == 1 && d.owned >= 1 && d.seen >= d.owned
                && d.rows.iter().any(|r| r.2) && d.rows.iter().any(|r| r.1 == "-----");
            sm.check("POKeDEX opens: the Kanto list from No. 001, caught and unseen rows, SEEN and OWN", ok, format!("open {}, {d:?}", dex.open));
            let caught_panel = d.panel.len() == 5 && d.panel[1].ends_with(" POKéMON") && d.panel[2].starts_with("HT ") && d.panel[3].starts_with("WT ") && !d.panel[4].is_empty();
            sm.check("the first kind (the starter, caught): category, height, weight and FireRed's entry", caught_panel, format!("{:?}", d.panel));
            let wide = overflow(dex.root);
            sm.check("the Pokédex: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            sm.step = 89;
            sm.step_frames = 0;
        }
        // The caught kind's live model in the disc (BL-3025 point 5), once it is framed.
        89 => {
            sm.step_frames += 1;
            // The model's own signals: framed, or its file failed to load (never a count of frames); no models in this run: nothing to wait for.
            if live.ready || live.failed || sm.no_models {
                let key = dex.model_key.clone().unwrap_or_default();
                sm.check("the Pokédex shows the caught kind's model, live", live.picture(&key).is_some() || sm.no_models, format!("key {key:?}, ready {}, failed {}", live.ready, live.failed));
                shot(sm, &mut c, "pokedex");
                sm.step = 91;
                sm.since = Some(pressed_at);
            }
        }
        91 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 92;
            sm.since = Some(pressed_at);
        }
        92 => {
            sm.check("Right jumps a page", dex.cursor == pokedex_screen::ROWS, format!("cursor {}", dex.cursor));
            keys.press(KeyCode::ArrowUp);
            sm.step = 93;
            sm.since = Some(pressed_at);
        }
        93 => {
            let unseen = dex.shown.panel == ["-----"];
            sm.check("an unseen kind shows -----", dex.cursor == pokedex_screen::ROWS - 1 && unseen, format!("cursor {}, {:?}", dex.cursor, dex.shown.panel));
            shot(sm, &mut c, "pokedex-unseen");
            sm.step = 98;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        // Down held on the Pokédex (BL-3025 point 8, menu_repeat.rs): one step, then it repeats.
        98 => {
            keys.press(KeyCode::ArrowDown);
            sm.step_frames += 1;
            let moved = dex.cursor.saturating_sub(pokedex_screen::ROWS - 1);
            if moved >= 6 {
                sm.check("Down held on the Pokédex repeats", moved >= 6, format!("moved {moved} in {} frames", sm.step_frames));
                sm.step = 94;
                sm.since = Some(pressed_at);
            }
        }
        // FOUND HERE (BL-2910): a kind met in battle on this map (as a wild battle records it; the
        // battle-flow smoke checks that part) is listed with its levels.
        94 => {
            let pidgey = session.data.ids["SPECIES_PIDGEY"];
            let map = s.game.map.clone();
            session.state.meet_here(&map, pidgey);
            keys.press(KeyCode::KeyE);
            sm.step = 96;
            sm.since = Some(pressed_at);
        }
        96 => {
            let rows = dex.shown.here.clone().unwrap_or_default();
            let ok = dex.tab == 1 && rows.len() == 1 && rows[0].0 == "PIDGEY" && rows[0].1.starts_with("Lv. ") && !dex.shown.place.is_empty();
            sm.check("RB opens FOUND HERE: only the kind met on this map, with its levels", ok, format!("tab {}, {} {:?}", dex.tab, dex.shown.place, dex.shown.here));
            let wide = overflow(dex.root);
            sm.check("FOUND HERE: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "pokedex-found-here");
            sm.step = 2000;
            sm.since = Some(pressed_at);
        }
        // The AREA tab (RB once more), as FireRed draws it (pokedex_screen.c DexScreen_DrawMonAreaPage): PIDGEY's Kanto markers, the roamer's own
        // page (the roamer shows on its kind's page), a kind found only on the islands that are unlocked, and AREA UNKNOWN.
        2000 => {
            let session = &mut *session;
            let (data, st) = (&session.data, &mut session.state);
            // A roamer runs only after the National POKeDEX (Oak's script gives it, then `special InitRoamer`), and its kind is listed
            // only then: the same order here.
            let national = st.enable_national_pokedex();
            let roamer = firered_native_prototype::roamer::init(data, st);
            sm.check("the National POKeDEX, then the roamer set loose (InitRoamer)", national.is_ok() && roamer.is_ok(), format!("{national:?} {roamer:?}"));
            // Islands One to Three (FLAG_WORLD_MAP_ONE/TWO/THREE_ISLAND): their windows are drawn, Four to Seven are not.
            for flag in &firered_native_prototype::pokedex_area::ISLAND_FLAGS[..3] {
                st.events.flag_set(*flag);
            }
            let starter = st.events.var_get(firered_native_prototype::starter::VAR_STARTER_MON);
            sm.check("VAR_STARTER_MON is read", starter.is_ok(), format!("{starter:?}"));
            let Ok(starter) = starter else {
                sm.step = 97;
                sm.since = Some(pressed_at);
                return;
            };
            let paired = firered_native_prototype::roamer::species_for_starter(starter);
            let id_of = |name: &str| data.ids.get(&format!("SPECIES_{name}")).copied();
            // PERSIAN: FireRed's tables have it on islands One to Three only (Kindle Road, Treasure Beach, Cape Brink, Bond Bridge).
            let named = [("area-pidgey", "PIDGEY"), ("area-roamer", paired), ("area-sevii", "PERSIAN"), ("area-unknown", "SNORLAX")];
            let targets: Vec<(&'static str, Option<u16>)> = named.iter().map(|(pic, kind)| (*pic, id_of(*kind))).collect();
            sm.check("the AREA stills have their kinds: PIDGEY, the roamer, PERSIAN (islands One to Three only) and SNORLAX (found nowhere)", targets.iter().all(|(_, id)| id.is_some()), format!("{targets:?}"));
            let targets: Vec<(&'static str, u16)> = targets.into_iter().filter_map(|(pic, id)| Some((pic, id?))).collect();
            for (pic, id) in &targets {
                let seen = st.pokedex.set_seen(*id, 1);
                sm.check(&format!("{pic}: its kind is set seen"), seen.is_ok(), format!("kind {id}: {seen:?}"));
            }
            sm.area_targets = targets;
            sm.area_next = 0;
            sm.step_frames = 0;
            // E from FOUND HERE: the AREA tab when the kind highlighted has been seen, else it is passed over for the list (pokedex_screen.c
            // 1621: a kind's page opens only once seen).
            let list = pokedex_screen::dex_list(data, st.national_pokedex_enabled());
            let seen = list.get(dex.cursor).is_some_and(|(_, k)| st.pokedex.seen(*k) || st.pokedex.caught(*k));
            sm.area_expect = Some((if seen { 2 } else { 0 }, dex.cursor));
            keys.press(KeyCode::KeyE);
            sm.step = 2001;
            sm.since = Some(pressed_at);
        }
        // To the next picture's kind as a player gets there: on the list, Up or Down one kind (a single step wraps), then E twice (FOUND HERE,
        // then AREA, the kind being seen); on the AREA tab, Up or Down to the next kind seen that way (DexScreen_TryScrollMonsVertical). After
        // each key the tab and the cursor must be where that rule puts them, else a named failure. A kind that is not on the list is a failed
        // check and its picture is not taken.
        2001 => {
            let list = pokedex_screen::dex_list(&session.data, session.state.national_pokedex_enabled());
            let Some((name, id)) = sm.area_targets.get(sm.area_next).copied() else {
                sm.step = 97;
                sm.since = Some(pressed_at);
                return;
            };
            let Some(at) = list.iter().position(|(_, k)| *k == id) else {
                sm.check(&format!("{name}'s kind is on the POKeDEX list"), false, format!("kind {id}"));
                sm.area_next += 1;
                return;
            };
            let seen = |i: usize| list.get(i).is_some_and(|(_, k)| session.state.pokedex.seen(*k) || session.state.pokedex.caught(*k));
            if let Some((tab, cursor)) = sm.area_expect.take()
                && (dex.tab, dex.cursor) != (tab, cursor)
            {
                sm.check(&format!("{name}: the key leads to tab {tab}, kind {cursor} (FireRed's rule)"), false, format!("tab {}, cursor {}", dex.tab, dex.cursor));
                sm.step = 97;
                sm.since = Some(pressed_at);
                return;
            }
            let len = list.len();
            match dex.tab {
                2 if dex.cursor == at => {
                    sm.step = 2002;
                }
                2 => {
                    let step: i32 = if at > dex.cursor { 1 } else { -1 };
                    let mut i = dex.cursor as i32 + step;
                    while i >= 0 && (i as usize) < len && !seen(i as usize) {
                        i += step;
                    }
                    keys.press(if step > 0 { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
                    sm.area_expect = Some((2, i as usize));
                    sm.since = Some(pressed_at);
                }
                0 if dex.cursor == at => {
                    keys.press(KeyCode::KeyE);
                    sm.area_expect = Some((1, at));
                    sm.since = Some(pressed_at);
                }
                0 => {
                    let forward = (at + len - dex.cursor % len) % len <= len / 2;
                    keys.press(if forward { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
                    sm.area_expect = Some((0, if forward { (dex.cursor + 1) % len } else { (dex.cursor + len - 1) % len }));
                    sm.since = Some(pressed_at);
                }
                _ => {
                    keys.press(KeyCode::KeyE);
                    sm.area_expect = Some((if seen(dex.cursor) { 2 } else { 0 }, dex.cursor));
                    sm.since = Some(pressed_at);
                }
            }
        }
        2002 => {
            // The page the screen drew (Shown::area_page), against the areas FireRed's tables give each kind (decomp wild_encounters.json, map
            // sections, sDexAreas; FireRed's tables, islands One to Three unlocked).
            use firered_native_prototype::pokedex_area as pa;
            let (name, id) = sm.area_targets[sm.area_next];
            // The picture waits for the screen's sign that this kind's AREA page is up (PokedexScreen::area_drawn), not for a number of frames.
            let number = pokedex_screen::dex_list(&session.data, session.state.national_pokedex_enabled()).iter().find(|(_, k)| *k == id).map(|(n, _)| *n);
            let Some((_, map_up)) = dex.area_drawn.filter(|(n, _)| Some(*n) == number) else { return };
            sm.check(&format!("{name}: the AREA page put up its map picture"), map_up, format!("{:?}", dex.shown.area_page));
            let want: Result<Vec<&str>, String> = match name {
                "area-pidgey" => Ok(vec![
                    "DEX_AREA_ROUTE_1", "DEX_AREA_ROUTE_2", "DEX_AREA_ROUTE_3", "DEX_AREA_ROUTE_5", "DEX_AREA_ROUTE_6", "DEX_AREA_ROUTE_7", "DEX_AREA_ROUTE_8",
                    "DEX_AREA_ROUTE_12", "DEX_AREA_ROUTE_13", "DEX_AREA_ROUTE_14", "DEX_AREA_ROUTE_15", "DEX_AREA_ROUTE_24", "DEX_AREA_ROUTE_25",
                    "DEX_AREA_BERRY_FOREST", "DEX_AREA_BOND_BRIDGE",
                ]),
                "area-sevii" => Ok(vec!["DEX_AREA_KINDLE_ROAD", "DEX_AREA_TREASURE_BEACH", "DEX_AREA_CAPE_BRINK", "DEX_AREA_BOND_BRIDGE"]),
                "area-unknown" => Ok(vec![]),
                // GetRoamerPokedexAreaMarkers: one marker, the Kanto area of the section the roamer is in now.
                _ => {
                    let kind = session.data.species_id_name(id);
                    let map = session.state.roamers.area_of(&kind).map(str::to_string);
                    let section = map.as_deref().and_then(|m| s.world.maps.iter().find(|w| w.id == m)).map(|w| w.region_section.clone());
                    match section.as_deref().and_then(|sec| firered_native_prototype::pokedex_area_tables::DEX_AREAS_KANTO.iter().find(|(at, _)| *at == sec)) {
                        Some((_, area)) => Ok(vec![*area]),
                        None => Err(format!("the roamer {kind} is on {map:?} (section {section:?}), which has no Kanto area")),
                    }
                }
            };
            let key = |mut v: Vec<(u8, i16, i16)>| {
                v.sort();
                v
            };
            let want = want
                .and_then(|areas| areas.iter().map(|a| pa::marker_of(a).map(|m| (m.shape, m.x, m.y)).ok_or_else(|| format!("{a} has no marker"))).collect::<Result<Vec<_>, String>>())
                .map(key);
            match (&dex.shown.area_page, &want) {
                (Some((_, Ok(page))), Ok(want)) => {
                    let got = key(page.markers.iter().map(|m| (m.shape, m.x, m.y)).collect());
                    sm.check(&format!("{name}: the page's markers are FireRed's areas for the kind, islands One to Three drawn"), &got == want && page.unlocked == 0b111, format!("got {got:?}, unlocked {:#b}; want {want:?}", page.unlocked));
                }
                (shown, want) => sm.check(&format!("{name}: the screen drew the AREA page"), false, format!("shown {shown:?}, want {want:?}")),
            }
            shot(sm, &mut c, name);
            sm.area_next += 1;
            sm.step = 2001;
            sm.since = Some(pressed_at);
        }
        97 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 95;
            sm.since = Some(pressed_at);
        }
        95 => {
            sm.check("B closes the Pokédex and the menu comes back", !dex.open && menu.open, format!("dex {}, start menu {}", dex.open, menu.open));
            keys.press(KeyCode::ArrowDown);
            sm.step = 18;
            sm.since = Some(pressed_at);
        }
        // POKeMON opens the POKeMON screen.
        18 => {
            keys.press(KeyCode::Space);
            sm.step = 19;
            sm.since = Some(pressed_at);
        }
        19 => {
            sm.check("POKeMON in the start menu opens the POKeMON screen", team.open && !menu.open && !team.order, format!("team {}, start menu {}, order {}", team.open, menu.open, team.order));
            shot(sm, &mut c, "team-menu-pokemon");
            sm.then_press = Some(KeyCode::Space);
            sm.step = 40;
            sm.since = Some(pressed_at);
        }
        // A opens SUMMARY and ITEM; A on SUMMARY opens its first page.
        40 => {
            sm.check("A on a card opens its actions", team.mode == team_screen::Mode::Actions(0) && shown.help.starts_with("Do what with"), format!("{:?}, help {:?}", team.mode, shown.help));
            shot(sm, &mut c, "team-actions");
            sm.then_press = Some(KeyCode::Space);
            sm.step = 41;
            sm.since = Some(pressed_at);
        }
        41 => {
            let ok = team.mode == team_screen::Mode::Summary(0) && shown.panel.iter().any(|l| l.ends_with(" nature.")) && shown.panel.iter().any(|l| l.starts_with("No. "));
            sm.check("SUMMARY's first page: number, kind, trainer and nature", ok, format!("{:?} {:?}", team.mode, shown.panel));
            let wide = overflow(screen.root);
            sm.check("INFO: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-summary-info");
            // The picture is taken at the end of a later frame: Right waits for it, or it shows SKILLS.
            sm.step = 38;
            sm.since = Some(pressed_at);
        }
        38 => {
            // SU-6: SKILLS' picture is taken with a nature that raises one stat and lowers another (MODEST: SP. ATK up,
            // ATTACK down); the INFO picture above is already taken.
            let m = &mut session.state.party[team.cursor];
            m.personality = m.personality - m.personality % 25 + 15;
            // 0.18.0 JE-8: IVs of 0, 15 and 31, EVs with two stats at the limit, the JUDGE given by OAK's aide, and a POKeRUS infection
            // forced through the rule's own roll (the generator's first draw is one of the three that infect).
            m.ivs = [0, 15, 31, 31, 15, 0];
            m.evs = [252, 100, 0, 6, 0, 252];
            session.state.events.flag_set(firered_native_prototype::game_flags::id(firered_native_prototype::game_flags::JUDGE_FROM_OAKS_AIDE));
            let mut rng = (0u32..).map(|state| firered_native_prototype::core::Rng { state, calls: 0 }).find(|r| r.clone().next16() == 0x4000).unwrap();
            let infected = firered_native_prototype::pokerus::random_infection(&mut session.state.party, &mut rng);
            sm.check("a forced roll infects one team member with POKeRUS", infected.is_some_and(|i| firered_native_prototype::pokerus::has_now(session.state.party[i].pokerus)), format!("{infected:?}"));
            keys.press(KeyCode::ArrowRight);
            sm.step = 42;
            sm.since = Some(pressed_at);
        }
        42 => {
            let ok = team.mode == team_screen::Mode::Summary(1)
                && shown.panel.iter().any(|l| l.starts_with("ATTACK "))
                && shown.panel.iter().any(|l| l.starts_with("NEXT LV. "))
                && shown.panel.iter().any(|l| l.contains(": "));
            sm.check("right: the stats, experience and ability", ok, format!("{:?} {:?}", team.mode, shown.panel));
            let wide = overflow(screen.root);
            sm.check("SKILLS: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            // JE-3, JE-6: the EV chart beside the stats (two spokes at the limit), and the PKRS mark on the infected member's card.
            sm.check("SKILLS shows the EV chart, two stats at their limit", shown.chart.len() == 6 && shown.chart.iter().filter(|c| c.2).count() == 2, format!("{:?}", shown.chart));
            sm.check("the infected member's card carries PKRS", shown.pokerus.iter().any(|w| *w == "PKRS"), format!("{:?}", shown.pokerus));
            let pad_prompt = shown.prompts.iter().any(|(_, a)| a == "JUDGE");
            sm.check("the bar names the JUDGE's key once the aide has given it", pad_prompt, format!("{:?}", shown.prompts));
            let (clear, why) = chart_clear();
            sm.check("SKILLS: the text box and the bar leave the EV chart whole", clear, why);
            shot(sm, &mut c, "team-summary-skills");
            // The picture is taken at the end of a later frame: A waits for it.
            sm.step = 172;
            sm.since = Some(pressed_at);
        }
        172 => {
            keys.press(KeyCode::Space);
            sm.step = 170;
            sm.since = Some(pressed_at);
        }
        // JE-1, JE-8: A is the JUDGE: each stat shows the word of its IV (0, 15 and 31), never a number.
        170 => {
            let words: Vec<&str> = shown.judge.iter().map(|(_, w)| w.as_str()).collect();
            let ok = team.mode == team_screen::Mode::Summary(1) && words == ["No good", "Decent", "Best", "Best", "Decent", "No good"];
            sm.check("the JUDGE shows No good, Decent and Best for IVs 0, 15 and 31", ok, format!("{words:?}"));
            // JE-3a: under the JUDGE the chart draws the IVs (a 31 is its sparkle), labelled IV, so it agrees with the words.
            let m = &session.state.party[team.cursor];
            let want: Vec<(String, u8, bool)> = firered_native_prototype::judge::CHART_ORDER
                .iter()
                .map(|&k| (firered_native_prototype::judge::STAT_LABELS[k].to_string(), m.ivs[k], m.ivs[k] >= 31))
                .collect();
            sm.check("under the JUDGE the chart draws the IVs, labelled IV, a 31 at its limit", shown.chart_label == "IV" && shown.chart == want, format!("{} {:?} want {want:?}", shown.chart_label, shown.chart));
            let wide = overflow(screen.root);
            sm.check("the JUDGE page: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-summary-judge");
            sm.step = 173;
            sm.since = Some(pressed_at);
        }
        173 => {
            keys.press(KeyCode::Space);
            sm.step = 171;
            sm.since = Some(pressed_at);
        }
        171 => {
            sm.check("A again brings the numbers back", shown.judge.is_empty() && !team.judge, format!("{:?}", shown.judge));
            let m = &session.state.party[team.cursor];
            let want: Vec<(String, u8, bool)> = firered_native_prototype::judge::CHART_ORDER
                .iter()
                .map(|&k| (firered_native_prototype::judge::STAT_LABELS[k].to_string(), m.evs[k], m.evs[k] >= firered_native_prototype::judge::EV_LIMIT))
                .collect();
            sm.check("with the JUDGE off the chart is the EV chart again, labelled EV", shown.chart_label == "EV" && shown.chart == want, format!("{} {:?} want {want:?}", shown.chart_label, shown.chart));
            sm.step = 39;
            sm.since = Some(pressed_at);
        }
        39 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 43;
            sm.since = Some(pressed_at);
        }
        43 => {
            let known = session.state.party[team.cursor].moves.iter().filter(|m| **m != 0).count();
            let pps = shown.panel.iter().filter(|l| l.contains("  PP ")).count();
            let numbers = shown.panel.iter().any(|l| l.starts_with("POWER ") && l.contains("  ACCURACY "));
            let line = shown.panel.last().is_some_and(|l| l.ends_with('.'));
            let ok = team.mode == team_screen::Mode::Summary(2) && known >= 1 && pps == known && numbers && line;
            sm.check("right again: each move's PP, and the highlighted one's power, accuracy and FireRed's line (SU-2)", ok, format!("{:?} {:?}", team.mode, shown.panel));
            let bar = shown.prompts.iter().map(|(g, a)| format!("{g} {a}")).collect::<Vec<_>>().join(", ");
            let a_prompt = shown.prompts.iter().any(|(_, a)| a == "MOVE MEMORY");
            sm.check("the MOVES page's bar names LB / RB, up and down and A (SU-1, SU-3)", a_prompt && bar.contains("Q / E PAGE") && bar.contains("Up / Down MOVE"), bar);
            let wide = overflow(screen.root);
            sm.check("the summary: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-summary-moves");
            sm.step = 150;
            sm.since = Some(pressed_at);
        }
        // REMEMBER MOVES (BL-3012): a move the Pokemon forgot is listed; A learns it into a free slot.
        150 => {
            let runnable = battle_screen::runnable_moves(&session.data, &fight.data, session.state.rules().split);
            let slot = team.cursor;
            let ids = &session.data.ids;
            let pick = ["MOVE_VINE_WHIP", "MOVE_EMBER", "MOVE_WATER_GUN", "MOVE_GUST"].iter().map(|n| ids[*n]).find(|m| runnable.contains(m) && !session.state.party[slot].moves.contains(m)).unwrap_or(0);
            let m = &mut session.state.party[slot];
            if !m.moves.contains(&0) {
                m.moves[3] = 0;
            }
            m.forgotten = vec![pick];
            sm.step_frames = u32::from(pick);
            keys.press(KeyCode::Space);
            sm.step = 165;
            sm.since = Some(pressed_at);
        }
        // SU-3: A on the MOVES page opens MOVE MEMORY's small menu; its first row, REMEMBER A MOVE, is chosen with A.
        165 => {
            sm.check("A on the MOVES page opens the small menu", team.mode == team_screen::Mode::MovesMenu(0) && shown.help.starts_with("Do what with"), format!("{:?} {:?}", team.mode, shown.help));
            let bar = shown.prompts.iter().map(|(g, a)| format!("{g} {a}")).collect::<Vec<_>>().join(", ");
            sm.check("the small menu's bar: A OK, B BACK", shown.prompts.iter().any(|(_, a)| a == "OK") && shown.prompts.iter().any(|(_, a)| a == "BACK"), bar);
            let wide = overflow(screen.root);
            sm.check("the small menu: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            // The picture is taken at the end of a later frame: the next key waits for it.
            shot(sm, &mut c, "team-summary-menu");
            sm.step = 166;
            sm.since = Some(pressed_at);
        }
        166 => {
            keys.press(KeyCode::Space);
            sm.step = 151;
            sm.since = Some(pressed_at);
        }
        151 => {
            let name = firered_native_prototype::learn::move_label(&session.data, sm.step_frames as u16);
            let listed = shown.panel.iter().any(|l| l.starts_with(&format!("{name}  PP ")));
            sm.check("A on the MOVES page: REMEMBER MOVES lists the forgotten move", matches!(team.mode, team_screen::Mode::Remember(_)) && listed && shown.help.starts_with("Which move should"), format!("{:?} {:?} {}", team.mode, shown.panel, shown.help));
            let wide = overflow(screen.root);
            sm.check("REMEMBER MOVES: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-remember");
            sm.then_press = Some(KeyCode::Space);
            sm.step = 152;
            sm.since = Some(pressed_at);
        }
        152 => {
            let pick = sm.step_frames as u16;
            let learned = session.state.party[team.cursor].moves.contains(&pick);
            sm.check("A remembers it into the free slot", learned && shown.help.contains(" learned "), format!("learned {learned}, {}", shown.help));
            // A move learned closes MOVE MEMORY: the screen is on the MOVES page with the learned line (the owner's 0.17.4 report); B closes the
            // line (c06-remember-move-b-key: this step once expected two screens back, through the small menu, which the learned line replaced).
            keys.press(KeyCode::ShiftLeft);
            sm.step = 153;
            sm.since = Some(pressed_at);
        }
        153 => {
            sm.check("B closes the learned line and the screen stays on the MOVES page", team.mode == team_screen::Mode::Summary(2) && team.note.is_none(), format!("{:?} {:?}", team.mode, team.note));
            keys.press(KeyCode::Space);
            sm.step = 156;
            sm.since = Some(pressed_at);
        }
        156 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 157;
            sm.since = Some(pressed_at);
        }
        157 => {
            keys.press(KeyCode::Space);
            sm.step = 158;
            sm.since = Some(pressed_at);
        }
        158 => {
            sm.check("FORGET A MOVE asks which move, in FireRed's words", team.mode == team_screen::Mode::Forget(0) && shown.help == "Which move should be forgotten?", format!("{:?} {:?}", team.mode, shown.help));
            keys.press(KeyCode::ArrowDown);
            sm.step = 159;
            sm.since = Some(pressed_at);
        }
        159 => {
            let m = &session.state.party[team.cursor];
            sm.step_frames = u32::from(m.moves[1]);
            sm.cursor_moves = m.moves.iter().filter(|x| **x != 0).count() as u32;
            keys.press(KeyCode::Space);
            sm.step = 160;
            sm.since = Some(pressed_at);
        }
        160 => {
            let ok = team.mode == team_screen::Mode::ForgetAsk(1, true) && shown.help.starts_with("Hm! ") && shown.help.ends_with("? That move should be forgotten?");
            sm.check("the chosen move: FireRed's question with YES / NO", ok, format!("{:?} {:?}", team.mode, shown.help));
            let wide = overflow(screen.root);
            sm.check("FORGET A MOVE: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-summary-forget");
            sm.step = 167;
            sm.since = Some(pressed_at);
        }
        167 => {
            keys.press(KeyCode::Space);
            sm.step = 161;
            sm.since = Some(pressed_at);
        }
        161 => {
            let gone = sm.step_frames as u16;
            let m = &session.state.party[team.cursor];
            let known = m.moves.iter().filter(|x| **x != 0).count() as u32;
            let ok = !m.moves.contains(&gone) && m.forgotten.contains(&gone) && known + 1 == sm.cursor_moves && shown.help.contains(" has forgotten ") && team.mode == team_screen::Mode::Summary(2);
            sm.check("YES forgets it: gone from the moves, on the forgotten list, FireRed's line", ok, format!("{:?} {:?} {known} of {}, {:?}", team.mode, shown.help, sm.cursor_moves, m.moves));
            keys.press(KeyCode::Space);
            sm.step = 162;
            sm.since = Some(pressed_at);
        }
        // SU-3: with the rule off the MOVES page has no A action and shows no A prompt.
        162 => {
            let mut r = session.state.rules();
            r.remember_moves = false;
            session.state.rules = Some(r);
            keys.press(KeyCode::Space);
            sm.step = 163;
            sm.since = Some(pressed_at);
        }
        163 => {
            let off = !shown.prompts.iter().any(|(_, a)| a == "MOVE MEMORY");
            sm.check("with MOVE MEMORY off, A does nothing on the MOVES page and no A is shown", team.mode == team_screen::Mode::Summary(2) && off, format!("{:?} {:?}", team.mode, shown.prompts));
            shot(sm, &mut c, "team-summary-moves-off");
            sm.step = 168;
            sm.since = Some(pressed_at);
        }
        168 => {
            let mut r = session.state.rules();
            r.remember_moves = true;
            session.state.rules = Some(r);
            keys.press(KeyCode::ShiftLeft);
            sm.step = 44;
            sm.since = Some(pressed_at);
        }
        // B back to the actions, B again to the cards; NICKNAME's own key (F) opens the name entry.
        44 | 45 => {
            if sm.step == 44 {
                sm.check("B leaves the summary for the actions", team.mode == team_screen::Mode::Actions(0), format!("{:?}", team.mode));
                keys.press(KeyCode::ShiftLeft);
            } else {
                keys.release(KeyCode::ShiftLeft);
            }
            sm.step += 1;
            sm.since = Some(pressed_at);
        }
        46 => {
            sm.check("B on the row of choices goes back to the cards", team.mode == team_screen::Mode::List, format!("{:?}", team.mode));
            keys.press(team_screen::NICKNAME_KEY);
            sm.step = 47;
            sm.since = Some(pressed_at);
        }
        // The name entry with the controller's keys only: B (Shift) clears the name, A (Space) types the
        // highlighted key, right moves, Menu (Enter) finishes.
        47 => {
            sm.check("NICKNAME opens the name entry", team.naming(), format!("{:?}", team.mode));
            sm.step_frames = 0;
            sm.step = 48;
        }
        48 => {
            let typed = if let team_screen::Mode::Name(e) = &team.mode { e.name() } else { String::new() };
            if !typed.is_empty() {
                keys.press(KeyCode::ShiftLeft);
                sm.since = Some(pressed_at);
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 49;
            sm.since = Some(pressed_at);
        }
        49 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 51;
            sm.since = Some(pressed_at);
        }
        51 => {
            keys.press(KeyCode::Space);
            sm.step = 52;
            sm.since = Some(pressed_at);
        }
        52 => {
            let typed = if let team_screen::Mode::Name(e) = &team.mode { e.name() } else { String::new() };
            sm.check("the controller types AB in the name entry", typed == "AB", format!("{typed:?}"));
            shot(sm, &mut c, "team-nickname");
            sm.then_press = Some(KeyCode::Enter);
            sm.step = 53;
            sm.since = Some(pressed_at);
        }
        53 => {
            let nick = session.state.party.get(team.cursor).and_then(|m| m.nickname.clone());
            sm.check(
                "Menu finishes: the Pokemon is called AB, on its card too",
                nick.as_deref() == Some("AB") && names.iter().any(|n| n == "AB") && !team.naming(),
                format!("{nick:?} {names:?}"),
            );
            sm.step = 20;
            sm.since = Some(pressed_at);
        }
        20 => {
            keys.press(KeyCode::KeyT);
            sm.step = 21;
            sm.since = Some(pressed_at);
        }
        21 => {
            sm.check("closing the Team screen returns to the start menu", !team.open && menu.open, format!("team {}, start menu {}", team.open, menu.open));
            keys.press(KeyCode::Backspace);
            sm.step = 22;
            sm.since = Some(pressed_at);
        }
        22 => {
            sm.check("B closes the start menu", !menu.open, format!("open = {}", menu.open));
            keys.press(KeyCode::Enter);
            sm.step = 23;
            sm.since = Some(pressed_at);
        }
        // SAVE asks FireRed's question first: NO goes back to the menu, YES saves (test runs never save:
        // the game says so) and closes the menu.
        23 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 60;
            sm.since = Some(pressed_at);
        }
        // The BAG (BL-2979): the starter's three POTIONs and five POKe BALLS are in it.
        60 => {
            keys.press(KeyCode::Space);
            sm.step = 61;
            sm.since = Some(pressed_at);
        }
        61 => {
            let b = &bag_shown.shown;
            let potions = b.rows.iter().find(|r| r.0 == "POTION").map(|r| r.1);
            sm.check("BAG in the start menu opens the Bag on its ITEMS pocket", bag.open && !menu.open && b.pocket == "ITEMS" && potions == Some(3), format!("open {}, {:?}", bag.open, b.rows));
            let wide = overflow(bag_shown.root);
            sm.check("the Bag: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "bag-items");
            sm.step = 81;
            sm.since = Some(pressed_at);
        }
        62 => {
            let b = &bag_shown.shown;
            sm.check("A on an item: USE, GIVE, TOSS, CANCEL", bag.mode == bag_screen::Mode::Actions(0) && b.actions == ["USE", "GIVE", "TOSS", "CANCEL"], format!("{:?} {:?}", bag.mode, b.actions));
            // USE, GIVE, TOSS, CANCEL (FireRed's sContextMenuItems_ItemsPocket; GIVE came with the held items): two to the right is TOSS.
            keys.press(KeyCode::ArrowRight);
            sm.step = 58;
            sm.since = Some(pressed_at);
        }
        58 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 63;
            sm.since = Some(pressed_at);
        }
        63 => {
            keys.press(KeyCode::Space);
            sm.step = 64;
            sm.since = Some(pressed_at);
        }
        64 => {
            let d = bag_shown.shown.dialog.clone().unwrap_or_default();
            sm.check("TOSS asks how many", bag.mode == bag_screen::Mode::TossCount(1) && d == "Toss out how many POTION(s)?", format!("{:?} {d:?}", bag.mode));
            keys.press(KeyCode::ArrowUp);
            sm.step = 65;
            sm.since = Some(pressed_at);
        }
        65 => {
            shot(sm, &mut c, "bag-toss-count");
            sm.step = 82;
            sm.since = Some(pressed_at);
        }
        66 => {
            let d = bag_shown.shown.dialog.clone().unwrap_or_default();
            sm.check("up to 2, then FireRed's question", bag.mode == bag_screen::Mode::TossConfirm(2, true) && d == "Throw away 2 of this item?", format!("{:?} {d:?}", bag.mode));
            shot(sm, &mut c, "bag-toss-confirm");
            sm.step = 83;
            sm.since = Some(pressed_at);
        }
        67 => {
            let d = bag_shown.shown.dialog.clone().unwrap_or_default();
            let left = bag_shown.shown.rows.iter().find(|r| r.0 == "POTION").map(|r| r.1);
            sm.check("YES: two thrown away, one left", d == "Threw away 2 POTION(s)." && left == Some(1), format!("{d:?} {left:?}"));
            keys.press(KeyCode::Space);
            sm.step = 68;
            sm.since = Some(pressed_at);
        }
        68 => {
            keys.press(KeyCode::KeyE);
            sm.step = 69;
            sm.since = Some(pressed_at);
        }
        69 => {
            sm.check("RB: the KEY ITEMS pocket", bag_shown.shown.pocket == "KEY ITEMS", bag_shown.shown.pocket.clone());
            keys.press(KeyCode::KeyE);
            sm.step = 70;
            sm.since = Some(pressed_at);
        }
        70 => {
            let b = &bag_shown.shown;
            sm.check("RB again: the POKe BALLS pocket with the five balls", b.pocket == "POKé BALLS" && b.rows.iter().any(|r| r.0 == "POKé BALL" && r.1 == 5), format!("{} {:?}", b.pocket, b.rows));
            shot(sm, &mut c, "bag-balls");
            sm.step = 84;
            sm.since = Some(pressed_at);
        }
        // A on a ball opens GIVE, TOSS, CANCEL, no USE (item_menu.c sContextMenuItems_BallsPocket); B closes it.
        71 => {
            let b = &bag_shown.shown;
            sm.check("A on a ball: GIVE, TOSS, CANCEL, no USE", bag.mode == bag_screen::Mode::Actions(0) && b.actions == ["GIVE", "TOSS", "CANCEL"], format!("{:?} {:?}", bag.mode, b.actions));
            shot(sm, &mut c, "bag-use");
            sm.step = 72;
            sm.since = Some(pressed_at);
        }
        72 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 300;
            sm.since = Some(pressed_at);
        }
        // 0.10.0 S-7: a POTION from the Bag. The chooser asks who; on the fainted lead it "won't have any effect" and is kept;
        // on a hurt one it heals 20 HP, is used up, says FireRed's line, and the Bag comes back.
        300 => {
            keys.press(KeyCode::KeyE);
            sm.step = 301;
            sm.since = Some(pressed_at);
        }
        301 => {
            let b = &bag_shown.shown;
            sm.check("RB from the balls: back to the ITEMS pocket", b.pocket == "ITEMS", b.pocket.clone());
            if let Some(m) = session.state.party.get_mut(0) {
                m.hp = 0;
            }
            if let Some(m) = session.state.party.get_mut(1) {
                m.hp = 1;
            }
            keys.press(KeyCode::Space);
            sm.step = 302;
            sm.since = Some(pressed_at);
        }
        302 => {
            keys.press(KeyCode::Space);
            sm.step = 303;
            sm.since = Some(pressed_at);
        }
        303 => {
            sm.check("USE on a POTION opens the POKéMON screen as the chooser", team.open && team.item.is_some() && shown.help == "Use on which POKéMON?", format!("open {}, help {:?}", team.open, shown.help));
            shot(sm, &mut c, "team-use-chooser");
            sm.step = 304;
            sm.since = Some(pressed_at);
        }
        304 => {
            keys.press(KeyCode::Space);
            sm.step = 305;
            sm.since = Some(pressed_at);
        }
        305 => {
            sm.check("a POTION on the fainted lead: it won't have any effect", shown.help == "It won't have any effect.", shown.help.clone());
            shot(sm, &mut c, "team-use-no-effect");
            sm.step = 313;
            sm.since = Some(pressed_at);
        }
        // The key goes in a step of its own: the picture is of the line, not of what A does next.
        313 => {
            keys.press(KeyCode::Space);
            sm.step = 306;
            sm.since = Some(pressed_at);
        }
        314 => {
            keys.press(KeyCode::Space);
            sm.step = 320;
            sm.since = Some(pressed_at);
        }
        306 => {
            let left = bag_shown.shown.rows.iter().find(|r| r.0 == "POTION").map(|r| r.1);
            sm.check("A closes it: the Bag is back and the POTION was kept", !team.open && bag.open && !bag.hidden && left == Some(1), format!("team {}, bag {}, potions {left:?}", team.open, bag.open));
            keys.press(KeyCode::Space);
            sm.step = 307;
            sm.since = Some(pressed_at);
        }
        307 => {
            keys.press(KeyCode::Space);
            sm.step = 308;
            sm.since = Some(pressed_at);
        }
        308 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 311;
            sm.since = Some(pressed_at);
        }
        311 => {
            sm.check("Down moves the chooser's cursor", team.cursor == 1, format!("cursor {}, open {}, item {:?}, mode {:?}, note {:?}, bag {:?} hidden {}", team.cursor, team.open, team.item, team.mode, team.note, bag.mode, bag.hidden));
            keys.press(KeyCode::ArrowUp);
            sm.step = 312;
            sm.since = Some(pressed_at);
        }
        312 => {
            sm.check("Up moves it back", team.cursor == 0, format!("cursor {}", team.cursor));
            // The lead is hurt now (it was fainted for the first use).
            if let Some(m) = session.state.party.get_mut(0) {
                m.hp = 1;
            }
            sm.step = 309;
            sm.since = Some(pressed_at);
        }
        309 => {
            keys.press(KeyCode::Space);
            sm.step = 310;
            sm.since = Some(pressed_at);
        }
        310 => {
            let hp = session.state.party.first().map(|m| (m.hp, m.stats[0]));
            let left = bag_shown.shown.rows.iter().find(|r| r.0 == "POTION").map(|r| r.1);
            let want = hp.map(|(_, max)| 21.min(max));
            sm.check("a POTION on a hurt Pokemon heals 20 HP", hp.map(|h| h.0) == want, format!("{hp:?}"));
            sm.check("FireRed's line: HP restored by 20 point(s)", shown.help.ends_with("HP was restored by 20 point(s).") || shown.help.contains("HP was restored by"), shown.help.clone());
            sm.check("the POTION is used up", session.state.bag.has(&session.data, session.data.ids["ITEM_POTION"], 1) == false && left.is_none(), format!("{left:?}"));
            shot(sm, &mut c, "team-use-healed");
            sm.step = 314;
            sm.since = Some(pressed_at);
        }
        // 0.10.0 S-7 piece 4: the TM CASE from the key items. HM01 (CUT) is learned into a free slot; then TM06 (TOXIC) with four
        // moves: the question, YES, which move: CUT (an HM's) is refused, GROWL is forgotten; the TM is used up.
        320 => {
            let ids = session.data.ids.clone();
            let persistence::Session { data, state, .. } = &mut *session;
            for name in ["ITEM_HM01", "ITEM_TM06"] {
                let firered_native_prototype::core::State { bag, events, .. } = state;
                bag.add(data, events, ids[name], 1);
            }
            if let Some(b) = state.party.iter_mut().find(|m| m.species == ids["SPECIES_BULBASAUR"]) {
                b.set_moves(data, [ids["MOVE_TACKLE"], ids["MOVE_GROWL"], 0, 0]);
            }
            keys.press(KeyCode::KeyE);
            sm.step = 321;
            sm.since = Some(pressed_at);
        }
        321 => {
            let h = bag_shown.shown.highlighted.clone().unwrap_or_default();
            if h != "TM CASE" && (sm.step_frames as usize) < bag_shown.shown.rows.len() {
                sm.step_frames += 1;
                keys.press(KeyCode::ArrowDown);
                sm.since = Some(pressed_at);
            } else {
                sm.check("the KEY ITEMS pocket holds the TM CASE the first TM brought", bag_shown.shown.pocket == "KEY ITEMS" && h == "TM CASE", format!("{} {:?}", bag_shown.shown.pocket, bag_shown.shown.rows));
                sm.step_frames = 0;
                keys.press(KeyCode::Space);
                sm.step = 322;
                sm.since = Some(pressed_at);
            }
        }
        322 => {
            keys.press(KeyCode::Space);
            sm.step = 323;
            sm.since = Some(pressed_at);
        }
        323 => {
            let b = &bag_shown.shown;
            let names: Vec<&str> = b.rows.iter().map(|r| r.0.as_str()).collect();
            sm.check("USE on the TM CASE opens its list: the HM first, then the TMs, each as FireRed writes it", b.pocket == "TM CASE" && names == ["HM No.01 CUT", "No.06 TOXIC"], format!("{} {names:?}", b.pocket));
            let wide = overflow(bag_shown.root);
            sm.check("the TM CASE: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "team-case-list");
            sm.step = 324;
            sm.since = Some(pressed_at);
        }
        324 => {
            keys.press(KeyCode::Space);
            sm.step = 325;
            sm.since = Some(pressed_at);
        }
        325 => {
            keys.press(KeyCode::Space);
            sm.step = 326;
            sm.since = Some(pressed_at);
        }
        326 => {
            sm.check("a machine asks who: Teach which POKéMON?", team.open && team.item.is_some() && shown.help == "Teach which POKéMON?", format!("open {}, help {:?}", team.open, shown.help));
            sm.step = 327;
        }
        327 => {
            let Some(target) = session.state.party.iter().position(|m| m.species == session.data.ids["SPECIES_BULBASAUR"]) else {
                sm.check("the team has the BULBASAUR the machine is taught to", false, format!("{:?}", session.state.party.iter().map(|m| m.species).collect::<Vec<_>>()));
                sm.step = 99;
                return;
            };
            // Down until the cursor is on it: at most one walk down the team (a cursor that does not get there fails by name).
            if team.cursor != target && (sm.step_frames as usize) < session.state.party.len() {
                sm.step_frames += 1;
                keys.press(KeyCode::ArrowDown);
                sm.since = Some(pressed_at);
            } else {
                sm.check("the cursor is on the BULBASAUR", team.cursor == target, format!("cursor {}, BULBASAUR at {target}", team.cursor));
                sm.step_frames = 0;
                keys.press(KeyCode::Space);
                sm.step = 328;
                sm.since = Some(pressed_at);
            }
        }
        328 => {
            let b = session.state.party.iter().find(|m| m.species == session.data.ids["SPECIES_BULBASAUR"]).cloned();
            let cut = session.data.ids["MOVE_CUT"];
            sm.check("HM01 is learned into a free slot, and an HM is not used up", b.as_ref().is_some_and(|m| m.moves.contains(&cut)) && shown.help.ends_with("learned CUT!") && session.state.bag.has(&session.data, session.data.ids["ITEM_HM01"], 1), format!("{:?} {:?}", shown.help, b.map(|m| m.moves)));
            keys.press(KeyCode::Space);
            sm.step = 329;
            sm.since = Some(pressed_at);
        }
        329 => {
            sm.check("A closes the lines: the TM CASE is back", !team.open && bag.open && !bag.hidden && bag_shown.shown.pocket == "TM CASE", format!("team {}, bag {}, {}", team.open, bag.open, bag_shown.shown.pocket));
            let persistence::Session { data, state, .. } = &mut *session;
            let ids = &data.ids;
            if let Some(b) = state.party.iter_mut().find(|m| m.species == ids["SPECIES_BULBASAUR"]) {
                b.set_moves(data, [ids["MOVE_TACKLE"], ids["MOVE_CUT"], ids["MOVE_GROWL"], ids["MOVE_VINE_WHIP"]]);
            }
            keys.press(KeyCode::ArrowDown);
            sm.step = 330;
            sm.since = Some(pressed_at);
        }
        330 => {
            keys.press(KeyCode::Space);
            sm.step = 331;
            sm.since = Some(pressed_at);
        }
        331 => {
            keys.press(KeyCode::Space);
            sm.step = 332;
            sm.since = Some(pressed_at);
        }
        332 => {
            let Some(target) = session.state.party.iter().position(|m| m.species == session.data.ids["SPECIES_BULBASAUR"]) else {
                sm.check("the team has the BULBASAUR the machine is taught to", false, format!("{:?}", session.state.party.iter().map(|m| m.species).collect::<Vec<_>>()));
                sm.step = 99;
                return;
            };
            // Down until the cursor is on it: at most one walk down the team (a cursor that does not get there fails by name).
            if team.cursor != target && (sm.step_frames as usize) < session.state.party.len() {
                sm.step_frames += 1;
                keys.press(KeyCode::ArrowDown);
                sm.since = Some(pressed_at);
            } else {
                sm.check("the cursor is on the BULBASAUR", team.cursor == target, format!("cursor {}, BULBASAUR at {target}", team.cursor));
                sm.step_frames = 0;
                keys.press(KeyCode::Space);
                sm.step = 333;
                sm.since = Some(pressed_at);
            }
        }
        333 => {
            sm.check("with four moves FireRed says it wants to learn the move", shown.help.ends_with("wants to learn the move TOXIC."), shown.help.clone());
            keys.press(KeyCode::Space);
            sm.step = 334;
            sm.since = Some(pressed_at);
        }
        334 => {
            keys.press(KeyCode::Space);
            sm.step = 335;
            sm.since = Some(pressed_at);
        }
        335 => {
            sm.check("then asks: should a move be deleted and replaced", team.mode == team_screen::Mode::TeachAsk(true) && shown.help == "Should a move be deleted and replaced with TOXIC?", format!("{:?} {:?}", team.mode, shown.help));
            keys.press(KeyCode::Space);
            sm.step = 336;
            sm.since = Some(pressed_at);
        }
        336 => {
            sm.check("YES: which move should be forgotten", shown.help == "Which move should be forgotten?", shown.help.clone());
            keys.press(KeyCode::Space);
            sm.step = 337;
            sm.since = Some(pressed_at);
        }
        337 => {
            sm.check("the four moves are offered", matches!(team.mode, team_screen::Mode::Teach(_, 0)), format!("{:?}", team.mode));
            shot(sm, &mut c, "team-case-forget");
            sm.step = 338;
            sm.since = Some(pressed_at);
        }
        338 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 339;
            sm.since = Some(pressed_at);
        }
        339 => {
            keys.press(KeyCode::Space);
            sm.step = 340;
            sm.since = Some(pressed_at);
        }
        340 => {
            sm.check("an HM's move (CUT) cannot be forgotten", shown.help == "HM moves can't be forgotten now.", shown.help.clone());
            keys.press(KeyCode::Space);
            sm.step = 341;
            sm.since = Some(pressed_at);
        }
        341 => {
            sm.check("and the moves are offered again", matches!(team.mode, team_screen::Mode::Teach(_, 1)), format!("{:?}", team.mode));
            keys.press(KeyCode::ArrowDown);
            sm.step = 342;
            sm.since = Some(pressed_at);
        }
        342 => {
            keys.press(KeyCode::Space);
            sm.step = 343;
            sm.since = Some(pressed_at);
        }
        343 => {
            sm.check("GROWL is forgotten with FireRed's Poof", shown.help.contains("Poof!"), shown.help.clone());
            keys.press(KeyCode::Space);
            sm.step = 344;
            sm.since = Some(pressed_at);
        }
        344 => {
            sm.check("said as it forgot how to use GROWL", shown.help.ends_with("forgot how to use GROWL."), shown.help.clone());
            keys.press(KeyCode::Space);
            sm.step = 345;
            sm.since = Some(pressed_at);
        }
        345 => {
            keys.press(KeyCode::Space);
            sm.step = 346;
            sm.since = Some(pressed_at);
        }
        346 => {
            let b = session.state.party.iter().find(|m| m.species == session.data.ids["SPECIES_BULBASAUR"]).cloned();
            let toxic = session.data.ids["MOVE_TOXIC"];
            // The rules decide what happens to the TM: TMS NOT USED UP (Modern) keeps it, FireRed's uses it up.
            let kept = session.state.rules().tms_kept();
            sm.check("TOXIC is learned in GROWL's place and the TM is kept or used up as the rules say", shown.help.ends_with("learned TOXIC!") && b.as_ref().is_some_and(|m| m.moves[2] == toxic) && session.state.bag.has(&session.data, session.data.ids["ITEM_TM06"], 1) == kept, format!("{:?} {:?}", shown.help, b.map(|m| m.moves)));
            shot(sm, &mut c, "team-case-learned");
            sm.step = 347;
            sm.since = Some(pressed_at);
        }
        347 => {
            keys.press(KeyCode::Space);
            sm.step = 348;
            sm.since = Some(pressed_at);
        }
        348 => {
            let names: Vec<String> = bag_shown.shown.rows.iter().map(|r| r.0.clone()).collect();
            let kept = session.state.rules().tms_kept();
            let want: Vec<&str> = if kept { vec!["HM No.01 CUT", "No.06 TOXIC"] } else { vec!["HM No.01 CUT"] };
            sm.check("back on the TM CASE: the HM, and the TM too when the rules keep it", !team.open && bag_shown.shown.pocket == "TM CASE" && names == want, format!("{} {names:?}", bag_shown.shown.pocket));
            keys.press(KeyCode::ShiftLeft);
            sm.step = 349;
            sm.since = Some(pressed_at);
        }
        349 => {
            sm.check("B leaves the TM CASE for the KEY ITEMS", bag_shown.shown.pocket == "KEY ITEMS", bag_shown.shown.pocket.clone());
            sm.step = 73;
            sm.since = Some(pressed_at);
        }
        73 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 74;
            sm.since = Some(pressed_at);
        }
        // After each Bag picture: the press that follows it, a few frames later.
        81..=85 => {
            keys.press(KeyCode::Space);
            sm.step = [62, 66, 67, 71, 300][(sm.step - 81) as usize];
            sm.since = Some(pressed_at);
        }
        74 => {
            sm.check("B closes the Bag and the menu comes back", !bag.open && menu.open, format!("bag {}, start menu {}", bag.open, menu.open));
            // The README's Trainer Card picture (FR3D_README_CARD set): a save with money, a POKeDEX count and an hour's play, so the card shows a life.
            if std::env::var_os("FR3D_README_CARD").is_some() {
                let persistence::Session { data, state, .. } = &mut *session;
                state.money = 12480;
                state.play_seconds = 3 * 3600 + 27 * 60;
                for name in ["SPECIES_BULBASAUR", "SPECIES_CHARMANDER", "SPECIES_SQUIRTLE", "SPECIES_PIDGEY", "SPECIES_RATTATA", "SPECIES_CATERPIE", "SPECIES_WEEDLE", "SPECIES_PIKACHU", "SPECIES_MANKEY", "SPECIES_ABRA", "SPECIES_GEODUDE", "SPECIES_ONIX"] {
                    if let Some(id) = data.ids.get(name) {
                        let _ = state.pokedex.set_caught(*id, 0);
                    }
                }
            }
            keys.press(KeyCode::ArrowDown);
            sm.step = 75;
            sm.since = Some(pressed_at);
        }
        // RED (BL-2980): the Trainer Card with FireRed's labels and no badges yet.
        75 => {
            keys.press(KeyCode::Space);
            sm.step = 76;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        // BL-3132: RED's picture is drawn when his portrait is ready (portraits.rs, on its own time): wait for it
        // The portraits' own signal (settled: drawn or given up, with the card showing what they say), never a count of frames.
        76 if !sm.no_models && (!pictures.settled() || card.shown.picture != pictures.trainer().is_some()) => {
            sm.step_frames += 1;
        }
        76 => {
            let rows = &card.shown.rows;
            let label = |l: &str| rows.iter().find(|r| r.0 == l).map(|r| r.1.clone()).unwrap_or_default();
            let ok = card.open && !menu.open && label("NAME") == session.state.player_name() && label("IDNo.").len() == 5 && label("MONEY").starts_with(firered_native_prototype::POKE_DOLLAR) && !label("TIME").is_empty() && card.shown.badges == [false; 8];
            sm.check("the player's name in the start menu opens the Trainer Card", ok, format!("open {}, {rows:?}, badges {:?}", card.open, card.shown.badges));
            let wide = overflow(card.root);
            sm.check("the Trainer Card: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            // RED's picture (BL-3025 point 4): there whenever his model is (the built-in list has it).
            sm.check("the Trainer Card shows the player's picture", card.shown.picture || sm.no_models, format!("picture {}", card.shown.picture));
            shot(sm, &mut c, "trainer-card");
            // The still is taken a few frames after it is asked for: the card stays as it is until it has been taken, then turns over.
            sm.step = 761;
            sm.since = Some(pressed_at);
        }
        // The card's back page (R-9): A turns it over, to the photo icons (none printed yet).
        761 => {
            keys.press(KeyCode::Space);
            sm.step = 760;
            sm.since = Some(pressed_at);
        }
        760 => {
            sm.check("A turns the Trainer Card over", card.open && card.shown.back, format!("open {}, back {}", card.open, card.shown.back));
            shot(sm, &mut c, "trainer-card-back");
            sm.step = 77;
            sm.since = Some(pressed_at);
        }
        77 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 78;
            sm.since = Some(pressed_at);
        }
        78 => {
            sm.check("B closes the card and the menu comes back", !card.open && menu.open, format!("card {}, start menu {}", card.open, menu.open));
            keys.press(KeyCode::ArrowDown);
            sm.step = 24;
            sm.since = Some(pressed_at);
        }
        24 => {
            keys.press(KeyCode::Space);
            sm.step = 25;
            sm.since = Some(pressed_at);
        }
        25 => {
            sm.check("SAVE asks first, YES highlighted", menu.open && menu.asking == Some(true), format!("open {}, asking {:?}", menu.open, menu.asking));
            shot(sm, &mut c, "team-menu-save");
            sm.step = 26;
            sm.since = Some(pressed_at);
        }
        26 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 27;
            sm.since = Some(pressed_at);
        }
        27 => {
            sm.check("right moves to NO", menu.asking == Some(false), format!("asking {:?}", menu.asking));
            keys.press(KeyCode::Space);
            sm.step = 28;
            sm.since = Some(pressed_at);
        }
        28 => {
            let notice = session.notice.as_ref().map(|n| n.0.clone());
            sm.check("NO goes back to the menu without saving", menu.open && menu.asking.is_none() && notice.is_none(), format!("open {}, asking {:?}, notice {notice:?}", menu.open, menu.asking));
            keys.press(KeyCode::Space);
            sm.step = 29;
            sm.since = Some(pressed_at);
        }
        29 => {
            sm.check("SAVE again asks again", menu.asking == Some(true), format!("asking {:?}", menu.asking));
            // Enter on YES answers YES (the usual keyboard key for yes).
            keys.press(KeyCode::Enter);
            sm.step = 30;
            sm.since = Some(pressed_at);
        }
        30 => {
            let notice = session.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
            sm.check("Enter on YES saves and closes the menu", !menu.open && notice.contains("Saving is off for this run"), format!("open {}, notice {notice:?}", menu.open));
            // Saving on, to a file of this run's own that already exists: SAVE asks the overwrite question.
            let path = sm.save_path.get_or_insert_with(|| std::env::temp_dir().join(format!("fr3d-team-smoke-{}.json", firered_native_prototype::test_run_id()))).clone();
            let _ = std::fs::write(&path, "{}");
            session.save_for_test(Some(path));
            session.notice = None;
            keys.press(KeyCode::Enter);
            sm.step = 31;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        31 => {
            sm.step_frames += 1;
            if menu.current(true, true) != Some(start_menu::Entry::Save) {
                keys.press(KeyCode::ArrowDown);
                sm.since = Some(pressed_at);
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 32;
            sm.since = Some(pressed_at);
        }
        32 => {
            keys.press(KeyCode::Space);
            sm.step = 33;
            sm.since = Some(pressed_at);
        }
        33 => {
            sm.check("with a saved file, YES asks FireRed's overwrite question", menu.open && menu.asking == Some(true) && matches!(menu.save_ask, Some(start_menu::SaveAsk::Overwrite(_))), format!("open {}, asking {:?}, question {:?}", menu.open, menu.asking, menu.save_ask));
            shot(sm, &mut c, "team-menu-overwrite");
            sm.step = 35;
            sm.since = Some(pressed_at);
        }
        35 => {
            keys.press(KeyCode::Space);
            sm.step = 34;
            sm.since = Some(pressed_at);
        }
        34 => {
            let notice = session.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
            let path = sm.save_path.take().unwrap_or_default();
            let written = std::fs::metadata(&path).map_or(0, |m| m.len());
            fits(sm, "the text box with the saved line", &text, &layout);
            sm.check("YES again saves: <name> saved the game.", !menu.open && notice == format!("{} saved the game.", session.state.player_name()) && written > 2, format!("open {}, notice {notice:?}, file {written} bytes", menu.open));
            shot(sm, &mut c, "team-menu-saved");
            session.save_for_test(None);
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(persistence::recovery_path(&path));
            sm.step = 109;
            sm.since = Some(pressed_at);
        }
        // The picture above is taken first: the menu opening hides the text box.
        109 => {
            keys.press(KeyCode::Enter);
            sm.step = 110;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        // OPTION (D-101): every group in turn, then back to the start menu.
        110 => {
            sm.step_frames += 1;
            if menu.current(true, true) != Some(start_menu::Entry::Option) {
                keys.press(KeyCode::ArrowDown);
                sm.since = Some(pressed_at);
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 111;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        111 => {
            let g = sm.step_frames as usize;
            let o = &option.shown;
            let ok = prefs.menu && !menu.open && o.group == g && !o.rows.is_empty() && o.rows.iter().filter(|r| r.2).count() == 1 && !o.help.is_empty();
            sm.check(&format!("OPTION {}: its rows, one highlighted, and a help line", option_screen::GROUPS[g].0), ok, format!("option {}, {o:?}", prefs.menu));
            let wide = overflow(option.root);
            sm.check(&format!("OPTION {}: no text wider than its box", option_screen::GROUPS[g].0), wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, &format!("option-{}", option_screen::GROUPS[g].0.to_lowercase()));
            // RULES (BL-3218): the page's own steps, before the next group.
            if option_screen::GROUPS[g].0 == "RULES" {
                sm.step = 600;
                sm.since = Some(pressed_at);
                return;
            }
            // GAME's last row, GAME SPEED (BL-3025 point 10): Up wraps to it, Right steps 1x -> 2x. Up waits for the still.
            if g == 0 {
                sm.then_press = Some(KeyCode::ArrowUp);
                sm.step = 114;
            } else {
                sm.step = 112;
            }
            sm.since = Some(pressed_at);
        }
        // The RULES page (BL-3218): 1 PRESET highlighted on MODERN; 2 one rule changed, its row highlighted; then up from
        // PRESET to the list's end, and A on PRESET puts every rule back. A picture is taken a frame or more after the step
        // that asks for it, so no key is pressed in that step: the next step, a few frames on, presses it.
        600 => {
            let first = option.shown.rows.first().cloned().unwrap_or_default();
            sm.check("RULES: PRESET on top, highlighted, MODERN, no dot", first == ("PRESET".to_string(), "MODERN".to_string(), true) && option.shown.differs.iter().all(|d| !d), format!("{:?}", option.shown));
            let wide = overflow(option.root);
            sm.check("RULES: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "rules-final-1");
            sm.step = 602;
            sm.since = Some(pressed_at);
        }
        602 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 603;
            sm.since = Some(pressed_at);
        }
        603 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 604;
            sm.since = Some(pressed_at);
        }
        604 => {
            let row = option.shown.rows.iter().find(|r| r.2).cloned().unwrap_or_default();
            let dots: Vec<bool> = option.shown.differs.clone();
            sm.check("RULES: MODERN BATTLES changed, highlighted, one dot, PRESET on CUSTOM", row == ("MODERN BATTLES".to_string(), "OFF".to_string(), true) && dots.iter().filter(|d| **d).count() == 1 && option.shown.rows[0].1 == "CUSTOM", format!("{:?}", option.shown));
            let wide = overflow(option.root);
            sm.check("RULES: the changed rule, no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "rules-final-2");
            sm.step = 606;
            sm.since = Some(pressed_at);
        }
        606 => {
            keys.press(KeyCode::ArrowUp);
            sm.step = 607;
            sm.since = Some(pressed_at);
        }
        607 => {
            keys.press(KeyCode::ArrowUp);
            sm.step = 608;
            sm.since = Some(pressed_at);
        }
        // Up from PRESET wraps to the list's last rule, TEXT SPEED, on the MODERN preset's FAST (MODERN BATTLES' change leaves it).
        608 => {
            let row = option.shown.rows.iter().find(|r| r.2).cloned().unwrap_or_default();
            let last = option.shown.rows.last().cloned().unwrap_or_default();
            sm.check(
                "RULES: up from PRESET is the last rule, TEXT SPEED on FAST, with rules hidden above",
                row == ("TEXT SPEED".to_string(), "FAST".to_string(), true) && last == row && option.shown.more_above && !option.shown.more_below,
                format!("{:?}", option.shown),
            );
            let wide = overflow(option.root);
            sm.check("RULES: the list's end, no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            shot(sm, &mut c, "rules-text-speed");
            sm.step = 611;
            sm.since = Some(pressed_at);
        }
        // The picture above is taken first: the press moves the highlight back to PRESET in the same frame.
        611 => {
            keys.press(KeyCode::ArrowDown);
            sm.step = 609;
            sm.since = Some(pressed_at);
        }
        609 => {
            keys.press(KeyCode::Space);
            sm.step = 610;
            sm.since = Some(pressed_at);
        }
        610 => {
            let first = option.shown.rows.first().cloned().unwrap_or_default();
            sm.check("RULES: A on PRESET puts every rule back to MODERN", first.1 == "MODERN" && first.2 && option.shown.differs.iter().all(|d| !d), format!("{:?}", option.shown));
            sm.step = 112;
            sm.since = Some(pressed_at);
        }
        114 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 115;
            sm.since = Some(pressed_at);
        }
        115 => {
            let row = option.shown.rows.iter().find(|r| r.2).cloned().unwrap_or_default();
            sm.check("OPTION GAME SPEED: Right makes the game 2x", row.0 == "GAME SPEED" && row.1 == "2x" && prefs.game_speed == 2, format!("{row:?}, speed {}", prefs.game_speed));
            // Twice more: 4x, then back to 1x for the rest of the run.
            keys.press(KeyCode::ArrowRight);
            sm.step = 116;
            sm.since = Some(pressed_at);
        }
        116 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 117;
            sm.since = Some(pressed_at);
        }
        117 => {
            sm.check("OPTION GAME SPEED: 4x, then back to 1x", prefs.game_speed == 1 && option.shown.rows.iter().any(|r| r.0 == "GAME SPEED" && r.1 == "1x"), format!("speed {}", prefs.game_speed));
            keys.press(KeyCode::ArrowDown);
            sm.step = 112;
            sm.since = Some(pressed_at);
        }
        112 => {
            if (sm.step_frames as usize) + 1 < option_screen::GROUPS.len() {
                keys.press(KeyCode::KeyE);
                sm.step_frames += 1;
                sm.step = 111;
            } else {
                keys.press(KeyCode::Tab);
                sm.step = 113;
            }
            sm.since = Some(pressed_at);
        }
        113 => {
            sm.check("Tab closes OPTION and the start menu comes back", !prefs.menu && menu.open, format!("option {}, start menu {}", prefs.menu, menu.open));
            sm.step = 130;
            sm.step_frames = 0;
            sm.since = Some(pressed_at);
        }
        // BOXES (BL-3011): from the POKeMON screen, deposit the first Pokemon into BOX 1.
        130 => {
            sm.step_frames += 1;
            if menu.current(true, true) != Some(start_menu::Entry::Pokemon) {
                keys.press(KeyCode::ArrowUp);
                sm.since = Some(pressed_at);
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 131;
            sm.since = Some(pressed_at);
        }
        131 => {
            keys.press(KeyCode::KeyX);
            sm.step = 132;
            sm.since = Some(pressed_at);
        }
        132 => {
            let b = &boxes.shown;
            let ok = boxes.open && team.open && b.box_name == firered_native_prototype::core::firered_box_name(1) && b.party.len() == session.state.party.len() && b.slots.len() == 30;
            sm.check("X on the POKeMON screen opens the BOXES: the party and BOX 1's 30 slots", ok, format!("open {}, {b:?}", boxes.open));
            let wide = overflow(boxes.root);
            sm.check("the BOXES: no text wider than its box", wide.is_empty(), format!("{wide:?}"));
            // D-568: BOX 1 holds a dozen kinds (FARFETCH'D among them); every slot must be drawn from its model.
            let persistence::Session { data, state, .. } = &mut *session;
            let kinds = ["BULBASAUR", "CHARMANDER", "SQUIRTLE", "PIDGEY", "RATTATA", "PIKACHU", "SANDSHREW", "NIDORAN_F", "ZUBAT", "FARFETCHD", "MAGIKARP", "SNORLAX"];
            for (i, k) in kinds.iter().enumerate() {
                let mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, data.ids[&format!("SPECIES_{k}")], 12 + i as u8, 15, None, firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
                state.storage.boxes[0][i] = Some(mon.into());
            }
            sm.step = 1320;
            sm.since = Some(pressed_at);
        }
        1320 => {
            // The box's set is drawn (portraits::BoxPortraits::busy): every kind's picture is made or given up.
            if kept.busy() {
                return;
            }
            let key = |b: &firered_native_prototype::core::BoxPokemon| super::models::box_pokemon_key(&session.data, b);
            let slots = &session.state.storage.boxes[0];
            let flat = slots.iter().flatten().filter(|b| kept.model(&key(b)).is_none()).count();
            sm.check("BOX 1: every Pokemon in it is drawn from its model (3D), none from FireRed's 2D picture", flat == 0 && slots.iter().flatten().count() >= 12, format!("{flat} flat of {}", slots.iter().flatten().count()));
            sm.check("no box model drew nothing in a frame drawn whole, and none has a pipeline that cannot be made", kept.errors().is_empty(), format!("{:?}", kept.errors()));
            shot(sm, &mut c, "boxes");
            sm.step = 133;
            sm.since = Some(pressed_at);
        }
        133 => {
            sm.step_frames = (session.state.party.len() * 100 + boxes.shown.count) as u32;
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 134, pressed_at);
        }
        // Down to DEPOSIT (the fourth word): each key goes on once the boxes have drawn what the last one did (`box_key`).
        134 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.check("A on a party Pokemon shows MOVE, SUMMARY, ITEM, DEPOSIT, RELEASE, CANCEL", boxes.shown.actions.as_ref().is_some_and(|(l, _)| l == &["MOVE", "SUMMARY", "ITEM", "DEPOSIT", "RELEASE", "CANCEL"]), format!("{:?}", boxes.shown.actions));
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 1340, pressed_at);
        }
        1340 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 1341, pressed_at);
        }
        1341 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 1342, pressed_at);
        }
        1342 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.step = 135;
            sm.since = Some(pressed_at);
        }
        135 => {
            keys.press(KeyCode::Space);
            sm.step = 136;
            sm.since = Some(pressed_at);
        }
        136 => {
            let (party_before, box_before) = ((sm.step_frames / 100) as usize, (sm.step_frames % 100) as usize);
            let ok = session.state.party.len() == party_before - 1 && boxes.shown.count == box_before + 1;
            sm.check("DEPOSIT moves it from the party into BOX 1", ok, format!("party {party_before} -> {}, box {box_before} -> {}", session.state.party.len(), boxes.shown.count));
            shot(sm, &mut c, "boxes-deposited");
            // SUMMARY on a boxed Pokemon (the owner's find): the cursor on BOX 1's first place, A, SUMMARY.
            boxes.cursor = super::boxes_screen::Place::Box(0);
            sm.step = 1360;
            sm.since = Some(pressed_at);
        }
        1360 => {
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 1361, pressed_at);
        }
        // The six-word list, taken as a still (it must fit the side column above the help line), before the walk goes on.
        1361 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.check("A on a boxed Pokemon shows MOVE, SUMMARY, ITEM, WITHDRAW, RELEASE, CANCEL", boxes.shown.actions.as_ref().is_some_and(|(l, _)| l == &["MOVE", "SUMMARY", "ITEM", "WITHDRAW", "RELEASE", "CANCEL"]), format!("{:?}", boxes.shown.actions));
            shot(sm, &mut c, "box-item-list");
            sm.step = 13600;
        }
        13600 => {
            if !stills.is_empty() {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 13610, pressed_at);
        }
        // ITEM on the boxed Pokemon (the owner's ask): down to it, A opens GIVE / CANCEL (nothing held); GIVE opens the BAG on ITEMS, A gives the
        // item under its cursor with no line; ITEM is then TAKE / INFO / CANCEL; B goes back to the list on ITEM; TAKE puts it in the BAG with
        // "Placed item in the BAG."; then up to SUMMARY. Each step after a key waits until the boxes have drawn what the key did (`box_key`):
        // every key of this walk changes what they show.
        13610 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 13611, pressed_at);
        }
        13611 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13612, pressed_at);
        }
        13612 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            let words = |b: &super::boxes_screen::BoxesScreen| b.shown.actions.as_ref().map(|(l, sel)| (l.clone(), *sel));
            sm.check("A on ITEM opens its menu with GIVE and CANCEL for a Pokemon holding nothing", words(&boxes) == Some((vec!["GIVE".to_string(), "CANCEL".to_string()], 0)), format!("{:?}", boxes.shown.actions));
            shot(sm, &mut c, "box-item-give");
            // Set-up, not the thing proved: the smoke's ITEMS pocket is empty here, and one POTION goes in to give.
            let before = bag_screen::items(&session, 0);
            let persistence::Session { data, state, .. } = &mut *session;
            let firered_native_prototype::core::State { bag, events, .. } = state;
            let potion = data.ids["ITEM_POTION"];
            let added = before.is_empty() && bag.add(data, events, potion, 1);
            sm.check("set-up: the ITEMS pocket is empty and takes one POTION to give", added, format!("ITEMS held {before:?} before the POTION"));
            sm.box_item = Some((potion, 1));
            sm.step = 13630;
        }
        // Each still of this walk is taken before the next key: a picture asked for waits for the render side's uploads
        // (flat_check::release_shots), and the step holds still while it is pending, so it shows the screen it was asked for on.
        13630 => {
            if !stills.is_empty() {
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 13615;
            sm.since = Some(pressed_at);
        }
        // The BAG opens for this Pokemon (bag_screen.rs `pc_give`): the step stays until it is open.
        13615 => {
            if !bag.open {
                return;
            }
            let list = bag_screen::items(&session, 0);
            // The one POTION is the only item in ITEMS, so it is the one under the BAG's cursor (bag_screen::controls clamps it to the list).
            sm.check("GIVE opens the BAG on ITEMS for the boxed Pokemon, on the one POTION", bag.pc_give == Some(firered_native_prototype::held_items::At::Box(0, 0)) && bag.pocket == 0 && sm.box_item.is_some_and(|p| list == [p]) && !boxes.open, format!("{:?} pocket {} ITEMS {list:?} boxes open {}", bag.pc_give, bag.pocket, boxes.open));
            shot(sm, &mut c, "box-item-bag");
            sm.step = 13631;
        }
        13631 => {
            if !stills.is_empty() {
                return;
            }
            keys.press(KeyCode::Space);
            sm.step = 13616;
            sm.since = Some(pressed_at);
        }
        // A on the item: the BAG closes and the boxes are back (the step stays until they are), with the item held and no line.
        13616 => {
            if bag.open || !boxes.open {
                return;
            }
            let held = session.state.storage.boxes[0][0].as_ref().map(|m| m.held_item);
            match (sm.box_item, held) {
                (Some((id, before)), Some(held)) => {
                    let now = bag_count(&session, id);
                    sm.check("A in the BAG gives the item: held, one fewer in the BAG, no line (GiveChosenBagItem)", held == id && now + 1 == before && boxes.line.is_none() && session.error.is_empty(), format!("held {held} of {id}, BAG {before} -> {now}, line {:?}, error {:?}", boxes.line, session.error));
                }
                (picked, held) => sm.check("A in the BAG gives the item", false, format!("no item picked ({picked:?}) or no Pokemon in BOX 1's first place ({held:?})")),
            }
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13617, pressed_at);
        }
        13617 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 13618, pressed_at);
        }
        13618 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 13619, pressed_at);
        }
        13619 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13613, pressed_at);
        }
        13613 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            let words = |b: &super::boxes_screen::BoxesScreen| b.shown.actions.as_ref().map(|(l, sel)| (l.clone(), *sel));
            sm.check("the Pokemon holding the item shows TAKE, INFO and CANCEL", words(&boxes) == Some((vec!["TAKE".to_string(), "INFO".to_string(), "CANCEL".to_string()], 0)), format!("{:?}", boxes.shown.actions));
            shot(sm, &mut c, "box-item-take");
            sm.step = 13632;
        }
        13632 => {
            if !stills.is_empty() {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ShiftLeft, &boxes, &bag, 13614, pressed_at);
        }
        13614 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.check("B on the item menu goes back to the list, on ITEM", boxes.item_menu.is_none() && boxes.actions == Some(2), format!("{:?} {:?}", boxes.item_menu, boxes.actions));
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13620, pressed_at);
        }
        13620 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13621, pressed_at);
        }
        13621 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            let held = session.state.storage.boxes[0][0].as_ref().map(|m| m.held_item);
            let line = boxes.shown.line.clone();
            match (sm.box_item, held) {
                (Some((id, before)), Some(held)) => {
                    let now = bag_count(&session, id);
                    sm.check("TAKE puts the item in the BAG and says the PC's line", held == 0 && now == before && line == firered_native_prototype::held_items::PLACED_IN_BAG_LINE, format!("held {held}, BAG {before} -> {now}, line {line:?}"));
                }
                (picked, held) => sm.check("TAKE puts the item in the BAG", false, format!("no item picked ({picked:?}) or no Pokemon in BOX 1's first place ({held:?})")),
            }
            shot(sm, &mut c, "box-item-placed");
            sm.step = 13633;
        }
        13633 => {
            if !stills.is_empty() {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowUp, &boxes, &bag, 13622, pressed_at);
        }
        13622 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.check("the D-pad closes TAKE's line and the cursor stays", boxes.line.is_none() && boxes.cursor == super::boxes_screen::Place::Box(0), format!("{:?} {:?}", boxes.line, boxes.cursor));
            box_key(sm, &mut keys, KeyCode::Space, &boxes, &bag, 13623, pressed_at);
        }
        13623 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            box_key(sm, &mut keys, KeyCode::ArrowDown, &boxes, &bag, 13624, pressed_at);
        }
        13624 => {
            if !box_key_read(sm, &boxes, &bag) {
                return;
            }
            sm.step = 1362;
            sm.since = Some(pressed_at);
        }
        1362 => {
            keys.press(KeyCode::Space);
            sm.step = 1363;
            sm.since = Some(pressed_at);
        }
        1363 => {
            sm.check("SUMMARY opens the summary screen over the boxes", boxes.viewing() && matches!(team.mode, team_screen::Mode::Summary(_)), format!("{:?} viewing {}", team.mode, boxes.viewing()));
            shot(sm, &mut c, "box-summary-info");
            // The picture is taken at the end of a later frame: the next key waits for it.
            sm.step = 1366;
            sm.since = Some(pressed_at);
        }
        1366 => {
            keys.press(KeyCode::ArrowRight);
            sm.step = 1364;
            sm.since = Some(pressed_at);
        }
        1364 => {
            sm.check("RIGHT turns the box summary to SKILLS, still over the boxes", boxes.viewing() && team.open && matches!(team.mode, team_screen::Mode::Summary(1)), format!("{:?} viewing {} open {}", team.mode, boxes.viewing(), team.open));
            let (clear, why) = chart_clear();
            sm.check("the box's SKILLS: the text box leaves the EV chart whole", clear, why);
            shot(sm, &mut c, "box-summary-skills");
            sm.step = 1367;
            sm.since = Some(pressed_at);
        }
        1367 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 1365;
            sm.since = Some(pressed_at);
        }
        1365 => {
            sm.check("B closes the box's summary and the box is back where it was", !boxes.viewing() && boxes.open && boxes.cursor == super::boxes_screen::Place::Box(0), format!("viewing {} cursor {:?}", boxes.viewing(), boxes.cursor));
            sm.check("the START menu did not open over the boxes when the summary closed", !menu.open && boxes.open && !session.party_lent, format!("menu {}, lent {}", menu.open, session.party_lent));
            keys.press(KeyCode::ShiftLeft);
            sm.step = 137;
            sm.since = Some(pressed_at);
        }
        137 => {
            sm.check("B closes the BOXES and the POKeMON screen is back", !boxes.open && team.open, format!("boxes {}, team {}", boxes.open, team.open));
            keys.press(KeyCode::ShiftLeft);
            sm.step = 138;
            sm.since = Some(pressed_at);
        }
        138 => {
            keys.press(KeyCode::Backspace);
            sm.step = 120;
            sm.since = Some(pressed_at);
        }
        // Evolution (BL-3010): the Caterpie reaches level 7 as a battle would leave it; after the battle it
        // evolves into Metapod.
        120 => {
            let caterpie = session.data.ids["SPECIES_CATERPIE"];
            let Some(slot) = session.state.party.iter().position(|m| m.species == caterpie) else {
                sm.check("the quick start's team has a Caterpie to evolve", false, String::new());
                sm.step = 99;
                return;
            };
            let persistence::Session { data, state, .. } = &mut *session;
            let m = &mut state.party[slot];
            m.experience = data.experience[data.species[&caterpie].growth][7];
            let _ = m.recalculate(data);
            fight.evolve_after.push(slot);
            sm.step_frames = slot as u32;
            sm.step = 121;
            sm.since = Some(pressed_at);
        }
        // BL-3132: the scene runs on real time (HOLD_SECS, then the change), so wait for it to start, never a
        // frame count: 30 frames outlasted the 1.5 s hold below 20 frames a second (seen: 13 a second under load).
        121 if evo.run.is_none() => {}
        121 => {
            let ok = matches!(evo.run.as_ref().map(|r| r.phase), Some(evolution_screen::Phase::Hold(_))) && evo.shown.line.ends_with("is evolving!");
            sm.check("a Caterpie at level 7 starts evolving: What? ... is evolving!", ok, format!("{:?}", evo.shown));
            shot(sm, &mut c, "evolution");
            sm.step = 122;
            sm.since = Some(pressed_at);
        }
        // The hold and the change take 2.1 s of real time: wait for the scene, not for frames.
        122 if evo.run.as_ref().is_some_and(|r| r.phase != evolution_screen::Phase::Done) => {}
        122 => {
            let metapod = session.data.ids["SPECIES_METAPOD"];
            let ok = evo.run.as_ref().is_some_and(|r| r.phase == evolution_screen::Phase::Done) && session.state.party[sm.step_frames as usize].species == metapod && evo.shown.line.contains("evolved into METAPOD!");
            sm.check("it evolves: Metapod is on the team", ok, format!("{:?}, kind {}", evo.shown, session.state.party[sm.step_frames as usize].species));
            shot(sm, &mut c, "evolution-done");
            sm.step = 123;
            sm.since = Some(pressed_at);
        }
        123 => {
            keys.press(KeyCode::Space);
            sm.step = 124;
            sm.since = Some(pressed_at);
        }
        124 if evo.run.is_some() => {
            // The press came while the cry or the fanfare still sounded: the scene stays until the fanfare ends, then the next press ends it.
            eprintln!("evolution order: scene open at frame {}, fanfare playing {}", sound.sounds.frames60, sound.sounds.fanfare_waiting());
            if !sound.sounds.fanfare_waiting() {
                keys.press(KeyCode::Space);
            }
            sm.since = Some(pressed_at);
        }
        124 => {
            let fanfare = sound.sounds.waits.last().copied();
            eprintln!("evolution order: scene closed at frame {}, fanfare {:?}", sound.sounds.frames60, fanfare);
            sm.check("the scene closed after the fanfare ended", !sound.sounds.fanfare_waiting() && fanfare.is_some_and(|f| f.ended <= sound.sounds.frames60), format!("{fanfare:?}"));
            sm.check("A ends the scene", evo.run.is_none(), format!("{:?}", evo.run));
            // FireRed's sounds, in its order: the old kind's cry, the intro (263), the new kind's cry, the fanfare (259).
            use firered_native_prototype::sound::{CryMode, Request, song_number};
            let (old, new) = (session.data.ids["SPECIES_CATERPIE"], session.data.ids["SPECIES_METAPOD"]);
            let want = [Request::Cry { species: old, mode: CryMode::Normal, pan: 0 }, Request::Effect(song_number("MUS_EVOLUTION_INTRO").unwrap_or(0)), Request::Cry { species: new, mode: CryMode::Normal, pan: 0 }, Request::Fanfare(song_number("MUS_EVOLVED").unwrap_or(0))];
            sm.check("the evolution sounds come in FireRed's order", in_order(sound.sounds.requests(), &want), format!("{:?}", sound.sounds.requests()));
            sm.step = if sm.strip { 400 } else { 500 };
            sm.since = Some(pressed_at);
        }
        // A script's chooser (`special ChoosePartyMon`, as Daisy's grooming asks it): the screen opens as FireRed's chooser, "Choose a
        // POKéMON.", no card menu; Down and A answer slot 2 in VAR_0x8004; opened again, B answers SLOT_CANCEL (7).
        500 => {
            team.open_for_choice();
            sm.step = 501;
            sm.since = Some(pressed_at);
        }
        501 => {
            let a_choose = shown.prompts.iter().any(|(_, a)| a == "CHOOSE");
            sm.check("the script's chooser: the team opens with FireRed's line and no card menu", team.open && team.mode == team_screen::Mode::Choose && team.cursor == 0 && shown.help == "Choose a POKéMON." && a_choose, format!("{:?}, help {:?}, prompts {:?}", team.mode, shown.help, shown.prompts));
            shot(sm, &mut c, "party-chooser");
            sm.then_press = Some(KeyCode::ArrowDown);
            sm.step = 502;
            sm.since = Some(pressed_at);
        }
        502 => {
            keys.press(KeyCode::Space);
            sm.step = 503;
            sm.since = Some(pressed_at);
        }
        503 => {
            let answer = session.state.events.var_get(0x8004).unwrap_or(99);
            sm.check("A on slot 2 answers it in VAR_0x8004 and closes the screen", !team.open && answer == 1, format!("open {}, VAR_0x8004 {answer}", team.open));
            team.open_for_choice();
            sm.step = 504;
            sm.since = Some(pressed_at);
        }
        504 => {
            keys.press(KeyCode::ShiftLeft);
            sm.step = 505;
            sm.since = Some(pressed_at);
        }
        505 => {
            let answer = session.state.events.var_get(0x8004).unwrap_or(99);
            sm.check("B answers SLOT_CANCEL (7) and closes the screen", !team.open && answer == 7, format!("open {}, VAR_0x8004 {answer}", team.open));
            sm.step = 506;
            sm.since = Some(pressed_at);
        }
        // An in-game trade through the script (REYLEY's, Route 2's house: A on him starts `Route2_House_EventScript_Reyley`): an ABRA is
        // put in the team's last place, the script asks (YES), the chooser opens (the ABRA's card, A), the scene runs; six stills in
        // FireRed's order of lines; A ends the last line and the MIMIEN stands in the ABRA's place; the script goes on to its flag.
        506 => {
            let persistence::Session { data, state, .. } = &mut *session;
            match firered_native_prototype::encounter::create_land_mon(data, state, "ABRA", 8) {
                Ok(abra) if !state.party.is_empty() => {
                    sm.trade_slot = state.party.len() - 1;
                    state.party[sm.trade_slot] = abra;
                    s.game.pending_script = Some(("Route2_House_EventScript_Reyley".into(), "REYLEY".into()));
                    s.game.script_locked = true;
                    // The story's scripts are off in a test run's settings (a script's start is then held back): the trade is a script.
                    prefs.field_scripts = true;
                    prefs.actor_scenes = true;
                    sm.strip_shot = 0;
                    sm.step = 507;
                }
                _ => {
                    sm.check("an ABRA to trade", false, String::new());
                    sm.step = if sm.lesson { 420 } else { 99 };
                }
            }
            sm.since = Some(pressed_at);
        }
        507 => {
            // The script's chooser: down to the ABRA's card, A.
            if team.open && team.mode == team_screen::Mode::Choose {
                keys.press(if team.cursor != sm.trade_slot { KeyCode::ArrowDown } else { KeyCode::Space });
                sm.since = Some(pressed_at);
                return;
            }
            let Some(run) = evo.run.clone() else {
                // The script's lines and its YES / NO answer with A; once the scene has been, the script ends on its own.
                if sm.strip_shot == 0 || s.game.script_locked || s.game.dialogue.is_some() {
                    // The script's lines and its YES / NO, answered when the field waits for a button (FieldScreen::waits_for_button).
                    if field.waits_for_button() {
                        keys.press(KeyCode::Space);
                        sm.since = Some(pressed_at);
                    }
                    return;
                }
                let mr_mime = session.data.ids["SPECIES_MR_MIME"];
                let got = session.state.party.get(sm.trade_slot);
                let count = trade_stills(super::trade_scene::mode()).0.len() + 1;
                sm.check("the trade's stills were all taken", sm.strip_shot == count, format!("{} stills of {count}", sm.strip_shot));
                sm.check(
                    "the Pokemon in the sent one's place is the table's MIMIEN, not the player's, at friendship 70, and the script set its flag",
                    got.is_some_and(|m| m.species == mr_mime && m.nickname.as_deref() == Some("MIMIEN") && m.ot_name.as_deref() == Some("REYLEY") && m.friendship == 70 && session.state.is_other_trainer(m))
                        && session.state.events.flag_get(0x248),
                    format!("{:?}", got.map(|m| (m.species, m.nickname.clone(), m.ot_name.clone(), m.friendship))),
                );
                sm.step = 5080;
                sm.since = Some(pressed_at);
                return;
            };
            let (times, lines) = trade_stills(evolution_screen::trade_mode(&run));
            let due = match run.phase {
                evolution_screen::Phase::Hold(t) => sm.strip_shot < times.len() && t >= times[sm.strip_shot],
                evolution_screen::Phase::Done => sm.strip_shot == times.len(),
                _ => false,
            };
            if due {
                let want = lines[sm.strip_shot];
                sm.check(&format!("trade still {}: FireRed's line", sm.strip_shot + 1), (if want.is_empty() { evo.shown.line.is_empty() } else { evo.shown.line.contains(want) }), format!("{:?} for {want:?}", evo.shown.line));
                if sm.strip_shot == times.len() {
                    let old = session.state.party.get(sm.trade_slot).map(|m| m.species);
                    sm.check("the last line waits for A with the sent Pokemon still in the team", old == Some(session.data.ids["SPECIES_ABRA"]), format!("{old:?}"));
                }
                shot(sm, &mut c, &format!("trade-{}", sm.strip_shot + 1));
                sm.strip_shot += 1;
                // The last still is taken before A ends the scene (the step waits for the still).
                sm.since = Some(pressed_at);
                return;
            }
            // A ends the last line. Between stills the step looks every frame and sets no wait, so the scene's clock runs (`hold_scene`).
            if matches!(run.phase, evolution_screen::Phase::Done) && sm.strip_shot == times.len() + 1 {
                keys.press(KeyCode::Space);
                sm.since = Some(pressed_at);
            }
        }
        // D-566, an in-game trade of a BOXED Pokemon through the real path (Vermilion's ELYSSA wants a SPEAROW for her FARFETCH'D): a SPEAROW is
        // put in box 1's last place, the script asks (YES), X on the chooser opens the boxes, A on the SPEAROW chooses it, the scene runs,
        // A ends it: the FARFETCH'D sits in that box place, the party is as it was, and the trade's flag is set.
        5080 => {
            let persistence::Session { data, state, .. } = &mut *session;
            match firered_native_prototype::encounter::create_land_mon(data, state, "SPEAROW", 9) {
                Ok(spearow) => {
                    state.storage.boxes[0][29] = Some(firered_native_prototype::core::BoxPokemon::from(spearow));
                    sm.trade_slot = state.party.len();
                    s.game.pending_script = Some(("VermilionCity_House2_EventScript_Elyssa".into(), "ELYSSA".into()));
                    s.game.script_locked = true;
                    prefs.field_scripts = true;
                    prefs.actor_scenes = true;
                    sm.strip_shot = 0;
                    sm.step_frames = 0;
                    sm.step = 5081;
                }
                Err(e) => {
                    sm.check("a SPEAROW to box", false, e);
                    sm.step = if sm.lesson { 420 } else { 99 };
                }
            }
            sm.since = Some(pressed_at);
        }
        5081 => {
            // The boxes, opened by the chooser: the cursor on the SPEAROW, A.
            if boxes.open && boxes.choosing {
                boxes.box_id = 0;
                boxes.cursor = super::boxes_screen::Place::Box(29);
                keys.press(KeyCode::Space);
                sm.since = Some(pressed_at);
                return;
            }
            if team.open && team.mode == team_screen::Mode::Choose {
                sm.check("a trade's chooser offers the boxes (X BOXES)", team.trade_boxes && shown.prompts.iter().any(|(_, a)| a == "BOXES"), format!("{} {:?}", team.trade_boxes, shown.prompts));
                keys.press(KeyCode::KeyX);
                sm.since = Some(pressed_at);
                return;
            }
            if let Some(run) = evo.run.clone() {
                sm.strip_shot = 1;
                // Looked at every frame while it runs (no wait set, so its clock runs: `hold_scene`); A once it is done.
                if matches!(run.phase, evolution_screen::Phase::Done) {
                    keys.press(KeyCode::Space);
                    sm.since = Some(pressed_at);
                }
                return;
            }
            if sm.strip_shot == 0 || s.game.script_locked || s.game.dialogue.is_some() {
                if field.waits_for_button() {
                    keys.press(KeyCode::Space);
                    sm.since = Some(pressed_at);
                }
                return;
            }
            let farfetchd = session.data.ids["SPECIES_FARFETCHD"];
            let boxed = session.state.storage.boxes[0][29].clone().and_then(|b| b.into_pokemon(&session.data).ok());
            sm.check(
                "the boxed SPEAROW is traded in its place: the FARFETCH'D sits in box 1's last place, the trade's flag is set",
                boxed.as_ref().is_some_and(|m| m.species == farfetchd && session.state.is_other_trainer(m)) && session.state.events.flag_get(0x24D),
                format!("{:?}", boxed.map(|m| (m.species, m.nickname.clone()))),
            );
            sm.check("the party is as it was: no one came in, no one left", session.state.party.len() == sm.trade_slot && !session.state.party.iter().any(|m| m.species == farfetchd), format!("{} in the party", session.state.party.len()));
            sm.check("the save holds it as one step", s.game.dialogue.is_none() && session.snapshot(&s.game).is_ok(), String::new());
            sm.step = if sm.lesson { 420 } else { 99 };
            sm.since = Some(pressed_at);
        }
        // A on a person runs that person's own script (BL-3248, rule 16): from the real A key (Space) through the key table and the field's update
        // to the person's script label having started. Nothing is named: the first people of the world's maps that have a script and no service.
        420 => {
            sm.a_cases.clear();
            sm.a_try = 0;
            'maps: for m in &s.world.maps {
                for n in m.npcs.iter().filter(|n| !n.script.is_empty() && m.service(n).is_none() && n.graphics != "OBJ_EVENT_GFX_MOM") {
                    if m.npcs.iter().filter(|o| o.at == n.at).count() != 1 {
                        continue;
                    }
                    for d in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                        let (from, face) = (firered_native_prototype::Cell(n.at.0 + d.0, n.at.1 + d.1), firered_native_prototype::Cell(-d.0, -d.1));
                        sm.a_cases.push((m.id.clone(), from, face, n.script.clone()));
                    }
                    if sm.a_cases.len() >= 48 {
                        break 'maps;
                    }
                }
            }
            sm.step = 421;
        }
        421 => {
            let Some((map, from, face, _)) = sm.a_cases.get(sm.a_try).cloned() else {
                sm.check("A on a person runs that person's own script (a real A press, the key table, the field's update)", false, format!("none of {} places worked", sm.a_cases.len()));
                prefs.field_scripts = false;
                sm.step = 410;
                return;
            };
            s.game.dialogue = None;
            s.game.script_locked = false;
            s.game.pending_script = None;
            // The story's scripts are off in a test run's settings: with them off a person says lines and runs no script.
            prefs.field_scripts = true;
            s.place(&map, from, Some(face));
            sm.step = 422;
            sm.since = Some(pressed_at);
        }
        422 => {
            keys.press(KeyCode::Space);
            sm.step = 423;
            sm.since = Some(pressed_at);
        }
        423 => {
            let script = sm.a_cases[sm.a_try].3.clone();
            if field.script_label == script {
                let map = sm.a_cases[sm.a_try].0.clone();
                sm.check("A on a person runs that person's own script (a real A press, the key table, the field's update)", true, format!("{map}: {script}"));
                field.abandon(&mut s, &mut session.state);
                prefs.field_scripts = false;
                sm.step = 410;
            } else {
                sm.a_try += 1;
                sm.step = 421;
            }
        }
        // The old man's lesson (BL-3248): the script from his offer to the TEACHY TV, with the battle between.
        // The player's party, bag, POKeDEX, money and counters are the same after it but for what the script itself sets.
        410 => {
            sm.lesson_before = Some(session.state.clone());
            sm.lesson_lines.clear();
            sm.lesson_stills = 0;
            sm.lesson_battle = false;
            let started = super::field_screen::begin_script_for_smoke("ViridianCity_EventScript_TutorialStart", &mut field, &mut s);
            sm.check("the old man's script starts", started.is_ok(), format!("{started:?}"));
            sm.step = if started.is_ok() { 411 } else { 99 };
            sm.since = Some(pressed_at);
        }
        411 => {
            if fight.active {
                sm.lesson_battle = true;
                sm.lesson_lines = director.player.shown.clone();
                // The lesson's stills, each once: the first line, the menu line, the old man at his throw, the ball in flight, on
                // the ground, and "Gotcha!".
                use super::battle_director::Ball;
                let last = director.player.shown.last().cloned().unwrap_or_default();
                // (The close shot's still waits for the ball's Fall clip to end: the clip starts the ball high above the ground, far above the
                // shot, and drops it into frame; at its first frame the shot shows bare ground. The frame the first shake begins, the director's
                // Rock(0) clip after the Fall beat ends, is the ball settled in view.)
                let stills: [(u32, &str, bool); 6] = [
                    (1, "a-appeared", last.starts_with("Wild ") && director.player.fx.is_none()),
                    (2, "b-menu", fight.demo.as_ref().is_some_and(|d| d.highlight) && fight.bag.is_none() && last.starts_with("What will the")),
                    (4, "c-bag", fight.bag.as_ref().is_some_and(|b| b.pocket == 2 && b.cursors[2] == 0) && fight.demo.is_some()),
                    (8, "d-throw", matches!(director.player.ball, Some(Ball::Flying(k)) if k > 0.4)),
                    (16, "e-close-shot", director.player.view == Some(super::battle_director::View::Ball) && matches!(director.player.ball, Some(Ball::Resting(_))) && matches!(director.player.ball_clip, Some((super::battle_director::BallClip::Rock(0), _)))),
                    (32, "f-gotcha", last.starts_with("Gotcha!")),
                ];
                for (bit, name, now) in stills {
                    if now && sm.lesson_stills & bit == 0 {
                        sm.lesson_stills |= bit;
                        shot(sm, &mut c, &format!("lesson-{name}"));
                    }
                }
                return;
            }
            // The script's own lines, passed as a player passes them.
            if field.active() || s.game.dialogue.is_some() {
                if field.waits_for_button() {
                    keys.press(KeyCode::Space);
                    sm.since = Some(pressed_at);
                }
                return;
            }
            sm.step = 412;
            sm.since = Some(pressed_at);
        }
        412 => {
            let lines = sm.lesson_lines.clone();
            let has = |t: &str| lines.iter().any(|l| l.contains(t));
            sm.check("the lesson is a battle: WEEDLE appears, the old man chooses and uses a POKe BALL, it is caught", sm.lesson_battle && has("Wild WEEDLE appeared!") && has("What will the") && has("The old man used") && has("BALL") && has("Gotcha!"), format!("{lines:?}"));
            sm.check("no Pokemon of the player's was sent out in it", !lines.iter().any(|l| l.starts_with("Go! ")), format!("{lines:?}"));
            let bits = [(1u32, "a-appeared"), (2, "b-menu"), (4, "c-bag"), (8, "d-throw"), (16, "e-close-shot"), (32, "f-gotcha")];
            let missing: Vec<&str> = bits.iter().filter(|(bit, _)| sm.lesson_stills & bit == 0).map(|(_, n)| *n).collect();
            sm.check("every still of the lesson was taken", missing.is_empty(), format!("not taken: {missing:?}"));
            sm.check("the battle is over and the lesson is gone from the screen", !fight.active && fight.demo.is_none(), format!("active {}", fight.active));
            // The state the script itself sets: the scene variable (VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN = 2) and the TEACHY TV.
            let persistence::Session { data, state, .. } = &mut *session;
            // VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN is 0x4051 (include/constants/vars.h 133): the script runs on numbers.
            let (scene, tv) = (Ok::<u16, String>(0x4051), data.id("ITEM_TEACHY_TV"));
            sm.check("the script's variable and item are known", scene.is_ok() && tv.is_ok(), format!("{scene:?} {tv:?}"));
            if let (Some(mut expected), Ok(scene), Ok(tv)) = (sm.lesson_before.take(), scene, tv) {
                let firered_native_prototype::core::State { events, bag, .. } = &mut expected;
                let set = events.var_set(scene, 2);
                let gave = bag.add(data, events, tv, 1);
                sm.check("the script's own changes can be made on the state before", set.is_ok() && gave, format!("{set:?} {gave}"));
                let (a, b) = (serde_json::to_value(&expected).unwrap_or_default(), serde_json::to_value(&*state).unwrap_or_default());
                let mut diffs = Vec::new();
                json_diff("state", &a, &b, &mut diffs);
                // The play clock and the day's clock run on while the lesson plays: they are time, not the player's state.
                diffs.retain(|d| !d.starts_with("state.play_seconds") && !d.starts_with("state.day_time"));
                sm.check("nothing of the player's changed but what the script sets (party, bag, POKeDEX, money, counters)", diffs.is_empty(), format!("{diffs:?}"));
                sm.check("the TEACHY TV was given and the scene is over", state.events.var_get(scene).is_ok_and(|v| v == 2) && state.bag.has(data, tv, 1), String::new());
            }
            sm.step = 99;
        }
        // The evolution scene's pictures (--evolution-strip): each case puts its kind at the level it evolves at, then one
        // picture per step of the scene's table (a to g); the last case is stopped by a tap of B in the white.
        400 => {
            let Some(&(from, _, level, _)) = STRIP.get(sm.strip_case) else {
                sm.step = if sm.lesson { 420 } else { 99 };
                return;
            };
            let persistence::Session { data, state, .. } = &mut *session;
            let id = data.ids[from];
            let m = &mut state.party[0];
            m.species = id;
            m.nickname = None;
            m.experience = data.experience[data.species[&id].growth][level];
            let _ = m.recalculate(data);
            m.hp = 1;
            fight.evolve_after.push(0);
            sm.strip_shot = 0;
            sm.step = 401;
            sm.since = Some(pressed_at);
        }
        401 if evo.run.is_none() => {}
        401 => {
            sm.step = 402;
            sm.since = Some(pressed_at);
        }
        402 => {
            let (from, into, _, stop) = STRIP[sm.strip_case];
            let Some(run) = evo.run.as_ref() else {
                // The scene is over: the next case.
                sm.check(&format!("{from} to {into}: every step of the scene was pictured"), sm.strip_shot >= if stop { 3 } else { 7 }, format!("{} pictures", sm.strip_shot));
                if stop {
                    // A stop: the old kind's cry, the intro, the intro stopped, and the old kind's cry again.
                    use firered_native_prototype::sound::{CryMode, Request, song_number};
                    let old = session.data.ids[from];
                    let n = song_number("MUS_EVOLUTION_INTRO").unwrap_or(0);
                    let cry = Request::Cry { species: old, mode: CryMode::Normal, pan: 0 };
                    let want = [cry.clone(), Request::Effect(n), Request::Stop(n), cry];
                    sm.check("a stopped evolution stops its sound and cries the old kind again", in_order(sound.sounds.requests(), &want), format!("{:?}", sound.sounds.requests().len()));
                }
                sm.strip_case += 1;
                sm.step = 400;
                sm.since = Some(pressed_at);
                return;
            };
            let phase = run.phase;
            if let Some(label) = strip_due(stop, sm.strip_shot, phase) {
                let kind = from.trim_start_matches("SPECIES_").to_lowercase(); // not-a-kind-key: a picture file's name
                let name = if stop { format!("evo-stop-{kind}-{label}") } else { format!("evo-{kind}-{label}") };
                // Each picture is of the step the table names for its moment.
                if let (false, evolution_screen::Phase::Hold(t)) = (stop, phase) {
                    use evolution_screen::Step::*;
                    let want = [Start, Charge, White, Ball, Burst, Reveal][sm.strip_shot];
                    sm.check(&format!("{kind}: picture {label} is of the {want:?} step"), evolution_screen::step_at(t) == want, format!("at {t:.2} s: {:?}", evolution_screen::step_at(t)));
                }
                shot(sm, &mut c, &name);
                sm.strip_shot += 1;
                // The tap that stops it, once the white is on (the stop cases' first picture).
                if stop && sm.strip_shot == 1 {
                    sm.then_press = Some(KeyCode::ShiftLeft);
                }
                sm.since = Some(pressed_at);
                return;
            }
            // The end of the scene: A closes the line that waits (the last picture is taken first).
            let waits = matches!(phase, evolution_screen::Phase::Done | evolution_screen::Phase::Stopped);
            if waits && sm.strip_shot >= if stop { 3 } else { 7 } {
                keys.press(KeyCode::Space);
                sm.since = Some(pressed_at);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{held_down_passes, hold_is_over, track_cursor};

    /// Plays step 12's frames: the cursor the game shows on each frame, from the one seen when Down went down.
    fn hold(start: usize, frames: &[usize]) -> u32 {
        let (mut seen, mut moves) = (start, 0);
        for c in frames {
            track_cursor(&mut seen, &mut moves, *c);
        }
        moves
    }

    /// BL-3111: a repeat that wraps the cursor past the last slot (2 -> 3, 4, 5, 0) is counted move by move, never read from a final slot.
    #[test]
    fn a_hold_that_wraps_the_cursor_still_counts_its_moves() {
        let mut frames = vec![3; 24];
        frames.extend([4, 4, 5, 0]);
        assert_eq!(hold(2, &frames), 4);
        assert!(held_down_passes(true, hold(2, &frames)));
    }

    /// The hold ends on the game's own repeat, or when the game no longer holds Down (no repeat will come); the press alone is one
    /// move and does not pass.
    #[test]
    fn the_hold_ends_on_the_game_s_repeat() {
        assert_eq!(hold(2, &[3; 24]), 1);
        assert!(!hold_is_over(false, true), "Down held by the game, its repeat not come yet: the hold goes on");
        assert!(hold_is_over(true, true), "the game's repeat came");
        assert!(hold_is_over(false, false), "the game does not hold Down: no repeat will come, the moves decide");
        assert!(!held_down_passes(true, 1) && held_down_passes(true, 2));
    }

    /// It cannot pass by accident: a cursor that never moves fails, whatever its slot; a player who moved fails.
    #[test]
    fn no_move_or_a_moving_player_fails() {
        // A cursor that never moves counts no move, however many frames go by; once the game's repeat has come it fails.
        let mut never = (3, 0);
        for _ in 1..=3_000 {
            track_cursor(&mut never.0, &mut never.1, 3);
        }
        assert_eq!(never.1, 0);
        assert!(!held_down_passes(true, 0));
        assert!(!held_down_passes(false, 4));
    }
}