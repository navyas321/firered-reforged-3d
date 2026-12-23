//! The VS SEEKER in the field (design VS-SEEKER-and-rematches.md V-3 and V-4): the game's side of `firered_native_prototype::vs_seeker`,
//! which holds FireRed's rules. USE on the VS SEEKER in the BAG, or SELECT with it registered, starts it here (vs_seeker.c Task_VsSeeker_0):
//!
//! - the battery is not full: "The battery isn't charged enough" and the steps still needed; nothing else happens;
//! - nobody in reach is unfought or has a team to rematch with: "There are no TRAINERS within range who can battle..."; the battery stays full;
//! - otherwise RED and everyone are held for the use: 15 frames, then the device's two beeps (SE_CONTEST_MONS_TURN, 16 and 11 frames on), the
//!   effect ending 86 frames after it began (2 to set up and the 84 of sAnim_VSSeeker). Then the battery is empty, whatever the answers, and each
//!   trainer in reach shows his: "!" (not fought), "X" (no rematch now) or "!!" (wants one, turned to face down), SE_PIN when somebody does. After
//!   48 frames more (sMovementScript_Wait48) the line "The other TRAINERS don't appear to be ready for battle" is said when nobody answered with
//!   more than "X"; else RED is free. A trainer who wants a rematch waves until the offer is over (the people's wave: actors.rs, models.rs).
//!
//! Not built (no art in the game for it): RED's own hold-up animation (his picture with the device raised) and the people's raised-hand clips.
//! The wave is the lift and lean of the whole person (vs_seeker.rs `pose`); RED stands still for the 86 frames, the beeps sounding.
use super::*;
use firered_native_prototype::vs_seeker as rules;

#[derive(Resource, Default)]
pub(super) struct VsSeekerScene {
    /// USE was pressed: the use is decided from where RED stands when [`drive`] next runs.
    asked: bool,
    active: Option<Active>,
}

struct Active {
    /// Frames since the use began (game frames, 60 a second).
    frame: u32,
    acc: f32,
    stage: Stage,
}

#[derive(PartialEq, Eq)]
enum Stage {
    /// The effect: the beeps, then the answers.
    Effect,
    /// The answers are shown; `frames` left of Wait48. `read` is whether the "not ready" line follows.
    Waiting { frames: u32, read: bool },
}

impl VsSeekerScene {
    pub fn busy(&self) -> bool {
        self.asked || self.active.is_some()
    }
    /// Starts the use (USE on the VS SEEKER, or SELECT with it registered).
    pub fn begin(&mut self) {
        if !self.busy() {
            self.asked = true;
        }
    }
}

/// FieldUseFunc_VsSeeker (item_use.c 712-730): refused where the device does not work (FireRed's "not the time" line is the caller's);
/// else the use begins. True when it began.
pub(super) fn use_it(session: &persistence::Session, sim: &Simulation, scene: &mut VsSeekerScene) -> bool {
    let map = sim.world.map(&sim.game.map);
    if !rules::works_here(&map.map_type, &map.source) || scene.busy() {
        return false;
    }
    let _ = session;
    scene.begin();
    true
}

/// The lines of the device by FireRed's labels, with the steps still needed in {STR_VAR_1} for the first.
fn lines(field: &field_screen::Field, label: &str, steps: Option<u8>) -> Vec<String> {
    let strings = [steps.map(|n| n.to_string()).unwrap_or_default(), String::new(), String::new()];
    let raw = field.data.label(label).and_then(|a| field.data.text(a)).unwrap_or_default().replace("{PAUSE_UNTIL_PRESS}", "");
    field_screen::decode_pages(&raw, &strings, &field.names).unwrap_or_default()
}

pub(super) fn drive(
    mut scene: ResMut<VsSeekerScene>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time>,
) {
    let scene = &mut *scene;
    if std::mem::take(&mut scene.asked) {
        if battle.active {
            return;
        }
        let seen = rules::on_ground(rules::gather(&field.actors, &field.data), &s.world, &s.game.map, s.game.position);
        let state = &session.state;
        let fought = |t: u16| state.events.flag_get(rules::TRAINER_FLAGS_START + t);
        match rules::begin(&session.data.rematches, &state.vs_seeker, &seen, s.game.position, &fought) {
            rules::Start::NotCharged { steps } => {
                s.game.dialogue = Some((String::new(), lines(&field, rules::TEXT_NOT_CHARGED, Some(steps)), 0));
            }
            rules::Start::NoOneInRange => {
                s.game.dialogue = Some((String::new(), lines(&field, rules::TEXT_NO_ONE, None), 0));
            }
            rules::Start::Go => {
                s.game.script_locked = true;
                scene.active = Some(Active { frame: 0, acc: 0., stage: Stage::Effect });
            }
        }
        return;
    }
    let Some(a) = scene.active.as_mut() else { return };
    if battle.active {
        scene.active = None;
        s.game.script_locked = false;
        return;
    }
    a.acc += time.delta_secs() * 60.;
    while a.acc >= 1. {
        a.acc -= 1.;
        a.frame += 1;
        match a.stage {
            Stage::Effect => {
                let first = rules::START_FRAMES + rules::FIRST_BEEP_FRAMES;
                if a.frame == first || a.frame == first + rules::SECOND_BEEP_FRAMES {
                    super::sound_device::ask("seeker.beep");
                }
                if a.frame >= rules::EFFECT_FRAMES {
                    // The end of the effect: the battery is emptied and the trainers answer.
                    let seen = rules::on_ground(rules::gather(&field.actors, &field.data), &s.world, &s.game.map, s.game.position);
                    let persistence::Session { data, state, .. } = &mut *session;
                    let flags = state.events.clone();
                    let fought = |t: u16| flags.flag_get(rules::TRAINER_FLAGS_START + t);
                    let mut rng = state.rng.clone();
                    let reply = rules::answer(&data.rematches, state, &seen, s.game.position, &fought, &mut || rng.next16());
                    state.rng = rng;
                    for (local, mark) in &reply.marks {
                        let kind = match mark {
                            rules::Mark::Unfought => firered_native_prototype::actors::EMOTE_EXCLAMATION,
                            rules::Mark::No => firered_native_prototype::actors::EMOTE_X,
                            rules::Mark::Rematch => firered_native_prototype::actors::EMOTE_DOUBLE_EXCLAMATION,
                        };
                        field.actors.mark(*local, kind);
                        // sMovementScript_TrainerRematch: he steps in place facing down, then shows "!!".
                        if *mark == rules::Mark::Rematch {
                            if let Some(person) = field.actors.object(*local) {
                                person.facing = firered_native_prototype::SOUTH;
                            }
                        }
                    }
                    if reply.found == rules::Found::Rematches {
                        super::sound_device::ask("seeker.pin");
                    }
                    a.stage = Stage::Waiting { frames: rules::WAIT_FRAMES, read: reply.found == rules::Found::Nothing };
                }
            }
            Stage::Waiting { ref mut frames, read } => {
                *frames = frames.saturating_sub(1);
                if *frames == 0 {
                    if read {
                        // Task_VsSeeker_3: nobody answered with more than "X".
                        s.game.dialogue = Some((String::new(), lines(&field, rules::TEXT_NOT_READY, None), 0));
                    }
                    s.game.script_locked = false;
                    scene.active = None;
                    return;
                }
            }
        }
    }
}
