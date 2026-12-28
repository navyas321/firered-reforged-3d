//! `--battle-flow-smoke` (BL-2927 W4; design BATTLE-start-end-and-whiteout.md A5 tests 3, 5, 6), hidden
//! and silent: plays a world battle to each ending in turn (win, catch, a failed catch, run, a failed run,
//! a faint with another healthy Pokemon in the team that is sent in and wins (BL-2861 T4), lose with the
//! whole team fainted, a new move learned by forgetting one, a new move not learned, moves the battles can't
//! run yet owed for later) and checks after each that the battle returned to the field by itself, with the lines the
//! director should have shown, and that the player can take a step within a second. The outcome is set
//! up, not left to chance: the foe at 1 HP to win, catch rate 255 to catch, 1 to fail, speeds for the
//! runs, the player at 1 HP to lose. Pictures of the beats go next to the exe
//! (battle-flow-<case>-<moment>.png); the result to battle-flow-smoke-result.json; exit 1 on failure.
use super::sound_proof::Moment;
use super::{Simulation, battle_director, battle_screen, field_screen, music, persistence};

/// A sound request in words for the result: FireRed's name for an effect or fanfare, a cry's kind number and mode.
fn sound_words(r: &firered_native_prototype::sound::Request) -> String {
    use firered_native_prototype::sound::{Request, song_name};
    let name = |n: &u16| song_name(*n).map_or_else(|| format!("#{n}"), str::to_string);
    match r {
        Request::Effect(n) => name(n),
        Request::Fanfare(n) => format!("fanfare {}", name(n)),
        Request::Stop(n) => format!("stop {}", name(n)),
        Request::Wave(path) => format!("wave {}", std::path::Path::new(path).file_name().map_or_else(Default::default, |f| f.to_string_lossy())),
        Request::Cry { species, mode, pan } => format!("cry {species} {mode:?} pan {pan}"),
    }
}
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Win,
    /// A win over two move turns: the second turn's whole log must be played (BL-2944).
    TwoTurns,
    Catch,
    /// BL-3284 (CM-1..CM-3, FD-1): a second catch of a kind the POKeDEX has as caught: the foe's box shows the caught mark, the catch
    /// says nothing of the POKeDEX and opens no page. (Catch, the first of its kind, shows no mark and has both; Status, whose foe is
    /// poisoned, shows the mark with its status.)
    Mark,
    FailCatch,
    Run,
    FailRun,
    /// The lead faints; "Use next POKéMON?" YES, the chooser with the caught Pidgey the only healthy one;
    /// it is picked, goes in and wins (T4).
    SendIn,
    /// D-42: "Pokémon", switch to Pidgey (the foe moves against it), win; experience shared.
    Switch,
    /// D-42: the one in battle and a fainted one are refused with FireRed's lines; B goes back.
    Refused,
    /// D-42 3a: the lead faints with two healthy left: "Who will you send in?", no way back, the
    /// cursor on the first healthy one; A sends it.
    Choose,
    /// D-42: a switch, the newcomer faints, the last one is picked on the team screen and faints: a loss.
    LoseAfterSwitch,
    /// D-44: the lead, carrying experience banked before levelling existed (a 0.3.0 save), is switched
    /// out; the newcomer wins; the lead's share takes it up two levels, stats with them.
    LevelUp,
    /// BL-2967: the lead knows four moves and reaches level 10 (VINE WHIP): "Forget which move?", the
    /// cursor down to TAIL WHIP, A: it forgets TAIL WHIP and learns VINE WHIP.
    Forget,
    /// BL-3035, CB-4: the same question answered with a controller's direct buttons (the keys they stand
    /// for): TAIL WHIP's button once only highlights it, GROWL's button once only highlights GROWL, GROWL's
    /// button again forgets GROWL. TAIL WHIP is still known afterwards.
    Jump,
    /// BL-2967: the same question; B moves the cursor to "Do not learn", A: the moves stay as they were.
    Keep,
    /// BL-2967, D-57: level 25 teaches SWEET SCENT. Every FireRed move runs since E-1d, so none is owed any
    /// more: it is asked like any other, B keeps the four moves, and nothing is remembered for later.
    Owed,
    /// 0.20.1, #1047's play proof (only by name: `--battle-flow-cases espeon,umbreon`): MODERN rules with the National POKeDEX on, an EEVEE of friendship
    /// 220 one point of experience short of LV. 21, the game's clock at noon (ESPEON) or at midnight (UMBREON); the foe on 1 HP falls to TACKLE and the
    /// evolution scene is let run: a picture of the new kind on the stage and one of "Congratulations!", and the lead is the new kind afterwards.
    Espeon,
    Umbreon,
    Lose,
    /// BL-2951: Bug Catcher Rick (Weedle, Caterpie): "WEEDLE fainted!", "BUG CATCHER RICK sent out
    /// CATERPIE!", the win, and FireRed's prize (3 x 6 x 4).
    Trainer,
    /// WS-11c: the lead's bar starts in the red (the low-HP beep is asked at the send-out); a POTION from the BAG
    /// lifts it out (the beep stops); the foe, on 1 HP, falls to the next move.
    Red,
    /// WS-11c: a battle won with the lead's bar still in the red: the beep stops at the battle's end.
    RedEnd,
    /// WS-11c: POISON POWDER poisons the foe ("is hurt by poison!" at the turn's end), GROWL lowers its ATTACK, then
    /// the win: the status's and the stat's sounds.
    Status,
    /// CH-12: ten POKe BALLS and ten GREAT BALLS carried, the lead with four long move names; the D-pad's right (ArrowRight) steps the selected ball to the
    /// GREAT BALL (no turn passes, no ball is spent), the ball button throws it ("... used GREAT BALL!"), and it catches.
    Ball,
    /// CT-4: the same catch with a full team: the ball button (C) is the player's own input, and after "Gotcha!" FireRed's words say where it went
    /// ("... was transferred to Someone's PC.", "It was placed in BOX ..."), not "added to your team".
    CatchFull,
    /// 0.11.0 W-1's film strip (only by name: `--battle-flow-cases film`): a physical move, a special move, a status
    /// move at the other side and one on its user, a miss and a faint, one turn each, pictures through the turns.
    Film,
    /// BL-3193: the rival's first battle in OAK's lab (trainer 326: the first battle's tutorial), through the director:
    /// OAK's pages wait for the button (a picture of the first, with its prompt) and the lessons follow (only by name).
    Oak,
    /// BL-3234: the Modern rules with the EXP. SHARE row ON, a team of two, the second one point short of its next level and
    /// never sent in; a wild battle won by the first. The director's shown lines hold the experience line, the one line for
    /// the rest of the team, the level fanfare (asked) and the second one's "grew to LV." line, in this order.
    TeamShare,
    /// BL-3234: the same in a trainer's battle: the first Pokemon of the foe faints, the team's line and the level line are
    /// shown before the foe's next one is sent out.
    TeamShareTrainer,
    /// R-2 D-8's pictures (only by name: `--battle-flow-cases twins`): the Route 8 Twins' double battle with two level-80 CHARMANDER of
    /// the player's, the left foe on 1 HP. Four pictures: the first command (four cards, the battler choosing outlined, "What will X do?"),
    /// the target marker on a foe, the marker on the partner, and the next command with the left foe's place left empty.
    Twins,
    /// R-2 D-9's pictures (only by name: `--battle-flow-cases dstage --battle-flow-dstage r8|r12|r16|wide`): a double battle on a route's
    /// stage with its two foe people, the player's pair level 80 (the `wide` run: ONIX beside SNORLAX). Pictures: the opening's pose and
    /// versus shots with both people, the two balls in the air, the main view and the side view of each of the four battlers.
    Dstage,
    /// 0.17.2's sleep look (only by name: `--battle-flow-cases sleep`): at the first command both battlers are put to sleep, a picture of the
    /// two asleep (eyes shut, the Z over each), then the foe wakes (a picture the moment it does, and one a moment later: its eyes open, the
    /// other still asleep). No turn is played; the battle is left by running.
    Sleep,
    /// 0.18.0 (only by name: `--battle-flow-cases intimidate`): the lead is an EKANS with INTIMIDATE, so the battle's start runs it: the
    /// foe's ATTACK stat-down look and sound, then FireRed's line, before the first buttons. One picture, in the look.
    Intimidate,
    /// 0.18.0 (only by name: `--battle-flow-cases contact`): the foe holds POISON POINT and the lead's TACKLE touches it until the lead is
    /// poisoned: the badge is on the lead's box at the line that says it, not at the turn's end. One picture, with the badge up.
    Contact,
    /// C07 (only by name: `--battle-flow-cases mega`): the lead is a BEEDRILL holding its BEEDRILLITE, the bag has the KEY STONE and the
    /// rule is on: the MEGA EVOLUTION button is on offer at the first command (a picture), M lights it, the move is chosen and the scene
    /// plays: FireRed's "has Mega Evolved into" line (a picture with the new form's box), the foe on 1 HP then falls to the move.
    Mega,
}
/// Cases that only a run naming them plays (they are not part of the full set).
// Contact before Intimidate: the party the first case leaves is the next case's (Intimidate's EKANS is a POISON type, which POISON POINT cannot poison).
const NAMED_ONLY: [Case; 10] = [Case::Film, Case::Oak, Case::Twins, Case::Dstage, Case::Sleep, Case::Contact, Case::Intimidate, Case::Mega, Case::Espeon, Case::Umbreon];

/// `--battle-flow-ball ITEM_<NAME>_BALL`: the ball the ball case carries beside the POKe BALLS, selects and throws (the GREAT BALL when none is named).
fn ball_named(args: impl IntoIterator<Item = String>) -> String {
    args.into_iter().skip_while(|a| a != "--battle-flow-ball").nth(1).unwrap_or_else(|| "ITEM_GREAT_BALL".into())
}

/// One of the D-9 picture runs (`--battle-flow-dstage`): the route whose stage it is on, where the player stands there, the double
/// trainer and the pictures of the two people the field would draw (the map's own: GFX names), and the player's pair (species numbers).
struct DoubleStage {
    name: &'static str,
    map: &'static str,
    at: (i32, i32),
    trainer: u16,
    people: (&'static str, &'static str),
    mine: [u16; 2],
}
fn double_stage() -> DoubleStage {
    let arg = std::env::args().skip_while(|a| a != "--battle-flow-dstage").nth(1).unwrap_or_default();
    let (girl, beauty, man) = ("OBJ_EVENT_GFX_LITTLE_GIRL", "OBJ_EVENT_GFX_BEAUTY", "OBJ_EVENT_GFX_MAN");
    match arg.as_str() {
        // The Young Couple GIA and JES (Route 12), LEA and JED (Route 16): the people standing at those places on the map.
        "r12" => DoubleStage { name: "r12", map: "route12", at: (18, 64), trainer: 486, people: (beauty, man), mine: [4, 4] },
        "r16" => DoubleStage { name: "r16", map: "route16", at: (30, 6), trainer: 489, people: (beauty, man), mine: [4, 4] },
        // The widest pair: the player's ONIX (95) beside SNORLAX (143), against the Twins on Route 8.
        "wide" => DoubleStage { name: "wide", map: "route8", at: (40, 4), trainer: 484, people: (girl, girl), mine: [95, 143] },
        _ => DoubleStage { name: "r8", map: "route8", at: (40, 4), trainer: 484, people: (girl, girl), mine: [4, 4] },
    }
}
/// How long the D-9 run stands on its route before the battle begins (frames).
const DSTAGE_WARM_FRAMES: u32 = 90;
/// The film strip's scenes in order: what each turn shows.
const FILM_SCENES: [&str; 6] = ["physical", "special", "status", "self", "miss", "faint"];
const CASES: [Case; 26] = [
    Case::Win,
    Case::TwoTurns,
    Case::Catch,
    Case::Mark,
    Case::CatchFull,
    Case::FailCatch,
    Case::Run,
    Case::FailRun,
    Case::SendIn,
    Case::Switch,
    Case::Refused,
    Case::Choose,
    Case::LoseAfterSwitch,
    Case::LevelUp,
    Case::Forget,
    Case::Jump,
    Case::Keep,
    Case::Owed,
    Case::Lose,
    Case::Trainer,
    Case::Red,
    Case::RedEnd,
    Case::Status,
    Case::Ball,
    Case::TeamShare,
    Case::TeamShareTrainer,
];

/// A case's name on the command line and in the result: its name in lower case ("twoturns", "sendin").
fn case_name_of(sm: &BattleFlowSmoke) -> String {
    sm.cases.get(sm.case).map(|c| case_name(*c)).unwrap_or_default()
}
fn case_name(case: Case) -> String {
    format!("{case:?}").to_lowercase()
}

/// The cases named in `list` in the order of CASES, or all of them; and a failure per unknown name.
fn select_cases(list: Option<&str>) -> (Vec<Case>, Vec<String>) {
    let Some(list) = list else { return (CASES.to_vec(), Vec::new()) };
    let names: Vec<&str> = list.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
    let failures = names
        .iter()
        .filter(|n| !CASES.iter().chain(NAMED_ONLY.iter()).any(|c| case_name(*c) == **n))
        .map(|n| format!("--battle-flow-cases: no case named {n:?}"))
        .collect();
    let cases: Vec<Case> = CASES.iter().chain(NAMED_ONLY.iter()).copied().filter(|c| names.contains(&case_name(*c).as_str())).collect();
    let failures = if cases.is_empty() { [failures, vec!["--battle-flow-cases names no case".into()]].concat() } else { failures };
    (cases, failures)
}

