//! `--service-smoke` (BL-2861 T6, decision D-41), hidden and silent, with the story scripts off:
//! - a hurt team healed by the Viridian Pokemon Center nurse across her counter (her original script:
//!   the yes/no, the heal), which also makes that Center the wake-up place;
//! - healed again by Mom at home, which makes home the wake-up place (BL-2959);
//! - Poke Balls topped up to 10 by the Viridian Mart clerk across the counter, then "plenty" at 10,
//!   and the clerk reached across the counter in free movement too;
//! - a loss (the whiteout itself) waking the player at the last Center used, where the nurse plays FireRed's
//!   after-whiteout scene (BL-2959).
//!
//! The nurse's healing is a scene (BL-3194, heal_screen.rs): the hurt team is three, each caught in another kind of
//! ball; the run checks the lines in FireRed's order, the balls, their models, the glow and the nurse's turn and bow,
//! that the team is healed only when the scene is over, and takes the strip heal-0.png to heal-8.png.
//!
//! Pictures service-nurse.png, service-mom.png, service-clerk.png, service-wake.png next to the exe;
//! the result to service-smoke-result.json; exit 1 on failure.
use super::{Hud, Preferences, Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    Nurse,
    Pc,
    Mom,
    Clerk,
    ClerkAgain,
    ClerkFree,
    Wake,
    /// CUT (0.12.0): A on Vermilion's tree, YES, the scene, the tree gone, back with the map entered again.
    Cut,
    /// The S.S. ANNE sails (0.13.0, `--anne-only`): the player comes out of the ship onto the harbour and the strip of the departure.
    Anne,
    /// A REPEL used from the BAG (0.13.0, `--repel-only`): the START MENU, the BAG, USE, and its line.
    Repel,
    Done,
}

#[derive(Resource, Default)]
pub(super) struct ServiceSmoke {
    /// The CUT stage: its step, the strip's pictures taken (a bit each) and whether the scene was seen.
    cut: u8,
    /// `--cut-only` (with `--field-scripts --actor-scenes`, a Story game): only the CUT stage runs; the services run with the
    /// story scripts off and have no trees.
    cut_only: bool,
    cut_shots: u8,
    cut_seen: bool,
    /// `--anne-only` and `--repel-only` (with `--field-scripts --actor-scenes`): only that stage runs, as `--cut-only` does CUT.
    anne_only: bool,
    repel_only: bool,
    /// The ANNE stage: its step, the frames the departure has been running and the strip's pictures taken (a bit each).
    anne: u8,
    anne_active: u32,
    anne_shots: u8,
    /// The REPEL stage: its step, the frames to wait before the next key and whether the line was seen (and shot).
    repel: u8,
    repel_wait: u32,
    repel_seen: bool,
    result: Option<PathBuf>,
    stage: Stage,
    /// Frames in this stage.
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    talked: bool,
    talk_at: u32,
    healed_at: Option<u32>,
    shot_taken: bool,
    /// The healing scene (BL-3194): the strip's pictures taken, the team healed while it still played, and the scene's frames seen.
    heal_shots: usize,
    /// The bows seen (the nurse's Movement_Bow), the frame the last began and the pictures taken of it (her Bow clip, 0.4 s).
    bows_shot: u32,
    bow_from: Option<u32>,
    bow_taken: u32,
    /// The bows played on her model (the Bow clip, once each).
    bows_played: u32,
    healed_in_scene: bool,
    /// FireRed's line stayed in the box through the effect, and its picture (taken with the panels shown) was taken.
    line_up: bool,
    line_shot: bool,
    scene_frames: u64,
    /// The nurse's question with its answers in the prompt bar, as shown (D-103 follow-up).
    choice_bar: Option<String>,
    /// The frame the Route 1 sign's text was put up (Y-16's picture of a sign in the field's text box).
    sign_at: Option<u32>,
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl ServiceSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), cut_only: std::env::args().any(|a| a == "--cut-only"), anne_only: std::env::args().any(|a| a == "--anne-only"), repel_only: std::env::args().any(|a| a == "--repel-only"), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[service-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.talked = false;
        self.healed_at = None;
        self.shot_taken = false;
        self.lines.clear();
    }
}

/// The frames of the heal effect (sixtieths from its start) the strip is taken at: each ball put down, the light's start,
/// the pulses, the last flash and the end, for a team of three (the jingle starts at 82, the balls go at 232).
const HEAL_SHOTS: [u64; 9] = [10, 30, 55, 90, 106, 138, 205, 225, 240];

fn balls(session: &persistence::Session) -> u16 {
    let ball = session.data.ids["ITEM_POKE_BALL"];
    session
        .data
        .pocket(ball)
        .and_then(|p| session.state.bag.pockets[p].iter().find(|s| s.item == ball))
        .map_or(0, |s| s.quantity)
}

fn hurt(session: &mut persistence::Session) {
    for m in &mut session.state.party {
        m.hp = 1;
    }
}

