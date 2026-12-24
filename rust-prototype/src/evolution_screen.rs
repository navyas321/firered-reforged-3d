//! Evolution, as Let's Go stages it, with FireRed's words, music and rules (BL-3010, BL-3229). After a battle in which a team
//! member levelled up, each one at or past its kind's evolution level evolves, in team order (and one a stone evolves, from the
//! team screen: the same scene). The scene is a 3D stage of its own on a render layer far from every map, drawn into a picture
//! that fills the screen under FireRed's text box: a dark stage with a soft floor glow, the Pokémon's live model in the middle,
//! the camera slowly pushing in. Its steps and times are the table below (`step_at`, `look_at`; FireRed's own frame counts, about 19 seconds):
//! charge (small lights fly in from all round, faster and more), white (the model all white and glowing: the evolution
//! scene's `white` in the Let's Go material), ball (it shrinks into a ball of light that pulses, each pulse larger and quicker:
//! where FireRed swaps its two white pictures), burst (the ball flashes to a full white screen with rays; behind the white the
//! stage turns bright and warm), reveal (the NEW kind stands there white, the white drains to its colours, dust falls, the
//! camera pulls back); then its cry, FireRed's fanfare and "Congratulations!", which waits for a button (A or B).
//!
//! FireRed's own order (evolution_scene.c): "What? X is evolving!" (no button), the kind's cry, MUS_EVOLUTION_INTRO (263) as an
//! effect, then MUS_EVOLUTION (264) when it is over; at the end the new kind's cry, then MUS_EVOLVED (259) with the line.
//! The old kind stays until the burst's white hides the change (`SWAP_AT`): the evolution is applied there, so a stop before
//! the burst changes nothing.
//!
//! STOP is a tap of B (FireRed: B held, heldKeys == B_BUTTON, lines 653 to 662; here a NEW press, stop_tap, BL-3229), counted from
//! 0.5 s until the burst begins. Then the ball or the white grows back into the old model in its colours (0.8 s), the music
//! stops, the old kind's cry sounds and "Huh? X stopped evolving!" waits for a button; it is offered again at its next level-up.
//! A held button hurries nothing. A kind without a Let's Go model keeps its picture (the battle picture) through the same steps.
//! Only the level method acts after a battle, and only into a kind the battles can run (N-11: otherwise it waits for a later
//! level-up).
//!
//! The same stage plays an in-game trade (`Trade`, trade_scene.c DoInGameTradeScene; a script's `special DoInGameTradeScene`): the
//! player's Pokémon goes into its ball ("X will be sent to Y." with its cry, "Bye-bye, X!"), the two balls cross (SE_WARP_OUT,
//! SE_WARP_IN) and the other Pokémon's ball comes down, bounces and opens; the new Pokémon stands there ("Y sent over Z." with its
//! cry), FireRed's fanfare (MUS_EVOLVED), "Take good care of Z!" until A. The music is MUS_EVOLUTION all through, as
//! FireRed's STATE_START plays it. Its times are `trade_look` and the TRADE_ table, FireRed's frame counts (60 a second) where
//! the C has them (80 frames to "Bye-bye", 250 frames of fanfare before "Take good care", 60 frames after it); B stops nothing.
use super::letsgo_material::{self, FieldMaterial};
use super::models::{self, Catalog, Role};
use super::persistence::Session;
use super::sound_device::SoundPlayer;
use super::trade_cable;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Fonts};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{RenderTarget, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use firered_native_prototype::sound::{CryMode, Kind};
use std::collections::{HashMap, VecDeque};

// ---- The scene's table: every time, in seconds from its start, and every size, in model heights --------------------------
// BL-3262: FireRed's own frame counts (evolution_graphics.c, evolution_scene.c), at 60 a second: the sparkles that spiral up
// 64 + 96 = 160 frames and arc down 96 (EvolutionSparkles_SpiralUpward, _ArcDown: 256), then CycleEvolutionMonSprite's 60
// swaps of the two pictures, each one's speed 2 more than the last from 10 to 128 (240 / speed frames and one to choose
// the next: 405), then the sparkles circling in 48 and the spray 128 (white at its frame 32), the screen restored in 16.
/// FireRed's frames in seconds.
const fn frames(n: u32) -> f32 {
    n as f32 / 60.
}
/// The intro before the charge: the old kind's cry, the intro jingle (MUS_EVOLUTION_INTRO, about 2.5 s) and the background's
/// fade to black (16 steps of 4 frames: 64) that comes before FireRed's first sparkle.
const INTRO_SECS: f32 = 1.0 + 2.5 + frames(64);
/// The charge begins: small lights fly in (FireRed's spiral and arc: 256 frames).
pub(super) const CHARGE_AT: f32 = INTRO_SECS;
/// The model turns all white and glows: FireRed's cycle of the two pictures begins (405 frames, the cancelable window).
pub(super) const WHITE_AT: f32 = CHARGE_AT + frames(256);
/// It shrinks into a ball of light that pulses.
pub(super) const BALL_AT: f32 = WHITE_AT + 1.5;
/// The sparkles close in (48 frames) and the spray flashes to a white screen with rays; the stage turns bright and warm behind
/// it. From here B no longer stops it.
pub(super) const BURST_AT: f32 = WHITE_AT + frames(405 + 48);
/// The new kind stands there white; the white drains; dust falls; the camera pulls back.
pub(super) const REVEAL_AT: f32 = BURST_AT + 0.4;
/// The new kind's cry, the fanfare and "Congratulations!": the spray's 128 frames and the restored screen's 16 after the burst.
pub(super) const END_AT: f32 = REVEAL_AT + 2.0;
/// The evolution is applied (the white screen is full: FireRed's flash at the spray's frame 32).
const SWAP_AT: f32 = BURST_AT + frames(32);
// The stop window closes before the evolution is applied, and the scene does not end before it.
const _: () = assert!(STOP_FROM < BURST_AT && BURST_AT <= SWAP_AT && SWAP_AT < END_AT);
/// The old kind's cry sounds at 0.0; the intro (263) after it, then song 264 when the intro is over (at the latest at SONG_LATEST).
const INTRO_AT: f32 = 1.0;
const SONG_LATEST: f32 = 4.0;
/// The white grows back into the old model over this long when the evolution is stopped.
const STOP_BACK_SECS: f32 = 0.8;
/// The line stands this long before the stop button counts.
pub(super) const STOP_ARM_SECS: f32 = 0.5;
/// The camera's distance from the model's middle: far at the start, near at the burst, back in the reveal; a stopped scene rests.
const DOLLY_FAR: f32 = 2.9;
const DOLLY_NEAR: f32 = 2.2;
const DOLLY_BACK: f32 = 2.7;
const DOLLY_REST: f32 = 2.5;
/// The ball pulses from PULSE_F0 to PULSE_F1 times a second over the ball's three seconds.
const PULSE_F0: f32 = 1.2;
const PULSE_F1: f32 = 4.2;
/// The model stands this much above the middle of the picture (the text box takes the bottom), as a share of the distance.
const LIFT: f32 = 0.085;
/// How many lights fly in, and how many specks of dust fall.
const LIGHTS: u32 = 56;
const DUST: u32 = 44;
const RAYS: u32 = 16;

/// The scene's steps by their time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Start,
    Charge,
    White,
    Ball,
    Burst,
    Reveal,
    End,
}

/// Which step the scene is in at `t` seconds.
pub(super) fn step_at(t: f32) -> Step {
    match t {
        t if t < CHARGE_AT => Step::Start,
        t if t < WHITE_AT => Step::Charge,
        t if t < BALL_AT => Step::White,
        t if t < BURST_AT => Step::Ball,
        t if t < REVEAL_AT => Step::Burst,
        t if t < END_AT => Step::Reveal,
        _ => Step::End,
    }
}

/// FireRed's B cancels in one state only: EVOSTATE_WAIT_CYCLE_MON_SPRITE, while the Pokémon's picture cycles to the new
/// kind's (evolution_scene.c, Task_EvolutionScene), never during the intro, the sparkles before it or the sparks after it
/// (BL-3261). Here that is the model going white and shrinking into the ball: from WHITE_AT until the burst begins.
pub(super) const STOP_FROM: f32 = WHITE_AT;

/// B stops it only in FireRed's cancelable window (STOP_FROM until the burst begins; stop_tap arms the button); a press at
/// any other moment does nothing and never skips the animation.
pub(super) fn stoppable(scene_secs: f32) -> bool {
    (STOP_FROM..BURST_AT).contains(&scene_secs)
}

/// What the stage shows at one moment: the one place the table above becomes pictures (the stage reads nothing else).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// The old kind: its size against its own (0 gone, 1 whole) and how white (0 its colours, 1 all white).
    pub old_size: f32,
    pub old_white: f32,
    /// The new kind, the same; it is there from the swap.
    pub new_size: f32,
    pub new_white: f32,
    /// The ball of light's radius, the halo's brightness, the lights flying in, the rays, the warm stage, the dust: 0 to 1
    /// (the ball in model heights).
    pub ball: f32,
    pub glow: f32,
    pub charge: f32,
    pub rays: f32,
    pub warm: f32,
    pub dust: f32,
    /// The white over the whole screen (0 none, 1 all white).
    pub flash: f32,
    /// The camera's distance from the middle of the model, in model heights, and whether it looks at the new kind.
    pub dolly: f32,
    pub focus_new: bool,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

