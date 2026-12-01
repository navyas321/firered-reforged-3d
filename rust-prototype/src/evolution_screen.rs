//! Evolution, plain (BL-3010; design 0.6.0-growing-team section 3). After a battle in which a team member
//! levelled up, each one at or past its kind's evolution level evolves, in team order: the field dimmed,
//! the big disc with its picture, FireRed's lines in the text box. "What? CATERPIE is evolving!" holds for
//! 1.5 s, in which HOLDING B (Shift, Backspace or Esc) for half a second stops it ("Huh? CATERPIE stopped
//! evolving!"; it is offered again at its next level-up). A tap never stops it (BL-3229: on a controller B passes
//! a battle's lines, and the tap meant for the next line stopped the owner's WEEDLE from evolving). Otherwise the picture changes over 0.6 s to the new kind and "Congratulations!
//! Your CATERPIE evolved into METAPOD!"; A (Space or Enter) goes on. Only the level method acts in 0.6.0, and
//! only into a kind the battles can run (N-11: otherwise it waits for a later level-up).
use super::persistence::Session;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use std::collections::VecDeque;

/// The hold in which B stops it, and the change of picture.
pub(super) const HOLD_SECS: f32 = 1.5;
pub(super) const CHANGE_SECS: f32 = 0.6;
/// How long the stop button is held to stop an evolution.
pub(super) const STOP_HOLD_SECS: f32 = 0.5;

/// STOP is a hold, never a tap: FireRed stops an evolution while B is HELD through its long animation
/// (evolution_scene.c: gMain.heldKeys == B_BUTTON); this scene is short, so the hold has a length of its own. Only a
/// press that BEGAN in the scene counts (`armed`): a button still down from the battle or from running does not.
/// Returns whether such a hold is going on; `held` is its length so far.
pub(super) fn stop_hold(armed: &mut bool, held: &mut f32, new_press: bool, down: bool, dt: f32) -> bool {
    if !down {
        *armed = false;
        *held = 0.;
    } else if new_press && !*armed {
        *armed = true;
        *held = 0.;
    } else if *armed {
        *held += dt;
    }
    *armed && down
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    /// "What? X is evolving!" (seconds so far).
    Hold(f32),
    /// The picture changing (seconds so far).
    Change(f32),
    /// "Congratulations! ..." until A.
    Done,
    /// "Huh? X stopped evolving!" until A.
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub slot: usize,
    pub name: String,
    pub into: u16,
    pub phase: Phase,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub line: String,
    /// The kind on the disc.
    pub kind: u16,
    pub prompts: Vec<(String, String)>,
}

#[derive(Resource, Default)]
pub(super) struct Evolution {
    /// Team slots to look at, in team order, after the battle that levelled them.
    pub queue: VecDeque<usize>,
    pub run: Option<Run>,
    pub just_closed: bool,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    /// The stop button's hold in the scene on screen (stop_hold).
    stop_armed: bool,
    stop_held: f32,
}

impl Evolution {
    pub fn blocks_field(&self) -> bool {
        self.run.is_some() || self.just_closed
    }
}

/// FireRed's three lines (battle_message.c gText_PkmnIsEvolving, gText_CongratsPkmnEvolved,
/// gText_PkmnStoppedEvolving), without their control codes.
pub(super) fn line(run: &Run, into_name: &str) -> String {
    match run.phase {
        Phase::Hold(_) | Phase::Change(_) => format!("What?\n{} is evolving!", run.name),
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
        if let Some(into) = session.data.evolution_target(m).filter(|k| runnable(*k)) {
            let name = m.nickname.clone().unwrap_or_else(|| super::team_screen::species_name(&session.data, m.species));
            return Some(Run { slot, name, into, phase: Phase::Hold(0.) });
        }
    }
    None
}

/// Starts after a battle has fully ended, runs the phases, applies the evolution when the picture changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut evo: ResMut<Evolution>,
    mut session: ResMut<Session>,
    mut battle: ResMut<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut hand: ResMut<super::hand_back::HandBack>,
) {
    let evo = &mut *evo;
    evo.just_closed = false;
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
        (evo.stop_armed, evo.stop_held) = (false, 0.);
        return;
    }
    let ok = [KeyCode::Space, KeyCode::Enter].iter().any(|k| keys.just_pressed(*k));
    let dt = time.delta_secs();
    const STOP_KEYS: [KeyCode; 3] = [KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape];
    let holding = stop_hold(&mut evo.stop_armed, &mut evo.stop_held, STOP_KEYS.iter().any(|k| keys.just_pressed(*k)), STOP_KEYS.iter().any(|k| keys.pressed(*k)), dt);
    let stop = holding && evo.stop_held >= STOP_HOLD_SECS;
    let Some(run) = evo.run.as_mut() else { return };
    match run.phase {
        Phase::Hold(_) if stop => run.phase = Phase::Stopped,
        // A hold of the stop button begun in time is let run to its end.
        Phase::Hold(s) if s + dt >= HOLD_SECS && !holding => run.phase = Phase::Change(0.),
        Phase::Hold(s) => run.phase = Phase::Hold(s + dt),
        Phase::Change(s) if s + dt >= CHANGE_SECS => {
            let Session { data, state, .. } = &mut *session;
            let into = run.into;
            if let Some(m) = state.party.get_mut(run.slot) {
                let names = |k: u16| super::team_screen::species_name(data, k);
                if let Err(e) = m.evolve(data, into, &mut state.pokedex, names) {
                    session.error = e;
                }
            }
            run.phase = Phase::Done;
        }
        Phase::Change(s) => run.phase = Phase::Change(s + dt),
        Phase::Done | Phase::Stopped if ok => {
            evo.run = None;
            evo.just_closed = true;
            hand.by_key();
        }
        Phase::Done | Phase::Stopped => {}
    }
}