/// The beat log as a table: one line per run of frames in the same beat of the same case: its frames, the real seconds, the
/// virtual clock's relative speed (lowest to highest), the director's input seconds, and the speed factor taken (lowest to highest).
fn beat_table(log: &[(String, String, f32, f32, f32, f32)]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0;
    while i < log.len() {
        let key = (&log[i].0, &log[i].1);
        let end = (i..log.len()).find(|&j| (&log[j].0, &log[j].1) != key).unwrap_or(log.len());
        let run = &log[i..end];
        let (real, input): (f32, f32) = run.iter().fold((0., 0.), |a, r| (a.0 + r.2, a.1 + r.4));
        let range = |f: &dyn Fn(&(String, String, f32, f32, f32, f32)) -> f32| {
            let lo = run.iter().map(f).fold(f32::MAX, f32::min);
            let hi = run.iter().map(f).fold(f32::MIN, f32::max);
            format!("{lo:.2}-{hi:.2}")
        };
        lines.push(format!("{} {} frames {} real {real:.2} s virtual speed {} director input {input:.2} s factor {}", key.0, key.1, run.len(), range(&|r| r.3), range(&|r| r.5)));
        i = end;
    }
    lines
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    Begin,
    Fight,
    Back,
    Step,
}

#[derive(Resource, Default)]
pub(super) struct BattleFlowSmoke {
    result: Option<PathBuf>,
    /// The trainer case: money before the battle.
    money_before: u32,
    stage: Stage,
    case: usize,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    /// The case being timed and the frame it began on: the time limit is each case's own.
    timed_case: Option<usize>,
    case_began: u32,
    stage_frames: u32,
    said_at: u64,
    /// The failed catch or run has shown its line; now leave by running.
    then_run: bool,
    shots: Vec<String>,
    results: Vec<serde_json::Value>,
    lines: Vec<String>,
    /// WS-11: the case's lines and sound requests in order (sound_proof), and the director's lines already taken.
    timeline: Vec<Moment>,
    lines_seen: usize,
    /// Frames OAK's first waiting page has been up (the picture of it with its prompt is taken at 30).
    oak_wait: u32,
    /// The same for the first other waiting line of a run (a picture of the box with the button's cue, BL-3226).
    line_wait: u32,
    /// The trainer's end (0.17.0, #408's rest): frames the camera stood on the beaten trainer, the prize counted, and the prize page waited.
    beaten_t: u32,
    prize_t: u32,
    prize_wait: u32,
    /// BL-3234: the frames the team's level-up line has been up waiting (its picture is taken at 30).
    team_wait: u32,
    /// The after-catch screens (after_catch.rs): frames the open one has stood, and which one it is.
    flow_wait: u32,
    line_pic: [u32; 3],
    flow_code: u8,
    /// BL-3284: whether the foe's box showed the caught mark when the buttons were up (None: never sampled), the picture of that box
    /// taken, and the first-catch pages the case opened.
    mark_seen: Option<bool>,
    mark_pic: bool,
    /// The first-catch page's pictures: during its zoom, and after it.
    dex_zoom_pic: bool,
    dex_open_pic: bool,
    dex_back_pic: bool,
    dex_pages: u32,
    /// Presses made at a waiting line, in all and when the case began (BL-3226: the `win` case counts them).
    wait_presses: u32,
    case_presses: u32,
    /// The rules' log of the last turn, when the battle ended.
    last_log: Vec<String>,
    music_in_battle: Option<&'static str>,
    /// Every theme the music wanted while the case's battle lasted, in order, each change once (BL-3203: a hidden run
    /// plays no sound, so what the music would play is read here).
    music_seen: Vec<&'static str>,
    /// D-42 cases: the step within the case, what the chooser showed, and the team's experience before.
    sub: u32,
    /// The stage's frame at which the step began (a wait that must not last for ever).
    sub_since: u32,
    chooser_seen: bool,
    /// How many times the switching keys have found the chooser open: a picture is taken a few presses in, once it is drawn.
    chooser_open_n: u32,
    forced_seen: bool,
    forced_cursor: Option<usize>,
    escape_ignored: bool,
    backed_out: bool,
    notes: Vec<String>,
    exp_before: Vec<u32>,
    /// The chooser's question was in the battle text on screen.
    asked: bool,
    /// LevelUp: the lead's level and maximum HP before the battle.
    level_before: u8,
    /// Forget / Keep: "Forget which move?" was on screen.
    forget_asked: bool,
    /// Keys pressed while "Forget which move?" was open, this case.
    forget_keys: u32,
    max_hp_before: u16,
    /// LevelUp: the battle box's (level, HP, maximum HP) and the battle's own (HP, maximum HP) as each "grew to" line
    /// first shows (BL-3232: the box takes the level with its HP numbers as the full bar empties).
    box_at_grew: Vec<(u16, u16, u16, u16, u16)>,
    start_pos: Option<(String, Cell, [f32; 2])>,
    /// Game seconds since the step was asked for.
    step_secs: f32,
    failures: Vec<String>,
    /// Per frame while a battle is on: the case, the beat's name, the real frame time, the virtual clock's relative speed, the
    /// director's input time and the speed factor its beat took.
    beat_log: Vec<(String, String, f32, f32, f32, f32)>,
    /// `--battle-flow-ball-shots`: the ball's last phase and the pictures taken of it in this case.
    ball_key: String,
    ball_shots: u32,
    /// The ball model of a Let's Go ball is in the install, a ball opened, and the opening drew that model (not the stand-in
    /// sphere, which has no lid): a model whose clips never came in showed the stand-in for every opening (BL-3242).
    ball_model_exists: bool,
    ball_opening_seen: bool,
    ball_model_drawn: bool,
    /// A ball's lid stood open while it fell or rocked (the clips of the fall turn the waist only; BL-3242).
    ball_lid_open_at_rest: bool,
    /// The stand-in ball was drawn under the model of the ball while it fell or rocked.
    ball_stand_in_drawn: bool,
    /// The frame the ball last began to rest (the stills of a catch's rocking are taken at its own pace).
    ball_rest_from: usize,
    done: bool,
    /// The cases this run plays: all of them, or those named by `--battle-flow-cases` (parallel parts).
    cases: Vec<Case>,
    /// `--battle-flow-film`: a picture every third of a second while the director plays a turn.
    film: bool,
    film_clock: f32,
    film_n: u32,
    /// The film case: the next scene to play.
    film_scene: usize,
    /// The twins case: the frames the current step has waited (a picture is taken once the card is drawn).
    twins_wait: u32,
    /// The D-9 case: the frames the run has stood on its route while the field draws the foe's people.
    dstage_warm: u32,
    /// The twins case: the key to press a frame after the picture just taken.
    twins_key: Option<KeyCode>,
}

impl BattleFlowSmoke {
    /// `cases`: the value of `--battle-flow-cases` (names as `case_name` gives them, comma-separated), or
    /// None for every case. An unknown name is a failure of the run, not a smaller run.
    pub fn new(enabled: bool, result: PathBuf, cases: Option<&str>) -> Self {
        let (cases, failures) = select_cases(cases);
        Self { result: enabled.then_some(result), cases, failures, film: std::env::args().any(|a| a == "--battle-flow-film"), ..default() }
    }
    fn case(&self) -> Option<Case> {
        self.cases.get(self.case).copied()
    }
    fn set(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_frames = 0;
    }
}

/// R-2 D-9: a hidden run of the double stage reports what it holds every half second (`[growth]` lines in the errors log: the process's
/// memory, how many entities, meshes, images and materials, and the opening's view), and stops itself, saying so, when the process
/// passes 18 GB (a normal run holds about 12 GB: the guard measured 12 GB at its first sample in every variant), so a runaway shows what grew and when instead of taking the PC's memory.
pub(super) fn watch_growth(
    sm: Res<BattleFlowSmoke>,
    director: Res<battle_director::Director>,
    entities: Query<Entity>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    materials: Res<Assets<StandardMaterial>>,
    mut frames: Local<u32>,
) {
    if sm.result.is_none() || sm.cases.get(sm.case).copied() != Some(Case::Dstage) {
        return;
    }
    *frames += 1;
    if *frames % 30 != 0 {
        return;
    }
    let (working, private) = super::model_probe::memory_mb();
    let line = format!(
        "[growth] frame {} stage {:?} view {:?} fx {:?}: working set {working:.0} MB, private {private:.0} MB, {} entities, {} meshes, {} images, {} materials",
        *frames, sm.stage, director.player.view, director.player.fx.map(|(f, _)| f), entities.iter().count(), meshes.len(), images.len(), materials.len()
    );
    eprintln!("{line}");
    if private > 21000. {
        eprintln!("[growth] RUNAWAY: the process holds over 21 GB, stopped here");
        firered_native_prototype::log_out::exit(4);
    }
}

