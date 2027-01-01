//! The battle director (BL-2927 step W2; design BATTLE-start-end-and-whiteout.md part A; 0.11.0 W-1). It sits between
//! the battle rules, which still resolve a turn at once, and the screen. The rules leave a list of events beside
//! their log (`firered_native_prototype::show`): one per show command FireRed's own scripts ran, in the order they ran
//! them, with each line of the log in its place. The director turns that list into timed beats and plays them;
//! nothing here or anywhere else guesses what happened from an HP number or the words of a line (WS-2).
//!
//! - Start (A2): two white flashes and a fade to black, the stage fades in, "Wild PIDGEY appeared!",
//!   "Go! CHARMANDER!" with the Pokemon coming out of its ball, then the buttons. Nothing can be chosen before
//!   the buttons.
//! - Each choice: the turn's events one by one, then the buttons again, or the ending (A3): the last lines, then
//!   the battle returns to the field by itself (fade out, back, fade in). Esc no longer leaves a world battle; the
//!   practice battle on B keeps its own Esc and is not directed.
//!   - a line is printed by FireRed's printer at the TEXT SPEED (talk.rs); the script goes on once it is printed (Cmd_printstring), after
//!     the frames of a waitmessage that follows it (Cmd_waitmessage);
//!   - an attack animation starts the attacker's own clip (physical, special or status) and waits for it; the hit
//!     animation starts the target's hurt clip and shakes the camera; a miss or a move with no effect shows neither;
//!   - the health bar runs from the old HP to the new at FireRed's own pace, and the number follows the bar;
//!   - the status icon changes where the script updates it; a faint plays the faint clip and the Pokemon is gone;
//!     a recall and a send-out take the Pokemon into and out of its ball.
//! - The catch (W3, A3): the ball flies in an arc and the Pokemon shrinks into it, the ball drops and
//!   rocks once per shake the formula gave (0 to 3), then bursts open with FireRed's line for that count
//!   and the battle goes on, or clicks shut: "Gotcha! PIDGEY was caught!", "PIDGEY was added to your
//!   team." (or "... was sent to the PC."), and the battle returns.
//! - Confirm (Space or Enter; A on a controller) passes a waiting page or a text-only line; no animation beat is passed or
//!   hurried by a press or a held button (D-462). Game speed (2x, 4x) speeds the beats up. After the return, movement waits for the fade and keys held
//!   during the battle do not carry over as a step.
use firered_native_prototype::{POKE_DOLLAR, sound::CryMode};
use super::{Preferences, battle_screen};
use bevy::prelude::*;
use firered_native_prototype::show::{self, AttackClass, ShowEvent};
use std::collections::VecDeque;

/// What the stage does for an event, read by the models and the camera.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Act {
    /// The attacker plays its own clip.
    Attack { side: usize, class: AttackClass, at_self: bool, move_id: String },
    /// A body plays one of its model's clips, asked by the move's own file.
    Clip { side: usize, clip: usize },
    /// The target plays its hurt clip (and the camera shakes).
    Hit { side: usize },
    /// The Pokemon plays its faint clip and stays down.
    Faint { side: usize },
}

/// One step of a battle's presentation.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Beat {
    /// One piece of the opening's effect over the whole screen (battle_start.rs draws it): the rings, the smear, the white,
    /// the wipe that draws it off, or the short fade of a battle with nobody to face.
    Fx(Fx),
    /// The stage's camera goes to this view (a cut), between events.
    View(View),
    /// A line of battle text (printstring): the next beat starts once the printer is done with it, or on confirm after that.
    Line(String),
    /// A line and the waitmessage after it: it stays this many GAME FRAMES once printed (Cmd_waitmessage counts frames; they are counted on the
    /// printer's own clock, the real one, not the beat clock a hold stands still).
    Message(String, f32),
    /// A page FireRed's text waits on (its "\\p": the text printer waits for A): shown until confirm, with the prompt.
    /// The flag: the page is followed by "\\p" in its own string, so the next line is that string's next page, printed by the same
    /// printer (text.c RENDER_STATE_CLEAR keeps the delay and hasPrintBeenSpedUp); false when the string ends here and the next line is a
    /// new string (BattlePutTextOnWindow, a new AddTextPrinter).
    Page(String, bool),
    /// The prize line (STRINGID_PLAYERGOTMONEY: player got yen amount for winning): the amount counts up from 0 to `amount` over
    /// `PRIZE_COUNT_SECS` (a press does not skip the count), then the line stays like a Page when `waits` (FireRed text waits), else until
    /// it is printed (a waitmessage after it is its own Wait). `before` and `after` are the text either side of the number.
    Prize { before: String, amount: u32, after: String, waits: bool },
    /// The victory music starts (battle_script_commands.c 3219 at a wild battle's first experience line; battle_main.c
    /// 3739-3758 at a trainer's defeat line): `wild` says it is the first, which only a wild battle has.
    WinMusic { wild: bool },
    /// A line shown while that side's Pokemon comes out of its ball (the opening's "Go!" and "sent out").
    LineOut(String, usize),
    /// FireRed's pause, in seconds.
    Wait(f32),
    /// The player's own Pokemon, already out beside him as the follower and first in the party, walks into its place with no ball
    /// (Let's Go): its walking clip plays while it comes up from behind him, then it cries.
    WalkIn(usize),
    /// The opening's HP cards come in, all in one frame (BUG-5e1a7b47): `wait` frames after the last Pokemon of the send-outs stands (0 where
    /// none is sent out), then `hold` frames to the next beat. No send-out beat of an opening shows a card.
    CardsIn { wait: u32, hold: u32 },
    /// The buttons: the queue waits here for the player's choice.
    Choose,
    /// A screen of the after-catch flow (after_catch.rs) is open: the queue waits here until the player has answered it.
    Flow(FlowStage),
    /// The battle is over: fade out, back to the field, fade in.
    Return,
    /// The ball (its item number) flies in an arc to the Pokemon, which shrinks into it, and the ball falls (W3).
    Throw(u16),
    /// The ball (its item number) flies to a GHOST, which winds back and lunges out of its way, and the ball drops and is gone
    /// (BallThrowGhostDodged, battle_anim_scripts.s; GhostBallDodge, battle_anim_special.c). Nothing shrinks into it.
    Dodge(u16),
    /// The SILPH SCOPE's unveiling (B_ANIM_SILPH_SCOPED, General_SilphScoped): the GHOST's picture is pinched away and the Pokemon it
    /// hid stands in its place, with its own name in the box.
    Unveil,
    /// The ball lies on the ground and rocks once.
    Rock,
    /// The ball bursts open and the Pokemon comes back out.
    BreakOut,
    /// The ball clicks shut: caught.
    Click,
    /// Starts something on the stage (no time of its own).
    Act(Act),
    /// A critical hit, a faint or the hit that ends a battle (MO-22): its hold and camera, under BATTLE SCENES FULL. No time of its own.
    Moment(MomentKind),
    /// A move's look (ML-5): the attacker's clip plays and the move's parts are drawn for the length of the move's row
    /// (move_looks.rs); `plays` false (a move with no effect) shows nothing but its line. The target's hurt, the camera's
    /// shake and the bar stay the engine's own HitAnimation and HealthBarUpdate that follow it.
    /// `size`: how big the hit shows (MO-17: 0 under a quarter of the target's HP lost, 1 under a half, 2 more), from the bar's own numbers.
    MoveLook { side: usize, target: usize, move_id: String, class: AttackClass, at_self: bool, plays: bool, charging: bool, turn: u8, size: u8 },
    /// Waits until the look playing has reached its hit frame (ML-12, amended): the engine's HitAnimation, the bar and the hit sound
    /// start there while the look plays on. No look (or none left): no wait.
    UntilHit,
    /// Waits until the look playing is over: the next line, buttons or look do not begin over it.
    UntilLookEnd,
    /// ALLY SWITCH: the two allies (battler numbers) slide past each other to the other's place over `SWAP_SECS`, and from then on each place
    /// holds what the other held (box, ball, state): `Player::slide` moves the models, the swap of the places' own data is at the end.
    Swap(usize, usize),
    /// The engine's own word that a side is away from the stage (FLY, DIG, DIVE, BOUNCE) or back.
    Away { side: usize, away: bool },
    /// A Mega Evolution (MG-10): the scene between its two lines, a look on the Pokemon of `side` (the stones glow, the sphere of
    /// light closes round it, its model changes inside the sphere to the form's `key`, the sphere breaks, it cries, the Mega mark
    /// shines). With the scenes off (`Player::scenes`) it is the model changing at once. `shiny`: the form's shiny model.
    Mega { side: usize, key: String, shiny: bool },
    /// SH-4: the sparkle of the shiny Pokemon that came out just now, on the battlers of `mask` (bit n: battler n), FireRed's
    /// TryShinyAnimation (battle_anim_special.c 2040-2200): the opening waits for it (Intro_WaitForShinyAnimAndHealthbox).
    Sparkle(u8),
    /// Waits for what the stage started (waitanimation, waitstate).
    WaitAct,
    /// The health bar of a side runs from `from` to `to` (FireRed's pace); the number follows.
    Bar { side: usize, from: u16, to: u16, max: u16 },
    /// The battle box shows this HP now (datahpupdate).
    Hp { side: usize, to: u16, max: u16 },
    /// The status icons change now: (side, status1, status2).
    Icons(Vec<(u8, u32, u32)>),
    /// The weather's kind from here on (`ShowEvent::WeatherChanged`).
    Weather(u8),
    /// The Pokemon went back into its ball (the ball's item number).
    Recall(usize, u16),
    /// The fainted Pokemon on a side is taken back into its ball, as Let's Go shows it; a wild one has none.
    FaintRecall(usize),
    /// What the battle box shows for the Pokemon that is about to come out (switchinanim), then it comes out of its
    /// ball (the ball's item number).
    SendOut(BoxMon, u16),
    /// The experience bar fills (WS-7): FireRed's 13 frames' wait, then its pace; `level_up` ends it full.
    ExpFill { side: usize, from: u32, to: u32, max: u32, level_up: bool, stats: Option<(u16, u16)> },
    /// The level-up window (Cmd_drawlvlupbox): page 1 the gains, a press, page 2 the new stats, a press (the stats are the Pokemon's own order).
    LevelUp { before: [u16; 6], after: [u16; 6] },
    /// A sound, `after` seconds from now (W-3): FireRed's own at the event's moment.
    Sound(Ask, f32),
    /// The cry of the Pokemon on a side, in an occasion (W-3): the faint's low cry.
    Cry(usize, CryMode),
    /// The Pokemon that fainted is gone from the stage.
    Gone(usize),
    /// One of Let's Go's engine effects (`engine_effect`) on a battler, as its event comes.
    Engine(usize, &'static str),
}

/// The screens of what follows a catch, FireRed's order (battle scripts BattleScript_SuccessBallThrow): the Pokedex page of a kind caught
/// for the first time (displaydexinfo), and the nickname question with its naming screen (trygivecaughtmonnick).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FlowStage {
    Dex,
    Ask,
}

/// The pieces of a battle's opening, in the order a battle from the field plays them (BL-3233, Let's Go's own start).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fx {
    /// Three POKe BALL rings stand over the field's picture.
    Rings,
    /// The field's picture is pulled sideways into streaks, the rings with it.
    Smear,
    /// The screen goes to white.
    White,
    /// The white is drawn off to the right, showing the stage (a trainer's battle).
    Wipe,
    /// The white fades away, showing the stage (a battle with nobody to face).
    WhiteFade,
}
impl Fx {
    /// Seconds at 1x: the owner's reference video, second by second (1:18.0, 1:18.7, 1:19.4, 1:22.0).
    pub(super) fn secs(self) -> f32 {
        match self {
            Fx::Rings | Fx::Smear => 0.7,
            Fx::White => 0.4,
            Fx::Wipe => 0.5,
            Fx::WhiteFade => 0.3,
        }
    }
}
/// What the full-window effect shows now (the shader's inputs, all 0 to 1 but `wipe`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FxParams {
    /// The field's picture is under it (rings, smear, white); else the stage is under it and only white is drawn.
    pub field: bool,
    /// How far the rings have grown (0 to 1 over the rings and the smear together).
    pub grow: f32,
    pub smear: f32,
    pub white: f32,
    /// The wipe's progress (its soft edge goes left to right); -1 when none.
    pub wipe: f32,
}

/// What the director asks the sound player for (W-3): a hook of sound_hooks.rs's table, or a Pokemon's cry by its
/// kind, occasion and side (FireRed's pan: -25 for the player's side, 25 for the other, PlayCry_ByMode's callers).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ask {
    Hook(&'static str),
    /// A hook at a side's pan (FireRed's PlaySE12WithPanning for a battler's sound).
    HookAt(&'static str, i32),
    /// `of` is the battler who cries, where the game knows him (two of a kind on one side sound from one place).
    Cry { species: String, mode: CryMode, pan: i32, of: Option<usize> },
    /// An effect by FireRed's name, from a battle string's {PLAY_SE}.
    Effect(String),
    /// m4aSongNumStop of a hook's effect (the low-HP beep).
    Stop(&'static str),
    /// One of a move's own sounds (ML-6, move_sounds.rs): an effect by its number at a pan.
    EffectAt(u16, i32),
    /// A move's sound already sounding slides to a pan (SE12PanpotControl).
    PanOf(u16, i32),
    /// A made move's own wave, by its file.
    Wave(String),
    /// The same at a pan: one its file says is heard from one of the two.
    WaveAt(String, i32),
}

/// GetHPBarLevel's HP_BAR_RED (battle_interface.c): not full, and 1 to 9 of the bar's 48 pixels.
pub(super) fn bar_red(hp: u16, max: u16) -> bool {
    if hp == 0 || hp >= max {
        return false;
    }
    let pixels = (u32::from(hp) * 48 / u32::from(max.max(1))).max(1);
    pixels <= 9
}

/// The {PLAY_SE} sounds of a battle string by its id, in order (battle_message.c: a rule over every string of the
/// engine's table, which keeps FireRed's control codes; GOTAWAYSAFELY, the FLED lines, 123POOF, OUTOFSAFARIBALLS ...).
pub(super) fn string_sounds(id: &str) -> Vec<String> {
    let Some(text) = firered_native_prototype::engine::active().and_then(|all| all.strings.get(id)) else { return vec![] };
    text.split("{PLAY_SE ").skip(1).filter_map(|rest| rest.split('}').next()).map(str::to_owned).collect()
}

/// The pan of a battler's sound effects (PlayerHandlePlaySE / OpponentHandlePlaySE: SOUND_PAN_ATTACKER -64 for the
/// player's side, SOUND_PAN_TARGET 63 for the other; SE_FAINT the same in each controller's faint).
pub(super) fn effect_pan(side: usize) -> i32 {
    if side & 1 == 0 { -64 } else { 63 }
}

/// A made wave's ask: panned to the side its file says it is heard from, plain where the file does not say.
fn own_wave(path: String, heard: Option<u8>, side: usize, target: usize) -> Ask {
    match heard {
        Some(who) => Ask::WaveAt(path, effect_pan(if who == 0 { side } else { target })),
        None => Ask::Wave(path),
    }
}

/// FireRed's pan for a side's cries (battle_controller_player.c -25, battle_controller_opponent.c 25).
fn side_pan(side: usize) -> i32 {
    if side & 1 == 0 { -25 } else { 25 }
}

/// ShouldPlayNormalMonCry (battle_gfx_sfx_util.c 1045): a Pokemon with a status condition, or whose HP bar is yellow
/// or red (GetHPBarLevel: 48 pixels, green above 24), comes out with the WEAK cry.
pub(super) fn send_out_cry(hp: u16, max: u16, status: u32) -> CryMode {
    if status != 0 {
        return CryMode::Weak;
    }
    if hp >= max {
        return CryMode::Normal;
    }
    let mut pixels = u32::from(hp) * 48 / u32::from(max.max(1));
    if pixels == 0 && hp > 0 {
        pixels = 1;
    }
    if pixels > 24 { CryMode::Normal } else { CryMode::Weak }
}

/// The sounds of a show event that FireRed gives one, as beats in their place (W-3). Read from FireRed's code:
/// Cmd_effectivenesssound (battle_script_commands.c 1883-1925), the stat arrows (battle_anim_utility_funcs.c 521-523),
/// the status animations (battle_anim_scripts.s Status_*), the fanfare command.
fn event_sounds(e: &ShowEvent) -> Vec<Beat> {
    // A battler's sound plays on its side (Cmd_effectivenesssound at the target's, the stat and status animations at
    // their battler's: BattleAnimAdjustPanning); a pan FireRed gives as 0 stays 0 (Status_Freeze's SE_M_ICY_WIND).
    let side = match e {
        ShowEvent::EffectivenessSound { side, .. }
        | ShowEvent::PlayStatChangeAnimation { side, .. }
        | ShowEvent::PlayAnimation { side, .. }
        | ShowEvent::StatusAnimation { side, .. }
        | ShowEvent::Status2Animation { side, .. } => Some(usize::from(*side)),
        _ => None,
    };
    let beats = plain_event_sounds(e);
    let Some(side) = side else { return beats };
    beats
        .into_iter()
        .map(|b| match b {
            Beat::Sound(Ask::Hook(h), after) if h != "status.freeze" => Beat::Sound(Ask::HookAt(h, effect_pan(side)), after),
            other => other,
        })
        .collect()
}

/// AnimTask_StatsChange's switch on the animation's argument (battle_anim_utility_funcs.c; battle_anim.h 41-48): the arrows go
/// up for STAT_ANIM_PLUS1 and PLUS2 (15 and 39, plus the stat) and the two MULTIPLE_PLUS (55, 56), down for MINUS1 and MINUS2
/// (22 and 46, plus the stat) and the two MULTIPLE_MINUS (57, 58); any other argument ends the task with no arrows and no sound.
fn stats_change_goes_down(arg: u8) -> Option<bool> {
    match arg {
        15..=21 | 39..=45 | 55 | 56 => Some(false),
        22..=28 | 46..=52 | 57 | 58 => Some(true),
        _ => None,
    }
}

/// A stat stage change's look on the Pokemon whose stat moved, at the moment FireRed plays it (with its sound, which `event_sounds` gives
/// the same event): FireRed's stripes run up or down over the Pokemon (the stat's own colours; fuller for two stages). PlayStatChangeAnimation (the command
/// that checks whether the stat can move: `plays` false shows nothing) and PlayAnimation B_ANIM_STATS_CHANGE (one stat's script) are
/// the two ways the engine launches it. Every source of a stat change (a move, an ability, an item) goes through them.
fn stat_look_of(e: &ShowEvent) -> Option<Beat> {
    let (side, id) = match e {
        ShowEvent::PlayStatChangeAnimation { side, stats, down, by_two, multiple, plays: true } => {
            let stat = if *multiple || stats.len() != 1 { None } else { stats.first().and_then(|s| usize::from(*s).checked_sub(1)).filter(|s| *s < 7) };
            (*side, firered_native_prototype::move_looks::stat_look_id(*down, *by_two, stat))
        }
        ShowEvent::PlayAnimation { side, anim, arg, .. } if anim == "B_ANIM_STATS_CHANGE" => {
            let down = stats_change_goes_down(*arg)?;
            let (by_two, stat) = match *arg {
                15..=21 => (false, Some(usize::from(*arg - 15))),
                22..=28 => (false, Some(usize::from(*arg - 22))),
                39..=45 => (true, Some(usize::from(*arg - 39))),
                46..=52 => (true, Some(usize::from(*arg - 46))),
                56 | 58 => (true, None),
                _ => (false, None),
            };
            (*side, firered_native_prototype::move_looks::stat_look_id(down, by_two, stat))
        }
        _ => return None,
    };
    let side = usize::from(side);
    Some(Beat::MoveLook { side, target: side, move_id: id, class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 })
}

/// The status condition's animation of a show event, as the look of its own row (ML-13): the bits are FireRed's own
/// (battle_gfx_sfx_util.c 174-201, the order of InitAndLaunchChosenStatusAnimation): freeze, poison (or toxic), burn, sleep,
/// paralysis; then infatuation, confusion, curse, nightmare.
/// A trapped turn's animation (BattleScript_WrapTurnDmg: playanimation BS_ATTACKER, B_ANIM_TURN_TRAP): FireRed has no status animation
/// for WRAPPED; General_TurnTrap plays the trapping move's own look on the trapped Pokemon each turn it is hurt. The engine names the move
/// after a colon (`B_ANIM_TURN_TRAP:MOVE_WRAP`), and FireRed's own script for that move plays on the trapped Pokemon alone (`status_looks::trap_id`).
fn turn_trap_look_of(e: &ShowEvent) -> Option<Beat> {
    let ShowEvent::PlayAnimation { side, anim, .. } = e else { return None };
    let move_id = anim.strip_prefix("B_ANIM_TURN_TRAP:")?;
    let side = usize::from(*side);
    Some(Beat::MoveLook { side, target: side, move_id: firered_native_prototype::status_looks::trap_id(move_id).into(), class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 })
}

/// LEECH SEED's drain (BattleScript_LeechSeedTurnDrain: playanimation BS_ATTACKER, B_ANIM_LEECH_SEED_DRAIN): General_LeechSeedDrain takes its
/// two Pokemon from the animation's argument (the HP receiver, the seeder, is the animation's attacker; the drained one its target) and
/// goes to Move_ABSORB, so ABSORB's own look plays from the seeder's side to the seeded Pokemon's. The event's side is the drained one.
fn leech_seed_look_of(e: &ShowEvent) -> Option<Beat> {
    let ShowEvent::PlayAnimation { side, anim, arg } = e else { return None };
    if anim != "B_ANIM_LEECH_SEED_DRAIN" {
        return None;
    }
    // The seeder is the animation's argument (animArg1 = gBattlerTarget), any of the four battlers of a double.
    let (drained, seeder) = (usize::from(*side), usize::from(*arg));
    // Class Status marks the look as the drain's own (no attack clip plays: `is_own_look`).
    Some(Beat::MoveLook { side: seeder, target: drained, move_id: "MOVE_ABSORB".into(), class: AttackClass::Status, at_self: false, plays: true, charging: false, turn: 0, size: 1 })
}

fn status_look_of(e: &ShowEvent) -> Option<Beat> {
    let (side, key) = match e {
        ShowEvent::StatusAnimation { side, status } => {
            let s = *status;
            let key = if s == 1 << 5 {
                "B_ANIM_STATUS_FRZ"
            } else if s == 1 << 3 || s & (1 << 7) != 0 {
                "B_ANIM_STATUS_PSN"
            } else if s == 1 << 4 {
                "B_ANIM_STATUS_BRN"
            } else if s & 0x7 != 0 {
                "B_ANIM_STATUS_SLP"
            } else if s == 1 << 6 {
                "B_ANIM_STATUS_PRZ"
            } else {
                return None;
            };
            (*side, key)
        }
        ShowEvent::Status2Animation { side, status2 } => {
            let s = *status2;
            let key = if s & (0xF << 16) != 0 {
                "B_ANIM_STATUS_INFATUATION"
            } else if s & 0x7 != 0 {
                "B_ANIM_STATUS_CONFUSION"
            } else if s & (1 << 28) != 0 {
                "B_ANIM_STATUS_CURSED"
            } else if s & (1 << 27) != 0 {
                "B_ANIM_STATUS_NIGHTMARE"
            } else {
                return None;
            };
            (*side, key)
        }
        _ => return None,
    };
    // A status condition's look is the look of its own row (`status_looks`) on the afflicted Pokemon, as a stat change's is.
    let side = usize::from(side);
    Some(Beat::MoveLook { side, target: side, move_id: key.into(), class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 })
}

/// The weather's own sequence (Brilliant Diamond's, made under these names): at the line that starts or ends it, and again at
/// each turn end that says it goes on. Nothing is played where it is not made (`Beat::MoveLook`'s own rule below).
fn weather_look(id: &str) -> Beat {
    Beat::MoveLook { side: 0, target: 0, move_id: id.into(), class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 }
}

/// The name of the sequence a change of the weather plays (`ShowEvent::WeatherChanged`'s kinds).
fn weather_sequence(kind: u8) -> &'static str {
    ["B_ANIM_WEATHER_END", "B_ANIM_SUN_CONTINUES", "B_ANIM_RAIN_CONTINUES", "B_ANIM_HAIL_CONTINUES", "B_ANIM_SANDSTORM_CONTINUES"].get(usize::from(kind)).copied().unwrap_or("B_ANIM_WEATHER_END")
}

/// The weather kind whose sequence `id` is, by its start's name or its turn's end's.
fn weather_kind_of(id: &str) -> Option<u8> {
    (0..5u8).find(|&k| weather_sequence(k) == id || firered_native_prototype::made_move::weather_turn_end(weather_sequence(k)) == Some(id))
}

/// Whether a look id is a weather sequence's.
pub(super) fn is_weather_look(id: &str) -> bool {
    weather_kind_of(id).is_some()
}

/// (length, row length, hit) of a look in seconds: a weather's sequence that is drawn from its made file (`drawn`) lasts that file.
/// It has no row, so it was cut at the short plain beat: its screen darkened, stayed four pictures and was bright again from one
/// picture to the next (BUG-5e1a7ba7).
fn weather_lengths(id: &str, drawn: Option<&firered_native_prototype::made_move::Made>, turn: u8, ours: (f32, f32, f32)) -> (f32, f32, f32) {
    match drawn.filter(|_| is_weather_look(id)) {
        Some(m) => (m.secs(turn), m.secs(turn), m.hit_secs(turn).min(m.secs(turn))),
        None => ours,
    }
}

/// Whether a weather sequence's look is switched off: the kind it names, or for the end's the kind that ended.
pub(super) fn weather_held(id: &str, ended: u8, switches: [bool; 4]) -> bool {
    weather_kind_of(id).is_some_and(|k| !crate::battle_stage::weather_on(if k == 0 { ended } else { k }, switches))
}

/// event_sounds before the side's pan.
fn plain_event_sounds(e: &ShowEvent) -> Vec<Beat> {
    let hook = |h: &'static str| Beat::Sound(Ask::Hook(h), 0.);
    match e {
        ShowEvent::EffectivenessSound { result, .. } => match result {
            show::Effect::SuperEffective => vec![hook("hit.super")],
            show::Effect::NotVeryEffective => vec![hook("hit.weak")],
            show::Effect::Normal => vec![hook("hit.normal")],
            show::Effect::Missed | show::Effect::NoEffect => vec![],
        },
        ShowEvent::PlayStatChangeAnimation { down, plays: true, .. } => vec![hook(if *down { "stat.down" } else { "stat.up" })],
        // The same animation launched for ONE stat (BattleScript_StatUp and StatDown: playanimation B_ANIM_STATS_CHANGE with
        // sB_ANIM_ARG1): AnimTask_StatsChange plays the sound for both ways it is launched (battle_anim_utility_funcs.c 521-523).
        ShowEvent::PlayAnimation { anim, arg, .. } if anim == "B_ANIM_STATS_CHANGE" => match stats_change_goes_down(*arg) {
            Some(down) => vec![hook(if down { "stat.down" } else { "stat.up" })],
            None => vec![],
        },
        // InitAndLaunchChosenStatusAnimation (battle_gfx_sfx_util.c 174-188), its order and tests: freeze, poison (or
        // toxic), burn, sleep, paralysis (Status_Paralysis has no sound).
        ShowEvent::StatusAnimation { status, .. } => {
            let s = *status;
            if s == 1 << 5 {
                // playsewithpan SE_M_ICY_WIND, then waitplaysewithpan SE_M_HAIL after 17 frames.
                vec![hook("status.freeze"), Beat::Sound(Ask::Hook("status.freeze.hail"), 17. / 60.)]
            } else if s == 1 << 3 || s & (1 << 7) != 0 {
                // loopsewithpan SE_M_TOXIC, SOUND_PAN_TARGET, 13, 6: six times, 13 frames apart.
                (0..6).map(|i| Beat::Sound(Ask::Hook("status.poison"), (i * 13) as f32 / 60.)).collect()
            } else if s == 1 << 4 {
                vec![hook("status.burn")]
            } else if s & 0x7 != 0 {
                vec![hook("status.sleep")]
            } else {
                vec![]
            }
        }
        // The same function for status2 (189-201): infatuation, confusion, curse, nightmare (WRAPPED's animation does
        // not exist). Status_Infatuation: SE_M_CHARM three times, 15 frames apart; Status_Confusion none; Status_Curse
        // and Status_Nightmare: SE_M_NIGHTMARE.
        ShowEvent::Status2Animation { status2, .. } => {
            let s = *status2;
            if s & (0xF << 16) != 0 {
                (0..3).map(|i| Beat::Sound(Ask::Hook("status.infatuation"), (i * 15) as f32 / 60.)).collect()
            } else if s & 0x7 != 0 {
                vec![]
            } else if s & ((1 << 28) | (1 << 27)) != 0 {
                vec![hook("status.curse")]
            } else {
                vec![]
            }
        }
        // A line FireRed's string gives a sound ({PLAY_SE}): at the line.
        ShowEvent::Line { id: Some(id), .. } => string_sounds(id).into_iter().map(|e| Beat::Sound(Ask::Effect(e), 0.)).collect(),
        ShowEvent::Effect { name } => vec![Beat::Sound(Ask::Effect(name.clone()), 0.)],
        ShowEvent::Fanfare { song } => firered_native_prototype::sound_hooks::fanfare_hook(song).map(hook).into_iter().collect(),
        _ => vec![],
    }
}

impl Beat {
    /// Takes no time: the player applies it and goes on to the next at once.
    fn instant(&self) -> bool {
        matches!(self, Beat::Act(_) | Beat::Moment(_) | Beat::MoveLook { .. } | Beat::Away { .. } | Beat::View(_) | Beat::Weather(_) | Beat::Hp { .. } | Beat::Icons(_) | Beat::Gone(_) | Beat::Engine(..) | Beat::Sound(..) | Beat::Cry(..) | Beat::WinMusic { .. })
    }
}

/// Frames of Special_LevelUp's healthbox flash (AnimTask_FlashHealthboxOnLevelUp: 8 up and 8 down in steps of 2), the bar full.
const LEVEL_UP_FRAMES: u32 = 16;

/// The Mega Evolution scene's sounds that come before the break, as a part of the scene's length (MG-10): the stones glow as it
/// begins, the sphere of light closes round the Pokemon. FireRed's own effects, as nothing of Let's Go's is played here.
const MEGA_SOUNDS: [(f32, &str); 2] = [(0., "stat.up"), (0.12, "ghost.teleport")];

/// A moment that is no move's (MO-18): a critical hit, a faint, the hit that ends a battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MomentKind {
    Crit,
    Ending,
}

/// The shots the camera takes now (MO-20): how much of each of [the user, wide, the target] and how each is changed (`big_moments::style_mods`),
/// everything scaled by `amount` (a moment eases in and out; a big move's is 1), the side that moves and the side it moves at.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shot {
    pub weights: [f32; 3],
    pub mods: [firered_native_prototype::big_moments::ShotMod; 3],
    pub amount: f32,
    pub side: usize,
    pub target: usize,
    /// The camera turns round what it looks at by this many radians (the Mega scene's quarter circle, MO-28); 0 for every other shot.
    pub swing: f32,
}

/// What a hit asks the stage to leave on the ground (MO-21, BS-7): the marks (name, scale) at the Pokemon of `side`; `serial` counts up.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MarkEvent {
    pub serial: u32,
    pub marks: Vec<(String, f32)>,
    pub side: usize,
    pub kind: String,
    /// The ground under `side`'s Pokemon is cleared of its marks (a faint begins): `marks` is empty.
    pub clear: bool,
}

/// The staging of the look playing (BATTLE SCENES FULL): its big-move table row if it is one, its step, and whether its hit has been
/// reached (the hold, the mark).
#[derive(Clone, Debug, PartialEq)]
struct BigRun {
    serial: u32,
    mv: Option<firered_native_prototype::big_moments::BigMove>,
    windup: f32,
    step: u8,
    kind: String,
    side: usize,
    target: usize,
    turn: u8,
    charging: bool,
    armed: bool,
    /// Where Let's Go's timeline cuts the camera (a part of the look), O4 (MO-37): the look has the three shots without being a big move.
    cut: Option<f32>,
}

/// A critical hit, a faint or the hit that ends a battle playing (MO-22): `t` of `secs`, on `side`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MomentRun {
    kind: MomentKind,
    t: f32,
    secs: f32,
    side: usize,
}

/// The look playing: which move, who and at whom, and how far in (seconds at 1x, whatever the game's speed) of how long.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    pub serial: u32,
    pub side: usize,
    pub target: usize,
    pub move_id: String,
    pub at_self: bool,
    /// The first turn of a two-turn move: the look is a charge on the user.
    pub charging: bool,
    /// The engine's own turn number of the animation (sB_ANIM_TURN): which turn of the move's rows the look plays.
    pub turn: u8,
    pub t: f32,
    /// How long the look plays: the row's length, or FireRed's own for that turn when that is longer (never over MAX_LOOK_SECS).
    pub length: f32,
    /// The row's own length (move_looks.rs): the effect kit draws its parts over this, not over `length`.
    pub row_length: f32,
    /// Where the row's hit is, in seconds: the engine's HitAnimation starts here (ML-12).
    pub hit_secs: f32,
    /// Seconds still to wait before the look's own clock starts: the attacker's own clip is playing and its effect leaves it only
    /// when that clip lets the move go (`Player::attack_release`). Nothing of the look (parts, screen tasks, sounds) shows before.
    pub delay: f32,
}

/// What the screen tasks show beyond the Pokemon's poses (move_tasks.rs `Out`): all zero outside a look.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ScreenFx {
    pub tint: [f32; 4],
    pub battler_tint: [[f32; 4]; firered_native_prototype::move_tasks::SIDES],
    pub battler_shade: [[f32; 3]; firered_native_prototype::move_tasks::SIDES],
    pub camera: [f32; 3],
    pub ground: [f32; 3],
    pub backdrop: Option<firered_native_prototype::move_tasks::Backdrop>,
    /// A stat change's stripes over one Pokemon (FireRed's StatsChangeAnimation): which side, as the stage draws them now.
    pub stripe: Option<Stripe>,
}

/// The stripes of a stat change look as they show this frame: the Pokemon's side, the colours and direction, how much they show
/// (0 to 1: FireRed's blend out of 16) and how far they have run in FireRed's pixels (three a frame, up or down).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stripe {
    pub side: usize,
    pub stripe: firered_native_prototype::move_looks::StatStripe,
    pub alpha: f32,
    pub scroll_px: f32,
}

/// What a side's battle box shows (the director's own copy, so a switch or a bar can be shown in its time).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct BoxMon {
    pub side: usize,
    /// The name the box shows (a nickname), and the kind it is (which model draws it).
    pub name: String,
    pub species: String,
    pub level: u16,
    pub hp: u16,
    pub max: u16,
    pub status: u32,
    /// The model it wears beyond its kind's own: a Mega Evolution's key (with the shiny suffix for a shiny one); None as itself.
    pub form: Option<String>,
}

impl BoxMon {
    /// SH-3: it wears a shiny model (its form key ends with the shiny suffix, `Mon::form_key`).
    pub fn shiny(&self) -> bool {
        self.form.as_deref().is_some_and(|f| f.ends_with(firered_native_prototype::mega::SHINY))
    }
    /// The kind's key by the one rule (battle::kind_key_of), never the name the box shows.
    pub fn kind_key(&self) -> String {
        firered_native_prototype::battle::kind_key_of(&self.species)
    }
    /// The key of the model that draws it: its form's, else its kind's.
    pub fn model_key(&self) -> String {
        self.form.clone().unwrap_or_else(|| self.kind_key())
    }
}

/// Where the ball is, for the stage to draw (W3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ball {
    /// In the trainer's hand, before the throw lets it go.
    Held,
    /// In flight, 0 at the thrower to 1 at the Pokemon.
    Flying(f32),
    /// Back from the Pokemon it took in to the trainer's hand, 0 to 1.
    Returning(f32),
    /// On the ground, tilted by this many radians.
    Resting(f32),
    /// Bursting open, 0 to 1.
    Opening(f32),
}

/// The three camera views (WS-4): the main one, the attacker's side for its clip, and back for the hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum View {
    Main,
    Side(usize),
    /// A trainer's battle, as the white draws off: the foe's trainer alone, in its pose (BL-3233).
    Pose,
    /// Behind the player's trainer, the foe's trainer across from him, speed lines behind them.
    Versus,
    /// The foe's trainer's head and the hand with the ball, as the throw winds up.
    Close,
    /// The foe's trainer whole, as the ball leaves its hand.
    Mid,
    /// The foe's trainer, beaten, whole in the frame as its defeat line is said (a trainer's battle with its trainer on the stage).
    Beaten,
    /// A catch, close: the ball on the ground from its landing through the rocks and the click or the lid's opening (Let's Go
    /// shows its catch from near the ball); the throw's flight and a send-out or a return keep the wide view. ONE rule keeps a
    /// Pokemon out of the lens: a Pokemon's `inside` value changes only while the view is the wide one (the break-out returns to
    /// the wide view as the Pokemon starts to come out, as a send-out does), so the close camera never has a Pokemon in front of it.
    Ball,
    /// A battler seen from the front, close (the sleep look's pictures).
    Front(usize),
}
impl View {
    /// One of the shots of a trainer's opening, which the camera cuts to (the main and the side views ease).
    pub(super) fn is_cut(self) -> bool {
        matches!(self, View::Pose | View::Versus | View::Close | View::Mid | View::Ball | View::Beaten)
    }
}

/// The ball's flight; then the ball's own fall clip (85 frames of 60 a second) settles it on the ground.
const THROW_SECS: f32 = 0.7;
/// The longest a look waits for its attacker's clip to let the move go.
const MAX_LAUNCH_WAIT_SECS: f32 = 1.5;
/// The SILPH SCOPE's unveiling (General_SilphScoped, battle_anim_scripts.s): SE_M_TELEPORT as it starts, SE_M_MINIMIZE 48 frames in
/// as the GHOST begins to be pinched narrow (AnimTask_TransformMon), the picture swapped at the narrowest and drawn out again.
const UNVEIL_PINCH_AT: f32 = 48. / 60.;
const UNVEIL_HALF_SECS: f32 = 0.4;
const UNVEIL_SECS: f32 = UNVEIL_PINCH_AT + 2. * UNVEIL_HALF_SECS;
/// A ball a GHOST dodges (BallThrowGhostDodged): the GHOST winds back as the ball comes, lunges at it (AnimTask_WindUpLunge, 6 frames
/// back, 16 forward, 16 back) and the ball drops where it was (GhostBallDodge); this long after the ball reaches the GHOST all is over.
const DODGE_LUNGE_BEFORE: f32 = 0.35;
const DODGE_DROP_SECS: f32 = 0.75;
/// How far a dodging GHOST steps back and then forward, in metres.
const DODGE_BACK_M: f32 = 0.2;
const DODGE_FORWARD_M: f32 = 0.45;
/// The GHOST's step `t` seconds after it began to dodge (the wind-up back, the lunge forward, the return), in metres toward the
/// other side.
pub(super) fn dodge_lunge(t: f32) -> f32 {
    let ease = |k: f32| {
        let k = k.clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    const BACK: f32 = 6. / 60.;
    const FORWARD: f32 = 16. / 60.;
    const RETURN: f32 = 16. / 60.;
    if t <= 0. {
        0.
    } else if t < BACK {
        -DODGE_BACK_M * ease(t / BACK)
    } else if t < BACK + FORWARD {
        -DODGE_BACK_M + (DODGE_BACK_M + DODGE_FORWARD_M) * ease((t - BACK) / FORWARD)
    } else {
        DODGE_FORWARD_M * (1. - ease((t - BACK - FORWARD) / RETURN))
    }
}
/// How narrow the unveiled GHOST's spot is `t` seconds into the unveiling, 0 to 1 (and whether the picture is swapped by then).
pub(super) fn unveil_squeeze(t: f32) -> (f32, bool) {
    let k = (t - UNVEIL_PINCH_AT) / UNVEIL_HALF_SECS;
    if k <= 0. {
        (0., false)
    } else if k < 1. {
        (k * k * (3. - 2. * k), false)
    } else {
        let back = (k - 1.).min(1.);
        (1. - back * back * (3. - 2. * back), true)
    }
}
/// The lengths of the ball's own clips (Let's Go's capture01 clips of the Poke Ball's pack, in frames of 60 a second;
/// tools/letsgo/import_letsgo_balls.py names them): what a beat lasts. A ball model whose clip is another length has it
/// stretched over the beat (battle_stage `clip_moment`).
pub(super) const ABSORB_SECS: f32 = 20. / 60.;
pub(super) const OPEN_SECS: f32 = 21. / 60.;
/// SH-4: the seconds a sparkle waits once the Pokemon stands: AnimTask_ShinySparkles' 60 frames count from the moment its sprite is
/// visible (as its ball opens), which the send-out has already spent.
const SPARKLE_WAIT_SECS: f32 = firered_native_prototype::shiny::WAIT_FRAMES / firered_native_prototype::shiny::FPS - OPEN_SECS;

/// A send-out with Let's Go's ball light: its file and when the parts of the send-out come, in seconds from the beat's start.
#[derive(Clone, Copy, Debug)]
struct SendLight {
    id: &'static str,
    /// The file's frames a second, its burst's first frame and its length.
    rate: f32,
    appear: f32,
    secs: f32,
    /// The ball's opening (the burst), when it is gone, when the Pokemon is first seen and when it is whole.
    opens: f32,
    gone: f32,
    shown: f32,
    grown: f32,
}
pub(super) const FALL_SECS: f32 = 85. / 60.;
/// Frames after the first landing that the ball lands again (pokeball.c SpriteCB_BallThrow_FallToGround, run frame by frame: landings on frames 16, 42, 64 and 84 of the fall).
pub(super) const BOUNCE_AFTER_SECS: [f32; 3] = [26. / 60., 48. / 60., 68. / 60.];
pub(super) const ROCK_SECS: [f32; 3] = [65. / 60., 71. / 60., 79. / 60.];
pub(super) const CLICK_SECS: f32 = 25. / 60.;
/// The click as FireRed times it (SpriteCB_ThrowBall_DoClick, battle_anim_special.c 1175-1205, in frames from its
/// start): the click sounds on frame 40; on frame 95 every song stops and the catch's fanfare begins
/// (m4aMPlayAllStop, PlaySE(MUS_CAUGHT_INTRO)); on frame 315 the click is over and "Gotcha!" follows (220 frames for
/// the fanfare, which lasts about three and a half seconds). Here the click sounds as the ball's own clip ends; the
/// fanfare and the end keep FireRed's distance from the click's sound. m4aMPlayAllStop stops the low-HP beep too
/// (se_low_health is a song of its own player, sound/song_table.inc 85), and the fanfare is a sound: it lasts its
/// own time whatever the game's speed.
const CLICK_AT_SECS: f32 = CLICK_SECS * 0.99;
const CATCH_FANFARE_SECS: f32 = CLICK_AT_SECS + (95. - 40.) / 60.;
const CLICK_DONE_SECS: f32 = CLICK_AT_SECS + (315. - 40.) / 60.;

/// How dark the caught ball is drawn `after` seconds past its click (0 none to 1 black), as FireRed's SpriteCB_ThrowBall_DoClick darkens
/// it (BUG-4aaecb82): on the click's frame BlendPalettes(the ball's palette, 6, RGB_BLACK), held; on frame 60 (20 frames on)
/// BeginNormalPaletteFade(the ball's palette, 2, 6, 0, RGB_BLACK), whose object pass (palette.c UpdateNormalPaletteFade: two steps a
/// change, two frames' wait between) puts the ball at 6/16 until 25 frames past the click, 4/16 until 29, 2/16 until 33, then none.
pub(super) fn click_shade(after: f32) -> f32 {
    let frame = after * 60.;
    let y = if frame < 0. {
        0.
    } else if frame < 25. {
        6.
    } else if frame < 29. {
        4.
    } else if frame < 33. {
        2.
    } else {
        0.
    };
    y / 16.
}
/// A Pokemon goes into its ball (the lid opens on it, then the ball is gone), or comes out of one: the ball flies from
/// its trainer for the first half, and its lid opens in the second.
const RECALL_SECS: f32 = 0.45;
/// ALLY SWITCH: the two allies slide to each other's places in about the time a switch takes (the ball back, the next one out).
const SWAP_SECS: f32 = 1.0;
/// How far the two bow aside as they pass (towards the foes for one, away for the other), in metres.
const SWAP_BOW_M: f32 = 0.6;
/// A recall's ball takes the Pokemon in for this long, then goes back to its trainer's hand for the rest of RECALL_SECS.
const RECALL_ABSORB_SECS: f32 = 0.3;
/// A send-out is the trainer's throw: the ball leaves the hand at the Throw clip's release time (`Player::release`),
/// flies this long to the Pokemon's spot, and opens there (OPEN_SECS); the Pokemon stands when it has opened.
const FLIGHT_SECS: f32 = 0.45;
/// How long the follower takes to walk into its place at a battle's start, and how far behind its place a foe's begins, metres.
/// The player's begins beside RED, this far to his side of the foe's: where it stood with him on the field.
const WALK_IN_SECS: f32 = 0.9;
const WALK_IN_M: f32 = 1.8;
const WALK_IN_ASIDE: f32 = 0.7;
/// Where a Pokemon walking in (battler `b`) still is from its spot, `k` (0 to 1) of the way through.
fn walk_in_off(double: bool, side: usize, b: usize, k: f32) -> Vec3 {
    let from = if side == 0 {
        let layout = super::battle_stage::Layout { double, ..Default::default() };
        layout.person(0) + Vec3::X * WALK_IN_ASIDE - layout.battler(b)
    } else {
        // (a foe's: from behind its own spot and a step to the far side of its trainer, who stands right of it)
        Vec3::new(-WALK_IN_ASIDE, 0., -WALK_IN_M)
    };
    from * (1. - k)
}

/// Which clip of the ball the stage plays, and (in `Player::ball_clip`) how far into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BallClip {
    Absorb,
    Open,
    Fall,
    /// The shake's number, 0 to 2.
    Rock(u8),
    Click,
}
/// The longest the stage is given for a clip it was asked to play; and how long a beat waits to learn that there is
/// no stage (no model on it) to wait for.
const ACT_MAX_SECS: f32 = 4.0;
/// FireRed's hit: DoHitAnimBlinkSpriteEffect (battle_controller_opponent.c 343-360, and the player's) blinks its sprite for 32 frames (not done
/// here: a model is never hidden by a hit); the hit's wait (waitstate) ends there, and the health bar (healthbarupdate) starts after it. Frames, as FireRed counts them.
pub const HIT_BLINK_FRAMES: u32 = 32;
/// The hit's wait in seconds: the same whatever length the model's hurt clip is.
pub const HIT_BLINK_SECS: f32 = HIT_BLINK_FRAMES as f32 / 60.;
const ACT_NO_STAGE_SECS: f32 = 0.3;

/// The shakes FireRed's catch line stands for (0 to 3), or 4 for "Gotcha!" (battle.rs `catch`). The smokes read the
/// lines they saw with it; the stage does not.
pub(super) fn catch_shakes(line: &str) -> Option<u8> {
    if line.starts_with("Gotcha! ") {
        return Some(4);
    }
    // FireRed's four break-out lines, from its own table (gBallEscapeStringIds), not copied here.
    let data = firered_native_prototype::engine::active()?;
    (0..4).find(|&n| firered_native_prototype::battle::Battle::break_out_line(data, n).is_some_and(|(text, _)| text == line))
}

/// The opening's two lines (design A5): each stays until it is printed and at least this long, so the start keeps its pace at MID and FAST.
/// A turn's line goes on as FireRed's script does: once printed (Cmd_printstring), after its waitmessage's frames (Cmd_waitmessage).
const OPENING_LINE_SECS: f32 = 0.85;
/// Each half of the return (seconds at 1x).
const RETURN_FADE_SECS: f32 = 0.3;

/// OAK at the first battle's start, after "Go! {mon}!" (battle_controller_oak_old_man.c 452, PrintOakText_ForPetesSake
/// 626-700): FireRed's own strings gText_ForPetesSake, gText_TheTrainerThat and gText_TryBattling (battle_message.c
/// 507-509), page by page, each waiting for the button; each page with whether its own string goes on after it (all but a string's last page:
/// one string is one printer, text.c RENDER_STATE_CLEAR).
pub(super) fn oak_first_battle_start(player: &str) -> Vec<(String, bool)> {
    ["gText_ForPetesSake", "gText_TheTrainerThat", "gText_TryBattling"]
        .iter()
        .flat_map(|id| {
            let pages = firered_native_prototype::engine::string_pages(id, player);
            let last = pages.len().saturating_sub(1);
            pages.into_iter().enumerate().map(move |(i, page)| (page, i < last))
        })
        .collect()
}

/// A battle's opening lines in FireRed's words, before "Go! {mon}!": a trainer's sText_Trainer1WantsToBattle and
/// sText_Trainer1SentOutPkmn ("{class} {name}\nwould like to battle!", "{class} {name} sent\nout {mon}!",
/// battle_message.c 388, 391), a wild one's sText_WildPkmnAppeared ("Wild {mon} appeared!", 380). `trainer` is the
/// trainer's class and name ("BUG CATCHER RICK").
pub(super) fn opening_lines(trainer: Option<&str>, foe: &str) -> Vec<String> {
    let foe = foe.to_uppercase();
    match trainer {
        Some(t) => vec![format!("{t}\nwould like to battle!"), format!("{t} sent\nout {foe}!")],
        None => vec![format!("Wild {foe} appeared!")],
    }
}

/// The Pokemon Tower ghost battle's opening in FireRed's words (battle_message.c 384-387, BufferStringBattle's
/// GHOST branch and BattleScript_SilphScopeUnveiled, battle_scripts_1.s 3820-3827): "The GHOST appeared!" and, without the
/// SILPH SCOPE, "Darn! The GHOST can't be ID'd!"; with it, the unveiling lines (the second has no page break: the script
/// goes on at once). They are pages of one wild battle, not a trainer's two lines.
pub(super) fn ghost_opening_lines(unveiled: bool) -> Vec<String> {
    if unveiled {
        vec![GHOST_APPEARED.into(), "SILPH SCOPE unveiled the GHOST's
identity!".into(), "The GHOST was MAROWAK!".into()]
    } else {
        vec![GHOST_APPEARED.into(), "Darn!
The GHOST can't be ID'd!".into()]
    }
}
const GHOST_APPEARED: &str = "The GHOST appeared!";

/// Whether an opening is the ghost battle's.
fn ghost_opening(opening: &[String]) -> bool {
    opening.first().is_some_and(|l| l == GHOST_APPEARED)
}

/// Whether an opening is a trainer's (two lines, the second the send-out): a ghost battle's pages are not.
fn trainer_opening(opening: &[String]) -> bool {
    opening.len() > 1 && !ghost_opening(opening)
}

/// Whether Setup has made FireRed's own GHOST picture (`battle/ghost_front.png`, from the player's file), found once.
fn ghost_picture_there() -> bool {
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THERE.get_or_init(|| super::models::asset_root().join(battle_screen::sprite_path(firered_native_prototype::battle::GHOST_KIND, true)).is_file())
}

/// Whether opening line `i` waits for a button: FireRed's own string for it holds a page break (sText_WildPkmnAppeared,
/// sText_Trainer1WantsToBattle end in "\\p"; the trainer's "sent out" line has a pause instead), asked of the text.
fn opening_waits(trainer: bool, i: usize) -> bool {
    let id = match (trainer, i) {
        (false, 0) => "sText_WildPkmnAppeared",
        (true, 0) => "sText_Trainer1WantsToBattle",
        _ => return false,
    };
    firered_native_prototype::engine::waits_for_button(id)
}

/// The opening (design A2): two flashes and a fade to black, the stage fades in, the opening lines (`opening`, FireRed's:
/// opening_lines), "Go! {mon}!" (sText_GoPkmn, battle_message.c 399) with the Pokemon coming out of its ball, then
/// `after` (OAK in the first battle), then the buttons. A trainer's last opening line has its Pokemon come out of its
/// ball too.
pub(super) fn start_beats_from(opening: &[String], own: &str, after: &[(String, bool)]) -> Vec<Beat> {
    start_beats_staged(opening, own, after, opening.len() > 1)
}

/// The opening as Let's Go starts a battle from the field (BL-3233): the rings, the smear and the white over the field's
/// picture; then a trainer's battle (`staged`: its trainer is on the stage) is drawn in by the wipe with the foe's trainer alone
/// in its pose, the versus shot while "would like to battle!" is up, and the close and the mid shots of its throw; a wild
/// battle (or a trainer's with none on the stage) fades the white off to the battle's main view.
pub(super) fn start_beats_staged(opening: &[String], own: &str, after: &[(String, bool)], staged: bool) -> Vec<Beat> {
    start_beats_entering(opening, own, after, staged, false)
}

/// The opening beats; `walks_in`: the player's Pokemon is the follower beside him and walks in with no ball and no "Go!" line.
/// A walking lead's row fills over this long (the made send-out's opens-to-grown: 35 frames).
const ROW_FILL_SECS: f32 = 35. / 60.;

/// The cards' wait after the last Pokemon of an opening stands, and the wheel's after the cards, in frames.
const CARDS_WAIT: u32 = 45;
const CARDS_HOLD: u32 = 30;
/// In mid battle: ee630's own length past the frame its Pokemon stands (151 - 95).
const CARDS_MID_WAIT: u32 = 56;

pub(super) fn start_beats_entering(opening: &[String], own: &str, after: &[(String, bool)], staged: bool, walks_in: bool) -> Vec<Beat> {
    let mut beats = vec![Beat::Fx(Fx::Rings), Beat::Fx(Fx::Smear), Beat::Fx(Fx::White)];
    let trainer = trainer_opening(opening);
    if staged && trainer {
        beats.extend([Beat::View(View::Pose), Beat::Fx(Fx::Wipe), Beat::View(View::Versus)]);
    } else {
        beats.extend([Beat::View(View::Main), Beat::Fx(Fx::WhiteFade)]);
    }
    if !trainer {
        // SpriteCB_MoveWildMonToRight: PlayCry_Normal(species, 25) as the wild Pokemon slides into place.
        beats.push(Beat::Cry(1, CryMode::Normal));
    }
    for (i, l) in opening.iter().enumerate() {
        // The SILPH SCOPE's animation runs between the unveiling line and the one naming the Pokemon (BattleScript_SilphScopeUnveiled).
        if ghost_opening(opening) && opening.len() == 3 && i == 2 {
            beats.push(Beat::Unveil);
        }
        beats.push(if trainer && i + 1 == opening.len() {
            Beat::LineOut(l.clone(), 1)
        } else if opening_waits(trainer, i) || (ghost_opening(opening) && !(opening.len() == 3 && i == 1)) {
            // Without the SILPH SCOPE, "The GHOST appeared!" and "Darn! The GHOST can't be ID'd!" are one string, sText_GhostAppearedCantId
            // (battle_message.c 384): its first page goes on to its second.
            Beat::Page(l.clone(), ghost_opening(opening) && opening.len() == 2 && i == 0)
        } else {
            Beat::Line(l.clone())
        });
    }
    beats.push(Beat::View(View::Main));
    // The Safari Zone game sends no Pokemon out (no "Go!" line): `own` is empty.
    if !own.is_empty() && walks_in {
        beats.push(Beat::WalkIn(0));
    } else if !own.is_empty() {
        beats.push(Beat::LineOut(format!("Go! {}!", if own.contains('\n') { own.to_string() } else { own.to_uppercase() }), 0));
    }
    // Both cards 0.75 s after the last Pokemon stands (the owner's pick; Let's Go's frames show 2 s), the wheel half a second later.
    beats.push(Beat::CardsIn { wait: if own.is_empty() { 0 } else { CARDS_WAIT }, hold: CARDS_HOLD });
    beats.extend(after.iter().map(|(l, goes_on)| Beat::Page(l.clone(), *goes_on)));
    beats.push(Beat::Choose);
    beats
}

/// What the rules did before the director began (`Battle::begin` runs the abilities that act as a battle starts: INTIMIDATE, TRACE, the weather
/// abilities, FRISK, MOLD BREAKER's line, and whatever stops them: a stat stopped, a weather already up) as beats, in the order the events were
/// made: the same events a turn's or a switch-in's abilities leave, so each plays its own animation, sound and line (`beats_of`), and ONE rule for
/// every ability. The send-out and the sides' marks are the opening's own, so they are left out; the buttons are the opening's.
pub(super) fn start_event_beats(early: &[ShowEvent], foe: &str) -> Vec<Beat> {
    let own: Vec<ShowEvent> = early.iter().filter(|e| !matches!(e, ShowEvent::SwitchInAnim { .. } | ShowEvent::AwayChanged { .. })).cloned().collect();
    let mut beats = beats_of(&own, false, foe, None);
    if beats.last() == Some(&Beat::Choose) {
        beats.pop();
    }
    beats
}

/// The opening's beats with `start_event_beats` played after the send-outs, before the buttons (FireRed: TryDoEventsBeforeFirstTurn runs after
/// the Pokemon are out, then the first turn's choice).
pub(super) fn with_start_events(mut opening: Vec<Beat>, early: &[ShowEvent], foe: &str) -> Vec<Beat> {
    let extra = start_event_beats(early, foe);
    if let Some(at) = opening.iter().rposition(|b| *b == Beat::Choose) {
        opening.splice(at..at, extra);
    }
    opening
}

/// The mugshot's slide (battle_transition.c Mugshot_StartOpponentSlide: `PlaySE(SE_MUGSHOT)` as the opponent's picture starts to slide in): FireRed draws an Elite Four member's
/// and the Champion's battle in by it (battle_setup.c GetTrainerBattleTransition: B_TRANSITION_LORELEI, BRUNO, AGATHA, LANCE, BLUE), no other trainer's. This game draws every trainer in by
/// the wipe, so the sound is that moment's: ahead of the wipe, else as the white ends.
pub(super) fn with_mugshot(mut beats: Vec<Beat>, rank: firered_native_prototype::core::FoeRank) -> Vec<Beat> {
    use firered_native_prototype::core::FoeRank;
    if matches!(rank, FoeRank::EliteFour | FoeRank::Champion) {
        let at = beats.iter().position(|b| *b == Beat::Fx(Fx::Wipe)).or_else(|| beats.iter().position(|b| *b == Beat::Fx(Fx::White)).map(|i| i + 1));
        if let Some(at) = at {
            beats.insert(at, Beat::Sound(Ask::Hook("mugshot"), 0.));
        }
    }
    beats
}

/// The frames a party ball of the summary tray takes to arrive (battle_interface.c CreatePartyStatusSummarySprites, SpriteCB_PartySummaryBall_OnBattleStart): it waits
/// `sTimer` frames (the player's slot i: 7 i + 10; the trainer's slot i sits in the sprite 5 - i, so (6 - (5 - i)) * 7 + 10), then comes in from 120 pixels away, the speed
/// growing by 56 a frame (kept to a multiple of 16) and the ball moving by speed / 16.
pub(super) fn tray_ball_frames(slot: usize, opponent: bool) -> u32 {
    let wait = if opponent { (slot as u32 + 1) * 7 + 10 } else { slot as u32 * 7 + 10 };
    let (mut x, mut speed, mut frames) = (120i32, 0i32, 0u32);
    while x > 0 {
        speed = (speed + 56) & !0xF;
        x -= speed / 16;
        frames += 1;
    }
    wait + frames
}

/// The party balls' tray of a trainer battle (battle_interface.c CreatePartyStatusSummarySprites: PlaySE12WithPanning(SE_BALL_TRAY_ENTER, 0) as it starts; each ball as
/// it comes to its place: SE_BALL_TRAY_BALL, or SE_BALL_TRAY_EXIT for an empty slot, panned to its side): `own` and `foe` are the two parties' lengths. A wild battle has none.
pub(super) fn with_party_tray(mut beats: Vec<Beat>, own: usize, foe: usize) -> Vec<Beat> {
    if foe == 0 {
        return beats;
    }
    let mut sounds = vec![Beat::Sound(Ask::Hook("tray.enter"), 0.)];
    for (side, len) in [(0usize, own), (1usize, foe)] {
        for slot in 0..crate::party_balls::SLOTS {
            let hook = if slot < len { "tray.ball" } else { "tray.empty" };
            sounds.push(Beat::Sound(Ask::HookAt(hook, effect_pan(side)), tray_ball_frames(slot, side == 1) as f32 / 60.));
        }
    }
    beats.splice(0..0, sounds);
    beats
}

/// A wild battle's opening (start_beats_from with its one line), for the tests.
#[cfg(test)]
pub(super) fn start_beats(foe: &str, own: &str) -> Vec<Beat> {
    start_beats_from(&opening_lines(None, foe), own, &[])
}

/// After a choice: the turn's events as beats, then the buttons again, or (the battle over) the return. `foe` and
/// `to_team` say where a caught Pokemon went (the line after "Gotcha!").
pub(super) fn turn_beats(events: &[ShowEvent], over: bool, foe: &str, to_team: bool) -> Vec<Beat> {
    beats_of(events, over, foe, Some(to_team))
}

/// How long the prize money takes to count up from 0 (at game speed 1).
const PRIZE_COUNT_SECS: f32 = 0.6;
/// The share of the prize shown `k` of the way through the count (0 to 1): it eases out, fast first and settling on the amount, so it lands crisply.
fn prize_count_share(k: f32) -> f32 {
    let k = k.clamp(0., 1.);
    1. - (1. - k) * (1. - k)
}
/// The money line cut at its number: the text before the yen sign's amount, the amount, the text after (None with no number).
fn prize_split(text: &str) -> Option<(String, u32, String)> {
    let at = text.find(POKE_DOLLAR)? + POKE_DOLLAR.len_utf8();
    let digits: String = text[at..].chars().take_while(|c| c.is_ascii_digit() || *c == ',').collect();
    let amount = digits.replace(',', "").parse().ok()?;
    Some((text[..at].to_string(), amount, text[at + digits.len()..].to_string()))
}

/// `turn_beats`, where `to_team` None says the caught Pokemon goes nowhere (a scripted battle's): no line follows "Gotcha!".
fn beats_of(events: &[ShowEvent], over: bool, foe: &str, to_team: Option<bool>) -> Vec<Beat> {
    let mut beats: Vec<Beat> = Vec::new();
    let mut clicked = false;
    // A catch has its own song; the experience it gives (Modern) does not start the victory music over it.
    let caught_turn = events.iter().any(|e| matches!(e, ShowEvent::BallClick));
    let mut drop_wait = false;
    // A change of the weather shows from the line that says it.
    let mut weather = None;
    // The weather whose start's own command is still to come (an ability's): any other such command is a turn's end.
    let mut starting = None;
    // The hit that ends the battle is the turn's last (MO-22).
    let last_hit = if over { events.iter().rposition(|e| matches!(e, ShowEvent::HitAnimation { plays: true, .. })) } else { None };
    for (i, e) in events.iter().enumerate() {
        beats.extend(event_sounds(e));
        beats.extend(stat_look_of(e));
        // FireRed plays a status, trap or drain animation, then the bar, then the faint (BattleScript_PoisonTurnDmg: statusanimation,
        // healthbarupdate, tryfaintmon): each controller command waits for the one before, so the look is waited for here.
        let own = [status_look_of(e), turn_trap_look_of(e), leech_seed_look_of(e)];
        for look in own.into_iter().flatten() {
            beats.push(look);
            beats.push(Beat::UntilLookEnd);
        }
        if matches!(e, ShowEvent::Line { .. }) {
            starting = None;
            if let Some(kind) = weather.take() {
                beats.push(Beat::Weather(kind));
                // An ability's weather has its sequence from its own command after this line: it plays there, once.
                let own = kind != 0 && events[i + 1..].iter().take_while(|next| !matches!(next, ShowEvent::Line { .. }))
                    .any(|next| matches!(next, ShowEvent::PlayAnimation { anim, .. } if anim == weather_sequence(kind)));
                if own {
                    starting = Some(kind);
                } else {
                    beats.extend([weather_look(weather_sequence(kind)), Beat::UntilLookEnd]);
                }
            }
        }
        if let Some(beat) = engine_beat(events, i) {
            beats.push(beat);
        }
        match e {
            ShowEvent::WeatherChanged { kind } => weather = Some(*kind),
            ShowEvent::PlayAnimation { anim, .. } if anim != "B_ANIM_WEATHER_END" && is_weather_look(anim) => {
                // A start plays the file whole; a turn's end asks by its own name (BUG-5e1a7cab).
                let start = weather.or(starting.take()).is_some_and(|kind| anim == weather_sequence(kind));
                let id = if start { None } else { firered_native_prototype::made_move::weather_turn_end(anim) };
                beats.extend([weather_look(id.unwrap_or(anim)), Beat::UntilLookEnd]);
            }
            ShowEvent::Line { text, .. } if text.trim().is_empty() => {}
            ShowEvent::Line { text, id } => {
                // The victory music at FireRed's place: a wild battle's first experience line, a trainer's defeat line.
                match id.as_deref() {
                    Some("STRINGID_PKMNGAINEDEXP") if !caught_turn => beats.push(Beat::WinMusic { wild: true }),
                    // The victory music at the defeat line; the camera cuts to the trainer after the line is printed (see below).
                    Some("STRINGID_PLAYERDEFEATEDTRAINER1") => beats.push(Beat::WinMusic { wild: false }),
                    _ => {}
                }
                if id.as_deref() == Some("STRINGID_CRITICALHIT") {
                    beats.push(Beat::Moment(MomentKind::Crit));
                }
                // A line whose FireRed string waits for a button waits for it here (from the string's own text).
                let waits = id.as_deref().is_some_and(firered_native_prototype::engine::waits_for_button);
                beats.push(match (id.as_deref(), prize_split(text)) {
                    (Some("STRINGID_PLAYERGOTMONEY"), Some((before, amount, after))) => Beat::Prize { before, amount, after, waits },
                    _ if waits => Beat::Page(text.clone(), id.as_deref().is_some_and(firered_native_prototype::engine::continues_string)),
                    _ => Beat::Line(text.clone()),
                });
                // BattleScript_LocalTrainerBattleWon: printstring STRINGID_PLAYERDEFEATEDTRAINER1, THEN trainerslidein: the line is printed
                // before the cut to the trainer.
                if id.as_deref() == Some("STRINGID_PLAYERDEFEATEDTRAINER1") {
                    beats.push(Beat::View(View::Beaten));
                }
                // The ball clicked shut: after FireRed's "Gotcha!" the game says where the Pokemon went.
                if let (true, Some(to_team)) = (std::mem::take(&mut clicked), to_team) {
                    let name = foe.to_uppercase();
                    beats.push(Beat::Line(if to_team { format!("{name} was added to your team.") } else { format!("{name} was sent to the PC.") }));
                }
            }
            // attackanimation: a move with NO_EFFECT shows nothing (Cmd_attackanimation skips it).
            ShowEvent::AttackAnimation { side, target, move_id, class, at_self, plays, charging, turn } => {
                // The engine's hit starts at the look's hit frame (ML-12): when a HitAnimation follows this animation (before the next one),
                // the beats wait for the look's hit frame instead of the animation's end.
                let has_hit = *plays && events[i + 1..].iter().take_while(|x| !matches!(x, ShowEvent::AttackAnimation { .. })).any(|x| matches!(x, ShowEvent::HitAnimation { plays: true, .. }));
                // MO-17: the hit's size from the engine's own bar update of this move's target (none: a middle hit).
                let size = if *at_self {
                    1
                } else {
                    events[i + 1..]
                        .iter()
                        .take_while(|x| !matches!(x, ShowEvent::AttackAnimation { .. }))
                        .find_map(|x| match x {
                            ShowEvent::HealthBarUpdate { side: s, from, to, max, plays: true } if s == target => Some(firered_native_prototype::answers::damage_size(u32::from(from.saturating_sub(*to)), u32::from(*max))),
                            _ => None,
                        })
                        .unwrap_or(1)
                };
                // BattleScriptFirstChargingTurn prints an empty string, then plays, then says its line: the box is empty for the play
                // (BUG-5e1a7c0e: SANDSLASH dug under the line of the turn ahead of it). BIDE's first turn is not that script: its
                // own line stands while it plays.
                if *charging && *plays && move_id != "MOVE_BIDE" {
                    beats.push(Beat::Line(String::new()));
                }
                beats.push(Beat::MoveLook {
                    side: usize::from(*side),
                    target: usize::from(*target),
                    move_id: move_id.clone(),
                    class: *class,
                    at_self: *at_self,
                    plays: *plays,
                    charging: *charging,
                    turn: *turn,
                    size,
                });
                if has_hit {
                    beats.push(Beat::UntilHit);
                    drop_wait = true;
                }
            }
            // The wait for the attack animation to end is the look's own now (the hit does not wait for it).
            ShowEvent::WaitAnimation if std::mem::take(&mut drop_wait) => {}
            ShowEvent::AwayChanged { side, away } => beats.push(Beat::Away { side: usize::from(*side), away: *away }),
            ShowEvent::WaitAnimation | ShowEvent::WaitState => beats.push(Beat::WaitAct),
            ShowEvent::HitAnimation { side, plays: true } => {
                if last_hit == Some(i) {
                    beats.push(Beat::Moment(MomentKind::Ending));
                }
                beats.push(Beat::Act(Act::Hit { side: usize::from(*side) }));
            }
            ShowEvent::HitAnimation { .. } => {}
            ShowEvent::HealthBarUpdate { side, from, to, max, plays: true } => {
                beats.push(Beat::Bar { side: usize::from(*side), from: *from, to: *to, max: *max });
            }
            ShowEvent::HealthBarUpdate { .. } => {}
            ShowEvent::DataHpUpdate { side, to, max, .. } => beats.push(Beat::Hp { side: usize::from(*side), to: *to, max: *max }),
            // waitmessage after a line keeps it up at least that long; one with no line before it waits on its own.
            ShowEvent::WaitMessage { frames } => {
                let waits = f32::from(*frames);
                // A wait with no line to hold is a Beat::Wait, which counts SECONDS on the beat clock: the frames at the game's frame length.
                let secs = waits * firered_native_prototype::talk::FRAME_SECS;
                match beats.pop() {
                    Some(Beat::Line(l)) => beats.push(Beat::Message(l, waits)),
                    Some(Beat::Message(l, s)) => beats.push(Beat::Message(l, s.max(waits))),
                    // After a page that waited for its button the wait is over: no pause is added.
                    Some(page @ (Beat::Page(..) | Beat::Prize { waits: true, .. })) => beats.push(page),
                    Some(other) => {
                        beats.push(other);
                        beats.push(Beat::Wait(secs));
                    }
                    None => beats.push(Beat::Wait(secs)),
                }
            }
            ShowEvent::Pause { frames } => beats.push(Beat::Wait(f32::from(*frames) / 60.)),
            ShowEvent::UpdateStatusIcon { icons } => beats.push(Beat::Icons(icons.clone())),
            ShowEvent::FaintAnimation { side } => {
                // The faint slides down with SE_FAINT (battle_controller_player.c 2263, _opponent.c 1206).
                beats.push(Beat::Sound(Ask::HookAt("faint", effect_pan(usize::from(*side))), 0.));
                beats.push(Beat::Act(Act::Faint { side: usize::from(*side) }));
                beats.push(Beat::WaitAct);
                beats.push(Beat::FaintRecall(usize::from(*side)));
                beats.push(Beat::Gone(usize::from(*side)));
            }
            ShowEvent::ReturnToBall { side, ball } => beats.push(Beat::Recall(usize::from(*side), *ball)),
            ShowEvent::SwapPlaces { a, b } => beats.push(Beat::Swap(usize::from(*a), usize::from(*b))),
            ShowEvent::SwitchInAnim { side, name, species, level, hp, max, status, ball, form } => {
                beats.push(Beat::SendOut(BoxMon { side: usize::from(*side), name: name.clone(), species: species.clone(), level: *level, hp: *hp, max: *max, status: *status, form: form.clone() }, *ball));
                // Its card comes when it stands (Let's Go's own send-out ends 56 frames after that; the cards are back then).
                beats.push(Beat::CardsIn { wait: CARDS_MID_WAIT, hold: 0 });
            }
            ShowEvent::BallThrow { ball } => beats.push(Beat::Throw(*ball)),
            ShowEvent::BallDodged { ball } => beats.push(Beat::Dodge(*ball)),
            ShowEvent::ExpBar { side, from, to, max, level_up, stats } => {
                beats.push(Beat::ExpFill { side: usize::from(*side), from: *from, to: *to, max: *max, level_up: *level_up, stats: *stats });
            }
            ShowEvent::LevelUpStats { before, after, .. } => beats.extend([Beat::Sound(Ask::Hook("level.box"), 0.), Beat::LevelUp { before: *before, after: *after }]),
            ShowEvent::BallRock => beats.push(Beat::Rock),
            ShowEvent::BallClick => {
                clicked = true;
                beats.push(Beat::Click);
            }
            ShowEvent::BallBreakOut => beats.push(Beat::BreakOut),
            // The sounds are W-3's; these show nothing of their own.
            ShowEvent::EffectivenessSound { .. }
            | ShowEvent::PlayAnimation { .. }
            | ShowEvent::PlayStatChangeAnimation { .. }
            | ShowEvent::StatusAnimation { .. }
            | ShowEvent::Status2Animation { .. }
            | ShowEvent::MakeVisible { .. }
            | ShowEvent::Fanfare { .. }
            | ShowEvent::Effect { .. } => {}
            // MG-10: the scene between the two lines.
            ShowEvent::MegaEvolve { side, key, shiny } => beats.push(Beat::Mega { side: usize::from(*side), key: key.clone(), shiny: *shiny }),
            // Cmd_playfaintcry: the FAINT cry of the Pokemon on that side (PlayerHandleFaintingCry -25,
            // OpponentHandleFaintingCry 25).
            ShowEvent::PlayFaintCry { side } => beats.push(Beat::Cry(usize::from(*side), CryMode::Faint)),
        }
    }
    beats.extend(weather.map(Beat::Weather));
    beats.push(if over { Beat::Return } else { Beat::Choose });
    gate_looks(beats)
}

/// The frame of a ball's light's own view `t` seconds in: to the file's last, which is its last spark's (the Pokemon is unseen
/// well before it); after that there is none, and home is back (D-2023).
fn light_frame(t: f32, fps: f32, frames: usize) -> Option<f32> {
    let frame = t * fps;
    (frame < frames as f32).then(|| frame.min(frames.saturating_sub(1) as f32))
}

/// Let's Go's own effect of HP coming back (es010: its sound, a green dome and sparkles) stands at every bar that rises in battle
/// (a drain, LEECH SEED, an item, WISH), but where the Pokemon's own move on itself has just healed it: that move's look is its own.
fn engine_beat(events: &[ShowEvent], i: usize) -> Option<Beat> {
    let ShowEvent::HealthBarUpdate { side, from, to, plays: true, .. } = &events[i] else { return None };
    let own = events[..i].iter().rev().find_map(|e| match e {
        ShowEvent::AttackAnimation { side: by, at_self, .. } => Some(*at_self && by == side),
        _ => None,
    });
    (to > from && own != Some(true)).then_some(Beat::Engine(usize::from(*side), "es010"))
}

/// Beats that must not begin while a look is playing: text, buttons, the balls, another look, a send-out, the status looks.
fn waits_for_look(b: &Beat) -> bool {
    matches!(
        b,
        Beat::Line(_) | Beat::Message(..) | Beat::Page(..) | Beat::Prize { .. } | Beat::LineOut(..) | Beat::Choose | Beat::Return | Beat::Click | Beat::Wait(_) | Beat::WalkIn(_) | Beat::Fx(_)
            | Beat::Throw(_) | Beat::Rock | Beat::BreakOut | Beat::Recall(..) | Beat::FaintRecall(_) | Beat::SendOut(..) | Beat::ExpFill { .. }
            | Beat::MoveLook { plays: true, .. } | Beat::CardsIn { .. }
    )
}

/// The look runs beside the beats that follow it up to the first that must wait for it (the hit, the bar, the hit sound), and is
/// waited for there. An `Away(false)` the engine said before its side's own look (the release turn clears the state first) is held
/// until that look has played, so the Pokemon is not shown before its release.
fn gate_looks(beats: Vec<Beat>) -> Vec<Beat> {
    let mut out: Vec<Beat> = Vec::with_capacity(beats.len() + 4);
    let mut looking = false;
    let mut held_back: Vec<(usize, bool)> = Vec::new();
    let mut look_side: Option<usize> = None;
    for (i, b) in beats.iter().enumerate() {
        if let Beat::Away { side, away: false } = b {
            // Held back when a look of that side follows before the next buttons.
            let follows = beats[i + 1..].iter().take_while(|x| !matches!(x, Beat::Choose | Beat::Return)).any(|x| matches!(x, Beat::MoveLook { side: s, plays: true, .. } if s == side));
            if follows {
                held_back.push((*side, false));
                continue;
            }
        }
        if waits_for_look(b) && looking {
            out.push(Beat::UntilLookEnd);
            looking = false;
            for (side, away) in std::mem::take(&mut held_back) {
                if Some(side) == look_side {
                    out.push(Beat::Away { side, away });
                } else {
                    held_back.push((side, away));
                }
            }
        }
        if let Beat::MoveLook { side, plays: true, .. } = b {
            looking = true;
            look_side = Some(*side);
        }
        out.push(b.clone());
    }
    out.extend(held_back.into_iter().map(|(side, away)| Beat::Away { side, away }));
    out
}

/// FireRed's order after "Gotcha!" (BattleScript_SuccessBallThrow): `first` (trysetcaughtmondexflags found a new kind) "{mon}'s data was added to
/// the POKeDEX." and its page, then, with the nickname question on (`ask`), the question; FireRed says nothing of where a Pokemon that
/// joined the team went, so with the question on that line of this game's is left out.
fn gotcha_beats(mut beats: Vec<Beat>, foe: &str, first: bool, ask: bool) -> Vec<Beat> {
    let Some(at) = beats.iter().position(|b| matches!(b, Beat::Page(l, _) | Beat::Line(l) if l.starts_with("Gotcha!"))) else { return beats };
    let mut extra = Vec::new();
    if first {
        extra.push(Beat::Page(format!("{}'s data was
added to the POKéDEX.", foe.to_uppercase()), false));
        extra.push(Beat::Flow(FlowStage::Dex));
    }
    if ask {
        extra.push(Beat::Flow(FlowStage::Ask));
        beats.retain(|b| !matches!(b, Beat::Line(l) if l.ends_with("was added to your team.")));
    }
    // Experience a catch gave (Modern) comes first, with its bar and its level-up lines: then the Pokédex page and the question.
    let mut after = at + 1;
    if let Some(last) = beats.iter().rposition(|b| matches!(b, Beat::ExpFill { .. })) {
        after = after.max(last + 1);
        while matches!(beats.get(after), Some(Beat::Sound(..) | Beat::Line(_) | Beat::Page(..) | Beat::Message(..))) {
            after += 1;
        }
    }
    beats.splice(after..after, extra);
    beats
}

/// FireRed's pages for a caught Pokemon that goes to a PC box (`State::sent_to_pc_pages`), worked out on a copy of the save.
fn pc_pages(state: &firered_native_prototype::core::State, data: &firered_native_prototype::core::Data, foe: &str) -> Vec<String> {
    let mut copy = state.clone();
    let Some(mon) = copy.party.first().cloned() else { return Vec::new() };
    let strings = firered_native_prototype::engine::active();
    match copy.give_mon(data, mon) {
        Ok(firered_native_prototype::core::GiveMonResult::Pc { box_id, .. }) => copy.sent_to_pc_pages(box_id, &foe.to_uppercase(), &|id| strings.and_then(|b| b.strings.get(id).cloned())),
        _ => Vec::new(),
    }
}

/// The line "... was sent to the PC." is replaced by FireRed's pages (all but the last wait for the button, as its \p says); with none
/// (no string table) this game's own line stays.
fn with_pc_pages(beats: Vec<Beat>, pages: Vec<String>) -> Vec<Beat> {
    let Some(at) = beats.iter().position(|b| matches!(b, Beat::Line(l) if l.ends_with("was sent to the PC."))) else { return beats };
    if pages.is_empty() {
        return beats;
    }
    let last = pages.len() - 1;
    let mut out = beats;
    let new: Vec<Beat> = pages.into_iter().enumerate().map(|(i, p)| if i < last { Beat::Page(p, true) } else { Beat::Line(p) }).collect();
    out.splice(at..=at, new);
    out
}

/// What a choice added (BL-2944). The rules clear their log and events at the start of every move turn (`log_starts`
/// goes up) and append to them otherwise (a catch, a run, the foe's turn after them, a send-in): after a clear the
/// whole list is new, else what follows what was already seen.
pub(super) fn new_since<T: Clone>(items: &[T], starts: u32, seen_len: usize, seen_starts: u32) -> Option<Vec<T>> {
    if starts != seen_starts {
        return Some(items.to_vec());
    }
    (items.len() > seen_len).then(|| items[seen_len..].to_vec())
}

/// What a step asks the game to do.
#[derive(Debug, PartialEq)]
pub(super) enum Cue {
    /// End the battle now (the screen is black): back to the field.
    LeaveBattle,
}

/// What one ball on the stage is doing: where it is in its life, whose Pokemon it holds (`side`, the battler), who threw it (`hand`: the
/// person, 0 RED, 1 the person the battle is with, 2 a double's second foe person; None for a catch's ball), its item number and
/// the clip it plays with how many seconds in. The stage draws up to two (a double's send-out of two).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct BallView {
    pub ball: Option<Ball>,
    pub side: usize,
    pub from: usize,
    pub hand: Option<usize>,
    pub item: u16,
    pub clip: Option<(BallClip, f32)>,
}

/// Seconds of play a look waits at its first moment for models still coming.
const PARTS_WAIT: f32 = 2.;

/// The queue and the beat being played. Pure: `step` is driven by the Bevy system and by the tests.
#[derive(Default)]
pub(super) struct Player {
    /// The ball light's made files a test gives in place of Setup's.
    pub light_files: Option<&'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made>>,
    /// Which of this beat's two send-outs have their light started (bit 0 the first, bit 1 a double's second).
    lit: u8,
    /// The second of two lights at once (a double's second send-out): the same kind of look, drawn and posed beside the first.
    pub second_look: Option<Look>,
    /// The engine effect in play (`engine_effect`): drawn beside whatever look runs, or alone; it poses nothing.
    pub burst: Option<Look>,
    /// The weather's kind the stage shows (`Beat::Weather`).
    pub weather: u8,
    /// The kind that last ended, which its end's sequence is switched by.
    pub weather_ended: u8,
    /// How long the next sparkle waits (a send-out with a light says when the Pokemon was first seen).
    sparkle_wait: Option<f32>,
    queue: VecDeque<Beat>,
    current: Option<Beat>,
    /// Seconds into the current beat.
    t: f32,
    /// Lines shown so far this battle, oldest first.
    pub shown: Vec<String>,
    /// Black over the screen (0-1), and the opening's white (0-1; battle_start.rs draws it).
    pub black: f32,
    pub white: f32,
    /// The return's second half is playing (on the field: movement waits for it).
    pub fading_in: bool,
    /// What the battle has told the camera's answer so far, oldest first (battle_camera.rs `Answer`; the stage hears each once).
    pub answered: Vec<firered_native_prototype::battle_camera::Cue>,
    /// The player has chosen at least once: the opening is over (`OPENING_LINE_SECS` no longer holds a line).
    turns_begun: bool,
    /// The one falling, for the faint's camera (`light_view`): who, and seconds since the fall began; off again when it is gone.
    fall: Option<(usize, f32)>,
    /// The battle's ending has been told (its `Return` is among the beats): no waiting view plays again (BUG-5e1a7c5a).
    over_told: bool,
    /// The ball, while a catch or a send-out plays (W3), whose Pokemon it is (`ball_side`), who throws it, its item
    /// number (`ball_item`: which model), and the clip it plays with how many seconds in (`ball_clip`).
    pub ball: Option<Ball>,
    pub ball_side: usize,
    pub ball_from: usize,
    /// The side whose trainer's hand the ball is thrown from (a send-out) or returns to (a recall); None for a catch's ball.
    pub ball_hand: Option<usize>,
    pub ball_item: u16,
    pub ball_clip: Option<(BallClip, f32)>,
    /// The ball each battler's Pokemon came out of (FireRed's numbers: a single battle's 0 and 1, a double's four).
    pub balls: [u16; 4],
    /// This is a double battle (R-2 D-9): a send-out is of two, the stage has four spots and three people.
    pub double: bool,
    /// A double battle's second foe person is on the stage: the foe's right battler's ball is thrown by it, else by the first.
    pub second_person: bool,
    /// The second ball on the stage (a double's send-out of two puts the left battler's in the slot above, the right's here).
    pub second: BallView,
    /// Seconds into a person's Throw clip (0 RED, 1 the person the battle is with, 2 a double's second foe person) at which its hand lets the ball go, from the trainer's model (the game
    /// sets it every frame; a model without a Throw clip takes RED's, and none at all lets go at once).
    pub release: [f32; 3],
    /// Where each kind's own attack clips let the move go, seconds into the clip (physical, special): the game fills it from the
    /// models. A move whose effect leaves the attacker starts that effect no sooner (`Look::delay`).
    pub attack_release: std::collections::HashMap<String, [f32; 2]>,
    /// The look's own models are still on their way (`made_play::hold_for_parts`): its clock and its sounds wait at its first moment.
    pub parts_coming: bool,
    /// Seconds of play the look on now has waited for them, `PARTS_WAIT` at most (D-2343).
    parts_waited: f32,
    /// The same marks for the clip each kind plays at each attack motion number from 30 (`Catalog::attack_marks`).
    pub attack_marks: std::collections::HashMap<String, [f32; 13]>,
    /// A made-up made move that stands in for the installed one.
    #[cfg(test)]
    pub stand_in_made: Option<&'static firered_native_prototype::made_move::Made>,
    /// Counts up each time a side's trainer starts a send-out (its Throw clip plays once), and the seconds into that
    /// send-out while it plays (the stage poses the clip at them, so the hand and the ball agree).
    pub throw_serial: [u32; 3],
    pub throw_t: [Option<f32>; 3],
    /// The last step's input time and the speed factor the beat took (for the hidden runs' beat log): always 1 for the factor.
    pub last_step: (f32, f32),
    /// The foe's trainer has been beaten (its defeat line was reached): it slumps.
    pub beaten: bool,
    /// The prize line as it reads now while its amount counts up (`Beat::Prize`).
    prize_line: String,
    /// The opening's piece being played and how far into it (0 to 1): what the full-window effect draws.
    pub fx: Option<(Fx, f32)>,
    /// The camera still shows the field (the rings, the smear and the white's first half): the stage's camera waits.
    pub over_field: bool,
    /// The arena's files are not in yet (battle_stage.rs `hold_reveal`): the beat that reveals the stage waits on its covered frame.
    pub hold_reveal: bool,
    /// The foe's trainer stands in its pose (the wipe and the versus shot, until its throw begins).
    pub pose: bool,
    /// A trainer's opening with its shots: the send-out's line cuts from the close shot to the mid shot to the main view.
    staged: bool,
    /// Shakes of the ball seen in this catch.
    rocks: u8,
    /// How far each side's Pokemon is inside its ball (0 out, 1 in).
    pub inside: [f32; 4],
    /// How far each side's Pokemon is pinched narrow (0 as it stands, 1 gone to a line): the unveiling's transform.
    pub squeezed: [f32; 4],
    /// How far each side's Pokemon has stepped (negative: back) toward the other side, in metres: a GHOST dodging a ball.
    /// Apart from `body`, which a move's look owns.
    pub lunge: [f32; 4],
    /// Where each side's Pokemon still is away from its spot while the follower walks in (stage metres, from `walk_in_off`).
    pub enter: [Vec3; 4],
    /// Where each side's Pokemon is away from its spot while ALLY SWITCH slides the two allies (world metres, added by the models).
    pub slide: [Vec3; 4],
    /// Each side's Pokemon is walking in (its walking clip plays): the player's own follower coming up to its place.
    pub walking: [bool; 4],
    /// Each side's Pokemon is running to its place (the intro film's two as they slide in).
    pub running: [bool; 4],
    /// The SILPH SCOPE has unveiled the GHOST of this battle: its box and its picture are the Pokemon's own.
    pub unveiled: bool,
    /// What the foe's box shows once the GHOST is unveiled (kept from `snap` while the box shows the GHOST).
    veil: Option<BoxMon>,
    /// The kind the foe really is in a ghost battle: its cry is that kind's, whatever picture stands on its spot.
    ghost_cry: Option<String>,
    /// Each side's Pokemon has fainted and is gone from the stage.
    pub gone: [bool; 4],
    /// Each side's Pokemon has begun its fall and no other has been sent out there.
    pub down: [bool; 4],
    /// A trainer's Pokemon that has not been sent out yet in the opening: its card is not shown until its send-out begins (FireRed shows the
    /// healthbox with the Pokemon, after the trainer's ball row).
    pub unsent: [bool; 4],
    /// Seconds since the last send-out beat ended (`CardsIn`'s wait counts from there), and the beat's own clock as its cards came in.
    since_stood: f32,
    cards_at: Option<f32>,
    /// The ball rows of an opening (party_balls::row_state): held back until their moments; whether the foe's is up; the seconds since the
    /// player's began to fill, and how long it fills.
    rows_held: bool,
    foe_row: bool,
    own_row: Option<(f32, f32)>,
    /// What the stage was last asked to do (read by the models), counting up with each ask; `acting` is the stage
    /// saying it is still playing it, `taken` the ask it has seen.
    pub act: Option<Act>,
    pub act_serial: u32,
    /// Faints SHOWN so far, by side (the reel marks them; the core has them a turn ahead).
    pub faints_shown: [u32; 4],
    pub acting: bool,
    /// The move's look being played now (None between looks): the stage draws it from these, every frame (move_look.rs).
    pub look: Option<Look>,
    /// Counts up with each look begun.
    pub look_serial: u32,
    /// How many sounds the last look asked for (the hidden run "every move plays" fails a look that asked none).
    pub look_cues: usize,
    /// The scenes play (the game's character animation, on the 3D stage; the game sets it every frame): off, a Mega Evolution's model
    /// changes at once and its scene is not shown (MG-10).
    pub scenes: bool,
    /// BATTLE SCENES (MO-26), set by the game every frame from the rule: FULL, PLAIN or OFF.
    pub battle_scenes: firered_native_prototype::big_moments::Scenes,
    /// BATTLE CAMERA (BC-24), set by the game every frame from the rule: true DYNAMIC, false STATIC.
    pub battle_camera: bool,
    /// TEXT SPEED, set by the game every frame from the rule (talk.rs). None: no message box is drawn (a headless director), and a line is
    /// on the box whole at once.
    pub text_speed: Option<u8>,
    /// FireRed's printer for the message box (talk.rs Typed), what it shows, and which box line it is printing (`box_mark`): a new mark is a
    /// new printer (AddTextPrinter).
    printer: firered_native_prototype::talk::Typed,
    printer_text: String,
    printer_mark: Option<(usize, bool, bool)>,
    /// The printer's message and page (talk.rs Typed::run): a page beat's string goes on to its next page with the same printer.
    printer_serial: u64,
    printer_page: usize,
    line_from_page: bool,
    /// The prize line stays on the box after its beat, until the next line (FireRed prints nothing over it).
    prize_kept: bool,
    /// B newly pressed and held this frame (set by the game): B speeds the printer up as A does (text.c JOY_NEW / JOY_HELD (A_BUTTON |
    /// B_BUTTON)); only A passes a line here.
    pub b_new: bool,
    pub b_held: bool,
    /// The GBA cycles run since the step the current beat's line was printed in (None until it is printed): a waitmessage counts frames in them.
    printed_at: Option<u64>,
    /// The hold and the half speed after it (MO-22): `step` gives the picture's clock through it.
    pub clock: firered_native_prototype::big_moments::Clock,
    /// The camera's shots of the big move or moment playing (MO-20), None for the battle's own views.
    pub shot: Option<Shot>,
    /// The last hit's marks for the ground (MO-21).
    pub mark: Option<MarkEvent>,
    mark_serial: u32,
    big: Option<BigRun>,
    moment: Option<MomentRun>,
    /// The side the last hit landed on (a critical hit's line follows its hit).
    last_hit: usize,
    /// The forms worn since the game last took them: their keys (no shiny suffix), for the POKéDEX's second look (MG-14).
    pub looks_seen: Vec<String>,
    /// Where each side's Pokemon is away from its spot (ML-15: the user's lunge or step, the target's push), set by move_look.rs
    /// every frame and exactly zero outside a look; the models add it to the spot.
    pub body: [Vec3; 4],
    /// SH-4: the sparkle playing: the battlers it is on (bit n) and how many frames it is past AnimTask_ShinySparkles' own 60-frame
    /// wait (negative while it waits); None when none plays. The stage draws the stars from it (shiny_sparkle.rs).
    pub sparkle: Option<(u8, f32)>,
    /// The turn, press and lean of the target's answer to the hit (MO-8), set by move_look.rs every frame and exactly at rest outside a look; the
    /// models add it to their pose (the offset is already in `body`).
    pub answer: [firered_native_prototype::move_tasks::Pose; 4],
    /// How big the playing look's hit shows (MO-17), None until a look has said (a middle hit).
    pub size: Option<u8>,
    /// FireRed's screen tasks as our own (ML-7, L4): each Pokemon's pose (its own movement, shake, leaving), the window's tint, the
    /// camera's and the ground's shake and the backdrop, set by move_screen.rs every frame and exactly at rest outside a look.
    pub mon_pose: [firered_native_prototype::move_tasks::Pose; 4],
    /// The health boxes a made move has put out of sight, set by move_screen.rs like `mon_pose`.
    pub boxes_hidden: [bool; 4],
    /// The clip a made move last asked of each battler (a count that goes up with each asking; hurt, else wait), and whose hurt the
    /// move itself shows, so the battle's own hurt clip stands down.
    pub made_clip: [(u32, firered_native_prototype::made_move::Asked); 4],
    pub made_hurt: [bool; 4],
    /// The run a made move last asked of each battler (a count that goes up with each asking, and its seconds).
    pub made_run: [(u32, f32); 4],
    /// A side's Pokemon has just come out of its ball and lands (its own motion): from the opening to the send-out's end.
    pub landing: [bool; 4],
    pub screen_fx: ScreenFx,
    /// A side whose charge turn took it off the stage stays gone until its release turn's look has played (or the battle,
    /// a faint or a switch ends it): never left hidden otherwise.
    pub held_gone: [bool; 4],
    /// How many tasks the looks played, by the data's kind (what the hidden run reports).
    pub tasks_played: std::collections::BTreeMap<String, u32>,
    /// How many of those the data marks inexact (they play at their frame all the same).
    pub tasks_inexact: u32,
    /// The tasks counted as not ours: FireRed's `setalpha` blends its effect-sprite layer, which the kit's parts draw with their own alpha.
    pub tasks_not_ours: u32,
    /// The view the battle had when the look began: one rule gives it back whatever ends the look (its end, a cut, the battle's end).
    look_view: Option<Option<View>>,
    /// The attack clip of a move played as its game made it, waiting for its frame: the look's serial, its seconds, the act.
    attack_later: Option<(u32, f32, Act)>,
    /// The other body's clip that a made move asks for, at its own time.
    clip_later: Option<(u32, f32, Act)>,
    pub taken: u32,
    /// A hit landed (the camera shakes), counting up.
    pub shake_serial: u32,
    /// The real seconds the director has run, and when the last hit's sound and blink began (the log line of the wait before the bar).
    wall: f32,
    hit_at: Option<f32>,
    /// The camera's view (WS-4): it changes only between events.
    pub view: Option<View>,
    /// What each side's battle box shows: the Pokemon, its HP, its status icon. `None` until the director has set
    /// it, and then the screen shows the battle's own.
    /// A double battle has four (FireRed's battler numbers: 0 player left, 1 foe left, 2 player right, 3 foe right); a single
    /// battle only the first two.
    pub boxes: [Option<BoxMon>; 4],
    /// The sounds asked for and not yet handed to the sound player (W-3), and those due later (seconds left).
    pub sounds: Vec<Ask>,
    later: Vec<(f32, Ask)>,
    /// The low-HP beep is on (battlerData.lowHpSong for the player's Pokemon).
    low_hp: bool,
    /// The victory music has been asked for (`Beat::WinMusic`, at FireRed's own place in the script); the battle's win
    /// does not start it by itself.
    pub win_music: bool,
    /// A catch's click has stopped every song (FireRed's m4aMPlayAllStop on the click's 95th frame): the battle's song
    /// is over; the catch's own song starts once the ball is done (music.rs).
    pub songs_stopped: bool,
    /// What is left of the catch's fanfare, in real seconds: the click ends only when it has played.
    fanfare_left: f32,
    /// The game's speed the steps are multiplied by (1 when not set): a sound's own length is not.
    pub speed: f32,
    /// This is a wild battle (a trainer battle's experience lines do not start the victory music).
    pub wild: bool,
    /// The after-catch screen the queue waits at, and its answer (set by after_catch.rs).
    pub flow: Option<FlowStage>,
    pub flow_done: bool,
    /// BL-3288: the message box is empty from the moment a flow screen begins until the next line (FireRed's own print of the question
    /// clears the window, battle_message.c BattlePutTextOnWindow: the data line does not stay under "Give a nickname...").
    pub line_cleared: bool,
    /// A scripted battle (scripted_battle.rs): the battle takes no choice of the player's, though its buttons are drawn.
    pub demo: bool,
    /// The page of the level-up window (0 the gains, 1 the new stats) while its beat is up.
    pub level_up_page: u8,
    /// The experience bar while the director fills it: (the experience within the level, the level's span).
    pub exp_bar: Option<(u32, u32)>,
    /// The battler whose card the experience bar above is for: 0, or 2 in a double battle.
    pub exp_side: usize,
}

/// The experience bar as it stood before the turn's first fill: its start and its size (None: the turn gives no experience).
/// The battler the turn's first experience fill is for.
fn exp_side_of(beats: &[Beat]) -> Option<usize> {
    beats.iter().find_map(|b| match b {
        Beat::ExpFill { side, .. } => Some(*side),
        _ => None,
    })
}

fn exp_bar_before(beats: &[Beat]) -> Option<(u32, u32)> {
    beats.iter().find_map(|b| match b {
        Beat::ExpFill { from, max, .. } => Some((*from, *max)),
        _ => None,
    })
}

impl Player {
    /// The line the message box shows now: the last one said, or none while a flow screen has cleared the box.
    pub fn box_line(&self) -> String {
        if self.line_cleared {
            String::new()
        } else if matches!(self.current, Some(Beat::Prize { .. })) || self.prize_kept {
            // The prize line is no page of `shown`: it is the one counting up (a hidden run's picture showed the line before it), and it
            // stays until the next line.
            self.prize_line.clone()
        } else {
            self.shown.last().cloned().unwrap_or_default()
        }
    }
    /// Which line the box holds: the lines shown so far this battle, the prize line (counting or kept), the box cleared.
    fn box_mark(&self) -> (usize, bool, bool) {
        (self.shown.len(), matches!(self.current, Some(Beat::Prize { .. })) || self.prize_kept, self.line_cleared)
    }
    /// What the message box shows now: the printer's letters at the TEXT SPEED (the whole line with no box drawn).
    pub fn box_shown(&self) -> String {
        match self.text_speed {
            None => self.box_line(),
            Some(_) if self.printer_mark == Some(self.box_mark()) => self.printer_text.clone(),
            Some(_) => String::new(),
        }
    }
    /// The printer is done with the box's line (IsTextPrinterActive false); always with no box drawn.
    pub fn printed(&self) -> bool {
        self.text_speed.is_none() || (self.printer_mark == Some(self.box_mark()) && self.printer.done())
    }
    /// One stretch of `dt` game seconds of the box's printer (talk.rs: FireRed's, a game frame at a time). `press`: A newly pressed; `held`.
    fn print(&mut self, dt: f32, press: bool, held: bool) {
        let Some(speed) = self.text_speed else { return };
        let mark = self.box_mark();
        if self.printer_mark != Some(mark) {
            self.printer_mark = Some(mark);
            // A string's pages (engine page_waits: Page beats, then its last page) are one printer, as FireRed prints a string with "\p"
            // (text.c RENDER_STATE_CLEAR); any other line is a new string, a new printer (BattlePutTextOnWindow, AddTextPrinter).
            if self.line_from_page {
                self.printer_page += 1;
            } else {
                self.printer_serial += 1;
                self.printer_page = 0;
            }
            self.line_from_page = matches!(self.current, Some(Beat::Page(_, true)));
        }
        let line = self.box_line();
        self.printer_text = self.printer.show(self.printer_serial, self.printer_page, &line, dt, speed, press, held);
    }
    pub fn begin(&mut self, beats: Vec<Beat>) {
        // What the run has counted is kept (the hidden run reads it after a battle was begun again).
        let played = std::mem::take(&mut self.tasks_played);
        let (inexact, not_ours) = (self.tasks_inexact, self.tasks_not_ours);
        let text_speed = self.text_speed;
        *self = Self::default();
        self.exp_bar = exp_bar_before(&beats);
        self.exp_side = exp_side_of(&beats).unwrap_or(0);
        self.tasks_played = played;
        self.text_speed = text_speed;
        self.tasks_inexact = inexact;
        self.tasks_not_ours = not_ours;
        // (A trainer's opening sounds the party balls ahead of its rings; a sound takes no time.)
        self.over_field = matches!(beats.iter().find(|b| !matches!(b, Beat::Sound(..))), Some(Beat::Fx(Fx::Rings)));
        // An opening's cards all stay away until its CardsIn beat; a send-out in mid battle keeps its own side's away until it begins.
        for beat in &beats {
            match beat {
                Beat::CardsIn { .. } => {
                    self.unsent = [true; 4];
                    self.rows_held = true;
                }
                Beat::SendOut(m, _) => self.unsent[m.side] = true,
                _ => {}
            }
        }
        self.queue.extend(beats);
    }
    /// The name of the beat being played (the hidden runs' beat log).
    pub fn beat_name(&self) -> String {
        self.current.as_ref().map_or_else(|| "none".to_string(), |b| format!("{b:?}").split(|c| c == '(' || c == ' ' || c == '{').next().unwrap_or("").to_string())
    }
    /// What the full-window effect draws now, if anything.
    pub fn fx_params(&self) -> Option<FxParams> {
        let (fx, k) = self.fx?;
        Some(match fx {
            Fx::Rings => FxParams { field: true, grow: k * 0.5, smear: 0., white: 0., wipe: -1. },
            Fx::Smear => FxParams { field: true, grow: 0.5 + k * 0.5, smear: k, white: 0., wipe: -1. },
            Fx::White => FxParams { field: true, grow: 1., smear: 1., white: k, wipe: -1. },
            Fx::Wipe => FxParams { field: false, grow: 1., smear: 1., white: 1., wipe: k },
            Fx::WhiteFade => FxParams { field: false, grow: 1., smear: 1., white: 1. - k, wipe: -1. },
        })
    }
    /// The shot of a staged send-out `t` seconds in: the close one while the hand winds up, the mid one as the ball
    /// leaves it, the main view as the Pokemon lands (Let's Go: 1:26.5, 1:28, 1:30).
    fn send_out_view(&self, side: usize, t: f32) -> View {
        let release = self.release[self.person_of(side)];
        if t < release {
            View::Close
        } else if t < self.opens_at(side) {
            View::Mid
        } else {
            View::Main
        }
    }
    /// The ball the stage draws in a slot: the first is the one every battle has (`ball` and its fellows), the second a double's.
    /// How dark the catch's ball is drawn now (0 none to 1 black): FireRed's darkening at the click (`click_shade`), only while the
    /// ball clicks shut; never at any other beat.
    pub fn ball_shade(&self) -> f32 {
        match self.current {
            Some(Beat::Click) => click_shade(self.t - CLICK_AT_SECS),
            _ => 0.,
        }
    }
    pub fn ball_view(&self, slot: usize) -> BallView {
        if slot == 0 {
            BallView { ball: self.ball, side: self.ball_side, from: self.ball_from, hand: self.ball_hand, item: self.ball_item, clip: self.ball_clip }
        } else {
            self.second
        }
    }
    /// The person who throws a battler's ball: RED for the player's two, the person the battle is with for the foe's left, and for the
    /// foe's right the second person when there is one.
    pub fn person_of(&self, battler: usize) -> usize {
        if battler & 1 == 0 {
            0
        } else if battler >= 2 && self.second_person {
            2
        } else {
            1
        }
    }
    /// The battlers that come out together with a line: a double's pair of the side (FireRed sends both flanks out at once,
    /// Task_StartSendOutAnim, battle_controller_opponent.c 1653-1671, and the player's the same), else the one.
    /// A following lead stands beside RED from the opening's first frame, where the field had it, and walks from there: held in
    /// its ball until the walk, it appeared at full size in an empty spot in the middle of the view (BUG-5e1a7b90).
    fn await_walk_in(&mut self) {
        if !self.queue.iter().any(|b| matches!(b, Beat::WalkIn(0))) {
            return;
        }
        for &b in self.out_with(0) {
            self.inside[b] = 0.;
            self.enter[b] = walk_in_off(self.double, 0, b, 0.);
        }
    }
    fn out_with(&self, side: usize) -> &'static [usize] {
        match (self.double, side) {
            (true, 0) => &[0, 2],
            (true, _) => &[1, 3],
            (false, 0) => &[0],
            (false, _) => &[1],
        }
    }
    /// Nothing moves on until the player does: the command menu, a page or box that waits for a button, or nothing left to play.
    pub fn waits_for_the_player(&self) -> bool {
        self.idle_or_done() || self.waiting_for_button() || self.choosing()
    }
    /// Whether Let's Go's waiting views may play: while the battle opens or waits for the player. A turn being told is seen from the
    /// view that holds both sides: a waiting view is often by one Pokemon alone, and stood on it while the other's HP bar fell.
    /// The reveal's covered frame stands, waiting (`hold_reveal`).
    pub fn under_its_cover(&self) -> bool {
        self.hold_reveal && self.t == 0. && matches!(self.current, Some(Beat::Fx(Fx::Wipe | Fx::WhiteFade)))
    }

    /// Battler `b` is away between a two-turn move's turns (FLY, DIG, DIVE, BOUNCE) and no look of its own side is playing (the release's
    /// shows it coming back): its model is drawn in no view, whatever the other side's move looks at (BUG-5e1a7bf5).
    pub fn away_unseen(&self, b: usize) -> bool {
        self.held_gone[b] && !self.look.as_ref().is_some_and(|l| l.side == b)
    }
    /// Battler `b` STANDS (D-2023): out of its ball and drawn, not fainted or away, and a send-out of its own past the ball's opening.
    pub fn stands(&self, b: usize) -> bool {
        let opened = self.coming_out().is_none_or(|(c, t, _, opens)| c != b || t >= opens);
        !self.gone[b] && !self.held_gone[b] && self.inside[b] < 0.5 && opened
    }
    /// Not once the battle's ending has been told: a last page may wait for its button past the home view's first seconds, and a waiting
    /// view begun there flashed by ahead of the fade (BUG-5e1a7c5a).
    pub fn waiting_views_play(&self) -> bool {
        !self.over_told && (self.in_opening() || self.waits_for_the_player())
    }
    /// Waiting for the player's choice (the buttons are up).
    pub fn choosing(&self) -> bool {
        matches!(self.current, Some(Beat::Choose))
    }
    /// The battle's start is playing: no choice has been made yet (the buttons are not up for the first time).
    pub fn in_opening(&self) -> bool {
        !self.turns_begun && !self.choosing()
    }
    /// The step being played and how many wait behind it: a hidden run that ran out of time names where it stood.
    pub fn standing_at(&self) -> String {
        format!("{:?} with {} queued", self.current, self.queue.len())
    }
    /// A page is up that waits for a button (the prompt shows). The prize line is one once its count has run: it waits for a press as
    /// FireRed's string does (a hidden run that found the battle's last page without its prompt, and so never pressed it).
    pub fn waiting_for_button(&self) -> bool {
        match &self.current {
            // TextPrinterWaitWithDownArrow: the prompt once the printer is done with the page.
            Some(Beat::Page(..)) => self.printed(),
            Some(Beat::LevelUp { .. }) => true,
            Some(Beat::Prize { waits, .. }) => *waits && self.t >= PRIZE_COUNT_SECS && self.printed(),
            _ => false,
        }
    }
    /// The level-up window as it stands (Cmd_drawlvlupbox): its rows, a stat's name and its gain on the first page or its new value on the
    /// second; None when no window is up.
    pub fn level_up_rows(&self) -> Option<Vec<(&'static str, String)>> {
        let Some(Beat::LevelUp { before, after }) = &self.current else { return None };
        Some(if self.level_up_page == 0 { show::level_up_gains(before, after) } else { show::level_up_new_stats(after) })
    }
    /// Nothing queued or playing.
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.current.is_none() && self.queue.is_empty()
    }
    /// Nothing queued, playing or fading in (a battle can start).
    pub fn idle_or_done(&self) -> bool {
        self.current.is_none() && self.queue.is_empty() && !self.fading_in
    }
    /// The ball is still in the air, on the ground or about to be: a catch has not been seen to succeed
    /// or fail yet, although the battle already knows (the music waits for this, BL-3049).
    pub fn ball_in_play(&self) -> bool {
        let ball = |b: &Beat| matches!(b, Beat::Throw(_) | Beat::Rock | Beat::BreakOut | Beat::Click);
        self.current.as_ref().is_some_and(ball) || self.queue.iter().any(ball)
    }
    /// The line on screen now.
    pub fn line(&self) -> Option<&str> {
        if matches!(self.current, Some(Beat::Prize { .. })) {
            return Some(&self.prize_line);
        }
        self.current.as_ref().and_then(Self::text)
    }
    fn text(beat: &Beat) -> Option<&str> {
        match beat {
            Beat::Line(l) | Beat::Message(l, _) | Beat::LineOut(l, _) | Beat::Page(l, _) => Some(l),
            _ => None,
        }
    }
    /// The battle has said its first line, or is saying it: from then its box stands (FireRed's window stands the whole battle and keeps a
    /// line until the next is printed over it).
    pub fn box_up(&self) -> bool {
        !self.shown.is_empty() || self.showing_line()
    }
    /// A line is on screen (for model warming: a calm moment, D-35).
    pub fn showing_line(&self) -> bool {
        self.line().is_some()
    }
    /// What the battle box of `side` shows: the director's copy while it plays a turn, else None.
    pub fn box_of(&self, side: usize) -> Option<&BoxMon> {
        self.boxes[side].as_ref()
    }
    /// The kind of Pokemon on `side` as the director shows it, lower case: the model that stands on that side's spot
    /// (never the nickname the box shows).
    pub fn model_kind(&self, side: usize) -> Option<String> {
        self.boxes[side].as_ref().map(BoxMon::kind_key)
    }
    /// The kind on `side`'s spot, by the one key rule (battle::kind_key_of): the director's box while it plays a turn
    /// (`directed`: a switch changes it where the ball opens, not before), else the battle's battler. The battle
    /// model and the camera's height both read it.
    pub fn kind_on(&self, side: usize, directed: bool, battle: &firered_native_prototype::battle::Battle) -> String {
        let (kind, form) = match self.box_of(side).filter(|_| directed) {
            Some(b) => (b.kind_key(), b.form.clone()),
            None => {
                let kind = firered_native_prototype::battle::kind_key_of(&self.shown_species(battle, side));
                // The form the battle's Pokemon wears (a Mega Evolution stays while it is Mega, and again on coming back in).
                let form = battle.mons.get(side).filter(|m| m.kind_key() == kind).and_then(|m| m.form_key());
                (kind, form)
            }
        };
        match form {
            Some(form) => super::models::drawn_key(&form, &kind),
            None => kind,
        }
    }
    /// The Pokemon on `side` wears the model of its form from here on (a Mega Evolution's, at its scene's moment).
    fn wear(&mut self, side: usize, key: String) {
        let plain = key.strip_suffix(firered_native_prototype::mega::SHINY).unwrap_or(&key).to_string();
        if !self.looks_seen.contains(&plain) {
            self.looks_seen.push(plain);
        }
        if let Some(b) = self.boxes.get_mut(side).and_then(Option::as_mut) {
            b.form = Some(key);
        }
    }
    /// The kind whose picture or model stands on `side`'s spot now: the battle's own (`Battle::shown_species`), the unveiled
    /// GHOST's `Ghost` until the SILPH SCOPE's animation has run, and GASTLY in place of the GHOST where Setup has not made the
    /// ghost's picture (FireRed's own, from the player's file).
    pub fn shown_species(&self, battle: &firered_native_prototype::battle::Battle, side: usize) -> String {
        self.shown_species_with(battle, side, ghost_picture_there())
    }
    fn shown_species_with(&self, battle: &firered_native_prototype::battle::Battle, side: usize, picture: bool) -> String {
        let veiled = side == 1 && battle.ghost == firered_native_prototype::battle::Ghost::Unveiled && !self.unveiled;
        let kind = if veiled { firered_native_prototype::battle::GHOST_KIND.to_owned() } else { battle.shown_species(side) };
        if kind == firered_native_prototype::battle::GHOST_KIND && !picture { "Gastly".into() } else { kind }
    }
    /// The boxes show what the battle has now (the buttons are up, or a battle begins): the turn has been seen.
    pub fn snap(&mut self, battle: &firered_native_prototype::battle::Battle) {
        self.snap_with(battle, ghost_picture_there());
    }
    fn snap_with(&mut self, battle: &firered_native_prototype::battle::Battle, picture: bool) {
        use firered_native_prototype::battle::Ghost;
        for side in battle.battlers() {
            let m = &battle.mons[side];
            let veiled = side == 1 && battle.ghost == Ghost::Unveiled && !self.unveiled;
            // Until the SILPH SCOPE has run, the foe is the GHOST in its box too (the real one waits in `veil`).
            let name = if veiled { "GHOST".to_owned() } else { m.name.clone() };
            self.boxes[side] = Some(BoxMon { side, name, species: self.shown_species_with(battle, side, picture), level: m.level, hp: m.hp, max: m.stats[0], status: m.status, form: if veiled { None } else { m.form_key() } });
            if let Some(ball) = self.balls.get_mut(side) {
                *ball = m.poke_ball;
            }
            if side == 1 {
                self.ghost_cry = (battle.ghost != Ghost::None).then(|| m.species.clone());
                self.veil = veiled.then(|| BoxMon { side, name: m.name.clone(), species: m.species.clone(), level: m.level, hp: m.hp, max: m.stats[0], status: m.status, form: None });
            }
        }
    }
    /// The ball takes the Pokemon on `side` in and goes back to its trainer's hand; true when it is over.
    fn recall(&mut self, side: usize, ball: u16) -> bool {
        let k = (self.t / RECALL_SECS).min(1.);
        let absorbed = (self.t / RECALL_ABSORB_SECS).min(1.);
        self.ball_side = side;
        self.ball_from = side;
        self.ball_hand = Some(self.person_of(side));
        self.ball_item = ball;
        self.balls[side] = ball;
        // The lid takes the Pokemon in, then the ball goes back to its trainer's hand (where its line ends).
        if self.t < RECALL_ABSORB_SECS {
            self.ball = Some(Ball::Opening(1. - absorbed));
            self.ball_clip = Some((BallClip::Absorb, self.t.min(ABSORB_SECS)));
        } else {
            self.ball = Some(Ball::Returning((self.t - RECALL_ABSORB_SECS) / (RECALL_SECS - RECALL_ABSORB_SECS)));
            self.ball_clip = None;
        }
        self.inside[side] = absorbed;
        if k >= 1. {
            self.ball = None;
            self.ball_clip = None;
            self.ball_hand = None;
        }
        k >= 1.
    }
    /// How many of a side's balls its row shows yet; None: no row (party_balls::row_state).
    pub fn row(&self, side: usize) -> Option<usize> {
        let whole = crate::party_balls::SLOTS;
        match (self.rows_held, side) {
            (false, _) => Some(whole),
            (true, 0) => self.own_row.map(|(since, span)| (((since + 1e-3) / (span.max(1e-3) / whole as f32)) as usize).min(whole)),
            (true, _) => self.foe_row.then_some(whole),
        }
    }

    /// How long a send-out of a battler lasts, from its start (the line's, or the switch's) to the Pokemon standing: the
    /// moment its person's hand lets the ball go, the ball's flight, and the opening of its lid.
    pub fn send_out_secs(&self, side: usize) -> f32 {
        self.send_light(side).map_or_else(|| self.release[self.person_of(side)] + FLIGHT_SECS + OPEN_SECS, |l| l.grown)
    }
    /// When a battler's ball opens, from its send-out's start.
    fn opens_at(&self, side: usize) -> f32 {
        self.send_light(side).map_or_else(|| self.release[self.person_of(side)] + FLIGHT_SECS, |l| l.opens)
    }
    /// Starts a light on one battler (its look: at itself, from its file's first frame).
    fn start_light(&mut self, id: &'static str, side: usize) -> bool {
        let Some(made) = self.light_file(id) else { return false };
        self.look_serial = self.look_serial.wrapping_add(1);
        let secs = made.secs(0);
        self.look = Some(Look { serial: self.look_serial, side, target: side, move_id: id.into(), at_self: true, charging: false, turn: 0, t: 0., length: secs, row_length: secs, hit_secs: 0., delay: 0. });
        true
    }
    /// One of Let's Go's engine effects, which no move's file holds, at `side`: its particles beside whatever look runs, and its
    /// sound. Without the made file, nothing.
    fn engine_effect(&mut self, id: &'static str, side: usize) {
        let Some(made) = self.light_file(id) else { return };
        self.look_serial = self.look_serial.wrapping_add(1);
        let secs = made.secs(0);
        for (at, wave, heard) in made.own_sounds(0).unwrap_or_default() {
            // (its points are all the one Pokemon's)
            let ask = own_wave(wave, heard, side, side);
            if at <= 0. {
                self.sounds.push(ask);
            } else {
                self.later.push((at, ask));
            }
        }
        // (a slot of its own, so the move's look runs on beside it; its points are all the hit Pokemon's)
        self.burst = Some(Look { serial: self.look_serial, side, target: side, move_id: id.into(), at_self: true, charging: false, turn: 0, t: 0., length: secs, row_length: secs, hit_secs: 0., delay: 0. });
    }
    /// Whether the light `id` that is playing has taken its Pokemon out of sight (its mark `unseen`).
    fn light_unseen(&self, id: &'static str) -> bool {
        let Some(look) = self.look.as_ref().filter(|l| l.move_id == id) else { return false };
        self.light_file(id).and_then(|m| m.marks.get("unseen").map(|u| m.frame(0, look.t) >= *u - 1e-3)).unwrap_or(false)
    }
    /// The camera Let's Go baked for the light of a return, while it plays under BATTLE SCENES FULL: the battler it is
    /// about, the track and where it stands in it.
    pub fn light_view(&self) -> Option<(usize, &'static firered_native_prototype::battle_waiting::Clip, f32)> {
        use firered_native_prototype::big_moments::Scenes;
        // A fall (V4): the faint's camera, from the fall's first step until the faller is gone, standing on its last frame.
        if let Some((side, t)) = self.fall.filter(|_| self.scenes) {
            let view = self.light_file("ee620").filter(|_| self.battle_scenes == Scenes::Full).and_then(|m| m.view.as_ref());
            return view.map(|view| (side, view, (t * view.fps).min(view.position.len().saturating_sub(1) as f32)));
        }
        let look = self.look.as_ref().filter(|_| self.scenes)?;
        // A return's own camera is BATTLE SCENES FULL's; a move's plays wherever the move's made file does.
        let file = match ["ee610", "ee620"].into_iter().find(|id| *id == look.move_id) {
            Some(id) => self.light_file(id).filter(|_| self.battle_scenes == Scenes::Full),
            None => self.moves_file(&look.move_id, look.charging),
        };
        let view = file?.view.as_ref()?;
        Some((look.side, view, light_frame(look.t, view.fps, view.position.len())?))
    }
    fn moves_file(&self, id: &str, charging: bool) -> Option<&'static firered_native_prototype::made_move::Made> {
        match self.light_files {
            Some(files) => files.get(id),
            None => firered_native_prototype::made_move::plays(id, charging),
        }
    }
    /// Whether the view `light_view` gives is a move's own camera file.
    pub fn moves_view(&self) -> bool {
        self.fall.is_none() && self.light_view().is_some() && self.look.as_ref().is_some_and(|l| !matches!(l.move_id.as_str(), "ee610" | "ee620"))
    }
    fn light_file(&self, id: &'static str) -> Option<&'static firered_native_prototype::made_move::Made> {
        match self.light_files {
            Some(files) => files.get(id),
            None => firered_native_prototype::made_move::plays(id, false),
        }
    }
    /// The light a send-out of `side` plays where Setup made it and it says its marks: the one sent out in mid battle, the
    /// player's at a battle's start, a trainer's there.
    fn send_light(&self, side: usize) -> Option<SendLight> {
        let mid = matches!(self.current, Some(Beat::SendOut(..)));
        let person = self.person_of(side);
        let id = if mid { "ee630" } else if person & 1 == 1 { "ee420" } else { "ee410" };
        let made = self.light_file(id)?;
        let mark = |name: &str| made.marks.get(name).copied();
        let (appear, rate) = (mark("appear")?, made.rate);
        // The hand's throw and the flight are ours; in mid battle the ball then lies, as long as the file has it, until the burst.
        let lie = if mid { (appear - mark("land")?) / rate } else { 0. };
        let opens = self.release[person] + FLIGHT_SECS + lie;
        let after = |m: f32| opens + (m - appear) / rate;
        Some(SendLight { id, rate, appear, secs: made.secs(0), opens, gone: after(mark("ball_gone")?), shown: after(mark("shown")?), grown: after(mark("grown")?) })
    }
    /// The send-out under way: the battler coming out (a double's first of two), the seconds since it began, when its ball leaves the hand
    /// and when it opens.
    pub fn coming_out(&self) -> Option<(usize, f32, f32, f32)> {
        let b = match self.current.as_ref()? {
            Beat::SendOut(m, _) => m.side,
            Beat::LineOut(_, side) => self.out_with(*side)[0],
            _ => return None,
        };
        let release = self.release[self.person_of(b)];
        Some((b, self.t, release, self.opens_at(b)))
    }
    /// How Pokemon come out of their balls `t` seconds into their send-out (one, or a double's two together): each ball is in its
    /// person's hand until the release, flies from there, then opens on the Pokemon's spot.
    fn come_out(&mut self, battlers: &[usize], t: f32) {
        for (slot, &side) in battlers.iter().enumerate() {
            let person = self.person_of(side);
            let release = self.release[person];
            let light = self.send_light(side);
            let opens = light.map_or(release + FLIGHT_SECS, |l| l.opens);
            // The light starts as the ball lands: as the burst does, or ahead of it where the file has the ball lie first.
            if let Some(l) = light.filter(|l| self.lit & (1 << slot) == 0 && t >= release + FLIGHT_SECS && t < l.grown) {
                self.lit |= 1 << slot;
                self.look_serial = self.look_serial.wrapping_add(1);
                let look = Some(Look { serial: self.look_serial, side, target: side, move_id: l.id.into(), at_self: true, charging: false, turn: 0, t: (l.appear / l.rate + t - l.opens).max(0.), length: l.secs, row_length: l.secs, hit_secs: 0., delay: 0. });
                *(if slot == 0 { &mut self.look } else { &mut self.second_look }) = look;
            }
            let mut view = BallView { side, from: side, hand: Some(person), item: self.balls[side], ..Default::default() };
            self.throw_t[person] = Some(t);
            if t < release {
                view.ball = Some(Ball::Held);
                self.inside[side] = 1.;
            } else if t < opens {
                view.ball = Some(if t < release + FLIGHT_SECS { Ball::Flying((t - release) / FLIGHT_SECS) } else { Ball::Opening(0.) });
                self.inside[side] = 1.;
            } else if let Some(l) = light {
                // The ball opens in the burst and is gone under it; the Pokemon's size and whether it is seen are the file's.
                let o = ((t - opens) / (l.gone - opens).max(1e-3)).min(1.);
                view.ball = (t < l.gone).then_some(Ball::Opening(o));
                view.clip = (t < l.gone).then_some((BallClip::Open, o * OPEN_SECS));
                self.inside[side] = 0.;
            } else {
                let o = ((t - opens) / OPEN_SECS).min(1.);
                view.ball = Some(Ball::Opening(o));
                view.clip = Some((BallClip::Open, o * OPEN_SECS));
                self.inside[side] = 1. - o;
            }
            self.landing[side] = t >= opens && t < self.send_out_secs(side);
            if t >= self.send_out_secs(side) {
                view = BallView { side, from: side, item: self.balls[side], ..Default::default() };
                self.inside[side] = 0.;
                self.throw_t[person] = None;
            }
            if slot == 0 {
                (self.ball, self.ball_side, self.ball_from, self.ball_hand, self.ball_item, self.ball_clip) = (view.ball, view.side, view.from, view.hand, view.item, view.clip);
            } else {
                self.second = view;
            }
        }
    }
    /// A send-out that ends: the ball's sound and the cry still come, and the Pokemon stand.
    /// SH-4: the sparkle of the shiny Pokemon among `battlers` (their box wears a shiny model) plays next; nothing is queued for a
    /// battle with none, so every other opening is the beats it always was.
    fn queue_sparkle(&mut self, battlers: &[usize]) {
        let mask = battlers.iter().filter(|b| self.boxes[**b].as_ref().is_some_and(BoxMon::shiny)).fold(0u8, |m, b| m | (1u8 << *b));
        if mask != 0 {
            // AnimTask_ShinySparkles' 60 frames count from the Pokemon being seen.
            let seen = battlers.first().and_then(|b| self.send_light(*b)).filter(|_| matches!(self.current, Some(Beat::SendOut(..) | Beat::LineOut(..)))).map(|l| l.grown - l.shown);
            self.sparkle_wait = seen.map(|s| firered_native_prototype::shiny::WAIT_FRAMES / firered_native_prototype::shiny::FPS - s);
            self.queue.push_front(Beat::Sparkle(mask));
        }
    }
    fn finish_send_out(&mut self, battlers: &[usize]) {
        let total = battlers.iter().map(|b| self.send_out_secs(*b)).fold(0., f32::max);
        if self.t < total {
            for b in battlers {
                self.send_out_sounds(*b, self.t, total);
            }
            self.come_out(battlers, total);
        }
    }
    /// Asks the stage to leave marks on the ground at `side` (MO-21): counted up so the stage sees each once.
    fn leave_marks(&mut self, marks: Vec<(String, f32)>, side: usize, kind: String) {
        if marks.is_empty() {
            return;
        }
        self.mark_serial = self.mark_serial.wrapping_add(1);
        self.mark = Some(MarkEvent { serial: self.mark_serial, marks, side, kind, clear: false });
    }
    /// A Pokemon that goes down is no one's halo: its side's marks are taken off the ground as its faint begins.
    fn clear_marks(&mut self, side: usize) {
        self.mark_serial = self.mark_serial.wrapping_add(1);
        self.mark = Some(MarkEvent { serial: self.mark_serial, marks: vec![], side, kind: String::new(), clear: true });
    }
    /// Whether the beats still queued after the playing move's look faint the Pokemon on `side` (up to the next move's look).
    fn faints_after_this_hit(&self, side: usize) -> bool {
        self.queue.iter().take_while(|b| !matches!(b, Beat::MoveLook { plays: true, .. })).any(|b| matches!(b, Beat::Act(Act::Faint { side: s }) if *s == side))
    }
    /// The camera's shots of this frame (MO-20): a big move's three, or a moment's one, scaled by how far the moment has come.
    fn update_shot(&mut self) {
        use firered_native_prototype::big_moments::{self, Pick, ShotMod};
        self.shot = None;
        if self.battle_scenes != big_moments::Scenes::Full {
            return;
        }
        let ease = big_moments::ease_secs();
        if let (Some(b), Some(l)) = (self.big.as_ref(), self.look.as_ref()) {
            if let Some(mv) = b.mv.as_ref().filter(|_| b.serial == l.serial) {
                let weights = big_moments::shot_weights(l.t, b.windup, l.hit_secs, l.length, ease);
                // MO-28: the extra shot on the face is the legendary's own: anyone else using the move gets the move's staging without it.
                let own = self.boxes[b.side].as_ref().is_some_and(|x| mv.is_own(&x.species));
                let mods = big_moments::style_mods(&mv.style, b.turn, mv.face && own);
                self.shot = Some(Shot { weights, mods, amount: 1., side: b.side, target: b.target, swing: 0. });
                return;
            }
            // O4: a Let's Go timeline that names a camera cuts the look: the three shots, the first until the camera's frame.
            if let (None, Some(cut)) = (b.mv.as_ref(), b.cut.filter(|_| b.serial == l.serial)) {
                let windup = (cut * l.row_length).min(l.hit_secs * 0.8);
                let weights = big_moments::shot_weights(l.t, windup, l.hit_secs, l.length, ease);
                let mods = big_moments::style_mods("three", b.turn, false);
                self.shot = Some(Shot { weights, mods, amount: 1., side: b.side, target: b.target, swing: 0. });
                return;
            }
        }
        // The Mega scene (MO-28): the side view, turning a slow quarter circle round the Pokemon through the scene.
        if let Some(l) = self.look.as_ref().filter(|l| l.move_id.starts_with(firered_native_prototype::move_looks::MEGA_SCENE)) {
            if let Some(m) = big_moments::moment("mega") {
                let side = ShotMod { pick: Pick::Side, back: 0., up: 0., tilt: 0. };
                self.shot = Some(Shot { weights: [0., 1., 0.], mods: [side; 3], amount: 1., side: l.side, target: l.side ^ 1, swing: m.orbit * (l.t / l.length.max(0.01)).clamp(0., 1.) });
                return;
            }
        }
        if let Some(m) = self.moment {
            let k = big_moments::moment_weight(m.t, m.secs, ease);
            let (side, target) = (m.side ^ 1, m.side);
            let wide = ShotMod { pick: Pick::Wide, back: 0., up: 0., tilt: 0. };
            let (weights, mods, amount) = match m.kind {
                // 10 percent push in on the target.
                MomentKind::Crit => ([0., 1. - k, k], [wide, wide, ShotMod { pick: Pick::Side, back: -big_moments::moment("crit").map_or(0.1, |c| c.push), up: 0., tilt: 0. }], 1.),
                // Holds on the target.
                MomentKind::Ending => ([0., 1. - k, k], [wide, wide, ShotMod { pick: Pick::Side, back: -0.15, up: 0., tilt: 0. }], 1.),
            };
            self.shot = Some(Shot { weights, mods, amount, side, target, swing: 0. });
        }
    }
    /// What the beat tells the camera's answer (`answered`).
    fn tell(&mut self, beat: &Beat) {
        use firered_native_prototype::battle_camera::Cue;
        let foe = |side: usize| side & 1 == 1;
        let cue = match beat {
            Beat::MoveLook { side, plays: true, .. } => Cue::Acts { foe: foe(*side) },
            // (a Pokemon that is away is not shown being hit: `apply`)
            Beat::Act(Act::Hit { side }) if !self.held_gone[*side] => Cue::Hit { foe: foe(*side) },
            Beat::Act(Act::Faint { .. }) => Cue::Falls,
            Beat::Recall(side, _) => Cue::Switch { foe: foe(*side) },
            Beat::FaintRecall(side) if !(self.wild && side & 1 == 1) && self.light_file("ee620").is_none() => Cue::Switch { foe: foe(*side) },
            Beat::Click => Cue::Caught,
            Beat::Choose => Cue::Menu,
            _ => return,
        };
        self.answered.push(cue);
    }

    /// The made move a look plays.
    fn made_of(&self, move_id: &str, charging: bool) -> Option<&'static firered_native_prototype::made_move::Made> {
        #[cfg(test)]
        if let Some(made) = self.stand_in_made {
            return Some(made);
        }
        firered_native_prototype::made_move::plays(move_id, charging)
    }

    /// The mark of the clip `side`'s Pokemon plays for this attack, seconds into it (0: none): the clip is picked as the stage
    /// picks it (the file's clip by its slot, else by its attack number, else by the move).
    fn clip_mark(&self, side: usize, made: &firered_native_prototype::made_move::Made, class: AttackClass, move_id: &str) -> f32 {
        let Some(kind) = self.model_kind(side) else { return 0. };
        let release = self.attack_release.get(&kind).copied().unwrap_or_default();
        let of_clip = |clip: usize| match clip {
            3 => release[0],
            6 => release[1],
            _ => 0.,
        };
        if let Some((_, clip)) = made.slot_clip(0, 0) {
            return of_clip(clip);
        }
        if let Some(number) = made.attack_number() {
            let numbered = self.attack_marks.get(&kind).and_then(|marks| marks.get((number as usize).checked_sub(30)?).copied());
            return numbered.unwrap_or_else(|| of_clip(firered_native_prototype::made_move::attack_split(number)));
        }
        let class_clip = if matches!(class, AttackClass::Physical) { 3 } else { 6 };
        of_clip(crate::models::attack_clip(move_id, class_clip))
    }

    fn apply(&mut self, beat: Beat) {
        self.tell(&beat);
        match beat {
            // ML-5: the look begins: the attacker's clip (what Act::Attack asks of the stage), the move's own sounds and the look's
            // own clock, which runs on whatever beat is playing (the engine's hit starts at its hit frame, not at the look's end).
            Beat::MoveLook { side, target, move_id, class, at_self, plays: true, charging, turn, size } => {
                self.size = Some(size);
                // BATTLE SCENES OFF (MO-26): no move look at all, as FireRed's BATTLE SCENE OFF; the hit and the bar are the engine's own.
                if self.battle_scenes == firered_native_prototype::big_moments::Scenes::Off {
                    return;
                }
                if is_weather_look(&move_id) && (weather_held(&move_id, self.weather_ended, crate::battle_stage::BATTLE_WEATHER) || firered_native_prototype::made_move::plays(&move_id, false).is_none()) {
                    return;
                }
                // The view the battle had comes back when the look ends or is cut (one rule, at the end of a step).
                if self.look_view.is_none() {
                    self.look_view = Some(self.view);
                }
                // A stat change's look is no attack: its Pokemon plays no attack clip.
                // The drain of LEECH SEED is ABSORB's look with class Status (a real ABSORB is Special): no clip either.
                let own = firered_native_prototype::move_looks::is_stat_look(&move_id)
                    || firered_native_prototype::move_looks::is_status_look(&move_id)
                    || (move_id == "MOVE_ABSORB" && matches!(class, AttackClass::Status));
                // A made move says when its user's clip starts (made_move.rs); every other look starts it at once.
                // (nor one its own move spins around or asks to idle with no clip named: the clip's step forward carried it off)
                let idle = self.made_of(&move_id, charging).is_some_and(|m| m.keeps_its_user_idle(turn));
                let attack = (!own && !idle).then(|| Act::Attack { side, class, at_self, move_id: move_id.clone() });
                // The user's clip is laid so that its own mark falls on the file's attack step (BUG-c6de142b): it starts that much
                // ahead of the step, and where the mark is longer than the step's time the look waits for the rest.
                let step = self.made_of(&move_id, charging).and_then(|m| m.attack_step(turn).map(|at| (m, at)));
                let mark = step.filter(|_| attack.is_some()).map_or(0., |(m, _)| self.clip_mark(side, m, class, &move_id));
                let attack_secs = step.map_or(0., |(_, at)| at);
                let clip_at = (attack_secs - mark).max(0.);
                let wind_up = (mark - attack_secs).max(0.).min(MAX_LAUNCH_WAIT_SECS);
                let late = match attack {
                    Some(act) if clip_at > 0. => Some(act),
                    Some(act) => {
                        self.apply(Beat::Act(act));
                        None
                    }
                    None => None,
                };
                let row = firered_native_prototype::move_looks::looks().row_for(&move_id, charging);
                // The camera is the row's (ML-5): a look on the user alone keeps the view the attack had on its side; one that
                // travels to or lands on the target uses the view that holds both.
                if row.as_ref().is_none_or(|r| r.view == "both") {
                    self.view = Some(View::Main);
                }
                self.look_serial = self.look_serial.wrapping_add(1);
                // The effect leaves the attacker only when the attacker's own clip lets the move go (never at the move's start).
                let release = self.model_kind(side).and_then(|k| self.attack_release.get(&k).copied()).map_or(0., |r| if matches!(class, AttackClass::Physical) { r[0] } else { r[1] });
                // A move played as its game made it (made_move.rs) has its own times from the first frame on.
                // A stat change's look, though it is no attack, plays its game's own effect where it is made.
                let made = self.made_of(&move_id, charging).filter(|_| !own || firered_native_prototype::move_looks::is_stat_look(&move_id));
                let delay = match row.as_ref().and_then(|r| r.launch_secs()) {
                    _ if made.is_some() => wind_up,
                    // No clip plays for a look of its own: nothing to wait for.
                    _ if own => 0.,
                    Some(launch) if release > launch => (release - launch).min(MAX_LAUNCH_WAIT_SECS),
                    _ => 0.,
                };
                self.start_move_cues(made, &move_id, turn, side, if at_self { side } else { target }, delay);
                use firered_native_prototype::big_moments::{self, Scenes};
                // PLAIN (MO-26) plays the look at its own length: the step's wind-up and aftermath are taken out again.
                let plain = self.battle_scenes == Scenes::Plain;
                let row_length = match row.as_ref() {
                    Some(r) if plain && !charging => r.plain_length_secs(),
                    _ => firered_native_prototype::move_looks::length_secs(&move_id, charging),
                };
                let fire_red = firered_native_prototype::move_tasks::turn_secs(&move_id, firered_native_prototype::move_tasks::turn_index(&move_id, turn));
                let length = row_length.max(fire_red).min(firered_native_prototype::move_looks::MAX_LOOK_SECS);
                let hit_secs = row.as_ref().map_or(0., |r| if plain && !charging { r.plain_hit_secs() } else { r.hit_secs() }).min(length);
                // A move played as its game made it is as long as its game's and lands where it does.
                let (length, row_length, hit_secs) = made.map_or((length, row_length, hit_secs), |m| (m.secs(turn), m.secs(turn), m.hit_secs(turn).min(m.secs(turn))));
                let (length, row_length, hit_secs) = weather_lengths(&move_id, self.made_of(&move_id, charging), turn, (length, row_length, hit_secs));
                // FULL: the big moment's staging (the hold at the hit, the three shots, the mark) is kept for the look's serial.
                self.big = None;
                if self.battle_scenes == Scenes::Full && !own && made.is_none() {
                    if let Some(r) = row.as_ref() {
                        let mv = big_moments::big(&move_id).cloned();
                        let cut = r.cuts.first().copied();
                        if mv.is_some() || r.step >= 2 || cut.is_some() {
                            self.big = Some(BigRun { serial: self.look_serial, mv, windup: r.windup, step: r.step, kind: r.kind.clone(), side, target: if at_self { side } else { target }, turn, charging, armed: false, cut });
                        }
                    }
                }
                self.look = Some(Look { serial: self.look_serial, side, target, move_id, at_self, charging, turn, t: 0., length, row_length, hit_secs, delay });
                self.attack_later = late.map(|act| (self.look_serial, clip_at, act));
                let other = if at_self { side } else { target };
                // (the target's asked clip, or else the user's further one: one is held at a time)
                self.clip_later = made.and_then(|m| m.slot_clip(turn, 1).map(|c| (c, other)).or_else(|| m.again_clip(turn).map(|c| (c, side))))
                    .map(|((secs, clip), side)| (self.look_serial, secs, Act::Clip { side, clip }));
            }
            // A critical hit or the hit that ends the battle (MO-22): the hold, a push in on the target and a ring of dust (FULL only).
            Beat::Moment(kind) => {
                use firered_native_prototype::big_moments;
                if self.battle_scenes != big_moments::Scenes::Full {
                    return;
                }
                let side = self.last_hit;
                match kind {
                    MomentKind::Crit => {
                        let m = big_moments::moment("crit").expect("move-big.json has the critical hit");
                        self.clock.arm(m.hold, 0.);
                        self.moment = Some(MomentRun { kind, t: 0., secs: m.added.max(0.2), side });
                        // D-581: a critical hit leaves no glow on the ground either (only a burnt patch is ever left).
                        if !self.faints_after_this_hit(side) && big_moments::is_burn_mark(&m.mark) {
                            self.leave_marks(vec![(m.mark.clone(), 1.0)], side, String::new());
                        }
                    }
                    MomentKind::Ending => {
                        let m = big_moments::moment("ending").expect("move-big.json has the ending hit");
                        self.clock.arm(m.hold, m.slow_secs);
                        self.moment = Some(MomentRun { kind, t: 0., secs: m.added.max(0.3), side });
                    }
                }
            }
            Beat::Away { side, away } => self.held_gone[side] = away,
            Beat::Act(act) => {
                // FireRed's PlayerHandleHitAnimation does nothing for a sprite that is invisible: a Pokemon that is away (FLY, DIG)
                // is not shown being hit; the bar and the move's own tasks go on.
                if let Act::Hit { side } = &act {
                    if self.held_gone[*side] {
                        self.view = Some(View::Main);
                        self.act = None;
                        return;
                    }
                }
                match &act {
                    Act::Attack { side, .. } => self.view = Some(View::Side(*side)),
                    // The move's own camera and view stand.
                    Act::Clip { .. } => {}
                    Act::Hit { side } => {
                        self.hit_at = Some(self.wall);
                        self.view = Some(View::Main);
                        self.shake_serial = self.shake_serial.wrapping_add(1);
                        self.last_hit = *side;
                    }
                    Act::Faint { side } => {
                        // A trainer's Pokemon and the player's own go back in Let's Go's light as they fall; a wild one has no ball.
                        if !(self.wild && *side & 1 == 1) {
                            self.start_light("ee620", *side);
                        }
                        self.faints_shown[*side] += 1;
                        self.down[*side] = true;
                        self.view = Some(View::Main);
                        self.held_gone[*side] = false;
                        // The faint's own camera looks at the faller, a wild one (which has no light) as well, and no shot of ours (V4).
                        self.fall = Some((*side, 0.));
                        // No ring under it as it falls: its marks are cleared.
                        if self.battle_scenes == firered_native_prototype::big_moments::Scenes::Full {
                            self.clear_marks(*side);
                        }
                    }
                }
                self.act = Some(act);
                self.act_serial = self.act_serial.wrapping_add(1);
                self.acting = true;
            }
            Beat::Hp { side, to, max } => {
                if let Some(b) = self.boxes[side].as_mut() {
                    b.hp = to;
                    b.max = max;
                }
            }
            Beat::Weather(kind) => {
                if kind == 0 {
                    self.weather_ended = self.weather;
                }
                self.weather = kind;
            }
            Beat::Icons(icons) => {
                for (side, status, _) in icons {
                    if let Some(b) = self.boxes.get_mut(usize::from(side)).and_then(Option::as_mut) {
                        b.status = status;
                    }
                }
            }
            Beat::Engine(side, id) => self.engine_effect(id, side),
            Beat::Gone(side) => {
                // The faller is gone: its camera's cut back.
                self.fall = self.fall.filter(|(b, _)| *b != side);
                self.gone[side] = true;
                self.held_gone[side] = false;
            }
            // The beaten trainer's shot needs its trainer on the stage (the versus shot was shown); with none, the view stays.
            Beat::View(View::Beaten) if !self.staged => {}
            Beat::View(view) => {
                self.view = Some(view);
                self.pose = matches!(view, View::Pose | View::Versus);
                self.staged |= view == View::Versus;
            }
            // A wild battle's victory music starts only while the player's own Pokemon stands (Cmd_getexp, battle_script_commands.c
            // 3216-3220: gBattleMons[0].hp != 0); a trainer's defeat line always starts the trainer's.
            Beat::WinMusic { wild } => {
                self.win_music |= if wild { self.wild && !self.gone[0] } else { true };
                self.beaten |= !wild;
            }
            Beat::Sound(ask, after) => {
                if after <= 0. {
                    self.sounds.push(ask);
                } else {
                    self.later.push((after, ask));
                }
            }
            Beat::Cry(side, mode) => {
                // The wild Pokemon of the opening (its one normal cry, SpriteCB_MoveWildMonToRight) sparkles when it is shiny.
                if matches!(mode, CryMode::Normal) && !self.turns_begun {
                    self.queue_sparkle(&[side]);
                }
                if let Some(b) = self.boxes[side].as_ref() {
                    // FireRed plays the real kind's cry whatever picture the GHOST has (SpriteCB_MoveWildMonToRight, data[2]).
                    let species = self.ghost_cry.clone().filter(|_| side == 1).unwrap_or_else(|| b.species.clone());
                    self.sounds.push(Ask::Cry { species, mode, pan: side_pan(side), of: Some(side) });
                }
            }
            _ => {}
        }
    }
    /// ML-6: the move's own sounds, FireRed's, from the frame its look begins (60 a second of the look's own clock, which is the
    /// game's: the game-speed setting scales it): the first at once, the others waiting in `later`, which counts the same game
    /// seconds a look does. They are asked as their time comes even after the look has ended (a cue later than the look's length
    /// is not cut). The turn is the engine's own (the animation's sB_ANIM_TURN, carried by its event): the charge turn is 0, a
    /// two-turn move's release 1, a multi-hit move's hits 0, 1, 2.
    fn start_cues(&mut self, move_id: &str, turn: u8, side: usize, target: usize, delay: f32) {
        use firered_native_prototype::move_sounds::{self, Sound};
        let turn = move_sounds::turn_index(move_id, turn);
        let line = move_sounds::timeline(move_id, turn, side, target);
        self.look_cues = line.len();
        for t in line {
            let ask = match t.sound {
                Sound::Effect { number, pan } => Ask::EffectAt(number, pan),
                Sound::Pan { number, pan } => Ask::PanOf(number, pan),
                Sound::Cry { side, mode, pan } => match self.boxes[side].as_ref() {
                    Some(b) => Ask::Cry { species: b.species.clone(), mode, pan, of: Some(side) },
                    None => continue,
                },
            };
            if t.frame == 0 && delay <= 0. {
                self.sounds.push(ask);
            } else {
                self.later.push((delay + t.frame as f32 / firered_native_prototype::move_sounds::FRAMES_PER_SEC, ask));
            }
        }
    }
    /// The look's sounds: a made move that brings its own plays them and none of ours; every other move plays ours.
    fn start_move_cues(&mut self, made: Option<&firered_native_prototype::made_move::Made>, move_id: &str, turn: u8, side: usize, target: usize, delay: f32) {
        match made.and_then(|m| m.own_sounds(turn).map(|theirs| (m, theirs))) {
            Some((m, theirs)) => {
                m.wave_lines(move_id, turn).iter().for_each(|line| eprintln!("{line}"));
                self.start_own_cues(theirs, delay, side, target);
                // The voice the move asks for beside them; our own cues carry their own cries.
                for (at, who) in m.cries(turn) {
                    let of = [side, target][who];
                    let Some(species) = self.boxes[of].as_ref().map(|b| b.species.clone()) else { continue };
                    let ask = Ask::Cry { species, mode: CryMode::Normal, pan: side_pan(of), of: Some(of) };
                    self.look_cues += 1;
                    if at + delay <= 0. {
                        self.sounds.push(ask);
                    } else {
                        self.later.push((delay + at, ask));
                    }
                }
            }
            None => self.start_cues(move_id, turn, side, target, delay),
        }
    }
    /// A made move's own waves, each at its time from the look's start, as `start_cues` asks ours.
    fn start_own_cues(&mut self, waves: Vec<(f32, String, Option<u8>)>, delay: f32, side: usize, target: usize) {
        self.look_cues = waves.len();
        for (at, path, heard) in waves {
            let ask = own_wave(path, heard, side, target);
            if at + delay <= 0. {
                self.sounds.push(ask);
            } else {
                self.later.push((delay + at, ask));
            }
        }
    }
    /// A sound at a moment inside a beat: asked once, when the beat's clock reaches `at` seconds (a moment equal to
    /// the beat's own length is asked as the beat ends there).
    fn at(&mut self, before: f32, at: f32, ask: Ask) {
        if (before < at && self.t >= at) || (at == 0. && before == 0.) {
            self.sounds.push(ask);
        }
    }
    /// The send-out's sounds over `k` (0 to 1) as FireRed plays them (WS-12): the ball opens (battle_anim_special.c 1438,
    /// SE_BALL_OPEN) and the Pokemon cries (pokeball.c 680-701, Task_PlayCryWhenReleasedFromBall: NORMAL, or WEAK by
    /// ShouldPlayNormalMonCry), as it comes out. No throw: SE_BALL_THROW is the ball thrown at a wild Pokemon
    /// (battle_anim_special.c 794) and an unused branch (pokeball.c 435), never a send-out.
    fn send_out_sounds(&mut self, side: usize, before: f32, t: f32) {
        let opens = self.opens_at(side);
        if before < opens && t >= opens {
            self.sounds.push(Ask::Hook("ball.open"));
            if let Some(b) = self.boxes[side].as_ref() {
                self.sounds.push(Ask::Cry { species: b.species.clone(), mode: send_out_cry(b.hp, b.max, b.status), pan: side_pan(side), of: Some(side) });
            }
        }
    }
    /// The moves this turn still has to show, as (the move, its charge): known from the choice on, ahead of their looks.
    pub fn moves_to_come(&self) -> impl Iterator<Item = (&String, bool)> {
        self.queue.iter().filter_map(|beat| match beat {
            Beat::MoveLook { move_id, plays: true, charging, .. } => Some((move_id, *charging)),
            _ => None,
        })
    }

    /// Advance by `dt` game seconds. `confirm` was just pressed; `held` is held. A choice ends `Choose`
    /// from outside (`chosen`).
    pub fn step(&mut self, dt: f32, confirm: bool, held: bool) -> Option<Cue> {
        let mut cue = None;
        // MO-22: a hold stands the picture still and the half speed after it slows it; the sounds keep the real clock (`real`).
        let real = dt;
        self.wall += real;
        let dt = self.clock.tick(dt);
        self.since_stood += dt;
        if let Some((since, _)) = self.own_row.as_mut() {
            *since += dt;
        }
        // A held button never changes a beat's pace (D-462, BL-3236): in FireRed a held A or B only prints text faster (the printer, below),
        // and a press passes a waiting line. The run button held in the field, or A or B held through the text, hurries nothing here.
        // The wait has an end: after `PARTS_WAIT` the move begins with what is there.
        if !self.look.as_ref().is_some_and(|l| l.t == 0.) {
            self.parts_waited = 0.;
        }
        let held_for_parts = self.parts_coming && self.parts_waited < PARTS_WAIT && self.look.as_ref().is_some_and(|l| l.delay <= 0. && l.t == 0.);
        if held_for_parts {
            self.parts_waited += dt;
        }
        for (left, ask) in std::mem::take(&mut self.later) {
            if held_for_parts {
                self.later.push((left, ask));
                continue;
            }
            // A sound due within a thousandth of a second of this step is due in it: sixtieths added up one step at a time
            // must not land a frame late (a move's cues are counted in frames, ML-6).
            if left - real <= 1e-3 {
                self.sounds.push(ask);
            } else {
                self.later.push((left - real, ask));
            }
        }
        // The look's own clock runs on whatever beat is playing; the sounds' `later` counts the same game seconds.
        if let Some(l) = self.burst.as_mut() {
            l.t += dt;
            if l.t >= l.length {
                self.burst = None;
            }
        }
        if let Some(l) = self.second_look.as_mut() {
            l.t += dt;
            if l.t >= l.length {
                self.second_look = None;
            }
        }
        if let Some(l) = self.look.as_mut() {
            if l.delay > 0. {
                l.delay -= dt;
            } else if !held_for_parts {
                l.t += dt;
            }
            if l.t >= l.length {
                self.look = None;
            }
        }
        // A made move's attack clip, at the frame its file gives; a look that was cut takes it with it.
        if let Some((serial, secs, act)) = self.attack_later.take() {
            match self.look.as_ref().filter(|l| l.serial == serial).map(|l| l.delay <= 0. && l.t >= secs) {
                Some(true) => self.apply(Beat::Act(act)),
                Some(false) => self.attack_later = Some((serial, secs, act)),
                None => {}
            }
        }
        if let Some((serial, secs, act)) = self.clip_later.take() {
            match self.look.as_ref().filter(|l| l.serial == serial).map(|l| l.delay <= 0. && l.t >= secs) {
                Some(true) => self.apply(Beat::Act(act)),
                Some(false) => self.clip_later = Some((serial, secs, act)),
                None => {}
            }
        }
        // MO-21, MO-22: the look's hit is reached: the hold begins and the hit's marks go on the ground, once.
        let reached = match (self.big.as_ref(), self.look.as_ref()) {
            (Some(b), Some(l)) => !b.armed && b.serial == l.serial && l.delay <= 0. && l.t >= l.hit_secs && !b.charging,
            _ => false,
        };
        if reached {
            let b = self.big.as_mut().expect("reached says there is one");
            b.armed = true;
            let (hold, mark, marks_side, step, kind, own) = (b.mv.as_ref().map_or(0, |m| m.hold), b.mv.as_ref().map(|m| m.mark.clone()), b.target, b.step, b.kind.clone(), b.mv.is_some());
            self.clock.arm(hold, 0.);
            let marks = firered_native_prototype::big_moments::hit_marks(step, &kind, mark.as_deref().filter(|_| own));
            if !self.faints_after_this_hit(marks_side) {
                self.leave_marks(marks, marks_side, kind);
            }
        }
        if self.look.is_none() {
            self.big = None;
        }
        if let Some((_, t)) = self.fall.as_mut() {
            *t += dt;
        }
        if let Some(m) = self.moment.as_mut() {
            m.t += dt;
            if m.t > m.secs {
                self.moment = None;
            }
        }
        self.update_shot();
        if self.current.is_none() {
            // Beats that take no time are applied as they come up; the first one that takes some is the current.
            loop {
                match self.queue.pop_front() {
                    Some(b) if b.instant() => self.apply(b),
                    next => {
                        if let Some(b) = &next {
                            self.tell(b);
                        }
                        self.current = next;
                        break;
                    }
                }
            }
            self.t = 0.;
            self.printed_at = None;
            if let Some(l) = self.current.as_ref().and_then(Self::text) {
                self.shown.push(l.to_owned());
                // The foe's row comes up with the first line.
                self.foe_row = true;
                self.line_cleared = false;
                self.prize_kept = false;
            }
            self.level_up_page = 0;
            match self.current.clone() {
                // The count starts from nothing: the line is made here, not left as the last battle's.
                Some(Beat::Prize { before, after, .. }) => {
                    self.line_cleared = false;
                    self.prize_line = format!("{before}0{after}");
                }
                Some(Beat::Flow(stage)) => {
                    self.flow = Some(stage);
                    self.line_cleared = true;
                    self.flow_done = false;
                }
                Some(Beat::CardsIn { .. }) => {
                    self.cards_at = None;
                    self.rows_held = false;
                }
                // A walking lead has no ball to open: its side's row fills from the walk's first frame.
                Some(Beat::WalkIn(side)) if side & 1 == 0 => self.own_row = Some((0., ROW_FILL_SECS)),
                // A trainer's send-out is a throw: its trainer's Throw clip plays once, from here.
                Some(Beat::LineOut(_, side)) => {
                    self.lit = 0;
                    for b in self.out_with(side) {
                        let person = self.person_of(*b);
                        self.throw_serial[person] = self.throw_serial[person].wrapping_add(1);
                    }
                    // The foe's trainer lets go of its pose to throw.
                    if side == 1 {
                        self.pose = false;
                    }
                }
                Some(Beat::Throw(_) | Beat::Dodge(_)) => {
                    // A catch's throw is RED's own Throw clip: the same path as a send-out's.
                    self.throw_serial[0] = self.throw_serial[0].wrapping_add(1);
                }
                // A switch takes every card until the new Pokemon stands; a wild battle's ROAR or WHIRLWIND sends nobody in, and
                // takes the recalled one's card alone (FireRed's DoSwitchOutAnimation hides that healthbox).
                Some(Beat::Recall(side, _)) => {
                    if self.queue.iter().any(|b| matches!(b, Beat::SendOut(..))) {
                        self.unsent = [true; 4];
                    } else {
                        self.unsent[side] = true;
                    }
                }
                Some(Beat::SendOut(b, ball)) => {
                    self.lit = 0;
                    let side = b.side;
                    let person = self.person_of(side);
                    self.held_gone[side] = false;
                    // No card while a ball is in the hand: the CardsIn beat that follows brings them back.
                    self.unsent = [true; 4];
                    self.throw_serial[person] = self.throw_serial[person].wrapping_add(1);
                    self.balls[side] = ball;
                    self.boxes[side] = Some(b);
                    self.gone[side] = false;
                    self.down[side] = false;
                    self.inside[side] = 1.;
                }
                _ => {}
            }
        }
        // The box's printer runs on the game's frames (`real`: the game speed, not the hold). A press while it prints only speeds it up
        // (text.c); a press passes a line only once it is printed.
        let printing_before = !self.printed();
        self.print(real, confirm || self.b_new, held || self.b_held);
        let confirm = confirm && !printing_before;
        // TextPrinterWaitWithDownArrow takes A or B newly pressed (JOY_NEW(A_BUTTON | B_BUTTON)): B (Backspace) answers a printed page too.
        let a_or_b = confirm || (self.b_new && !printing_before);
        let Some(beat) = self.current.clone() else {
            if let Some(v) = self.look_view.take() {
                self.view = v;
            }
            self.black = 0.;
            self.white = 0.;
            self.fx = None;
            return None;
        };
        self.fx = None;
        let speedup = 1.;
        let before = self.t;
        self.last_step = (dt, speedup);
        if !(self.hold_reveal && self.t == 0. && matches!(beat, Beat::Fx(Fx::Wipe | Fx::WhiteFade))) {
            self.t += dt * speedup;
        }
        let done = match &beat {
            Beat::Fx(fx) => {
                let k = (self.t / fx.secs()).min(1.);
                self.fx = Some((*fx, k));
                self.white = self.fx_params().map_or(0., |p| p.white);
                self.t >= fx.secs()
            }
            Beat::View(_) | Beat::MoveLook { .. } | Beat::Away { .. } | Beat::Moment(_) => true,
            Beat::Swap(a, b) => {
                let (a, b) = (*a, *b);
                let k = (self.t / SWAP_SECS).min(1.);
                let layout = super::battle_stage::Layout { double: true, pair: false, frame: super::battle_strip::current() };
                let way = layout.battler(b) - layout.battler(a);
                let ease = k * k * (3. - 2. * k);
                let bow = layout.frame.dir(Vec3::Z * (SWAP_BOW_M * (std::f32::consts::PI * k).sin()));
                self.slide[a] = way * ease + bow;
                self.slide[b] = -way * ease - bow;
                if k >= 1. {
                    // Each place now holds the other's Pokemon and what goes with it.
                    self.slide[a] = Vec3::ZERO;
                    self.slide[b] = Vec3::ZERO;
                    self.boxes.swap(a, b);
                    for place in [a, b] {
                        if let Some(m) = self.boxes[place].as_mut() {
                            m.side = place;
                        }
                    }
                    self.balls.swap(a, b);
                    self.inside.swap(a, b);
                    self.squeezed.swap(a, b);
                    self.lunge.swap(a, b);
                    self.walking.swap(a, b);
                    self.gone.swap(a, b);
                    self.down.swap(a, b);
                    self.unsent.swap(a, b);
                    self.held_gone.swap(a, b);
                    self.mon_pose.swap(a, b);
                    self.answer.swap(a, b);
                }
                k >= 1.
            }
            Beat::UntilHit => self.look.as_ref().is_none_or(|l| {
                let made = firered_native_prototype::made_move::plays(&l.move_id, l.charging);
                l.t >= made.map_or(l.hit_secs, |m| m.blink_secs(l.turn))
            }),
            Beat::UntilLookEnd => self.look.is_none(),
            // MG-10: the Mega Evolution scene is a look on the Pokemon (move_look.rs draws it from `move_looks::mega_scene`'s row, in
            // the kit's own parts); the model changes at the row's `hit`, inside the closed sphere of light, with the sphere's sounds
            // (the stones glow, it closes, it breaks) and the cry as it breaks. The scenes off: the model changes at once.
            Beat::Mega { side, key, shiny } => {
                use firered_native_prototype::move_looks;
                let wears = if *shiny { format!("{key}{}", firered_native_prototype::mega::SHINY) } else { key.clone() };
                match move_looks::mega_scene(key).filter(|_| self.scenes) {
                    None => {
                        self.wear(*side, wears);
                        true
                    }
                    Some(row) => {
                        if before <= 0. {
                            self.look_view = Some(self.view);
                            self.view = Some(View::Side(*side));
                            self.look_serial = self.look_serial.wrapping_add(1);
                            self.look_cues = MEGA_SOUNDS.len() + 1;
                            // MO-28: light on the ground and a ring of wind in the grass (FULL only).
                            if self.battle_scenes == firered_native_prototype::big_moments::Scenes::Full {
                                if let Some(m) = firered_native_prototype::big_moments::moment("mega") {
                                    self.leave_marks(m.marks.iter().map(|n| (n.clone(), 1.0)).collect(), *side, String::new());
                                }
                            }
                        }
                        let (length, swap) = (row.length_secs(), row.hit_secs());
                        for (part, hook) in MEGA_SOUNDS {
                            self.at(before, part * length, Ask::Hook(hook));
                        }
                        if before < swap && self.t >= swap {
                            self.wear(*side, wears);
                            // 0.3 s still as the sphere breaks (MO-22, MO-28).
                            if self.battle_scenes == firered_native_prototype::big_moments::Scenes::Full {
                                if let Some(m) = firered_native_prototype::big_moments::moment("mega") {
                                    self.clock.arm(m.hold, 0.);
                                }
                            }
                            self.sounds.push(Ask::Hook("ball.open"));
                            if let Some(b) = self.boxes[*side].as_ref() {
                                self.sounds.push(Ask::Cry { species: b.species.clone(), mode: CryMode::Normal, pan: side_pan(*side), of: Some(*side) });
                            }
                        }
                        let done = self.t >= length;
                        if !done {
                            self.look = Some(Look { serial: self.look_serial, side: *side, target: *side, move_id: format!("{}{key}", move_looks::MEGA_SCENE), at_self: true, charging: false, turn: 0, t: self.t, length, row_length: length, hit_secs: swap, delay: 0. });
                        }
                        done
                    }
                }
            }
            // SH-4: AnimTask_ShinySparkles' 60 frames (less the ball's opening), then the stars; SE_SHINY plays once with the second
            // line's first star, panned to the Pokemon's side (battle_anim_special.c 2128-2137). The battle waits for it all.
            Beat::Sparkle(mask) => {
                use firered_native_prototype::shiny;
                let wait = self.sparkle_wait.unwrap_or(SPARKLE_WAIT_SECS);
                let frame = (self.t - wait) * shiny::FPS;
                if before < wait && self.t >= wait {
                    let side = (0..4usize).find(|b| *mask & (1u8 << *b) != 0).unwrap_or(0);
                    self.sounds.push(Ask::HookAt("shiny", side_pan(side)));
                }
                let over = frame >= shiny::effect_frames();
                self.sparkle = if over { None } else { Some((*mask, frame)) };
                over
            }
            Beat::Line(_) | Beat::Message(..) | Beat::LineOut(..) => {
                // Cmd_printstring (battle_script_commands.c 2019-2028): the script goes on once the controller has seen the printer done
                // (CompleteOnInactiveTextPrinter, battle_controller_player.c 1016-1020), a frame after it is done: here, a step after the
                // one it was done in. A waitmessage after it (Beat::Message) counts its frames from there (Cmd_waitmessage 2041-2059). The
                // opening's lines also stay at least OPENING_LINE_SECS (design A5).
                // The frames of a waitmessage are the printer's (the game's real frames, `real`), not the beat clock's seconds: a hold (MO-22)
                // stands the beat clock still while the game's frames go on. `printed_at` is the cycles run since the step the printer was done in.
                match self.printed_at {
                    None if self.printed() => self.printed_at = Some(0),
                    Some(c) => self.printed_at = Some(c + firered_native_prototype::talk::cycles_of(real)),
                    None => {}
                }
                let wait = if let Beat::Message(_, s) = &beat { *s } else { 0. };
                let read = self.printed_at.is_some_and(|c| c > 0 && firered_native_prototype::talk::frames_in(c) as f32 >= wait) && (self.turns_begun || self.t >= OPENING_LINE_SECS);
                // The line a Pokemon comes out with stays until the throw is done and the Pokemon stands.
                let read = if let Beat::LineOut(_, side) = &beat { read && self.t >= self.send_out_secs(*side) } else { read };
                if let Beat::LineOut(_, side) = &beat {
                    for b in self.out_with(*side) {
                        self.send_out_sounds(*b, before, self.t);
                    }
                    self.come_out(self.out_with(*side), self.t);
                    if *side == 0 && self.own_row.is_none() {
                        let opens = self.opens_at(self.out_with(0)[0]);
                        if self.t >= opens - 1e-3 {
                            self.own_row = Some((0., self.send_out_secs(self.out_with(0)[0]) - opens));
                        }
                    }
                    if *side == 1 && self.staged {
                        self.view = Some(self.send_out_view(1, self.t));
                    }
                }
                // A press passes a text-only line (a comfort that changes no animation); a send-out's line carries its throw and
                // runs to its own time whatever is pressed (D-462).
                (confirm && !matches!(&beat, Beat::LineOut(..))) || read
            }
            // The prize counts up (a press does not skip it), then stays as a page when FireRed's text waits, else for its time.
            Beat::Prize { before, amount, after, waits } => {
                let shown = (f64::from(*amount) * f64::from(prize_count_share(self.t / PRIZE_COUNT_SECS))).round() as u32;
                self.prize_line = format!("{before}{}{after}", firered_native_prototype::money(shown).trim_start_matches(POKE_DOLLAR));
                let counted = self.t >= PRIZE_COUNT_SECS;
                if *waits {
                    // TextPrinterWaitWithDownArrow: the press that passes the page plays SE_SELECT (text.c 560-563).
                    if a_or_b && counted {
                        self.sounds.push(Ask::Hook("menu.confirm"));
                    }
                    a_or_b && counted
                } else {
                    counted && self.printed()
                }
            }
            // A page FireRed's text waits on: only a NEW press passes it, one page a press (FireRed's text printer waits for
            // JOY_NEW(A_BUTTON | B_BUTTON), text.c TextPrinterWaitWithDownArrow: a held button passes nothing).
            Beat::Page(..) => {
                // The press that passes a page plays SE_SELECT (text.c 560-563, 578-581).
                if a_or_b && self.printed() {
                    self.sounds.push(Ask::Hook("menu.confirm"));
                }
                a_or_b
            }
            // Cmd_drawlvlupbox states 6 and 8: a new press draws page 2, the next closes the window (SE_SELECT each).
            Beat::LevelUp { .. } => {
                if confirm {
                    self.sounds.push(Ask::Hook("menu.confirm"));
                }
                if confirm && self.level_up_page == 0 {
                    self.level_up_page = 1;
                    false
                } else {
                    confirm
                }
            }
            // A timed wait runs its own time: a beat that carries an animation or a pause is not passed by a press (D-462).
            Beat::Wait(secs) => self.t >= *secs,
            Beat::WalkIn(side) => {
                let k = (self.t / WALK_IN_SECS).min(1.);
                for b in self.out_with(*side).to_vec() {
                    self.inside[b] = 0.;
                    self.enter[b] = walk_in_off(self.double, *side, b, k);
                    self.walking[b] = k < 1.;
                }
                if *side == 0 && self.staged {
                    self.view = Some(View::Main);
                }
                if k >= 1. {
                    for b in self.out_with(*side).to_vec() {
                        if let Some(m) = self.boxes[b].as_ref() {
                            self.sounds.push(Ask::Cry { species: m.species.clone(), mode: send_out_cry(m.hp, m.max, m.status), pan: side_pan(b), of: Some(b) });
                        }
                    }
                }
                k >= 1.
            }
            Beat::CardsIn { wait, hold } => {
                if self.cards_at.is_none() && self.since_stood >= *wait as f32 / 60. - 1e-3 {
                    self.unsent = [false; 4];
                    self.cards_at = Some(self.t);
                }
                self.cards_at.is_some_and(|at| self.t - at >= *hold as f32 / 60. - 1e-3)
            }
            Beat::Choose => false,
            // The after-catch screens answer for themselves (after_catch.rs sets `flow_done`).
            Beat::Flow(stage) => {
                let done = std::mem::take(&mut self.flow_done);
                // The screen is answered: it is no longer open, or the next frame opens it again (a first catch's page counted twice).
                if done {
                    self.flow = None;
                }
                // FD-1 (CreateMonPicSprite after DexScreen_RegisterMonToPokedex): the battle comes back with the caught Pokemon standing where
                // the foe stood, the ball gone, until the nickname question.
                if done && *stage == FlowStage::Dex {
                    self.inside[1] = 0.;
                    self.ball = None;
                    self.ball_clip = None;
                    self.view = Some(View::Main);
                }
                done
            }
            Beat::Throw(item) => {
                // AnimTask_ThrowBallSpecial_PlaySfx: SE_BALL_THROW; SpriteCB_ThrowBall_ShrinkMon: SE_BALL_TRADE as the
                // Pokemon is pulled in; SpriteCB_ThrowBall_Bounce: SE_BALL_BOUNCE_1 as the ball first lands.
                // The ball is CLOSED in RED's hand until the Throw clip's release frame (`release[0]`), then flies.
                let lead = self.release[0];
                self.at(before, lead, Ask::Hook("ball.throw"));
                self.at(before, lead + THROW_SECS - ABSORB_SECS, Ask::Hook("ball.absorb"));
                self.at(before, lead + THROW_SECS, Ask::Hook("ball.bounce.1"));
                // pokeball.c SpriteCB_BallThrow_FallToGround 548-554: each landing of the ball's four bounces plays its own sound (the hooks ball.bounce.2 to .4).
                for (n, hook) in ["ball.bounce.2", "ball.bounce.3", "ball.bounce.4"].into_iter().enumerate() {
                    self.at(before, lead + THROW_SECS + BOUNCE_AFTER_SECS[n], Ask::Hook(hook));
                }
                self.ball_side = 1;
                self.ball_from = 0;
                self.ball_hand = Some(0);
                self.ball_item = *item;
                self.rocks = 0;
                self.throw_t[0] = (self.t < lead + THROW_SECS).then_some(self.t);
                let flown = self.t - lead;
                if flown < 0. {
                    self.ball = Some(Ball::Held);
                    self.ball_clip = None;
                    self.inside[1] = 0.;
                } else if flown < THROW_SECS {
                    let k = flown / THROW_SECS;
                    self.ball = Some(Ball::Flying(k));
                    // The lid opens on the Pokemon as the ball reaches it, and the Pokemon shrinks into the ball over
                    // the last third of the flight.
                    self.ball_clip = (flown > THROW_SECS - ABSORB_SECS).then(|| (BallClip::Absorb, flown - (THROW_SECS - ABSORB_SECS)));
                    self.inside[1] = ((k - 0.66) / 0.34).clamp(0., 1.);
                } else {
                    // The ball falls to the ground and settles (its own clip), seen from near it.
                    self.view = Some(View::Ball);
                    self.ball = Some(Ball::Resting(0.));
                    self.ball_clip = Some((BallClip::Fall, (flown - THROW_SECS).min(FALL_SECS)));
                    self.inside[1] = 1.;
                }
                self.t >= lead + THROW_SECS + FALL_SECS
            }
            Beat::Dodge(item) => {
                // The ball is thrown as a catch's is, but the GHOST is not pulled in: it winds back and lunges as the ball comes (the
                // ball's own sound at its release, SE_M_TAKE_DOWN at the lunge and again 48 frames on), and the ball drops at its feet.
                let lead = self.release[0];
                let arrive = lead + THROW_SECS;
                let lunge = arrive - DODGE_LUNGE_BEFORE;
                self.at(before, lead, Ask::Hook("ball.throw"));
                self.at(before, lunge, Ask::Hook("ghost.dodge"));
                self.at(before, lunge + 48. / 60., Ask::Hook("ghost.dodge"));
                self.ball_side = 1;
                self.ball_from = 0;
                self.ball_hand = Some(0);
                self.ball_item = *item;
                self.rocks = 0;
                self.throw_t[0] = (self.t < arrive).then_some(self.t);
                let flown = self.t - lead;
                if flown < 0. {
                    self.ball = Some(Ball::Held);
                    self.ball_clip = None;
                } else if flown < THROW_SECS {
                    self.ball = Some(Ball::Flying(flown / THROW_SECS));
                    self.ball_clip = None;
                } else {
                    // GhostBallDodge: it falls where it struck, and is gone.
                    self.ball = Some(Ball::Resting(0.));
                    self.ball_clip = Some((BallClip::Fall, (flown - THROW_SECS).min(FALL_SECS)));
                }
                self.lunge[1] = dodge_lunge(self.t - lunge);
                let done = self.t >= arrive + DODGE_DROP_SECS;
                if done {
                    self.ball = None;
                    self.ball_clip = None;
                    self.ball_hand = None;
                    self.lunge = [0.; 4];
                }
                done
            }
            Beat::Unveil => {
                // General_SilphScoped: SE_M_TELEPORT as it starts, SE_M_MINIMIZE 48 frames in; the transform pinches the GHOST away and
                // draws the Pokemon in its place, and the box takes the Pokemon's name (HandleSpeciesGfxDataChange).
                self.at(before, 0., Ask::Hook("ghost.teleport"));
                self.at(before, UNVEIL_PINCH_AT, Ask::Hook("ghost.minimize"));
                let (narrow, swapped) = unveil_squeeze(self.t);
                self.squeezed[1] = narrow;
                if swapped && !self.unveiled {
                    self.unveiled = true;
                    if let Some(real) = self.veil.take() {
                        self.boxes[1] = Some(real);
                    }
                }
                let done = self.t >= UNVEIL_SECS;
                if done {
                    self.squeezed = [0.; 4];
                }
                done
            }
            Beat::Rock => {
                // SpriteCB_ThrowBall_InitShake / DoShake: SE_BALL at each shake.
                self.at(before, 0., Ask::Hook("ball.rock"));
                // One shake of the ball: the first, second and third clips in turn (round again past three).
                let n = self.rocks % 3;
                self.view = Some(View::Ball);
                let secs = ROCK_SECS[usize::from(n)];
                let k = (self.t / secs).min(1.);
                // The drawn ball (no model): tip one way and back, then a short rest.
                let tilt = if k < 0.7 { (k / 0.7 * std::f32::consts::TAU).sin() * 0.4 } else { 0. };
                self.ball = Some(Ball::Resting(tilt));
                self.ball_clip = Some((BallClip::Rock(n), self.t.min(secs)));
                self.inside[1] = 1.;
                if self.t >= secs {
                    self.rocks = self.rocks.saturating_add(1);
                    true
                } else {
                    false
                }
            }
            Beat::BreakOut => {
                // The ball bursts open: LoadBallParticleGfx's SE_BALL_OPEN.
                self.at(before, 0., Ask::Hook("ball.open"));
                // The lid opens in the close shot, the Pokemon inside; then, in the wide view, it comes out over as long again.
                let out = self.t - OPEN_SECS;
                if out < 0. {
                    self.view = Some(View::Ball);
                    self.ball = Some(Ball::Opening(self.t / OPEN_SECS));
                    self.ball_clip = Some((BallClip::Open, self.t));
                    self.inside[1] = 1.;
                } else {
                    self.view = Some(View::Main);
                    self.ball = Some(Ball::Opening(1.));
                    self.ball_clip = Some((BallClip::Open, OPEN_SECS));
                    self.inside[1] = 1. - (out / OPEN_SECS).min(1.);
                }
                if out >= OPEN_SECS {
                    self.ball = None;
                    self.ball_clip = None;
                    self.inside[1] = 0.;
                    true
                } else {
                    false
                }
            }
            Beat::Click => {
                // SpriteCB_ThrowBall_DoClick: SE_BALL_CLICK as the ball's clip ends; then every song stops and the
                // catch's fanfare plays; the ball rests shut until FireRed's click is over (BL-3203).
                self.at(before, CLICK_AT_SECS, Ask::Hook("ball.click"));
                self.at(before, CATCH_FANFARE_SECS, Ask::Hook("catch.fanfare"));
                if self.songs_stopped {
                    self.fanfare_left -= dt / self.speed.max(1.);
                } else if self.t >= CATCH_FANFARE_SECS {
                    self.songs_stopped = true;
                    self.fanfare_left = CLICK_DONE_SECS - CATCH_FANFARE_SECS;
                    if std::mem::take(&mut self.low_hp) {
                        self.sounds.push(Ask::Stop("hp.low"));
                    }
                }
                self.view = Some(View::Ball);
                self.ball = Some(Ball::Resting(0.));
                self.ball_clip = Some((BallClip::Click, self.t.min(CLICK_SECS)));
                self.inside[1] = 1.;
                // A catch that holds ends with the success sparkle on the ball, as Let's Go's last click does: the shiny sparkle's own gold
                // stars (shiny.rs), from the click. Only this beat (a caught ball) plays it; a break-out never reaches it.
                let frame = (self.t - CLICK_AT_SECS) * firered_native_prototype::shiny::FPS;
                self.sparkle = (frame >= 0. && frame < firered_native_prototype::shiny::effect_frames()).then_some((1u8 << 1, frame));
                let done = self.t >= CLICK_DONE_SECS && self.fanfare_left <= 0.;
                if done {
                    self.sparkle = None;
                }
                done
            }
            // FireRed's hit waits its 32 blink frames and no more, whatever length the model's hurt clip is (the clip plays on).
            Beat::WaitAct if matches!(self.act, Some(Act::Hit { .. })) => {
                if self.t >= HIT_BLINK_SECS {
                    self.acting = false;
                    self.view = Some(View::Main);
                    true
                } else {
                    false
                }
            }
            Beat::WaitAct => {
                let stageless = self.taken != self.act_serial && self.t >= ACT_NO_STAGE_SECS;
                let finished = self.taken == self.act_serial && !self.acting;
                if finished || stageless || self.t >= ACT_MAX_SECS || !self.acting {
                    self.acting = false;
                    // The clip is over: the camera goes back to the main view (WS-4).
                    self.view = Some(View::Main);
                    true
                } else {
                    false
                }
            }
            // Task_PrepareToGiveExpWithExpBar: SE_EXP as the fill starts; Task_GiveExpWithExpBar: 13 frames, then the
            // bar at MoveBattleBar's pace; m4aSongNumStop(SE_EXP) as it ends. A level gained: the bar stays full through
            // Task_LaunchLvlUpAnim's Special_LevelUp (SE_EXP_MAX, the healthbox's flash: 16 frames) and is redrawn for the new
            // level where Task_UpdateLvlInHealthbox redraws the box (UpdateHealthboxAttribute HEALTHBOX_ALL), before
            // BattleScript_LevelUp's fanfare and line (battle_scripts_1.s 3113-3115).
            Beat::ExpFill { side, from, to, max, level_up, stats } => {
                self.at(before, 0., Ask::Hook("exp"));
                let now = (self.t * 60.) as u32;
                let value = show::exp_bar_value(*max, *from, *to, now.saturating_sub(13));
                self.exp_bar = Some((value, *max));
                self.exp_side = *side;
                let fill_end = 13 + (0..100_000).find(|f| show::exp_bar_value(*max, *from, *to, *f) == *to).unwrap_or(0);
                if now >= fill_end && ((before * 60.) as u32) < fill_end {
                    self.sounds.push(Ask::Stop("exp"));
                    if *level_up {
                        self.sounds.push(Ask::Hook("level.full"));
                        // (Let's Go's own level-up effect on the one that rose)
                        let side = *side;
                        self.engine_effect("ee002", side);
                    }
                }
                let ended = now >= fill_end + if *level_up { LEVEL_UP_FRAMES } else { 0 };
                if ended && *level_up {
                    self.exp_bar = Some((0, *max));
                    // The box takes the new level, maximum HP and current HP together as the full bar empties
                    // (BL-3232: it kept the old ones until the buttons came back).
                    if let Some(b) = self.boxes[*side].as_mut() {
                        b.level = b.level.saturating_add(1);
                        if let Some((hp, max_hp)) = stats {
                            b.hp = *hp;
                            b.max = *max_hp;
                        }
                    }
                }
                ended
            }
            Beat::Bar { side, from, to, max } => {
                if let Some(at) = self.hit_at.take() {
                    eprintln!("[hit] the bar starts {:.0} ms after the hit sound and the blink (FireRed: {} frames, {:.0} ms)", (self.wall - at) * 1000., HIT_BLINK_FRAMES, HIT_BLINK_SECS * 1000.);
                }
                // FireRed drains the bar after the whole animation, its blends undone (Move_BRICK_BREAK darkens the background and
                // brings it back inside the script): a look still blending the screen holds the bar, and the bar's frames count from then.
                let blending = self.look.as_ref().is_some_and(|l| {
                    let over = firered_native_prototype::move_tasks::blends_over_secs(&l.move_id, firered_native_prototype::move_tasks::turn_index(&l.move_id, l.turn));
                    l.t < over.min(l.length)
                });
                if blending {
                    self.t = 0.;
                    false
                } else {
                    let frames = (self.t * 60.) as u32;
                    let hp = show::bar_value(*max, *from, *to, frames);
                    if let Some(b) = self.boxes[*side].as_mut() {
                        b.hp = hp;
                        b.max = *max;
                    }
                    hp == *to
                }
            }
            // Let's Go's light where Setup made it: its own camera and no ball drawn, the Pokemon in its ball from the file's frame.
            Beat::Recall(side, ball) => match self.light_file("ee610") {
                None => {
                    self.at(before, 0., Ask::Hook("recall"));
                    self.recall(*side, *ball)
                }
                Some(made) => {
                    let side = *side;
                    self.at(before, 0., Ask::Hook("recall"));
                    if before <= 0. {
                        self.balls[side] = *ball;
                        (self.ball, self.ball_clip, self.ball_hand) = (None, None, None);
                        self.start_light("ee610", side);
                    }
                    let done = self.t >= made.secs(0);
                    self.inside[side] = if done || self.light_unseen("ee610") { 1. } else { 0. };
                    done
                }
            },
            // A wild Pokemon has no ball to go to: it is gone as its fall left it. No sound of the ball's own: FireRed plays none at a faint.
            Beat::FaintRecall(side) if self.wild && side & 1 == 1 => true,
            // The light began with the fall (`Act::Faint`): the Pokemon is gone when it is over.
            Beat::FaintRecall(side) if self.light_file("ee620").is_some() => {
                let playing = self.look.as_ref().is_some_and(|l| l.move_id == "ee620");
                if !playing || self.light_unseen("ee620") {
                    self.inside[*side] = 1.;
                }
                !playing
            }
            Beat::FaintRecall(side) => {
                let ball = self.balls[*side];
                self.recall(*side, ball)
            }
            Beat::SendOut(b, _) => {
                self.send_out_sounds(b.side, before, self.t);
                self.come_out(&[b.side], self.t);
                self.t >= self.send_out_secs(b.side)
            }
            Beat::Act(_) | Beat::Weather(_) | Beat::Hp { .. } | Beat::Icons(_) | Beat::Gone(_) | Beat::Engine(..) | Beat::Sound(..) | Beat::Cry(..) | Beat::WinMusic { .. } => true,
            Beat::Return => {
                // A battle that is over shows nobody away (a flee or a catch while a Pokemon was held gone).
                self.held_gone = [false; 4];
                if !self.fading_in {
                    self.black = (self.t / RETURN_FADE_SECS).min(1.);
                    if self.t >= RETURN_FADE_SECS {
                        // Black: the battle ends behind it, then the field fades in.
                        cue = Some(Cue::LeaveBattle);
                        self.fading_in = true;
                        self.t = 0.;
                    }
                    false
                } else {
                    self.black = 1. - (self.t / RETURN_FADE_SECS).min(1.);
                    self.t >= RETURN_FADE_SECS
                }
            }
        };
        // Whatever ends a look (its end, a cut by another beat) gives back the view the battle had before it.
        if self.look.is_none() {
            if let Some(v) = self.look_view.take() {
                // Only a view the attack or its hit set is given back; a later beat's own (the close shot) stays.
                if matches!(self.view, Some(View::Main | View::Side(_))) {
                    self.view = v;
                }
            }
        }
        // The close shot never has a Pokemon in front of it: while it is up, the foe's Pokemon is inside its ball.
        if self.view == Some(View::Ball) {
            self.inside[1] = 1.;
        }
        if done {
            if matches!(beat, Beat::LineOut(..) | Beat::WalkIn(_) | Beat::SendOut(..)) {
                self.since_stood = 0.;
            }
            match &beat {
                Beat::LineOut(_, side) => {
                    self.finish_send_out(self.out_with(*side));
                    self.queue_sparkle(self.out_with(*side));
                    if *side == 1 && self.staged {
                        self.view = Some(View::Main);
                    }
                }
                Beat::SendOut(b, _) => {
                    self.finish_send_out(&[b.side]);
                    self.queue_sparkle(&[b.side]);
                }
                // A lead that walks in (the follower, no ball) sparkles when it is shiny, as one sent out does.
                Beat::WalkIn(side) => self.queue_sparkle(self.out_with(*side)),
                // The catch is over (the ball clicked shut or broke open): the wide view again for the next line.
                Beat::Click | Beat::BreakOut => self.view = Some(View::Main),
                _ => {}
            }
            // HandleLowHpMusicChange (battle_gfx_sfx_util.c 810-830) for the player's Pokemon: after its bar
            // (CompleteOnHealthbarDone), as it comes out (Intro_WaitForShinyAnimAndHealthbox, SwitchIn_HandleSoundAndEnd)
            // and as it faints (PlayerHandleFaintAnimation); BattleStopLowHpSound as the battle ends.
            let checks = matches!(&beat, Beat::Bar { side: 0, .. } | Beat::LineOut(_, 0) | Beat::WalkIn(0) | Beat::WaitAct)
                || matches!(&beat, Beat::SendOut(b, _) if b.side == 0);
            if checks {
                let red = self.boxes[0].as_ref().is_some_and(|b| !self.gone[0] && bar_red(b.hp, b.max));
                if red && !self.low_hp {
                    self.sounds.push(Ask::Hook("hp.low"));
                } else if !red && self.low_hp {
                    self.sounds.push(Ask::Stop("hp.low"));
                }
                self.low_hp = red;
            }
            if matches!(beat, Beat::Return) && std::mem::take(&mut self.low_hp) {
                self.sounds.push(Ask::Stop("hp.low"));
            }
            if matches!(beat, Beat::Return) {
                self.fading_in = false;
                self.black = 0.;
            }
            // The prize line stays on the box after its beat (the box's printer is not started again on the line before it).
            if matches!(beat, Beat::Prize { .. }) {
                self.prize_kept = true;
            }
            self.over_field &= !matches!(beat, Beat::Fx(Fx::White));
            // A bar ends where it was going, whatever the frame count said.
            if let Beat::Bar { side, to, .. } = &beat {
                if let Some(b) = self.boxes[*side].as_mut() {
                    b.hp = *to;
                }
            }
            self.current = None;
            // What takes no time follows at once (so a Pokemon that a charge look took away is marked away as the look ends, not a frame later).
            while self.queue.front().is_some_and(|b| matches!(b, Beat::Away { .. })) {
                let next = self.queue.pop_front().unwrap_or(Beat::Choose);
                self.apply(next);
            }
        }
        cue
    }
    /// The player chose: leave `Choose` and play what it caused.
    /// A voice-over (the TEACHY TV's POKe DUDE) put up now: the buttons go, the pages play, the buttons come back.
    pub fn voice(&mut self, pages: Vec<Beat>) {
        let was = self.choosing();
        if was {
            self.current = None;
        }
        if was {
            self.queue.push_front(Beat::Choose);
        }
        for b in pages.into_iter().rev() {
            self.queue.push_front(b);
        }
    }
    pub fn chosen(&mut self, beats: Vec<Beat>) {
        if self.choosing() {
            self.current = None;
        }
        self.turns_begun = true;
        self.over_told |= beats.contains(&Beat::Return);
        // The engine has already given the experience; the bar shows what it was until the fill's own beat, after the
        // move, the faint and the line (BL-3272: FireRed's order is the attack, the faint, then the experience).
        if let Some(bar) = exp_bar_before(&beats) {
            self.exp_bar = Some(bar);
            self.exp_side = exp_side_of(&beats).unwrap_or(0);
        }
        self.queue.extend(beats);
    }
}

#[cfg(test)]
impl Director {
    /// The field's fade in after a battle, on or over (the field's own tests have no battle to play).
    pub(super) fn set_returning(&mut self, on: bool) {
        self.player.fading_in = on;
    }
}

/// The game's director: the player plus what it last saw of the battle.
#[derive(Resource, Default)]
pub(super) struct Director {
    pub player: Player,
    /// The battle being directed (a world battle) and how much of its event list has been played.
    pub(super) directing: bool,
    seen: usize,
    starts_seen: u32,
}

impl Director {
    /// A world battle's buttons are up (actions are taken only then).
    pub fn choosing(&self) -> bool {
        self.directing && self.player.choosing()
    }
    /// The buttons are up AND all the battle holds has been taken in to be played: only then may a turn chosen for the player
    /// (a recharge, a charge's second turn) be played. Asked in the frame of the player's own choice the buttons are still up, and a
    /// turn played there drops the lines of the one just chosen before they are ever shown.
    pub fn ready_for_a_turn(&self, battle: &firered_native_prototype::battle::Battle) -> bool {
        self.choosing() && battle.log_starts == self.starts_seen && battle.show_len() <= self.seen
    }
    /// A test's way to say the director has taken in what the battle holds.
    #[cfg(test)]
    pub fn took_in(&mut self, battle: &firered_native_prototype::battle::Battle) {
        self.seen = battle.show_len();
        self.starts_seen = battle.log_starts;
    }
    /// A test's way to put the buttons up without playing a battle.
    #[cfg(test)]
    pub fn buttons_up(&mut self) {
        self.directing = true;
        self.player.current = Some(Beat::Choose);
    }
    /// Whether the battle's opening has covered the screen (the white of the transition, or later): until then the field is what shows, with RED
    /// where he stands, and nothing of the battle is laid on the world. Always true for a battle whose opening is not over the field.
    pub fn covered(&self) -> bool {
        let is_early = |b: &Beat| matches!(b, Beat::Fx(Fx::Rings | Fx::Smear));
        !self.directing || !self.player.over_field || !self.player.current.iter().chain(self.player.queue.iter()).find(|b| !matches!(b, Beat::Sound(..))).is_some_and(is_early)
    }
    /// Directing a world battle (start, turns, ending).
    pub fn directing(&self) -> bool {
        self.directing
    }
    /// A world battle's start is playing (from its first beat to its buttons).
    pub fn opening(&self) -> bool {
        self.directing && self.player.in_opening()
    }
    /// A page of FireRed's text is up that waits for the player's button.
    pub fn waiting_for_button(&self) -> bool {
        self.directing && self.player.waiting_for_button()
    }
    /// The victory music has been reached in the battle's script (the win itself does not start it).
    pub fn win_music(&self) -> bool {
        self.player.win_music
    }
    /// The field is fading in after a battle: movement waits.
    pub fn returning(&self) -> bool {
        self.player.fading_in
    }
}

#[derive(Component)]
pub(super) struct Black;

pub(super) fn setup(mut c: Commands) {
    c.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(250),
        // Never takes a click meant for the battle buttons under it.
        bevy::ui::FocusPolicy::Pass,
        Black,
    ));
}

/// Whether battler `b`'s name card is out of sight this frame, its slide gone `share` of the way. The one place that says so (BUG-5e1a7b47: it was
/// said twice, and this one's answer, written every frame, undid the other's): no card before its Pokemon is out, none while a world battle's
/// opening has not begun (`integrated`: the frame the battle becomes active is one ahead of the director), none over a trainer's cut shots, and
/// none of the player's in a scripted battle (`lesson`), which has no Pokemon of the player's.
pub(super) fn card_away(director: &Director, integrated: bool, lesson: bool, b: usize, share: f32) -> bool {
    share >= 1.
        || (integrated && !director.directing())
        || director.player.view.is_some_and(|v| v.is_cut())
        || (lesson && b == 0)
        || director.player.unsent[b]
        || director.player.boxes_hidden[b]
}

/// Whether a world battle's directing (its opening over the field's picture) begins now: not while the field poison's pulse is asked for
/// or playing (BUG-e4ce410a). FireRed's Task_BattleStart waits for `!FldEffPoison_IsActive()` before the transition (battle_setup.c 192),
/// so a battle that starts on the step of a pulse opens when the pulse is over, the field's picture whole again.
pub(super) fn opening_may_begin(world: bool, directing: bool, pulse: bool) -> bool {
    world && !directing && !pulse
}

/// Runs after the battle screen's controls: starts directing a world battle, plays the beats, queues a
/// choice's events, and returns to the field.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut d: ResMut<Director>,
    mut screen: ResMut<battle_screen::Screen>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    mut session: ResMut<super::persistence::Session>,
    time: Res<Time>,
    (catalog, stages): (Res<super::models::Catalog>, Res<super::battle_stage::Stages>),
    follow: Res<super::follow_field::Follow>,
    sound: Option<ResMut<super::sound_device::SoundPlayer>>,
    mut black: Query<&mut BackgroundColor, With<Black>>,
    pulse: (Option<Res<super::mosaic::Mosaic>>, Option<Res<super::field_screen::Field>>),
) {
    let d = &mut *d;
    let world = screen.active && screen.integrated;
    let foe_party = pulse.1.as_ref().map_or(0, |f| f.foe_party_len());
    let pulse = match pulse {
        (Some(mosaic), Some(field)) => mosaic.active(&field),
        _ => false,
    };
    if opening_may_begin(world, d.directing, pulse) {
        d.directing = true;
        // What the rules said as the battle began (the abilities' acts) is played after the opening, not dropped.
        let early = screen.battle.show_events();
        d.seen = screen.battle.show_len();
        d.starts_seen = screen.battle.log_starts;
        let foe = screen.battle.mons[1].name.clone();
        // A double's "Go!" line names both (sText_GoTwoPkmn, battle_message.c 400: Go! {1} and, a line break, {2}!); the foe's line is the field's own.
        let own = if screen.battle.safari.is_some() { String::new() } else if screen.battle.double { format!("{} and\n{}", screen.battle.mons[0].name.to_uppercase(), screen.battle.mons[2].name.to_uppercase()) } else { screen.battle.mons[0].name.to_uppercase() };
        let opening = if screen.opening.is_empty() { opening_lines(None, &foe) } else { screen.opening.clone() };
        let player = session.state.player_name();
        let after: Vec<(String, bool)> = if screen.battle.first_battle {
            oak_first_battle_start(player)
        } else {
            Vec::new()
        };
        let trainer = trainer_opening(&opening);
        // The person who stands in a scripted battle: the row's first picture the models have, else the next (never RED).
        if let Some(scene) = screen.demo.as_mut() {
            scene.man = super::scripted_battle::stands(scene.row, &catalog);
        }
        let lesson = screen.demo.clone();
        let man = lesson.as_ref().and_then(|l| l.man);
        let on = trainers_on_stage(&p, &stages, &catalog, &screen, lesson.as_ref().map(|_| man));
        let opening_beats = if screen.film.is_some() { film_beats() } else if let Some(l) = &lesson { super::scripted_battle::beats(l.row, &foe) } else { with_start_events(with_party_tray(with_mugshot(start_beats_entering(&opening, &own, &after, on[0] && on[1], follow.entrance == Some(firered_native_prototype::follower::Entrance::WalksIn) && on[0]), screen.battle.foe_rank), session.state.party.len(), if trainer { foe_party } else { 0 }), &early, &foe) };
        let opening_beats = match screen.lesson.as_mut() {
            Some(l) => super::teachy_tv_battle::with_voice(&mut l.run, opening_beats),
            None => opening_beats,
        };
        d.player.begin(opening_beats);
        d.player.double = screen.battle.double;
        d.player.second_person = screen.second_person() && on[2];
        d.player.release = release_times(&catalog, &screen, on, man.or(Some(super::models::player_key(session.state.girl, |k| catalog.has(k)))));
        d.player.wild = !trainer;
        d.player.snap(&screen.battle);
        // Their Pokemon come out of their balls in the opening's lines; a wild one is on the stage from the start.
        let foes_in = if trainer { 1. } else { 0. };
        d.player.inside = [1., foes_in, 1., foes_in];
        d.player.await_walk_in();
        // The Safari Zone game has no Pokemon of the player's on the stage.
        if screen.battle.safari.is_some() {
            d.player.gone[0] = true;
        }
        // The intro film's two are both on the stage from the start, and nothing is chosen.
        if screen.film.is_some() {
            (d.player.inside, d.player.demo, d.player.wild) = ([0.; 4], true, true);
        }
        // The lesson has no Pokemon of the player's on the stage (the old man stands there) and takes no choice.
        if lesson.is_some() {
            d.player.demo = true;
            d.player.gone[0] = true;
        }
    } else if !screen.active && d.directing && !d.player.fading_in {
        // The battle ended some other way (a whiteout test, a reset): stop directing.
        d.directing = false;
        d.player = Player::default();
    }
    if d.directing || d.player.fading_in {
        // A choice made this frame: its events, then the buttons again or the ending.
        let changed = screen.active && d.player.choosing() && (screen.battle.log_starts != d.starts_seen || screen.battle.show_len() > d.seen);
        let added = if changed { new_since(&screen.battle.show_events(), screen.battle.log_starts, d.seen, d.starts_seen) } else { None };
        if let Some(new) = added {
            d.seen = screen.battle.show_len();
            d.starts_seen = screen.battle.log_starts;
            // A move waiting to be learned keeps the battle open for its question (BL-2967).
            let over = screen.battle.winner.is_some() && screen.learn.is_empty();
            // A caught Pokemon joins the team if there is room (the field adds it after the battle).
            let to_team = session.state.party.len() < 6;
            let foe = screen.battle.mons[1].name.clone();
            // A scripted battle's Pokemon is not kept (no givecaughtmon): the line saying where it went is never made.
            let kept = screen.demo.is_none() && screen.lesson.is_none();
            let mut beats = beats_of(&new, over, &foe, kept.then_some(to_team));
            // CT-4: where a caught Pokemon went, in FireRed's own words (Someone's PC or BILL'S, the box it was placed in, and the
            // box that was full), predicted on a copy of the save by the one rule the field then applies for real.
            if kept && !to_team && screen.battle.caught {
                beats = with_pc_pages(beats, pc_pages(&session.state, &session.data, &foe));
            }
            // CT-2, CT-3: after "Gotcha!", FireRed's order: a first catch's data line and Pokedex page, then the nickname question.
            if kept && screen.battle.caught {
                let first = cry_species(&session.data, &screen.battle.mons[1].species).is_ok_and(|id| !session.state.pokedex.caught(id));
                let ask = session.state.rules().nickname_after_catch();
                beats = gotcha_beats(beats, &foe, first, ask);
            }
            if let Some(l) = screen.lesson.as_mut() {
                beats = super::teachy_tv_battle::with_voice(&mut l.run, beats);
            }
            d.player.chosen(beats);
        } else if screen.active && d.player.choosing() {
            // Nothing new: the boxes show what the battle has (what the last turn left, or a level gained).
            d.player.snap(&screen.battle);
        }
        // (the intro film is at 1x whatever the save's speed: its songs do not follow it)
        d.player.speed = if screen.film.is_some() { 1. } else { f32::from(p.game_speed.max(1)) };
        d.player.battle_scenes = firered_native_prototype::big_moments::Scenes::from_index(session.state.rules().battle_scenes());
        d.player.battle_camera = session.state.rules().battle_camera() == 0;
        d.player.text_speed = Some(session.state.rules().text_speed());
        d.player.scenes = p.character_animation && super::battle_stage::enabled(&p, &stages);
        let lesson = screen.demo.as_ref().map(|l| l.man);
        let on = trainers_on_stage(&p, &stages, &catalog, &screen, lesson);
        d.player.release = release_times(&catalog, &screen, on, lesson.flatten().or(Some(super::models::player_key(session.state.girl, |k| catalog.has(k)))));
        if d.player.attack_release.is_empty() {
            d.player.attack_release = catalog.attack_releases();
            d.player.attack_marks = catalog.attack_marks();
        }
        d.player.second_person = screen.second_person() && on[2];
        let dt = time.delta_secs().min(0.1) * d.player.speed;
        // text.c JOY_NEW / JOY_HELD: a press while the line prints only speeds it up (Player::step); a pad's B is Space here (gamepad.rs).
        let confirm = !p.menu && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
        let held = !p.menu && (keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::Enter));
        d.player.b_new = !p.menu && keys.just_pressed(KeyCode::Backspace);
        d.player.b_held = !p.menu && keys.pressed(KeyCode::Backspace);
        if !p.menu {
            if let Some(Cue::LeaveBattle) = d.player.step(dt, confirm, held) {
                screen.active = false;
                d.directing = false;
                // Keys held through the battle do not carry over as a step on the field.
                keys.reset_all();
            }
        }
    }
    // The message box's printer, for the parts that must agree with it (a smoke's picture of the box): printing only while a battle is directed.
    firered_native_prototype::talk::set_battle_printing((d.directing || d.player.fading_in) && !d.player.printed());
    // MG-14: a form seen (the player's own Mega Evolution, or the foe's) is a look on its kind's POKéDEX page.
    if !d.player.looks_seen.is_empty() {
        for key in std::mem::take(&mut d.player.looks_seen) {
            session.state.pokedex.see_look(&key);
        }
    }
    // W-3: what the show asked for goes to the sound player, a cry by the kind's internal number.
    let asked = std::mem::take(&mut d.player.sounds);
    if let Some(mut sound) = sound {
        for ask in asked {
            if let Err(e) = play(&mut sound.sounds, &session.data, ask) {
                screen.error = e;
            }
        }
    }
    for mut bg in &mut black {
        bg.0 = Color::srgba(0., 0., 0., d.player.black);
    }
}

/// Where each side's throw lets the ball go: its trainer's own model's release time (RED's for the player's side, the person
/// the battle is with for the foe's); a model with no Throw clip, or none at all, takes RED's, and with none of that the
/// ball leaves at once.
/// A side whose trainer is not on the stage with a model (`on`) has no hand to wait for: its ball leaves at once.
pub(super) fn release_times(catalog: &super::models::Catalog, screen: &battle_screen::Screen, on: [bool; 3], own: Option<&str>) -> [f32; 3] {
    let red = catalog.throw_release(own.unwrap_or("red"));
    let foe = super::models::foe_trainer_key(catalog, &screen.foe_specs()).and_then(|k| catalog.throw_release(k));
    // A double's second foe person throws with its own model's release, else the first's.
    let second = super::models::foe_trainer_key(catalog, &screen.foe2_specs()).and_then(|k| catalog.throw_release(k));
    let foe_release = if on[1] { foe.or(red).unwrap_or(0.) } else { 0. };
    [if on[0] { red.unwrap_or(0.) } else { 0. }, foe_release, if on[2] { second.or(foe).or(red).unwrap_or(0.) } else { foe_release }]
}
/// Which trainers are drawn on the stage now: RED when his model is there, the foe's when the person (or the picture) of the
/// battle has a model, both only on the 3D stage; a double battle's second foe person when its model is there.
/// The lesson (`lesson`: Some, with the old man's model key if he has one) puts the old man where RED stands.
/// What the intro film's fight starts with, once, as its own cues have it (intro_film.rs): the cry, the swipe, the hit, the leap.
pub(super) fn film_beats() -> Vec<Beat> {
    use firered_native_prototype::intro_film as film;
    let from = |a: u32, b: u32| Beat::Wait((b - a) as f32 / 60.);
    let (start, cry, swipe, hit, leap) = (film::start_of(6), film::cue_frame(film::Cue::Cry), film::start_of(11) + 8, film::cue_frame(film::Cue::Recoil), film::cue_frame(film::Cue::Leap));
    let attack = |side, move_id: &str| (side, move_id.to_string());
    let (swiper, swiped) = attack(0, "MOVE_SLASH");
    let (leaper, leapt) = attack(1, "MOVE_HORN_ATTACK");
    vec![
        Beat::View(View::Main),
        from(start, cry),
        Beat::Cry(1, CryMode::Doubles),
        from(cry, swipe),
        Beat::MoveLook { side: swiper, target: 1, move_id: swiped, class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 },
        from(swipe, hit),
        Beat::Act(Act::Hit { side: 1 }),
        from(hit, leap),
        Beat::MoveLook { side: leaper, target: 0, move_id: leapt, class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 },
        // (the film ends the battle; this only keeps the queue from running out)
        Beat::Wait(600.),
    ]
}
/// Who stands behind the Pokemon: the player's side, the foe, the foe's second. Nobody in the intro film's fight.
pub(super) fn trainer_places(film: bool, stage: bool, own: bool, foe: bool, second: bool) -> [bool; 3] {
    if film { [false; 3] } else { [stage && own, foe, foe && second] }
}
fn trainers_on_stage(p: &Preferences, stages: &super::battle_stage::Stages, catalog: &super::models::Catalog, screen: &battle_screen::Screen, lesson: Option<Option<&str>>) -> [bool; 3] {
    let stage = super::battle_stage::enabled(p, stages);
    let own = match lesson {
        // FireRed draws the old man's back picture whatever the people's models setting says: so does this.
        Some(man) => man.is_some_and(|k| catalog.has(k)),
        None => p.red_model && catalog.has("red"),
    };
    let foe = stage && p.trainer_models && super::models::foe_trainer_key(catalog, &screen.foe_specs()).is_some();
    let second = foe && screen.second_person() && super::models::foe_trainer_key(catalog, &screen.foe2_specs()).is_some();
    trainer_places(screen.film.is_some(), stage, own, foe, second)
}

/// The kind's internal number for a cry: SPECIES_ and its key in upper case; an Err names a key that finds none.
pub(super) fn cry_species(data: &firered_native_prototype::core::Data, species: &str) -> Result<u16, String> {
    // An Alolan form's key ("Rattata_Alola", FV-1) has no number of its own: it cries as its kind.
    let kind = species.strip_suffix("_Alola").unwrap_or(species);
    data.ids.get(&format!("SPECIES_{}", kind.to_ascii_uppercase())).copied().ok_or_else(|| format!("No cry: the kind {species} has no SPECIES_ number"))
}

/// One ask to the sound player: a hook by sound_hooks.rs's table, a cry by the kind's SPECIES_ number (a kind with
/// none is an Err, never silence).
pub(super) fn play(sounds: &mut firered_native_prototype::sound::Sounds, data: &firered_native_prototype::core::Data, ask: Ask) -> Result<(), String> {
    match ask {
        Ask::Hook(hook) => sounds.hook(hook),
        Ask::HookAt(hook, pan) => sounds.hook_at(hook, pan),
        Ask::Effect(name) => sounds.effect(&name),
        Ask::Stop(hook) => {
            if let Some(firered_native_prototype::sound_hooks::Sound::Effect(name)) = firered_native_prototype::sound_hooks::lookup(hook) {
                sounds.stop_effect(name);
            }
        }
        Ask::Cry { species, mode, pan, of } => {
            sounds.cry(cry_species(data, &species)?, mode, pan);
            sounds.crier(of);
        }
        Ask::EffectAt(number, pan) => sounds.effect_number_at(number, pan),
        Ask::PanOf(number, pan) => sounds.set_effect_pan(number, pan),
        Ask::Wave(path) => {
            eprintln!("[move-sound] playing {}", path.rsplit(['/', '\\']).next().unwrap_or(&path));
            sounds.wave(&path)
        }
        Ask::WaveAt(path, pan) => {
            eprintln!("[move-sound] playing {} at pan {pan}", path.rsplit(['/', '\\']).next().unwrap_or(&path));
            sounds.wave_panned(&path, pan)
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "landing_tests.rs"]
mod landing_tests;

#[cfg(test)]
pub(crate) mod tests {
    /// Design 12-28 test 11: the faint's own view runs to its last spark (ee620: unseen at frame 89, its sparks to 150); from
    /// the next frame, at most a sixtieth of a second on, there is no such view and home shows whoever stands.
    #[test]
    fn a_view_of_one_who_fell_ends_with_it() {
        let at = |frame: f32| super::light_frame(frame / 60., 60., 151);
        assert!(at(89.).is_some() && at(149.5).is_some(), "unseen at 89: its sparks still fly to 150");
        assert_eq!(at(151.5), None, "home from frame 151");
        assert_eq!(at(600.), None, "a line that stands longer is not read over bare ground");
    }

    use super::*;

    /// BUG-5e1a7ba7: a weather's sequence lasts its made file, so the light comes back over the frames the file gives.
    #[test]
    fn a_weathers_look_lasts_its_made_file() {
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"game":"bdsp","rate":30,"end":80,"steps":[]},"files":{}}"#).expect("reads");
        let ours = (0.4, 0.4, 0.2);
        let (length, row, hit) = weather_lengths("B_ANIM_RAIN_CONTINUES", Some(&made), 0, ours);
        assert!((length - 80. / 30.).abs() < 1e-4 && row == length && hit <= length, "{length} {row} {hit}");
        assert_eq!(weather_lengths("B_ANIM_RAIN_CONTINUES", None, 0, ours), ours);
        assert_eq!(weather_lengths("B_ANIM_STATUS_BRN", Some(&made), 0, ours), ours);
    }

    #[test]
    fn the_leap_wears_horn_attack_s_own_look() {
        assert!(film_beats().iter().any(|b| matches!(b, Beat::MoveLook { side: 1, target: 0, move_id, .. } if move_id == "MOVE_HORN_ATTACK")));
    }

    #[test]
    fn a_film_s_battle_has_nobody_behind_the_two_and_no_box() {
        assert_eq!(trainer_places(true, true, true, true, true), [false; 3]);
        assert_eq!(trainer_places(false, true, true, true, false), [true, true, false]);
        let beats = film_beats();
        assert!(!beats.iter().any(|b| matches!(b, Beat::Line(_) | Beat::Message(..) | Beat::Page(..) | Beat::LineOut(..) | Beat::Choose | Beat::Return)), "{beats:?}");
        assert!(beats.iter().any(|b| matches!(b, Beat::Cry(1, _))) && beats.iter().any(|b| matches!(b, Beat::MoveLook { side: 0, .. })) && beats.iter().any(|b| matches!(b, Beat::Act(Act::Hit { side: 1 }))));
    }

    /// The wipe and the white's fade reveal the arena: neither begins while its files are not in.
    #[test]
    fn a_reveal_waits_for_the_arena() {
        for fx in [Fx::Wipe, Fx::WhiteFade] {
            let mut p = Player::default();
            p.begin(vec![Beat::Fx(fx)]);
            p.hold_reveal = true;
            for _ in 0..600 {
                p.step(1. / 60., false, false);
            }
            assert_eq!(p.fx, Some((fx, 0.)), "it stands on its covered frame");
            assert_eq!(p.white, 1.);
            p.hold_reveal = false;
            for _ in 0..600 {
                p.step(1. / 60., false, false);
            }
            assert_eq!(p.fx, None);
        }
    }

    /// WS-7: a fill asks SE_EXP as it starts and stops it as it ends; a level gained ends at the full bar with
    /// SE_EXP_MAX; the bar the box shows ends where the fill goes.
    #[test]
    fn the_experience_bar_fills_with_firered_s_sounds() {
        let fill = |level_up| ShowEvent::ExpBar { side: 0, from: 10, to: if level_up { 100 } else { 40 }, max: 100, level_up, stats: None };
        let mut p = Player::default();
        p.queue.extend(turn_beats(&[fill(false)], false, "PIDGEY", true));
        let mut asked = Vec::new();
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds));
        }
        assert_eq!(asked, [Ask::Hook("exp"), Ask::Stop("exp")]);
        assert_eq!(p.exp_bar, Some((40, 100)));
        let mut p = Player::default();
        p.queue.extend(turn_beats(&[fill(true)], false, "PIDGEY", true));
        let mut asked = Vec::new();
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds));
        }
        assert_eq!(asked, [Ask::Hook("exp"), Ask::Stop("exp"), Ask::Hook("level.full")]);
        assert_eq!(p.exp_bar, Some((0, 100)), "the next level's bar starts empty");
        assert!(firered_native_prototype::sound_hooks::lookup("level.full").is_some());
    }

    /// AUDIO-CENSUS must-fix 3 in battle (text.c 560-581): the press that passes a page plays SE_SELECT, once; a press while the page still
    /// prints (it only speeds it up) and a held button play none.
    #[test]
    fn the_press_that_passes_a_page_plays_the_select_sound_once() {
        let mut p = Player::default();
        p.text_speed = Some(1);
        p.begin(vec![Beat::Page("PIKACHU used GROWL!".into(), true), Beat::Page("The foe's ATTACK fell!".into(), false)]);
        let select = |p: &mut Player| std::mem::take(&mut p.sounds).into_iter().filter(|a| *a == Ask::Hook("menu.confirm")).count();
        p.step(1. / 60., true, false);
        assert_eq!(select(&mut p), 0, "a press while the page prints only speeds it up");
        for _ in 0..600 {
            if p.printed() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        assert!(p.printed());
        for _ in 0..30 {
            p.step(1. / 60., false, true);
        }
        assert_eq!(select(&mut p), 0, "a held button passes nothing and plays nothing");
        p.step(1. / 60., true, false);
        assert_eq!(select(&mut p), 1, "the press that passes the page");
    }

    /// Cmd_drawlvlupbox: a level gained puts the window up with the gains, each new press turns it to the new stats and then closes it,
    /// and the turn goes on only after the second press (a held button passes none).
    #[test]
    fn a_level_up_slides_its_box_in_with_its_sound() {
        let ev = ShowEvent::LevelUpStats { side: 0, before: [20, 11, 10, 9, 12, 8], after: [22, 12, 10, 11, 13, 9] };
        let beats = turn_beats(&[ev], false, "PIDGEY", true);
        let at = beats.iter().position(|b| matches!(b, Beat::Sound(Ask::Hook("level.box"), _))).expect("Cmd_drawlvlupbox: SE_RS_SHOP");
        assert!(matches!(beats.get(at + 1), Some(Beat::LevelUp { .. })), "as the box comes");
    }

    #[test]
    fn the_level_up_window_takes_two_presses() {
        let ev = ShowEvent::LevelUpStats { side: 0, before: [20, 11, 10, 9, 12, 8], after: [22, 12, 10, 11, 13, 9] };
        let mut p = Player::default();
        p.begin(turn_beats(&[ev], false, "PIDGEY", true));
        for _ in 0..600 {
            if p.level_up_rows().is_some() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        assert!(p.waiting_for_button());
        let rows = p.level_up_rows().unwrap();
        assert_eq!(rows[0], ("MAX. HP", "+ 2".to_string()));
        assert_eq!(rows[5], ("SPEED", "+ 2".to_string()), "Speed is last, as the window lists it");
        p.step(1. / 60., true, false);
        assert_eq!(p.level_up_rows().unwrap()[0], ("MAX. HP", "22".to_string()), "the second page: the new numbers");
        for _ in 0..30 {
            p.step(1. / 60., false, true);
        }
        assert!(p.level_up_rows().is_some(), "held, not pressed: it stays");
        p.step(1. / 60., true, false);
        assert!(p.level_up_rows().is_none(), "the second press closes it");
    }

    /// BL-3272: the experience was given by the engine before the move was shown, but the bar stands where it was while the
    /// move, the faint and the lines play, and fills only at its own beat.
    #[test]
    fn the_experience_bar_waits_for_the_move_and_the_faint() {
        let mut p = Player::default();
        let events = [
            ShowEvent::Line { text: "Wild PIDGEY
fainted!".into(), id: None },
            ShowEvent::ExpBar { side: 0, from: 10, to: 40, max: 100, level_up: false, stats: None },
        ];
        let mut beats = vec![Beat::Wait(1.0)];
        beats.extend(turn_beats(&events, false, "PIDGEY", true));
        p.chosen(beats);
        assert_eq!(p.exp_bar, Some((10, 100)), "before the turn plays: the bar as it was, not the experience already given");
        for _ in 0..30 {
            p.step(1. / 60., false, false);
            assert_eq!(p.exp_bar, Some((10, 100)), "while the first beats play the bar stays");
        }
        for _ in 0..900 {
            p.step(1. / 60., true, false);
        }
        assert_eq!(p.exp_bar, Some((40, 100)), "the fill, once its beat has come");
    }

    /// W-3: the sounds a turn's events ask for, in order: the beats played to the end at 60 frames a second (a stage
    /// that never answers, so each act ends short), with what each side's box shows.
    fn sounds_of(events: Vec<ShowEvent>, boxes: [Option<BoxMon>; 2]) -> Vec<Ask> {
        let mut p = Player::default();
        p.boxes = four(boxes);
        p.queue.extend(turn_beats(&events, false, "PIDGEY", true));
        let mut asked = Vec::new();
        for _ in 0..2400 {
            p.step(1. / 60., p.waiting_for_button(), false);
            asked.extend(std::mem::take(&mut p.sounds));
        }
        assert!(p.choosing(), "the turn played to its end");
        // the helper presses every button the player would: the pages it passes play SE_SELECT (their own test), not what these tests are about
        asked.retain(|a| *a != Ask::Hook("menu.confirm"));
        asked
    }
    /// The sounds an opening asks for, played to its buttons.
    fn opening_sounds(beats: Vec<Beat>, boxes: [Option<BoxMon>; 2]) -> Vec<Ask> {
        let mut p = Player::default();
        p.queue.extend(beats);
        p.boxes = four(boxes);
        let mut asked = Vec::new();
        for _ in 0..2400 {
            p.step(1. / 60., p.waiting_for_button(), false);
            asked.extend(std::mem::take(&mut p.sounds));
        }
        assert!(p.choosing());
        // the helper presses every button the player would: the pages it passes play SE_SELECT (their own test), not what these tests are about
        asked.retain(|a| *a != Ask::Hook("menu.confirm"));
        asked
    }

    /// SH-7 (SH-1, SH-4): a wild Pokemon made as the game makes one (core's `Pokemon::create` with the player as OT), its personality
    /// passing FireRed's shiny test, goes into a battle (`Battle::wild`) and the director's boxes (`snap`): its model is the shiny one, the
    /// opening plays FireRed's sparkle (60 frames from the sprite, less the ball's 21, then the 38 frames of stars) with SE_SHINY once at
    /// the foe's pan, and "A wild ... appeared!" waits for it. The same Pokemon with any other personality plays no sparkle.
    #[test]
    fn a_shiny_wild_pokemon_sparkles_as_it_appears_and_the_battle_waits() {
        use firered_native_prototype::{battle::{Battle, Mon}, core, shiny};
        let (core_data, bd) = (core::Data::source(), firered_native_prototype::battle::Data::source());
        let trainer = 0x1234_5678u32;
        let personality_of = |value: u32| ((trainer >> 16) ^ (trainer & 0xFFFF) ^ value) << 16;
        let play = |personality: u32| {
            let mut rng = core::Rng { state: 3, calls: 0 };
            let make = |species: u16, personality: Option<u32>, rng: &mut core::Rng| core::Pokemon::create(&core_data, rng, species, 5, 32, personality, core::OtId::Player, trainer).unwrap();
            let foe = Mon::from_pokemon(&bd, &core_data, &make(16, Some(personality), &mut rng)).unwrap();
            let own = Mon::from_pokemon(&bd, &core_data, &make(1, Some(personality_of(0x4000)), &mut rng)).unwrap();
            let battle = Battle::wild(&bd, own, foe, 255, 1);
            let mut p = Player::default();
            p.snap_with(&battle, false);
            let key = p.boxes[1].as_ref().map(BoxMon::model_key);
            p.queue.extend(start_beats_from(&opening_lines(None, &battle.mons[1].name), "BULBASAUR", &[]));
            let (mut frames, mut asked, mut lines_during) = (0, Vec::new(), 0);
            for _ in 0..3000 {
                p.step(1. / 60., p.waiting_for_button(), false);
                if p.sparkle.is_some() {
                    frames += 1;
                    lines_during += p.shown.len();
                }
                asked.extend(std::mem::take(&mut p.sounds));
                if p.choosing() {
                    break;
                }
            }
            assert!(p.choosing(), "the opening played to its end");
            (key, frames, lines_during, asked.iter().filter(|a| matches!(a, Ask::HookAt("shiny", _))).count(), asked.contains(&Ask::HookAt("shiny", 25)))
        };
        let (key, frames, lines_during, sounds, at_foe) = play(personality_of(5));
        assert_eq!(key.as_deref(), Some("pidgey_shiny"));
        let want = shiny::WAIT_FRAMES - OPEN_SECS * shiny::FPS + shiny::effect_frames();
        assert!((frames as f32 - want).abs() <= 1., "{frames} frames of sparkle, FireRed's are {want}");
        assert_eq!((lines_during, sounds, at_foe), (0, 1, true), "no line is shown while it plays; SE_SHINY once, at the foe's pan");
        let (key, frames, _, sounds, _) = play(personality_of(0x8000));
        assert_eq!((key.as_deref(), frames, sounds), (Some("pidgey"), 0, 0), "a Pokemon that is not shiny plays no sparkle");
    }

    /// (a) A wild Pokemon cries NORMAL as it slides into place, before "Wild X appeared!" (SpriteCB_MoveWildMonToRight);
    /// then the player's Pokemon is sent out. A trainer's opening has no such cry: its Pokemon comes out of its ball with
    /// the send-out's sounds, then the player's.
    #[test]
    fn an_elite_four_member_and_the_champion_are_drawn_in_by_the_mugshot_s_sound_and_no_other_trainer() {
        // battle_transition.c Mugshot_StartOpponentSlide: PlaySE(SE_MUGSHOT); battle_setup.c: only the Elite Four's and the Champion's transitions are mugshots.
        use firered_native_prototype::core::FoeRank;
        let lines = opening_lines(Some("LORELEI"), "DEWGONG");
        let sound = |rank| with_mugshot(start_beats_staged(&lines, "BULBASAUR", &[], true), rank).iter().filter(|b| **b == Beat::Sound(Ask::Hook("mugshot"), 0.)).count();
        for rank in [FoeRank::EliteFour, FoeRank::Champion] {
            assert_eq!(sound(rank), 1, "{rank:?}");
        }
        for rank in [FoeRank::Ordinary, FoeRank::Leader] {
            assert_eq!(sound(rank), 0, "{rank:?}");
        }
        let beats = with_mugshot(start_beats_staged(&lines, "BULBASAUR", &[], true), FoeRank::EliteFour);
        let at = |b: &Beat| beats.iter().position(|x| x == b).unwrap();
        assert!(at(&Beat::Sound(Ask::Hook("mugshot"), 0.)) + 1 == at(&Beat::Fx(Fx::Wipe)), "as the opponent's picture starts to slide in");
        assert_eq!(firered_native_prototype::sound_hooks::lookup("mugshot"), Some(firered_native_prototype::sound_hooks::Sound::Effect("SE_MUGSHOT")));
    }

    #[test]
    fn the_party_balls_tray_sounds_as_firered_s_does() {
        // battle_interface.c: SE_BALL_TRAY_ENTER as the tray starts, then each ball as it arrives: SE_BALL_TRAY_BALL, SE_BALL_TRAY_EXIT for an empty slot.
        let hooks = |beats: &[Beat]| beats.iter().filter_map(|b| if let Beat::Sound(Ask::Hook(h) | Ask::HookAt(h, _), _) = b { Some(*h) } else { None }).collect::<Vec<_>>();
        let tray = with_party_tray(start_beats_staged(&opening_lines(Some("BROCK"), "ONIX"), "BULBASAUR", &[], true), 2, 3);
        assert_eq!(hooks(&tray).iter().filter(|h| **h == "tray.enter").count(), 1);
        assert_eq!(hooks(&tray).iter().filter(|h| **h == "tray.ball").count(), 5, "a ball for each Pokemon of both parties");
        assert_eq!(hooks(&tray).iter().filter(|h| **h == "tray.empty").count(), 7, "an empty ball for each empty slot: 4 and 3");
        assert!(tray_ball_frames(0, false) < tray_ball_frames(5, false), "the balls come one after the other");
        assert_eq!(tray_ball_frames(0, false), 10 + 9, "the first ball waits 10 frames and comes in 9");
        let wild = with_party_tray(start_beats("PIDGEY", "BULBASAUR"), 2, 0);
        assert!(hooks(&wild).iter().all(|h| !h.starts_with("tray")), "a wild battle has no tray");
        for hook in ["tray.enter", "tray.ball", "tray.empty"] {
            assert!(firered_native_prototype::sound_hooks::lookup(hook).is_some(), "{hook}");
        }
    }

    #[test]
    fn the_opening_cries_as_firered_s_does() {
        let boxes = [mon(0, "Bulbasaur", 20, 20, 0), mon(1, "Pidgey", 15, 15, 0)];
        let cry = |species: &str, pan| Ask::Cry { species: species.into(), mode: CryMode::Normal, pan, of: Some(usize::from(pan > 0)) };
        let wild = opening_sounds(start_beats("PIDGEY", "BULBASAUR"), boxes.clone());
        assert_eq!(wild, [cry("Pidgey", 25), Ask::Hook("ball.open"), cry("Bulbasaur", -25)]);
        let trainer = opening_sounds(start_beats_from(&opening_lines(Some("BROCK"), "PIDGEY"), "BULBASAUR", &[]), boxes);
        assert_eq!(
            trainer,
            [Ask::Hook("ball.open"), cry("Pidgey", 25), Ask::Hook("ball.open"), cry("Bulbasaur", -25)]
        );
    }

    /// WS-14 (BL-3151's sibling, 0.10.1): the timeline the game itself produces for a send-out, and nothing made by hand: the
    /// beats (`start_beats_from` for the opening, `turn_beats` over the events `Battle::send_in_saying` leaves), stepped
    /// through the director at 60 frames a second, each sound asked recorded as the smoke records it (the requests the
    /// sound player takes, before the frame's lines), each line as the director shows it.
    fn game_timeline(beats: Vec<Beat>, boxes: [Option<BoxMon>; 2]) -> Vec<crate::sound_proof::Moment> {
        use crate::sound_proof::Moment;
        let data = firered_native_prototype::core::Data::source();
        let mut p = Player::default();
        p.boxes = four(boxes);
        p.queue.extend(beats);
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        let (mut timeline, mut seen) = (Vec::new(), 0);
        for frame in 1..=3000u32 {
            p.step(1. / 60., p.waiting_for_button(), false);
            for ask in std::mem::take(&mut p.sounds) {
                play(&mut sounds, &data, ask).unwrap();
            }
            for r in sounds.take_requests() {
                timeline.push(Moment::Sound(frame, r));
            }
            for l in &p.shown[seen.min(p.shown.len())..] {
                timeline.push(Moment::Line(frame, l.clone()));
            }
            seen = p.shown.len();
            if p.choosing() {
                break;
            }
        }
        assert!(p.choosing(), "the beats played to their end");
        timeline
    }
    fn proof_of(timeline: &[crate::sound_proof::Moment]) -> crate::sound_proof::Proof {
        let data = firered_native_prototype::core::Data::source();
        crate::sound_proof::check(timeline, |name| cry_species(&data, name).ok())
    }
    fn is_throw(m: &crate::sound_proof::Moment) -> bool {
        matches!(m, crate::sound_proof::Moment::Sound(_, r) if *r == firered_native_prototype::sound::Request::Effect(firered_native_prototype::sound::song_number("SE_BALL_THROW").unwrap()))
    }
    /// What a Pokemon sent in by the game's own `send_in_saying` leaves for the director: its events as beats.
    fn sent_in_beats(side: usize, species: &str, line: &str) -> Vec<Beat> {
        let d = firered_native_prototype::battle::Data::source();
        let mut b = firered_native_prototype::battle::Battle::new(&d, 1);
        b.log.clear();
        b.events.clear();
        b.events_synced = 0;
        let index = d.species.iter().position(|s| s.name == species).unwrap();
        let mon = firered_native_prototype::battle::Mon::create_at_level(&d, index, 5, [31; 6], [0; 6], 0).unwrap();
        b.send_in_saying(&d, side, mon, line.into(), "STRINGID_SWITCHINMON").unwrap();
        turn_beats(&b.show_events(), false, "RATTATA", true)
    }

    /// The owner's find (0.17.2 on): a battle message of two lines showed only its first ("PIDGEOTTO grew to" without "LV. 32!", "Foe GOLDEEN"
    /// without its move, "gained" without the points). Through the director as the game drives it: the line the box holds while a two-line
    /// message is up is the whole message, with its second line, until the next message comes; and no string of the game's table that
    /// breaks lines has more than the box's two (a third would lose its first).
    #[test]
    fn a_two_line_message_is_in_the_box_whole_and_no_string_has_more_than_two_lines() {
        let events = [
            ShowEvent::Line { text: "PIDGEY gained\n12 EXP. Points!".into(), id: Some("STRINGID_PKMNGAINEDEXP".into()) },
            ShowEvent::Line { text: "PIDGEOTTO grew to\nLV. 32!".into(), id: Some("STRINGID_PKMNGREWTOLV".into()) },
            ShowEvent::Line { text: "Foe GOLDEEN\nused SPLASH!".into(), id: Some("STRINGID_USEDMOVE".into()) },
            ShowEvent::Line { text: "FISHERMAN DALE is about to use GOLDEEN.\nWill RED change POKéMON?".into(), id: None },
        ];
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        while !p.choosing() {
            p.step(1. / 60., true, false);
        }
        p.chosen(turn_beats(&events, false, "GOLDEEN", true));
        let mut whole = Vec::new();
        for _ in 0..4000 {
            p.step(1. / 60., true, false);
            let shown = p.box_line();
            if shown.contains('\n') && whole.last() != Some(&shown) {
                whole.push(shown);
            }
            if p.choosing() {
                break;
            }
        }
        assert_eq!(whole.len(), 4, "every two-line message was the box's line, whole: {whole:?}");
        assert!(whole.iter().all(|l| l.lines().count() == 2 && l.lines().all(|x| !x.is_empty())), "{whole:?}");
        // The table: no message breaks into more lines than the box has.
        let strings = &firered_native_prototype::engine::active().expect("battle data").strings;
        // The table keeps FireRed's own breaks ("\\n" a line, "\\p" a page; a scrolled line "\\l" shows two at a time and is not counted) as written, and may hold real newlines.
        let lines_of = |t: &str| t.split("\\p").map(|page| 1 + page.matches("\\n").count() + page.trim_end().matches('\n').count()).max().unwrap_or(1);
        let mut broken: Vec<(&String, usize)> = strings.iter().map(|(id, t)| (id, lines_of(t))).filter(|(_, n)| *n > 2).collect();
        broken.sort();
        let breaks = strings.values().filter(|t| lines_of(t) > 1).count();
        println!("{breaks} strings break a line; over two lines: {broken:?}");
        assert!(breaks > 50, "the census saw the table");
        assert!(broken.is_empty(), "strings of more than two lines lose their first: {broken:?}");
    }

    /// Every ability that acts as a Pokemon comes in (at the battle's start, where the rules run it before the director, and on a switch-in
    /// mid-battle) has its events turned into beats by the ONE rule: the animation and sound first where it moves a stat, then its line. The
    /// table is the engine's own list of such abilities (announce_abilities, on_switch_in) with what stops INTIMIDATE (CLEAR BODY, HYPER
    /// CUTTER, WHITE SMOKE: a line, no arrows). PRESSURE has no switch-in line in FireRed's Generation 3 (battle_util.c); FOREWARN, DOWNLOAD
    /// and ANTICIPATION are not in this game's data.
    #[test]
    fn every_switch_in_ability_plays_its_events_at_the_start_and_on_coming_in() {
        use firered_native_prototype::battle::{Battle, Data, Mon};
        let d = Data::source();
        let ability = |name: &str| firered_native_prototype::engine::active().expect("battle data").abilities.iter().position(|a| a.trim_start_matches("ABILITY_").replace('_', " ") == name).unwrap_or_else(|| panic!("{name} is not in the data")) as u8;
        let mon = |name: &str, level| Mon::create_at_level(&d, d.species.iter().position(|s| s.name == name).unwrap(), level, [31; 6], [0; 6], 0).unwrap();
        let lines = |beats: &[Beat]| beats.iter().filter_map(|b| match b { Beat::Line(l) | Beat::Page(l, _) | Beat::Message(l, _) => Some(l.replace('\n', " ")), _ => None }).collect::<Vec<_>>();
        // (holder, the foe's ability, the arrows play, a word of the line)
        let table = [
            ("INTIMIDATE", "", true, "INTIMIDATE cuts"),
            ("INTIMIDATE", "CLEAR BODY", false, "CLEAR BODY"),
            ("INTIMIDATE", "HYPER CUTTER", false, "HYPER CUTTER"),
            ("INTIMIDATE", "WHITE SMOKE", false, "WHITE SMOKE"),
            ("DRIZZLE", "", false, "rain"),
            ("DROUGHT", "", false, "sun"),
            ("SAND STREAM", "", false, "sandstorm"),
            ("TRACE", "INTIMIDATE", true, "TRACED"),
        ];
        for (holder, foe_ability, arrows, word) in table {
            for coming_in in [false, true] {
                let mut b = Battle::new(&d, 1);
                b.mons[0] = mon(if coming_in { "Rattata" } else { "Ekans" }, 12);
                b.mons[1] = mon("Pidgey", 12);
                if !foe_ability.is_empty() {
                    b.mons[1].ability = ability(foe_ability);
                }
                b.log.clear();
                b.events.clear();
                b.events_synced = 0;
                let mut holder_mon = mon("Ekans", 12);
                holder_mon.ability = ability(holder);
                let beats = if coming_in {
                    b.send_in(&d, 0, holder_mon).unwrap();
                    turn_beats(&b.show_events(), false, "PIDGEY", true)
                } else {
                    b.mons[0] = holder_mon;
                    b.begin().unwrap();
                    start_event_beats(&b.show_events(), "PIDGEY")
                };
                let what = format!("{holder} vs {foe_ability:?}, {}: {beats:?}", if coming_in { "coming in" } else { "at the start" });
                let said = lines(&beats);
                let at = said.iter().position(|l| l.contains(word)).unwrap_or_else(|| panic!("its line, {word}, is played: {what}"));
                // (a weather ability's own sequence, FireRed's playanimation, is no stat's arrows)
                let look = beats.iter().position(|b| matches!(b, Beat::MoveLook { move_id, .. } if !is_weather_look(move_id)));
                // A TRACEd INTIMIDATE acts at the battle's start (INTIMIDATE1 then TRACE, then it is marked and acts after the next action); one that
                // traces it coming in only copies it (battle_util.c 1791-1797: the copied ability acts at HandleFaintedMonActions).
                let arrows = arrows && !(coming_in && holder == "TRACE");
                assert_eq!(look.is_some(), arrows, "{what}");
                if let Some(look) = look {
                    // The arrows and their sound come before the line that names the cut.
                    let line = beats.iter().position(|b| matches!(b, Beat::Line(l) | Beat::Message(l, _) if l.replace('\n', " ").contains(word))).unwrap();
                    assert!(look < line, "{what}");
                    assert!(beats[..look].iter().any(|b| matches!(b, Beat::Sound(..))), "the stat-down sound plays: {what}");
                }
                let _ = at;
                if !coming_in {
                    assert_ne!(beats.last(), Some(&Beat::Choose), "the opening keeps its own buttons: {what}");
                }
            }
        }
        // The start's beats sit in the opening before its buttons, after the send-out.
        let mut b = Battle::new(&d, 1);
        b.mons[0] = mon("Ekans", 12);
        b.mons[0].ability = ability("INTIMIDATE");
        b.mons[1] = mon("Pidgey", 12);
        b.log.clear();
        b.events.clear();
        b.events_synced = 0;
        b.begin().unwrap();
        let opening = with_start_events(start_beats("PIDGEY", "EKANS"), &b.show_events(), "PIDGEY");
        let go = opening.iter().position(|x| matches!(x, Beat::LineOut(l, 0) if l.starts_with("Go!"))).unwrap();
        let cut = opening.iter().position(|x| matches!(x, Beat::MoveLook { .. })).unwrap();
        assert!(go < cut && cut < opening.len() - 1 && opening.last() == Some(&Beat::Choose), "{opening:?}");
    }

    /// The status badge on a Pokemon's box changes at the beat that gives the status (its line and animation), whatever gave it: a contact
    /// ability, a move's side effect on the foe or on us, and the wake-up that clears one; never only at the turn's end, before the damage
    /// it causes. Each source's turn is played by the rules (a seed that gives the status), its events turned into beats, and the box
    /// watched: the badge stands at the line that says it, before the next line (the next move, the damage).
    #[test]
    fn a_status_badge_changes_at_its_own_beat_whatever_gave_it() {
        use firered_native_prototype::battle::{Battle, Data, Mon};
        let d = Data::source();
        let make = |seed: u32, ours: &str, theirs: &str, our_ability: u8, their_ability: u8| {
            let mut b = Battle::new(&d, seed);
            let mon = |name: &str, mv: &str| {
                let mut m = Mon::create_at_level(&d, d.species.iter().position(|s| s.name == name).unwrap(), 20, [31; 6], [0; 6], 0).unwrap();
                m.moves = vec![mv.to_string()];
                m.pp = vec![20];
                m
            };
            b.mons[0] = mon("Rattata", ours);
            b.mons[1] = mon("Pidgey", theirs);
            (b.mons[0].ability, b.mons[1].ability) = (our_ability, their_ability);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[0].stats[0] = 999;
            b.mons[0].hp = 999;
            b
        };
        // (source, ours, theirs, our ability, their ability, the side whose badge moves, the status after (0: cleared), asleep at the start)
        let table: [(&str, &str, &str, u8, u8, usize, u32, bool); 9] = [
            ("STATIC", "MOVE_TACKLE", "MOVE_SAND_ATTACK", 0, 9, 0, 1 << 6, false),
            ("POISON POINT", "MOVE_TACKLE", "MOVE_SAND_ATTACK", 0, 38, 0, 1 << 3, false),
            ("FLAME BODY", "MOVE_TACKLE", "MOVE_SAND_ATTACK", 0, 49, 0, 1 << 4, false),
            ("EFFECT SPORE", "MOVE_TACKLE", "MOVE_SAND_ATTACK", 0, 27, 0, 0, false),
            ("our move's side effect on the foe", "MOVE_POISON_POWDER", "MOVE_SAND_ATTACK", 0, 0, 1, 1 << 3, false),
            ("their move's side effect on us", "MOVE_SAND_ATTACK", "MOVE_POISON_POWDER", 0, 0, 0, 1 << 3, false),
            ("SYNCHRONIZE passing it back", "MOVE_SAND_ATTACK", "MOVE_POISON_POWDER", 28, 0, 1, 1 << 3, false),
            ("a wake-up", "MOVE_SAND_ATTACK", "MOVE_SAND_ATTACK", 0, 0, 1, 0, true),
            ("a freeze or burn from a move", "MOVE_EMBER", "MOVE_SAND_ATTACK", 0, 0, 1, 1 << 4, false),
        ];
        let mut played = Vec::new();
        for (source, ours, theirs, ability0, ability1, side, status, asleep) in table {
            // The first seed whose turn changes that badge as the source says.
            let mut found = None;
            for seed in 1..2000u32 {
                let mut b = make(seed, ours, theirs, ability0, ability1);
                if asleep {
                    b.mons[1].status = 1;
                }
                let before = b.mons[side].status;
                b.log.clear();
                b.events.clear();
                b.events_synced = 0;
                if b.play(&d, 0).is_err() {
                    break;
                }
                let after = b.mons[side].status;
                let hit = if source.starts_with("EFFECT") { after != 0 && after != before } else if status == 0 { before != 0 && after == 0 } else { after & status != 0 && before & status == 0 };
                if hit {
                    found = Some((before, b));
                    break;
                }
            }
            let Some((before, b)) = found else {
                println!("{source}: no turn of this source gave the change in 2000 seeds: not played");
                continue;
            };
            played.push(source);
            let events = b.show_events();
            let after = b.mons[side].status;
            let beats = turn_beats(&events, false, "PIDGEY", true);
            let what = format!("{source}: {beats:?}");
            // The icon event names the Pokemon whose status it is, with the status it now has.
            let icon = events.iter().rev().find_map(|e| match e {
                ShowEvent::UpdateStatusIcon { icons } => icons.iter().find(|(s, st, _)| usize::from(*s) == side && *st == after).copied(),
                _ => None,
            });
            assert!(icon.is_some(), "the badge update is for the Pokemon whose status changed (side {side}, status {after}): {what}");
            // The beat sets it before the next move's line and before the turn's damage line.
            let at = beats.iter().position(|b| matches!(b, Beat::Icons(icons) if icons.iter().any(|(s, st, _)| usize::from(*s) == side && *st == after))).unwrap_or_else(|| panic!("an Icons beat: {what}"));
            let text = |b: &Beat| match b {
                Beat::Line(l) | Beat::Page(l, _) | Beat::Message(l, _) => Some(l.to_lowercase()),
                _ => None,
            };
            let said = beats.iter().position(|b| text(b).is_some_and(|l| ["poison", "paraly", "burn", "woke", "froze", "asleep", "sleep"].iter().any(|w| l.contains(w)) && !l.contains("used ")));
            let said = said.unwrap_or_else(|| panic!("the status line: {what}"));
            let later = beats.iter().skip(said + 1).position(|b| text(b).is_some_and(|l| l.contains("used ") || l.contains("hurt by"))).map(|i| i + said + 1);
            assert!(at >= said && later.is_none_or(|l| l > at), "the badge is set with its line, before the next move or the damage: {what}");
            // Played by the rules: the box shows the badge once that beat has been played, and not before the status was given.
            let mut p = Player::default();
            let mut start = b.clone();
            start.mons[side].status = before;
            p.snap_with(&start, true);
            assert_eq!(p.box_of(side).map(|x| x.status), Some(before), "{source}: the box starts as it was");
            p.chosen(beats.clone());
            let mut set_at = None;
            for step in 0..6000 {
                p.step(1. / 60., true, false);
                if set_at.is_none() && p.box_of(side).map(|x| x.status) == Some(after) {
                    set_at = Some(step);
                }
                if p.choosing() {
                    break;
                }
            }
            assert!(set_at.is_some(), "{source}: the badge shows in the end");
        }
        println!("badge sources played: {played:?}");
        assert!(played.len() >= 6, "the table's sources were found: {played:?}");
    }

    /// WS-12, WS-13, WS-14: a replacement (after a faint or a switch) and a trainer's next Pokemon: the line first, then the
    /// ball opening, then the cry, and no throw, by the rule of the sound proof over what the game itself produces.
    #[test]
    fn a_send_in_says_its_line_then_opens_the_ball_then_cries() {
        for (side, species, line) in [(0, "Pidgey", "Go! PIDGEY!"), (1, "Weedle", "BUG CATCHER RICK sent out WEEDLE!")] {
            let timeline = game_timeline(sent_in_beats(side, species, line), [None, None]);
            let proof = proof_of(&timeline);
            assert!(proof.faults.is_empty(), "{line}: {:?}
{timeline:?}", proof.faults);
            assert_eq!(proof.checked.iter().map(|(_, n)| n).sum::<u32>(), 1, "the send-out rule was checked once: {:?}", proof.checked);
            assert!(!timeline.iter().any(is_throw), "{line}: a send-out asks no throw: {timeline:?}");
        }
        // The battle's first send-outs, wild and a trainer's: the same rule over the opening's own beats.
        let boxes = [mon(0, "Bulbasaur", 20, 20, 0), mon(1, "Pidgey", 15, 15, 0)];
        for beats in [start_beats("PIDGEY", "BULBASAUR"), start_beats_from(&opening_lines(Some("BROCK"), "PIDGEY"), "BULBASAUR", &[])] {
            let timeline = game_timeline(beats, boxes.clone());
            let proof = proof_of(&timeline);
            assert!(proof.faults.is_empty(), "{:?}
{timeline:?}", proof.faults);
            assert!(!timeline.iter().any(is_throw), "{timeline:?}");
        }
    }

    /// (b) A line whose FireRed string carries {PLAY_SE} plays it at the line: the rule over every string of the
    /// engine's table (each one's sounds are FireRed's effects), and GOT AWAY SAFELY's SE_FLEE.
    #[test]
    fn a_string_s_own_sound_plays_with_its_line() {
        let all = firered_native_prototype::engine::active().expect("the engine's data");
        let with_sound: Vec<&String> = all.strings.iter().filter(|(_, t)| t.contains("{PLAY_SE ")).map(|(id, _)| id).collect();
        assert!(with_sound.len() >= 5, "{with_sound:?}");
        for id in &with_sound {
            let sounds = string_sounds(id);
            assert!(!sounds.is_empty(), "{id}");
            assert!(sounds.iter().all(|s| firered_native_prototype::sound::song_number(s).is_some()), "{id}: {sounds:?}");
        }
        assert_eq!(string_sounds("STRINGID_GOTAWAYSAFELY"), ["SE_FLEE"]);
        let line = ShowEvent::Line { text: "Got away safely!".into(), id: Some("STRINGID_GOTAWAYSAFELY".into()) };
        assert_eq!(sounds_of(vec![line], [None, None]), [Ask::Effect("SE_FLEE".into())]);
        assert!(sounds_of(vec![ShowEvent::Line { text: "Got away safely!".into(), id: None }], [None, None]).is_empty(), "no id, no guess from the text");
    }

    /// (c) The low-HP beep starts when the player's Pokemon's bar ends in red (1 to 9 of 48 pixels) and stops when it
    /// leaves red or the battle ends (HandleLowHpMusicChange, BattleStopLowHpSound). The other side never beeps.
    #[test]
    fn the_low_hp_beep_starts_in_the_red_and_stops_out_of_it() {
        assert!((bar_red(4, 20), bar_red(5, 20), bar_red(0, 20), bar_red(20, 20)) == (true, false, false, false), "4 of 20 is 9 pixels, 5 is 12");
        let bar = |side, from, to| ShowEvent::HealthBarUpdate { side, from, to, max: 20, plays: true };
        let boxes = [mon(0, "Bulbasaur", 20, 20, 0), mon(1, "Pidgey", 20, 20, 0)];
        assert_eq!(hooks(&sounds_of(vec![bar(1, 20, 2)], boxes.clone())), Vec::<&str>::new(), "the foe's bar");
        let mut p = Player::default();
        p.boxes = four(boxes);
        p.queue.extend(turn_beats(&[bar(0, 20, 3)], false, "PIDGEY", true));
        p.queue.extend(turn_beats(&[bar(0, 3, 15)], true, "PIDGEY", true));
        let mut asked = Vec::new();
        for _ in 0..1200 {
            p.step(1. / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds));
            if p.choosing() {
                p.chosen(vec![]);
            }
        }
        assert_eq!(asked, [Ask::Hook("hp.low"), Ask::Stop("hp.low")]);
        let mut p = Player::default();
        p.boxes = four([mon(0, "Bulbasaur", 20, 20, 0), None]);
        p.queue.extend(turn_beats(&[bar(0, 20, 2)], true, "PIDGEY", true));
        let mut asked = Vec::new();
        for _ in 0..1200 {
            p.step(1. / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds));
        }
        assert_eq!(asked, [Ask::Hook("hp.low"), Ask::Stop("hp.low")], "the battle's end stops it");
    }

    /// (d) status2's animations by the status2 they show: infatuation's SE_M_CHARM three times 15 frames apart, curse
    /// and nightmare SE_M_NIGHTMARE, confusion none.
    #[test]
    fn status2_shows_its_own_sound() {
        let s2 = |status2| hooks(&sounds_of(vec![ShowEvent::Status2Animation { side: 1, status2 }], [None, None]));
        assert_eq!(s2(1 << 16), ["status.infatuation"; 3]);
        assert_eq!(s2(1 << 28), ["status.curse"]);
        assert_eq!(s2(1 << 27), ["status.curse"]);
        assert!(s2(3).is_empty(), "Status_Confusion has no sound");
    }

    /// A stop and a string's effect reach the sound player by FireRed's numbers.
    #[test]
    fn a_stop_and_a_string_s_effect_reach_the_sound_player() {
        use firered_native_prototype::sound::{Request, song_number};
        let data = firered_native_prototype::core::Data::source();
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        play(&mut sounds, &data, Ask::Effect("SE_FLEE".into())).unwrap();
        play(&mut sounds, &data, Ask::Hook("hp.low")).unwrap();
        play(&mut sounds, &data, Ask::Stop("hp.low")).unwrap();
        let low = song_number("SE_LOW_HEALTH").unwrap();
        assert_eq!(sounds.requests(), [Request::Effect(song_number("SE_FLEE").unwrap()), Request::Effect(low), Request::Stop(low)]);
    }

    /// A player that has the two boxes shown, so a cry has a species to ask for.
    fn player_with_boxes() -> Player {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        p.boxes = four([mon(0, "charmander", 20, 20, 0), mon(1, "pidgey", 20, 20, 0)]);
        p
    }

    /// One move's look played in steps of `speed` sixtieths of a second (the game's speed 1x, 2x, 4x) for the engine's turn
    /// number `turn`: (the look's clock in frames when the step ran, ask) for every sound the director asked for.
    fn play_look_at(p: &mut Player, side: usize, move_id: &str, turn: u8, speed: u32, frames: u32) -> Vec<(u32, Ask)> {
        let event = ShowEvent::AttackAnimation { side: side as u8, target: (1 - side) as u8, move_id: move_id.into(), class: AttackClass::Special, at_self: false, plays: true, charging: false, turn };
        let beats = turn_beats(&[event], false, "", true);
        for _ in 0..3000 {
            if p.choosing() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        p.sounds.clear();
        p.later.clear();
        p.chosen(beats);
        let mut asked = Vec::new();
        for f in 0..frames / speed {
            p.step(speed as f32 / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds).into_iter().map(|a| (f * speed, a)));
        }
        asked
    }
    fn play_look(p: &mut Player, side: usize, move_id: &str, frames: u32) -> Vec<(u32, Ask)> {
        play_look_at(p, side, move_id, 0, 1, frames)
    }

    /// Every move of move-looks.json (FireRed's 354 and the 182 added ones, SEED BOMB among them) plays its look in a battle: the engine's
    /// AttackAnimation of the move goes through the real beats into the player, which starts a look of that move with a length and a hit,
    /// and the row it draws has parts. (A move that shows nothing in a battle is a move with no row, or one the director drops.)
    #[test]
    fn every_move_of_the_looks_file_plays_its_look_in_a_battle() {
        let looks = firered_native_prototype::move_looks::looks();
        let table = firered_native_prototype::battle::modern_table();
        let added: Vec<&String> = table["added_moves"].as_object().unwrap().keys().collect();
        assert!(added.iter().any(|m| *m == "MOVE_SEED_BOMB"), "SEED BOMB is an added move");
        let mut silent = Vec::new();
        for id in looks.moves.keys() {
            let mut p = player_with_boxes();
            let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: id.clone(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0 };
            let beats = turn_beats(&[event], false, "", true);
            for _ in 0..3000 {
                if p.choosing() {
                    break;
                }
                p.step(1. / 60., false, false);
            }
            p.chosen(beats);
            let mut seen = None;
            for _ in 0..900 {
                p.step(1. / 60., false, false);
                if let Some(l) = p.look.as_ref().filter(|l| l.move_id == *id) {
                    seen = Some((l.length, l.row_length));
                    break;
                }
            }
            let parts = looks.row_for(id, false).map_or(0, |r| r.parts.len());
            match seen {
                // (A bare move, whose script draws no picture, has no parts: its screen tasks draw it; the parts test in move_looks.rs lets only those through.)
                Some((length, row_length)) if length > 0. && row_length > 0. => {}
                other => silent.push(format!("{id}: look {other:?}, {parts} parts")),
            }
        }
        assert!(silent.is_empty(), "moves that show no look in a battle: {silent:?}");
    }

    /// An effect that LEAVES the attacker (EMBER's flame, WATER GUN's jet) leaves it only when the attacker's own clip lets the move
    /// go (Let's Go's own mark of the clip), never at the move's start: the look waits, its clock at 0 and nothing of it shown, for the
    /// release minus the moment the effect starts. Played through the real beats, for two moves.
    #[test]
    fn an_effect_that_leaves_the_attacker_starts_at_its_clips_release_not_at_the_moves_start() {
        let release = 0.7;
        for id in ["MOVE_EMBER", "MOVE_WATER_GUN"] {
            let mut p = player_with_boxes();
            p.attack_release.insert("charmander".into(), [release, release]);
            let launch = firered_native_prototype::move_looks::looks().row_for(id, false).and_then(|r| r.launch_secs()).expect("a projectile leaves its user");
            let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: id.into(), class: AttackClass::Special, at_self: false, plays: true, charging: false, turn: 0 };
            let beats = turn_beats(&[event], false, "", true);
            for _ in 0..3000 {
                if p.choosing() {
                    break;
                }
                p.step(1. / 60., false, false);
            }
            p.chosen(beats);
            let (mut t, mut began, mut shown_early) = (0., None, false);
            for _ in 0..600 {
                p.step(1. / 60., false, false);
                t += 1. / 60.;
                if let Some(l) = &p.look {
                    if l.delay > 0. && l.t > 0. {
                        shown_early = true;
                    }
                    if l.delay <= 0. && began.is_none() {
                        began = Some(t);
                    }
                }
            }
            let began = began.expect("the look plays");
            assert!(!shown_early, "{id}: the look's clock ran while it waited");
            let leaves = began + launch;
            assert!(leaves >= release - 0.03, "{id}: the effect left at {leaves} s, before the clip lets go at {release} s");
            assert!(leaves <= release.max(launch) + 0.05, "{id}: the effect left at {leaves} s, long after the release");
        }
    }

    /// POUND's mark came before the user's blow (BUG-c6de142b): a made move's user clip is laid with its own mark on the attack
    /// step. A mark shorter than the step's time starts the clip that much ahead of the step; a longer one starts it at once and
    /// the look waits for the rest; a clip with no mark starts on the step. Played through the real beats.
    #[test]
    fn a_made_moves_user_clip_has_its_mark_on_the_attack_step() {
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":90,"steps":[{"at":0,"to":0,"do":"sound","cue":"a","waves":["a"]},{"at":48,"to":48,"do":"attack_motion","who":0,"motion":33}]},"files":{}}"#).expect("reads");
        let made: &'static _ = Box::leak(Box::new(made));
        for (mark, clip_at, wait) in [(0.5_f32, 0.3_f32, 0.), (1.0, 0., 0.2), (0., 0.8, 0.)] {
            let mut p = player_with_boxes();
            p.stand_in_made = Some(made);
            p.attack_marks.insert("charmander".into(), [mark; 13]);
            let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_POUND".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0 };
            let beats = turn_beats(&[event], false, "", true);
            for _ in 0..3000 {
                if p.choosing() {
                    break;
                }
                p.step(1. / 60., false, false);
            }
            let acts = p.act_serial;
            p.chosen(beats);
            let (mut waited, mut asked_at) = (0_f32, None);
            for _ in 0..600 {
                p.step(1. / 60., false, false);
                if let Some(l) = &p.look {
                    if l.delay > 0. {
                        waited += 1. / 60.;
                        // (the wait is the battle's own view: none of the move's cues yet; its parts, camera and gauges are drawn
                        // only once no delay is left)
                        assert!(!p.sounds.contains(&Ask::Wave("a".into())), "mark {mark}: the move's sound ahead of its wait");
                    }
                    if p.act_serial > acts && asked_at.is_none() {
                        asked_at = Some(l.t);
                    }
                }
            }
            let asked_at = asked_at.expect("the user's clip is asked for");
            assert!((asked_at - clip_at).abs() < 0.04, "mark {mark}: the clip was asked at {asked_at} s of the look, not {clip_at}");
            assert!((waited - wait).abs() < 0.04, "mark {mark}: the look waited {waited} s, not {wait}");
        }
    }

    /// BUG-5e1a7c4a: a move is known as soon as it is chosen, its lines still to print: its parts are made ready then.
    #[test]
    fn a_chosen_move_is_known_ahead_of_its_look() {
        let mut p = player_with_boxes();
        let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_SUPERPOWER".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0 };
        for _ in 0..3000 {
            if p.choosing() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        p.chosen(turn_beats(&[event], false, "", true));
        assert!(p.look.is_none(), "not begun yet");
        assert_eq!(p.moves_to_come().collect::<Vec<_>>(), vec![(&"MOVE_SUPERPOWER".to_string(), false)]);
    }

    /// A move is begun as soon as its models are in hand, and no later than two seconds on without them (D-2343): a model that
    /// never comes must not stop the battle.
    #[test]
    fn the_wait_for_a_move_s_models_ends_with_them_or_after_two_seconds() {
        for comes in [true, false] {
            let mut p = player_with_boxes();
            let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_POUND".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0 };
            for _ in 0..3000 {
                if p.choosing() {
                    break;
                }
                p.step(1. / 60., false, false);
            }
            p.chosen(turn_beats(&[event], false, "", true));
            p.parts_coming = true;
            let mut held = 0;
            while p.look.as_ref().is_none_or(|l| l.t == 0.) {
                p.step(1. / 60., false, false);
                held += p.look.as_ref().is_some_and(|l| l.delay <= 0. && l.t == 0.) as u32;
                assert!(held <= 130, "still held after {held} pictures");
                if comes && held == 30 {
                    p.parts_coming = false;
                }
            }
            assert!(if comes { held == 30 } else { held >= 118 }, "comes {comes}: held {held} pictures");
            for _ in 0..3000 {
                if p.choosing() {
                    break;
                }
                p.step(1. / 60., false, false);
            }
            assert!(p.choosing(), "comes {comes}: the turn ends");
        }
    }

    /// A stat stage change shows its look on the Pokemon whose stat moved, in the line's place (before the line, which waits for it);
    /// a stat that cannot move (`plays` false) shows nothing but its line.
    #[test]
    fn a_stat_change_shows_its_look_on_that_pokemon_before_its_line() {
        let line = ShowEvent::Line { text: "Wild PIDGEY's ATTACK fell!".into(), id: None };
        let growl = |plays: bool| [ShowEvent::PlayStatChangeAnimation { side: 1, stats: vec![1], down: true, by_two: false, multiple: false, plays }, line.clone()];
        let beats = turn_beats(&growl(true), false, "", true);
        let at_look = beats.iter().position(|b| matches!(b, Beat::MoveLook { side: 1, move_id, at_self: true, .. } if move_id == "STAT_DOWN_ATK")).expect("the fall look on the target");
        let at_line = beats.iter().position(|b| matches!(b, Beat::Line(_) | Beat::Page(..))).unwrap();
        assert!(at_look < at_line && beats[at_look..at_line].iter().any(|b| matches!(b, Beat::UntilLookEnd)));
        assert!(!turn_beats(&growl(false), false, "", true).iter().any(|b| matches!(b, Beat::MoveLook { .. })), "a stat that cannot move shows no look");
        // The two-stage rise of one stat by the script's own animation (SWORDS DANCE: B_ANIM_STATS_CHANGE, STAT_ANIM_PLUS2 + ATK).
        let up2 = turn_beats(&[ShowEvent::PlayAnimation { side: 0, anim: "B_ANIM_STATS_CHANGE".into(), arg: 39 }], false, "", true);
        assert!(up2.iter().any(|b| matches!(b, Beat::MoveLook { side: 0, move_id, .. } if move_id == "STAT_UP2_ATK")));
        // Played: the look runs on the target's side and its Pokemon plays no attack clip.
        let mut p = player_with_boxes();
        for _ in 0..3000 {
            if p.choosing() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        let acts = p.act_serial;
        p.chosen(beats);
        let mut seen = None;
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            if let Some(l) = &p.look {
                seen = Some((l.side, l.move_id.clone()));
                break;
            }
        }
        assert_eq!(seen, Some((1, "STAT_DOWN_ATK".to_string())));
        assert_eq!(p.act_serial, acts, "no attack clip for a stat change");
    }

    /// A move that brings its own sounds plays each at its step's time and none of ours; a move with no made file, and a made move
    /// whose sounds were not all made, play ours whole.
    #[test]
    fn a_moves_own_sounds_stand_in_ours_place_only_when_all_are_made() {
        let made = |second: &str| {
            firered_native_prototype::made_move::Made::parse(&format!(
                r#"{{"format":1,"move":{{"rate":60,"end":60,"steps":[{{"at":0,"to":0,"do":"sound","cue":"a","waves":["a"]}},{{"at":30,"to":30,"do":"sound","cue":"b"{second}}}]}},"files":{{}}}}"#
            ))
            .expect("the made-up move reads")
        };
        let cues = |m: Option<&firered_native_prototype::made_move::Made>| {
            let mut p = player_with_boxes();
            p.sounds.clear();
            p.later.clear();
            p.start_move_cues(m, "MOVE_EMBER", 0, 0, 1, 0.);
            (p.look_cues, p.sounds, p.later)
        };
        let theirs = cues(Some(&made(r#","waves":["b"]"#)));
        assert_eq!(theirs, (2, vec![Ask::Wave("a".into())], vec![(0.5, Ask::Wave("b".into()))]));
        // A wave the file says is heard from one of the two is panned to that one's side, as FireRed pans a side's sounds.
        let sided = made(r#","heard":1,"waves":["b"]},{"at":0,"to":0,"do":"sound","cue":"c","heard":0,"waves":["c"]"#);
        let heard = cues(Some(&sided));
        assert_eq!((heard.1, heard.2), (vec![Ask::Wave("a".into()), Ask::WaveAt("c".into(), -64)], vec![(0.5, Ask::WaveAt("b".into(), 63))]));
        let ours = cues(None);
        assert!(ours.0 == 3 && ours.2.iter().all(|(_, a)| !matches!(a, Ask::Wave(_))), "{ours:?}");
        assert_eq!(cues(Some(&made(""))), ours);
        // The move's voice: the user's own cry at its step's time, beside the move's own waves and not beside ours.
        let voiced = cues(Some(&made(r#","waves":["b"]},{"at":6,"to":6,"do":"cry""#)));
        assert!(voiced.0 == 3 && voiced.2.iter().any(|(at, a)| (at - 0.1).abs() < 1e-5 && matches!(a, Ask::Cry { species, .. } if species == "charmander")), "{voiced:?}");
    }

    /// ML-6: a move's sounds play inside its look at FireRed's frames (EMBER: loadspritegfx's 3 frames, its loop at 3 and 8, the flame at 33), panned by who
    /// uses it (the player's side the left, the foe's the right).
    #[test]
    fn a_looks_sounds_are_asked_at_their_frames_panned_by_side() {
        let ember = |asked: &[(u32, Ask)]| -> Vec<(u32, u16, i32)> {
            asked.iter().filter_map(|(f, a)| if let Ask::EffectAt(n, pan) = a { Some((*f, *n, *pan)) } else { None }).collect()
        };
        let mut p = player_with_boxes();
        let asked = play_look(&mut p, 0, "MOVE_EMBER", 60);
        assert_eq!(ember(&asked), [(3, 144, -64), (8, 144, -64), (33, 137, 63)]);
        assert_eq!(p.look_cues, 3);
        let mut p = player_with_boxes();
        assert_eq!(ember(&play_look(&mut p, 1, "MOVE_EMBER", 60)), [(3, 144, 63), (8, 144, 63), (33, 137, -63)]);
    }

    /// The game's speed (2x, 4x) runs the look's clock faster and the cues with it: the same cues, each once, none skipped, each on
    /// the first step at or after its frame (a step is 2 or 4 frames long there).
    #[test]
    fn the_games_speed_gives_the_same_cues_each_once_on_the_looks_clock() {
        for id in ["MOVE_EMBER", "MOVE_THUNDERBOLT", "MOVE_SURF", "MOVE_TAIL_WHIP", "MOVE_HYPER_BEAM"] {
            let mut p = player_with_boxes();
            let one = play_look_at(&mut p, 0, id, 0, 1, 400);
            for speed in [2u32, 4] {
                let mut p = player_with_boxes();
                let fast = play_look_at(&mut p, 0, id, 0, speed, 400);
                let asks = |v: &[(u32, Ask)]| v.iter().map(|(_, a)| a.clone()).collect::<Vec<_>>();
                // The same asks, in the same order: none twice, none skipped.
                assert_eq!(asks(&fast), asks(&one), "{id} at {speed}x");
                for ((f1, _), (fs, _)) in one.iter().zip(&fast) {
                    assert!(*fs >= *f1 && *fs < *f1 + speed, "{id} at {speed}x: a cue of frame {f1} asked on the look's frame {fs}");
                }
            }
        }
    }

    /// A cue later than its look is still asked, at its frame; a move whose look is over long before its last sound loses none.
    #[test]
    fn a_sound_later_than_the_look_is_not_cut() {
        let mut p = player_with_boxes();
        let asked = play_look(&mut p, 0, "MOVE_FIRE_BLAST", 200);
        let last = asked.iter().filter(|(_, a)| matches!(a, Ask::EffectAt(..))).map(|(f, _)| *f).max().unwrap();
        let data_last = firered_native_prototype::move_sounds::timeline("MOVE_FIRE_BLAST", 0, 0, 1).iter().map(|t| t.frame).max().unwrap();
        assert!(last + 1 >= data_last, "FIRE BLAST's last sound is on frame {data_last} of its animation: {last}");
        assert_eq!(asked.iter().filter(|(_, a)| matches!(a, Ask::EffectAt(..))).count(), 12);
    }

    /// A cry cue asks the cry of the Pokemon on its side.
    #[test]
    fn a_cry_cue_asks_the_cry_of_the_pokemon_on_its_side() {
        let mut p = player_with_boxes();
        let asked = play_look(&mut p, 0, "MOVE_GROWL", 120);
        assert!(asked.iter().any(|(_, a)| matches!(a, Ask::Cry { species, mode: CryMode::Growl1, .. } if species == "charmander")));
    }

    /// The cues' turn is the ENGINE's own: its event's turn number (FireRed's sB_ANIM_TURN), never a count of uses. A charge turn is
    /// 0 and plays turn 0's cues; the release is 1 and plays turn 1's whatever happened to an earlier charge (a charge a sleep
    /// or a flinch cut short leaves nothing behind); TRIPLE KICK's hits are 0, 1, 2.
    #[test]
    fn the_cue_turn_is_the_engines_own() {
        use firered_native_prototype::move_sounds::{self, Sound};
        let asks_of = |id: &str, turn: u8| -> Vec<Ask> {
            move_sounds::timeline(id, move_sounds::turn_index(id, turn), 0, 1)
                .into_iter()
                .filter_map(|t| match t.sound { Sound::Effect { number, pan } => Some(Ask::EffectAt(number, pan)), _ => None })
                .collect()
        };
        let played = |p: &mut Player, id: &str, turn: u8| -> Vec<Ask> {
            play_look_at(p, 0, id, turn, 1, 200).into_iter().map(|(_, a)| a).filter(|a| matches!(a, Ask::EffectAt(..))).collect()
        };
        // FLY: the charge (turn 0) and the release (turn 1) are not the same sounds.
        assert_ne!(asks_of("MOVE_FLY", 0), asks_of("MOVE_FLY", 1));
        let mut p = player_with_boxes();
        let charge = played(&mut p, "MOVE_FLY", 0);
        assert_eq!(charge, asks_of("MOVE_FLY", 0));
        // The release after a charge, and the release with no charge before it (the charge was cut short), are the same.
        let after_charge = played(&mut p, "MOVE_FLY", 1);
        let mut fresh = player_with_boxes();
        let alone = played(&mut fresh, "MOVE_FLY", 1);
        assert_eq!(after_charge, asks_of("MOVE_FLY", 1));
        assert_eq!(alone, after_charge);
        // Another move in between changes nothing: no count of uses is kept.
        let mut p = player_with_boxes();
        played(&mut p, "MOVE_EMBER", 0);
        assert_eq!(played(&mut p, "MOVE_FLY", 1), asks_of("MOVE_FLY", 1));
        // TRIPLE KICK's three hits carry 0, 1, 2; a two-handed move's third hit is its first hand again.
        for (id, turns) in [("MOVE_TRIPLE_KICK", [0u8, 1, 2]), ("MOVE_ARM_THRUST", [0, 1, 2]), ("MOVE_SPIT_UP", [1, 2, 3])] {
            let mut p = player_with_boxes();
            for t in turns {
                assert_eq!(played(&mut p, id, t), asks_of(id, t), "{id} turn {t}");
            }
        }
    }

    /// ML-6 end to end to the sound player: the asks reach it with their pans, a slide's steps change the pan of its sound, and a
    /// sound with no file is silence (no device, no files here: nothing sounds and nothing panics).
    #[test]
    fn the_sound_player_gets_each_ask_with_its_pan_and_a_missing_file_is_silence() {
        let data = firered_native_prototype::core::Data::source();
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        let mut p = player_with_boxes();
        for (_, ask) in play_look(&mut p, 0, "MOVE_SURF", 100) {
            play(&mut sounds, &data, ask).unwrap();
        }
        let pans = sounds.effect_pans();
        assert_eq!(pans.len(), 65);
        assert_eq!((pans[0], pans[1], pans[64]), ((156, -64), (156, -62), (156, 63)));
        assert_eq!(sounds.requests().len(), 1, "the steps are pan changes of the one sound, not new sounds");
    }

    /// The log of a move's sound requests at the director's own frames, for the proof (printed with --nocapture): twenty
    /// well-known moves used by the player on the foe, then by the foe, each sound as number@frame/pan.
    #[test]
    fn print_the_request_log_of_twenty_moves() {
        let moves = [
            "EMBER", "SURF", "THUNDERBOLT", "FLAMETHROWER", "SCRATCH", "TACKLE", "WATER_GUN", "HYDRO_PUMP", "FIRE_BLAST", "QUICK_ATTACK",
            "GROWL", "TAIL_WHIP", "SWORDS_DANCE", "VINE_WHIP", "THUNDER_WAVE", "PSYCHIC", "HYPER_BEAM", "BITE", "EARTHQUAKE", "FLY",
        ];
        let names = firered_native_prototype::sound::song_name;
        for m in moves {
            for side in [0usize, 1] {
                let mut p = player_with_boxes();
                let asked = play_look(&mut p, side, &format!("MOVE_{m}"), 400);
                let mut cells = Vec::new();
                let mut slid = 0;
                for (f, a) in asked {
                    match a {
                        Ask::EffectAt(n, pan) => cells.push(format!("{}@{f}/{pan}", names(n).unwrap_or("?").trim_start_matches("SE_M_"))),
                        Ask::PanOf(..) => slid += 1,
                        Ask::Cry { mode, pan, .. } => cells.push(format!("cry {mode:?}@{f}/{pan}")),
                        _ => {}
                    }
                }
                let shown: Vec<_> = cells.iter().take(6).cloned().collect();
                println!("LOG {m} {}: {}{}{}", if side == 0 { "player" } else { "foe" }, shown.join(", "), if cells.len() > 6 { format!(" (+{})", cells.len() - 6) } else { String::new() }, if slid > 0 { format!(" [slide: {slid} pan steps]") } else { String::new() });
            }
        }
    }

    fn hooks(asked: &[Ask]) -> Vec<&'static str> {
        asked.iter().filter_map(|a| match a { Ask::Hook(h) | Ask::HookAt(h, _) => Some(*h), _ => None }).collect()
    }
    /// A single battle's two boxes as the player holds them (a double battle has four).
    fn four(two: [Option<BoxMon>; 2]) -> [Option<BoxMon>; 4] {
        let [a, b] = two;
        [a, b, None, None]
    }
    fn mon(side: usize, species: &str, hp: u16, max: u16, status: u32) -> Option<BoxMon> {
        Some(BoxMon { side, name: species.to_uppercase(), species: species.into(), level: 10, hp, max, status, form: None })
    }

    /// #180's read (LG-50): every one of the 386 kinds of the battle data finds its cry number by its key, and a key
    /// that finds none is an Err (the battle screen shows it), never silence.
    #[test]
    fn every_kind_s_key_finds_its_cry() {
        let data = firered_native_prototype::core::Data::source();
        let battle = firered_native_prototype::battle::Data::source();
        // The 386 kinds, and the Alolan forms beside them (FV-1), which find their kind's cry.
        assert_eq!((battle.species.iter().filter(|s| !s.name.ends_with("_Alola")).count(), battle.species.len()), (386, 404));
        for kind in &battle.species {
            let id = cry_species(&data, &kind.name).unwrap_or_else(|e| panic!("{e}"));
            assert!(firered_native_prototype::sound::cry_id(id).is_some(), "{}: no cry number for {id}", kind.name);
        }
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        let err = play(&mut sounds, &data, Ask::Cry { species: "Missingno".into(), mode: CryMode::Normal, pan: 0, of: None }).unwrap_err();
        assert!(err.contains("Missingno"), "{err}");
        assert!(sounds.requests().is_empty(), "nothing asked for a kind with no number");
    }

    /// #180's read: a battler's sounds play on its side: the hit at the target's (-64 the player's, 63 the other's),
    /// the stat and status sounds at their battler's, SE_FAINT at the fainting one's; the freeze's icy wind at 0 as
    /// FireRed gives it; a ball's and the recall's sounds unpanned.
    #[test]
    fn a_battler_s_sounds_play_on_its_side() {
        let hit = sounds_of(vec![ShowEvent::EffectivenessSound { side: 1, result: show::Effect::Normal }], [None, None]);
        assert_eq!(hit, [Ask::HookAt("hit.normal", 63)]);
        let mine = sounds_of(vec![ShowEvent::EffectivenessSound { side: 0, result: show::Effect::SuperEffective }], [None, None]);
        assert_eq!(mine, [Ask::HookAt("hit.super", -64)]);
        let stat = sounds_of(vec![ShowEvent::PlayStatChangeAnimation { side: 0, stats: vec![1], down: false, by_two: false, multiple: false, plays: true }], [None, None]);
        assert_eq!(stat, [Ask::HookAt("stat.up", -64)]);
        let freeze = sounds_of(vec![ShowEvent::StatusAnimation { side: 1, status: 1 << 5 }], [None, None]);
        assert_eq!(freeze, [Ask::Hook("status.freeze"), Ask::HookAt("status.freeze.hail", 63)]);
        assert_eq!(sounds_of(vec![ShowEvent::ReturnToBall { side: 0, ball: 4 }], [None, None]), [Ask::Hook("recall")]);
    }

    /// #180's read: a moment at the beat's own end is asked when the beat ends exactly on it.
    #[test]
    fn a_moment_at_the_beat_s_end_is_asked() {
        let mut p = Player::default();
        p.t = THROW_SECS;
        p.at(THROW_SECS - 0.01, THROW_SECS, Ask::Hook("ball.bounce.1"));
        assert_eq!(p.sounds, [Ask::Hook("ball.bounce.1")]);
        p.sounds.clear();
        p.at(THROW_SECS, THROW_SECS, Ask::Hook("ball.bounce.1"));
        assert!(p.sounds.is_empty(), "asked once");
    }

    /// R-6, the Tower's ghost on the stage: its box and its picture are the GHOST's until the SILPH SCOPE's animation has run (GASTLY's
    /// stand in where Setup has not made the ghost's picture), then the Pokemon's own, the cry the real kind's all along; and a ball
    /// it dodges is flown to it, never pulls it in, and leaves nothing on the stage.
    #[test]
    fn a_tower_ghost_is_the_ghost_until_the_scope_unveils_it_and_dodges_the_ball() {
        use firered_native_prototype::battle::{Battle, Data, Ghost, Mon};
        let d = Data::source();
        let mon = |name: &str, level| Mon::create_at_level(&d, d.species.iter().position(|s| s.name == name).unwrap(), level, [31; 6], [0; 6], 0).unwrap();
        let mut b = Battle::new(&d, 1);
        b.mons[0] = mon("Charmander", 20);
        b.mons[1] = mon("Marowak", 30);
        b.set_ghost(Ghost::Unveiled);
        let mut p = Player::default();
        p.begin(start_beats_from(&ghost_opening_lines(true), "Charmander", &[]));
        assert!(p.queue.iter().position(|x| *x == Beat::Unveil).is_some_and(|i| matches!(&p.queue[i - 1], Beat::Line(l) if l.starts_with("SILPH SCOPE")) && matches!(&p.queue[i + 1], Beat::Page(l, _) if l.contains("was MAROWAK"))), "the animation runs between the unveiling line and the one naming it: {:?}", p.queue);
        p.snap_with(&b, true);
        let shown = |p: &Player| p.box_of(1).map(|x| (x.name.clone(), x.species.clone())).unwrap();
        assert_eq!(shown(&p), ("GHOST".to_owned(), "Ghost".to_owned()));
        assert_eq!(p.shown_species_with(&b, 1, false), "Gastly", "no picture made: GASTLY stands in");
        let (mut asked, mut narrowest, mut unveiled_at) = (Vec::new(), 0f32, None);
        for step in 0..4000 {
            if p.choosing() {
                break;
            }
            p.step(1. / 60., p.waiting_for_button(), false);
            asked.append(&mut p.sounds);
            narrowest = narrowest.max(p.squeezed[1]);
            if p.unveiled && unveiled_at.is_none() {
                unveiled_at = Some(step);
                assert!(p.squeezed[1] > 0.9, "the picture is swapped at its narrowest: {}", p.squeezed[1]);
                assert_eq!(shown(&p).0, b.mons[1].name, "the box takes the Pokemon's own name");
            }
        }
        assert!(p.choosing() && unveiled_at.is_some() && narrowest > 0.99 && p.squeezed == [0.; 4], "the transform ran and ended: {narrowest}");
        assert_eq!(shown(&p).1, "Marowak");
        assert_eq!(p.shown_species_with(&b, 1, true), "Marowak");
        assert!(asked.contains(&Ask::Hook("ghost.teleport")) && asked.contains(&Ask::Hook("ghost.minimize")), "{asked:?}");
        assert!(asked.contains(&Ask::Cry { species: "Marowak".into(), mode: CryMode::Normal, pan: 25, of: Some(1) }), "the real kind's cry: {asked:?}");
        // Without the SCOPE the box is the GHOST's all through, and its cry is the kind behind it.
        let mut u = Battle::new(&d, 1);
        u.mons[1] = mon("Gastly", 15);
        u.set_ghost(Ghost::Unknown);
        let mut q = Player::default();
        q.snap_with(&u, true);
        assert_eq!(shown(&q), ("GHOST".to_owned(), "Ghost".to_owned()));
        assert!(q.veil.is_none() && q.ghost_cry.as_deref() == Some("Gastly"));
        // A ball it dodges: flown at it, it steps back then forward, nothing is pulled in, and the ball is gone at the end.
        let mut r = Player::default();
        r.begin(vec![Beat::Dodge(4), Beat::Choose]);
        r.release = [0.5, 0., 0.];
        let (mut back, mut forward, mut flew, mut dodges, mut throws) = (0f32, 0f32, false, 0, 0);
        for _ in 0..600 {
            if r.choosing() {
                break;
            }
            r.step(1. / 60., false, false);
            flew |= matches!(r.ball, Some(Ball::Flying(_)));
            assert_eq!(r.inside[1], 0., "a dodged ball takes nothing in");
            back = back.min(r.lunge[1]);
            forward = forward.max(r.lunge[1]);
            dodges += r.sounds.iter().filter(|a| **a == Ask::Hook("ghost.dodge")).count();
            throws += r.sounds.iter().filter(|a| **a == Ask::Hook("ball.throw")).count();
            r.sounds.clear();
        }
        assert!(r.choosing() && flew && back < -0.1 && forward > 0.3, "{back} {forward}");
        assert_eq!((dodges, throws, r.ball, r.lunge), (2, 1, None, [0.; 4]));
        assert_eq!(turn_beats(&[ShowEvent::BallDodged { ball: 4 }], false, "GHOST", true)[0], Beat::Dodge(4));
    }

    /// Cmd_effectivenesssound: super effective, normal and not very effective each their sound; a miss and no effect
    /// none.
    #[test]
    fn a_hit_sounds_as_effective_as_it_was() {
        use show::Effect::*;
        let events = [SuperEffective, Normal, NotVeryEffective, Missed, NoEffect].map(|result| ShowEvent::EffectivenessSound { side: 1, result });
        assert_eq!(hooks(&sounds_of(events.to_vec(), [None, None])), ["hit.super", "hit.normal", "hit.weak"]);
    }

    /// playfaintcry then the faint: the FAINT cry of the Pokemon on that side at its side's pan, then SE_FAINT.
    #[test]
    fn a_faint_cries_low_then_falls() {
        let asked = sounds_of(vec![ShowEvent::PlayFaintCry { side: 1 }, ShowEvent::FaintAnimation { side: 1 }], [None, mon(1, "Pidgey", 0, 20, 0)]);
        assert_eq!(asked, [Ask::Cry { species: "Pidgey".into(), mode: CryMode::Faint, pan: 25, of: Some(1) }, Ask::HookAt("faint", 63)]);
    }

    /// switchinanim: the ball opens, and the Pokemon cries as it comes out (no throw): NORMAL, or WEAK with a status
    /// or an HP bar at half or below (ShouldPlayNormalMonCry).
    #[test]
    fn a_pokemon_sent_out_comes_with_the_ball_and_its_cry() {
        let out = |hp: u16, status: u32| {
            let e = ShowEvent::SwitchInAnim { side: 0, name: "BULBASAUR".into(), species: "Bulbasaur".into(), level: 5, hp, max: 40, status, ball: 4, form: None };
            sounds_of(vec![e], [None, None])
        };
        let cry = |mode| Ask::Cry { species: "Bulbasaur".into(), mode, pan: -25, of: Some(0) };
        assert_eq!(out(40, 0), [Ask::Hook("ball.open"), cry(CryMode::Normal)], "the ball opens, then the cry, and no throw (WS-12)");
        assert_eq!(out(21, 0)[1], cry(CryMode::Normal), "25 of 48 pixels is green");
        assert_eq!(out(20, 0)[1], cry(CryMode::Weak), "24 of 48 pixels is yellow");
        assert_eq!(out(40, 1 << 3)[1], cry(CryMode::Weak), "poisoned");
    }

    /// BUG-e4ce410a: a world battle's opening waits while the field poison's pulse is asked for (on the battle's own step, before the mosaic
    /// has taken it) or playing, as FireRed's Task_BattleStart waits for `!FldEffPoison_IsActive()` (battle_setup.c 192); it begins as soon
    /// as the pulse is over.
    #[test]
    fn a_battle_s_opening_waits_for_the_field_poison_s_pulse() {
        assert!(!opening_may_begin(true, false, true), "the pulse plays first");
        assert!(opening_may_begin(true, false, false), "then the opening begins");
        assert!(!opening_may_begin(true, true, false) && !opening_may_begin(false, false, false), "once, and only for a world battle");
        let mut field = super::super::field_screen::Field::new(0);
        let mosaic = super::super::mosaic::Mosaic::default();
        assert!(!mosaic.active(&field), "no pulse");
        field.poison_fx = true;
        assert!(mosaic.active(&field), "a pulse asked for on the battle's step counts before the mosaic takes it");
    }

    /// The catch: thrown, the Pokemon pulled in, the ball lands; SE_BALL at each shake; the click, or the burst.
    #[test]
    fn the_ball_lands_again_when_firered_s_fall_to_the_ground_does() {
        // pokeball.c SpriteCB_BallThrow_FallToGround, run frame by frame: state 0 falls (data5 += 4 + bounces so far) and plays the landing's sound once data5 reaches 64;
        // state 1 rises (data5 -= 4 + bounces) back to 0.
        let (mut d3, mut d5, mut frame, mut lands) = (0u32, 0i32, 0u32, Vec::new());
        while d3 >> 8 != 4 {
            frame += 1;
            let n = (d3 >> 8) as i32;
            if d3 & 0xFF == 0 {
                d5 += 4 + n;
                if d5 >= 64 {
                    d3 += 0x101;
                    lands.push(frame);
                }
            } else {
                d5 -= 4 + n;
                if d5 <= 0 {
                    d5 = 0;
                    d3 &= 0xFF00;
                }
            }
        }
        assert_eq!(lands.len(), 4);
        for (n, secs) in BOUNCE_AFTER_SECS.iter().enumerate() {
            assert!((secs * 60. - (lands[n + 1] - lands[0]) as f32).abs() < 1e-3, "landing {}", n + 2);
        }
    }

    #[test]
    fn the_catch_s_ball_sounds_at_its_moments() {
        let caught = sounds_of(vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallClick], [None, None]);
        // BL-3203: after the click the catch's fanfare (FireRed's MUS_CAUGHT_INTRO, 55 frames later), before "Gotcha!".
        assert_eq!(hooks(&caught), ["ball.throw", "ball.absorb", "ball.bounce.1", "ball.bounce.2", "ball.bounce.3", "ball.bounce.4", "ball.rock", "ball.rock", "ball.rock", "ball.click", "catch.fanfare"]);
        assert_eq!(firered_native_prototype::sound_hooks::lookup("catch.fanfare"), Some(firered_native_prototype::sound_hooks::Sound::Effect("MUS_CAUGHT_INTRO")));
        let free = sounds_of(vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallBreakOut], [None, None]);
        assert_eq!(hooks(&free), ["ball.throw", "ball.absorb", "ball.bounce.1", "ball.bounce.2", "ball.bounce.3", "ball.bounce.4", "ball.rock", "ball.open"]);
        assert_eq!(hooks(&sounds_of(vec![ShowEvent::ReturnToBall { side: 0, ball: 4 }], [None, None])), ["recall"]);
    }

    /// BUG-4aaecb82: the caught ball darkens at its click as FireRed's SpriteCB_ThrowBall_DoClick darkens it (6/16 toward black on the
    /// click's frame, faded back from 20 frames on), through the real beats; never before the click, and never in a catch that breaks out.
    #[test]
    fn the_caught_ball_darkens_at_its_click_and_is_back_to_its_colour_after() {
        let run = |events: Vec<ShowEvent>| -> Vec<(bool, f32)> {
            let mut p = Player::default();
            p.queue.extend(turn_beats(&events, false, "PIDGEY", true));
            let mut seen = Vec::new();
            for _ in 0..2400 {
                p.step(1. / 60., p.waiting_for_button(), false);
                let clicked = std::mem::take(&mut p.sounds).contains(&Ask::Hook("ball.click"));
                seen.push((clicked, p.ball_shade()));
            }
            seen
        };
        let caught = run(vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallClick]);
        let click = caught.iter().position(|(c, _)| *c).expect("the ball clicks");
        assert!(caught[..click].iter().all(|(_, s)| *s == 0.), "no shade before the click");
        assert_eq!(caught[click].1, 6. / 16., "6/16 toward black on the click's frame");
        assert_eq!(caught[click + 20].1, 6. / 16., "held until the fade back begins");
        let back = click + caught[click..].iter().position(|(_, s)| *s == 0.).expect("the shade is over");
        assert!((back - click) as f32 > 30. && (back - click) as f32 <= 34., "faded back about 33 frames past the click: {}", back - click);
        assert!(caught[click..back].windows(2).all(|w| w[1].1 <= w[0].1), "it only lightens");
        assert!(caught[back..].iter().all(|(_, s)| *s == 0.), "back to its own colour for the rest of the click");
        let free = run(vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallBreakOut]);
        assert!(free.iter().all(|(_, s)| *s == 0.), "a ball that breaks open is never darkened");
        assert_eq!((click_shade(-0.01), click_shade(0.), click_shade(26. / 60.), click_shade(30. / 60.), click_shade(40. / 60.)), (0., 6. / 16., 4. / 16., 2. / 16., 0.));
    }

    /// The stat arrows' sound up or down; the status animations' own sounds (poison six times, 13 frames apart; the
    /// freeze's hail after 17); paralysis none; the level-up fanfare.
    #[test]
    fn stats_statuses_and_the_level_up_ask_for_their_sounds() {
        let stat = |down, plays| ShowEvent::PlayStatChangeAnimation { side: 0, stats: vec![1], down, by_two: false, multiple: false, plays };
        assert_eq!(hooks(&sounds_of(vec![stat(false, true), stat(true, true), stat(true, false)], [None, None])), ["stat.up", "stat.down"]);
        // One stat's change is the same animation launched by playanimation: GROWL's (ATTACK down one: 1 + 22 - 1), SWORDS
        // DANCE's (ATTACK up two: 1 + 39 - 1); an animation that is not the arrows, or with no argument, has no such sound.
        let one = |anim: &str, arg| ShowEvent::PlayAnimation { side: 0, anim: anim.into(), arg };
        let got = sounds_of(vec![one("B_ANIM_STATS_CHANGE", 22), one("B_ANIM_STATS_CHANGE", 39), one("B_ANIM_STATS_CHANGE", 0), one("B_ANIM_SUBSTITUTE_FADE", 22)], [None, None]);
        assert_eq!(hooks(&got), ["stat.down", "stat.up"]);
        let status = |status| hooks(&sounds_of(vec![ShowEvent::StatusAnimation { side: 1, status }], [None, None]));
        assert_eq!(status(1 << 3), ["status.poison"; 6]);
        assert_eq!(status(1 << 7), ["status.poison"; 6], "toxic is poison's animation");
        assert_eq!(status(2), ["status.sleep"]);
        assert!(status(1 << 6).is_empty() && status(1 << 5).len() == 2);
        assert_eq!(status(1 << 4), ["status.burn"]);
        assert_eq!(status(1 << 5), ["status.freeze", "status.freeze.hail"]);
        assert!(status(1 << 6).is_empty(), "Status_Paralysis has no sound");
        assert_eq!(hooks(&sounds_of(vec![ShowEvent::Fanfare { song: "MUS_LEVEL_UP".into() }], [None, None])), ["level.up"]);
        assert_eq!(sounds_of(vec![ShowEvent::Effect { name: "SE_FLEE".into() }], [None, None]), [Ask::Effect("SE_FLEE".into())]);
    }

    /// Every hook the director asks for is in the table, and an ask reaches the sound player as FireRed's sound: a cry
    /// by the kind's internal number at its side's pan.
    #[test]
    fn the_asks_reach_the_sound_player_by_firered_s_numbers() {
        for hook in ["mugshot", "tray.enter", "tray.ball", "tray.empty", "ball.bounce.2", "ball.bounce.3", "ball.bounce.4", "hit.super", "hit.normal", "hit.weak", "faint", "ball.throw", "ball.open", "ball.absorb", "ball.bounce.1", "ball.rock", "ball.click", "recall", "stat.up", "stat.down", "status.sleep", "status.poison", "status.burn", "status.freeze", "status.freeze.hail", "level.up"] {
            assert!(firered_native_prototype::sound_hooks::lookup(hook).is_some(), "{hook}");
        }
        let data = firered_native_prototype::core::Data::source();
        let mut sounds = firered_native_prototype::sound::Sounds::new(None);
        play(&mut sounds, &data, Ask::Cry { species: "Mr_Mime".into(), mode: CryMode::Faint, pan: 25, of: Some(1) }).unwrap();
        play(&mut sounds, &data, Ask::Hook("hit.super")).unwrap();
        use firered_native_prototype::sound::{Request, song_number};
        assert_eq!(
            sounds.requests(),
            [Request::Cry { species: data.ids["SPECIES_MR_MIME"], mode: CryMode::Faint, pan: 25 }, Request::Effect(song_number("SE_SUPER_EFFECTIVE").unwrap())]
        );
    }

    /// A turn that only said these lines.
    fn said(lines: &[&str]) -> Vec<ShowEvent> {
        lines.iter().map(|l| ShowEvent::Line { text: (*l).to_owned(), id: None }).collect()
    }
    fn turn_lines(lines: &[&str], over: bool) -> Vec<Beat> {
        turn_beats(&said(lines), over, "", true)
    }

    /// Plays beats until `Choose` or the end, pressing nothing; returns the lines shown in order.
    fn play_until_choose(p: &mut Player) -> (Vec<String>, Option<Cue>) {
        let mut cue = None;
        for _ in 0..10_000 {
            // A page FireRed's text waits on is passed by the button, as a player does.
            if let Some(c) = p.step(1. / 60., p.waiting_for_button(), false) {
                cue = Some(c);
            }
            if p.choosing() || p.idle() {
                break;
            }
        }
        (p.shown.clone(), cue)
    }

    /// The first battle's OAK, through the real path (the strings of FireRed's table, the opening's beats, the director's
    /// steps): his first talk does not pass by itself, only the button passes a page (one a press); so does every narrated
    /// line whose FireRed string holds a page wait (BL-3226); and the plain lines of a turn ("CHARMANDER used SCRATCH!", the
    /// foe's reply) still pass by themselves, in the quicker time.
    /// BUG-5e1a7c28's second find: between two lines of a battle's opening the box went for a picture. From the first line on it stands.
    #[test]
    fn between_two_lines_of_an_opening_the_box_stands() {
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(None, "Pidgey"), "Charmander", &[]));
        assert!(!p.box_up(), "no line yet: no box in the wipe");
        let (mut said, mut gaps) = (false, 0);
        for n in 0..3600 {
            p.step(1. / 30., n % 60 == 59, false);
            said |= p.showing_line();
            gaps += u32::from(said && !p.showing_line());
            assert!(!said || p.box_up(), "picture {n}: the box went");
        }
        assert!(p.shown.len() >= 2 && gaps > 0, "two lines with a picture between them that holds none: {:?}, {gaps}", p.shown);
    }
    #[test]
    fn oak_waits_for_the_button_and_a_plain_line_does_not() {
        let after = oak_first_battle_start("RED");
        assert!(after.len() >= 7, "FireRed's three strings have seven pages: {after:?}");
        // One string is one printer: every page but each string's last goes on (gText_ForPetesSake, gText_TheTrainerThat, gText_TryBattling).
        let ends: Vec<usize> = ["gText_ForPetesSake", "gText_TheTrainerThat", "gText_TryBattling"]
            .iter()
            .scan(0, |at, id| {
                *at += firered_native_prototype::engine::string_pages(id, "RED").len();
                Some(*at - 1)
            })
            .collect();
        for (i, (page, goes_on)) in after.iter().enumerate() {
            assert_eq!(*goes_on, !ends.contains(&i), "page {i} ({page:?}) goes on in its string exactly when it is not a string's last");
        }
        // The ghost's opening without the SILPH SCOPE is one string of two pages; with it, the unveiling's lines are strings of their own.
        let ghost = start_beats_from(&ghost_opening_lines(false), "Charmander", &[]);
        assert!(ghost.iter().any(|b| matches!(b, Beat::Page(l, true) if l == GHOST_APPEARED)), "{ghost:?}");
        let unveiled = start_beats_from(&ghost_opening_lines(true), "Charmander", &[]);
        assert!(!unveiled.iter().any(|b| matches!(b, Beat::Page(_, true))), "{unveiled:?}");
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(None, "Pidgey"), "Charmander", &after));
        // "Wild PIDGEY appeared!" waits too (its FireRed string holds a page wait): one press passes it.
        for _ in 0..3600 {
            p.step(1. / 60., false, false);
        }
        assert!(p.waiting_for_button() && p.shown == vec!["Wild PIDGEY appeared!".to_string()], "the opening line waits for a press");
        p.step(1. / 60., true, false);
        for _ in 0..3600 {
            p.step(1. / 60., false, false);
        }
        assert!(p.waiting_for_button() && !p.choosing(), "a minute with no button: still on his first page");
        assert_eq!(p.shown.len(), 3);
        assert_eq!(p.shown.last(), Some(&after[0].0));
        p.step(1. / 60., true, false);
        p.step(1. / 60., false, false);
        assert_eq!((p.shown.len(), p.shown.last()), (4, Some(&after[1].0)), "one press, one page");
        // A held button passes no page (FireRed waits for a new press): a minute of holding leaves the same page up.
        for _ in 0..3600 {
            p.step(1. / 60., false, true);
        }
        assert_eq!((p.shown.len(), p.waiting_for_button()), (4, true), "holding the button passes nothing");
        // A narrated line waits as OAK's words do wherever FireRed's own string holds a page break (BL-3226): "fainted!", the
        // experience line, "Got away safely!", the learned move. Nothing passes it by itself, a held button does not, a new
        // press does; the plain line behind it then passes by itself in its time, and the buttons come.
        let said = |id: &str, t: &str| ShowEvent::Line { text: t.into(), id: Some(id.into()) };
        for id in ["STRINGID_ATTACKERFAINTED", "STRINGID_PKMNGAINEDEXP", "STRINGID_GOTAWAYSAFELY", "STRINGID_PKMNLEARNEDMOVE", "STRINGID_ANDELLIPSIS"] {
            assert!(firered_native_prototype::engine::waits_for_button(id), "{id}: FireRed's string holds a page wait");
            let mut w = Player::default();
            w.begin(turn_beats(&[said(id, "a held line"), said("STRINGID_ATTACKMISSED", "a plain line")], false, "PIDGEY", true));
            for _ in 0..3600 {
                w.step(1. / 60., false, false);
            }
            assert!(w.waiting_for_button() && w.shown == vec!["a held line".to_string()], "{id} did not pass by itself");
            for _ in 0..3600 {
                w.step(1. / 60., false, true);
            }
            assert!(w.waiting_for_button() && w.shown.len() == 1, "{id}: holding the button passes nothing");
            w.step(1. / 60., true, false);
            w.step(1. / 60., false, false);
            assert_eq!(w.shown.last().map(String::as_str), Some("a plain line"), "{id}: one press passes it");
            // The plain line (no wait in its string) goes by itself in the quicker time: its 12 letters take 0.9 s + 0.027 s each.
            assert!(!firered_native_prototype::engine::waits_for_button("STRINGID_ATTACKMISSED"));
            for _ in 0..80 {
                w.step(1. / 60., false, false);
            }
            assert!(w.choosing() && !w.waiting_for_button(), "{id}: the plain line passed by itself");
        }
        assert!(firered_native_prototype::engine::waits_for_button("gText_ForPetesSake"), "OAK's own words wait");
        // The opening's own lines wait where FireRed's do (sText_WildPkmnAppeared, sText_Trainer1WantsToBattle), the trainer's
        // "sent out" line does not.
        let waiting = |beats: &[Beat]| beats.iter().filter(|b| matches!(b, Beat::Page(..))).count();
        assert_eq!(waiting(&start_beats("Pidgey", "Charmander")), 1, "Wild PIDGEY appeared!");
        assert_eq!(waiting(&start_beats_from(&opening_lines(Some("RIVAL BLUE"), "Squirtle"), "Charmander", &[])), 1, "would like to battle!");
        // A turn's lines with no string that waits pass on their own to the buttons.
        let line = |t: &str| ShowEvent::Line { text: t.into(), id: None };
        let mut q = Player::default();
        q.begin(turn_beats(&[line("CHARMANDER used SCRATCH!"), line("Wild PIDGEY used TACKLE!")], false, "PIDGEY", true));
        for _ in 0..1200 {
            q.step(1. / 60., false, false);
        }
        assert!(q.choosing() && !q.waiting_for_button());
        assert_eq!(q.shown, vec!["CHARMANDER used SCRATCH!".to_string(), "Wild PIDGEY used TACKLE!".to_string()]);
    }

    /// A trainer's opening showed both name cards over the field, the rings, the pose and the versus shot, neither Pokemon out yet
    /// (BUG-5e1a7b47): FireRed shows a card only once its Pokemon is out.
    #[test]
    fn no_name_card_stands_over_the_opening_before_its_pokemon_is_out() {
        let mut d = Director::default();
        assert!(card_away(&d, true, false, 0, 0.) && card_away(&d, true, false, 1, 0.), "a world battle its director has not begun");
        assert!(!card_away(&d, false, false, 0, 0.), "a flat battle has no opening");
        d.directing = true;
        d.player.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        assert!(card_away(&d, true, false, 0, 0.), "the player's Pokemon is not out yet either");
        assert!(card_away(&d, true, false, 1, 0.));
        d.player.unsent = [false; 4];
        assert!(!card_away(&d, true, false, 0, 0.), "out, its card shows");
        assert!(card_away(&d, true, true, 0, 0.) && !card_away(&d, true, true, 1, 0.), "a scripted battle has no Pokemon of the player's");
        d.player.view = Some(View::Versus);
        assert!(card_away(&d, true, false, 1, 0.), "no card over a trainer's cut");
    }

    /// MISTY's opening with PIKACHU following: it walks in with no ball and no "Go!" line, so nothing marked it as not yet out, and its HP
    /// card stood over the rings and the fire from the wipe's first frame (BUG-5e1a7b47).
    #[test]
    fn a_walking_lead_s_card_stays_away_until_it_walks_in() {
        let mut d = Director { directing: true, ..Default::default() };
        d.player.begin(start_beats_entering(&opening_lines(Some("LEADER MISTY"), "Staryu"), "PIKACHU", &[], true, true));
        assert!(card_away(&d, true, false, 0, 0.), "hidden from the opening's first frame");
        let mut walked = false;
        for _ in 0..20_000 {
            let confirm = d.player.waiting_for_button();
            d.player.step(1. / 60., confirm, false);
            walked |= d.player.walking[0];
            assert!(walked || d.player.unsent[0], "no card ahead of the walk in");
            if d.player.choosing() {
                break;
            }
        }
        assert!(walked && d.player.choosing() && !d.player.unsent[0], "out, its card shows");
    }

    /// Every frame of an opening as (beat, unsent, choosing), stepped as a player passes its pages.
    fn opening_frames(beats: Vec<Beat>, double: bool, files: Option<&'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made>>) -> Vec<(Option<Beat>, [bool; 4], bool, [f32; 4])> {
        let mut p = Player { double, ..Default::default() };
        p.begin(beats);
        p.double = double;
        p.light_files = files;
        p.release = [1.27, 1., 1.];
        p.inside = [1.; 4];
        let mut out = vec![(None, p.unsent, false, p.inside)];
        while !p.choosing() {
            p.step(1. / 60., p.waiting_for_button(), false);
            out.push((p.current.clone(), p.unsent, p.choosing(), p.inside));
            assert!(out.len() < 6000, "the opening ends");
        }
        out
    }
    fn rick() -> Vec<Beat> {
        start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[])
    }
    /// The first frame after the last send-out beat of the opening is over (`stood`).
    fn stood(frames: &[(Option<Beat>, [bool; 4], bool, [f32; 4])]) -> usize {
        1 + frames.iter().rposition(|f| matches!(f.0, Some(Beat::LineOut(_, 0) | Beat::WalkIn(0)))).expect("the player's Pokemon comes out")
    }
    fn cards_in(frames: &[(Option<Beat>, [bool; 4], bool, [f32; 4])], side: usize) -> usize {
        frames.iter().position(|f| !f.1[side]).expect("the card comes in")
    }

    /// The opening's cards (BUG-5e1a7b47, seen wrong twice): each was shown as its send-out BEGAN, the ball still in the hand, and the two a
    /// whole send-out apart. Let's Go shows none until both Pokemon stand, then both in one frame, then the wheel.
    #[test]
    fn a_trainer_s_opening_shows_both_cards_at_once_after_both_stand() {
        let f = opening_frames(rick(), false, None);
        let (own, foe, up) = (cards_in(&f, 0), cards_in(&f, 1), stood(&f));
        assert_eq!(own, foe, "both cards in the same frame");
        assert!((own as i64 - up as i64 - 45).abs() <= 1, "0.75 s after the last one stands: {}", own as i64 - up as i64);
        let wheel = f.iter().position(|x| x.2).unwrap();
        assert!((wheel as i64 - own as i64 - 30).abs() <= 1, "the wheel half a second after: {}", wheel - own);
        assert!(f[..own].iter().all(|x| x.1[0] && x.1[1]), "no card before");
        assert!(f[own..].iter().all(|x| !x.1[0] && !x.1[1]), "and they stay");
    }

    /// One of Let's Go's engine effects is played at its battler with its sound, and ends by itself; without the made file, nothing.
    #[test]
    fn an_engine_effect_plays_at_its_battler_with_its_sound() {
        let made = firered_native_prototype::made_move::Made::parse(
            r#"{"format":1,"move":{"rate":60,"end":40,"steps":[{"at":0,"to":0,"do":"sound","cue":"Play_SE_lvup","waves":["made/sounds/lg-2.wav"]}]},"files":{}}"#,
        )
        .expect("a made-up effect reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("es010", made)].into_iter().collect()));
        let mut p = Player::default();
        p.begin(vec![Beat::Engine(1, "es010"), Beat::Choose]);
        p.light_files = Some(files);
        p.step(1. / 60., false, false);
        let burst = p.burst.as_ref().expect("it plays");
        assert_eq!((burst.move_id.as_str(), burst.side, burst.target), ("es010", 1, 1));
        assert!(p.sounds.iter().any(|s| matches!(s, Ask::Wave(w) if w == "made/sounds/lg-2.wav")), "its own sound");
        for _ in 0..60 {
            p.step(1. / 60., false, false);
        }
        assert!(p.burst.is_none());
        let mut bare = Player::default();
        bare.begin(vec![Beat::Engine(1, "es010"), Beat::Choose]);
        bare.light_files = Some(Box::leak(Box::default()));
        bare.step(1. / 60., false, false);
        assert!(bare.burst.is_none());
    }

    /// Let's Go's level-up effect stands on the Pokemon in the field once its bar is full, ahead of the "grew to" line.
    #[test]
    fn a_level_up_plays_lets_gos_effect_before_its_line() {
        let made = firered_native_prototype::made_move::Made::parse(r#"{"format":1,"move":{"rate":60,"end":40,"steps":[]},"files":{}}"#).expect("a made-up effect reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee002", made)].into_iter().collect()));
        let mut p = Player::default();
        p.begin(vec![Beat::ExpFill { side: 0, from: 0, to: 10, max: 10, level_up: true, stats: None }, Beat::Line("PIDGEY grew to\nLV. 6!".into()), Beat::Choose]);
        // (after begin, which starts the player afresh)
        p.light_files = Some(files);
        let mut steps = 0;
        while p.burst.is_none() && steps < 2000 {
            assert!(!p.showing_line(), "not before the effect");
            p.step(1. / 60., false, false);
            steps += 1;
        }
        let burst = p.burst.as_ref().expect("it plays");
        assert_eq!((burst.move_id.as_str(), burst.side), ("ee002", 0));
        assert!(!p.showing_line());
    }

    /// Let's Go's effect of HP coming back stands at every rise of a bar, but that of a Pokemon's own healing move.
    #[test]
    fn every_heal_but_a_moves_own_plays_lets_gos_effect() {
        let bar = |side, from, to| ShowEvent::HealthBarUpdate { side, from, to, max: 20, plays: true };
        let attack = |side, at_self| ShowEvent::AttackAnimation { side, target: 1 - side, move_id: "MOVE_ABSORB".into(), class: AttackClass::Special, at_self, plays: true, charging: false, turn: 0 };
        let of = |events: &[ShowEvent]| match engine_beat(events, events.len() - 1) {
            Some(Beat::Engine(side, id)) => Some((side, id)),
            _ => None,
        };
        assert_eq!(of(&[bar(1, 5, 9)]), Some((1, "es010")), "an item, WISH, LEECH SEED");
        assert_eq!(of(&[attack(0, false), bar(1, 9, 5), bar(0, 5, 9)]), Some((0, "es010")), "a drain");
        assert_eq!(of(&[attack(1, true), bar(1, 5, 9)]), None, "RECOVER has its own");
        assert_eq!(of(&[attack(0, true), bar(1, 5, 9)]), Some((1, "es010")), "another's move on itself");
        assert_eq!(of(&[bar(1, 9, 5)]), None);
    }

    #[test]
    fn a_trainer_s_cards_wait_for_the_made_lights_too() {
        let made = |appear: u32| {
            firered_native_prototype::made_move::Made::parse(&format!(
                r#"{{"format":1,"marks":{{"land":{},"appear":{appear},"shown":{},"grown":{},"ball_gone":{}}},"move":{{"rate":60,"end":250,"steps":[]}},"files":{{}}}}"#,
                appear - 10, appear + 4, appear + 35, appear + 7
            ))
            .expect("a made-up send-out reads")
        };
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee420", made(151)), ("ee410", made(170))].into_iter().collect()));
        let f = opening_frames(rick(), false, Some(files));
        let card = cards_in(&f, 0).min(cards_in(&f, 1));
        for side in 0..2 {
            assert!(f[..card].iter().filter(|x| x.3[side] == 0.).count() >= 45, "side {side} stands 0.75 s before any card");
        }
    }

    #[test]
    fn the_opening_holds_one_cards_in_beat_before_oak_s_pages_and_the_start_abilities() {
        let beats = start_beats_entering(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[("OAK: Hm!".into(), false)], true, false);
        let at = beats.iter().position(|b| matches!(b, Beat::CardsIn { .. })).expect("a CardsIn beat");
        assert_eq!(beats[at], Beat::CardsIn { wait: 45, hold: 30 });
        assert_eq!(beats.iter().filter(|b| matches!(b, Beat::CardsIn { .. })).count(), 1);
        assert!(matches!(beats[at - 1], Beat::LineOut(_, 0)), "{beats:?}");
        assert!(matches!(beats[at + 1], Beat::Page(..)), "{beats:?}");
        let early = [ShowEvent::Line { text: "GYARADOS's INTIMIDATE cuts\nRATTATA's ATTACK!".into(), id: None }];
        let with = with_start_events(beats.clone(), &early, "WEEDLE");
        assert!(with.iter().position(|b| matches!(b, Beat::CardsIn { .. })).unwrap() < with.len() - beats.len() + at + 1, "the abilities come after: {with:?}");
        let safari = start_beats_entering(&opening_lines(None, "Pidgey"), "", &[], false, false);
        assert!(safari.contains(&Beat::CardsIn { wait: 0, hold: 30 }), "{safari:?}");
    }

    #[test]
    fn a_wild_pokemon_s_card_comes_with_the_player_s() {
        let f = opening_frames(start_beats("Pidgey", "Charmander"), false, None);
        assert!(f[0].1[1], "the wild Pokemon's card waits too");
        let (own, foe, up) = (cards_in(&f, 0), cards_in(&f, 1), stood(&f));
        assert_eq!(own, foe);
        assert!((own as i64 - up as i64 - 45).abs() <= 1, "{}", own as i64 - up as i64);
    }

    #[test]
    fn a_walking_lead_s_card_waits_two_seconds_after_the_walk() {
        let f = opening_frames(start_beats_entering(&opening_lines(Some("LEADER MISTY"), "Staryu"), "PIKACHU", &[], true, true), false, None);
        let (own, up) = (cards_in(&f, 0), stood(&f));
        assert!((own as i64 - up as i64 - 45).abs() <= 1, "{}", own as i64 - up as i64);
    }

    #[test]
    fn a_safari_s_wild_card_comes_as_the_view_settles() {
        let f = opening_frames(start_beats_entering(&opening_lines(None, "Pidgey"), "", &[], false, false), false, None);
        let card = cards_in(&f, 1);
        assert!(f[0].1[1]);
        assert_eq!(f[card].0, Some(Beat::CardsIn { wait: 0, hold: 30 }));
        assert!(!matches!(f[card - 1].0, Some(Beat::CardsIn { .. })), "on that beat's first frame");
        let wheel = f.iter().position(|x| x.2).unwrap();
        assert!((wheel as i64 - card as i64 - 30).abs() <= 1, "{}", wheel - card);
    }

    #[test]
    fn a_double_s_four_cards_come_in_one_frame() {
        let beats = start_beats_from(&opening_lines(Some("TWINS ELI & ANNE"), "Pidgey"), "Charmander and\nRattata", &[]);
        let f = opening_frames(beats, true, None);
        let first = cards_in(&f, 0);
        assert!(f[..first].iter().all(|x| x.1 == [true; 4]), "all four away until then");
        assert_eq!(f[first].1, [false; 4]);
        assert!((first as i64 - stood(&f) as i64 - 45).abs() <= 1, "after the last send-out: {}", first as i64 - stood(&f) as i64);
    }

    /// The rows' moments (Let's Go, seen in its frames): none over the rings, the foe's with its first line, the player's with his own ball.
    #[test]
    fn no_ball_row_over_the_rings_and_the_foe_s_comes_with_the_first_line() {
        let row = crate::party_balls::row_state;
        let mut p = Player::default();
        p.begin(rick());
        p.release = [1.27, 1., 1.];
        p.inside = [1.; 4];
        let mut said = false;
        for _ in 0..6000 {
            p.step(1. / 60., p.waiting_for_button(), false);
            said |= !p.shown.is_empty();
            if !said {
                assert_eq!((row(0, &p), row(1, &p)), (None, None), "{:?}", p.current);
                continue;
            }
            assert_eq!(row(1, &p), Some(6), "the foe's is whole from the first line");
            if p.shown.iter().all(|l| !l.starts_with("Go!")) {
                assert_eq!(row(0, &p), None, "not the player's yet");
            }
            if p.choosing() {
                break;
            }
        }
        assert_eq!((row(0, &p), row(1, &p)), (Some(6), Some(6)));
        p.chosen(vec![Beat::Hp { side: 1, to: 0, max: 20 }, Beat::Gone(1), Beat::Choose]);
        while !p.choosing() {
            p.step(1. / 60., p.waiting_for_button(), false);
            assert_eq!((row(0, &p), row(1, &p)), (Some(6), Some(6)), "whole for the rest of the battle");
        }
    }

    #[test]
    fn the_player_s_row_fills_ball_by_ball_as_his_pokemon_comes_out() {
        use crate::party_balls::{filled, player_balls, row_state, Ball};
        let made = firered_native_prototype::made_move::Made::parse(
            r#"{"format":1,"marks":{"land":160,"appear":170,"shown":174,"grown":205,"ball_gone":177},"move":{"rate":60,"end":250,"steps":[]},"files":{}}"#,
        )
        .expect("a made-up send-out reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee410", made)].into_iter().collect()));
        let mut p = Player::default();
        p.begin(rick());
        p.light_files = Some(files);
        p.release = [1.27, 1., 1.];
        p.inside = [1.; 4];
        // (frames since the row came up, how many it holds)
        let mut seen = Vec::new();
        for _ in 0..6000 {
            p.step(1. / 60., p.waiting_for_button(), false);
            if let Some(n) = row_state(0, &p) {
                seen.push(n);
            }
            if p.choosing() {
                break;
            }
        }
        assert_eq!([seen[0], seen[5], seen[6], seen[18], seen[34], seen[35]], [0, 0, 1, 3, 5, 6], "{:?}", &seen[..40]);
        let three = player_balls(&[(20, 0), (18, 1), (15, 0)]);
        assert_eq!(filled(three, 1), [Ball::Healthy, Ball::Empty, Ball::Empty, Ball::Empty, Ball::Empty, Ball::Empty]);
        assert_eq!(filled(three, 3), three);
        assert_eq!(filled(three, 6)[1], Ball::Status);
    }

    fn kakuna(side: usize) -> BoxMon {
        BoxMon { side, name: "KAKUNA".into(), species: "kakuna".into(), level: 6, hp: 20, max: 20, status: 0, form: None }
    }

    /// Frames of a turn's beats as (beat, unsent) until the buttons.
    fn turn_frames(beats: Vec<Beat>) -> Vec<(Option<Beat>, [bool; 4])> {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.release = [1.27, 1., 1.];
        p.step(1. / 60., false, false);
        p.chosen(beats);
        let mut out = Vec::new();
        for _ in 0..6000 {
            p.step(1. / 60., p.waiting_for_button(), false);
            out.push((p.current.clone(), p.unsent));
            if p.choosing() {
                break;
            }
        }
        out
    }

    /// A send-out in mid battle shows no card while the ball is in the hand (BUG-5e1a7b47): both are back 56 frames after it, and the next
    /// beat starts only then.
    #[test]
    fn a_mid_battle_send_out_hides_both_cards_until_its_pokemon_stands() {
        let f = turn_frames(vec![Beat::SendOut(kakuna(1), 4), Beat::CardsIn { wait: 56, hold: 0 }, Beat::Hp { side: 1, to: 10, max: 20 }, Beat::Choose]);
        let end = 1 + f.iter().rposition(|x| matches!(x.0, Some(Beat::SendOut(..)))).unwrap();
        assert!(f[..end].iter().all(|x| !matches!(x.0, Some(Beat::SendOut(..))) || (x.1[0] && x.1[1])), "none while it comes out");
        let back = f.iter().position(|x| !x.1[1]).unwrap();
        assert!((back as i64 - end as i64 - 56).abs() <= 1, "{}", back as i64 - end as i64);
        // (The bar's beat is over in the step that starts it, so the buttons stand for "the next beat".)
        assert!(!f[back].1[0] && f.iter().position(|x| x.0 == Some(Beat::Choose)).unwrap() >= back);
        let turn = turn_beats(&[ShowEvent::SwitchInAnim { side: 1, name: "KAKUNA".into(), species: "kakuna".into(), level: 6, hp: 20, max: 20, status: 0, ball: 4, form: None }], false, "PIDGEY", true);
        let at = turn.iter().position(|b| matches!(b, Beat::SendOut(..))).unwrap();
        assert_eq!(turn[at + 1], Beat::CardsIn { wait: 56, hold: 0 }, "{turn:?}");
    }

    /// A wild battle's ROAR ends it with the recall: the other side's card stands at the last line.
    #[test]
    fn a_recall_with_nobody_sent_in_takes_that_card_alone() {
        for side in 0..2u8 {
            let f = turn_frames(turn_beats(&[ShowEvent::ReturnToBall { side, ball: 4 }], true, "PIDGEY", true));
            let last = f.last().unwrap().1;
            assert!(last[usize::from(side)] && !last[usize::from(side ^ 1)], "side {side}: {last:?}");
        }
    }

    /// A battle's last Pokemon faints and nobody follows: no card is held away (the fainted one's slides off with `gone`).
    #[test]
    fn a_faint_that_ends_the_battle_holds_no_card_away() {
        for side in 0..2u8 {
            let f = turn_frames(turn_beats(&[ShowEvent::FaintAnimation { side }], true, "PIDGEY", true));
            assert!(f.iter().all(|x| x.1 == [false; 4]), "side {side}");
        }
    }

    #[test]
    fn a_switch_takes_the_cards_at_the_recall_and_brings_them_back_after_the_send_out() {
        let f = turn_frames(vec![Beat::Recall(0, 4), Beat::SendOut(kakuna(0), 4), Beat::CardsIn { wait: 56, hold: 0 }, Beat::Choose]);
        let first = f.iter().position(|x| matches!(x.0, Some(Beat::Recall(..)))).unwrap();
        let back = f.iter().rposition(|x| x.1 == [true; 4]).unwrap() + 1;
        assert!(f[first..back].iter().all(|x| x.1 == [true; 4]), "away from the recall's first frame on");
        assert!(f[back..].iter().all(|x| !x.1[0] && !x.1[1]));
        let end = 1 + f.iter().rposition(|x| matches!(x.0, Some(Beat::SendOut(..)))).unwrap();
        assert!((back as i64 - end as i64 - 56).abs() <= 1, "{}", back as i64 - end as i64);
    }

    /// The card and the ball row of a trainer's Pokemon (owner finds 0.17.1): the foe's card is hidden every frame until its send-out begins; the ball
    /// rows are up only from the opening until the send-outs are over, and again around a later send-out, never in between; a ball is grey only
    /// at or after the faint beat, not while the finishing move's look and the bar's run are still playing.
    #[test]
    fn the_foe_card_and_the_ball_rows_follow_the_send_outs_and_a_ball_greys_with_the_faint() {
        let dt = 1. / 60.;
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        p.release = [1.27, 1., 1.];
        p.inside = [1., 1., 1., 1.];
        // D-575: both rows are up at every moment of a trainer battle (the opening, a turn of moves, a faint, a send-out), so each frame of each
        // phase asks the screen's own rule for the rows and finds both.
        let rows_up = |p: &Player| (0..2).all(|side| crate::party_balls::row_state(side, p) == Some(crate::party_balls::SLOTS));
        assert!(!rows_up(&p) && p.unsent[1], "the opening begins with no rows and no card");
        let (mut frames, mut up) = (0, false);
        while !p.choosing() {
            p.step(dt, p.waiting_for_button(), false);
            frames += 1;
            assert!(frames < 4000, "the opening ends");
            assert!(!up || rows_up(&p), "a row once whole stays up, frame {frames}");
            up |= rows_up(&p);
            // Both cards come in together (the CardsIn beat's own tests).
            assert_eq!(p.unsent[1], p.unsent[0], "the two cards are one, frame {frames}");
        }
        assert!(rows_up(&p), "the rows stay up once the opening's send-outs are over");
        assert!(crate::party_balls::rows(false, Some([crate::party_balls::Ball::Healthy; crate::party_balls::SLOTS]), None).iter().all(Option::is_none), "a wild battle has none");
        // A turn of moves: the foe's box runs down, the rows stay.
        p.chosen(vec![Beat::Hp { side: 1, to: 10, max: 20 }, Beat::Choose]);
        while !p.choosing() {
            p.step(dt, p.waiting_for_button(), false);
            assert!(rows_up(&p), "the rows stay up through a turn of moves");
        }
        // A later send-out of the trainer's next Pokemon: the rows stay up through it.
        let mon = BoxMon { side: 1, name: "KAKUNA".into(), species: "kakuna".into(), level: 6, hp: 20, max: 20, status: 0, form: None };
        p.chosen(vec![Beat::SendOut(mon, 4), Beat::Choose]);
        while !p.choosing() {
            p.step(dt, p.waiting_for_button(), false);
            assert!(rows_up(&p), "the rows stay up through a send-out");
        }
        // The faint: the box runs down to 0 first; the ball is grey only once the faint beat has played.
        p.chosen(vec![Beat::Hp { side: 1, to: 0, max: 20 }, Beat::Gone(1), Beat::Choose]);
        let mut greyed = false;
        for _ in 0..600 {
            let ball = crate::party_balls::active_ball(p.boxes[1].as_ref().map_or(1, |b| b.hp), 0, p.gone[1]);
            assert_eq!(ball == crate::party_balls::Ball::Fainted, p.gone[1], "grey exactly when the faint has played");
            greyed |= ball == crate::party_balls::Ball::Fainted;
            if p.choosing() {
                break;
            }
            p.step(dt, p.waiting_for_button(), false);
        }
        assert!(greyed, "the faint greys its ball");
    }

    /// A trainer's send-out is a throw (BL-3231, BL-3189), through the real path (the opening's beats, the director's steps):
    /// from the line's start its trainer throws, the ball is in the hand until the clip's release time, flies for
    /// FLIGHT_SECS, and the Pokemon stands only once the lid has opened there (Let's Go: the throw, then the landing); the
    /// ball's open sound comes as the ball arrives. A wild battle's foe has no trainer and so no throw.
    #[test]
    fn a_trainer_s_send_out_waits_for_its_throw_and_a_wild_pokemon_has_none() {
        let (red, foe) = (1.27_f32, 1.0_f32);
        let dt = 1. / 60.;
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(Some("BUG CATCHER RICK"), "Weedle"), "Charmander", &[]));
        p.release = [red, foe, foe];
        p.inside = [1., 1., 1., 1.];
        let (mut now, mut began, mut opened, mut next) = (0_f32, None, None, None);
        // The opening's "would like to battle!" waits for the button (BL-3226): pressed as it shows.
        for _ in 0..2000 {
            let before_serial = p.throw_serial;
            p.step(dt, p.waiting_for_button(), false);
            now += dt;
            if before_serial[1] == 0 && p.throw_serial[1] == 1 {
                began = Some(now - dt);
            }
            if p.sounds.iter().any(|a| *a == Ask::Hook("ball.open")) && p.throw_serial[0] == 0 {
                opened = Some(now - began.expect("the ball opens after the throw began"));
            }
            p.sounds.clear();
            let Some(t0) = began else { continue };
            if p.throw_serial[0] == 1 {
                next = Some(now - dt - t0);
                break;
            }
            let t = now - t0;
            let total = foe + FLIGHT_SECS + OPEN_SECS;
            if t < foe - 2. * dt {
                assert_eq!((p.ball, p.ball_hand), (Some(Ball::Held), Some(1)), "in the hand until the release, at {t}");
            } else if t > foe + 2. * dt && t < foe + FLIGHT_SECS - 2. * dt {
                assert!(matches!(p.ball, Some(Ball::Flying(_))), "in the air between the release and the Pokemon's spot, at {t}");
            }
            if t < foe + FLIGHT_SECS - 2. * dt {
                assert_eq!(p.inside[1], 1., "the Pokemon is still in its ball at {t}");
            }
            if t > total + 2. * dt {
                assert_eq!((p.inside[1], p.ball), (0., None), "the Pokemon stands once the lid has opened, at {t}");
            }
        }
        let (opened, next) = (opened.expect("the ball opened"), next.expect("the player's send-out followed"));
        assert!((opened - (foe + FLIGHT_SECS)).abs() < 2. * dt, "the ball opens as it arrives: {opened}");
        assert!(next >= foe + FLIGHT_SECS + OPEN_SECS - dt, "the line stays for the whole throw: {next}");
        assert_eq!(p.send_out_secs(0), red + FLIGHT_SECS + OPEN_SECS);

        // A wild battle: only the player's own send-out is a throw.
        let mut w = Player::default();
        w.begin(start_beats_from(&opening_lines(None, "Pidgey"), "Charmander", &[]));
        w.release = [red, foe, foe];
        w.inside = [1., 0., 1., 0.];
        let (mut foe_ball, mut own_held) = (false, false);
        for _ in 0..2000 {
            w.step(dt, w.waiting_for_button(), false);
            foe_ball |= w.ball.is_some() && w.ball_side == 1;
            own_held |= w.ball == Some(Ball::Held) && w.ball_hand == Some(0);
            if w.choosing() {
                break;
            }
        }
        assert_eq!(w.throw_serial, [1, 0, 0]);
        assert!(own_held && !foe_ball);
    }

    /// The send-out with Let's Go's ball light made (ee420's marks: the ball lands at 140, the burst at 151, the Pokemon at
    /// 155, the ball gone at 158, grown at 185): the burst starts as the ball opens, no ball is drawn from 8 frames on, and the
    /// beat ends as the Pokemon is whole.
    #[test]
    fn a_send_out_with_the_balls_light_opens_in_it_and_loses_its_ball() {
        use firered_native_prototype::made_move::{Anchor, Made};
        let text = serde_json::json!({
            "format": 1,
            "marks": {"land": 140, "appear": 151, "shown": 155, "grown": 185, "ball_gone": 158},
            "move": {"rate": 60, "end": 250, "steps": [
                {"at": 0, "to": 0, "do": "visible", "who": 0, "visible": 0},
                {"at": 155, "to": 155, "do": "visible", "who": 0, "visible": 1},
                {"at": 155, "to": 155, "do": "scale", "who": 0, "scale": [0.01, 0.01, 0.01]},
                {"at": 155, "to": 185, "do": "scale", "who": 0, "scale": [1, 1, 1]}]},
            "files": {}
        });
        let made = Made::parse(&text.to_string())
        .expect("the made-up send-out reads");
        let files: &'static std::collections::HashMap<&'static str, Made> = Box::leak(Box::new([("ee420", made)].into_iter().collect()));
        let dt = 1. / 60.;
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(Some("YOUNGSTER BEN"), "Pidgey"), "Charmander", &[]));
        p.light_files = Some(files);
        // (the cry is of the Pokemon in the box)
        p.boxes[1] = Some(BoxMon { side: 1, name: "PIDGEY".into(), species: "pidgey".into(), level: 6, hp: 20, max: 20, status: 0, form: None });
        let foe = p.release[p.person_of(1)];
        assert!((p.send_out_secs(1) - (foe + FLIGHT_SECS + 34. / 60.)).abs() < 1e-4, "{}", p.send_out_secs(1));
        let opens = foe + FLIGHT_SECS;
        let (mut frames_seen, mut cries, mut opened) = (0, 0, 0);
        let at = |_: usize, _: u32| Anchor { pos: [0.; 3], yaw: 0. };
        for _ in 0..4000 {
            p.step(dt, p.waiting_for_button(), false);
            cries += p.sounds.iter().filter(|s| matches!(s, Ask::Cry { .. })).count();
            opened += p.sounds.iter().filter(|s| matches!(s, Ask::Hook("ball.open"))).count();
            p.sounds.clear();
            if let Some((1, t, _, at_opens)) = p.coming_out() {
                assert!((at_opens - opens).abs() < 1e-4);
                let since = (t - opens) * 60.;
                if since >= 0. && since < 34. {
                    let look = p.look.as_ref().expect("the light is playing");
                    assert_eq!(look.move_id, "ee420");
                    let stage = files["ee420"].stage(files["ee420"].frame(0, look.t), at);
                    assert!((files["ee420"].frame(0, look.t) - (151. + since)).abs() < 1.5, "the burst starts as the ball opens: {since}");
                    if since < 2.5 { assert!(!stage.visible[0] && p.ball.is_some(), "unseen, the ball lies: {since}"); }
                    if (5. ..6.).contains(&since) { assert!(stage.visible[0] && stage.scale[0][0] < 0.05, "tiny: {since} {:?}", stage.scale[0]); }
                    if since >= 8.5 { assert_eq!(p.ball, None, "no ball: {since}"); }
                    frames_seen += 1;
                }
            }
            if p.choosing() { break; }
        }
        assert!(frames_seen > 30, "{frames_seen}");
        assert!(opened >= 1 && cries >= 1);
    }

    /// Made-up returns with the numbers of the recall (ee610: 87 frames, unseen at 36) and of the faint (ee620: 150, unseen at 89).
    fn returns() -> &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> {
        let made = |end: u32, unseen: u32| {
            firered_native_prototype::made_move::Made::parse(&format!(
                r#"{{"format":1,"marks":{{"unseen":{unseen}}},"move":{{"rate":60,"end":{end},"steps":[{{"at":{unseen},"to":{unseen},"do":"visible","who":0,"visible":0}}]}},"files":{{}}}}"#
            ))
            .expect("the made-up return reads")
        };
        Box::leak(Box::new([("ee610", made(87, 36)), ("ee620", made(150, 89))].into_iter().collect()))
    }

    #[test]
    fn a_recall_with_its_light_lasts_as_long_and_takes_the_pokemon_at_its_frame() {
        let dt = 1. / 60.;
        let mut p = Player { light_files: Some(returns()), ..Default::default() };
        p.balls = [4; 4];
        p.chosen(vec![Beat::Recall(1, 4), Beat::Choose]);
        let (mut frames, mut sounds) = (0, 0);
        while frames < 200 && !matches!(p.current, Some(Beat::Choose)) {
            p.step(dt, false, false);
            frames += 1;
            sounds += p.sounds.iter().filter(|s| matches!(s, Ask::Hook("recall"))).count();
            p.sounds.clear();
            assert_eq!(p.ball, None, "no ball is drawn");
            if frames == 20 {
                assert_eq!((p.inside[1], p.look.as_ref().map(|l| l.move_id.as_str())), (0., Some("ee610")));
            }
            if (38..80).contains(&frames) {
                assert_eq!(p.inside[1], 1., "in its ball from frame 36: {frames}");
            }
        }
        assert!((86..=89).contains(&frames), "{frames}");
        assert_eq!((sounds, p.inside[1]), (1, 1.));
    }

    #[test]
    fn a_faint_with_its_light_holds_the_line_until_the_light_is_over() {
        let dt = 1. / 60.;
        // (wild, side, lit)
        for (wild, side, lit) in [(false, 1usize, true), (false, 0, true), (true, 1, false)] {
            let mut p = Player { light_files: Some(returns()), ..Default::default() };
            p.wild = wild;
            p.balls = [4; 4];
            let mut beats = turn_beats(&[ShowEvent::FaintAnimation { side: side as u8 }], false, "", true);
            beats.extend([Beat::Line("fainted!".into()), Beat::Choose]);
            p.chosen(beats);
            let (mut frames, mut gone_at, mut faints, mut recalls, mut played) = (0, None, 0, 0, false);
            while frames < 400 && gone_at.is_none() {
                p.step(dt, false, false);
                frames += 1;
                faints += p.sounds.iter().filter(|s| matches!(s, Ask::HookAt("faint", _))).count();
                recalls += p.sounds.iter().filter(|s| matches!(s, Ask::Hook("recall"))).count();
                p.sounds.clear();
                played |= p.look.as_ref().is_some_and(|l| l.move_id == "ee620");
                if lit && frames == 70 {
                    assert!(p.look.as_ref().is_some_and(|l| l.move_id == "ee620"), "the light is playing");
                }
                assert!(!matches!(p.current, Some(Beat::Line(_))) || p.gone[side], "the line waits for the Pokemon to be gone");
                if p.gone[side] {
                    gone_at = Some(frames);
                }
            }
            let gone_at = gone_at.unwrap_or_else(|| panic!("wild {wild} side {side}: never gone"));
            assert_eq!((played, faints, recalls), (lit, 1, 0), "wild {wild} side {side}: FireRed plays no ball sound at a faint");
            assert_eq!(gone_at >= 149, lit, "wild {wild} side {side}: {gone_at}");
        }
    }

    /// The faint's camera, made up: two frames of a view.
    fn falls_file() -> &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> {
        let made = firered_native_prototype::made_move::Made::parse(
            r#"{"format":1,"marks":{"unseen":89},"move":{"rate":60,"end":150,"steps":[{"at":89,"to":89,"do":"visible","who":0,"visible":0}]},"files":{}}"#,
        )
        .expect("the made-up faint reads");
        let mut made = made;
        made.view = Some(firered_native_prototype::battle_waiting::Clip { fps: 30., position: vec![[0.; 3]; 90], rotation: vec![[0., 0., 0., 1.]; 90], ..Default::default() });
        Box::leak(Box::new([("ee620", made)].into_iter().collect()))
    }

    /// Steps a made-up turn and says, picture by picture, whose faint camera looks and whether any shot of ours is on.
    fn falls(wild: bool, files: Option<&'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made>>, beats: Vec<Beat>) -> (Vec<Option<usize>>, Vec<bool>, Player) {
        let mut p = Player { light_files: files, ..Default::default() };
        p.wild = wild;
        p.balls = [4; 4];
        p.scenes = true;
        p.battle_scenes = firered_native_prototype::big_moments::Scenes::Full;
        p.chosen(beats);
        let (mut views, mut shots) = (Vec::new(), Vec::new());
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            views.push(p.light_view().map(|(side, ..)| side));
            shots.push(p.shot.is_some());
        }
        (views, shots, p)
    }

    fn fall_beats(sides: &[usize]) -> Vec<Beat> {
        // One turn's events: a turn's beats end by asking for the next choice, so two turns' beats in one row would stop after the first.
        let events: Vec<ShowEvent> = sides.iter().map(|side| ShowEvent::FaintAnimation { side: *side as u8 }).collect();
        let mut beats = turn_beats(&events, false, "", true);
        beats.extend([Beat::Line("fainted!".into()), Beat::Choose]);
        beats
    }

    /// How often the view's source changes, and from where to where it is the faller's.
    fn cuts(views: &[Option<usize>]) -> (usize, usize) {
        (views.windows(2).filter(|w| w[0] != w[1]).count() + usize::from(views[0].is_some()), views.iter().filter(|v| v.is_some()).count())
    }

    #[test]
    fn a_faint_has_no_shot_of_ours() {
        for (wild, side) in [(false, 1usize), (false, 0), (true, 1)] {
            let (_, shots, _) = falls(wild, Some(falls_file()), fall_beats(&[side]));
            assert!(!shots.iter().any(|s| *s), "wild {wild} side {side}");
        }
    }

    #[test]
    fn a_fall_is_one_cut_near_and_one_cut_back() {
        for (wild, side) in [(false, 1usize), (false, 0), (true, 1)] {
            let (views, _, p) = falls(wild, Some(falls_file()), fall_beats(&[side]));
            let (changes, long) = cuts(&views);
            assert_eq!(changes, 2, "wild {wild} side {side}: {views:?}");
            assert!(long >= 15 && views.iter().flatten().all(|b| *b == side), "wild {wild} side {side}: {long}");
            assert!(p.gone[side]);
            let (views, _, _) = falls(wild, Some(Box::leak(Box::default())), fall_beats(&[side]));
            assert_eq!(cuts(&views), (0, 0), "wild {wild} side {side}: with no file, no cut");
        }
    }

    #[test]
    fn two_falls_in_a_row_cut_once_between_them() {
        for wild in [false, true] {
            let (views, _, _) = falls(wild, Some(falls_file()), fall_beats(&[1, 3]));
            // (the first fall may already hold the first picture)
            let seen: Vec<usize> = std::iter::once(views[0]).chain(views.windows(2).filter(|w| w[0] != w[1]).map(|w| w[1])).flatten().collect();
            assert_eq!(seen, [1, 3], "wild {wild}: {views:?}");
            assert_eq!(cuts(&views).0, 3, "wild {wild}: one near, one across, one back");
        }
    }

    /// A double's two send-outs each play their own light on their own Pokemon, and each ball is gone 8 frames after its own
    /// opening.
    #[test]
    fn a_doubles_two_send_outs_each_play_their_own_light() {
        let made = firered_native_prototype::made_move::Made::parse(
            r#"{"format":1,"marks":{"land":140,"appear":151,"shown":155,"grown":185,"ball_gone":158},"move":{"rate":60,"end":250,"steps":[]},"files":{}}"#,
        )
        .expect("the made-up send-out reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee420", made)].into_iter().collect()));
        let dt = 1. / 60.;
        let mut p = Player::default();
        let opening = vec!["TWINS ELI & ANNE\nwould like to battle!".to_string(), "TWINS ELI & ANNE sent\nout CLEFAIRY and JIGGLYPUFF!".to_string()];
        p.begin(start_beats_staged(&opening, "PIDGEY and\nPIKACHU", &[], false));
        p.light_files = Some(files);
        p.double = true;
        p.release = [1.27, 1.0, 1.0];
        let mut both = false;
        for _ in 0..4000 {
            p.step(dt, p.waiting_for_button(), false);
            if let (Some(a), Some(b)) = (p.look.as_ref(), p.second_look.as_ref()) {
                both = true;
                assert_eq!((a.move_id.as_str(), b.move_id.as_str()), ("ee420", "ee420"));
                assert_eq!((a.side & 1, b.side & 1), (1, 1));
                assert_ne!(a.side, b.side, "each at its own Pokemon");
                if a.t * 60. > 160. && b.t * 60. > 160. {
                    assert_eq!((p.ball.filter(|_| p.ball_side & 1 == 1), p.second.ball.filter(|_| p.second.side & 1 == 1)), (None, None), "both balls are gone");
                }
            }
            if p.choosing() {
                break;
            }
        }
        assert!(both, "two lights at once");
    }

    /// A move whose made file holds a view (TELEPORT, SELF-DESTRUCT: their camera file) is seen from it while its look plays, under
    /// any BATTLE SCENES row that plays the move at all; one with no view is not.
    #[test]
    fn a_moves_own_view_is_played_for_its_look() {
        use firered_native_prototype::big_moments::Scenes;
        let still = |one: &str| vec![one; 10].join(",");
        let view = format!(r#""view":{{"name":"ew100","fps":60,"avoid":[],"fov":[{}],"position":[{}],"rotation":[{}]}},"#, still("0.5"), still("[0,1,5]"), still("[0,0,0,1]"));
        for (view, seen) in [(view, true), (String::new(), false)] {
            let text = format!(r#"{{"format":1,{view}"move":{{"rate":60,"end":60,"steps":[]}},"files":{{}}}}"#);
            let made = firered_native_prototype::made_move::Made::parse(&text).expect("the made-up move reads");
            let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("MOVE_TELEPORT", made)].into_iter().collect()));
            let mut p = Player { light_files: Some(files), ..Default::default() };
            (p.scenes, p.battle_scenes) = (true, Scenes::Plain);
            p.chosen(vec![Beat::MoveLook { side: 1, target: 1, move_id: "MOVE_TELEPORT".into(), class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 }, Beat::Choose]);
            p.step(1. / 60., false, false);
            assert!(p.look.is_some());
            assert_eq!(p.light_view().map(|(side, ..)| side), seen.then_some(1));
            assert_eq!(p.moves_view(), seen);
            p.look.as_mut().expect("the look plays").t = 11. / 60.;
            assert!(p.light_view().is_none(), "past the view's last frame");
        }
    }

    /// BATTLE SCENES below FULL: the light of a return plays and its own camera is not taken.
    #[test]
    fn a_returns_camera_is_taken_only_under_the_full_battle_scenes_row() {
        use firered_native_prototype::big_moments::Scenes;
        // (a view as long as the file's: past its last frame there is none, and home is back)
        let still = |one: &str| vec![one; 87].join(",");
        let text = format!(
            r#"{{"format":1,"marks":{{"unseen":36}},"view":{{"name":"ee610","fps":60,"avoid":[],"fov":[{}],"position":[{}],"rotation":[{}]}},"move":{{"rate":60,"end":87,"steps":[]}},"files":{{}}}}"#,
            still("0.5"), still("[0,1,5]"), still("[0,0,0,1]")
        );
        let made = firered_native_prototype::made_move::Made::parse(&text)
        .expect("the made-up recall reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee610", made)].into_iter().collect()));
        for (row, taken) in [(Scenes::Full, true), (Scenes::Plain, false), (Scenes::Off, false)] {
            let mut p = Player { light_files: Some(files), ..Default::default() };
            p.scenes = true;
            p.battle_scenes = row;
            p.balls = [4; 4];
            p.chosen(vec![Beat::Recall(1, 4), Beat::Choose]);
            for _ in 0..5 {
                p.step(1. / 60., false, false);
            }
            assert!(p.look.as_ref().is_some_and(|l| l.move_id == "ee610"), "{row:?}: the light plays");
            assert_eq!(p.light_view().is_some(), taken, "{row:?}");
        }
    }

    /// In mid battle the trainer's hand and throw stay as they are; the light (ee630: the ball lands at 50, the burst at 60)
    /// begins as the ball lands, the ball lies until the burst, and the beat ends as the Pokemon is whole.
    #[test]
    fn a_mid_battle_send_out_keeps_the_throw_and_lights_from_the_landing() {
        let made = firered_native_prototype::made_move::Made::parse(
            r#"{"format":1,"marks":{"land":50,"appear":60,"shown":65,"grown":95,"ball_gone":67},"move":{"rate":60,"end":150,"steps":[]},"files":{}}"#,
        )
        .expect("the made-up send-out reads");
        let files: &'static std::collections::HashMap<&'static str, firered_native_prototype::made_move::Made> = Box::leak(Box::new([("ee630", made)].into_iter().collect()));
        let dt = 1. / 60.;
        let mut p = Player { light_files: Some(files), ..Default::default() };
        p.release = [1.27, 1.0, 1.0];
        let mon = BoxMon { side: 1, name: "KAKUNA".into(), species: "kakuna".into(), level: 6, hp: 20, max: 20, status: 0, form: None };
        p.chosen(vec![Beat::SendOut(mon, 4), Beat::Choose]);
        let release = p.release[p.person_of(1)];
        let lands = release + FLIGHT_SECS;
        let (mut flew, mut lay) = (false, false);
        for _ in 0..600 {
            p.step(dt, false, false);
            let Some((_, t, _, opens)) = p.coming_out() else { break };
            assert!((opens - (lands + 10. / 60.)).abs() < 1e-4, "{opens}");
            assert!((p.send_out_secs(1) - (lands + 45. / 60.)).abs() < 1e-4);
            if t < lands - dt {
                assert!(p.look.is_none(), "the throw is our own: {t}");
                flew |= matches!(p.ball, Some(Ball::Flying(_)));
            } else if t > lands + dt && t < opens - dt {
                let look = p.look.as_ref().expect("the light began at the landing");
                assert_eq!(look.move_id, "ee630");
                assert!((look.t * 60. - (50. + (t - lands) * 60.)).abs() < 1.5, "from the landing's frame: {}", look.t * 60.);
                lay |= matches!(p.ball, Some(Ball::Opening(o)) if o == 0.);
            }
        }
        assert!(flew && lay);
    }

    /// R-2 D-9: a double's opening sends both Pokemon of a side out together (FireRed's Task_StartSendOutAnim sends both flanks, battle_controller_opponent.c
    /// 1653-1671), through the real path (the opening's beats, the director's steps): the foe's pair, then the player's. Two balls fly at
    /// once from the person's hands (the second foe person throws the right one, else the first), the two Pokemon stand at the same
    /// moment, each is out of the way of the other's slot, and the line names both.
    #[test]
    fn a_doubles_opening_brings_both_pokemon_of_a_side_out_together() {
        let dt = 1. / 60.;
        for second_person in [true, false] {
            let opening = vec!["TWINS ELI & ANNE\nwould like to battle!".to_string(), "TWINS ELI & ANNE sent\nout CLEFAIRY and JIGGLYPUFF!".to_string()];
            let mut p = Player::default();
            p.begin(start_beats_staged(&opening, "PIDGEY and\nPIKACHU", &[], false));
            p.double = true;
            p.second_person = second_person;
            p.release = [1.27, 1.0, 1.0];
            p.inside = [1., 1., 1., 1.];
            let (mut both_flying, mut stood, mut hands) = (false, [[None::<u32>; 4]; 1], Vec::new());
            let mut n = 0_u32;
            while !p.choosing() && n < 4000 {
                p.step(dt, p.waiting_for_button(), false);
                n += 1;
                if let (Some(Ball::Flying(_)), Some(Ball::Flying(_))) = (p.ball, p.second.ball) {
                    both_flying = true;
                    hands.push((p.ball_side, p.ball_hand, p.second.side, p.second.hand));
                }
                for b in 0..4 {
                    if p.inside[b] == 0. && stood[0][b].is_none() && p.shown.len() > 1 {
                        stood[0][b] = Some(n);
                    }
                }
            }
            assert!(p.choosing());
            assert!(both_flying, "two balls in the air at once (second person {second_person})");
            let hand_of_right = if second_person { Some(2) } else { Some(1) };
            assert!(hands.contains(&(1, Some(1), 3, hand_of_right)), "the foe's left ball from the first person, its right from {hand_of_right:?}: {:?}", hands.iter().take(3).collect::<Vec<_>>());
            assert!(hands.contains(&(0, Some(0), 2, Some(0))), "the player's two balls from RED");
            let stood = stood[0];
            assert!(stood.iter().all(Option::is_some), "all four stand: {stood:?}");
            assert_eq!(stood[1], stood[3], "the foe's two come out at the same moment");
            assert_eq!(stood[0], stood[2], "the player's two come out at the same moment");
            assert!(p.shown.iter().any(|l| l == "Go! PIDGEY and\nPIKACHU!"), "{:?}", p.shown);
            // Each person's throw began once for its Pokemon: the second foe person throws only when there is one.
            assert_eq!(p.throw_serial[2] > 0, second_person);
            assert_eq!(p.second.ball, None);
        }
    }

    /// A press during a send-out's line (its throw) does not shorten it, and a timed wait is not passed by a press (D-462).
    #[test]
    fn a_press_does_not_cut_a_send_out_line_or_a_timed_wait() {
        let secs = |beats: Vec<Beat>, press_at: u32| {
            let mut p = Player::default();
            p.begin(beats);
            p.release = [1.27, 1.27, 1.27];
            p.inside = [1., 1., 1., 1.];
            let mut n = 0;
            while !p.idle() && n < 10_000 {
                p.step(1. / 60., n == press_at, false);
                n += 1;
            }
            n
        };
        let line = || vec![Beat::LineOut("Go! PIDGEY!".into(), 0)];
        assert_eq!(secs(line(), 20), secs(line(), u32::MAX), "a press in the throw");
        let mut p = Player::default();
        p.begin(vec![Beat::Wait(2.), Beat::Choose]);
        let mut n = 0;
        while !p.choosing() && n < 10_000 {
            p.step(1. / 60., n == 20, false);
            n += 1;
        }
        assert!(n > 110, "a press does not pass a timed wait: {n}");
    }

    /// A held button changes no beat's length (D-462): a send-out, and a press does not skip it.
    #[test]
    fn holding_changes_no_beat_and_a_press_does_not_skip_a_send_out() {
        let mon = BoxMon { side: 0, name: "TWIN".into(), species: "bulbasaur".into(), level: 5, hp: 19, max: 19, status: 0, form: None };
        let steps = |held: bool, press: bool| {
            let mut p = Player::default();
            p.begin(vec![Beat::SendOut(mon.clone(), 4)]);
            p.release = [1.27, 1.27, 1.27];
            let mut n = 0;
            while !p.idle() && n < 10_000 {
                p.step(1. / 60., press && n == 30, held);
                n += 1;
            }
            n
        };
        let (plain, held, pressed) = (steps(false, false), steps(true, false), steps(false, true));
        assert!(plain as f32 / 60. >= 1.27 + FLIGHT_SECS + OPEN_SECS - 0.05, "{plain}");
        assert_eq!(held, plain, "held changes no beat's length");
        assert_eq!(pressed, plain, "a press does not skip it");
    }

    /// The experience bar, the wait and a line run at their own pace whatever is held (the run button from the field, A or B).
    #[test]
    fn a_held_button_changes_no_beat_s_length_in_a_whole_wild_turn() {
        let beats = || vec![
            Beat::Line("Wild PIDGEY fainted!".into()),
            Beat::ExpFill { side: 0, from: 10, to: 60, max: 100, level_up: false, stats: None },
            Beat::Wait(1.),
            Beat::Choose,
        ];
        let secs = |held: bool, press_first: bool| {
            let mut p = Player::default();
            p.begin(beats());
            let mut n = 0;
            while !p.choosing() && n < 20_000 {
                p.step(1. / 60., press_first && n == 3, held);
                n += 1;
            }
            n
        };
        let plain = secs(false, false);
        assert_eq!(secs(true, false), plain, "the run button held from the start");
        assert_eq!(secs(true, true), secs(false, true), "a press passes the line, the rest runs as it does");
    }

    /// A catch's throw is RED's own throw: the ball stays closed in his hand until the Throw clip's release frame, then flies.
    #[test]
    fn a_catch_throw_leaves_the_hand_at_the_release_frame() {
        let mut p = Player::default();
        p.begin(vec![Beat::Throw(4), Beat::Choose]);
        p.release = [1.27, 1.0, 1.0];
        let (mut held_until, mut flying_from) = (None, None);
        for n in 0..300 {
            p.step(1. / 60., false, false);
            let t = (n + 1) as f32 / 60.;
            match p.ball {
                Some(Ball::Held) => held_until = Some(t),
                Some(Ball::Flying(_)) if flying_from.is_none() => flying_from = Some(t),
                _ => {}
            }
        }
        let (held, flying) = (held_until.expect("held in the hand"), flying_from.expect("flies"));
        assert!(held >= 1.27 - 0.05 && flying <= 1.27 + 0.05 && p.ball_hand == Some(0), "held to {held:.2}, flying from {flying:.2}");
    }

    /// FireRed's openings: a trainer's two lines (sText_Trainer1WantsToBattle, sText_Trainer1SentOutPkmn), then
    /// "Go! {mon}!", then (the first battle) OAK's pages, then the buttons; a wild one says "Wild {mon} appeared!".
    #[test]
    fn the_opening_is_firered_s() {
        let opening = opening_lines(Some("RIVAL BLUE"), "Squirtle");
        assert_eq!(opening, vec!["RIVAL BLUE\nwould like to battle!".to_string(), "RIVAL BLUE sent\nout SQUIRTLE!".to_string()]);
        let after = oak_first_battle_start("RED");
        let mut p = Player::default();
        p.begin(start_beats_from(&opening, "Charmander", &after));
        let (shown, _) = play_until_choose(&mut p);
        assert_eq!(&shown[..3], &[opening[0].clone(), opening[1].clone(), "Go! CHARMANDER!".to_string()]);
        assert_eq!(shown[3], "OAK: Oh, for Pete's sake…\nSo pushy, as always.");
        assert_eq!(shown[4], "RED.");
        assert_eq!(shown.len(), 3 + after.len());
        assert_eq!(opening_lines(None, "pidgey"), vec!["Wild PIDGEY appeared!".to_string()]);
    }

    /// BL-3233 changes this test (it counted two flashes and a fade to black, 2.6 s untouched): the start is the rings, the
    /// smear and the white over the field, then the white fades off (0.7 + 0.7 + 0.4 + 0.3 s) and the lines follow.
    #[test]
    fn the_start_plays_its_effects_and_lines_then_waits_for_a_choice() {
        let mut p = Player::default();
        p.begin(start_beats("Pidgey", "Charmander"));
        let mut saw_white = false;
        let mut secs = 0.;
        while !p.choosing() {
            // "Wild PIDGEY appeared!" waits for the button (its FireRed string holds a page wait): pressed as soon as it shows.
            p.step(1. / 60., p.waiting_for_button(), false);
            saw_white |= p.white > 0.99;
            secs += 1. / 60.;
            assert!(secs < 8., "the start never reached the buttons");
        }
        assert!(saw_white);
        assert_eq!(p.shown, vec!["Wild PIDGEY appeared!".to_string(), "Go! CHARMANDER!".to_string()]);
        // The cards come 0.75 s after the Pokemon stands and the buttons 0.5 s after them (BUG-5e1a7b47): 1.25 s of the whole.
        assert!(secs > 3.7 && secs < 4.45, "start took {secs:.2} s");
        assert_eq!((p.black, p.white, p.fx), (0., 0., None));
    }

    /// BL-3233 with #240: the versus shot holds exactly until the press that passes "X would like to battle!", then the close
    /// shot begins with "X sent out Y!"; a send-out later in the battle (a replacement or a switch) stays in the main view.
    #[test]
    fn the_versus_shot_holds_until_the_press_and_a_later_send_out_stays_in_the_main_view() {
        let dt = 1. / 60.;
        let rick = opening_lines(Some("BUG CATCHER RICK"), "Weedle");
        let mut p = Player::default();
        p.begin(start_beats_from(&rick, "Charmander", &[]));
        p.release = [1.27, 1.0, 1.0];
        p.inside = [1., 1., 1., 1.];
        while p.view != Some(View::Versus) {
            p.step(dt, false, false);
        }
        // Up and waiting: ten seconds without a press change nothing (a held button passes nothing either).
        for i in 0..600 {
            p.step(dt, false, i % 2 == 0);
            assert!(p.view == Some(View::Versus) && p.waiting_for_button() && p.line() == Some(rick[0].as_str()), "at {i}");
        }
        p.step(dt, true, false);
        p.step(dt, false, false);
        assert_eq!((p.view, p.line()), (Some(View::Close), Some(rick[1].as_str())), "the press passes the line and the close shot begins");
        while !p.choosing() {
            p.step(dt, p.waiting_for_button(), false);
        }
        assert_eq!(p.view, Some(View::Main));
        // The foe's next Pokemon (a send-out in a later turn) is no opening: no close or mid shot.
        let mon = BoxMon { side: 1, name: "KAKUNA".into(), species: "kakuna".into(), level: 6, hp: 20, max: 20, status: 0, form: None };
        p.chosen(vec![Beat::SendOut(mon, 4), Beat::Choose]);
        while !p.choosing() {
            p.step(dt, p.waiting_for_button(), false);
            assert_eq!(p.view, Some(View::Main));
        }
    }

    // A trainer's opening has the party balls' sounds ahead of its rings (with_party_tray): the rings are still the field's,
    // or the stage is drawn under them before its ground is there (the pale sky the owner saw, 12-24).
    #[test]
    fn a_trainers_rings_stand_over_the_field_though_the_party_balls_sound_first() {
        let lines = opening_lines(Some("BROCK"), "PIDGEY");
        let mut d = Director::default();
        d.player.begin(with_party_tray(start_beats_staged(&lines, "BULBASAUR", &[], true), 1, 2));
        d.directing = true;
        assert!(d.player.over_field, "the rings are drawn over the battle's stage");
        assert!(!d.covered(), "the battle is laid on the world before the opening has covered the screen");
    }

    /// BL-3233, through the director's real path: a trainer's battle plays the rings, the smear and the white over the field
    /// (the stage's camera waits), the wipe with the foe's trainer in its pose, the versus shot with the first line, the close
    /// shot as the second begins, the mid shot as the ball leaves the hand, then the main view as the Pokemon lands. A wild
    /// battle fades the white off to the main view with no versus shot. Holding hurries nothing and passes no waiting page.
    #[test]
    fn a_battle_starts_as_let_s_go_starts_it() {
        let dt = 1. / 60.;
        let release = [1.27_f32, 1.0];
        let run = |opening: Vec<String>, held: bool| {
            let mut p = Player::default();
            p.begin(start_beats_from(&opening, "Charmander", &[]));
            p.release = [release[0], release[1], release[1]];
            p.inside = [1., 1., 1., 1.];
            let (mut fx, mut views, mut secs, mut first_line) = (Vec::<Fx>::new(), Vec::<(View, Option<String>, f32)>::new(), 0., None);
            let (mut field_until_white, mut stage_camera_early, mut posed_with_wipe) = (true, false, false);
            while !p.choosing() && secs < 20. {
                // The first line waits for the button (#240): pressed as soon as it shows, as the hidden cases do.
                p.step(dt, p.waiting_for_button(), held);
                secs += dt;
                if let Some((f, _)) = p.fx {
                    if fx.last() != Some(&f) {
                        fx.push(f);
                    }
                    // The camera is on the field until the white is whole.
                    if matches!(f, Fx::Rings | Fx::Smear) && !p.over_field {
                        stage_camera_early = true;
                    }
                    if f == Fx::Wipe {
                        field_until_white = field_until_white && !p.over_field;
                        posed_with_wipe |= p.pose && p.view == Some(View::Pose);
                    }
                }
                if first_line.is_none() && p.showing_line() {
                    first_line = Some(secs);
                }
                if let Some(v) = p.view {
                    if views.last().map(|(l, ..)| *l) != Some(v) {
                        views.push((v, p.line().map(str::to_owned), p.throw_t[1].unwrap_or(0.)));
                    }
                }
            }
            assert!(p.choosing(), "the opening reached its buttons");
            assert!(!stage_camera_early && field_until_white && !p.over_field, "the stage's camera waits for the white");
            (fx, views, first_line.expect("a line"), posed_with_wipe)
        };
        let rick = opening_lines(Some("BUG CATCHER RICK"), "Weedle");
        let (fx, views, first, posed) = run(rick.clone(), false);
        assert_eq!(fx, [Fx::Rings, Fx::Smear, Fx::White, Fx::Wipe]);
        assert!(posed, "the foe's trainer is in its pose as the white is drawn off");
        let order: Vec<View> = views.iter().map(|(v, ..)| *v).collect();
        assert_eq!(order, [View::Pose, View::Versus, View::Close, View::Mid, View::Main]);
        assert_eq!(views[1].1.as_deref(), Some(rick[0].as_str()), "the versus shot is up with 'would like to battle!'");
        assert_eq!(views[2].1.as_deref(), Some(rick[1].as_str()), "the close shot begins with 'sent out'");
        assert!((views[3].2 - release[1]).abs() < 0.05, "the mid shot cuts at the throw's release: {}", views[3].2);
        // Rings 0.7, smear 0.7, white 0.4, wipe 0.5 before the first line.
        assert!((2.3..2.4).contains(&first), "a trainer's opening effects took {first:.2} s");
        let (_, held_views, held_first, _) = run(rick.clone(), true);
        // A button already down when the battle began hurries nothing: the opening's shots are never hurried.
        assert!((held_first - first).abs() < 0.1, "held {held_first:.2} s against {first:.2} s");
        // The send-out's line runs its own time held or not: the wipe's pose and the versus shot are shown, and the main view ends it.
        let held_order: Vec<View> = held_views.iter().map(|(v, ..)| *v).collect();
        assert!(held_order.starts_with(&[View::Pose, View::Versus]) && held_order.last() == Some(&View::Main), "{held_order:?}");

        let (fx, views, first, _) = run(opening_lines(None, "Pidgey"), false);
        assert_eq!(fx, [Fx::Rings, Fx::Smear, Fx::White, Fx::WhiteFade]);
        assert_eq!(views.iter().map(|(v, ..)| *v).collect::<Vec<_>>(), [View::Main], "nobody to face: no versus shot");
        assert!((2.1..2.2).contains(&first), "a wild opening's effects took {first:.2} s");

        // A page that waits for its button is not passed by a held one, in the opening's own beats (any page of it).
        let mut p = Player::default();
        p.begin(start_beats_from(&opening_lines(None, "Pidgey"), "Charmander", &[("a page".to_string(), false)]));
        for _ in 0..600 {
            p.step(dt, false, true);
        }
        assert!(p.waiting_for_button(), "held does not pass a waiting page");
    }

    #[test]
    fn confirm_skips_exactly_one_line_and_holding_runs_through() {
        let mut p = Player::default();
        p.begin(turn_lines(&["A", "B", "C"], false));
        p.step(0.01, false, false);
        assert_eq!(p.shown, vec!["A"]);
        p.step(0.01, true, true); // confirm: A is done
        p.step(0.01, false, false); // B starts
        assert_eq!(p.shown, vec!["A", "B"]);
        assert!(!p.choosing());
        // Holding confirm passes nothing: each line stays its own time, then the buttons.
        let mut frames = 0;
        while !p.choosing() {
            p.step(1. / 60., false, true);
            frames += 1;
            assert!(frames < 2000);
        }
        assert_eq!(p.shown, vec!["A", "B", "C"]);
        // The start with confirm held: the opening runs its own time (D-462: a held button hurries no beat).
        let mut s = Player::default();
        s.begin(start_beats("Rattata", "Bulbasaur"));
        let mut secs = 0.;
        while !s.choosing() {
            s.step(1. / 60., s.waiting_for_button(), true);
            secs += 1. / 60.;
        }
        assert!(secs > 2.0, "a button already down at the start hurries nothing: {secs:.2} s");
    }

    /// The follower walks in from the player's own side (BUG-5e1a7b52: it started 2.2 m toward the foe and slid back, its face to the foe):
    /// all the way it only comes nearer the foe, and it never passes into RED.
    #[test]
    fn a_follower_walks_in_from_reds_side_toward_the_foe_and_clear_of_red() {
        use super::super::battle_stage::Layout;
        for double in [false, true] {
            let layout = Layout { double, ..Layout::default() };
            let red = layout.person(0);
            for &(b, side) in if double { &[(0, 0), (2, 0), (1, 1), (3, 1)][..] } else { &[(0, 0), (1, 1)][..] } {
                let (spot, foe) = (layout.battler(b), layout.battler(1 - side));
                let mut last = f32::MAX;
                for step in 0..=60 {
                    let at = spot + walk_in_off(double, side, b, step as f32 / 60.);
                    let far = (at - foe).xz().length();
                    assert!(far < last, "double {double}, battler {b}, step {step}: it walks away from the foe ({far:.2} after {last:.2})");
                    last = far;
                    assert!((at - red).xz().length() >= 0.6, "double {double}, battler {b}, step {step}: inside RED");
                }
                let start = spot + walk_in_off(double, side, b, 0.);
                // (BUG-5e1a7b90: the player's starts beside RED, where it stood with him; it started behind its own spot)
                if side == 0 {
                    assert!((start - red).xz().length() <= 1., "double {double}, battler {b} starts {start}, more than a cell from RED");
                } else {
                    assert!((start - spot).distance(Vec3::new(-0.7, 0., -1.8)) < 1e-4, "side {side} starts {start}, behind its own spot");
                }
                assert_eq!(walk_in_off(double, side, b, 1.), Vec3::ZERO, "it ends on its spot");
            }
        }
    }

    /// BUG-5e1a7b90: the follower was held undrawn through the opening and appeared in an empty spot when its walk began.
    #[test]
    fn a_following_lead_is_drawn_beside_red_from_the_first_frame() {
        use super::super::battle_stage::Layout;
        for double in [false, true] {
            let layout = Layout { double, ..Layout::default() };
            let mut p = Player { double, ..Default::default() };
            p.begin(start_beats_entering(&opening_lines(None, "Pidgey"), "PIKACHU", &[], false, true));
            (p.double, p.inside) = (double, [1.; 4]);
            p.await_walk_in();
            assert_eq!(p.inside[0], 0., "drawn");
            let first = layout.battler(0) + p.enter[0];
            assert!((first - layout.person(0)).xz().length() <= 1., "double {double}: first drawn at {first}, more than a cell from RED");
            while !p.walking[0] {
                p.step(1. / 60., p.waiting_for_button(), false);
                assert_eq!(p.inside[0], 0., "never taken out of view ahead of its walk");
                assert!(!p.choosing(), "it walks in ahead of the buttons");
            }
            let walked = layout.battler(0) + p.enter[0];
            assert!(walked.distance(first) < 0.1, "double {double}: the walk begins where it stood, not at {walked}");
        }
        // One that is thrown stays in its ball.
        let mut q = Player::default();
        q.begin(start_beats_entering(&opening_lines(None, "Pidgey"), "PIKACHU", &[], false, false));
        q.inside = [1.; 4];
        q.await_walk_in();
        assert_eq!((q.inside[0], q.enter[0]), (1., Vec3::ZERO));
    }

    /// The follower beside the player that fights first walks into its place: no ball is ever drawn for it, no "Go!" line is said, its
    /// walking clip plays and it ends standing in its place (lunge 0) before the buttons; the others' openings keep their ball.
    #[test]
    fn a_following_lead_walks_in_with_no_ball_and_the_others_are_thrown() {
        let opening = opening_lines(None, "Pidgey");
        let mut p = Player::default();
        p.begin(start_beats_entering(&opening, "BULBASAUR", &[], false, true));
        let (mut ball, mut walked, mut said_go) = (false, false, false);
        for _ in 0..20_000 {
            p.step(1. / 60., p.waiting_for_button(), false);
            ball |= p.ball.is_some();
            walked |= p.walking[0];
            said_go |= p.shown.iter().any(|l| l.starts_with("Go!"));
            if p.choosing() {
                break;
            }
        }
        assert!(p.choosing() && !ball && walked && !said_go, "ball {ball} walked {walked} go {said_go}");
        assert!(p.enter[0] == Vec3::ZERO && p.lunge[0] == 0. && !p.walking[0] && p.inside[0] == 0., "it stands in its place");
        // Not following: the usual throw.
        let mut q = Player::default();
        q.begin(start_beats_entering(&opening, "BULBASAUR", &[], false, false));
        let mut ball = false;
        for _ in 0..20_000 {
            q.step(1. / 60., q.waiting_for_button(), false);
            ball |= q.ball.is_some();
            if q.choosing() {
                break;
            }
        }
        assert!(ball, "the lead is thrown from a ball as always");
    }

    /// The follower that is first in the party goes into no ball and comes out of none, of any size: GYARADOS (too tall for a doorway, so
    /// put away indoors) and PIKACHU both start a battle through the real chain (the follower's table, the entrance rule, the ball pop,
    /// the director's opening) with no ball drawn in the field or on the stage, no "Go!" line, a walk in, in a single and in a double battle.
    #[test]
    fn the_first_follower_of_any_size_enters_a_battle_with_no_ball() {
        use firered_native_prototype::follower::{entrance, hidden, Entrance, Pop, Scene};
        let mon = firered_native_prototype::core::Pokemon {
            species: 7, personality: 1, ot_id: 1, experience: 0, level: 5, ivs: [0; 6], evs: [0; 6], stats: [20; 6], hp: 20, moves: [33, 0, 0, 0], pp: [35, 0, 0, 0],
            ot_female: false, pp_bonuses: 0, friendship: 70, ability_num: 0, held_item: 0, status: 0, poke_ball: 4, nickname: None, ot_name: None, mail: None, owed_moves: Vec::new(),
            forgotten: Vec::new(), form: 0, met_place: None, follows: true, size: firered_native_prototype::size::average(), pokerus: 0, conditions: [0; 5], is_egg: false,
        };
        for (name, key, height, inside, double) in [("PIKACHU", "025", 0.4, false, false), ("GYARADOS", "130", 6.5, true, false), ("GYARADOS", "130", 6.5, false, true), ("PIKACHU", "025", 0.4, true, true)] {
            let scene = Scene { rule: true, mon: Some(&mon), model: true, height, inside, mount: None, scripted: false, battle: false };
            let asked = hidden(&scene);
            let drawn = asked.is_none();
            let out = drawn || matches!(asked, Some(firered_native_prototype::follower::Hidden::TooTallIndoors));
            let enters = entrance(out, Some(0), 0);
            assert_eq!(enters, Entrance::WalksIn, "{name}");
            // The field's ball pop through the battle's start: never a ball, drawn whole while the swirl shows the field.
            let mut pop = Pop::default();
            let want = drawn.then_some(key);
            for _ in 0..30 {
                pop.step(want, false, false, 1. / 60.);
            }
            let mut ball_in_field = false;
            for _ in 0..120 {
                let look = pop.step(want, true, true, 1. / 60.);
                ball_in_field |= look.is_some_and(|l| l.ball.is_some() || (drawn && l.size < 1.));
            }
            assert!(!ball_in_field, "{name}: no ball in the field");
            // The director's opening.
            let own = if double { format!("{name} and
RATTATA") } else { name.to_string() };
            let mut p = Player::default();
            p.double = double;
            p.begin(start_beats_entering(&opening_lines(None, "Pidgey"), &own, &[], false, enters == Entrance::WalksIn));
            let (mut ball, mut walked, mut said_go) = (false, false, false);
            for _ in 0..20_000 {
                p.step(1. / 60., p.waiting_for_button(), false);
                ball |= p.ball.is_some();
                walked |= p.walking[0];
                said_go |= p.shown.iter().any(|l| l.starts_with("Go!"));
                if p.choosing() {
                    break;
                }
            }
            assert!(p.choosing() && !ball && walked && !said_go, "{name}: ball {ball} walked {walked} go {said_go}");
        }
    }

    /// A catch that holds ends its last click with the success sparkle on the ball; a ball that breaks open never shows it.
    #[test]
    fn a_caught_ball_sparkles_at_its_click_and_a_break_out_never_does() {
        let sparked = |beats: Vec<Beat>| {
            let mut p = Player::default();
            p.begin(beats);
            let mut seen = false;
            for _ in 0..20_000 {
                p.step(1. / 60., p.waiting_for_button(), false);
                seen |= p.sparkle.is_some_and(|(mask, _)| mask == 0b10);
                if p.choosing() {
                    break;
                }
            }
            seen
        };
        assert!(sparked(vec![Beat::Throw(4), Beat::Rock, Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into()), Beat::Choose]));
        assert!(!sparked(vec![Beat::Throw(4), Beat::Rock, Beat::BreakOut, Beat::Line("Oh no! The POKeMON broke free!".into()), Beat::Choose]));
    }

    #[test]
    fn nothing_is_chosen_before_the_buttons_and_endings_return_by_themselves() {
        let mut p = Player::default();
        p.begin(start_beats("Pidgey", "Charmander"));
        for _ in 0..10 {
            p.step(1. / 60., p.waiting_for_button(), false);
            assert!(!p.choosing());
        }
        play_until_choose(&mut p);
        assert!(p.choosing());
        // Win: the rules' lines, then the return, with a LeaveBattle cue while black, then the fade-in.
        p.chosen(turn_lines(&["CHARMANDER used SCRATCH!", "Pidgey fainted. You won!", "CHARMANDER gained 9 experience points!"], true));
        let (shown, cue) = play_until_choose(&mut p);
        assert_eq!(cue, Some(Cue::LeaveBattle));
        assert!(shown.ends_with(&["CHARMANDER used SCRATCH!".to_string(), "Pidgey fainted. You won!".to_string(), "CHARMANDER gained 9 experience points!".to_string()]));
        assert!(p.idle() && !p.fading_in && p.black == 0.);
        // Run: "Got away safely!" then the return. Fail to run: the line, the foe's turn, the buttons.
        let mut r = Player::default();
        r.begin(vec![Beat::Choose]);
        r.step(0.01, false, false);
        r.chosen(turn_lines(&["Can't escape!", "PIDGEY used TACKLE!"], false));
        let (_, cue) = play_until_choose(&mut r);
        assert!(cue.is_none() && r.choosing());
        r.chosen(turn_lines(&["Got away safely!"], true));
        let (shown, cue) = play_until_choose(&mut r);
        assert_eq!(cue, Some(Cue::LeaveBattle));
        assert_eq!(shown.last().map(String::as_str), Some("Got away safely!"));
    }

    /// TEXT SPEED in battle, on FireRed's own "It's super effective!" (STRINGID_SUPEREFFECTIVE, as the engine shows it): a turn's line
    /// (Cmd_printstring) is printed by FireRed's printer at the option's frames (talk.rs), and the next beat starts a frame after the printer is
    /// done (CompleteOnInactiveTextPrinter); a press while it prints only speeds it up (text.c), never passes it; a waitmessage after it
    /// (B_WAIT_TIME_LONG, 64 frames) counts from there (Cmd_waitmessage); INSTANT and a director with no box put it whole at once.
    /// One string is one printer, two strings are two (BattlePutTextOnWindow: a new AddTextPrinter for each; text.c RENDER_STATE_CLEAR keeps
    /// the delay counter and hasPrintBeenSpedUp across a string's own "\\p"). At MID, a page sped up by a press and then held, then passed by a
    /// press: the next line, still held, prints a letter a frame when it is the same string's next page (STRINGID_ENEMYABOUTTOSWITCHPKMN's two
    /// pages as the engine says them, the first with the page mark), and a letter every 4 frames when it is a new string (sText_GhostWasMarowak
    /// ends in "\\p", then STRINGID_SUPEREFFECTIVE): a held button alone speeds a new printer up not at all.
    #[test]
    fn a_strings_next_page_keeps_its_printer_and_a_new_string_starts_a_new_one() {
        let frame = firered_native_prototype::talk::FRAME_SECS;
        let said = |id: &str, t: &str| ShowEvent::Line { text: t.into(), id: Some(id.into()) };
        let same = turn_beats(&[said("STRINGID_ENEMYABOUTTOSWITCHPKMN#", "BUG CATCHER RICK is about to use CATERPIE."), said("STRINGID_ENEMYABOUTTOSWITCHPKMN", "Will RED change POK\u{e9}MON?")], false, "PIDGEY", true);
        assert!(matches!(&same[0], Beat::Page(l, true) if l.starts_with("BUG CATCHER")), "the first page goes on in its string: {same:?}");
        let new = turn_beats(&[said("STRINGID_GHOSTWASMAROWAK", "The GHOST was MAROWAK!"), said("STRINGID_SUPEREFFECTIVE", "It's super effective!")], false, "PIDGEY", true);
        assert!(matches!(&new[0], Beat::Page(l, false) if l == "The GHOST was MAROWAK!"), "the GHOST's string ends with its page: {new:?}");
        // The frames between the next line's first and second letters, held all along.
        let gap = |beats: Vec<Beat>, next: &str| -> u32 {
            let mut p = Player::default();
            p.text_speed = Some(1);
            p.begin(beats);
            p.step(frame, false, false);
            p.step(frame, true, true);
            assert!(!p.printed(), "the press came while the page printed");
            while !p.printed() {
                p.step(frame, false, true);
            }
            p.step(frame, true, true);
            // The press ended the page's beat (no beat is current until the next step); each step after it has the next line up.
            while p.box_shown().chars().count() < 1 || p.line() != Some(next) {
                p.step(frame, false, true);
                assert!(p.line().is_some(), "a line is on the box");
            }
            let mut frames = 0;
            while p.box_shown().chars().count() < 2 {
                p.step(frame, false, true);
                frames += 1;
            }
            frames
        };
        assert_eq!(gap(same, "Will RED change POK\u{e9}MON?"), 1, "the same string's next page: sped up and held, a letter a frame");
        assert_eq!(gap(new, "It's super effective!"), 4, "a new string: held alone, MID's 4 frames a letter");
    }
    /// Finding text-speed-battle-test-real-turn (#706 read): the waitmessage a line carries is the battle script's own. A real engine turn (Rattata's Tackle on
    /// Pidgey, played by `Battle::play`) gives the events; every Message beat's wait is a waitmessage of those events (the script's count, not one built by hand),
    /// and the first message of the turn that carries a waitmessage, printed at MID by the director, stays up that many game frames after the printer is done, a hold or no hold.
    #[test]
    fn a_real_turns_waitmessage_comes_from_the_script_and_counts_game_frames() {
        use firered_native_prototype::battle::{Battle, Data, Mon};
        let d = Data::source();
        let mon = |name: &str, mv: &str| {
            let mut m = Mon::create_at_level(&d, d.species.iter().position(|s| s.name == name).unwrap(), 20, [31; 6], [0; 6], 0).unwrap();
            m.moves = vec![mv.to_string()];
            m.pp = vec![20];
            m
        };
        let mut b = Battle::new(&d, 1);
        b.mons[0] = mon("Rattata", "MOVE_TACKLE");
        b.mons[1] = mon("Pidgey", "MOVE_SAND_ATTACK");
        b.log.clear();
        b.events.clear();
        b.events_synced = 0;
        b.play(&d, 0).expect("the turn plays");
        let events = b.show_events();
        let script_waits: Vec<f32> = events.iter().filter_map(|e| if let ShowEvent::WaitMessage { frames } = e { Some(f32::from(*frames)) } else { None }).collect();
        assert!(!script_waits.is_empty(), "the battle script's printstring is followed by waitmessage: {events:?}");
        let beats = turn_beats(&events, false, "PIDGEY", true);
        let messages: Vec<(String, f32)> = beats.iter().filter_map(|b| if let Beat::Message(l, w) = b { Some((l.clone(), *w)) } else { None }).collect();
        assert!(!messages.is_empty(), "a real turn's lines carry their waitmessage: {beats:?}");
        for (line, wait) in &messages {
            assert!(script_waits.contains(wait), "{line:?} waits {wait} frames; the script's waits are {script_waits:?}");
        }
        // The first message with a waitmessage, through the director as the game drives it (MID speed, a frame a step).
        let (line, wait) = messages[0].clone();
        let frame = firered_native_prototype::talk::FRAME_SECS;
        let mut counts = Vec::new();
        for hold in [0u32, 300] {
            let mut p = Player::default();
            p.text_speed = Some(1);
            p.begin(vec![Beat::Choose]);
            p.step(frame, false, false);
            p.chosen(vec![Beat::Message(line.clone(), wait), Beat::Choose]);
            // The Choose page was empty, so `printed()` is already true: one step makes the Message the current beat and starts its printer.
            p.step(frame, false, false);
            assert!(!p.printed(), "{line:?} has begun printing and is not done");
            let mut steps = 0;
            while !p.printed() && steps < 2000 {
                p.step(frame, false, false);
                steps += 1;
            }
            assert!(p.printed(), "{line:?} is printed");
            if hold > 0 {
                p.clock.arm(hold, 0.);
            }
            let mut after = 0;
            while !p.choosing() && after < 2000 {
                p.step(frame, false, false);
                after += 1;
            }
            counts.push(after);
        }
        assert_eq!(counts[0], counts[1], "a hold changes nothing of the wait: {counts:?}");
        // The step that ends the printer starts the wait (cycle 0); the script's `wait` frames are met `wait` steps later; the next beat is taken the step after.
        // FireRed's Cmd_waitmessage itself is exactly `wait` script frames (++gPauseCounterBattle >= toWait); the frame between the printer ending and that count
        // starting (the controller clearing its exec flag) is a separate row (frame order vs BattleMainCB1), not widened into this number.
        assert_eq!(counts[0], wait as u32 + 1, "{line:?} stays {wait} game frames after it is printed, then the next beat is taken");
    }
    #[test]
    fn a_turns_line_goes_on_once_printed_and_a_press_only_speeds_it_up() {
        let data = firered_native_prototype::engine::active().expect("the engine's data");
        let line = firered_native_prototype::engine::text_of(data, "STRINGID_SUPEREFFECTIVE", &[]).expect("STRINGID_SUPEREFFECTIVE");
        assert_eq!(line, "It's super effective!");
        let said = ShowEvent::Line { text: line.clone(), id: Some("STRINGID_SUPEREFFECTIVE".into()) };
        let printed = turn_beats(std::slice::from_ref(&said), false, "", true);
        assert_eq!(printed, vec![Beat::Line(line.clone()), Beat::Choose]);
        let waited = turn_beats(&[said, ShowEvent::WaitMessage { frames: 64 }], false, "", true);
        assert_eq!(waited, vec![Beat::Message(line.clone(), 64.), Beat::Choose]);
        let frame = firered_native_prototype::talk::FRAME_SECS;
        let turn = |speed: Option<u8>, beats: &[Beat]| {
            let mut p = Player::default();
            p.text_speed = speed;
            p.begin(vec![Beat::Choose]);
            p.step(frame, false, false);
            p.chosen(beats.to_vec());
            p
        };
        // MID: 21 letters at 4 frames, then the end read on frame 85; the line goes on the frame after.
        let mut p = turn(Some(1), &printed);
        p.step(frame, false, false);
        assert_eq!(p.box_shown(), "I");
        for _ in 0..3 {
            p.step(frame, false, false);
        }
        assert_eq!(p.box_shown(), "I");
        p.step(frame, false, false);
        assert_eq!(p.box_shown(), "It");
        for _ in 5..85 {
            p.step(frame, false, false);
        }
        assert!(p.printed(), "the end read on frame 85");
        assert_eq!((p.line(), p.box_shown().as_str()), (Some(line.as_str()), line.as_str()), "still the current line on the frame it is done");
        p.step(frame, false, false);
        assert!(!p.showing_line(), "gone the frame after");
        assert_eq!(p.box_shown(), line, "the box keeps the line until the next one");
        p.step(frame, false, false);
        assert!(p.choosing());
        // A press on the second frame speeds the line up and does not pass it; held, a letter a frame: 20 more letters, then the end.
        let mut p = turn(Some(1), &printed);
        p.step(frame, false, false);
        p.step(frame, true, true);
        assert_eq!((p.line(), p.box_shown().as_str()), (Some(line.as_str()), "I"), "the press only sped it up");
        p.step(frame, false, true);
        assert_eq!(p.box_shown(), "It");
        for _ in 0..19 {
            p.step(frame, false, true);
        }
        assert_eq!((p.line(), p.box_shown().as_str()), (Some(line.as_str()), line.as_str()));
        p.step(frame, false, true);
        assert!(p.printed() && p.showing_line(), "the end read");
        p.step(frame, false, true);
        assert!(!p.showing_line());
        // The waitmessage: on the box until 64 frames after the frame the printer was done.
        let mut p = turn(Some(1), &waited);
        for _ in 0..85 + 63 {
            p.step(frame, false, false);
        }
        assert!(p.showing_line(), "63 frames into its waitmessage");
        p.step(frame, false, false);
        assert!(!p.showing_line(), "64 frames into its waitmessage");
        // INSTANT, and a director with no box: whole on the first frame, gone on the next.
        for speed in [Some(3), None] {
            let mut p = turn(speed, &printed);
            p.step(frame, false, false);
            assert_eq!((p.showing_line(), p.box_shown()), (true, line.clone()), "{speed:?}");
            p.step(frame, false, false);
            assert!(!p.showing_line(), "{speed:?}");
        }
    }

    /// An attack animation waits for the stage to finish what it was asked, a stage that never answers is not waited on
    /// for long, and one that never finishes is not waited on for ever.
    #[test]
    fn an_act_waits_for_the_stage_but_not_for_ever() {
        let attack = Act::Attack { side: 0, class: AttackClass::Physical, at_self: false, move_id: "MOVE_TACKLE".into() };
        let run = |answer: &dyn Fn(&mut Player, f32) -> ()| {
            let mut p = Player::default();
            p.begin(vec![Beat::Act(attack.clone()), Beat::WaitAct, Beat::Line("after".into()), Beat::Choose]);
            let mut t = 0.;
            while !p.showing_line() {
                p.step(1. / 60., false, false);
                t += 1. / 60.;
                answer(&mut p, t);
                assert!(t < 10., "never ended");
            }
            t
        };
        // The stage answers and plays for 1.2 s.
        let t = run(&|p, t| {
            if p.act_serial != p.taken {
                p.taken = p.act_serial;
            }
            p.acting = t < 1.2;
        });
        assert!((1.2..1.4).contains(&t), "{t}");
        // No stage at all: a short wait.
        assert!(run(&|_, _| {}) < ACT_NO_STAGE_SECS + 0.1);
        // A stage that never finishes: the limit.
        let t = run(&|p, _| {
            p.taken = p.act_serial;
            p.acting = true;
        });
        assert!((ACT_MAX_SECS..ACT_MAX_SECS + 0.1).contains(&t), "{t}");
    }

    /// The battle sends the camera its cues as its beats come up: a move's start names the one who acts, the hit the one hit, then a
    /// faint, and the command menu; a side is a foe by its number (a double's battlers 1 and 3).
    #[test]
    fn a_move_s_start_and_its_hit_send_the_camera_their_cues() {
        use firered_native_prototype::battle_camera::Cue;
        for (user, hit) in [(0, 1), (3, 2)] {
            let mut p = Player::default();
            p.begin(vec![
                Beat::MoveLook { side: user, target: hit, move_id: "MOVE_TACKLE".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 },
                Beat::Act(Act::Hit { side: hit }),
                Beat::Act(Act::Faint { side: hit }),
                Beat::Choose,
            ]);
            for _ in 0..120 {
                p.step(1. / 60., false, false);
            }
            assert_eq!(p.answered, [Cue::Acts { foe: user & 1 == 1 }, Cue::Hit { foe: hit & 1 == 1 }, Cue::Falls, Cue::Menu]);
        }
    }

    /// A double battle has four battlers (0 and 2 the player's, 1 and 3 the foe's): the second Pokemon of either side faints like the first.
    #[test]
    fn a_pokemon_is_down_from_its_fall_until_another_is_sent_out_there() {
        let mut p = Player::default();
        p.begin(vec![Beat::Act(Act::Faint { side: 1 }), Beat::Choose]);
        for _ in 0..600 {
            p.step(1. / 60., false, false);
        }
        assert_eq!(p.down, [false, true, false, false], "the fall has begun");
        p.chosen(vec![Beat::SendOut(BoxMon { side: 1, name: "PIDGEY".into(), species: "Pidgey".into(), level: 3, hp: 1, max: 1, status: 0, form: None }, 4), Beat::Choose]);
        p.step(1. / 60., false, false);
        assert_eq!(p.down, [false; 4], "a new one stands");
    }

    #[test]
    fn each_of_a_double_battle_s_four_faints() {
        let mut p = Player::default();
        p.begin((0..4).map(|side| Beat::Act(Act::Faint { side })).chain([Beat::Choose]).collect());
        for _ in 0..600 {
            p.step(1. / 60., false, false);
        }
        assert_eq!(p.faints_shown.to_vec(), vec![1; 4]);
    }

    /// A bar runs at FireRed's pace and the number follows it: 100 HP down to 40 is 60 frames, one HP a frame, and
    /// holding confirm changes nothing.
    #[test]
    fn a_bar_runs_down_at_firered_s_pace_and_the_number_follows() {
        let mut p = Player::default();
        p.begin(vec![Beat::Bar { side: 1, from: 100, to: 40, max: 100 }, Beat::Line("after".into()), Beat::Choose]);
        p.boxes[1] = Some(BoxMon { side: 1, name: "PIDGEY".into(), species: "Pidgey".into(), level: 3, hp: 100, max: 100, status: 0, form: None });
        let mut frames = 0;
        let mut last = 100;
        while !p.showing_line() {
            p.step(1. / 60., false, false);
            let hp = p.box_of(1).unwrap().hp;
            assert!(hp <= last && last - hp <= 1, "the bar jumped {last} -> {hp}");
            last = hp;
            frames += 1;
            assert!(frames < 200);
        }
        assert!((60..=63).contains(&frames), "{frames} frames");
        assert_eq!(p.box_of(1).unwrap().hp, 40);
    }

    /// BattleScript_LocalTrainerBattleWon: the "defeated" line is printed, then the trainer slides in (the camera cuts to the beaten trainer).
    #[test]
    fn the_defeated_line_comes_before_the_cut_to_the_trainer() {
        let events = vec![
            ShowEvent::Line { text: "RED defeated\nBUG CATCHER RICK!".into(), id: Some("STRINGID_PLAYERDEFEATEDTRAINER1".into()) },
        ];
        let beats = beats_of(&events, true, "", Some(true));
        let at = |f: &dyn Fn(&Beat) -> bool| beats.iter().position(|b| f(b)).unwrap_or_else(|| panic!("missing beat in {beats:?}"));
        let line = at(&|b| matches!(b, Beat::Line(l) | Beat::Page(l, _) if l.starts_with("RED defeated")));
        let cut = at(&|b| *b == Beat::View(View::Beaten));
        assert!(line < cut, "the line is printed, then the camera cuts: {beats:?}");
    }

    /// The prize page FireRed's string waits on adds no pause after it (its waitmessage), as any page that waited for its button.
    #[test]
    fn the_prize_page_that_waits_adds_no_pause() {
        let events = vec![
            ShowEvent::Line { text: format!("RED got {POKE_DOLLAR}72\nfor winning!"), id: Some("STRINGID_PLAYERGOTMONEY".into()) },
            ShowEvent::WaitMessage { frames: 64 },
        ];
        let beats = beats_of(&events, true, "", Some(true));
        let at = |f: &dyn Fn(&Beat) -> bool| beats.iter().position(|b| f(b)).unwrap_or_else(|| panic!("missing beat in {beats:?}"));
        let prize = at(&|b| matches!(b, Beat::Prize { .. }));
        assert!(matches!(beats[prize], Beat::Prize { waits: true, .. }), "FireRed's prize string waits for a press: {beats:?}");
        assert!(!beats[prize..].iter().any(|b| matches!(b, Beat::Wait(_) | Beat::Message(..))), "no pause after the page that waited: {beats:?}");
    }

    /// The owner's find of 2026-12-07 (BRICK BREAK darkens the screen "after a move ends"): FireRed's script darkens the background in the
    /// third punch's wind-up and brings it back before the animation ends, and the bar drains after. So in the real path the screen is dark
    /// while the wind-up plays, with the bar untouched, and is back to normal when the bar first moves.
    #[test]
    fn brick_break_s_darkening_is_over_before_the_bar_drains() {
        use firered_native_prototype::move_tasks::{evaluate, Ctx, SIDES};
        let ctx = Ctx { attacker: 0, target: 1, heights: [1.; SIDES], toward: [[0., 0., -1.], [0., 0., 1.], [0., 0., -1.], [0., 0., 1.]], ground_px: 0.03, view_px: 0.02 };
        let mut p = Player::default();
        p.begin(vec![
            Beat::MoveLook { side: 0, target: 1, move_id: "MOVE_BRICK_BREAK".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 },
            Beat::UntilHit,
            Beat::Bar { side: 1, from: 100, to: 40, max: 100 },
            Beat::Choose,
        ]);
        // `begin` starts the player afresh (its boxes too): the foe's box is put after it.
        p.boxes[1] = Some(BoxMon { side: 1, name: "FOE".into(), species: "SPECIES_RATTATA".into(), level: 5, hp: 100, max: 100, status: 0, form: None });
        let (mut dark_seen, mut drained_at) = (false, None);
        for _ in 0..1200 {
            p.step(1. / 60., false, false);
            let hp = p.boxes[1].as_ref().map_or(100, |b| b.hp);
            let tint = p.look.as_ref().map_or(0., |l| evaluate("MOVE_BRICK_BREAK", 0, &ctx, l.t * 60., false, 150.).tint[3]);
            if hp == 100 && tint > 0.05 {
                dark_seen = true;
            }
            if hp < 100 && drained_at.is_none() {
                drained_at = Some(tint);
            }
        }
        assert!(dark_seen, "the screen darkens in the wind-up while the bar waits");
        assert!(drained_at.is_some_and(|t| t <= 0.002), "the screen is normal when the bar first moves: {drained_at:?}");
    }

    /// A line stays as long as FireRed's waitmessage asks when that is longer than its own time.
    #[test]
    fn a_wait_after_a_line_keeps_it_up() {
        let events = vec![ShowEvent::Line { text: "Hi!".into(), id: None }, ShowEvent::WaitMessage { frames: 180 }];
        let beats = turn_beats(&events, false, "", true);
        assert_eq!(beats, vec![Beat::Message("Hi!".into(), 180.), Beat::Choose]);
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        p.chosen(beats);
        p.step(0.01, false, false);
        p.step(2.5, false, false);
        assert!(p.showing_line(), "still up within its waitmessage");
        p.step(0.6, false, false);
        p.step(0.01, false, false);
        assert!(p.choosing());
    }

    /// A waitmessage with no line before it is a Beat::Wait, which the player counts in seconds on the beat clock: 90 frames are 90 frames long
    /// (they were once 90 seconds, which ran a turn's beats past 100 s).
    #[test]
    fn a_waitmessage_with_no_line_before_it_waits_its_frames_in_seconds() {
        let frame = firered_native_prototype::talk::FRAME_SECS;
        let alone = turn_beats(&[ShowEvent::WaitMessage { frames: 90 }], false, "", true);
        assert_eq!(alone, vec![Beat::Wait(90. * frame), Beat::Choose]);
        let icons = vec![(0u8, 1u32, 0u32)];
        let after = turn_beats(&[ShowEvent::UpdateStatusIcon { icons: icons.clone() }, ShowEvent::WaitMessage { frames: 90 }], false, "", true);
        assert_eq!(after, vec![Beat::Icons(icons), Beat::Wait(90. * frame), Beat::Choose]);
    }

    /// Finding text-speed-waitmessage-in-frames: a waitmessage counts the printer's own game frames (Cmd_waitmessage), not the beat clock, which
    /// stands still in a hold (MO-22). A line waited 120 frames is counted 120 frames after it was printed, hold or no hold (the next beat starts on the frame after).
    #[test]
    fn a_waitmessage_counts_game_frames_not_the_beat_clock_a_hold_stills() {
        let frame = firered_native_prototype::talk::FRAME_SECS;
        for hold in [0u32, 300] {
            let mut p = Player::default();
            p.begin(vec![Beat::Choose]);
            p.step(frame, false, false);
            p.chosen(vec![Beat::Message("Hi!".into(), 120.), Beat::Choose]);
            p.step(frame, false, false); // the line is printed (no box drawn): the wait starts after this step
            if hold > 0 {
                p.clock.arm(hold, 0.);
            }
            let mut frames = 0;
            while !p.choosing() && frames < 400 {
                p.step(frame, false, false);
                frames += 1;
            }
            // The script runs before the controllers each frame (BattleMainCB1): the printer clears its flag in the print step, the waitmessage then
            // counts 120 frames (++gPauseCounterBattle >= toWait), and the next command (the choice) starts on the frame after the count ends.
            assert_eq!(frames, 121, "hold {hold}: the choice comes 120 counted frames plus the one that starts it after the line was printed");
        }
    }

    /// FireRed plays a status animation, then the bar, then the faint (BattleScript_BurnTurnDmg: statusanimation, healthbarupdate,
    /// tryfaintmon): a burn that knocks a Pokemon out shows the look to its end before the bar and the faint begin.
    #[test]
    fn a_burn_s_bar_and_faint_wait_for_its_look() {
        let ev = vec![
            ShowEvent::StatusAnimation { side: 1, status: 1 << 4 },
            ShowEvent::HealthBarUpdate { side: 1, from: 2, to: 0, max: 20, plays: true },
            ShowEvent::DataHpUpdate { side: 1, from: 2, to: 0, max: 20, substitute: false },
            ShowEvent::FaintAnimation { side: 1 },
        ];
        let beats = turn_beats(&ev, false, "", true);
        let at = |f: &dyn Fn(&Beat) -> bool| beats.iter().position(|b| f(b)).expect("beat");
        let look = at(&|b| matches!(b, Beat::MoveLook { move_id, .. } if move_id == "B_ANIM_STATUS_BRN"));
        let end = at(&|b| matches!(b, Beat::UntilLookEnd));
        let bar = at(&|b| matches!(b, Beat::Bar { .. }));
        let faint = at(&|b| matches!(b, Beat::Act(Act::Faint { .. })));
        assert!(look < end && end < bar && bar < faint, "{beats:?}");
    }

    /// LEECH SEED's drain names its seeder by the animation's argument (battle_util.c 798), any battler of a double: the look runs from
    /// battler 3 to the drained battler 2, with no attack clip and no wait for one.
    #[test]
    fn leech_seed_s_seeder_is_the_animation_s_argument() {
        let ev = vec![ShowEvent::PlayAnimation { side: 2, anim: "B_ANIM_LEECH_SEED_DRAIN".into(), arg: 3 }];
        let beats = turn_beats(&ev, false, "", true);
        assert!(beats.iter().any(|b| matches!(b, Beat::MoveLook { side: 3, target: 2, move_id, .. } if move_id == "MOVE_ABSORB")), "{beats:?}");
        let mut p = Player::default();
        p.begin(vec![Beat::MoveLook { side: 1, target: 0, move_id: "MOVE_ABSORB".into(), class: AttackClass::Status, at_self: false, plays: true, charging: false, turn: 0, size: 1 }, Beat::Choose]);
        p.step(0.01, false, false);
        assert_eq!(p.look.as_ref().map(|l| l.delay), Some(0.), "a look of its own waits for no attack clip");
    }

    /// The camera is the row's (ML-5) and what ends a look gives back the view the battle had: a look on the user alone keeps the attack's
    /// side view while it plays and, cut by another beat (a switch, here) or ended, the view returns; a look that lands on the target
    /// holds both Pokemon and the view returns the same way.
    #[test]
    fn a_fainted_pokemon_goes_back_into_its_trainer_s_ball_after_its_fall() {
        let beats = turn_beats(&[ShowEvent::FaintAnimation { side: 1 }], false, "", true);
        let at = |f: &dyn Fn(&Beat) -> bool| beats.iter().position(|b| f(b)).unwrap_or_else(|| panic!("{beats:?}"));
        let fall = at(&|b| matches!(b, Beat::Act(Act::Faint { side: 1 })));
        let over = at(&|b| matches!(b, Beat::WaitAct));
        let back = at(&|b| matches!(b, Beat::FaintRecall(1)));
        let gone = at(&|b| matches!(b, Beat::Gone(1)));
        assert!(fall < over && over < back && back < gone, "{beats:?}");
    }

    #[test]
    fn both_trainers_recall_a_fainted_pokemon_and_a_wild_one_has_no_ball() {
        // (wild, side, recalled)
        for (wild, side, recalled) in [(false, 0, true), (false, 1, true), (true, 0, true), (true, 1, false), (true, 3, false)] {
            let mut p = Player::default();
            p.wild = wild;
            p.balls = [4; 4];
            p.chosen(vec![Beat::FaintRecall(side), Beat::Choose]);
            p.step(0.01, false, false);
            assert_eq!(p.ball.is_some(), recalled, "wild {wild} side {side}");
            if !recalled {
                // (a beat that does nothing is over in its own step; the next one is taken up by the next)
                p.step(0.01, false, false);
                assert_eq!((p.inside[side], matches!(p.current, Some(Beat::Choose))), (0., true), "wild {wild} side {side}");
                continue;
            }
            // Nothing follows until the recall is over (0.45 s), and then the Pokemon is inside.
            let mut t = 0.01;
            while matches!(p.current, Some(Beat::FaintRecall(_))) {
                p.step(0.01, false, false);
                t += 0.01;
                assert!(t < 1., "the recall ends");
            }
            assert!(t >= RECALL_SECS - 0.015, "{t}");
            assert_eq!((p.inside[side], p.ball.is_some()), (1., false), "wild {wild} side {side}");
        }
    }

    #[test]
    fn the_command_menu_is_waiting_for_the_player() {
        let mut p = Player::default();
        p.current = Some(Beat::Choose);
        assert!(p.waits_for_the_player(), "the buttons are up");
        p.current = Some(Beat::Recall(0, 4));
        assert!(!p.waits_for_the_player(), "a beat that plays");
        assert!(Player::default().waits_for_the_player(), "nothing left to play");
    }

    #[test]
    fn a_turn_being_told_has_no_waiting_view() {
        let mut p = Player::default();
        p.current = Some(Beat::Recall(0, 4));
        assert!(p.waiting_views_play(), "the battle's opening");
        p.chosen(Vec::new());
        p.current = Some(Beat::Recall(0, 4));
        assert!(!p.waiting_views_play(), "a beat of a turn: the view holds both, the one whose bar falls with them");
        p.current = Some(Beat::Choose);
        assert!(p.waiting_views_play(), "the buttons are up");
    }

    #[test]
    fn a_battle_that_is_over_has_no_waiting_view_on_any_of_its_last_pages() {
        // Each kind of end: won, lost, fled, caught, the foe fled.
        for line in ["PLAYER got \u{a5}120 for winning!", "PLAYER is out of\nusable POK\u{e9}MON!", "Got away safely!", "Gotcha!\nPIDGEY was caught!", "Wild PIDGEY fled!"] {
            let ends = vec![Beat::Page(line.into(), false), Beat::Return];
            let mut p = Player::default();
            p.begin(vec![Beat::Choose]);
            p.step(0.05, false, false);
            p.chosen(ends);
            // The last page stands for its button as long as the player likes, then the button is taken and the picture goes black.
            let mut answered = false;
            for i in 0..600 {
                assert!(!p.waiting_views_play(), "{line}: step {i}, {}", p.standing_at());
                if p.step(0.05, i == 300, false).is_some() {
                    answered = true;
                    break;
                }
            }
            assert!(answered, "{line}: the battle was never left, {}", p.standing_at());
            // (and with nothing queued before the field stands)
            p.current = None;
            p.queue.clear();
            p.fading_in = false;
            assert!(!p.waiting_views_play(), "{line}: nothing queued");
            // The next battle's opening plays them again.
            p.begin(vec![Beat::Choose]);
            p.step(0.05, false, false);
            assert!(p.waiting_views_play(), "{line}: the next battle");
        }
    }

    #[test]
    fn a_look_gives_back_the_view_when_it_ends_or_is_cut() {
        let look = |id: &str| Beat::MoveLook { side: 0, target: 1, move_id: id.into(), class: AttackClass::Status, at_self: true, plays: true, charging: false, turn: 0, size: 1 };
        // HARDEN is on the user alone: the side view while it plays; a switch cuts it; the view is back.
        let mut p = Player::default();
        p.begin(vec![look("MOVE_HARDEN"), Beat::Line("after".into()), Beat::Choose]);
        p.view = Some(View::Main);
        p.step(0.05, false, false);
        assert!(p.look.is_some() && p.view == Some(View::Side(0)), "{:?}", p.view);
        // The look is cut (a look runs on its own clock; whatever takes it away, the view comes back).
        p.look = None;
        p.current = Some(Beat::Recall(0, 4));
        p.step(0.05, false, false);
        assert_eq!(p.view, Some(View::Main), "the cut gave the view back");
        // The same look played to its end gives it back too.
        let mut p = Player::default();
        p.begin(vec![look("MOVE_HARDEN"), Beat::Line("after".into()), Beat::Choose]);
        p.view = Some(View::Main);
        for _ in 0..300 {
            p.step(0.02, false, false);
        }
        assert!(p.look.is_none() && p.view == Some(View::Main), "{:?}", p.view);
        // A look that lands on the target holds both Pokemon (the main view) while it plays.
        let mut p = Player::default();
        p.begin(vec![Beat::MoveLook { side: 0, target: 1, move_id: "MOVE_TACKLE".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 }, Beat::Choose]);
        p.step(0.05, false, false);
        assert_eq!(p.view, Some(View::Main));
    }

    /// BUG-5e1a7c0e: SANDSLASH dug itself in under 'Wild METAPOD's DEFENSE rose!'. FireRed's BattleScriptFirstChargingTurn prints an empty
    /// string, then plays the move, then says its line.
    #[test]
    fn a_first_turn_plays_under_an_empty_box() {
        let play = |charging: bool| {
            let event = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_DIG".into(), class: AttackClass::Physical, at_self: true, plays: true, charging, turn: u8::from(!charging) };
            turn_beats(&[event], false, "", true)
        };
        let beats = play(true);
        assert!(matches!((&beats[0], &beats[1]), (Beat::Line(l), Beat::MoveLook { charging: true, .. }) if l.is_empty()), "{beats:?}");
        assert!(!play(false).iter().any(|b| matches!(b, Beat::Line(_))), "the second turn keeps the line of the move");
        let bide = ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_BIDE".into(), class: AttackClass::Physical, at_self: true, plays: true, charging: true, turn: 0 };
        let beats = turn_beats(&[bide], false, "", true);
        assert!(!beats.iter().any(|b| matches!(b, Beat::Line(_))), "BattleScript_EffectBide clears no box: {beats:?}");
    }

    /// WS-3: each kind of event becomes the beat its rule names; a miss or a move with no effect shows no clip.
    #[test]
    fn each_event_becomes_its_beat() {
        let ev = vec![
            ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_TACKLE".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0 },
            ShowEvent::WaitAnimation,
            ShowEvent::HitAnimation { side: 1, plays: true },
            ShowEvent::WaitState,
            ShowEvent::HealthBarUpdate { side: 1, from: 20, to: 12, max: 20, plays: true },
            ShowEvent::DataHpUpdate { side: 1, from: 20, to: 12, max: 20, substitute: false },
            ShowEvent::AttackAnimation { side: 1, target: 0, move_id: "MOVE_SCRATCH".into(), class: AttackClass::Physical, at_self: false, plays: false, charging: false, turn: 0 },
            ShowEvent::HitAnimation { side: 0, plays: false },
            ShowEvent::HealthBarUpdate { side: 0, from: 20, to: 20, max: 20, plays: false },
        ];
        let beats = turn_beats(&ev, false, "", true);
        assert_eq!(
            beats,
            vec![
                Beat::MoveLook { side: 0, target: 1, move_id: "MOVE_TACKLE".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 0, size: 1 },
                Beat::UntilHit,
                Beat::Act(Act::Hit { side: 1 }),
                Beat::WaitAct,
                Beat::Bar { side: 1, from: 20, to: 12, max: 20 },
                Beat::Hp { side: 1, to: 12, max: 20 },
                Beat::MoveLook { side: 1, target: 0, move_id: "MOVE_SCRATCH".into(), class: AttackClass::Physical, at_self: false, plays: false, charging: false, turn: 0, size: 1 },
                Beat::UntilLookEnd,
                Beat::Choose,
            ]
        );
    }

    /// 0.17.2: FireRed's hit, from the events the engine gives (BattleScript_HitFromAtkAnimation: effectivenesssound, hitanimation, waitstate,
    /// healthbarupdate): the hit sound and the blink begin on the same frame, and the bar begins 32 frames after them (DoHitAnimBlinkSpriteEffect,
    /// battle_controller_opponent.c 343-360), whatever length the hurt clip is. The blink toggles every 4 frames, hidden first.
    #[test]
    fn the_bar_starts_32_frames_after_the_hit_sound_and_the_blink() {
        let mut p = Player::default();
        p.boxes = four([mon(0, "Pidgey", 20, 20, 0), mon(1, "Kakuna", 20, 20, 0)]);
        let ev = vec![
            ShowEvent::EffectivenessSound { side: 1, result: show::Effect::Normal },
            ShowEvent::HitAnimation { side: 1, plays: true },
            ShowEvent::WaitState,
            ShowEvent::HealthBarUpdate { side: 1, from: 20, to: 12, max: 20, plays: true },
            ShowEvent::DataHpUpdate { side: 1, from: 20, to: 12, max: 20, substitute: false },
        ];
        p.chosen(turn_beats(&ev, false, "", true));
        let (mut sound, mut hit, mut bar) = (None, None, None);
        for frame in 0..120u32 {
            p.step(1. / 60., false, false);
            if sound.is_none() && !p.sounds.is_empty() {
                sound = Some(frame);
            }
            if hit.is_none() && p.act_serial != 0 {
                hit = Some(frame);
            }
            if bar.is_none() && p.boxes[1].as_ref().is_some_and(|b| b.hp < 20) {
                bar = Some(frame);
            }
        }
        let (sound, hit, bar) = (sound.expect("the hit sound"), hit.expect("the hit"), bar.expect("the bar"));
        assert_eq!(sound, hit, "the hit sound and the blink begin on the same frame");
        let gap = bar - hit;
        // FireRed's blink task completes on its 33rd call (data[1] == 32), and the bar's task starts on a following one: 32 to 34 frames.
        assert!((HIT_BLINK_FRAMES..=HIT_BLINK_FRAMES + 2).contains(&gap), "the bar starts {gap} frames after the hit, FireRed's is {HIT_BLINK_FRAMES}");
    }

    /// The prize money counts up in PRIZE_COUNT_SECS, easing out: it starts fast, lands exactly on the amount, and never passes it.
    #[test]
    fn the_prize_count_eases_out_and_lands_on_the_amount() {
        assert_eq!(prize_count_share(0.), 0.);
        assert_eq!(prize_count_share(1.), 1.);
        assert_eq!(prize_count_share(2.), 1., "past the end it stays on the amount");
        assert!(prize_count_share(0.25) > 0.25 && prize_count_share(0.5) > 0.5, "fast first");
        assert!((0..=20).map(|i| prize_count_share(i as f32 / 20.)).collect::<Vec<_>>().windows(2).all(|w| w[1] >= w[0]), "never goes back");
        assert!(PRIZE_COUNT_SECS <= 0.6 + f32::EPSILON);
    }

    /// 0.17.1: no ring under a Pokemon as it faints (the owner's photo: a trainer's KAKUNA with a pale ring at its feet before it fell). A hit
    /// the target survives leaves its mark under it as MO-21 designs; the hit that faints it leaves none, and the faint's beginning clears
    /// the side's marks (a clear event, no marks of its own). Through the director's own beats for a turn, BATTLE SCENES FULL.
    #[test]
    fn no_mark_is_left_under_a_pokemon_that_faints() {
        let play = |to: u16| {
            let mut p = Player::default();
            p.battle_scenes = firered_native_prototype::big_moments::Scenes::Full;
            p.boxes = four([mon(0, "Pidgey", 20, 20, 0), mon(1, "Kakuna", 20, 20, 0)]);
            let mut ev = vec![
                ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_FLAMETHROWER".into(), class: AttackClass::Special, at_self: false, plays: true, charging: false, turn: 0 },
                ShowEvent::WaitAnimation,
                ShowEvent::HitAnimation { side: 1, plays: true },
                ShowEvent::WaitState,
                ShowEvent::HealthBarUpdate { side: 1, from: 20, to, max: 20, plays: true },
                ShowEvent::DataHpUpdate { side: 1, from: 20, to, max: 20, substitute: false },
            ];
            if to == 0 {
                ev.push(ShowEvent::FaintAnimation { side: 1 });
            }
            p.chosen(turn_beats(&ev, false, "", true));
            let mut seen: Vec<MarkEvent> = vec![];
            for _ in 0..1800 {
                p.step(1. / 60., false, false);
                if let Some(m) = p.mark.clone().filter(|m| seen.last().is_none_or(|l| l.serial != m.serial)) {
                    seen.push(m);
                }
            }
            seen
        };
        let survived = play(5);
        assert!(survived.iter().any(|m| !m.clear && m.side == 1 && !m.marks.is_empty()), "a hit the target survives leaves its mark: {survived:?}");
        let fainted = play(0);
        assert!(fainted.iter().all(|m| m.clear), "the hit that faints leaves no mark under its target: {fainted:?}");
        assert!(fainted.last().is_some_and(|m| m.clear && m.side == 1), "the faint clears the side's marks: {fainted:?}");
    }

    /// BATTLE SCENES (MO-26), each preset's own value through the director: the same turn (a hit that faints its target) is played with the scenes the
    /// rules give, and the camera takes its shots (a critical hit's push in) under FULL (Modern's) and never under PLAIN (FireRed's).
    pub(crate) fn the_camera_shots_play_only_under_the_full_battle_scenes_row() {
        use firered_native_prototype::{big_moments::Scenes, core::Rules};
        let shots = |rules: Rules| {
            let mut p = Player::default();
            p.battle_scenes = Scenes::from_index(rules.battle_scenes());
            p.boxes = four([mon(0, "Pidgey", 20, 20, 0), mon(1, "Kakuna", 20, 20, 0)]);
            let ev = vec![
                ShowEvent::AttackAnimation { side: 0, target: 1, move_id: "MOVE_FLAMETHROWER".into(), class: AttackClass::Special, at_self: false, plays: true, charging: false, turn: 0 },
                ShowEvent::WaitAnimation,
                ShowEvent::HitAnimation { side: 1, plays: true },
                ShowEvent::WaitState,
                ShowEvent::HealthBarUpdate { side: 1, from: 20, to: 0, max: 20, plays: true },
                ShowEvent::DataHpUpdate { side: 1, from: 20, to: 0, max: 20, substitute: false },
                ShowEvent::FaintAnimation { side: 1 },
            ];
            p.chosen(turn_beats(&ev, false, "", true));
            let mut first = None;
            for _ in 0..1800 {
                p.step(1. / 60., false, false);
                if first.is_none() {
                    first = p.shot.as_ref().map(|s| (s.side, s.target, s.weights, matches!(s.mods[1].pick, firered_native_prototype::big_moments::Pick::Wide), s.mods[1].up));
                }
            }
            (p.battle_scenes, first)
        };
        let (modern_scenes, modern_first) = shots(Rules::modern());
        let (firered_scenes, firered_first) = shots(Rules::firered());
        assert_eq!((modern_scenes, firered_scenes), (Scenes::Full, Scenes::Plain));
        assert_eq!(firered_first, None, "PLAIN plays none of the added camera");
        assert_eq!(modern_first, None, "a fall has no shot of ours (V4)");
        let crit = |rules: Rules| {
            let mut p = Player::default();
            p.battle_scenes = Scenes::from_index(rules.battle_scenes());
            p.chosen(vec![Beat::Moment(MomentKind::Crit), Beat::Choose]);
            (0..60).any(|_| {
                p.step(1. / 60., false, false);
                p.shot.is_some()
            })
        };
        assert_eq!((crit(Rules::modern()), crit(Rules::firered())), (true, false), "a critical hit's shot under FULL only");
    }

    /// The engine says a side is back before its release look; the Pokemon is shown after that look, not before it (and a cancelled
    /// release, with no look of that side, shows it where the engine said). A hit on a Pokemon that is away shows no hit animation.
    #[test]
    fn a_pokemon_away_between_its_turns_is_drawn_in_no_view_of_the_foe_s_move() {
        // BUG-5e1a7bf5: SANDSLASH stood on the field through METAPOD's HARDEN while it was under the ground. FLY, DIG, DIVE and BOUNCE say one
        // away state (battle.rs sync_away), on either side.
        for side in [0, 1] {
            let mut p = Player::default();
            p.begin(vec![Beat::Choose]);
            p.step(0.01, false, false);
            p.chosen(vec![Beat::Away { side, away: true }, Beat::Choose]);
            for _ in 0..30 {
                p.step(1. / 60., false, false);
            }
            let foe = 1 - side;
            assert!(p.held_gone[side] && p.away_unseen(side) && !p.away_unseen(foe));
            let look = |by| Look { serial: 1, side: by, target: 1 - by, move_id: "m".into(), at_self: false, charging: false, turn: 0, t: 0., length: 1., row_length: 1., hit_secs: 0., delay: 0. };
            p.look = Some(look(foe));
            assert!(p.away_unseen(side), "the foe's move shows nothing of the one away");
            p.look = Some(look(side));
            assert!(!p.away_unseen(side), "its own release shows it coming back");
        }
    }

    #[test]
    fn a_side_that_is_away_comes_back_after_its_release_look_and_is_not_shown_being_hit() {
        let look = |side: usize| Beat::MoveLook { side, target: 1 - side, move_id: "MOVE_DIG".into(), class: AttackClass::Physical, at_self: false, plays: true, charging: false, turn: 1, size: 1 };
        let beats = gate_looks(vec![Beat::Away { side: 0, away: false }, look(0), Beat::Line("x".into()), Beat::Choose]);
        assert_eq!(beats, vec![look(0), Beat::UntilLookEnd, Beat::Away { side: 0, away: false }, Beat::Line("x".into()), Beat::Choose]);
        let cancelled = gate_looks(vec![Beat::Away { side: 0, away: false }, Beat::Line("x".into()), Beat::Choose]);
        assert_eq!(cancelled, vec![Beat::Away { side: 0, away: false }, Beat::Line("x".into()), Beat::Choose]);
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        p.chosen(vec![Beat::Away { side: 1, away: true }, Beat::Act(Act::Hit { side: 1 }), Beat::Choose]);
        for _ in 0..30 {
            p.step(1. / 60., false, false);
        }
        assert!(p.held_gone[1] && p.shake_serial == 0 && p.act.is_none(), "no hit animation on a Pokemon that is away");
    }

    /// After a switchinanim event the Pokemon the director puts on that side's spot is the Pokemon now in battle (its
    /// kind, whatever its nickname), for both sides; before it, while the recall plays, it is still the old one.
    #[test]
    fn after_a_switch_the_kind_on_the_spot_is_the_one_now_in_battle() {
        for side in [0u8, 1] {
            let mut p = Player::default();
            let old = BoxMon { side: usize::from(side), name: "BULBASAUR".into(), species: "Bulbasaur".into(), level: 5, hp: 19, max: 19, status: 0, form: None };
            let events = vec![
                ShowEvent::ReturnToBall { side, ball: 4 },
                ShowEvent::SwitchInAnim { side, name: "SKY".into(), species: "Pidgey".into(), level: 3, hp: 15, max: 15, status: 0, ball: 4, form: None },
            ];
            p.begin(vec![Beat::Choose]);
            p.step(0.01, false, false);
            p.boxes[usize::from(side)] = Some(old);
            p.chosen(turn_beats(&events, false, "", true));
            let mut recalled = false;
            let mut seen = Vec::new();
            for _ in 0..600 {
                p.step(1. / 60., false, false);
                if p.choosing() {
                    break;
                }
                if p.inside[usize::from(side)] >= 1. && p.model_kind(usize::from(side)).as_deref() == Some("bulbasaur") {
                    recalled = true;
                }
                seen.push(p.model_kind(usize::from(side)));
            }
            assert!(recalled, "side {side}: the old Pokemon stays until the ball has it");
            assert!(p.choosing(), "side {side}");
            assert_eq!(p.model_kind(usize::from(side)).as_deref(), Some("pidgey"), "side {side}: {seen:?}");
            assert_eq!(p.box_of(usize::from(side)).map(|b| b.name.as_str()), Some("SKY"), "the box keeps the nickname");
            assert_eq!(p.inside[usize::from(side)], 0., "side {side}: out of the ball");
            assert!(!p.gone[usize::from(side)]);
        }
    }

    /// ALLY SWITCH: the two allies slide past each other and end each in the other's place (box, kind and the rest), taking about a switch's time.
    #[test]
    fn ally_switch_slides_the_two_allies_into_each_others_places() {
        let mut p = Player::default();
        p.double = true;
        let boxed = |side: usize, name: &str, species: &str| BoxMon { side, name: name.into(), species: species.into(), level: 5, hp: 19, max: 19, status: 0, form: None };
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        p.boxes[0] = Some(boxed(0, "BULBASAUR", "Bulbasaur"));
        p.boxes[2] = Some(boxed(2, "PIKA", "Pikachu"));
        p.chosen(turn_beats(&[ShowEvent::SwapPlaces { a: 0, b: 2 }], false, "", true));
        let (mut frames, mut moved, mut kinds_early) = (0, false, Vec::new());
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            if p.choosing() {
                break;
            }
            frames += 1;
            moved |= p.slide[0] != Vec3::ZERO && p.slide[2] != Vec3::ZERO && p.slide[0] != p.slide[2];
            if frames == 10 {
                kinds_early = vec![p.model_kind(0), p.model_kind(2)];
            }
        }
        assert!(p.choosing() && moved, "both slide while it plays");
        assert_eq!(kinds_early, [Some("bulbasaur".to_string()), Some("pikachu".to_string())], "each is still its own until it arrives");
        assert!((45..=90).contains(&frames), "about the length of a switch: {frames} frames");
        assert_eq!((p.model_kind(0).as_deref(), p.model_kind(2).as_deref()), (Some("pikachu"), Some("bulbasaur")), "each ends in the other's place");
        assert_eq!((p.box_of(0).map(|b| (b.side, b.name.clone())), p.box_of(2).map(|b| (b.side, b.name.clone()))), (Some((0, "PIKA".to_string())), Some((2, "BULBASAUR".to_string()))));
        assert_eq!(p.slide, [Vec3::ZERO; 4], "nobody is left away from its place");
    }

    /// The ball counts as in play from the throw to the click or the break-out, and not after.
    /// BL-3237: a catch is seen close from the ball's landing to its click or break-out, then the wide view again; the flight
    /// and a send-out keep the wide view.
    #[test]
    fn a_catch_is_seen_close_and_a_send_out_is_not() {
        let views = |beats: Vec<Beat>| {
            let mut p = Player::default();
            p.begin(beats);
            p.release = [0.5, 0.5, 0.5];
            let (mut seen, mut flying_close) = (Vec::new(), false);
            for _ in 0..4000 {
                p.step(1. / 60., p.waiting_for_button(), false);
                if p.view == Some(View::Ball) {
                    flying_close |= matches!(p.ball, Some(Ball::Flying(_)));
                }
                if seen.last() != Some(&p.view) {
                    seen.push(p.view);
                }
                if p.choosing() {
                    break;
                }
            }
            (seen, flying_close)
        };
        let (caught, flying_close) = views(vec![Beat::Throw(4), Beat::Rock, Beat::Rock, Beat::Click, Beat::Line("Gotcha!".into()), Beat::Choose]);
        assert!(caught.contains(&Some(View::Ball)) && !flying_close, "close after the landing only: {caught:?}");
        assert_eq!(caught.last(), Some(&Some(View::Main)), "the wide view for the next line: {caught:?}");
        let (broke, _) = views(vec![Beat::Throw(4), Beat::Rock, Beat::BreakOut, Beat::Line("Aargh!".into()), Beat::Choose]);
        assert!(broke.contains(&Some(View::Ball)) && broke.last() == Some(&Some(View::Main)), "{broke:?}");
        // The rule: the Pokemon comes out only in the wide view, after 0, 1, 2 and 3 rocks.
        for rocks in 0..4 {
            let mut p = Player::default();
            let mut beats = vec![Beat::Throw(4)];
            beats.extend(std::iter::repeat_n(Beat::Rock, rocks));
            beats.extend([Beat::BreakOut, Beat::Line("Aargh!".into()), Beat::Choose]);
            p.begin(beats);
            p.release = [0.5, 0.5, 0.5];
            p.inside = [1., 0., 1., 0.];
            let (mut out_in_close, mut came_out) = (false, false);
            for _ in 0..4000 {
                p.step(1. / 60., p.waiting_for_button(), false);
                if p.inside[1] < 1. && p.view == Some(View::Ball) {
                    out_in_close = true;
                }
                came_out |= p.inside[1] == 0. && p.ball.is_none() && p.view == Some(View::Main);
                if p.choosing() {
                    break;
                }
            }
            assert!(!out_in_close, "after {rocks} rocks the Pokemon came out in the close shot");
            assert!(came_out, "after {rocks} rocks the Pokemon came out, in the wide view");
        }
        let mon = BoxMon { side: 0, name: "TWIN".into(), species: "bulbasaur".into(), level: 5, hp: 19, max: 19, status: 0, form: None };
        let (sent, _) = views(vec![Beat::SendOut(mon, 4), Beat::Choose]);
        assert!(!sent.contains(&Some(View::Ball)), "a send-out keeps the wide view: {sent:?}");
    }

    #[test]
    fn the_ball_is_in_play_until_it_clicks_or_breaks() {
        let mut p = Player::default();
        p.begin(vec![Beat::Throw(4), Beat::Rock, Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into()), Beat::Choose]);
        assert!(p.ball_in_play(), "queued");
        let mut steps = 0;
        while p.ball_in_play() && steps < 2000 {
            p.step(0.01, false, false);
            steps += 1;
        }
        p.step(0.01, false, false);
        assert!(p.showing_line() && !p.ball_in_play(), "the line after the click is on screen and the ball is done ({steps} steps)");
    }

    /// BL-3203: the click as FireRed times it. Every song stops with the catch's fanfare, 55 frames after the click's
    /// sound, and "Gotcha!" comes 275 frames after it, when the fanfare has played.
    #[test]
    fn the_click_stops_the_songs_and_waits_for_the_fanfare() {
        let mut p = Player::default();
        p.begin(vec![Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into())]);
        let (mut t, mut clicked, mut fanfare, mut stopped, mut line) = (0.0_f32, None, None, None, None);
        while line.is_none() && t < 20. {
            p.step(1. / 60., false, false);
            t += 1. / 60.;
            for ask in p.sounds.drain(..) {
                match ask {
                    Ask::Hook("ball.click") => clicked = Some(t),
                    Ask::Hook("catch.fanfare") => fanfare = Some(t),
                    _ => {}
                }
            }
            if p.songs_stopped && stopped.is_none() {
                stopped = Some(t);
            }
            if p.showing_line() {
                line = Some(t);
            }
        }
        let (clicked, fanfare, stopped, line) = (clicked.unwrap(), fanfare.unwrap(), stopped.unwrap(), line.unwrap());
        let frames = |a: f32, b: f32| ((b - a) * 60.).round() as i32;
        assert_eq!(frames(clicked, fanfare), 55, "the fanfare after the click's sound");
        assert_eq!(stopped, fanfare, "the songs stop as the fanfare begins");
        assert!((274..=277).contains(&frames(clicked, line)), "\"Gotcha!\" after the click's sound: {} frames", frames(clicked, line));
        assert!(!p.ball_in_play() && p.songs_stopped, "the catch's own song may start: the ball is done");
    }

    #[test]
    fn a_catch_throws_rocks_once_per_shake_then_breaks_out_or_clicks() {
        let line = |t: &str| ShowEvent::Line { text: t.into(), id: None };
        // Two shakes: throw, two rocks, the break-out and its line, the foe's turn, the buttons.
        let events = vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallBreakOut, line("Aargh! Almost had it!"), line("PIDGEY used TACKLE!")];
        let beats = turn_beats(&events, false, "Pidgey", true);
        assert_eq!(beats, vec![Beat::Throw(4), Beat::Rock, Beat::Rock, Beat::BreakOut, Beat::Line("Aargh! Almost had it!".into()), Beat::Line("PIDGEY used TACKLE!".into()), Beat::Choose]);
        // Caught: three rocks, the click, "Gotcha!", where it went, the return.
        let events = vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallRock, ShowEvent::BallClick, line("Gotcha! Pidgey was caught!")];
        let beats = turn_beats(&events, true, "Pidgey", false);
        assert_eq!(beats, vec![Beat::Throw(4), Beat::Rock, Beat::Rock, Beat::Rock, Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into()), Beat::Line("PIDGEY was sent to the PC.".into()), Beat::Return]);
        // No shake: straight out again.
        let events = vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallBreakOut, line("Oh no! The Pokémon broke free!")];
        assert_eq!(turn_beats(&events, false, "Rattata", true)[..2], [Beat::Throw(4), Beat::BreakOut]);
        // Played: the Pokemon is inside while the ball rocks, and back out after the break-out.
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        let events = vec![ShowEvent::BallThrow { ball: 4 }, ShowEvent::BallRock, ShowEvent::BallBreakOut, line("Aww! It appeared to be caught!")];
        p.chosen(turn_beats(&events, false, "Pidgey", true));
        let mut inside_while_rocking = false;
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            if matches!(p.ball, Some(Ball::Resting(_))) {
                inside_while_rocking |= p.inside[1] == 1.;
            }
            if p.choosing() {
                break;
            }
        }
        assert!(inside_while_rocking && p.choosing() && p.ball.is_none() && p.inside[1] == 0.);
    }

    #[test]
    fn a_new_turns_events_are_played_whole_and_additions_only_once() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Items added to the same list (a catch, then the foe's turn): only the new ones.
        assert_eq!(new_since(&l(&["a", "b", "c"]), 1, 2, 1), Some(l(&["c"])));
        assert_eq!(new_since(&l(&["a", "b"]), 1, 2, 1), None);
        // A move turn cleared it: the whole list, shorter or longer than before.
        assert_eq!(new_since(&l(&["d"]), 2, 3, 1), Some(l(&["d"])));
        assert_eq!(new_since(&l(&["d", "e", "f", "g"]), 2, 3, 1), Some(l(&["d", "e", "f", "g"])));
    }

    /// #225's read: at four times the game's speed the fanfare still has its own time before "Gotcha!" (the caught
    /// song must not start over it), and the low-HP beep stops with the songs.
    #[test]
    fn the_fanfare_keeps_its_time_at_any_speed_and_the_beep_stops_with_the_songs() {
        let mut p = Player::default();
        p.begin(vec![Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into())]);
        (p.speed, p.low_hp) = (4., true);
        let (mut t, mut fanfare, mut beep_stopped) = (0.0_f32, None, None);
        while !p.showing_line() && t < 20. {
            p.step(4. / 60., false, false);
            t += 1. / 60.;
            for ask in p.sounds.drain(..) {
                match ask {
                    Ask::Hook("catch.fanfare") => fanfare = Some(t),
                    Ask::Stop("hp.low") => beep_stopped = Some(t),
                    _ => {}
                }
            }
        }
        let fanfare = fanfare.unwrap();
        assert_eq!(beep_stopped, Some(fanfare), "the beep stops as the fanfare begins");
        assert!(t - fanfare >= 219. / 60., "the fanfare's own {:.2} s, at any speed", t - fanfare);
    }

    /// BL-3232: the box shows the new level as the full bar empties, not only when the buttons come back.
    #[test]
    fn a_level_gained_shows_in_the_box_as_the_full_bar_empties() {
        let mut p = Player::default();
        p.begin(vec![Beat::ExpFill { side: 0, from: 0, to: 10, max: 10, level_up: true, stats: Some((14, 16)) }, Beat::Line("PIDGEY grew to\nLV. 6!".into()), Beat::Choose]);
        p.boxes[0] = Some(BoxMon { side: 0, name: "Pidgey".into(), species: "pidgey".into(), level: 5, hp: 10, max: 10, status: Default::default(), form: None });
        let level = |p: &Player| p.boxes[0].as_ref().map(|b| b.level);
        let (mut steps, mut filling) = (0, 0);
        while !p.showing_line() && steps < 2000 {
            p.step(1. / 60., false, false);
            steps += 1;
            if p.exp_bar.is_some_and(|(value, _)| value > 0) {
                filling += 1;
                assert_eq!(level(&p), Some(5), "the old level while the bar fills and stands full");
            }
        }
        assert!(filling > 0 && p.showing_line());
        assert_eq!(level(&p), Some(6), "the new level once the bar has emptied, before its line");
        let hp = |p: &Player| p.boxes[0].as_ref().map(|b| (b.hp, b.max));
        assert_eq!(hp(&p), Some((14, 16)), "the new current and maximum HP arrive with the level");
    }

    #[test]
    fn game_speed_speeds_the_beats_up() {
        let time_to_choose = |speed: f32| {
            let mut p = Player::default();
            p.begin(start_beats("Pidgey", "Charmander"));
            let mut secs = 0.;
            while !p.choosing() {
                p.step(speed / 60., p.waiting_for_button(), false);
                secs += 1. / 60.;
            }
            secs
        };
        let one = time_to_choose(1.);
        let four = time_to_choose(4.);
        assert!(four < one / 3., "1x {one:.2} s, 4x {four:.2} s");
    }

    /// BL-3226, pages: a string is shown page by page and a page waits exactly when FireRed's text has a page break after it,
    /// so the eleven strings with a break only in the middle keep their last page free: "Will RED change POKéMON?" opens the
    /// chooser at once. Read from the strings by name; the shift question's two lines go through the director.
    #[test]
    fn a_page_waits_only_where_a_page_break_follows_it() {
        use firered_native_prototype::engine::{page_waits, waits_for_button};
        let all = firered_native_prototype::engine::active().expect("the engine's data");
        let middle = [
            "STRINGID_ENEMYABOUTTOSWITCHPKMN", "STRINGID_PKMNOBTAINEDXYOBTAINEDZ", "STRINGID_POKEFLUTECATCHY", "STRINGID_PLAYERLOSTAGAINSTENEMYTRAINER",
            "STRINGID_PLAYERWHITEOUT2", "STRINGID_PLAYERPAIDPRIZEMONEY", "STRINGID_PKMNTRANSFERREDSOMEONESPC", "STRINGID_PKMNTRANSFERREDBILLSPC",
            "STRINGID_PKMNBOXSOMEONESPCFULL", "STRINGID_PKMNBOXBILLSPCFULL",
        ];
        for id in middle {
            let pages = page_waits(&all.strings[id]);
            assert!(pages.len() >= 2, "{id} has several pages");
            assert!(pages[..pages.len() - 1].iter().all(|(_, waits)| *waits), "{id}: each page before the last waits");
            assert!(!waits_for_button(id), "{id}: its last page has no page break after it");
        }
        // sText_GhostWasMarowak is "The GHOST was MAROWAK!\\p\\n": its one page is followed by the break, so it waits.
        assert!(waits_for_button("STRINGID_GHOSTWASMAROWAK"));
        // The shift question as the field says it: the first page waits (its id carries the page mark), the question does not.
        let said = |id: &str, t: &str| ShowEvent::Line { text: t.into(), id: Some(id.into()) };
        let events = [said("STRINGID_ENEMYABOUTTOSWITCHPKMN#", "BUG CATCHER RICK is about to use CATERPIE."), said("STRINGID_ENEMYABOUTTOSWITCHPKMN", "Will RED change POKéMON?")];
        let mut p = Player::default();
        p.begin(turn_beats(&events, false, "PIDGEY", true));
        for _ in 0..600 {
            p.step(1. / 60., false, false);
        }
        assert!(p.waiting_for_button() && p.shown.len() == 1, "the first page holds for the button");
        p.step(1. / 60., true, false);
        for _ in 0..200 {
            p.step(1. / 60., false, false);
        }
        assert!(p.choosing() && p.shown.len() == 2, "the question passed by itself to the buttons");
        // A person's words from the field's script wait, every page.
        assert!(waits_for_button(firered_native_prototype::engine::SPEECH_ID));
    }

    /// BL-3288: the nickname question (a flow screen) clears the message box: the data line does not stay under it, and the next line
    /// shows as usual.
    #[test]
    fn a_flow_screen_clears_the_message_box() {
        let mut p = Player::default();
        p.begin(vec![Beat::Page("PIDGEY's data was
added to the POKéDEX.".into(), false), Beat::Flow(FlowStage::Ask), Beat::Line("PIDGEY was added to your team.".into()), Beat::Choose]);
        let mut cleared = false;
        let mut after = String::new();
        for frame in 0..3000 {
            // A passes the page; the screen answers itself once it has been up a while.
            p.step(1. / 60., frame % 5 == 0, false);
            if p.flow == Some(FlowStage::Ask) {
                cleared |= p.box_line().is_empty();
                assert!(p.box_line().is_empty(), "the data line is gone while the question is up");
                if frame % 7 == 0 {
                    p.flow_done = true;
                }
            } else if cleared && after.is_empty() {
                after = p.box_line();
            }
        }
        assert!(cleared, "the question was up");
        assert_eq!(after, "PIDGEY was added to your team.", "the next line shows again");
    }

    /// NICKNAME AFTER A CATCH (CT-3, the rules' row): `gotcha_beats` is given the row's own value (the field passes `nickname_after_catch`): FireRed original
    /// asks after "Gotcha!" (the question replaces the line that the Pokemon joined the team), Modern asks nothing and keeps the line.
    pub(crate) fn the_nickname_question_follows_a_catch_only_under_the_nickname_after_a_catch_row() {
        use firered_native_prototype::core::Rules;
        let base = || vec![Beat::Page("Gotcha! Pidgey was caught!".into(), false), Beat::Line("Pidgey was added to your team.".into()), Beat::Return];
        let firered = gotcha_beats(base(), "Pidgey", false, Rules::firered().nickname_after_catch());
        assert!(firered.contains(&Beat::Flow(FlowStage::Ask)) && !firered.contains(&Beat::Line("Pidgey was added to your team.".into())), "{firered:?}");
        let modern = gotcha_beats(base(), "Pidgey", false, Rules::modern().nickname_after_catch());
        assert_eq!(modern, base(), "Modern: no question, the line stays");
    }

    /// CT-2, CT-3 (BattleScript_SuccessBallThrow): after "Gotcha!" come, for a kind never caught, its data line and its Pokedex page, then the
    /// nickname question; with the question on, the line of this game's own for a Pokemon that joined the team is left out.
    #[test]
    fn what_follows_gotcha_is_firered_s_order() {
        let base = || vec![Beat::Page("Gotcha! Pidgey was caught!".into(), false), Beat::Line("Pidgey was added to your team.".into()), Beat::Return];
        let all = gotcha_beats(base(), "Pidgey", true, true);
        assert_eq!(all, vec![Beat::Page("Gotcha! Pidgey was caught!".into(), false), Beat::Page("PIDGEY's data was
added to the POKéDEX.".into(), false), Beat::Flow(FlowStage::Dex), Beat::Flow(FlowStage::Ask), Beat::Return]);
        // Not a first catch, no question (Modern): nothing is added and the line stays.
        assert_eq!(gotcha_beats(base(), "Pidgey", false, false), base());
        // A first catch without the question keeps the line, after the page.
        let page_only = gotcha_beats(base(), "Pidgey", true, false);
        assert_eq!(page_only[2], Beat::Flow(FlowStage::Dex));
        assert!(page_only.contains(&Beat::Line("Pidgey was added to your team.".into())));
    }

    /// The engine's own events of a first turn in which CHARIZARD holding `stone` Mega Evolves against VENUSAUR (the rule on, the
    /// Key Stone in the bag), and the battle after it. `shiny`: its trainer id and personality make it shiny.
    fn mega_turn(stone: &str, shiny: bool) -> (firered_native_prototype::battle::Battle, Vec<ShowEvent>) {
        use firered_native_prototype::battle::{Battle, Mon};
        crate::battle_screen::engine_set_modern(true);
        let d = firered_native_prototype::battle::Data::source();
        let all = firered_native_prototype::engine::active().expect("the battle data");
        let make = |kind: &str, held: Option<&str>| {
            let index = d.species.iter().position(|s| s.name == kind).unwrap();
            let mut m = Mon::create_at_level(&d, index, 50, [31; 6], [0; 6], 0).unwrap();
            m.moves = vec!["MOVE_SCRATCH".to_string()];
            m.pp = vec![all.moves["MOVE_SCRATCH"].pp as u8];
            (m.ot_id, m.personality) = (0, if shiny { 0 } else { 8 });
            if let Some(s) = held {
                m.held_item = Some(s.to_string());
                m.held_item_name = s.trim_start_matches("ITEM_").replace('_', " ");
            }
            m
        };
        let mut b = Battle::new(&d, 3);
        b.is_wild = false;
        b.flags = 3;
        b.mons[0] = make("Charizard", Some(stone));
        b.mons[1] = make("Venusaur", None);
        b.mega.rule = true;
        b.mega.key_stone[0] = true;
        b.mega_choose(true);
        b.play(&d, 0).unwrap();
        let events = b.show_events();
        (b, events)
    }
    fn says(b: &Beat, part: &str) -> bool {
        Player::text(b).is_some_and(|t| t.contains(part))
    }
    /// A player with the two boxes shown and `beats` chosen, its scenes `on`: stepped a frame at a time until the beats are done.
    /// For every frame: the look's id (if any), the first box's form, and what the director asked for.
    fn play_mega(beats: Vec<Beat>, on: bool) -> (Player, Vec<(Option<String>, Option<String>)>, Vec<Ask>) {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.scenes = on;
        for _ in 0..3000 {
            if p.choosing() {
                break;
            }
            p.step(1. / 60., false, false);
        }
        p.boxes = four([mon(0, "charizard", 150, 150, 0), mon(1, "venusaur", 150, 150, 0)]);
        p.sounds.clear();
        p.chosen(beats);
        let (mut frames, mut asked) = (Vec::new(), Vec::new());
        for _ in 0..1200 {
            p.step(1. / 60., false, false);
            asked.extend(std::mem::take(&mut p.sounds));
            frames.push((p.look.as_ref().map(|l| l.move_id.clone()), p.boxes[0].as_ref().and_then(|b| b.form.clone())));
            if p.choosing() {
                break;
            }
        }
        (p, frames, asked)
    }

    /// MG-10: the engine's events put the scene between the two lines; the scene is a look on the Pokemon whose model changes to the
    /// form's inside the look (not before it, not after), with the cry as the sphere breaks; the Pokemon wears the form from there
    /// on and in the battle's own state; and with the scenes off the model changes at once and no look is shown.
    #[test]
    fn a_mega_evolution_is_a_scene_between_its_two_lines_and_the_model_changes_inside_it() {
        let (b, events) = mega_turn("ITEM_CHARIZARDITE_X", false);
        let beats = turn_beats(&events, false, "VENUSAUR", true);
        let at = |f: &dyn Fn(&Beat) -> bool| beats.iter().position(|b| f(b)).unwrap_or_else(|| panic!("{beats:#?}"));
        let (react, scene, done) = (at(&|b| says(b, "KEY STONE")), at(&|b| matches!(b, Beat::Mega { .. })), at(&|b| says(b, "Mega Evolved")));
        assert!(react < scene && scene < done, "{beats:#?}");
        assert_eq!(beats[scene], Beat::Mega { side: 0, key: "charizard_mega_x".into(), shiny: false });
        let scene_beats = vec![beats[scene].clone()];

        let (p, frames, asked) = play_mega(scene_beats.clone(), true);
        let first = frames.iter().position(|(look, _)| look.as_deref() == Some("MEGA:charizard_mega_x")).expect("the look plays");
        let swapped = frames.iter().position(|(_, form)| form.is_some()).expect("the model changes");
        let last = frames.iter().rposition(|(look, _)| look.is_some()).unwrap();
        assert!(first < swapped && swapped < last, "the model changes inside the look: {first} {swapped} {last}");
        assert!(frames[..swapped].iter().all(|(_, form)| form.is_none()), "its own model until then");
        assert_eq!(frames[last].1.as_deref(), Some("charizard_mega_x"));
        assert!(asked.iter().any(|a| matches!(a, Ask::Cry { .. })), "it cries as the sphere breaks: {asked:?}");
        assert!(p.look.is_none() && p.looks_seen == vec!["charizard_mega_x".to_string()], "the form is seen for the POKéDEX");

        // The battle's own state keeps it: its model is the form's after the turn, and again on coming back in.
        assert_eq!(b.mons[0].form_key().as_deref(), Some("charizard_mega_x"));
        assert_eq!(p.kind_on(0, false, &b), "charizard_mega_x");
        let back = ShowEvent::SwitchInAnim { side: 0, name: "CHARIZARD".into(), species: "Charizard".into(), level: 50, hp: 150, max: 150, status: 0, ball: 4, form: b.mons[0].form_key() };
        let sent = beats_of(&[back], false, "", Some(true));
        assert!(sent.iter().any(|b| matches!(b, Beat::SendOut(m, _) if m.model_key() == "charizard_mega_x")), "{sent:#?}");

        // Scenes off: at once, no look.
        let (p, frames, _) = play_mega(scene_beats, false);
        assert!(frames.iter().all(|(look, _)| look.is_none()), "no scene");
        assert_eq!(frames[0].1.as_deref(), Some("charizard_mega_x"));
        assert!(p.looks_seen.contains(&"charizard_mega_x".to_string()));
    }

    /// MG-10: a shiny Pokemon's form is the form's shiny model (and is the same form for the POKéDEX); the other stone's form is
    /// the other form.
    #[test]
    fn a_shiny_mega_wears_the_forms_shiny_model() {
        let (b, events) = mega_turn("ITEM_CHARIZARDITE_Y", true);
        let beats = turn_beats(&events, false, "VENUSAUR", true);
        let scene = beats.iter().find(|b| matches!(b, Beat::Mega { .. })).cloned().expect("the scene");
        assert_eq!(scene, Beat::Mega { side: 0, key: "charizard_mega_y".into(), shiny: true });
        let (p, frames, _) = play_mega(vec![scene], true);
        assert_eq!(frames.last().unwrap().1.as_deref(), Some("charizard_mega_y_shiny"));
        assert_eq!(p.looks_seen, vec!["charizard_mega_y".to_string()]);
        assert_eq!(b.mons[0].form_key().as_deref(), Some("charizard_mega_y_shiny"));
        assert_eq!(p.kind_on(0, false, &b), "charizard_mega_y_shiny");
    }

    /// WRAPPED has no status animation in FireRed: BattleScript_WrapTurnDmg plays B_ANIM_TURN_TRAP (General_TurnTrap) on the trapped
    /// Pokemon each turn it is hurt: the tendrils for WRAP and BIND, a script of its own for FIRE SPIN, WHIRLPOOL, CLAMP and SAND TOMB.
    /// All on the trapped side alone; and every status condition's event is the look of its own row.
    #[test]
    fn a_trapped_turn_plays_its_own_animation_on_the_trapped_side_and_each_status_has_a_look() {
        let on = |beats: &[Beat], side: usize, id: &str| beats.iter().any(|b| matches!(b, Beat::MoveLook { side: s, target, move_id, at_self: true, plays: true, .. } if *s == side && *target == side && move_id == id));
        let trap = |m: &str| turn_beats(&[ShowEvent::PlayAnimation { side: 1, anim: format!("B_ANIM_TURN_TRAP:{m}"), arg: 0 }], false, "", true);
        assert!(on(&trap("MOVE_WRAP"), 1, "B_ANIM_TURN_TRAP_BIND") && on(&trap("MOVE_BIND"), 1, "B_ANIM_TURN_TRAP_BIND"));
        assert!(on(&trap("MOVE_FIRE_SPIN"), 1, "B_ANIM_TURN_TRAP_FIRE_SPIN") && on(&trap("MOVE_WHIRLPOOL"), 1, "B_ANIM_TURN_TRAP_WHIRLPOOL"));
        assert!(on(&trap("MOVE_CLAMP"), 1, "B_ANIM_TURN_TRAP_CLAMP") && on(&trap("MOVE_SAND_TOMB"), 1, "B_ANIM_TURN_TRAP_SAND_TOMB"));
        let status = |e: ShowEvent| turn_beats(&[e], false, "", true);
        let s1 = |status| ShowEvent::StatusAnimation { side: 0, status };
        let s2 = |status2| ShowEvent::Status2Animation { side: 0, status2 };
        for (e, id) in [
            (s1(1 << 5), "B_ANIM_STATUS_FRZ"), (s1(1 << 3), "B_ANIM_STATUS_PSN"), (s1(1 << 4), "B_ANIM_STATUS_BRN"), (s1(2), "B_ANIM_STATUS_SLP"),
            (s1(1 << 6), "B_ANIM_STATUS_PRZ"), (s2(1 << 16), "B_ANIM_STATUS_INFATUATION"), (s2(1), "B_ANIM_STATUS_CONFUSION"),
            (s2(1 << 28), "B_ANIM_STATUS_CURSED"), (s2(1 << 27), "B_ANIM_STATUS_NIGHTMARE"),
        ] {
            assert!(on(&status(e), 0, id), "{id}");
        }
        // LEECH SEED's drain (General_LeechSeedDrain goes to Move_ABSORB): ABSORB's look runs from the seeder's side to the drained one.
        let drain = turn_beats(&[ShowEvent::PlayAnimation { side: 1, anim: "B_ANIM_LEECH_SEED_DRAIN".into(), arg: 0 }], false, "", true);
        assert!(drain.iter().any(|b| matches!(b, Beat::MoveLook { side: 0, target: 1, move_id, plays: true, .. } if move_id == "MOVE_ABSORB")));
        let other = turn_beats(&[ShowEvent::PlayAnimation { side: 1, anim: "B_ANIM_TURN_TRAP".into(), arg: 0 }], false, "", true);
        assert!(!other.iter().any(|b| matches!(b, Beat::MoveLook { .. })));
    }
}