/// Draws the scene while one runs.
pub(super) fn draw(
    mut c: Commands,
    mut evo: ResMut<Evolution>,
    session: Res<Session>,
    pad: Res<super::gamepad::Pad>,
    (fonts, icons, server, portraits): (Option<Res<Fonts>>, Option<Res<Icons>>, Res<AssetServer>, Res<super::portraits::Portraits>),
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
    let from = session.state.party.get(run.slot).map_or(run.into, |m| m.species);
    // The picture changes halfway through the change.
    let kind = match run.phase {
        Phase::Change(s) if s >= CHANGE_SECS / 2. => run.into,
        _ => from,
    };
    let into_name = super::team_screen::species_name(&session.data, run.into);
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let pad_ui = pad.shows_pad();
    let prompts = match run.phase {
        Phase::Hold(_) => vec![if pad_ui { p(pad.name(Gb::East), "HOLD TO STOP") } else { p(super::prompt_keys::BACK, "HOLD TO STOP") }],
        Phase::Change(_) => Vec::new(),
        Phase::Done | Phase::Stopped => vec![if pad_ui { p(pad.name(Gb::South), "OK") } else { p(super::prompt_keys::OK, "OK") }],
    };
    let shown = Shown { line: line(&run, &into_name), kind, prompts };
    // The team's model picture once it is drawn (the evolved kind's after the team is drawn again).
    let state = format!("{shown:?} {}", portraits.done);
    if evo.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = evo.root.take() {
        c.entity(root).despawn();
    }
    evo.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let picture = portraits.of_kind(&server, &super::models::species_key(&session.data, shown.kind));
    let root = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.),
                height: percent(100.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::dim(root);
            parts::big_disc(root, &kit, Some(picture));
            root.spawn(Node { position_type: PositionType::Absolute, left: percent(4.), right: percent(4.), bottom: px(t::TEXT_BOX_BOTTOM), ..default() })
                .with_children(|b| parts::text_box(b, &kit, None, &shown.line, t::EVOLUTION_BOX_W));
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

    #[test]
    fn firered_s_three_lines() {
        let mut run = Run { slot: 0, name: "CATERPIE".into(), into: 0, phase: Phase::Hold(0.) };
        assert_eq!(line(&run, "METAPOD"), "What?\nCATERPIE is evolving!");
        run.phase = Phase::Done;
        assert_eq!(line(&run, "METAPOD"), "Congratulations! Your CATERPIE\nevolved into METAPOD!");
        run.phase = Phase::Stopped;
        assert_eq!(line(&run, "METAPOD"), "Huh? CATERPIE\nstopped evolving!");
    }

    /// BL-3229: taps never stop an evolution, a button down from before the scene never does, a hold begun in the
    /// scene does after half a second.
    #[test]
    fn an_evolution_is_stopped_by_a_hold_never_by_a_tap() {
        let dt = 1. / 60.;
        // Taps: six frames down, six up, for the whole hold of the line.
        let (mut armed, mut held, mut longest) = (false, 0.0_f32, 0.0_f32);
        for frame in 0..90 {
            let down = frame % 12 < 6;
            stop_hold(&mut armed, &mut held, frame % 12 == 0, down, dt);
            longest = longest.max(held);
        }
        assert!(longest < STOP_HOLD_SECS, "{longest}");
        // Down since before the scene: never counted.
        let (mut armed, mut held) = (false, 0.0_f32);
        for _ in 0..90 {
            assert!(!stop_hold(&mut armed, &mut held, false, true, dt));
        }
        assert_eq!(held, 0.);
        // A hold begun in the scene: stops after half a second, also when every frame reports the press anew.
        for every_frame_new in [false, true] {
            let (mut armed, mut held, mut frames) = (false, 0.0_f32, 0);
            while held < STOP_HOLD_SECS && frames < 90 {
                assert!(stop_hold(&mut armed, &mut held, frames == 0 || every_frame_new, true, dt));
                frames += 1;
            }
            assert!((30..=32).contains(&frames), "{frames}");
        }
    }
}