fn healed(session: &persistence::Session) -> bool {
    !session.state.party.is_empty() && session.state.party.iter().all(|m| m.hp == m.stats[0])
}

/// The balls the team of the run was caught in (item numbers): three by default (POKe, GREAT, ULTRA); `--service-smoke-team N` makes
/// the team N (1 to 6) for the pictures of one and of six balls on the machine.
fn team_balls() -> Vec<u16> {
    let args: Vec<String> = std::env::args().collect();
    let n = args.iter().position(|a| a == "--service-smoke-team").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<usize>().ok()).unwrap_or(3).clamp(1, 6);
    [4, 3, 2, 1, 12, 4][..n].to_vec()
}

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<ServiceSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    hud: Query<&Text, With<Hud>>,
    mut exit: MessageWriter<AppExit>,
    field_hud: Res<super::field_hud::FieldHud>,
    heal: Res<super::heal_screen::Heal>,
    mut view: ResMut<super::world_shots::ViewOverride>,
    catalog: Res<super::models::Catalog>,
    boxes: Res<super::boxes_screen::BoxesScreen>,
    sound: Res<super::sound_device::SoundPlayer>,
    (texts, window, people, menu, bag, mut vtime, loading): (Query<(&Text, &ComputedNode, &bevy::ui::UiGlobalTransform)>, Query<&Window, With<bevy::window::PrimaryWindow>>, Query<&super::models::Character>, Res<super::start_menu::StartMenu>, Res<super::bag_screen::BagScreen>, ResMut<Time<Virtual>>, super::smoke_clock::Loading),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.stage == Stage::Done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Digit1, KeyCode::Space, KeyCode::ArrowDown, KeyCode::ShiftLeft] {
        keys.release(k);
    }
    let text = hud.single().map(|t| t.0.clone()).unwrap_or_default();
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).cloned().unwrap_or_default().replace('\n', " ");
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut ServiceSmoke, c: &mut Commands, name: &str| {
        if !sm.shot_taken {
            crate::flat_check::shoot_screen(c, path.with_file_name(format!("{name}.png")));
            sm.shots.push(format!("{name}.png"));
            sm.shot_taken = true;
        }
    };
    // Through a conversation: answer yes, move the text on every 20 frames.
    let talking = field.active() || s.game.dialogue.is_some() || s.game.script_locked;
    let converse = |keys: &mut ButtonInput<KeyCode>, field: &field_screen::Field, t: u32| {
        if t % 20 == 0 {
            keys.press(if field.wants_choice() && field.choice().is_some_and(|l| l.direct_keys()) { KeyCode::Digit1 } else { KeyCode::Space });
        }
    };
    if sm.frames > 30_000 {
        let stage = sm.stage;
        sm.check("finishes in time", false, format!("stopped in {stage:?}"));
        sm.stage = Stage::Wake;
        sm.t = 1_000_000;
    }
    match sm.stage {
        Stage::Starter if sm.cut_only || sm.anne_only || sm.repel_only => {
            // A Story game's first Pokemon, as the player has by Vermilion; the proof starts at A on the tree.
            if session.state.party.is_empty() {
                let persistence::Session { data, state, .. } = &mut *session;
                let id = data.ids["SPECIES_BULBASAUR"];
                if let Ok(mon) = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, id, 20, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id) {
                    state.party.push(mon);
                }
            }
            if sm.t > 30 {
                sm.next(if sm.anne_only {
                    Stage::Anne
                } else if sm.repel_only {
                    Stage::Repel
                } else {
                    Stage::Cut
                });
            }
        }
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            if sm.t < 30 {
                return;
            }
            session.state.respawn = 1;
            // `--service-smoke-map <map>` stands the run at another Center's counter (the nurse is at (7, 2) in Viridian's and Pewter's).
            let args: Vec<String> = std::env::args().collect();
            let center = args.iter().position(|a| a == "--service-smoke-map").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "viridian_center".into());
            s.place(&center, Cell(7, 4), Some(Cell(0, -1)));
            // A team of three, each caught in another ball: POKe BALL, GREAT BALL, ULTRA BALL (item numbers 4, 3, 2).
            let first = session.state.party[0].clone();
            session.state.party.truncate(1);
            for ball in team_balls().into_iter().skip(1) {
                let mut mon = first.clone();
                mon.poke_ball = ball;
                session.state.party.push(mon);
            }
            session.state.party[0].poke_ball = 4;
            hurt(&mut session);
            sm.next(Stage::Nurse);
        }
        // Across the counter: Space on the counter tile talks to the nurse behind it.
        Stage::Nurse => {
            // The people's and the balls' models are brought in as the room is entered; a player takes seconds to reach the counter.
            if sm.t < 300 {
                return;
            }
            if !sm.talked {
                keys.press(KeyCode::Space);
                sm.talked = true;
                sm.talk_at = sm.t;
                return;
            }
            if healed(&session) && sm.healed_at.is_none() {
                sm.healed_at = Some(sm.t);
            }
            // The scene: the strip of pictures at these frames of the effect, and the team healed while it played.
            // The pictures of the strip look at the machine close; the camera is the room's again when the scene is over.
            // (The panels are shown for the one picture of the line that stays up.)
            p.hud_hidden = sound.sounds.heal_frame().is_some_and(|f| !(118..=130).contains(&f));
            if let Some(f) = sound.sounds.heal_frame() {
                let said = s.game.dialogue.as_ref().is_some_and(|d| d.1.iter().any(|l| l.contains("I'll take your")));
                sm.line_up |= said && f >= 100 && field_hud.shown.prompts.is_empty();
                if said && (122..=130).contains(&f) && !sm.line_shot {
                    crate::flat_check::shoot_screen(&mut c, path.with_file_name("heal-line.png"));
                    sm.shots.push("heal-line.png".into());
                    sm.line_shot = true;
                }
            }
            if let Some(f) = sound.sounds.heal_frame() {
                sm.scene_frames = sm.scene_frames.max(f);
                sm.healed_in_scene |= healed(&session);
                if sm.heal_shots < HEAL_SHOTS.len() && f >= HEAL_SHOTS[sm.heal_shots] {
                    crate::flat_check::shoot_screen(&mut c, path.with_file_name(format!("heal-{}.png", sm.heal_shots)));
                    sm.shots.push(format!("heal-{}.png", sm.heal_shots));
                    sm.heal_shots += 1;
                }
            }
            // Her bow: a picture every six frames from its beginning (bow-N-K.png).
            if heal.seen.bows > sm.bows_shot {
                sm.bows_shot = heal.seen.bows;
                sm.bow_from = Some(sm.t);
                sm.bow_taken = 0;
            }
            sm.bows_played = sm.bows_played.max(people.iter().map(|c| c.bows_played()).max().unwrap_or(0));
            // The bow is pictured close: the room's camera looks at her, a few cells high (the same hook as the healing strip's).
            if sm.bow_from.is_some() && sm.bow_taken < 5 {
                if let Some(([x, z], _)) = field.actors.displayed(field.selected_person()) {
                    view.frame = Some((Vec3::new(x, 0.9, z), 2.2));
                }
            }
            if let Some(from) = sm.bow_from {
                if sm.bow_taken < 5 && sm.t >= from + 12 * sm.bow_taken.min(4) - u32::from(sm.bow_taken == 4) {
                    let name = format!("bow-{}-{}.png", sm.bows_shot, sm.bow_taken);
                    crate::flat_check::shoot_screen(&mut c, path.with_file_name(name.clone()));
                    sm.shots.push(name);
                    sm.bow_taken += 1;
                }
            }
            // The text after the heal stays up until its picture is taken.
            let hold = (sm.healed_at.is_some_and(|h| sm.t < h + 90) && !sm.shot_taken) || (sm.bow_from.is_some() && sm.bow_taken < 5);
            if sm.healed_at.is_some_and(|h| sm.t > h + 20) && s.game.dialogue.is_some() {
                shot(sm, &mut c, "service-nurse");
            }
            // The question, once its answers are drawn in the bar and away from an answer's frame.
            if field.wants_choice() && sm.choice_bar.is_none() && sm.t % 20 == 10 && field_hud.shown.prompts.iter().any(|x| x.1 == "CHOOSE") {
                sm.choice_bar = Some(format!("{:?}; box: {text:?}", field_hud.shown.prompts));
                crate::flat_check::shoot_screen(&mut c, path.with_file_name("service-nurse-choice.png"));
                sm.shots.push("service-nurse-choice.png".into());
            }
            if talking && sm.t < 3000 {
                if !hold {
                    converse(&mut *keys, &*field, sm.t);
                }
                return;
            }
            // The talk starts on the next game tick: wait for it before judging.
            if sm.t < sm.talk_at + 40 {
                return;
            }
            let lines = sm.lines.clone();
            sm.check("the nurse is talked to across her counter, scripts off", !lines.is_empty() && !p.field_scripts, format!("{lines:?}"));
            let bar = sm.choice_bar.clone().unwrap_or_default();
            sm.check("the nurse's question: the list's keys in the prompt bar, the question still in the box", bar.contains("CHOOSE") && bar.contains("BACK") && !bar.contains("1: Yes") && !bar.ends_with("box: \"\""), bar);
            sm.check("the nurse heals the team", healed(&session), format!("{:?}", session.state.party.iter().map(|m| (m.hp, m.stats[0])).collect::<Vec<_>>()));
            // W-3 (Z3): her scene has FireRed's sounds, and her script waited exactly the fanfare's length by the game's own
            // clock: a ball sound for each Pokemon, then the heal fanfare, 160 sixtieths of a second to the step.
            {
                use firered_native_prototype::sound::{Request, song_number};
                let (ball, heal) = (song_number("SE_BALL").unwrap_or(0), song_number("MUS_HEAL").unwrap_or(0));
                let balls = sound.sounds.requests().iter().filter(|r| **r == Request::Effect(ball)).count();
                let fanfares = sound.sounds.requests().iter().filter(|r| **r == Request::Fanfare(heal)).count();
                let waited: Vec<u64> = sound.sounds.waits.iter().filter(|w| w.song == heal).map(|w| w.ended - w.started).collect();
                sm.check(
                    "the nurse's heal asks for a ball sound for each Pokemon and the heal fanfare, and the wait is its 160 sixtieths",
                    balls == session.state.party.len() && fanfares == 1 && waited == [160],
                    format!("{balls} balls for {} Pokemon, {fanfares} fanfares, waits {waited:?}", session.state.party.len()),
                );
            }
            // BL-3194: FireRed's words in FireRed's order; the scene seen, the team healed when it was over.
            {
                let all = sm.lines.join(" | ");
                let at = |needle: &str| all.find(needle);
                let order = ["Welcome to our", "I'll take your", "Thank you for waiting", "We hope to see you again"].map(at);
                sm.check(
                    "the nurse's lines come in FireRed's order: welcome, take your POKeMON, thank you for waiting, we hope to see you again",
                    order.iter().all(Option::is_some) && order.windows(2).all(|w| w[0] < w[1]),
                    all,
                );
                let seen = heal.seen.clone();
                // Each ball is its kind's model where the install has it, the POKe BALL's where it has not, a plain ball with neither.
                let want: Vec<Option<&str>> = team_balls()
                    .into_iter()
                    .map(|item| ["ball_poke", "ball_great", "ball_ultra", "ball_master", "ball_premier"][[4, 3, 2, 1, 12].iter().position(|i| *i == item).unwrap_or(0)])
                    .map(|kind| [kind, "ball_poke"].into_iter().find(|k| catalog.has(k)))
                    .collect();
                sm.check(
                    "the balls of the team are put on the machine, each the model of its kind (POKe, GREAT, ULTRA, MASTER, PREMIER)",
                    seen.started && seen.balls == want.len() && seen.keys == want,
                    format!("{seen:?}, wanted {want:?}"),
                );
                sm.check("the machine pulses and the balls glow", seen.glow > 0.9 && seen.pad > 0.4, format!("glow {} pad {}", seen.glow, seen.pad));
                sm.check(
                    "the nurse bows once and turns to the machine (her model is in the game)",
                    seen.bows == 1 && seen.person && seen.turned,
                    format!("model {} turned {} bows {}", seen.person, seen.turned, seen.bows),
                );
                sm.check(
                    "the bow is played once on her model (with the story scripts off the movement is not carried out: its 48 frames are the unit test's)",
                    sm.bows_played == 1,
                    format!("bows played {}", sm.bows_played),
                );
                sm.check(
                    "the scene lasts FireRed's 82 + 160 sixtieths and the team is healed only after it",
                    sm.scene_frames >= 82 + 159 && !sm.healed_in_scene && healed(&session),
                    format!("{} frames, healed during it: {}", sm.scene_frames, sm.healed_in_scene),
                );
                sm.check("the nurse's line stays up through the effect, as FireRed's script leaves it", sm.line_up && sm.line_shot, format!("up {} shot {}", sm.line_up, sm.line_shot));
                sm.check("the strip of pictures was taken", sm.heal_shots == HEAL_SHOTS.len(), format!("{} of {}", sm.heal_shots, HEAL_SHOTS.len()));
            }
            // The other stages are of a team of one (the PC will not take the last one).
            session.state.party.truncate(1);
            let map = s.world.respawn(session.state.respawn).map(|(m, _)| m).unwrap_or_else(|e| e);
            sm.check("healing at the nurse makes the Center the wake-up place", map == "viridian_center", format!("respawn {} -> {map}", session.state.respawn));
            // The Center's PC is above the tile left of the counter's end (BL-3011).
            s.place("viridian_center", Cell(11, 2), Some(Cell(0, -1)));
            sm.next(Stage::Pc);
        }
        // The PC: FireRed's line, then the boxes; with one Pokemon, DEPOSIT is refused with FireRed's line.
        Stage::Pc => {
            match sm.t {
                60 => keys.press(KeyCode::Space),
                90 => {
                    let line = s.game.dialogue.as_ref().map(|d| d.1.join(" ")).unwrap_or_default();
                    let want = format!("{} booted up the PC.", session.state.player_name());
                    sm.check("A at the Center's PC: the player's name booted up the PC.", line == want, format!("{line:?}"));
                    keys.press(KeyCode::Space);
                }
                120 => {
                    sm.check("then the BOXES open", boxes.open && boxes.shown.box_name == firered_native_prototype::core::firered_box_name(1), format!("open {}", boxes.open));
                    keys.press(KeyCode::Space);
                }
                // The actions are open: the picture, and every action above the help line (the release review).
                130 => {
                    shot(sm, &mut c, "service-pc");
                    let labels: Vec<String> = boxes.shown.actions.as_ref().map(|a| a.0.clone()).unwrap_or_default();
                    let height = window.single().map_or(720., |w| w.physical_height() as f32);
                    let scale = window.single().map_or(1., |w| w.scale_factor());
                    let help_top = height - (super::ui_tokens::HELP_BOTTOM + super::ui_tokens::HELP_H) * scale;
                    let bottoms: Vec<(String, f32)> = labels
                        .iter()
                        .filter_map(|l| texts.iter().find(|(t, _, _)| t.0 == *l).map(|(_, n, g)| (l.clone(), g.translation.y + n.size().y / 2.)))
                        .collect();
                    sm.check(
                        "every BOXES action is above the help line",
                        labels.len() == 3 && bottoms.len() == labels.len() && bottoms.iter().all(|(_, b)| *b <= help_top),
                        format!("help line top {help_top}; {bottoms:?}"),
                    );
                }
                140 => keys.press(KeyCode::ArrowDown),
                160 => keys.press(KeyCode::Space),
                180 => {
                    let one = session.state.party.len() == 1;
                    sm.check("the last Pokemon cannot be deposited: That's your last POKeMON!", one && boxes.shown.line == "That's your last POKéMON!", format!("party {}, line {:?}", session.state.party.len(), boxes.shown.line));
                    keys.press(KeyCode::ShiftLeft);
                }
                200 => keys.press(KeyCode::ShiftLeft),
                230 => {
                    sm.check("B closes the boxes and the field is back", !boxes.open, format!("open {}", boxes.open));
                    hurt(&mut session);
                    s.place("home", Cell(8, 5), Some(Cell(0, -1)));
                    sm.next(Stage::Mom);
                }
                _ => {}
            }
        }
        Stage::Mom => {
            if sm.t < 60 {
                return;
            }
            if !sm.talked {
                keys.press(KeyCode::Space);
                sm.talked = true;
                sm.talk_at = sm.t;
                return;
            }
            if healed(&session) && sm.healed_at.is_none() {
                sm.healed_at = Some(sm.t);
            }
            // The text after the heal stays up until its picture is taken.
            let hold = sm.healed_at.is_some_and(|h| sm.t < h + 90) && !sm.shot_taken;
            if sm.healed_at.is_some_and(|h| sm.t > h + 20) && s.game.dialogue.is_some() {
                shot(sm, &mut c, "service-mom");
            }
            if talking && sm.t < 3000 {
                if !hold {
                    converse(&mut *keys, &*field, sm.t);
                }
                return;
            }
            // The talk starts on the next game tick: wait for it before judging.
            if sm.t < sm.talk_at + 40 {
                return;
            }
            let lines = sm.lines.clone();
            sm.check("Mom heals the team, scripts off", healed(&session) && !lines.is_empty(), format!("{lines:?}"));
            let map = s.world.respawn(session.state.respawn).map(|(m, _)| m).unwrap_or_else(|e| e);
            sm.check("Mom makes home the wake-up place", map == "home", format!("respawn {} -> {map}", session.state.respawn));
            // Three balls left: the clerk tops them up to 10.
            let ball = session.data.ids["ITEM_POKE_BALL"];
            let have = balls(&session);
            {
                let persistence::Session { data, state, .. } = &mut *session;
                if let Some(slot) = data.pocket(ball).and_then(|p| state.bag.pockets[p].iter_mut().find(|s| s.item == ball)) {
                    slot.quantity = 3;
                } else {
                    let firered_native_prototype::core::State { bag, events, .. } = state;
                    let _ = bag.add(data, events, ball, 3);
                }
            }
            eprintln!("[service-smoke] balls before {have}, set to {}", balls(&session));
            s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
            sm.next(Stage::Clerk);
        }
        Stage::Clerk | Stage::ClerkAgain | Stage::ClerkFree => {
            if sm.t < 60 {
                return;
            }
            if !sm.talked {
                keys.press(KeyCode::Space);
                sm.talked = true;
                sm.talk_at = sm.t;
                return;
            }
            if s.game.dialogue.is_some() && sm.t > 80 && sm.stage == Stage::Clerk {
                shot(sm, &mut c, "service-clerk");
            }
            if talking && sm.t < 3000 {
                // Let the picture be taken before moving the text on.
                if sm.t > 110 {
                    converse(&mut *keys, &*field, sm.t);
                }
                return;
            }
            if sm.t < sm.talk_at + 40 {
                return;
            }
            let lines = sm.lines.join(" | ");
            let n = balls(&session);
            match sm.stage {
                Stage::Clerk => {
                    sm.check("the clerk tops Poke Balls up to 10 across the counter", n == 10 && lines.contains("You have 10 now"), format!("{n} balls; {lines}"));
                    s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
                    sm.next(Stage::ClerkAgain);
                }
                Stage::ClerkAgain => {
                    sm.check("at 10 the clerk says there are plenty", n == 10 && lines.contains("plenty"), format!("{n} balls; {lines}"));
                    // Free movement (the player's default): face the clerk across the counter.
                    p.third_person = true;
                    p.free_move = true;
                    s.place("viridian_mart", Cell(4, 3), Some(Cell(-1, 0)));
                    s.free.yaw = -std::f32::consts::FRAC_PI_2;
                    sm.next(Stage::ClerkFree);
                }
                _ => {
                    sm.check("in free movement the clerk is reached across the counter", s.free_active && lines.contains("plenty"), format!("free {}; {lines}", s.free_active));
                    p.third_person = false;
                    p.free_move = false;
                    sm.next(Stage::Wake);
                }
            }
        }
        // A loss: the whiteout wakes the player at the last Center used, and the nurse plays her scene.
        Stage::Wake => {
            if sm.t == 30 {
                // The last heal was at the Center again (Mom made home the wake-up place above).
                if let Some(i) = s.world.respawns.iter().position(|r| r.map.as_deref() == Some("viridian_center")) {
                    session.state.respawn = i as u16 + 1;
                }
                sm.lines.clear();
                let (pages, problem) = {
                    let persistence::Session { data, state, .. } = &mut *session;
                    field_screen::white_out(&mut *s, state, data, &mut *field)
                };
                s.game.dialogue = Some(("Whiteout".into(), pages, 0));
                sm.check("the whiteout heals without a problem", problem.is_none(), format!("{problem:?}"));
            }
            if sm.t < 40 {
                return;
            }
            // Through the whiteout's lines and the nurse's scene; the picture on her first line, on a frame
            // with no key press.
            let ended = sm.lines.iter().any(|l| l.contains("hope to see you again")) && !talking;
            if !ended && sm.sign_at.is_none() && sm.t < 6000 {
                if sm.t % 20 == 10 && sm.lines.last().is_some_and(|l| l.contains("restore your")) {
                    shot(sm, &mut c, "service-wake");
                }
                converse(&mut *keys, &*field, sm.t);
                return;
            }
            // The Route 1 sign in the same box (Y-16, Y-17): its text put up, a picture once it is drawn.
            if sm.sign_at.is_none() {
                let pages = field_screen::decode_pages("ROUTE 1\\nPALLET TOWN - VIRIDIAN CITY$", &[], &[String::new(), String::new()]).unwrap_or_default();
                s.game.dialogue = Some(("SIGN".into(), pages, 0));
                sm.sign_at = Some(sm.t);
                sm.shot_taken = false;
                return;
            }
            if sm.t < sm.sign_at.unwrap_or(0) + 60 {
                if sm.t == sm.sign_at.unwrap_or(0) + 40 {
                    shot(sm, &mut c, "service-sign");
                }
                return;
            }
            s.game.dialogue = None;
            let lines = sm.lines.join(" | ");
            sm.check(
                "a loss wakes the player at the last Center used",
                s.game.map == "viridian_center" && s.game.position == Cell(7, 4) && lines.contains("whited out"),
                format!("at {} {:?}; {lines}", s.game.map, s.game.position),
            );
            // The white-out's own script (white_out.inc) bows by the same movement path: a second bow, counted and played.
            sm.check(
                "the white-out's nurse bows too (Movement_Bow in white_out.inc, the same path)",
                people.iter().map(|c| c.bows_played()).max().unwrap_or(0) >= 2,
                format!("played on her model {}", people.iter().map(|c| c.bows_played()).max().unwrap_or(0)),
            );
            sm.check(
                "then the nurse plays FireRed's after-whiteout scene",
                lines.contains("restore your") && (ended || sm.sign_at.is_some()) && healed(&session),
                lines.clone(),
            );
            // The tree is the CUT run's: this run (the services, story scripts off) writes its result.
            if !sm.cut_only {
                sm.cut = 5;
            }
            sm.next(Stage::Cut);
        }
        // CUT (0.12.0, T-3), from the player's own start: A on the tree from the cell below it. The team and the badge are what a
        // story game has by Vermilion; the keys are the player's: A, then YES, then the scene, and the strip of pictures.
        Stage::Cut => {
            // The frames of the scene (sixtieths) the strip's six pictures are taken at (a picture lands a few frames later).
            const STRIP: [u32; 4] = [4, 20, 38, 56];
            // The pictures are the game's own camera behind RED (third-person, set in main.rs for --cut-only): the tree ahead of him,
            // the Pokemon that comes out and the cut, not the fixed top-down view of the heal strip.
            view.frame = None;
            match sm.cut {
                0 => {
                    if sm.t < 10 {
                        return;
                    }
                    // No HMs (FIELD-no-hms.md FH-15 to FH-18): the badge and the HM, and nobody in the team on CUT's learner list, so the
                    // technique's own default Pokemon, FARFETCH'D, comes out to cut the tree.
                    session.state.events.flag_set(0x821);
                    let hm = session.data.ids["ITEM_HM01"];
                    let st = &mut *session;
                    st.state.bag.add(&st.data, &mut st.state.events, hm, 1);
                    let cannot = session.data.tmhm_learnsets.keys().copied().filter(|s| !session.data.can_learn_tmhm(*s, 50)).min();
                    if let (Some(m), Some(species)) = (session.state.party.get_mut(0), cannot) {
                        m.species = species;
                    }
                    s.place("vermilion", Cell(19, 25), Some(Cell(0, -1)));
                    sm.cut = 1;
                    sm.t = 0;
                    sm.lines.clear();
                }
                1 => {
                    // The map's people and the models come in (and the camera settles behind him); then A on the tree.
                    // ...and the tree's own model is drawn (it comes in last): the strip shows it.
                    if sm.t < 480 || (sm.t < 3000 && !people.iter().any(|c| c.key == "kit_cut_tree" && c.ready)) {
                        return;
                    }
                    keys.press(KeyCode::Space);
                    sm.cut = 2;
                    sm.t = 0;
                }
                2 => {
                    // The game's time slowed while the strip is taken: a picture lands several rendered frames after it is asked for.
                    vtime.set_relative_speed(0.1);
                    if let Some(f) = field.fx.as_ref().map(|fx| fx.frames) {
                        sm.cut_seen = true;
                        p.hud_hidden = false;
                        for (i, at) in STRIP.iter().enumerate() {
                            if f >= *at && sm.cut_shots & (1 << i) == 0 {
                                sm.cut_shots |= 1 << i;
                                crate::flat_check::shoot(&mut c, path.with_file_name(format!("cut-{i}.png")));
                                sm.shots.push(format!("cut-{i}.png"));
                            }
                        }
                    }
                    // The tree's own cut (its split and fall, then the blinking) once the Pokemon has done its move: the last two pictures.
                    let tree_frames = field.actors.actors.iter().find(|a| a.at == Cell(19, 24) && a.object.script == "EventScript_CutTree").and_then(|a| field.actors.cut_frames(a.object.local_id));
                    if let Some(tf) = tree_frames {
                        for (i, at) in [(4usize, 8u16), (5, 40)] {
                            if tf >= at && sm.cut_shots & (1 << i) == 0 {
                                sm.cut_shots |= 1 << i;
                                crate::flat_check::shoot(&mut c, path.with_file_name(format!("cut-{i}.png")));
                                sm.shots.push(format!("cut-{i}.png"));
                            }
                        }
                    }
                    let gone = !field.actors.actors.iter().any(|a| a.at == Cell(19, 24) && a.object.script == "EventScript_CutTree" && a.present);
                    if sm.cut_seen && gone && field.fx.is_none() && !talking {
                        let lines = sm.lines.join(" | ");
                        sm.check("A on the tree asks, one press runs the scene with the lent FARFETCH'D, no question, and the tree is gone", sm.cut_shots == 0b111111 && !lines.contains("Would you like to CUT it?"), format!("{lines}; pictures {:#b}", sm.cut_shots));
                        // Out of the map and back in: the tree is there again (FLAG_TEMP_12 is a temporary flag).
                        s.place("viridian_center", Cell(7, 4), Some(Cell(0, -1)));
                        sm.cut = 3;
                        vtime.set_relative_speed(1.);
                        sm.t = 0;
                        return;
                    }
                    if sm.t > 12000 {
                        let lines = sm.lines.join(" | ");
                        sm.check("A on the tree asks, YES runs the scene, and the tree is gone", false, format!("stopped: seen {}, gone {gone}, talking {talking}; {lines}", sm.cut_seen));
                        sm.cut = 5;
                        return;
                    }
                    converse(&mut *keys, &*field, sm.t);
                }
                3 => {
                    if sm.t == 120 {
                        s.place("vermilion", Cell(19, 25), Some(Cell(0, -1)));
                    }
                    if sm.t > 420 {
                        let back = field.actors.actors.iter().any(|a| a.at == Cell(19, 24) && a.object.script == "EventScript_CutTree" && a.present);
                        sm.check("the tree is back when the map is entered again", back, format!("on {} at {:?}", s.game.map, s.game.position));
                        sm.cut = 5;
                    }
                }
                _ => {
                    let passed = sm.checks.iter().all(|c| c["passed"] == true);
                    let json = serde_json::json!({
                        "passed": passed,
                        "checks": sm.checks,
                        "pictures": sm.shots,
                        "frames": sm.frames,
                        "error": (!session.error.is_empty()).then(|| session.error.clone()),
                    });
                    let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
                    println!("service smoke: {}", if passed { "PASS" } else { "FAIL" });
                    sm.stage = Stage::Done;
                    exit.write(if passed { AppExit::Success } else { AppExit::error() });
                }
            }
        }
        // The S.S. ANNE sails (SSAnne_Exterior_ExitSSAnne, 0.13.0): the player comes out of the ship onto the harbour with the scene
        // variable at 1 and the field's own update plays the script; the strip is the game's own camera turned to the boat, at frames of
        // the departure (the boat slides a pixel every five frames, its wake and smoke come with it).
        Stage::Anne => {
            const STRIP: [u32; 6] = [10, 300, 800, 1400, 2200, 3200];
            const SCENE: u16 = 0x407E;
            if sm.anne == 0 {
                if sm.t < 10 {
                    return;
                }
                let _ = session.state.events.var_set(SCENE, 1);
                s.place("ssanne_exterior", Cell(32, 14), Some(Cell(0, 1)));
                sm.anne = 1;
                sm.t = 0;
                return;
            }
            // The camera turned to the boat (its cell and how far it has slid), nine tiles off.
            if let Some(boat) = field.actors.actors.iter().find(|a| a.object.local_id == 1 && a.present).map(|a| a.at) {
                let slid = field.departure.boat_offset() as f32 / 16.;
                let (dx, dz) = (boat.0 as f32 + slid - s.game.position.0 as f32, (boat.1 - s.game.position.1) as f32);
                p.angle = super::world_shots::camera_angle(dx.atan2(-dz).to_degrees());
                p.pitch = 0.3;
                view.boom = Some(9.);
            }
            if field.departure.active() {
                sm.anne_active += 1;
                for (i, at) in STRIP.iter().enumerate() {
                    if sm.anne_active >= *at && sm.anne_shots & (1 << i) == 0 {
                        sm.anne_shots |= 1 << i;
                        crate::flat_check::shoot(&mut c, path.with_file_name(format!("anne-{i}.png")));
                        sm.shots.push(format!("anne-{i}.png"));
                    }
                }
            }
            let over = s.game.map == "vermilion" && !field.active() && !field.entering() && session.state.events.var_get(SCENE).unwrap_or(0) == 3;
            if over || sm.t > 12000 {
                let (active, shots) = (sm.anne_active, sm.anne_shots.count_ones());
                sm.check(
                    "the ship sails: the departure ran, the strip was taken, and the player is in Vermilion with the scene over",
                    over && active >= 150 && shots >= 3,
                    format!("on {} at {:?}; departure frames {active}, pictures {shots}", s.game.map, s.game.position),
                );
                // The result is written where CUT's is.
                sm.stage = Stage::Cut;
                sm.cut = 5;
            }
        }
        // A REPEL from the BAG (FieldUseFunc_Repel, 0.13.0): the player's own keys, the START MENU, the BAG, the REPEL, USE; its line.
        Stage::Repel => {
            let mut tap = |k: KeyCode| {
                keys.release(k);
                keys.press(k);
            };
            sm.repel_wait = sm.repel_wait.saturating_sub(1);
            if sm.repel_wait > 0 {
                return;
            }
            let has_dex = session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG);
            let repel = session.data.ids["ITEM_REPEL"];
            match sm.repel {
                0 => {
                    let persistence::Session { data, state, .. } = &mut *session;
                    let _ = state.bag.add(data, &mut state.events, repel, 1);
                    s.place("route1", Cell(12, 36), Some(Cell(0, -1)));
                    sm.repel = 1;
                    sm.repel_wait = 240;
                }
                1 => {
                    tap(KeyCode::Enter);
                    sm.repel = 2;
                    sm.repel_wait = 20;
                }
                2 => {
                    if !menu.open {
                        sm.repel = 1;
                    } else if menu.current(true, has_dex) == Some(super::start_menu::Entry::Bag) {
                        tap(KeyCode::Space);
                        sm.repel = 3;
                        sm.repel_wait = 20;
                    } else {
                        tap(KeyCode::ArrowDown);
                        sm.repel_wait = 8;
                    }
                }
                3 => {
                    if bag.open && bag.pocket != 0 {
                        tap(KeyCode::KeyQ);
                        sm.repel_wait = 8;
                    } else if bag.open {
                        sm.repel = 4;
                    }
                }
                4 => {
                    let want = super::bag_screen::items(&session, 0).iter().position(|(id, _)| *id == repel).unwrap_or(0);
                    let at = bag.cursors[0];
                    if at < want {
                        tap(KeyCode::ArrowDown);
                        sm.repel_wait = 6;
                    } else if at > want {
                        tap(KeyCode::ArrowUp);
                        sm.repel_wait = 6;
                    } else {
                        tap(KeyCode::Space);
                        sm.repel = 5;
                        sm.repel_wait = 10;
                    }
                }
                5 => {
                    // USE.
                    tap(KeyCode::Space);
                    sm.repel = 6;
                    sm.repel_wait = 25;
                }
                _ => {
                    let said = match &bag.mode {
                        super::bag_screen::Mode::Message(m) => m.clone(),
                        _ => String::new(),
                    };
                    if said.contains("will be repelled") && !sm.repel_seen {
                        sm.repel_seen = true;
                        crate::flat_check::shoot(&mut c, path.with_file_name("repel-1.png"));
                        sm.shots.push("repel-1.png".into());
                        sm.repel_wait = 30;
                    } else if sm.repel_seen || sm.t > 3000 {
                        sm.check("a REPEL used from the BAG says FireRed's line, with the BAG open", sm.repel_seen && bag.open, format!("line {said:?}, bag open {}", bag.open));
                        sm.stage = Stage::Cut;
                        sm.cut = 5;
                    }
                }
            }
        }
        Stage::Done => {}
    }
}