impl Look {
    /// The old kind standing in its colours on the dark stage: the start, and where a stopped scene comes back to.
    pub(super) fn rest() -> Look {
        Look { old_size: 1., old_white: 0., new_size: 0., new_white: 1., ball: 0., glow: 0., charge: 0., rays: 0., warm: 0., dust: 0., flash: 0., dolly: DOLLY_REST, focus_new: false }
    }

    /// `self` moved `k` (0 to 1) of the way to `to`.
    pub(super) fn toward(self, to: Look, k: f32) -> Look {
        let k = smooth(k);
        Look {
            old_size: lerp(self.old_size, to.old_size, k),
            old_white: lerp(self.old_white, to.old_white, k),
            new_size: lerp(self.new_size, to.new_size, k),
            new_white: lerp(self.new_white, to.new_white, k),
            ball: lerp(self.ball, to.ball, k),
            glow: lerp(self.glow, to.glow, k),
            charge: lerp(self.charge, to.charge, k),
            rays: lerp(self.rays, to.rays, k),
            warm: lerp(self.warm, to.warm, k),
            dust: lerp(self.dust, to.dust, k),
            flash: lerp(self.flash, to.flash, k),
            dolly: lerp(self.dolly, to.dolly, k),
            focus_new: self.focus_new && to.focus_new,
        }
    }
}

/// The stage at `t` seconds into the scene (after END_AT it stands as it ends).
pub(super) fn look_at(t: f32) -> Look {
    let t = t.clamp(0., END_AT);
    let ramp = |from: f32, to: f32| smooth((t - from) / (to - from));
    let dolly = if t < REVEAL_AT { lerp(DOLLY_FAR, DOLLY_NEAR, t / REVEAL_AT) } else { lerp(DOLLY_NEAR, DOLLY_BACK, ramp(REVEAL_AT, END_AT)) };
    // The ball: it grows out of the shrinking model and pulses, each pulse larger and quicker; the burst swells it and it is gone.
    let tau = (t.min(BURST_AT) - BALL_AT).max(0.);
    let span = BURST_AT - BALL_AT;
    let u = (tau / span).clamp(0., 1.);
    let phase = std::f32::consts::TAU * (PULSE_F0 * tau + 0.5 * (PULSE_F1 - PULSE_F0) / span * tau * tau);
    let pulse = 0.5 - 0.5 * phase.cos();
    let amp = 0.12 + 0.38 * u;
    let base = 0.16 + 0.22 * u;
    let ball = ramp(BALL_AT, BALL_AT + 1.0) * base * (1. + amp * pulse) * (1. + 6. * ramp(BURST_AT, BURST_AT + 0.3)) * (1. - ramp(BURST_AT + 0.3, BURST_AT + 0.6));
    let after = 1. - 0.75 * ramp(REVEAL_AT, END_AT);
    Look {
        old_size: 1. - ramp(BALL_AT, BALL_AT + 1.0),
        old_white: ramp(WHITE_AT, WHITE_AT + 0.6),
        new_size: if t >= SWAP_AT { 1. } else { 0. },
        new_white: 1. - ramp(REVEAL_AT + 0.3, REVEAL_AT + 1.7),
        ball,
        glow: (0.55 * ramp(WHITE_AT, BALL_AT) + 0.45 * ramp(BALL_AT, BALL_AT + 1.0)) * after,
        charge: ramp(CHARGE_AT, WHITE_AT) * (1. - ramp(BALL_AT, BALL_AT + 1.0)),
        rays: (0.25 * ramp(BALL_AT + 1., BURST_AT) + 0.75 * ramp(BURST_AT, BURST_AT + 0.4)) * (1. - 0.6 * ramp(REVEAL_AT, END_AT)),
        warm: ramp(BURST_AT + 0.35, BURST_AT + 0.65),
        dust: ramp(REVEAL_AT, REVEAL_AT + 0.8),
        flash: ramp(BURST_AT, BURST_AT + 0.45) * (1. - ramp(BURST_AT + 0.7, REVEAL_AT + 0.4)),
        dolly,
        focus_new: t >= SWAP_AT,
    }
}

/// The stage `t` seconds into a trade (trade_cable::stage): the player's Pokémon taken into its ball (it shrinks and whitens), the
/// other one standing out of its ball white and draining to its colours; the balls themselves are `trade_cable::stage(t).balls`.
pub(super) fn trade_look(m: trade_cable::Mode, t: f32) -> Look {
    let v = trade_cable::stage(m, t);
    Look {
        old_size: v.old_size,
        old_white: v.old_white,
        new_size: v.new_size,
        new_white: v.new_white,
        ball: 0.,
        glow: v.glow,
        charge: 0.,
        rays: 0.,
        warm: 0.,
        dust: if v.focus_new && m == trade_cable::Mode::Fire { smooth((t - trade_cable::start(m, trade_cable::Beat::Show) - 0.3) / 0.8) * (1. - smooth((t - trade_cable::start(m, trade_cable::Beat::NewMsg)) / 2.)) } else { 0. },
        flash: 0.,
        dolly: DOLLY_REST,
        focus_new: v.focus_new,
    }
}

/// How a run's trade is shown (FireRed's cable part for anything that is not a trade).
pub(super) fn trade_mode(run: &Run) -> trade_cable::Mode {
    run.trade.as_ref().map_or_else(Default::default, |t| t.mode)
}

/// FireRed's four lines of the trade (strings.c gText_XWillBeSentToY, gText_ByeByeVar1, gText_XSentOverY, gText_TakeGoodCareOfX) at `t`;
/// none while the cable part is on (the window is cleared there).
fn trade_line(run: &Run, trade: &Trade, t: f32) -> String {
    match trade_cable::line(trade.mode, t) {
        trade_cable::Line::Nothing => String::new(),
        trade_cable::Line::WillBeSent => format!("{} will be\nsent to {}.", run.name, trade.ot_name),
        trade_cable::Line::ByeBye => format!("Bye-bye, {}!", run.name),
        trade_cable::Line::SentOver => format!("{} sent over {}.", trade.ot_name, trade.new_name),
        trade_cable::Line::TakeCare => format!("Take good care of {}!", trade.new_name),
    }
}

/// The look of a stopped scene `s` seconds after the stop, which came at `at` seconds into it: what was there grows back.
pub(super) fn stopped_look(at: f32, s: f32) -> Look {
    look_at(at).toward(Look::rest(), s / STOP_BACK_SECS)
}

/// STOP is a tap of B, as in FireRed, and only a tap MEANT for this scene: the button counts once the line has
/// stood for STOP_ARM_SECS and every stop key has been seen up since (`armed`); from then a new press stops it.
/// B is also the button to RUN and the button for BACK: a B pressed to run on as the battle ends, in the moment
/// the scene opens, is no tap meant for it and stops nothing (the owner's WEEDLE was stopped that way at level 7
/// and evolved at level 8: the only input that stops an evolution on a controller is a new press of B in the
/// field's button map; a held button gives no new press, and A, the keyboard and the mouse were ruled out).
pub(super) fn stop_tap(armed: &mut bool, scene_secs: f32, new_press: bool, down: bool) -> bool {
    if !*armed {
        *armed = scene_secs >= STOP_ARM_SECS && !down;
        return false;
    }
    new_press
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    /// "What? X is evolving!": the scene running (seconds so far, 0 to END_AT).
    Hold(f32),
    /// Stopped at this many seconds into the scene; the old kind growing back (seconds since the stop).
    Stopping(f32, f32),
    /// "Congratulations! ..." until A or B.
    Done,
    /// "Huh? X stopped evolving!" until A or B.
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub slot: usize,
    /// The name of the Pokémon on the stage at the start (its nickname): the one evolving, or the one sent away.
    pub name: String,
    /// The kind it becomes, or (a trade) the kind it is traded for.
    pub into: u16,
    pub phase: Phase,
    /// Set for an in-game trade: the same stage, FireRed's trade scene's lines (`trade_look`, `trade_balls`).
    pub trade: Option<Trade>,
}

/// What an in-game trade's scene says and shows besides the Pokémon sent: the other trainer's name, the nickname of the Pokémon that
/// comes (STR_VAR_1 and STR_VAR_3 of TradeBufferOTnameAndNicknames) and the balls of the two (the player's own, and the POKe BALL
/// of the one coming).
#[derive(Clone, Debug)]
pub(super) struct Trade {
    pub ot_name: String,
    pub new_name: String,
    pub balls: [u16; 2],
    /// The form of the Pokémon that comes (FV-3: an Alolan trader's).
    pub into_form: u8,
    /// FireRed's cable part, or Let's Go's own trade scene where the player's files have it (`trade_scene::mode`).
    pub mode: trade_cable::Mode,
    /// The sent Pokémon sits in a box (box, place) and is a copy here (D-566): it is read and replaced there, never in the party.
    pub boxed: Option<(usize, usize, firered_native_prototype::core::Pokemon)>,
    /// The mail the Pokémon that comes holds (GetInGameTradeMail: a row with a MAIL item), given to it when it arrives.
    pub mail: Option<firered_native_prototype::mail::Mail>,
}