/// Plays the keys and sets each battle up (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<BattleFlowSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    music: Res<music::Music>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
    log: Query<&Text, With<battle_screen::Log>>,
    evo: Res<super::evolution_screen::Evolution>,
    mut sound: ResMut<super::sound_device::SoundPlayer>,
    clocks: (Res<Time<Real>>, Res<Time<Virtual>>),
    (ball_models, marks, dex_page, loading, asked): (Query<(&super::battle_stage::BallModel, &Visibility)>, Query<&Node, With<battle_screen::CaughtMark>>, Res<super::after_catch::DexPage>, super::smoke_clock::Loading, Query<(), With<crate::flat_check::PendingShot>>),
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // A still asked for is being taken: the script holds, as the game's clock does (smoke_clock::hold_for_stills).
    if !asked.is_empty() {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.ball_model_exists |= !ball_models.is_empty();
    sm.ball_lid_open_at_rest |= ball_models.iter().any(|(m, _)| m.lid_open_at_rest());
    sm.ball_stand_in_drawn |= ball_models.iter().any(|(m, _)| m.stand_in_drawn());
    if matches!(director.player.ball, Some(battle_director::Ball::Opening(k)) if k > 0.3) {
        sm.ball_opening_seen = true;
        sm.ball_model_drawn |= ball_models.iter().any(|(m, v)| m.is_shown(v));
    }
    // `--battle-flow-hold-shift`: the run button held every frame from the start to the end, as a player running through the
    // field enters a battle (the beat log below shows what it does to the battle's pace).
    let hold_shift = std::env::args().any(|a| a == "--battle-flow-hold-shift");
    // `--battle-flow-hold-a`: the confirm button (the pad's South and East in a battle page, Space) held from the start to the end.
    let hold_a = std::env::args().any(|a| a == "--battle-flow-hold-a");
    if battle.active {
        let case_name = sm.cases.get(sm.case).map(|c| case_name(*c)).unwrap_or_default();
        sm.beat_log.push((case_name, director.player.beat_name(), clocks.0.delta_secs(), clocks.1.relative_speed(), director.player.last_step.0, director.player.last_step.1));
    }
    sm.frames = sm.clock.counted;
    sm.stage_frames += 1;
    // WS-11a: the case's timeline, each sound as it is asked for (no device opens in a hidden run: it is recorded,
    // never played) and each line as the director shows it.
    for r in sound.sounds.take_requests() {
        sm.timeline.push(Moment::Sound(sm.frames, r));
    }
    let shown = &director.player.shown;
    if shown.len() < sm.lines_seen {
        sm.lines_seen = 0;
    }
    for l in &shown[sm.lines_seen..] {
        sm.timeline.push(Moment::Line(sm.frames, l.clone()));
    }
    sm.lines_seen = shown.len();
    for k in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::KeyC,
        KeyCode::Space,
        KeyCode::ShiftLeft,
        KeyCode::Escape,
    ] {
        // A held key stays down: it is pressed once and never released (a press every frame would be a new press every frame).
        if (hold_shift && k == KeyCode::ShiftLeft) || (hold_a && k == KeyCode::Space) {
            continue;
        }
        keys.release(k);
    }
    if hold_shift {
        keys.press(KeyCode::ShiftLeft);
    }
    if hold_a {
        keys.press(KeyCode::Space);
    }
    // The keys a controller's direct buttons stand for (the Jump case).
    for k in super::gamepad::FORGET_JUMP {
        keys.release(k);
    }
    // The step is a held key (a tap only turns the player), released once the step is judged.
    if sm.stage != Stage::Step {
        keys.release(KeyCode::ArrowDown);
        // The row of moves in "Forget which move?" is stepped by right (BL-3244).
        keys.release(KeyCode::ArrowRight);
    }
    let shot = |c: &mut Commands, sm: &mut BattleFlowSmoke, name: String| {
        if !sm.shots.contains(&name) {
            let file = path.with_file_name(format!("battle-flow-{name}.png"));
            crate::flat_check::shoot(c, file);
            sm.shots.push(name);
        }
    };
    // `--battle-flow-ball-shots`: a picture each time the ball enters a new phase (in the hand, in flight, opening, at rest), by
    // quarters of the flight and of the opening, at normal pace with nothing held.
    if std::env::args().any(|a| a == "--battle-flow-ball-shots") && battle.active {
        use battle_director::Ball;
        let phase = match director.player.ball {
            None => None,
            Some(Ball::Held) => Some("hand".to_string()),
            Some(Ball::Flying(k)) => Some(format!("flight{}", (k * 4.) as u32)),
            Some(Ball::Opening(k)) => Some(format!("opening{}", (k * 4.) as u32)),
            Some(Ball::Resting(_)) => {
                if !sm.ball_key.contains("rest") {
                    sm.ball_rest_from = sm.frames as usize;
                }
                Some(format!("rest{}", (sm.frames as usize).saturating_sub(sm.ball_rest_from) / 18))
            }
            Some(Ball::Returning(k)) => Some(format!("return{}", (k * 2.) as u32)),
        };
        if let Some(phase) = phase {
            let at = format!("{}-{}", director.player.ball_hand.map_or("x".into(), |h| h.to_string()), phase);
            if sm.ball_key != at && sm.ball_shots < 40 {
                sm.ball_key = at.clone();
                sm.ball_shots += 1;
                let name = format!("ball-{}-{:02}-{at}", case_name_of(sm), sm.ball_shots);
                let file = path.with_file_name(format!("battle-flow-{name}.png"));
                crate::flat_check::shoot(&mut c, file);
                sm.shots.push(name);
            }
        }
    }
    let Some(case) = sm.case() else {
        // All cases played: write the result.
        if sm.ball_stand_in_drawn {
            sm.failures.push("the drawn stand-in ball was seen under the model of the ball (a second ball)".into());
        }
        if sm.ball_lid_open_at_rest {
            sm.failures.push("a ball's lid stood open while it fell or rocked".into());
        }
        if sm.ball_model_exists && sm.ball_opening_seen && !sm.ball_model_drawn {
            sm.failures.push("a ball opened, and the ball's model was not what was drawn (its clips never came in)".into());
        }
        let passed = sm.failures.is_empty() && sm.results.len() == sm.cases.len();
        let json = serde_json::json!({
            "passed": passed,
            "cases": sm.results,
            // Every case the game knows, so a run of some cases can be checked against the whole list.
            "all_cases": CASES.iter().map(|c| case_name(*c)).collect::<Vec<_>>(),
            "failures": sm.failures,
            // WS-11d: what the sound rules do not check, so nothing is taken for proved that was not.
            "sounds_not_checked": super::sound_proof::NOT_CHECKED,
            "pictures": sm.shots,
            "frames": sm.frames,
            "hold_shift": std::env::args().any(|a| a == "--battle-flow-hold-shift"),
            "hold_a": std::env::args().any(|a| a == "--battle-flow-hold-a"),
            "game_speed": director.player.speed,
            "beat_log": beat_table(&sm.beat_log),
            "error": (!session.error.is_empty()).then(|| session.error.clone()),
        });
        let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("battle flow smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
        return;
    };
    let tag = case_name(case);
    // Each case has its own time. (The limit was 60,000 frames for the whole run: a run of eight cases or more
    // spent it before its last case was through, and that case was reported as stuck where it stood, twice on
    // 2026-12-01, in the trainer's battle and in "Forget which move?".)
    if sm.timed_case != Some(sm.case) {
        sm.timed_case = Some(sm.case);
        sm.case_began = sm.frames;
        sm.case_presses = sm.wait_presses;
    }
    if sm.frames - sm.case_began > 60_000 {
        let state = format!(
            "{tag}: ran out of time in {:?}; battle active {} winner {:?} hp {}/{} choosing {} at {} chooser {} error {:?} lines {:?} said last {:?}",
            sm.stage, battle.active, battle.battle.winner, battle.battle.mons[0].hp, battle.battle.mons[1].hp,
            director.choosing(), director.player.standing_at(), battle.team.is_some(), battle.error, director.player.shown,
            battle.battle.log.iter().rev().take(4).collect::<Vec<_>>()
        );
        sm.failures.push(state);
        sm.case = sm.cases.len();
        return;
    }
    // A page FireRed's text waits on is passed by a press (one every eight frames), as a player does. OAK's first
    // waiting page is held up first for a picture of it with its prompt (the box shows it).
    if matches!(case, Case::LevelUp | Case::Forget) && director.player.waiting_for_button() {
        let grew = director.player.shown.last().and_then(|l| l.replace('\n', " ").strip_prefix("BULBASAUR grew to LV. ").and_then(|n| n.trim_end_matches('!').parse::<u16>().ok()));
        if let (Some(level), Some(b)) = (grew, director.player.box_of(0)) {
            if !sm.box_at_grew.iter().any(|(l, ..)| *l == level) {
                sm.box_at_grew.push((level, b.hp, b.max, battle.battle.mons[0].hp, battle.battle.mons[0].stats[0]));
            }
        }
    }
    // The trainer's win, pictured by its own beats: the camera on the beaten trainer, the prize counting up, the page that waits for a press.
    if case == Case::Trainer {
        if director.player.view == Some(battle_director::View::Beaten) {
            sm.beaten_t += 1;
            if sm.beaten_t == 20 {
                shot(&mut c, sm, "trainer-beaten".into());
            }
        }
        if director.player.standing_at().starts_with("Some(Prize") && !director.waiting_for_button() {
            sm.prize_t += 1;
            if sm.prize_t == 12 {
                shot(&mut c, sm, "trainer-prize-counting".into());
            }
        }
    }
    let prize_waits = director.waiting_for_button() && director.player.standing_at().starts_with("Some(Prize");
    if prize_waits {
        sm.prize_wait += 1;
        if sm.prize_wait == 20 {
            shot(&mut c, sm, "trainer-prize-waits".into());
        }
    }
    // TEXT SPEED: a picture of the box is taken only once its line is printed (the battle printer's own done state, talk::battle_printing); the 30-frame
    // counts below (older than TEXT SPEED) start only then.
    let printed = !firered_native_prototype::talk::battle_printing();
    if director.waiting_for_button() {
        let oak = director.player.shown.last().is_some_and(|l| l.starts_with("OAK:"));
        let pictured = sm.shots.iter().any(|n| n.starts_with("oak-wait"));
        if oak && !pictured && printed {
            sm.oak_wait += 1;
            if sm.oak_wait == 30 {
                shot(&mut c, sm, format!("oak-wait-{tag}"));
            }
        }
        // BL-3234: the benched Pokemon's level-up line waits for the button like the battler's own (the same string id).
        let team_level = case == Case::TeamShare && director.player.shown.last().is_some_and(|l| l.replace('\n', " ").starts_with("PIDGEY grew to"));
        if team_level && printed {
            sm.team_wait += 1;
            if sm.team_wait == 30 {
                shot(&mut c, sm, "teamlevel-wait".into());
            }
        }
        // A plain waiting line is held up once for a picture of the box with the button's cue in its corner.
        let line_pictured = sm.shots.iter().any(|n| n.starts_with("line-wait"));
        if !oak && !line_pictured && !team_level && printed {
            sm.line_wait += 1;
            if sm.line_wait == 30 {
                shot(&mut c, sm, format!("line-wait-{tag}"));
            }
        }
        let held_up = (oak && !pictured && sm.oak_wait <= 45) || (!oak && !line_pictured && sm.line_wait <= 45) || (team_level && sm.team_wait <= 45) || (prize_waits && sm.prize_wait <= 45);
        if !held_up && sm.frames % 8 == 0 {
            keys.press(KeyCode::Space);
            sm.wait_presses += 1;
        }
    }
    // The ability cases' pictures: INTIMIDATE's stat-down look at the battle's start; the badge up at POISON POINT's line.
    if battle.active && case == Case::Intimidate && director.player.look.as_ref().is_some_and(|l| l.move_id.starts_with("STAT_DOWN") && l.t >= 0.25) {
        shot(&mut c, sm, "intimidate-look".into());
    }
    // C07: the button on offer at the first command, and the scene's line with the new form.
    if battle.active && case == Case::Mega && director.choosing() && battle.battle.mega_offer().is_some() && !battle.battle.mega.choice[0] {
        shot(&mut c, sm, "mega-offer".into());
    }
    if battle.active && case == Case::Mega && battle.battle.mons[0].mega.is_some() && director.player.shown.iter().any(|l| l.contains("Mega Evolved into")) {
        shot(&mut c, sm, "mega-evolved".into());
    }
    if battle.active && case == Case::Contact && director.player.box_of(0).is_some_and(|b| b.status != 0) && director.player.shown.iter().any(|l| l.contains("POISON POINT")) {
        shot(&mut c, sm, "contact-badge".into());
    }
    // BL-3284: the foe's box as the buttons stand up: with the caught mark or without it, pictured once per case (the foe's
    // status shown in the Status case, whose foe is poisoned); a first catch's page is counted when it opens.
    if battle.active && director.choosing() && battle.battle.is_wild && (case != Case::Status || battle.battle.mons[1].status != 0) {
        let shown = marks.iter().any(|n| n.display != Display::None);
        sm.mark_seen = Some(sm.mark_seen.unwrap_or(false) || shown);
        if !sm.mark_pic && matches!(case, Case::Catch | Case::Mark | Case::Status) {
            sm.mark_pic = true;
            let name = format!("{tag}-foe-box-{}", if shown { "marked" } else { "unmarked" });
            shot(&mut c, sm, name);
        }
    }
    if battle.after.as_ref().is_some_and(|f| f.stage == battle_director::FlowStage::Dex) && sm.flow_code == 0 {
        sm.dex_pages += 1;
    }
    // FD-1: the battle back from black with the caught Pokemon where the foe stood.
    if !sm.dex_back_pic && dex_page.back.is_some_and(|t| t > 0.1) {
        sm.dex_back_pic = true;
        shot(&mut c, sm, format!("{tag}-dex-back"));
    }
    // CT-2, CT-3: the after-catch screens, answered as a player answers them, each held up for a picture first: the page and the question
    // wait for A; YES opens the naming screen, A types the highlighted key, Enter finishes it. The lines before and after are pictured too.
    if matches!(case, Case::Catch | Case::CatchFull | Case::Mark | Case::Ball) {
        let last = director.player.shown.last().cloned().unwrap_or_default();
        for (i, (name, now)) in [("gotcha", last.starts_with("Gotcha!")), ("data-line", last.contains("data was")), ("pc-line", last.contains("was transferred to"))].into_iter().enumerate() {
            if now && director.player.shown.len() > 1 && printed {
                sm.line_pic[i] += 1;
                if sm.line_pic[i] == 30 {
                    shot(&mut c, sm, format!("{tag}-{name}"));
                }
            }
        }
        let code = battle.after.as_ref().map_or(0, |f| match (f.stage, f.entry.is_some()) {
            (battle_director::FlowStage::Dex, _) => 1,
            (battle_director::FlowStage::Ask, false) => 2,
            (battle_director::FlowStage::Ask, true) => 3,
        });
        if code != sm.flow_code {
            sm.flow_code = code;
            sm.flow_wait = 0;
        }
        if code != 0 {
            sm.flow_wait += 1;
            let name = ["", "dex-page", "question", "naming"][usize::from(code)];
            // The page is pictured by its own clock (FD-1): half-size during the zoom, then well after it; A waits for the zoom's end.
            let (zoom_now, open_now) = (super::after_catch::dex_zoom(dex_page.age).is_some_and(|z| (0.5..1.).contains(&z)), dex_page.age >= super::after_catch::DEX_OPEN + 0.3);
            if code == 1 {
                if zoom_now && !sm.dex_zoom_pic {
                    sm.dex_zoom_pic = true;
                    shot(&mut c, sm, format!("{tag}-dex-page-zoom"));
                }
                if open_now && !sm.dex_open_pic {
                    sm.dex_open_pic = true;
                    shot(&mut c, sm, format!("{tag}-{name}"));
                }
                if dex_page.age >= super::after_catch::DEX_OPEN + 0.6 {
                    keys.press(KeyCode::Space);
                }
            } else if sm.flow_wait == 30 {
                shot(&mut c, sm, format!("{tag}-{name}"));
            }
            match (code, sm.flow_wait) {
                (2, 45) | (3, 45) => keys.press(KeyCode::Space),
                (3, 60) => keys.press(KeyCode::Enter),
                _ => {}
            }
        }
    }
    // Where the run stands every ten seconds or so, so a run that stops names the step it stood at (the errors log).
    if sm.frames % 600 == 0 || sm.frames == 1 || sm.frames == 30 || sm.frames % 10 == 0 && clocks.0.elapsed_secs() as u64 / 10 != sm.said_at {
        sm.said_at = clocks.0.elapsed_secs() as u64 / 10;
        eprintln!("[battle-flow] {:.1}s frame {} stage {:?} case {} battle active {} waiting for a button {} last line {:?}", clocks.0.elapsed_secs(), sm.frames, sm.stage, tag, battle.active, director.waiting_for_button(), director.player.shown.last());
    }
    match sm.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            // The cases are FireRed's (pokefirered's lines, its learn list: TACKLE first, LEECH SEED at 7, VINE
            // WHIP at 10, SWEET SCENT at 25), so the run plays by FireRed's rules; a new game starts under MODERN
            // BATTLES, whose list (Let's Go's) differs. The starter is given the moves FireRed's list gives it.
            {
                session.state.rules = Some(firered_native_prototype::core::Rules::firered());
                session.follow_rules();
                let persistence::Session { data, state, .. } = &mut *session;
                if let Some(m) = state.party.first_mut() {
                    m.set_moves(data, data.initial_moves(m.species, m.level));
                }
            }
            // Route 1, a Poke Ball supply for the catches.
            s.place("route1", Cell(10, 6), None);
            let ball = session.data.ids["ITEM_POKE_BALL"];
            let persistence::Session { data, state, .. } = &mut *session;
            let firered_native_prototype::core::State { bag, events, .. } = state;
            let _ = bag.add(data, events, ball, 20);
            sm.set(Stage::Begin);
        }
        Stage::Begin => {
            // Wait for the field to settle (and a previous return to finish).
            if battle.active || !director.player.idle_or_done() || sm.stage_frames < 20 {
                return;
            }
            // R-2 D-9: the opening's pose shows the foe's people the moment the wipe has drawn them, so their models must be in. In a
            // real battle they are the map's own people, drawn by the field beside the player; here the run stands where the battle is
            // and lets the field draw them first.
            if case == Case::Dstage {
                let st = double_stage();
                if sm.dstage_warm == 0 {
                    s.place(st.map, Cell(st.at.0, st.at.1), None);
                }
                sm.dstage_warm += 1;
                if sm.dstage_warm < DSTAGE_WARM_FRAMES {
                    return;
                }
                sm.dstage_warm = 0;
            }
            // BL-3234: the team-share cases play under MODERN BATTLES (the EXP. SHARE row ON), and so does C07's Mega case (MEGA EVOLUTION is
            // on only with MODERN BATTLES' numbers, field_screen::set_mega); every other case under FireRed's.
            {
                let want = if matches!(case, Case::TeamShare | Case::TeamShareTrainer | Case::Mega | Case::Espeon | Case::Umbreon) {
                    firered_native_prototype::core::Rules::modern()
                } else {
                    firered_native_prototype::core::Rules::firered()
                };
                if session.state.rules.as_ref() != Some(&want) {
                    session.state.rules = Some(want);
                    session.follow_rules();
                }
            }
            {
                let persistence::Session { data, state, .. } = &mut *session;
                let _ = state.heal_party(data);
                state.party.truncate(5);
                // Lose: the whole team has fainted but the lead (on 1 HP), so nobody can be sent in.
                if case == Case::Lose {
                    for m in state.party.iter_mut().skip(1) {
                        m.hp = 0;
                    }
                }
                // The switching cases: the starter and the Pidgey caught earlier, plus a Rattata where a
                // third is needed (fainted for the refusals, healthy for the chooser after a faint).
                if matches!(case, Case::Switch | Case::Refused | Case::Choose | Case::LoseAfterSwitch | Case::LevelUp | Case::SendIn | Case::TeamShare | Case::TeamShareTrainer) {
                    // A run of some cases only (--battle-flow-cases) has not played Catch: the same Pidgey.
                    if state.party.len() < 2 {
                        if let Ok(m) = firered_native_prototype::encounter::create_land_mon(data, state, "PIDGEY", 3) {
                            let _ = state.give_mon(data, m);
                        }
                    }
                }
                // BL-3234: the benched Pokemon of the team-share cases: one experience point short of its next level.
                if matches!(case, Case::TeamShare | Case::TeamShareTrainer) {
                    // The team is always the starter and a new level 3 Pidgey, whatever an earlier case left (a twin, a grown Pidgey).
                    state.party.truncate(1);
                    if let Ok(m) = firered_native_prototype::encounter::create_land_mon(data, state, "PIDGEY", 3) {
                        let _ = state.give_mon(data, m);
                    }
                    if let Some(m) = state.party.get_mut(1) {
                        if let Some(info) = data.species.get(&m.species) {
                            m.experience = data.experience[info.growth][usize::from(m.level) + 1] - 1;
                        }
                        sm.level_before = m.level;
                    }
                }
                if matches!(case, Case::Switch | Case::Refused | Case::Choose | Case::LoseAfterSwitch | Case::LevelUp) {
                    state.party.truncate(2);
                    // A nickname: a shown name must never be used as a kind (the model or picture lookups
                    // that panicked in BL-2977); the battle lines show it, as FireRed does (BL-2999):
                    // "Go! SKY!" and "SKY gained".
                    if matches!(case, Case::Switch | Case::Choose | Case::LoseAfterSwitch) {
                        if let Some(m) = state.party.get_mut(1) {
                            m.nickname = Some("SKY".into());
                        }
                    }
                    if matches!(case, Case::Refused | Case::Choose) {
                        if let Ok(m) = firered_native_prototype::encounter::create_land_mon(data, state, "RATTATA", 3) {
                            let _ = state.give_mon(data, m);
                        }
                        if case == Case::Refused {
                            if let Some(m) = state.party.get_mut(2) {
                                m.hp = 0;
                            }
                            // The chooser shows the badges: the second one poisoned, the third fainted (BL-3224).
                            if let Some(m) = state.party.get_mut(1) {
                                m.status = 1 << 3;
                            }
                            // A full team of six (the switch screen's six equal cards, the buttons for the ones that can be sent in).
                            while state.party.len() < 6 {
                                match firered_native_prototype::encounter::create_land_mon(data, state, "RATTATA", 3) {
                                    Ok(m) => {
                                        let _ = state.give_mon(data, m);
                                    }
                                    Err(_) => break,
                                }
                            }
                        }
                    }
                    if case == Case::LoseAfterSwitch {
                        if let Some(m) = state.party.get_mut(1) {
                            m.hp = 1;
                        }
                    }
                    // Banked experience: two levels' worth less one, the level not yet raised.
                    if case == Case::LevelUp {
                        if let Some(m) = state.party.get_mut(0) {
                            if let Some(info) = data.species.get(&m.species) {
                                let table = &data.experience[info.growth];
                                m.experience = table[usize::from(m.level) + 2] - 1;
                            }
                            sm.level_before = m.level;
                            sm.max_hp_before = m.stats[0];
                        }
                    }
                }
            }
            // The film: the starter alone with a physical, a special, a status move at the foe and one on itself.
            if case == Case::Film {
                let persistence::Session { data, state, .. } = &mut *session;
                state.party.truncate(1);
                let id = |n: &str| data.ids[n];
                if let Some(m) = state.party.get_mut(0) {
                    m.set_moves(data, [id("MOVE_TACKLE"), id("MOVE_EMBER"), id("MOVE_GROWL"), id("MOVE_DEFENSE_CURL")]);
                    let _ = m.recalculate(data);
                }
                let _ = state.heal_party(data);
                sm.film_scene = 0;
                sm.film_n = 0;
            }
            // The move-learning cases (BL-2967): the starter alone, its experience one short of the level.
            if matches!(case, Case::Forget | Case::Jump | Case::Keep | Case::Owed) {
                let persistence::Session { data, state, .. } = &mut *session;
                state.party.truncate(1);
                let id = |n: &str| data.ids[n];
                if let Some(m) = state.party.get_mut(0) {
                    let target = if case == Case::Owed { 25 } else { 10 };
                    if let Some(info) = data.species.get(&m.species) {
                        m.experience = data.experience[info.growth][target] - 1;
                    }
                    let _ = m.recalculate(data);
                    let fourth = if case == Case::Owed { "MOVE_VINE_WHIP" } else { "MOVE_TAIL_WHIP" };
                    m.set_moves(data, [id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_LEECH_SEED"), id(fourth)]);
                    m.owed_moves.clear();
                    sm.level_before = m.level;
                    sm.max_hp_before = m.stats[0];
                }
                let _ = state.heal_party(data);
            }
            // The clock cases (#1047): the lead alone, an EEVEE of friendship 220 one point of experience short of LV. 21, MODERN rules, the National
            // POKeDEX on, the game's clock at noon (ESPEON) or midnight (UMBREON); TACKLE only.
            if matches!(case, Case::Espeon | Case::Umbreon) {
                let persistence::Session { data, state, .. } = &mut *session;
                state.rules = Some(firered_native_prototype::core::Rules::modern());
                let _ = state.enable_national_pokedex();
                state.day_time = if case == Case::Espeon { 12 * 3600 } else { 0 };
                if let Ok(mut eevee) = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, data.ids["SPECIES_EEVEE"], 20, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id) {
                    eevee.set_friendship(220);
                    if let Some(info) = data.species.get(&eevee.species) {
                        eevee.experience = data.experience[info.growth][21] - 1;
                    }
                    let _ = eevee.recalculate(data);
                    eevee.moves = [data.ids["MOVE_TACKLE"], 0, 0, 0];
                    eevee.pp = [35, 0, 0, 0];
                    sm.level_before = eevee.level;
                    sm.max_hp_before = eevee.stats[0];
                    state.party = vec![eevee];
                }
                let _ = state.heal_party(data);
            }
            // The ability cases: the lead alone with TACKLE; Intimidate's is an EKANS whose ability (the first of its two, the even
            // personality) is INTIMIDATE.
            if matches!(case, Case::Intimidate | Case::Contact) {
                let persistence::Session { data, state, .. } = &mut *session;
                if case == Case::Intimidate {
                    if let Ok(mut ekans) = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, data.ids["SPECIES_EKANS"], 20, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id) {
                        ekans.moves = [data.ids["MOVE_TACKLE"], 0, 0, 0];
                        ekans.pp = [35, 0, 0, 0];
                        state.party = vec![ekans];
                    }
                }
                state.party.truncate(1);
                if let Some(m) = state.party.get_mut(0) {
                    m.moves = [data.ids["MOVE_TACKLE"], 0, 0, 0];
                    m.pp = [35, 0, 0, 0];
                }
                let _ = state.heal_party(data);
            }
            // WS-11c: the lead alone; for the red cases its HP a sixth of its most (under a fifth: the red bar), with a
            // POTION in the BAG for Red; for Status, POISON POWDER, GROWL and TACKLE, each with its full PP.
            if matches!(case, Case::Red | Case::RedEnd | Case::Status) {
                let persistence::Session { data, state, .. } = &mut *session;
                let _ = state.heal_party(data);
                state.party.truncate(1);
                let id = |n: &str| data.ids[n];
                if let Some(m) = state.party.get_mut(0) {
                    if case == Case::Status {
                        m.moves = [id("MOVE_POISON_POWDER"), id("MOVE_GROWL"), id("MOVE_TACKLE"), 0];
                        for slot in 0..4 {
                            m.pp[slot] = data.max_pp(m.moves[slot], m.pp_bonuses, slot);
                        }
                    } else {
                        m.hp = (m.stats[0] / 6).max(1);
                    }
                }
                if case == Case::Red {
                    let potion = id("ITEM_POTION");
                    let firered_native_prototype::core::State { bag, events, .. } = state;
                    let _ = bag.add(data, events, potion, 1);
                    // An item with no battle use, for the BAG to answer in FireRed's words before the POTION is used.
                    let _ = bag.add(data, events, id("ITEM_REPEL"), 1);
                }
            }
            // CH-12: ten GREAT BALLS for the ball case and for no other; the selected ball is the POKe BALL again.
            {
                let persistence::Session { data, state, .. } = &mut *session;
                // Another ball than the default is named for the ball case only: the other cases' bags stay as they were.
                let great = data.ids[if case == Case::Ball { ball_named(std::env::args()) } else { "ITEM_GREAT_BALL".into() }.as_str()];
                let have = firered_native_prototype::shops::in_bag(data, state, great);
                if have > 0 {
                    state.bag.remove(data, great, have);
                }
                if case == Case::Ball {
                    let firered_native_prototype::core::State { bag, events, .. } = &mut *state;
                    let _ = bag.add(data, events, great, 10);
                    // The worst case for the battle's row: four moves with long names, with both arrows shown.
                    if let Some(m) = state.party.first_mut() {
                        m.moves = ["MOVE_POISON_POWDER", "MOVE_SLEEP_POWDER", "MOVE_THUNDER_WAVE", "MOVE_SWORDS_DANCE"].map(|n| data.ids[n]);
                        for slot in 0..4 {
                            m.pp[slot] = data.max_pp(m.moves[slot], m.pp_bonuses, slot);
                        }
                    }
                }
                state.selected_ball = data.ids["ITEM_POKE_BALL"];
            }
            sm.forget_asked = false;
            // WS-11: each case's timeline is its own, from its setting up.
            sm.timeline.clear();
            sm.line_pic = [0; 3];
            sm.flow_wait = 0;
            sm.flow_code = 0;
            sm.mark_seen = None;
            sm.mark_pic = false;
            sm.dex_zoom_pic = false;
            sm.dex_open_pic = false;
            sm.dex_back_pic = false;
            sm.dex_pages = 0;
            let _ = sound.sounds.take_requests();
            sm.forget_keys = 0;
            sm.sub = 0;
            sm.chooser_seen = false;
            sm.forced_seen = false;
            sm.forced_cursor = None;
            sm.escape_ignored = false;
            sm.backed_out = false;
            sm.notes.clear();
            sm.asked = false;
            sm.exp_before = session.state.party.iter().map(|m| m.experience).collect();
            // Each case starts on the same tile: every step check walks one tile south, and twelve of
            // them in a row would end against the route's scenery.
            if case != Case::Dstage {
                s.place("route1", Cell(10, 6), None);
            }
            sm.start_pos = Some((s.game.map.clone(), s.game.position, s.free.position));
            sm.then_run = false;
            sm.music_in_battle = None;
            sm.music_seen.clear();
            // `FR3D_BAR_MOVES` (hidden pictures of the command bar): the lead's four moves, by name, as 'MOVE_A,MOVE_B,MOVE_C,MOVE_D'.
            if let Ok(list) = std::env::var("FR3D_BAR_MOVES") {
                let persistence::Session { data, state, .. } = &mut *session;
                let ids: Vec<u16> = list.split(',').filter_map(|n| data.ids.get(n.trim()).copied()).collect();
                if let (Some(m), 4) = (state.party.get_mut(0), ids.len()) {
                    m.set_moves(data, [ids[0], ids[1], ids[2], ids[3]]);
                }
            }
            let slot = 0;
            // BL-3284: Status and Mark fight a PIDGEY the POKéDEX has as caught; Catch, CatchFull and Ball, the first catch, one it has not.
            if matches!(case, Case::Mark | Case::Status | Case::Catch | Case::CatchFull | Case::Ball) {
                let persistence::Session { data, state, .. } = &mut *session;
                let pidgey = data.ids["SPECIES_PIDGEY"];
                if matches!(case, Case::Mark | Case::Status) {
                    let _ = state.pokedex.set_caught(pidgey, 0);
                } else {
                    state.pokedex = Default::default();
                }
            }
            if matches!(case, Case::Catch | Case::CatchFull | Case::Mark | Case::Ball) {
                session.state.rules = Some(if case != Case::CatchFull { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() });
            }
            if case == Case::CatchFull {
                let lead = session.state.party[0].clone();
                while session.state.party.len() < 6 {
                    session.state.party.push(lead.clone());
                }
            }
            if matches!(case, Case::Twins | Case::Dstage) {
                // D-9's pictures stand on a route's stage with the pair the run names; D-8's are the Twins' on Route 1's.
                let stage = (case == Case::Dstage).then(double_stage);
                {
                    use firered_native_prototype::core::{OtId, Pokemon};
                    let persistence::Session { data, state, .. } = &mut *session;
                    let tackle = data.ids["MOVE_TACKLE"];
                    let team: Result<Vec<Pokemon>, String> = (0..2)
                        .map(|i| {
                            let kind = stage.as_ref().map_or(4, |st| st.mine[i]);
                            let mut m = Pokemon::create(data, &mut state.rng, kind, 80, 31, Some(0), OtId::Player, state.trainer_id)?;
                            m.moves = [tackle, 0, 0, 0];
                            m.pp = [35, 0, 0, 0];
                            Ok(m)
                        })
                        .collect();
                    match team {
                        Ok(team) => state.party = team,
                        Err(e) => {
                            sm.failures.push(format!("{tag}: the team could not be made: {e}"));
                            sm.case += 1;
                            return;
                        }
                    }
                }
                sm.twins_wait = 0;
                // The stage's backdrop is the map the player stands on when the battle begins.
                if let Err(e) = field_screen::begin_double_battle_for_smoke(stage.as_ref().map_or(484, |st| st.trainer), &mut field, &mut s, &mut session, &mut battle) {
                    sm.failures.push(format!("{tag}: the double battle did not start: {e}"));
                    sm.case += 1;
                    return;
                }
                // D-8: the right foe must outlast the first turn (a level-80 TACKLE would end the battle in one), so the next
                // command exists to picture with the left foe's place empty.
                if case == Case::Twins {
                    if let Some(m) = battle.battle.mons.get_mut(3) {
                        m.stats[0] = 250;
                        m.hp = 250;
                    }
                }
                // The two people the field would draw (the smoke has no map's people): the pictures of the pair's two.
                if let Some(st) = &stage {
                    battle.trainer_graphics = Some(st.people.0.to_string());
                    battle.trainer_graphics2 = Some(st.people.1.to_string());
                }
                sm.set(Stage::Fight);
                return;
            }
            if matches!(case, Case::Trainer | Case::Oak | Case::TeamShareTrainer) {
                {
                    let persistence::Session { data, state, .. } = &mut *session;
                    let _ = state.heal_party(data);
                    if case != Case::TeamShareTrainer {
                        state.party.truncate(1);
                    }
                    // BL-3221: the trainer case switches once by the POKéMON button. A twin of the lead comes in, so
                    // the battle is won as before.
                    if case == Case::Trainer {
                        let mut twin = state.party[0].clone();
                        twin.nickname = Some("TWIN".into());
                        state.party.push(twin);
                    }
                }
                sm.money_before = session.state.money;
                if let Err(e) = field_screen::begin_trainer_battle_for_smoke(if case == Case::Oak { 326 } else { 102 }, true, &mut field, &mut s, &mut session, &mut battle) {
                    sm.failures.push(format!("{tag}: the trainer battle did not start: {e}"));
                    sm.case += 1;
                    return;
                }
                sm.set(Stage::Fight);
                return;
            }
            // C07: the lead is a BEEDRILL holding BEEDRILLITE, with TACKLE, and the bag holds the KEY STONE.
            if case == Case::Mega {
                let persistence::Session { data, state, .. } = &mut *session;
                let stone = data.ids.get("ITEM_BEEDRILLITE").copied();
                let Some(stone) = stone else {
                    sm.failures.push(format!("{tag}: no ITEM_BEEDRILLITE in the data"));
                    sm.case += 1;
                    return;
                };
                let mut beedrill = match firered_native_prototype::core::Pokemon::create(data, &mut state.rng, data.ids["SPECIES_BEEDRILL"], 30, 31, Some(0), firered_native_prototype::core::OtId::Player, 1) {
                    Ok(beedrill) => beedrill,
                    Err(e) => {
                        sm.failures.push(format!("{tag}: the BEEDRILL could not be made: {e}"));
                        sm.case += 1;
                        return;
                    }
                };
                beedrill.held_item = stone;
                let tackle = data.ids["MOVE_TACKLE"];
                beedrill.moves = [tackle, 0, 0, 0];
                beedrill.pp = [data.max_pp(tackle, beedrill.pp_bonuses, 0), 0, 0, 0];
                state.party = vec![beedrill];
                if !state.bag.add(data, &mut state.events, firered_native_prototype::mega::KEY_STONE_ITEM, 1) {
                    sm.failures.push(format!("{tag}: the KEY STONE did not go into the bag"));
                    sm.case += 1;
                    return;
                }
            }
            if let Err(e) = field_screen::begin_wild_battle("PIDGEY", 3, slot, &mut field, &mut s, &mut session, &mut battle) {
                sm.failures.push(format!("{tag}: the battle did not start: {e}"));
                sm.case += 1;
                return;
            }
            if !session.state.met_here("route1", session.data.ids["SPECIES_PIDGEY"]) {
                sm.failures.push(format!("{tag}: the wild battle did not record PIDGEY as met on Route 1 (FOUND HERE)"));
            }
            let b = &mut battle.battle;
            match case {
                Case::Win | Case::TeamShare | Case::Intimidate => b.mons[1].hp = 1,
                // C07: the battle as the field made it (MODERN BATTLES, the KEY STONE read from the bag by set_mega); the foe falls to the Mega move.
                Case::Mega => b.mons[1].hp = 1,
                // A foe that lasts the touches (until the lead is poisoned) and hardly hurts.
                Case::Contact => {
                    b.mons[1].ability = 38;
                    b.mons[1].stats[0] = 999;
                    b.mons[1].hp = 999;
                    b.mons[1].stats[1] = 5;
                }
                // Set up above (it returns before this).
                Case::Trainer | Case::Oak | Case::TeamShareTrainer | Case::Twins | Case::Dstage => {}
                // WS-11c: the lead moves first and the foe hardly hurts (a red bar must not faint); RedEnd's foe falls to
                // the first move; Status's lead always hits (POISON POWDER is 75 accurate) and its foe lasts the turns.
                Case::Red | Case::RedEnd | Case::Status => {
                    b.mons[0].stats[3] = 999;
                    b.mons[1].stats[1] = 1;
                    if case == Case::RedEnd {
                        b.mons[1].hp = 1;
                    }
                    if case == Case::Status {
                        b.mons[0].stages[5] = 12;
                    }
                }
                // Survives the first turn; the second wins.
                Case::TwoTurns => {
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                }
                Case::Catch | Case::CatchFull | Case::Mark | Case::Ball => {
                    b.catch_rate = 255;
                    b.mons[1].hp = 1;
                }
                Case::FailCatch => b.catch_rate = 1,
                Case::Run => b.mons[0].stats[3] = 999,
                Case::FailRun => {
                    b.mons[0].stats[3] = 1;
                    b.mons[1].stats[3] = 255;
                }
                // The foe's hit must land (Tackle hits 95%): its accuracy at the top stage.
                Case::SendIn | Case::Choose => {
                    b.mons[0].hp = 1;
                    b.mons[1].stats[1] = 200;
                    b.mons[1].stages[5] = 12;
                }
                Case::Switch | Case::Refused | Case::LevelUp => {}
                Case::Forget | Case::Jump | Case::Keep | Case::Owed | Case::Espeon | Case::Umbreon => b.mons[1].hp = 1,
                // A foe that outlasts five turns and does not hurt: the film's scenes are about the show.
                Case::Film | Case::Sleep => {
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                    b.mons[1].stats[1] = 1;
                    b.mons[1].stats[3] = 1;
                }
                // Strong enough to knock out both, one after the other.
                Case::LoseAfterSwitch => {
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                    b.mons[1].stats[1] = 200;
                    b.mons[1].stages[5] = 12;
                }
                Case::Lose => {
                    b.mons[0].hp = 1;
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                    b.mons[1].stages[5] = 12;
                }
            }
            sm.set(Stage::Fight);
        }
        Stage::Fight => {
            if music.wanted.is_some() && sm.music_in_battle.is_none() {
                sm.music_in_battle = music.wanted;
            }
            if let Some(theme) = music.wanted.filter(|t| battle.active && sm.music_seen.last() != Some(t)) {
                sm.music_seen.push(theme);
            }
            if sm.film && battle.active && !director.choosing() && director.player.white == 0. {
                sm.film_clock += time.delta_secs();
                if sm.film_clock >= 0.33 {
                    sm.film_clock = 0.;
                    sm.film_n += 1;
                    let scene = if case == Case::Film { FILM_SCENES[sm.film_scene.saturating_sub(1).min(FILM_SCENES.len() - 1)] } else { "turn" };
                    shot(&mut c, sm, format!("film-{tag}-{scene}-{:03}", sm.film_n));
                }
            }
            // BL-3233: the opening's stills (a picture changes nothing a case checks): in the trainer's battle the rings, the
            // smear, the white, the wipe, the versus shot, the close shot, the mid shot at the throw and the main view; in
            // the first wild battle the rings and the arrival.
            // (The opening's material is prepared at startup, battle_start::warm: the run's first battle shows its rings.)
            if matches!(case, Case::Trainer | Case::Win | Case::Catch | Case::CatchFull) {
                use battle_director::{Fx, View};
                let at = |f: Fx, k: f32| director.player.fx.is_some_and(|(g, p)| g == f && p >= k);
                let (view, line) = (director.player.view, director.player.showing_line());
                let sent = director.player.shown.len() >= 2;
                let stills = [
                    ("rings", at(Fx::Rings, 0.6)),
                    ("smear", at(Fx::Smear, 0.5)),
                    ("white", at(Fx::White, 0.95)),
                    ("wipe", at(Fx::Wipe, 0.5)),
                    ("versus", view == Some(View::Versus) && line && director.player.fx.is_none()),
                    ("close", view == Some(View::Close) && director.player.throw_t[1].is_some_and(|t| t >= 0.3)),
                    ("mid", view == Some(View::Mid) && director.player.throw_t[1].is_some_and(|t| t >= director.player.release[1] + 0.1)),
                    ("main", case == Case::Trainer && view == Some(View::Main) && sent && director.player.inside[1] == 0. && line),
                    ("arrival", case != Case::Trainer && director.player.shown.len() == 1 && line && director.player.fx.is_none()),
                ];
                for (name, now) in stills {
                    if now && (case == Case::Trainer || matches!(name, "rings" | "arrival")) {
                        shot(&mut c, sm, format!("{tag}-start-{name}"));
                    }
                }
            }
            // R-2 D-9: the opening's shots with both foe people, and both balls in the air at once.
            if case == Case::Dstage {
                use battle_director::{Fx, View};
                let name = double_stage().name;
                let view = director.player.view;
                // (The pose is the view while the wipe plays: a picture asked for at its end is made a few frames later, in the versus shot.)
                let wipe_done = view == Some(View::Pose) && director.player.fx.is_some_and(|(g, p)| g == Fx::Wipe && p >= 0.85);
                let versus = view == Some(View::Versus) && director.player.showing_line() && director.player.fx.is_none();
                let two_balls = matches!((director.player.ball, director.player.second.ball), (Some(battle_director::Ball::Flying(a)), Some(battle_director::Ball::Flying(_))) if a > 0.4);
                for (now, what) in [(wipe_done, "01-pose"), (versus, "02-versus"), (two_balls, "03-two-balls")] {
                    if now {
                        shot(&mut c, sm, format!("dstage-{name}-{what}"));
                    }
                }
            }
            if director.player.showing_line() && director.player.shown.len() == 1 {
                shot(&mut c, sm, format!("{tag}-opening"));
            }
            let used = format!(" used {}!", super::bag_screen::item_name(&session.data, session.data.ids[ball_named(std::env::args()).as_str()]));
            if director.player.shown.last().is_some_and(|l| l.ends_with(&used)) {
                shot(&mut c, sm, format!("{tag}-used-line"));
            }
            if matches!(director.player.ball, Some(battle_director::Ball::Resting(_))) {
                shot(&mut c, sm, format!("{tag}-ball"));
            }
            // BL-3231: the foe's trainer in its throw, just before the hand lets the ball go.
            if director.player.throw_t[1].is_some_and(|t| t >= director.player.release[1] - 0.1) {
                shot(&mut c, sm, format!("{tag}-throw"));
            }
            if !battle.active {
                sm.lines = director.player.shown.clone();
                sm.last_log = battle.battle.log.clone();
                sm.set(Stage::Back);
                return;
            }
            if !director.choosing() {
                return;
            }
            // R-2 D-9: at the first command the main view, then the side view of each battler in turn (the view is set as a look's
            // attack sets it: the camera eases there), each pictured once it has settled; then the battle is played out.
            if case == Case::Dstage {
                let Some(pick) = battle.double_pick.clone() else { return };
                let name = double_stage().name;
                sm.twins_wait += 1;
                match sm.sub {
                    0 if sm.twins_wait >= 60 && pick.battler == 0 && pick.aiming.is_none() => {
                        shot(&mut c, sm, format!("dstage-{name}-04-main"));
                        director.player.view = Some(battle_director::View::Side(0));
                        sm.sub += 1;
                        sm.twins_wait = 0;
                    }
                    1..=4 if sm.twins_wait >= 60 => {
                        let battler = (sm.sub - 1) as usize;
                        shot(&mut c, sm, format!("dstage-{name}-0{}-side-{battler}", 5 + battler));
                        director.player.view = Some(if battler < 3 { battle_director::View::Side(battler + 1) } else { battle_director::View::Main });
                        sm.sub += 1;
                        sm.twins_wait = 0;
                    }
                    // Then the turns play out: a move and a confirm for each.
                    5.. if sm.stage_frames % 10 == 0 => {
                        keys.press(if pick.aiming.is_some() { KeyCode::Space } else { KeyCode::Digit1 });
                    }
                    _ => {}
                }
                return;
            }
            // R-2 D-8: the Twins' commands, pictured once each card is drawn (25 frames), one key at a time.
            if case == Case::Twins {
                // The key that follows a picture is pressed a frame after it (the picture is of the screen before it).
                if let Some(key) = sm.twins_key.take() {
                    keys.press(key);
                    return;
                }
                let Some(pick) = battle.double_pick.clone() else { return };
                sm.twins_wait += 1;
                let aiming = pick.aiming.is_some();
                let waited = sm.twins_wait >= 25;
                let next = |sm: &mut BattleFlowSmoke| {
                    sm.sub += 1;
                    sm.twins_wait = 0;
                };
                match sm.sub {
                    0 if !aiming && pick.battler == 0 && waited => {
                        shot(&mut c, sm, "twins-01-four-cards".into());
                        sm.twins_key = Some(KeyCode::Digit1);
                        next(sm);
                    }
                    1 if aiming && waited => {
                        shot(&mut c, sm, "twins-02-marker-foe".into());
                        sm.twins_key = Some(KeyCode::ArrowRight);
                        next(sm);
                    }
                    2 if aiming && waited => {
                        shot(&mut c, sm, "twins-03-marker-partner".into());
                        sm.twins_key = Some(KeyCode::ArrowLeft);
                        next(sm);
                    }
                    3 if aiming && sm.twins_wait >= 8 => {
                        keys.press(KeyCode::Space);
                        next(sm);
                    }
                    // Then the turns play out: a picture of the next command once a place is empty, a move and a confirm for each.
                    4.. if sm.stage_frames % 10 == 0 => {
                        if battle.battle.absent.iter().any(|a| *a) && !aiming && waited {
                            shot(&mut c, sm, "twins-04-empty-place".into());
                        }
                        keys.press(if aiming { KeyCode::Space } else { KeyCode::Digit1 });
                    }
                    _ => {}
                }
                return;
            }
            if let Some(t) = &battle.team {
                sm.chooser_seen = true;
                if let Some(n) = &t.note {
                    if !sm.notes.contains(n) {
                        sm.notes.push(n.clone());
                    }
                }
                let ask = if t.forced { "Who will you send in?" } else { "Choose a POK" };
                if log.iter().any(|l| l.0.lines().last().is_some_and(|line| line.starts_with(ask))) {
                    sm.asked = true;
                }
                if t.forced && !sm.forced_seen {
                    sm.forced_seen = true;
                    sm.forced_cursor = Some(t.cursor);
                    shot(&mut c, sm, format!("{tag}-chooser"));
                }
            }
            shot(&mut c, sm, format!("{tag}-buttons"));
            // The status case after POISON POWDER landed: the foe's box now carries the badge (BL-3224).
            if case == Case::Status && sm.sub >= 1 {
                shot(&mut c, sm, format!("{tag}-badge"));
            }
            // "Forget which move?" (BL-2967), one key every ten frames. The question stands alone in the text (the compare panel
            // is its own part), so it is looked for in any line.
            if !battle.learn.is_empty() {
                if log.iter().any(|l| l.0.lines().any(|line| line.contains(" wants to learn "))) {
                    sm.forget_asked = true;
                }
                shot(&mut c, sm, format!("{tag}-forget"));
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                let key = match (case, sm.sub) {
                    (Case::Forget, 0..=2) => KeyCode::ArrowRight,
                    (Case::Forget, _) => KeyCode::Space,
                    (Case::Jump, 0) => super::gamepad::FORGET_JUMP[3],
                    (Case::Jump, _) => super::gamepad::FORGET_JUMP[1],
                    (Case::Keep, 0) => KeyCode::ShiftLeft,
                    (Case::Keep, _) => KeyCode::Space,
                    // Any other case: "Do not learn".
                    _ => KeyCode::Digit5,
                };
                sm.sub += 1;
                sm.forget_keys += 1;
                keys.press(key);
                return;
            }
            // The switching cases (D-42), one key every ten frames.
            if matches!(case, Case::Switch | Case::Refused | Case::Choose | Case::LoseAfterSwitch | Case::LevelUp) {
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                let open = battle.team.is_some();
                if open && case != Case::Choose {
                    shot(&mut c, sm, format!("{tag}-chooser"));
                }
                // The chooser stands a few presses' time, drawn, before the keys go on: a picture of it (once per case).
                if open && sm.chooser_open_n < 5 {
                    sm.chooser_open_n += 1;
                    if sm.chooser_open_n == 4 {
                        shot(&mut c, sm, format!("{tag}-chooser-drawn"));
                    }
                    return;
                }
                if !open {
                    sm.chooser_open_n = 0;
                }
                let key = match (case, sm.sub) {
                    (Case::Switch | Case::LoseAfterSwitch | Case::Refused | Case::LevelUp, 0) => {
                        sm.sub = 1;
                        KeyCode::Digit6
                    }
                    (Case::Switch | Case::LoseAfterSwitch | Case::LevelUp, 1) if open => {
                        sm.sub = 2;
                        KeyCode::Digit2
                    }
                    (Case::Switch | Case::LevelUp, 2) => {
                        if !sm.then_run {
                            sm.then_run = true;
                            battle.battle.mons[1].hp = 1;
                            battle.battle.mons[1].stats[1] = 5;
                        }
                        KeyCode::Digit1
                    }
                    (Case::LoseAfterSwitch, 2) => KeyCode::Digit1,
                    (Case::Refused, 1) if open => {
                        sm.sub = 2;
                        KeyCode::Digit1
                    }
                    (Case::Refused, 2) => {
                        sm.sub = 3;
                        KeyCode::Digit3
                    }
                    (Case::Refused, 3) => {
                        sm.sub = 4;
                        KeyCode::ShiftLeft
                    }
                    (Case::Refused, 4) => {
                        sm.backed_out |= !open;
                        battle.battle.mons[0].stats[3] = 999;
                        KeyCode::Digit5
                    }
                    // Attack; the foe knocks the lead out and the chooser comes up.
                    (Case::Choose, 0) if !open => KeyCode::Digit1,
                    // A faint's chooser has no way back.
                    (Case::Choose, 0) => {
                        sm.sub = 1;
                        KeyCode::Escape
                    }
                    (Case::Choose, 1) => {
                        sm.escape_ignored = open;
                        sm.sub = 2;
                        KeyCode::Space
                    }
                    (Case::Choose, 2) => {
                        if !sm.then_run {
                            sm.then_run = true;
                            battle.battle.mons[1].hp = 1;
                            battle.battle.mons[1].stats[1] = 5;
                        }
                        KeyCode::Digit1
                    }
                    _ => return,
                };
                keys.press(key);
                return;
            }
            // WS-11c: the red cases and the status case, one key every ten frames.
            if matches!(case, Case::Red | Case::RedEnd | Case::Status) {
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                const ROWS: [KeyCode; 6] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
                let key = match (case, sm.sub) {
                    // The BAG, the POTION's row, the lead to use it on; then the foe on 1 HP falls to TACKLE.
                    (Case::Red, 0) => {
                        sm.sub = 1;
                        KeyCode::Digit7
                    }
                    // BAG in a battle (0.10.4): a REPEL has no battle use, and FireRed's menu says "REPEL is selected."
                    (Case::Red, 1) if battle.bag.is_some() => {
                        let repel = session.data.ids["ITEM_REPEL"];
                        let row = battle_screen::battle_items(&session, 0).iter().position(|(id, _)| *id == repel);
                        sm.sub = 4;
                        match row {
                            Some(r) if r < ROWS.len() => ROWS[r],
                            _ => {
                                sm.failures.push(format!("{tag}: the BAG's first page does not list the REPEL"));
                                KeyCode::Escape
                            }
                        }
                    }
                    (Case::Red, 4) if battle.bag.is_some() => {
                        let said = battle.bag.as_ref().and_then(|b| b.note.clone());
                        if said.as_deref() != Some("REPEL is selected.") || battle.team.is_some() {
                            sm.failures.push(format!("{tag}: choosing a REPEL in a battle said {said:?}, FireRed says \"REPEL is selected.\""));
                        }
                        // The picture is taken now, a step before the POTION is chosen, so it shows the BAG with FireRed's line.
                        shot(&mut c, sm, format!("{tag}-bag"));
                        sm.sub = 5;
                        return;
                    }
                    (Case::Red, 5) if battle.bag.is_some() => {
                        let potion = session.data.ids["ITEM_POTION"];
                        let row = battle_screen::battle_items(&session, 0).iter().position(|(id, _)| *id == potion);
                        sm.sub = 2;
                        match row {
                            Some(r) if r < ROWS.len() => ROWS[r],
                            _ => {
                                sm.failures.push(format!("{tag}: no POTION on the BAG's first page"));
                                KeyCode::Escape
                            }
                        }
                    }
                    (Case::Red, 2) if battle.team.is_some() => {
                        sm.sub = 3;
                        KeyCode::Digit1
                    }
                    (Case::Red, 2) if battle.bag.is_none() => {
                        sm.sub = 3;
                        return;
                    }
                    (Case::Red, 3) => {
                        battle.battle.mons[1].hp = 1;
                        KeyCode::Digit1
                    }
                    (Case::RedEnd, _) => KeyCode::Digit1,
                    // POISON POWDER, then GROWL, then TACKLE on a foe left 1 HP.
                    (Case::Status, 0) => {
                        sm.sub = 1;
                        KeyCode::Digit1
                    }
                    (Case::Status, 1) => {
                        sm.sub = 2;
                        KeyCode::Digit2
                    }
                    (Case::Status, _) => {
                        battle.battle.mons[1].hp = 1;
                        KeyCode::Digit3
                    }
                    _ => return,
                };
                keys.press(key);
                return;
            }
            // 0.17.2: both battlers asleep; the pictures: the main view, then close from the front each resting motion on the foe and on the
            // Bulbasaur, the foe waking, and the foe awake; then the battle is left by running. A step sets its view and motion, waits for
            // them to settle, and takes its picture (which is of a later frame: the next step is set only after it).
            if case == Case::Sleep && sm.sub < 40 {
                let front = |b: usize| Some(battle_director::View::Front(b));
                if sm.sub == 0 {
                    sm.sub = 1;
                    sm.sub_since = sm.stage_frames;
                    battle.battle.mons[0].status = 3;
                    battle.battle.mons[1].status = 3;
                }
                let t = sm.stage_frames.saturating_sub(sm.sub_since);
                // (name, view)
                let steps: [(&str, Option<battle_director::View>); 5] = [
                    ("sleep-main", None),
                    ("sleep-foe", front(1)),
                    ("sleep-bulbasaur", front(0)),
                    ("sleep-waking-foe", front(1)),
                    ("sleep-woke-foe", front(1)),
                ];
                let n = ((sm.sub - 1) / 2) as usize;
                if n >= steps.len() {
                    sm.sub = 40;
                    sm.then_run = true;
                } else if sm.sub % 2 == 1 && t > 20 {
                    director.player.view = steps[n].1;
                    if steps[n].0 == "sleep-waking-foe" {
                        battle.battle.mons[1].status = 0;
                    }
                    sm.sub += 1;
                    sm.sub_since = sm.stage_frames;
                } else if sm.sub % 2 == 0 && t > if steps[n].0 == "sleep-waking-foe" { 4 } else { 80 } {
                    shot(&mut c, sm, steps[n].0.into());
                    sm.sub += 1;
                    sm.sub_since = sm.stage_frames;
                }
                return;
            }
            // The film: one scene a turn, a move key every ten frames the buttons are up.
            if case == Case::Film {
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                let scene = sm.film_scene;
                match scene {
                    0..=3 => keys.press([KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4][scene]),
                    4 => {
                        // A turn whose first move misses (the script's own miss: no attack animation, the sound of a miss): the
                        // rules' own roll, found by playing a copy of the battle from other seeds (TACKLE is 95 accurate),
                        // then given to the real one.
                        // The foe's SAND-ATTACKs must not decide it: the stage is the move's own.
                        // TACKLE is 100 accurate under MODERN BATTLES: the foe's evasion at the top stage makes a miss likely.
                        battle.battle.mons[0].stages[5] = 6;
                        battle.battle.mons[1].stages[6] = 12;
                        let mut found = None;
                        let (mut played, mut first_error) = (0u32, None);
                        for i in 1..20_000u32 {
                            let seed = i.wrapping_mul(2_654_435_761);
                            let mut copy = battle.battle.clone();
                            copy.rng.state = seed;
                            match copy.play(&battle.data, 0) {
                                Ok(()) => played += 1,
                                Err(e) => {
                                    first_error.get_or_insert(e);
                                    continue;
                                }
                            }
                            if copy.show_events().iter().any(|e| matches!(e, firered_native_prototype::show::ShowEvent::EffectivenessSound { side: 1, result: firered_native_prototype::show::Effect::Missed })) {
                                found = Some(seed);
                                break;
                            }
                        }
                        match found {
                            Some(seed) => battle.battle.rng.state = seed,
                            None => sm.failures.push(format!("film: no seed makes TACKLE miss ({played} turns played, first error {first_error:?})")),
                        }
                        keys.press(KeyCode::Digit1);
                    }
                    _ => {
                        // The last blow: the foe has 1 HP and the attacker's accuracy is at the top stage (it hits).
                        battle.battle.mons[1].hp = 1;
                        battle.battle.mons[0].stages[5] = 12;
                        battle.battle.mons[1].stages[6] = 6;
                        keys.press(KeyCode::Digit1);
                    }
                }
                if sm.film_scene < FILM_SCENES.len() {
                    sm.film_scene += 1;
                }
                return;
            }
            // CH-12: the two ball cases, one key every ten frames the buttons are up.
            if case == Case::Ball {
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                const ROWS: [KeyCode; 6] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];
                let great = session.data.ids[ball_named(std::env::args()).as_str()];
                let key = match (case, sm.sub) {
                    // The row with one kind's ball and the POKe BALL selected has the arrows (two kinds are carried).
                    (Case::Ball, 0) => {
                        sm.sub = 1;
                        KeyCode::ArrowRight
                    }
                    // The picture is taken a step before the throw, so it shows the row with the GREAT BALL selected.
                    (Case::Ball, 1) => {
                        shot(&mut c, sm, format!("{tag}-two-kinds"));
                        sm.sub = 2;
                        if session.state.selected_ball != great || battle.battle.turn != 0 {
                            sm.failures.push(format!("{tag}: the D-pad did not step to the GREAT BALL without a turn passing"));
                        }
                        return;
                    }
                    (Case::Ball, 2) => {
                        sm.sub = 3;
                        KeyCode::KeyC
                    }
                    _ => return,
                };
                keys.press(key);
                return;
            }
            // The throw's own line, and the ball resting on the ground, are pictured by the director's state below.
            // The failed catch or run: once its line is shown, leave by running.
            let seen = |l: &str| director.player.shown.iter().any(|x| x == l);
            if case == Case::TwoTurns && !sm.then_run && director.player.shown.len() > 2 {
                sm.then_run = true;
                battle.battle.mons[1].hp = 1;
            }
            if (case == Case::FailCatch && director.player.shown.iter().any(|l| battle_director::catch_shakes(l).is_some_and(|n| n < 4)))
                || (case == Case::FailRun && seen("Can't escape!"))
            {
                sm.then_run = true;
                battle.battle.mons[0].stats[3] = 999;
            }
            // BL-3234: the SHIFT question of the trainer's next Pokemon ("Will RED change POKéMON?"): B keeps the one in battle.
            if case == Case::TeamShareTrainer && battle.team.is_some() && director.choosing() {
                if sm.stage_frames % 10 == 0 {
                    keys.press(KeyCode::Escape);
                }
                return;
            }
            // BL-3221: in the trainer's battle the POKéMON button opens the chooser and the second Pokémon comes in.
            // A chooser that does not open within three seconds is a failure, said once, and the case goes on.
            if case == Case::Trainer && sm.sub < 2 && director.choosing() {
                if sm.stage_frames % 10 != 0 {
                    return;
                }
                let open = battle.team.is_some();
                if sm.sub == 0 {
                    sm.sub = 1;
                    sm.sub_since = sm.stage_frames;
                    keys.press(KeyCode::Digit6);
                } else if open {
                    sm.sub = 2;
                    keys.press(KeyCode::Digit2);
                } else if sm.stage_frames > sm.sub_since + 180 {
                    sm.sub = 2;
                    sm.failures.push(format!("{tag}: the POKéMON button did not open the chooser in a trainer's battle"));
                }
                return;
            }
            // Sent in: the newcomer wins at once (the foe on 1 HP, its attack back to normal).
            if case == Case::SendIn && !sm.then_run && director.player.shown.iter().skip(2).any(|l| l.starts_with("Go! ")) {
                sm.then_run = true;
                battle.battle.mons[1].hp = 1;
                battle.battle.mons[1].stats[1] = 5;
            }
            // Contact: poisoned, the lead's next touch ends it (the foe on 1 HP).
            if case == Case::Contact && battle.battle.mons[0].status != 0 && battle.battle.mons[1].hp > 1 {
                battle.battle.mons[1].hp = 1;
            }
            if sm.stage_frames % 10 != 0 {
                return;
            }
            // C07: M while the button is on offer and not lit, then the move.
            let mega_press = case == Case::Mega && battle.battle.mega_offer().is_some() && !battle.battle.mega.choice[0];
            keys.press(match (case, sm.then_run) {
                (Case::Mega, _) => if mega_press { KeyCode::KeyM } else { KeyCode::Digit1 },
                (Case::SendIn, _) if battle.team.is_some() => KeyCode::Space,
                (Case::TwoTurns | Case::SendIn, _) => KeyCode::Digit1,
                (_, true) | (Case::Run | Case::FailRun, _) => KeyCode::Digit5,
                (Case::Catch | Case::CatchFull | Case::Mark | Case::FailCatch | Case::Ball, _) => KeyCode::KeyC,
                (Case::Win | Case::Lose | Case::TeamShare | Case::TeamShareTrainer | Case::Intimidate | Case::Contact, _) => KeyCode::Digit1,
                (Case::Switch | Case::Refused | Case::Choose | Case::LoseAfterSwitch | Case::LevelUp, _) => KeyCode::Digit1,
                (Case::Forget | Case::Jump | Case::Keep | Case::Owed | Case::Espeon | Case::Umbreon | Case::Trainer | Case::Film | Case::Oak | Case::Twins | Case::Dstage | Case::Sleep, _) => KeyCode::Digit1,
                (Case::Red | Case::RedEnd | Case::Status, _) => KeyCode::Digit1,
            });
        }
        Stage::Back => {
            if director.returning() {
                shot(&mut c, sm, format!("{tag}-return"));
                return;
            }
            // A level-up past the kind's evolution level evolves it after the battle (BL-3010; the owed case's
            // Bulbasaur reaches 25): B stops it in the hold, A closes FireRed's "stopped evolving" line.
            if let Some(run) = &evo.run {
                // The clock cases let the scene run (#1047): a picture of the new kind on the stage, then of "Congratulations!", and A closes it.
                if matches!(case, Case::Espeon | Case::Umbreon) {
                    use super::evolution_screen::Phase;
                    match run.phase {
                        Phase::Hold(t) if t >= super::evolution_screen::REVEAL_AT + 1.0 => shot(&mut c, sm, format!("{tag}-evolving")),
                        Phase::Done => {
                            // The picture is asked on the first frame of "Congratulations!"; A comes on a later one.
                            if sm.shots.contains(&format!("{tag}-evolved")) {
                                if sm.stage_frames % 10 == 0 {
                                    keys.press(KeyCode::Space);
                                }
                            } else {
                                shot(&mut c, sm, format!("{tag}-evolved"));
                            }
                        }
                        _ => {}
                    }
                    return;
                }
                // STOP is a tap made in the scene (BL-3229): the button goes down and up until it has stopped.
                match run.phase {
                    super::evolution_screen::Phase::Stopped | super::evolution_screen::Phase::Done => {
                        keys.release(KeyCode::ShiftLeft);
                        if sm.stage_frames % 10 == 0 {
                            keys.press(KeyCode::Space);
                        }
                    }
                    _ if sm.stage_frames % 20 == 0 => keys.press(KeyCode::ShiftLeft),
                    _ if sm.stage_frames % 20 == 10 => keys.release(KeyCode::ShiftLeft),
                    _ => {}
                }
                return;
            }
            // Not started yet: the battle's level-ups are still queued for it (it starts the next frame).
            if evo.blocks_field() || !evo.queue.is_empty() || !battle.evolve_after.is_empty() {
                return;
            }
            // A whiteout's lines are read first (the lose cases), then FireRed's after-whiteout script
            // (EventScript_AfterWhiteOutMomHeal at home, EventScript_AfterWhiteOutHeal at a Center) runs to its end:
            // the player has control only after it, so the step is timed from there.
            if s.game.dialogue.is_some() || field.after_whiteout.is_some() || field.active() {
                if sm.stage_frames % 8 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            // D-9's pictures stood on another route for its backdrop: the step is judged on the case's usual tile.
            if case == Case::Dstage {
                s.place("route1", Cell(10, 6), None);
            }
            sm.start_pos = Some((s.game.map.clone(), s.game.position, s.free.position));
            sm.step_secs = 0.;
            sm.set(Stage::Step);
        }
        Stage::Step => {
            let (map, cell, free) = sm.start_pos.clone().unwrap_or_else(|| (String::new(), Cell(-1, -1), [0., 0.]));
            let moved = s.game.map == map && (s.game.position != cell || (s.free.position[0] - free[0]).hypot(s.free.position[1] - free[1]) > 0.3);
            sm.step_secs += time.delta_secs();
            // Design A5 test 3: a step within a second of being back (a turn to face down first).
            if moved || sm.step_secs > 1.0 {
                // Expected lines per ending (design A3).
                // FireRed's lines break with \n (sText_TargetFainted, sText_PkmnGainedEXP): read as one line.
                let has = |p: &str| sm.lines.iter().any(|l| l.replace('\n', " ").contains(p));
                let lines_ok = match case {
                    Case::Win => has(" fainted!") && has("EXP. Points!"),
                    Case::Intimidate => has("INTIMIDATE cuts") && has(" fainted!"),
                    Case::Contact => has("POISON POINT poisoned") && has(" fainted!"),
                    // C07: the scene's line, both pictures and the win after it.
                    Case::Mega => has("BEEDRILL has Mega Evolved into MEGA BEEDRILL!") && ["mega-offer", "mega-evolved"].iter().all(|n| sm.shots.iter().any(|s| s == n)) && has("Wild PIDGEY fainted!"),
                    // Every line of the winning turn was played, after the first turn's.
                    Case::TwoTurns => has("EXP. Points!") && !sm.last_log.is_empty() && sm.lines.ends_with(&sm.last_log) && sm.lines.len() > sm.last_log.len() + 2,
                    Case::Catch => has("Gotcha!") && has("data was") && has("was added to your team.") && sm.mark_seen == Some(false) && sm.dex_pages == 1,
                    Case::Mark => has("Gotcha!") && !has("data was") && has("was added to your team.") && sm.mark_seen == Some(true) && sm.dex_pages == 0,
                    // CT-4 with CT-3: the question answered YES and "A" typed; the name is on the Pokemon in the Box the line names, and on none in the team.
                    Case::CatchFull => {
                        let boxed = session.state.storage.boxes.iter().enumerate().find_map(|(b, slots)| slots.iter().flatten().find(|m| m.nickname.as_deref() == Some("A")).map(|_| b));
                        has("Gotcha!") && has("data was") && has("was transferred to") && !has("was added to your team.")
                            && session.state.party.iter().all(|m| m.nickname.is_none())
                            && boxed.is_some_and(|b| has(&format!("BOX \u{201c}{}.\u{201d}", session.state.storage.name(b))))
                    }
                    // CH-12: the player's own line, then the catch; the GREAT BALL is counted down, stored on the Pokemon and
                    // the selected ball.
                    Case::Ball => {
                        let data = &session.data;
                        let great = data.ids[ball_named(std::env::args()).as_str()];
                        has(&format!("{} used {}!", session.state.player_name(), super::bag_screen::item_name(data, great)))
                            && has("Gotcha!")
                            && has("was added to your team.")
                            && firered_native_prototype::shops::in_bag(data, &session.state, great) == 9
                            && session.state.selected_ball == great
                            && session.state.party.last().is_some_and(|m| m.poke_ball == great)
                    }
                    Case::FailCatch => sm.lines.iter().any(|l| battle_director::catch_shakes(l).is_some_and(|n| n < 4)) && has("Got away safely!"),
                    Case::Run => has("Got away safely!"),
                    Case::FailRun => has("Can't escape!") && has("Got away safely!"),
                    // The lead faints, the next goes in, and the battle is won.
                    // One healthy left: FireRed's party screen all the same.
                    Case::SendIn => has("BULBASAUR fainted!") && has("Go! PIDGEY!") && has("EXP. Points!") && sm.chooser_seen,
                    Case::Switch => {
                        // The foe moved against the newcomer, and both shared the experience equally.
                        let go = sm.lines.iter().position(|l| l == "Go! SKY!");
                        let foe_moved = go.is_some_and(|i| sm.lines[i + 1..].iter().any(|l| l.contains(" used ")));
                        let gains: Vec<i64> = session
                            .state
                            .party
                            .iter()
                            .zip(&sm.exp_before)
                            .take(2)
                            .map(|(m, b)| i64::from(m.experience) - i64::from(*b))
                            .collect();
                        sm.asked
                            && has("BULBASAUR, come back!")
                            && foe_moved
                            && has("EXP. Points!")
                            && has("BULBASAUR gained")
                            && has("SKY gained")
                            && gains.len() == 2
                            && gains[0] > 0
                            && gains[0] == gains[1]
                    }
                    Case::Refused => {
                        let note = |p: &str| sm.notes.iter().any(|n| n.contains(p));
                        note("BULBASAUR is already in battle!") && note("RATTATA has no energy left to battle!") && sm.backed_out && has("Got away safely!")
                    }
                    Case::Choose => {
                        sm.forced_seen
                            && sm.asked
                            && sm.forced_cursor == Some(1)
                            && sm.escape_ignored
                            && has("BULBASAUR fainted!")
                            && !has("come back")
                            && has("Go! SKY!")
                            && has("EXP. Points!")
                    }
                    Case::LevelUp => {
                        let lead = session.state.party.first();
                        let up = |n: u8| sm.lines.iter().any(|l| l.replace('\n', " ") == format!("BULBASAUR grew to LV. {n}!"));
                        up(sm.level_before + 1)
                            && up(sm.level_before + 2)
                            && lead.is_some_and(|m| m.level == sm.level_before + 2 && m.stats[0] > sm.max_hp_before)
                            // The lead is switched out for the second Pokemon before the battle's first turn (it still shares the
                            // experience, FireRed's way), so the battle box beside the "grew to" lines is the second one's: its level
                            // and numbers do not move with the benched one's growth (BL-3232's box is checked in the forget case,
                            // where the grower is the battler).
                            && {
                                let at = |n: u16| sm.box_at_grew.iter().find(|(l, ..)| *l == n).copied();
                                let (first, last) = (at(u16::from(sm.level_before) + 1), at(u16::from(sm.level_before) + 2));
                                let own = |t: Option<(u16, u16, u16, u16, u16)>| t.is_some_and(|(_, hp, max, now_hp, now_max)| max == now_max && hp == now_hp);
                                own(first) && own(last) && first.map(|t| (t.1, t.2)) == last.map(|t| (t.1, t.2))
                            }
                            && has("EXP. Points!")
                            // Bulbasaur learns LEECH SEED at 7 into its free slot (BL-2967).
                            && (!(sm.level_before < 7 && sm.level_before + 2 >= 7) || has("BULBASAUR learned LEECH SEED!"))
                    }
                    Case::Forget | Case::Jump | Case::Keep | Case::Owed => {
                        let d = &session.data;
                        let id = |n: &str| d.ids[n];
                        let lead = session.state.party.first();
                        let moves = |names: [&str; 4]| lead.is_some_and(|m| m.moves == names.map(id));
                        let exact = |l: &str| sm.lines.iter().any(|x| x == l);
                        let asked_lines = exact("BULBASAUR is trying to learn VINE WHIP.") && exact("But BULBASAUR can't learn more than four moves.");
                        match case {
                            Case::Forget => {
                                asked_lines
                                    && sm.forget_asked
                                    && exact("1, 2, and... ... ... Poof!")
                                    && exact("BULBASAUR forgot TAIL WHIP.")
                                    && exact("And...")
                                    && exact("BULBASAUR learned VINE WHIP!")
                                    && moves(["MOVE_TACKLE", "MOVE_GROWL", "MOVE_LEECH_SEED", "MOVE_VINE_WHIP"])
                                    && lead.is_some_and(|m| m.level == 10 && m.pp[3] == d.moves[&id("MOVE_VINE_WHIP")].pp)
                                    && has("EXP. Points!")
                                    // BL-3232: the battler grows here, so at the "grew to" line its box already shows the new
                                    // level's maximum HP, with the battle's own current HP.
                                    && sm.box_at_grew.iter().find(|t| t.0 == u16::from(sm.level_before) + 1).is_some_and(|&(_, hp, max, now_hp, now_max)| max > sm.max_hp_before && max == now_max && hp == now_hp)
                            }
                            // Three presses, not one: the first press of a move's button forgets nothing.
                            Case::Jump => {
                                asked_lines
                                    && sm.forget_asked
                                    && sm.forget_keys == 3
                                    && exact("BULBASAUR forgot GROWL.")
                                    && !exact("BULBASAUR forgot TAIL WHIP.")
                                    && exact("BULBASAUR learned VINE WHIP!")
                                    && moves(["MOVE_TACKLE", "MOVE_VINE_WHIP", "MOVE_LEECH_SEED", "MOVE_TAIL_WHIP"])
                                    && lead.is_some_and(|m| m.level == 10 && m.pp[1] == d.moves[&id("MOVE_VINE_WHIP")].pp)
                                    && has("EXP. Points!")
                            }
                            Case::Keep => {
                                asked_lines
                                    && sm.forget_asked
                                    && exact("BULBASAUR did not learn VINE WHIP.")
                                    && !has("forgot")
                                    && moves(["MOVE_TACKLE", "MOVE_GROWL", "MOVE_LEECH_SEED", "MOVE_TAIL_WHIP"])
                                    && lead.is_some_and(|m| m.level == 10)
                            }
                            _ => {
                                exact("BULBASAUR is trying to learn SWEET SCENT.")
                                    && exact("But BULBASAUR can't learn more than four moves.")
                                    && exact("BULBASAUR did not learn SWEET SCENT.")
                                    && !has("can't learn SWEET SCENT in this version yet")
                                    && moves(["MOVE_TACKLE", "MOVE_GROWL", "MOVE_LEECH_SEED", "MOVE_VINE_WHIP"])
                                    && lead.is_some_and(|m| m.level == 25 && m.owed_moves.is_empty())
                            }
                        }
                    }
                    Case::LoseAfterSwitch => {
                        has("BULBASAUR, come back!")
                            && has("Go! SKY!")
                            && has("SKY fainted!")
                            && has("Go! BULBASAUR!")
                            && has("is out of usable POKéMON!")
                    }
                    Case::Lose => has("is out of usable POKéMON!"),
                    // BL-3234: after the battler's own experience line come the one line for the rest of the team and the
                    // second one's "grew to LV." line, the level fanfare asked between them; in the trainer's battle all
                    // of it before the foe's next Pokemon is sent out. The gains are told in the result's notes.
                    Case::TeamShare | Case::TeamShareTrainer => {
                        let flat: Vec<String> = sm.lines.iter().map(|l| l.replace('\n', " ")).collect();
                        let at = |p: &dyn Fn(&str) -> bool| flat.iter().position(|l| p(l.as_str()));
                        let own = at(&|l| l.starts_with("BULBASAUR gained") && l.ends_with("EXP. Points!"));
                        let team = at(&|l| l == field_screen::TEAM_SHARE_LINE);
                        let grew = at(&|l| l == format!("PIDGEY grew to LV. {}!", sm.level_before + 1));
                        let sent = at(&|l| l.ends_with("sent out CATERPIE!"));
                        let fanfare_between = match (team, grew) {
                            (Some(t), Some(g)) => {
                                let line_at = |n: usize| sm.timeline.iter().position(|m| matches!(m, Moment::Line(_, l) if l.replace('\n', " ") == flat[n]));
                                match (line_at(t), line_at(g)) {
                                    (Some(a), Some(b)) => sm.timeline[a..b].iter().any(|m| matches!(m, Moment::Sound(_, r) if sound_words(r).starts_with("fanfare") && sound_words(r).contains("LEVEL_UP"))),
                                    _ => false,
                                }
                            }
                            _ => false,
                        };
                        let party = &session.state.party;
                        let gain = |i: usize| party.get(i).map_or(0, |m| i64::from(m.experience) - i64::from(sm.exp_before.get(i).copied().unwrap_or(0)));
                        sm.notes.push(format!("the battler gained {} EXP. Points, the benched one {} (half, rounded down, at least 1)", gain(0), gain(1)));
                        // The trainer's battle has two foes (two shares): the half is read in the wild battle, where it is one.
                        let half = if case == Case::TeamShare { (gain(0) / 2).max(1) } else { gain(1) };
                        let order = matches!((own, team, grew), (Some(a), Some(b), Some(c)) if a < b && b < c);
                        let before_next = case == Case::TeamShare || matches!((grew, sent), (Some(g), Some(s)) if g < s);
                        let on_screen = case == Case::TeamShare || sent.is_some();
                        order && fanfare_between && before_next && on_screen && gain(1) == half && party.get(1).is_some_and(|m| m.level > sm.level_before)
                    }
                    // #1047: EEVEE grew to LV. 21, the scene was shown and the lead is the kind the clock gives.
                    Case::Espeon | Case::Umbreon => {
                        let want = if case == Case::Espeon { "SPECIES_ESPEON" } else { "SPECIES_UMBREON" };
                        has("EEVEE grew to LV. 21!")
                            && has("EXP. Points!")
                            && session.state.party.first().is_some_and(|m| m.species == session.data.ids[want] && m.level == 21)
                            && ["evolving", "evolved"].iter().all(|n| sm.shots.iter().any(|s| *s == format!("{tag}-{n}")))
                    }
                    // Every scene was played and the last blow won it.
                    Case::Film => sm.film_scene == FILM_SCENES.len() && has(" fainted!"),
                    // 0.17.2: the three pictures were taken and the battle was left by running.
                    Case::Sleep => ["sleep-main", "sleep-foe", "sleep-bulbasaur", "sleep-waking-foe", "sleep-woke-foe"].iter().all(|n| sm.shots.iter().any(|s| s == n)),
                    // OAK's first talk was said and the rival's first Pokemon fainted.
                    Case::Oak => has("OAK: Oh, for Pete's sake") && has(" fainted!"),
                    // R-2 D-8: the four pictures were taken and the battle was played to its end.
                    Case::Twins => ["twins-01-four-cards", "twins-02-marker-foe", "twins-03-marker-partner", "twins-04-empty-place"].iter().all(|n| sm.shots.iter().any(|s| s == n)),
                    // R-2 D-9: the pictures of the run were taken (the pose, the versus shot, the main view, a side view of each battler).
                    Case::Dstage => {
                        let name = double_stage().name;
                        let wanted = ["01-pose", "02-versus", "04-main", "05-side-0", "06-side-1", "07-side-2", "08-side-3"];
                        wanted.iter().all(|w| sm.shots.iter().any(|s| *s == format!("dstage-{name}-{w}")))
                    }
                    // BL-3221: with a switch by choice in it (the lead called back, its twin sent in).
                    Case::Trainer => {
                        has(", come back!") && has("Go! TWIN!") && has("WEEDLE fainted!") && has("BUG CATCHER RICK sent out CATERPIE!") && has(&format!("{} defeated BUG CATCHER RICK!", session.state.player_name())) && session.state.money == sm.money_before + 72
                    }
                    // WS-11c: the beep asked while red and stopped when the POTION lifted the bar, before the win.
                    Case::Red => has(" fainted!") && super::sound_proof::beep_stopped_before(&sm.timeline, " fainted!"),
                    // The beep asked, and (the general rule) stopped by the battle's end.
                    Case::RedEnd => has(" fainted!") && super::sound_proof::beep_asked(&sm.timeline),
                    Case::Status => has("was poisoned!") && has("hurt by poison") && has("ATTACK fell!") && has(" fainted!"),
                };
                // BL-3226: the waits are counted (`owed_presses`): a wait that went missing would pass every other check.
                let waits_ok = !matches!(case, Case::Win | Case::TeamShare) || {
                    let owed = owed_presses(&has);
                    let pressed = sm.wait_presses - sm.case_presses;
                    if pressed != owed {
                        sm.failures.push(format!("{tag}: pressed {pressed} times at a waiting line, FireRed's strings give {owed}: {:?}", sm.lines));
                    }
                    pressed == owed
                };
                let opening = matches!(case, Case::Trainer | Case::Oak | Case::TeamShareTrainer | Case::Twins | Case::Dstage) || sm.lines.first().is_some_and(|l| l == "Wild PIDGEY appeared!");
                // WS-11b: the case's sounds against its own lines, by rule.
                let ids = &session.data.ids;
                let proof = super::sound_proof::check(&sm.timeline, |name| ids.get(&format!("SPECIES_{}", name.replace([' ', '-'], "_"))).copied());
                // (The sound rules are the single battle's: the double's own sounds are R-2 D-9's.)
                let sounds_ok = proof.faults.is_empty() || matches!(case, Case::Twins | Case::Dstage);
                // BL-3203: a catch's music in FireRed's order: the battle's song, silence from the click's fanfare on,
                // then the catch's own song (the wild victory theme where the import has no caught.wav yet).
                let after_catch = if music.base.join("music").join("caught.wav").exists() { "caught" } else { "victory_wild" };
                let music_ok = !matches!(case, Case::Catch | Case::CatchFull | Case::Mark | Case::Ball) || sm.music_seen.ends_with(&["battle_wild", music::NO_SONG, after_catch]);
                let ok = moved && lines_ok && opening && sounds_ok && music_ok && waits_ok;
                if !ok {
                    sm.failures.push(format!("{tag}: mark seen {:?}, dex pages {}, moved {moved}, lines ok {lines_ok}, opening {opening}, music {:?}, sounds {:?}: {:?}; level {} -> {:?}, max HP before {}, box at each grew line (level, hp, max, battle hp, battle max) {:?}", sm.mark_seen, sm.dex_pages, sm.music_seen, proof.faults, sm.lines, sm.level_before, session.state.party.first().map(|m| (m.level, m.stats[0])), sm.max_hp_before, sm.box_at_grew));
                }
                let timeline: Vec<String> = sm
                    .timeline
                    .iter()
                    .map(|m| match m {
                        Moment::Line(f, t) => format!("{f} line {}", t.replace('\n', " ")),
                        Moment::Sound(f, r) => format!("{f} sound {}", sound_words(r)),
                    })
                    .collect();
                sm.results.push(serde_json::json!({
                    "case": tag, "passed": ok, "stepped_within_a_second": moved, "seconds_to_step": sm.step_secs,
                    "sounds_ok": sounds_ok, "sound_faults": proof.faults,
                    "sound_rules_checked": proof.checked.iter().map(|(r, n)| serde_json::json!({ "rule": r, "times": n })).collect::<Vec<_>>(),
                    "timeline": timeline,
                    "lines": sm.lines, "battle_music": sm.music_in_battle, "music_in_order": sm.music_seen, "music_ok": music_ok, "chooser_seen": sm.chooser_seen,
                    "forced_chooser": sm.forced_seen, "forced_cursor": sm.forced_cursor, "notes": sm.notes, "asked": sm.asked, "back_on": [s.game.map, s.game.position.0, s.game.position.1],
                }));
                sm.case += 1;
                sm.set(Stage::Begin);
            } else {
                keys.press(KeyCode::ArrowDown);
            }
        }
    }
}