/// Two trades are the same when everything but the boxed copy's body is: it is told by where it sits and its species and level.
impl PartialEq for Trade {
    fn eq(&self, other: &Self) -> bool {
        let boxed = |t: &Trade| t.boxed.as_ref().map(|(b, p, m)| (*b, *p, m.species, m.level));
        self.ot_name == other.ot_name && self.new_name == other.new_name && self.balls == other.balls && self.into_form == other.into_form && self.mode == other.mode && boxed(self) == boxed(other)
    }
}

/// The Pokémon a run is about: a trade's boxed one, else the party's in the run's slot.
fn sent<'a>(run: &'a Run, session: &'a Session) -> Option<&'a firered_native_prototype::core::Pokemon> {
    match run.trade.as_ref().and_then(|t| t.boxed.as_ref()) {
        Some((_, _, m)) => Some(m),
        None => session.state.party.get(run.slot),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub line: String,
    /// The kind on the stage (the new one from the swap).
    pub kind: u16,
    pub prompts: Vec<(String, String)>,
}

/// What this run has done already: each sound and the change once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cues {
    started: bool,
    cried: bool,
    started_cry: bool,
    intro: bool,
    song_on: bool,
    swapped: bool,
    fanfare_waits: bool,
    // A trade's sounds (trade_cable::cues, the frame each is due) and its cries, each once (`trade_update`).
    cue: u16,
    sent_over: bool,
}

/// The scene's clock stands still while this is set. A team-smoke run sets it while it waits for the game to settle after a key or for a
/// still to be taken (team_smoke::hold_scene), so each still is of the moment its time names, however long the PC takes to draw it. Never
/// set in play.
#[derive(Resource, Default)]
pub(super) struct ClockHeld(pub bool);

#[derive(Resource, Default)]
pub(super) struct Evolution {
    /// Team slots to look at, in team order, after the battle that levelled them.
    pub queue: VecDeque<usize>,
    pub run: Option<Run>,
    pub just_closed: bool,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    /// The stop button may stop the scene on screen (stop_tap).
    stop_armed: bool,
    cues: Cues,
    /// A trade's Pokémon that comes (CreateInGameTradePokemon's gEnemyParty[0]): it takes the sent one's place when the ball opens.
    pub incoming: Option<firered_native_prototype::core::Pokemon>,
    /// An egg hatching (hatch_screen.rs): its own scene, held here so the field and the music see one scene at a time.
    pub hatch: Option<super::hatch_screen::HatchRun>,

    /// The team's levels and whether each stood when the battle began, and whether it was a duel (see `update`).
    friend: Option<(Vec<(u8, bool)>, bool)>,
}

impl Evolution {
    /// One frame of a trade's run (`trade_update`, then the fanfare after the cry); true when A has ended it, which clears the run.
    /// The one place a trade is advanced: the game's update and the tests' keys both come here.
    pub(super) fn advance_trade(&mut self, session: &mut Session, sound: &mut SoundPlayer, dt: f32, ok: bool) -> bool {
        let Some(run) = self.run.as_mut().filter(|r| r.trade.is_some()) else { return false };
        let done = trade_update(run, &mut self.cues, &mut self.incoming, session, sound, dt, ok);
        if done {
            self.run = None;
            self.cues = Cues::default();
            self.just_closed = true;
        }
        fanfare_after_cry(&mut self.cues, sound);
        done
    }

    pub fn blocks_field(&self) -> bool {
        self.run.is_some() || self.hatch.is_some() || self.just_closed
    }

    /// The song the scene wants (music.rs): silence until FireRed's evolution song comes in after its intro, and silence again
    /// from the moment the evolution is applied (FireRed's m4aMPlayAllStop at EVOSTATE_RESTORE_SCREEN, before the new kind's
    /// cry and the fanfare) or stopped; None when no scene runs, and then the map's own song is wanted again (BL-3262,
    /// BL-3263: the evolution song never plays on through the lines that wait or into the overworld).
    pub fn theme(&self) -> Option<&'static str> {
        if let Some(hatch) = &self.hatch {
            return Some(hatch.theme());
        }
        let run = self.run.as_ref()?;
        // FireRed's STATE_START: PlayNewMapMusic(MUS_EVOLUTION) for the whole trade.
        if run.trade.is_some() {
            return Some("song-264");
        }
        Some(match run.phase {
            Phase::Hold(_) if self.cues.song_on && !self.cues.swapped => "song-264",
            _ => super::music::NO_SONG,
        })
    }
}

/// FireRed's three lines (battle_message.c gText_PkmnIsEvolving, gText_CongratsPkmnEvolved,
/// gText_PkmnStoppedEvolving), without their control codes.
pub(super) fn line(run: &Run, into_name: &str) -> String {
    if let Some(trade) = &run.trade {
        return match run.phase {
            Phase::Hold(t) => trade_line(run, trade, t),
            _ => trade_line(run, trade, trade_cable::end_at(trade.mode)),
        };
    }
    match run.phase {
        Phase::Hold(_) | Phase::Stopping(..) => format!("What?\n{} is evolving!", run.name),
        Phase::Done => format!("Congratulations! Your {}\nevolved into {into_name}!", run.name),
        Phase::Stopped => format!("Huh? {}\nstopped evolving!", run.name),
    }
}

/// The next run from the queue: the first slot whose Pokémon evolves by level now into a kind the battles
/// can run.
pub(super) fn next_run(queue: &mut VecDeque<usize>, session: &Session, runnable: impl Fn(u16) -> bool) -> Option<Run> {
    while let Some(slot) = queue.pop_front() {
        let Some(m) = session.state.party.get(slot) else { continue };
        if m.hp == 0 {
            continue;
        }
        // An EVERSTONE holder does not evolve (GetEvolutionTargetSpecies, D-275).
        if let Some(into) = session.state.evolves_into(&session.data, m, super::persistence::pc_clock_secs()).filter(|k| runnable(*k)) {
            let name = m.nickname.clone().unwrap_or_else(|| super::team_screen::species_name(&session.data, m.species));
            return Some(Run { slot, name, into, phase: Phase::Hold(0.), trade: None });
        }
    }
    None
}

/// Starts after a battle has fully ended, runs the phases, applies the evolution when the white screen is full.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut evo: ResMut<Evolution>,
    mut session: ResMut<Session>,
    mut battle: ResMut<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    keys: Res<ButtonInput<KeyCode>>,
    (time, held): (Res<Time<Real>>, Res<ClockHeld>),
    mut hand: ResMut<super::hand_back::HandBack>,
    mut sound: ResMut<SoundPlayer>,
) {
    let evo = &mut *evo;
    evo.just_closed = false;
    // The friendship a battle moves (evolution_rules::friendship_after_battle): the team as it stood when the battle began, set against the
    // team when it is over. (The second field is for a Master Trainer's duel, 0.25.0: a copy of one Pokemon moves none; false until that branch
    // meets this one and sets it from `battle.duel`.)
    if battle.active && evo.friend.is_none() {
        evo.friend = Some((session.state.party.iter().map(|p| (p.level, p.hp > 0)).collect(), false));
    }
    if !battle.active && !director.returning() {
        if let Some((before, duel)) = evo.friend.take() {
            if !duel {
                let foe = battle.battle.mons[1].level as u8;
                let Session { data, state, .. } = &mut *session;
                if before.len() == state.party.len() {
                    firered_native_prototype::evolution_rules::friendship_after_battle(data, &mut state.party, &before, foe);
                }
            }
        }
    }
    if battle.active || director.returning() {
        return;
    }
    if !battle.evolve_after.is_empty() {
        let mut slots: Vec<usize> = battle.evolve_after.drain(..).collect();
        slots.sort_unstable();
        slots.dedup();
        evo.queue.extend(slots);
    }
    if evo.run.is_none() {
        // A kind the battles can run (N-11): it has battle data.
        let kinds = &battle.data.species;
        let data = &session.data;
        let runnable = |k: u16| {
            let key = super::models::species_key(data, k);
            kinds.iter().any(|s| s.name.eq_ignore_ascii_case(&key))
        };
        evo.run = next_run(&mut evo.queue, &session, runnable);
        evo.stop_armed = false;
        evo.cues = Cues::default();
        return;
    }
    // A run another part started (a stone, from the team screen) begins here, all the same.
    if !evo.cues.started {
        evo.cues = Cues { started: true, ..default() };
        evo.stop_armed = false;
    }
    let dt = if held.0 { 0. } else { time.delta_secs() };
    const STOP_KEYS: [KeyCode; 3] = [KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape];
    let new_stop_press = STOP_KEYS.iter().any(|k| keys.just_pressed(*k));
    let scene_secs = match evo.run.as_ref().map(|r| r.phase) {
        Some(Phase::Hold(s)) => s,
        _ => 0.,
    };
    let stop = stop_tap(&mut evo.stop_armed, scene_secs, new_stop_press, STOP_KEYS.iter().any(|k| keys.pressed(*k)));
    // A or B goes on from the two lines that wait: a new press only, never a held button.
    let ok = [KeyCode::Space, KeyCode::Enter].iter().any(|k| keys.just_pressed(*k)) || new_stop_press;
    let Some(run) = evo.run.as_mut() else { return };
    let cry = |sound: &mut SoundPlayer, species: u16| sound.sounds.cry(species, CryMode::Normal, 0);
    if run.trade.is_some() {
        // A trade: B stops nothing, and the scene's end is A.
        if evo.advance_trade(&mut session, &mut sound, dt, ok) {
            hand.by_key();
        }
        return;
    }
    match run.phase {
        Phase::Hold(s) if stop && stoppable(s) => {
            run.phase = Phase::Stopping(s, 0.);
            // FireRed's m4aMPlayAllStop: the intro and the song stop.
            sound.sounds.stop_effect("MUS_EVOLUTION_INTRO");
        }
        Phase::Hold(s) => {
            let t = s + dt;
            let old = session.state.party.get(run.slot).map(|m| m.species);
            if !evo.cues.cried {
                // The old kind's cry, then (a moment later) the intro.
                evo.cues.cried = true;
                if let Some(old) = old {
                    cry(&mut sound, old);
                }
            }
            if !evo.cues.intro && t >= INTRO_AT {
                evo.cues.intro = true;
                if let Some(n) = firered_native_prototype::sound::song_number("MUS_EVOLUTION_INTRO") {
                    sound.sounds.effect_number(n);
                }
            }
            // The song comes in when the intro is over (FireRed: `!IsSEPlaying()`), at the latest at SONG_LATEST.
            if evo.cues.intro && !evo.cues.song_on && (sound.sounds.mixer().active_of(Kind::Effect) == 0 || t >= SONG_LATEST) {
                evo.cues.song_on = true;
            }
            if !evo.cues.swapped && t >= SWAP_AT {
                evo.cues.swapped = true;
                let Session { data, state, error, .. } = &mut *session;
                let into = run.into;
                let before = state.party.get(run.slot).cloned();
                if let Some(m) = state.party.get_mut(run.slot) {
                    let names = |k: u16| super::team_screen::species_name(data, k);
                    if let Err(e) = m.evolve(data, into, &mut state.pokedex, names) {
                        *error = e;
                    }
                }
                // NINCADA's NINJASK brings a SHEDINJA with a spare slot and a POKe BALL (evolution_rules::spawn_shedinja).
                if let Some(before) = before {
                    let names = |k: u16| super::team_screen::species_name(data, k);
                    if let Err(e) = firered_native_prototype::evolution_rules::spawn_shedinja(data, state, &before, into, names) {
                        *error = e;
                    }
                }
            }
            if t >= END_AT {
                run.phase = Phase::Done;
                cry(&mut sound, run.into);
                evo.cues.fanfare_waits = true;
            } else {
                run.phase = Phase::Hold(t);
            }
        }
        Phase::Stopping(at, s) => {
            if s + dt >= STOP_BACK_SECS {
                run.phase = Phase::Stopped;
                if let Some(m) = session.state.party.get(run.slot) {
                    cry(&mut sound, m.species);
                }
            } else {
                run.phase = Phase::Stopping(at, s + dt);
            }
        }
        // The scene ends with its fanfare (evolution_scene.c: the end waits for IsFanfareTaskInactive): a button before the new kind's cry
        // and the fanfare are over goes on only once they are, so the map's song never starts under or after it.
        Phase::Done | Phase::Stopped if ok && may_close(evo.cues.fanfare_waits, sound.sounds.fanfare_waiting()) => {
            evo.run = None;
            evo.cues = Cues::default();
            evo.just_closed = true;
            hand.by_key();
        }
        Phase::Done | Phase::Stopped => {}
    }
    fanfare_after_cry(&mut evo.cues, &mut sound);
}

/// Whether the scene may close on a button: the new kind's fanfare is not still to come (it follows the cry) or playing.
fn may_close(fanfare_to_come: bool, fanfare_playing: bool) -> bool {
    !fanfare_to_come && !fanfare_playing
}

/// FireRed plays the fanfare when the new kind's cry is over.
fn fanfare_after_cry(cues: &mut Cues, sound: &mut SoundPlayer) {
    if cues.fanfare_waits && !sound.sounds.cry_waiting() {
        cues.fanfare_waits = false;
        sound.sounds.hook("evolved");
    }
}

/// One frame of a trade (trade_scene.c DoTradeAnim_Wireless, the states an in-game trade runs): the sounds at their moments, the
/// change (TradeMons, 1054) when the ball opens, "Take good care" waiting for A. True when A ends it.
fn trade_update(run: &mut Run, cues: &mut Cues, incoming: &mut Option<firered_native_prototype::core::Pokemon>, session: &mut Session, sound: &mut SoundPlayer, dt: f32, ok: bool) -> bool {
    match run.phase {
        Phase::Hold(s) => {
            let t = s + dt;
            let m = run.trade.as_ref().map_or_else(Default::default, |t| t.mode);
            if !cues.started_cry && t >= trade_cable::start(m, trade_cable::Beat::Msg) {
                // STATE_SEND_MSG: the line and the cry of the Pokémon sent (an egg has none; the game has no eggs).
                cues.started_cry = true;
                if let Some(m) = sent(run, session) {
                    sound.sounds.cry(m.species, CryMode::Normal, 0);
                }
            }
            // The sounds, each at its frame in FireRed's state list (trade_cable::cues).
            let cue_list = trade_cable::cues(m);
            while usize::from(cues.cue) < cue_list.len() && t * trade_cable::FPS >= cue_list[usize::from(cues.cue)].0 as f32 {
                sound.sounds.effect(cue_list[usize::from(cues.cue)].1);
                cues.cue += 1;
            }
            // STATE_DELAY_FOR_MON_ANIM: the cry of the one that came after the 61 frames; the fanfare follows the cry (STATE_TAKE_CARE_OF_MON).
            if !cues.sent_over && t >= trade_cable::start(m, trade_cable::Beat::WaitCry) {
                cues.sent_over = true;
                sound.sounds.cry(run.into, CryMode::Normal, 0);
                cues.fanfare_waits = true;
            }
            run.phase = if t >= trade_cable::end_at(m) { Phase::Done } else { Phase::Hold(t) };
            false
        }
        // STATE_END_LINK_TRADE waits for A; STATE_TRY_EVOLUTION then calls TradeMons (1054): the Pokémon that came (at friendship 70:
        // `Pokemon::from_in_game_trade`) takes the sent one's place, and the POKeDEX has it (UpdatePokedexForReceivedMon). Nothing else
        // changes: the script's flag is the script's to set after the scene, and the scene counts as the script running meanwhile.
        Phase::Done if ok => {
            if let Some(got) = incoming.take() {
                let Session { state, error, data, .. } = session;
                if let Err(e) = state.pokedex.set_caught(got.species, got.personality) {
                    *error = e;
                }
                state.pokedex.set_form_seen(got.species, got.form);
                let mail = run.trade.as_ref().and_then(|t| t.mail.clone());
                match run.trade.as_ref().and_then(|t| t.boxed.as_ref()) {
                    // A boxed Pokémon's place in its box takes the one that came (D-566); the party is not touched.
                    Some(&(b, i, _)) => firered_native_prototype::mail::trade_into_box(state, (b, i), got, mail.as_ref()),
                    // TradeMons: the sent one's mail is gone, the one that came brings its own.
                    None => firered_native_prototype::mail::trade_into_party(data, state, run.slot, got, mail.as_ref()),
                }
            }
            true
        }
        _ => false,
    }
}

// ---- The stage ---------------------------------------------------------------------------------------------------------
/// Where the stage stands, far from every map and from the portraits (render layer `LAYER_BASE + SLOT`).
const AT: Vec3 = Vec3::new(6000., 0., 6000.);
pub(super) const SLOT: usize = 16;
/// Where a model that is not there yet waits.
const HIDE: Vec3 = Vec3::new(0., -2000., 0.);
/// The camera looks at the model from the front, a little from the side and above.
const VIEW: Vec3 = Vec3::new(0.25, 0.14, 0.96);
const PICTURE_HEIGHT: f32 = 1.0;

/// One of the two kinds on the stage: its live model, or (a kind without one) its picture on a card.
pub(super) struct Actor {
    pub(super) entity: Entity,
    /// Its height and the height of its middle above its feet, in metres.
    pub(super) height: f32,
    pub(super) middle: f32,
    /// Its size as spawned, read once.
    pub(super) base: Option<Vec3>,
    /// A picture's material (it goes white by brightening); a model's own copies of its materials (it goes white in the shader).
    pub(super) picture: Option<Handle<StandardMaterial>>,
    pub(super) owned: HashMap<Entity, Handle<FieldMaterial>>,
}