/// The presses the `win` and team-share cases owe at a waiting line (BL-3226): one at each of these lines that was said, as FireRed's strings
/// for "Wild PIDGEY appeared!", "PIDGEY fainted!", the experience line and "grew to" end in a page wait. The team-share line waits for A too
/// (`field_screen::TEAM_SHARE_ID`, a page id: the owner, it must not pass by itself), so a case that says it owes its press (BUG-26e99f10: the
/// team-share case pressed once more than it owed, on every run). `has` is whether a line said holds the phrase.
fn owed_presses(has: &dyn Fn(&str) -> bool) -> u32 {
    let wait_of = |phrase: &str, id: &str| u32::from(has(phrase) && firered_native_prototype::engine::waits_for_button(id));
    wait_of("Wild PIDGEY appeared!", "sText_WildPkmnAppeared")
        + wait_of(" fainted!", "STRINGID_TARGETFAINTED")
        + wait_of("EXP. Points!", "STRINGID_PKMNGAINEDEXP")
        + wait_of(" grew to LV.", "STRINGID_PKMNGREWTOLV")
        + wait_of(field_screen::TEAM_SHARE_LINE, field_screen::TEAM_SHARE_ID)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ball_case_throws_the_ball_that_is_named() {
        let args = |a: &[&str]| super::ball_named(a.iter().map(|s| s.to_string()));
        assert_eq!(args(&["game", "--battle-flow-ball", "ITEM_ULTRA_BALL", "--battle-flow-ball-shots"]), "ITEM_ULTRA_BALL");
        assert_eq!(args(&["game", "--battle-flow-ball-shots"]), "ITEM_GREAT_BALL");
    }

    use super::*;

    /// BUG-26e99f10: the team-share case's lines owe one press more than the same battle's lines without the team-share line: the line
    /// waits for A, as `field_screen::TEAM_SHARE_ID` (a page id) says, so the press the smoke makes there is owed, not counted as extra.
    #[test]
    fn the_team_share_line_owes_its_press() {
        assert!(firered_native_prototype::engine::waits_for_button(field_screen::TEAM_SHARE_ID), "the team-share line waits for A");
        let win = ["Wild PIDGEY appeared!", "PIDGEY fainted!", "BULBASAUR gained 52 EXP. Points!", "PIDGEY grew to LV. 4!"];
        let share: Vec<&str> = win[..3].iter().copied().chain([field_screen::TEAM_SHARE_LINE, win[3]]).collect();
        let owed = |lines: &[&str]| owed_presses(&|p: &str| lines.iter().any(|l| l.contains(p)));
        assert_eq!(owed(&share), owed(&win) + 1, "the team-share line is owed its press");
    }

    #[test]
    fn every_case_by_default_and_named_ones_in_order() {
        assert_eq!(select_cases(None).0, CASES.to_vec());
        let (cases, failures) = select_cases(Some("lose, win,twoturns"));
        assert_eq!(cases, vec![Case::Win, Case::TwoTurns, Case::Lose]);
        assert!(failures.is_empty());
    }

    #[test]
    fn an_unknown_or_empty_list_fails_the_run() {
        let (cases, failures) = select_cases(Some("win,nope"));
        assert_eq!(cases, vec![Case::Win]);
        assert_eq!(failures.len(), 1);
        assert!(!select_cases(Some(",")).1.is_empty());
    }
}