struct Parts {
    image: Handle<Image>,
    camera: Entity,
    light: Entity,
    old: Actor,
    new: Actor,
    ball: Entity,
    halo: Entity,
    floor: Entity,
    backdrop: Entity,
    rays: Vec<(Entity, Entity)>,
    /// A trade's two balls (the player's own, then the other one's): empty for an evolution.
    balls: Vec<Actor>,
    lights: Vec<Entity>,
    dust: Vec<Entity>,
    halo_mat: Handle<StandardMaterial>,
    rays_mat: Handle<StandardMaterial>,
    floor_mat: Handle<StandardMaterial>,
    back_mat: Handle<StandardMaterial>,
    clock: f32,
    charge_phase: f32,
}

#[derive(Resource, Default)]
pub(super) struct Stage {
    parts: Option<Parts>,
}

impl Stage {
    /// The picture the stage draws into, once the stage stands.
    pub fn image(&self) -> Option<Handle<Image>> {
        self.parts.as_ref().map(|p| p.image.clone())
    }
    /// The stage's own camera (the trade scene turns it off while Let's Go's scene draws into the same picture).
    pub fn camera(&self) -> Option<Entity> {
        self.parts.as_ref().map(|p| p.camera)
    }
}

/// The full-screen white over the stage (the burst's flash), under the text box.
#[derive(Component)]
pub(super) struct Flash;

/// Deterministic scatter: a number 0 to 1 for the i'th thing's k'th property.
fn rnd(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA6B).wrapping_add(0x1234_5678);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.
}

/// A soft round glow (white, its alpha falling to nothing at the edge); `core` makes its middle stay bright longer.
/// A ball's picture for a sphere (top to bottom): red, a dark band, white.
fn ball_image() -> Image {
    let (w, h) = (4usize, 64usize);
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        let px: [u8; 4] = if (v - 0.5).abs() < 0.05 { [30, 30, 36, 255] } else if v < 0.5 { [220, 40, 40, 255] } else { [245, 245, 245, 255] };
        for _ in 0..w {
            data.extend(px);
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

pub(super) fn glow_image(size: usize, core: f32) -> Image {
    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = ((x as f32 + 0.5) / size as f32 * 2. - 1., (y as f32 + 0.5) / size as f32 * 2. - 1.);
            let r = (dx * dx + dy * dy).sqrt().min(1.);
            let a = (1. - r).powf(core);
            data.extend([255, 255, 255, (a * 255.) as u8]);
        }
    }
    Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// A ray: bright at its base (the left), thin at its edges, gone at its tip (the right).
fn streak_image() -> Image {
    let (w, h) = (128usize, 32usize);
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, ((y as f32 + 0.5) / h as f32 * 2. - 1.).abs());
            let a = (1. - u).powf(1.4) * (1. - v).powf(2.);
            data.extend([255, 255, 255, (a * 255.) as u8]);
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

fn glow_material(mats: &mut Assets<StandardMaterial>, texture: &Handle<Image>, color: Color) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: color, base_color_texture: Some(texture.clone()), unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, ..default() })
}

/// The model of a kind put on the stage at `at`, or (a kind without one) its picture on a card.
/// A ball for a trade: Let's Go's model of it (the kind of ball the Pokémon was caught in, the same keys the battle and the Center's
/// healing use), or a plain sphere where not even the POKe BALL's is in the game. Both are the model's real size, 8.5 cm across.
pub(super) fn spawn_ball(c: &mut Commands, catalog: Option<&Catalog>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, sphere: &Handle<Mesh>, layers: &RenderLayers, ball: u16, at: Vec3) -> Actor {
    let key = super::battle_stage::ball_key(ball, |k| catalog.is_some_and(|cat| cat.has(k)));
    if let Some(catalog) = catalog.filter(|cat| cat.has(key)) {
        let entity = models::spawn(c, catalog, key, Role::Portrait(SLOT), at);
        return Actor { entity, height: BALL_SIZE, middle: 0., base: None, picture: None, owned: HashMap::new() };
    }
    // No ball model here: a plain ball, red above and white below its band.
    let picture = images.add(ball_image());
    let material = mats.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: Some(picture), unlit: true, ..default() });
    let entity = c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(material), Transform::from_translation(at).with_scale(Vec3::splat(BALL_SIZE)), Visibility::Inherited, layers.clone())).id();
    Actor { entity, height: BALL_SIZE, middle: BALL_SIZE * 0.5, base: Some(Vec3::splat(BALL_SIZE)), picture: None, owned: HashMap::new() }
}

/// The ball model is 8.5 cm across at its own size (battle_stage.rs BALL_SCALE).
pub(super) const BALL_SIZE: f32 = 0.085;
/// The stage camera's vertical field of view.
const CAMERA_FOV: f32 = 45. * std::f32::consts::PI / 180.;

pub(super) fn spawn_actor(c: &mut Commands, catalog: Option<&Catalog>, server: &AssetServer, mats: &mut Assets<StandardMaterial>, card: &Handle<Mesh>, layers: &RenderLayers, key: &str, at: Vec3) -> Actor {
    if let Some(catalog) = catalog.filter(|cat| cat.has(key)) {
        let entity = models::spawn(c, catalog, key, Role::Portrait(SLOT), at);
        let height = catalog.height(key).max(0.3);
        return Actor { entity, height, middle: catalog.float_height(key) + height * 0.5, base: None, picture: None, owned: HashMap::new() };
    }
    let picture = match super::portraits::fallback(server, key) {
        super::ui_parts::Portrait::Battle(img) => Some(img),
        _ => None,
    };
    let material = picture.map(|img| mats.add(StandardMaterial { base_color_texture: Some(img), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() }));
    let entity = c.spawn((Mesh3d(card.clone()), Transform::from_translation(at).with_scale(Vec3::splat(PICTURE_HEIGHT)), Visibility::Inherited, layers.clone())).id();
    if let Some(m) = &material {
        c.entity(entity).try_insert(MeshMaterial3d(m.clone()));
    }
    Actor { entity, height: PICTURE_HEIGHT, middle: PICTURE_HEIGHT * 0.5, base: Some(Vec3::splat(PICTURE_HEIGHT)), picture: material, owned: HashMap::new() }
}

/// The model keys of the kind on the stage at the start and of the kind it becomes (a trade's: the one that comes, in its own form).
pub(super) fn trade_keys(run: &Run, session: &Session) -> (String, String) {
    let from = sent(run, session).map_or(run.into, |m| m.species);
    // FV-7, FV-10: the form is drawn: an evolved Pokémon keeps it where the next kind has it; a trade's is the one that comes.
    let from_form = sent(run, session).map_or(0, |m| m.form);
    let into_form = run.trade.as_ref().map_or_else(|| if session.data.forms.has(run.into, from_form) { from_form } else { 0 }, |t| t.into_form);
    // SH-3: a shiny Pokemon evolves into its shiny colours too.
    let shiny = sent(run, session).is_some_and(|m| m.is_shiny());
    let from_key = sent(run, session).map_or_else(|| models::species_form_key(&session.data, from, from_form), |m| models::pokemon_key(&session.data, m));
    (from_key, models::worn_key(models::species_form_key(&session.data, run.into, into_form), shiny))
}

/// An actor's own copies of its materials (so its white is its own) and its white, 0 to 1: a model goes white in the shader, a picture by
/// brightening. The trade scene (`trade_scene`) dresses its actors the same way.
pub(super) fn dress(actor: &mut Actor, white: f32, c: &mut Commands, children: &Query<&Children>, mesh_mats: &Query<&MeshMaterial3d<FieldMaterial>>, field_mats: &mut Assets<FieldMaterial>, mats: &mut Assets<StandardMaterial>) {
    for d in children.iter_descendants(actor.entity) {
        if actor.owned.contains_key(&d) {
            continue;
        }
        let Ok(m) = mesh_mats.get(d) else { continue };
        if let Some(copy) = field_mats.get(&m.0).cloned() {
            let own = field_mats.add(copy);
            c.entity(d).try_insert(MeshMaterial3d(own.clone()));
            actor.owned.insert(d, own);
        }
    }
    for own in actor.owned.values() {
        if let Some(m) = field_mats.get_mut(own) {
            letsgo_material::set_white(m, white);
        }
    }
    if let Some(m) = actor.picture.as_ref().and_then(|h| mats.get_mut(h)) {
        let k = 1. + 30. * white;
        m.base_color = Color::linear_rgb(k, k, k);
    }
}

/// Builds and removes the stage with the scene, and moves it by `look` every frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn stage(
    mut c: Commands,
    mut st: ResMut<Stage>,
    evo: Res<Evolution>,
    session: Res<Session>,
    catalog: Option<Res<Catalog>>,
    (time, held): (Res<Time<Real>>, Res<ClockHeld>),
    server: Res<AssetServer>,
    (mut images, mut meshes, mut mats, mut field_mats): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<FieldMaterial>>),
    (children, mut transforms, mesh_mats): (Query<&Children>, Query<&mut Transform>, Query<&MeshMaterial3d<FieldMaterial>>),
    (mut cameras, mut flash, window): (Query<&mut Camera>, Query<&mut BackgroundColor, With<Flash>>, Query<&Window, With<PrimaryWindow>>),
) {
    let layers = RenderLayers::layer(super::portraits::LAYER_BASE + SLOT);
    let Some(run) = evo.run.as_ref() else {
        if let Some(p) = st.parts.take() {
            // Everything of light hangs from the camera and goes with it (a despawn takes the children): each entity once.
            for e in [p.camera, p.light, p.old.entity, p.new.entity, p.floor].into_iter().chain(p.balls.iter().map(|b| b.entity)) {
                c.entity(e).despawn();
            }
        }
        return;
    };
    let dt = if held.0 { 0. } else { time.delta_secs() };
    if st.parts.is_none() {
        let from = sent(run, &session).map_or(run.into, |m| m.species);
        // FV-7, FV-10: the form is drawn: an evolved Pokémon keeps it where the next kind has it; a trade's is the one that comes.
        let from_form = sent(run, &session).map_or(0, |m| m.form);
        let into_form = run.trade.as_ref().map_or_else(|| if session.data.forms.has(run.into, from_form) { from_form } else { 0 }, |t| t.into_form);
        // SH-3: a shiny Pokemon evolves into its shiny colours too.
        let shiny = sent(run, &session).is_some_and(|m| m.is_shiny());
        let from_key = sent(run, &session).map_or_else(|| models::species_form_key(&session.data, from, from_form), |m| models::pokemon_key(&session.data, m));
        let (from_key, into_key) = (from_key, models::worn_key(models::species_form_key(&session.data, run.into, into_form), shiny));
        let aspect = window.single().map_or(16. / 9., |w| (w.width() / w.height().max(1.)).clamp(1., 3.));
        let (h_px, w_px) = (720u32, ((720. * aspect).round() as u32).clamp(720, 2160));
        let image = images.add(Image::new_target_texture(w_px, h_px, TextureFormat::Rgba8UnormSrgb));
        let card = meshes.add(Rectangle::new(1., 1.));
        let ball_mesh = meshes.add(Sphere::new(0.5));
        let glow = images.add(glow_image(128, 2.0));
        let sharp = images.add(glow_image(128, 0.6));
        let streak = images.add(streak_image());
        let cat = catalog.as_deref();
        let old = spawn_actor(&mut c, cat, &server, &mut mats, &card, &layers, &from_key, AT);
        let new = spawn_actor(&mut c, cat, &server, &mut mats, &card, &layers, &into_key, AT + HIDE);
        let balls = match &run.trade {
            Some(trade) => trade.balls.iter().map(|b| spawn_ball(&mut c, cat, &mut mats, &mut images, &ball_mesh, &layers, *b, AT + HIDE)).collect(),
            None => Vec::new(),
        };
        let camera = c
            .spawn((
                Camera3d::default(),
                Camera { target: RenderTarget::Image(image.clone().into()), order: -4, clear_color: ClearColorConfig::Custom(Color::srgb(0.015, 0.02, 0.05)), ..default() },
                Transform::from_translation(AT + Vec3::Y).looking_at(AT, Vec3::Y),
                Projection::Perspective(PerspectiveProjection { fov: 45_f32.to_radians(), near: 0.05, far: 400., ..default() }),
                Tonemapping::None,
                Msaa::Sample4,
                layers.clone(),
            ))
            .id();
        let light = c.spawn((DirectionalLight { illuminance: 3200., shadows_enabled: false, ..default() }, Transform::from_translation(AT + Vec3::new(-3., 6., 5.)).looking_at(AT, Vec3::Y), layers.clone())).id();
        let halo_mat = glow_material(&mut mats, &glow, Color::srgba(1., 0.95, 0.8, 0.));
        let rays_mat = glow_material(&mut mats, &streak, Color::srgba(1., 0.9, 0.6, 0.));
        let floor_mat = glow_material(&mut mats, &glow, Color::srgba(0.3, 0.5, 1., 0.5));
        let back_mat = glow_material(&mut mats, &glow, Color::srgba(1., 0.75, 0.35, 0.));
        let spark_mat = glow_material(&mut mats, &sharp, Color::srgba(0.75, 0.9, 1., 1.));
        let dust_mat = glow_material(&mut mats, &sharp, Color::srgba(1., 0.9, 0.55, 0.9));
        let ball_mat = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
        // Everything made of light hangs from the camera, so it stands in front of the model whatever the distance.
        let hang = |c: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_scale(Vec3::ZERO), layers.clone(), ChildOf(camera))).id();
        let backdrop = hang(&mut c, &card, &back_mat);
        let halo = hang(&mut c, &card, &halo_mat);
        let ball = hang(&mut c, &ball_mesh, &ball_mat);
        let floor = c.spawn((Mesh3d(card.clone()), MeshMaterial3d(floor_mat.clone()), Transform::from_translation(AT + Vec3::Y * 0.02).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::ZERO), layers.clone())).id();
        let mut rays = Vec::new();
        for _ in 0..RAYS {
            let pivot = c.spawn((Transform::from_scale(Vec3::ZERO), Visibility::Inherited, layers.clone(), ChildOf(camera))).id();
            let ray = c.spawn((Mesh3d(card.clone()), MeshMaterial3d(rays_mat.clone()), Transform::from_translation(Vec3::X * 0.5), layers.clone(), ChildOf(pivot))).id();
            rays.push((pivot, ray));
        }
        let lights = (0..LIGHTS).map(|_| hang(&mut c, &card, &spark_mat)).collect();
        let dust = (0..DUST).map(|_| hang(&mut c, &card, &dust_mat)).collect();
        st.parts = Some(Parts { image, camera, light, old, new, ball, halo, floor, backdrop, rays, balls, lights, dust, halo_mat, rays_mat, floor_mat, back_mat, clock: 0., charge_phase: 0. });
    }
    let Some(p) = st.parts.as_mut() else { return };
    p.clock += dt;
    let look = match run.phase {
        Phase::Hold(t) if run.trade.is_some() => trade_look(trade_mode(run), t),
        Phase::Done if run.trade.is_some() => trade_look(trade_mode(run), trade_cable::end_at(trade_mode(run))),
        Phase::Hold(t) => look_at(t),
        Phase::Stopping(at, s) => stopped_look(at, s),
        Phase::Done => look_at(END_AT),
        Phase::Stopped => Look::rest(),
    };
    p.charge_phase += dt * (0.3 + 1.7 * look.charge);

    // Each kind: its size and place, and its own copy of its materials so its white is its own.
    // A trade's stage (trade_cable::stage): the old kind slides in from the left and rises to its ball; the GBA's pixels (160 high) become
    // the world's through the height the camera sees at the old kind's distance.
    let trade_view = match (&run.trade, run.phase) {
        (Some(_), Phase::Hold(t)) => Some(trade_cable::stage(trade_mode(run), t)),
        (Some(_), Phase::Done) => Some(trade_cable::stage(trade_mode(run), trade_cable::end_at(trade_mode(run)))),
        _ => None,
    };
    let pixel = |height: f32| 2. * look.dolly * height * (CAMERA_FOV / 2.).tan() / 160.;
    let old_at = trade_view.map_or((0., 0.), |v| (v.old_dx * pixel(p.old.height), -v.old_dy * pixel(p.old.height)));
    for (actor, size, white, (dx, dy)) in [(&mut p.old, look.old_size, look.old_white, old_at), (&mut p.new, look.new_size, look.new_white, (0., 0.))] {
        if actor.base.is_none() {
            actor.base = transforms.get(actor.entity).ok().map(|t| t.scale);
        }
        if let (Some(base), Ok(mut tf)) = (actor.base, transforms.get_mut(actor.entity)) {
            let there = size > 0.002;
            tf.translation = if there { AT + Vec3::new(dx, actor.middle * (1. - size) + dy, 0.) } else { AT + HIDE };
            tf.scale = base * size.max(0.001);
        }
        dress(actor, white, &mut c, &children, &mesh_mats, &mut field_mats, &mut mats);
    }

    // The camera: on the kind in view, pushing in or pulling back, the model a little above the middle of the picture.
    let (h, middle) = if look.focus_new { (p.new.height, p.new.middle) } else { (p.old.height, p.old.middle) };
    let d = look.dolly * h;
    let aim = AT + Vec3::Y * (middle - LIFT * d);
    let eye = aim + VIEW.normalize() * d;
    // A trade's two balls (trade_cable::stage), in the GBA's pixels about the middle of the picture, 18 across.
    if let Some(v) = trade_view {
        let px = 2. * d * (CAMERA_FOV / 2.).tan() / 160.;
        for (ball, (size, x, y, _white)) in p.balls.iter_mut().zip(v.balls) {
            if ball.base.is_none() {
                ball.base = transforms.get(ball.entity).ok().map(|t| t.scale);
            }
            let k = 18. * px / BALL_SIZE * size;
            if let (Some(base), Ok(mut tf)) = (ball.base, transforms.get_mut(ball.entity)) {
                tf.translation = if size > 0.002 { Vec3::new(AT.x + x * px, aim.y - y * px, AT.z) } else { AT + HIDE };
                tf.scale = base * k.max(0.001);
            }
        }
    }
    if let Ok(mut tf) = transforms.get_mut(p.camera) {
        *tf = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
    }
    if let Ok(mut camera) = cameras.get_mut(p.camera) {
        let dark = Vec3::new(0.015, 0.02, 0.05);
        let bright = Vec3::new(1., 0.72, 0.38);
        let c3 = dark.lerp(bright, look.warm);
        camera.clear_color = ClearColorConfig::Custom(Color::srgb(c3.x, c3.y, c3.z));
    }
    // Everything of light, in the camera's own space: the model's middle is at (0, LIFT * d, -d).
    let focus = Vec3::new(0., LIFT * d, -d);
    let set = |tf: &mut Query<&mut Transform>, e: Entity, at: Vec3, scale: Vec3| {
        if let Ok(mut t) = tf.get_mut(e) {
            t.translation = at;
            t.scale = scale;
        }
    };
    set(&mut transforms, p.backdrop, Vec3::new(0., 0., -d * 2.6), Vec3::new(d * 7.5, d * 4.2, 1.) * (look.warm > 0.) as u8 as f32);
    set(&mut transforms, p.halo, focus - Vec3::Z * 0.05 * h, Vec3::splat(h * (2.4 + 1.4 * look.glow)) * (look.glow > 0.) as u8 as f32);
    set(&mut transforms, p.ball, focus + Vec3::Z * 0.05 * h, Vec3::splat(2. * look.ball * h));
    set(&mut transforms, p.floor, AT + Vec3::Y * 0.02, Vec3::new(h * 3.6, h * 3.6, 1.));
    for (i, (pivot, _)) in p.rays.iter().enumerate() {
        let i = i as u32;
        let angle = std::f32::consts::TAU * (i as f32 + 0.5 * rnd(i, 1)) / RAYS as f32 + p.clock * (0.12 + 0.08 * rnd(i, 2));
        let length = d * (0.9 + 1.1 * rnd(i, 3)) * look.rays;
        let width = d * (0.05 + 0.1 * rnd(i, 4)) * look.rays.max(0.2);
        if let Ok(mut t) = transforms.get_mut(*pivot) {
            t.translation = focus - Vec3::Z * 0.02 * h;
            t.rotation = Quat::from_rotation_z(angle);
            t.scale = if look.rays > 0.01 { Vec3::new(length, width, 1.) } else { Vec3::ZERO };
        }
    }
    // Small lights fly in from all round, faster and more as the charge builds.
    for (i, e) in p.lights.iter().enumerate() {
        let i = i as u32;
        let visible = (look.charge * LIGHTS as f32 - i as f32).clamp(0., 1.);
        let prog = (rnd(i, 5) + p.charge_phase * (0.6 + 0.8 * rnd(i, 6))).fract();
        let angle = std::f32::consts::TAU * rnd(i, 7) + 2.2 * prog;
        let radius = d * (0.2 + 0.75 * (1. - prog).powf(1.3)) * (0.7 + 0.5 * rnd(i, 8));
        let size = d * 0.035 * visible * (0.3 + (std::f32::consts::PI * prog).sin());
        set(&mut transforms, *e, focus + Vec3::new(angle.cos() * radius * 1.4, angle.sin() * radius, (rnd(i, 9) - 0.5) * h * 0.6), Vec3::splat(size));
    }
    // Light dust falls in the reveal.
    for (i, e) in p.dust.iter().enumerate() {
        let i = i as u32;
        let prog = (rnd(i, 10) + p.clock * (0.06 + 0.07 * rnd(i, 11))).fract();
        let x = (rnd(i, 12) - 0.5) * 1.5 * d + (p.clock * 0.9 + i as f32).sin() * 0.03 * d;
        let y = lerp(0.5 * d, -0.55 * d, prog);
        let size = d * 0.014 * (0.6 + rnd(i, 13)) * look.dust;
        set(&mut transforms, *e, Vec3::new(x, y, -d + (rnd(i, 14) - 0.5) * h), Vec3::splat(size));
    }
    // The materials' brightness and colour.
    let tint = |mats: &mut Assets<StandardMaterial>, handle: &Handle<StandardMaterial>, color: Color| {
        if let Some(m) = mats.get_mut(handle) {
            m.base_color = color;
        }
    };
    tint(&mut mats, &p.halo_mat, Color::srgba(1., 0.96, 0.85, look.glow));
    tint(&mut mats, &p.rays_mat, Color::srgba(1., 0.93, 0.7, 0.9 * look.rays));
    let floor = Vec3::new(0.3, 0.5, 1.).lerp(Vec3::new(1., 0.8, 0.45), look.warm);
    tint(&mut mats, &p.floor_mat, Color::srgba(floor.x, floor.y, floor.z, 0.3 + 0.3 * look.glow));
    tint(&mut mats, &p.back_mat, Color::srgba(1., 0.8, 0.45, 0.85 * look.warm));
    for mut bg in &mut flash {
        bg.0 = Color::srgba(1., 1., 1., look.flash);
    }
}

/// Draws the scene's words and prompts over the stage while one runs.
pub(super) fn draw(
    mut c: Commands,
    mut evo: ResMut<Evolution>,
    session: Res<Session>,
    stage: Res<Stage>,
    pad: Res<super::gamepad::Pad>,
    (fonts, icons): (Option<Res<Fonts>>, Option<Res<Icons>>),
) {
    let evo = &mut *evo;
    let Some(run) = evo.run.clone() else {
        if let Some(root) = evo.root.take() {
            c.entity(root).despawn();
        }
        evo.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let from = sent(&run, &session).map_or(run.into, |m| m.species);
    // The new kind from the swap.
    let kind = match run.phase {
        Phase::Hold(s) if s >= SWAP_AT => run.into,
        Phase::Done => run.into,
        _ => from,
    };
    let into_name = super::team_screen::species_name(&session.data, run.into);
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let pad_ui = pad.shows_pad();
    let prompts = match run.phase {
        Phase::Hold(s) if run.trade.is_none() && stoppable(s) => vec![if pad_ui { p(pad.name(Gb::East), "STOP") } else { p(super::prompt_keys::BACK, "STOP") }],
        Phase::Hold(_) | Phase::Stopping(..) => Vec::new(),
        Phase::Done | Phase::Stopped => vec![if pad_ui { p(pad.name(Gb::South), "OK") } else { p(super::prompt_keys::OK, "OK") }],
    };
    let shown = Shown { line: line(&run, &into_name), kind, prompts };
    let image = stage.image();
    let state = format!("{shown:?} {}", image.is_some());
    if evo.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = evo.root.take() {
        c.entity(root).despawn();
    }
    evo.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    // The congratulation and the stopped line wait for the button (the prompt bar names it): the box shows it too.
    let cue = matches!(run.phase, Phase::Done | Phase::Stopped).then(|| shown.prompts.first().map(|(g, _)| g.clone())).flatten();
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    let root = c
        .spawn((full.clone(), BackgroundColor(Color::srgb(0.015, 0.02, 0.05)), GlobalZIndex(t::MENU_Z)))
        .with_children(|root| {
            if let Some(image) = image {
                root.spawn((ImageNode::new(image), full.clone()));
            }
            // A Let's Go trade's scene fades in and out of black (trade_scene sets it every frame): a root rebuilt while the black is up
            // (the line changes at the dim's end) spawns it already as black as it is, never clear for a frame.
            let flash = match (&run.trade, run.phase) {
                (Some(t), Phase::Hold(secs)) if t.mode == trade_cable::Mode::Lets => Color::srgba(0., 0., 0., trade_cable::fade(secs)),
                _ => Color::srgba(1., 1., 1., 0.),
            };
            root.spawn((full.clone(), BackgroundColor(flash), Flash));
            // The cable part of a trade has no window (FireRed clears it): an empty line draws no box.
            if !shown.line.is_empty() {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|b| parts::text_box(b, &kit, None, &shown.line, t::TEXT_BOX_W, cue.as_deref()));
            }
            if !shown.prompts.is_empty() {
                let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
                parts::prompt_bar(root, &kit, &pr);
            }
        })
        .id();
    evo.root = Some(root);
    evo.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The end fanfare belongs inside the scene: a button closes it only when the fanfare is neither still to come (after the new kind's
    /// cry) nor playing, so the map's song and the player's control come back after it, never over it.
    #[test]
    fn the_scene_closes_only_after_its_fanfare() {
        assert!(!may_close(true, false), "the cry is still sounding: the fanfare is to come");
        assert!(!may_close(false, true), "the fanfare is playing");
        assert!(may_close(false, false));
    }

    /// With no sound device and no sound files (a PC without sound, a file missing) neither the cry nor the fanfare may hold the scene for
    /// good: both are timed by the game's clock from the table's lengths, so they clear on their own and the scene can close.
    #[test]
    fn without_any_sound_the_scene_still_closes() {
        let mut sound = SoundPlayer::new(std::path::PathBuf::from("no-such-sound-folder"), true);
        let mut cues = Cues { fanfare_waits: true, ..Cues::default() };
        sound.sounds.cry(25, CryMode::Normal, 0);
        fanfare_after_cry(&mut cues, &mut sound);
        assert!(!cues.fanfare_waits, "a cry that cannot sound is not waited for: the fanfare follows at once");
        sound.sounds.fanfare(259);
        let mut frames = 0;
        while !may_close(cues.fanfare_waits, sound.sounds.fanfare_waiting()) {
            sound.sounds.advance(1.0 / 60.0);
            frames += 1;
            assert!(frames < 60 * 60, "the fanfare never ends without a sound device");
        }
        assert!(frames > 0 && !sound.sounds.fanfare_waiting());
    }

    #[test]
    fn firered_s_three_lines() {
        let mut run = Run { slot: 0, name: "CATERPIE".into(), into: 0, phase: Phase::Hold(0.), trade: None };
        assert_eq!(line(&run, "METAPOD"), "What?\nCATERPIE is evolving!");
        run.phase = Phase::Done;
        assert_eq!(line(&run, "METAPOD"), "Congratulations! Your CATERPIE\nevolved into METAPOD!");
        run.phase = Phase::Stopped;
        assert_eq!(line(&run, "METAPOD"), "Huh? CATERPIE\nstopped evolving!");
    }

    /// BL-3229: a key down as the scene opens never stops an evolution, however it is reported; a tap made once
    /// the line has stood does.
    #[test]
    fn an_evolution_is_stopped_by_a_tap_meant_for_it() {
        let dt = 1. / 60.;
        // Down since before the scene, and reported as a new press every frame: never.
        let mut armed = false;
        for frame in 0..90 {
            assert!(!stop_tap(&mut armed, frame as f32 * dt, true, true));
        }
        // Down as the scene opens, let go at once, pressed again before the line has stood: not yet; then a tap: stopped.
        let mut armed = false;
        let mut stopped_at = None;
        for frame in 0..90 {
            let down = frame < 3 || (8..11).contains(&frame) || (40..43).contains(&frame);
            let new_press = frame == 8 || frame == 40;
            if stop_tap(&mut armed, frame as f32 * dt, new_press, down) && stopped_at.is_none() {
                stopped_at = Some(frame);
            }
        }
        assert_eq!(stopped_at, Some(40));
    }

    /// The steps follow the design's table, and a tap stops the scene from 0.5 s only until the burst begins.
    #[test]
    fn the_steps_come_in_the_designed_order_and_the_stop_window_ends_at_the_burst() {
        let order = [(0.0, Step::Start), (CHARGE_AT - 0.01, Step::Start), (CHARGE_AT, Step::Charge), (WHITE_AT - 0.01, Step::Charge), (WHITE_AT, Step::White), (BALL_AT, Step::Ball), (BURST_AT - 0.01, Step::Ball), (BURST_AT, Step::Burst), (REVEAL_AT, Step::Reveal), (END_AT - 0.01, Step::Reveal), (END_AT, Step::End), (60.0, Step::End)];
        for (t, step) in order {
            assert_eq!(step_at(t), step, "at {t}");
        }
        let mut armed = false;
        assert!(!stop_tap(&mut armed, 0.3, true, false), "before the line has stood for half a second nothing counts");
        assert!(!armed);
        assert!(stop_tap(&mut { true }, 0.6, true, false) && !stoppable(0.6), "a tap at 0.6 s is a tap, and still stops nothing");
        assert!(stoppable(STOP_FROM) && stoppable(BURST_AT - 0.01) && !stoppable(BURST_AT) && !stoppable(REVEAL_AT + 0.5));
    }

    /// BL-3261: FireRed's B cancels only in the cycle window; before it (the intro, the charge) and after it nothing a button
    /// does ends or skips the scene.
    #[test]
    fn a_press_before_the_cancelable_window_never_ends_the_scene() {
        for t in [0.0, 0.5, 1.0, 2.9, WHITE_AT - 0.01] {
            assert!(!stoppable(t), "at {t} s the scene is not cancelable");
        }
        assert!(stoppable(WHITE_AT) && stoppable(BALL_AT));
        assert_eq!(step_at(STOP_FROM), Step::White, "the window opens with the model going white, FireRed's cycle of the picture");
    }

    /// BL-3262 and BL-3263: the evolution song plays between FireRed's intro and the moment the evolution is applied, and
    /// never during the lines that wait; with no scene the map's song is wanted again.
    #[test]
    fn the_evolution_song_ends_with_the_evolution_and_gives_the_map_its_song_back() {
        let mut evo = Evolution::default();
        assert_eq!(evo.theme(), None, "no scene: the map's song");
        evo.run = Some(Run { slot: 0, name: "X".into(), into: 1, phase: Phase::Hold(2.0), trade: None });
        assert_eq!(evo.theme(), Some(super::super::music::NO_SONG), "silence until the intro is over");
        evo.cues.song_on = true;
        assert_eq!(evo.theme(), Some("song-264"));
        evo.cues.swapped = true;
        assert_eq!(evo.theme(), Some(super::super::music::NO_SONG), "silent from the change, through the reveal");
        for phase in [Phase::Done, Phase::Stopped, Phase::Stopping(5.0, 0.1)] {
            evo.run.as_mut().unwrap().phase = phase;
            evo.cues.swapped = false;
            assert_eq!(evo.theme(), Some(super::super::music::NO_SONG), "{phase:?}");
        }
        evo.run = None;
        assert_eq!(evo.theme(), None);
    }

    /// The pictures the table asks for: all white at the white step and the ball step's start, a ball that pulses larger and
    /// quicker, a white screen at the burst, the new kind white at the reveal and in its colours at the end; the change of kind
    /// only once the white screen is full; a stopped scene grows back into the old kind in its colours.
    #[test]
    fn the_stage_follows_the_table() {
        let l = look_at(WHITE_AT + 1.0);
        assert_eq!((l.old_white, l.old_size, l.new_size), (1., 1., 0.));
        assert!(look_at(CHARGE_AT + 2.0).charge > look_at(CHARGE_AT + 1.0).charge && look_at(CHARGE_AT + 1.0).charge > 0. && look_at(CHARGE_AT - 0.5).charge == 0.);
        assert!(look_at(BALL_AT + 1.0).old_size == 0. && look_at(BALL_AT + 1.0).ball > 0.);
        // Each pulse is larger and they come quicker: the peaks of the ball by time.
        let mut peaks = Vec::new();
        let (mut prev, mut up) = (0., false);
        let mut t = BALL_AT + 0.6;
        while t < BURST_AT {
            let b = look_at(t).ball;
            if up && b < prev {
                peaks.push((t, prev));
                up = false;
            }
            if b > prev {
                up = true;
            }
            prev = b;
            t += 0.005;
        }
        assert!(peaks.len() >= 5, "{peaks:?}");
        assert!(peaks.windows(2).all(|w| w[1].1 > w[0].1), "larger: {peaks:?}");
        let gaps: Vec<f32> = peaks.windows(2).map(|w| w[1].0 - w[0].0).collect();
        assert!(gaps.windows(2).all(|w| w[1] <= w[0] + 0.011) && gaps.last().unwrap() < &(gaps[0] * 0.6), "quicker: {gaps:?}");
        assert!(look_at(BURST_AT + 0.5).flash == 1. && look_at(BURST_AT + 0.5).rays > 0.9 && look_at(BURST_AT + 0.5).warm > 0.4 && look_at(BURST_AT + 0.7).warm == 1.);
        assert!(look_at(SWAP_AT - 0.1).new_size == 0. && look_at(SWAP_AT).new_size == 1. && look_at(SWAP_AT).flash == 1., "the kind changes under a full white screen");
        assert!(look_at(REVEAL_AT + 0.1).new_white == 1. && look_at(END_AT - 0.1).new_white < 0.01 && look_at(END_AT - 0.1).dust == 1.);
        assert!(look_at(END_AT).dolly > look_at(REVEAL_AT).dolly, "the camera pulls back");
        // A stop in the ball: the old kind comes back whole and in its colours, the lights and the ball gone.
        let s = stopped_look(BALL_AT + 1.0, STOP_BACK_SECS);
        assert_eq!((s.old_size, s.old_white, s.ball, s.glow, s.flash, s.warm), (1., 0., 0., 0., 0., 0.));
        let half = stopped_look(BALL_AT + 1.0, STOP_BACK_SECS / 2.);
        assert!(half.old_size > 0. && half.old_size < 1. && half.old_white > 0.);
        assert_eq!(stopped_look(BALL_AT + 1.0, 0.), look_at(BALL_AT + 1.0));
    }
}
