//! `--own-smoke --field-scripts --actor-scenes` (0.12.0, own scenes OS-1 to OS-4), hidden and silent, a Story game with FireRed's scripts on:
//! a player who chose SQUIRTLE at OAK's and holds the CASCADEBADGE stands in Cerulean City below the girl who is there
//! because of it (own-scenes.json: the person is not in FireRed's map), talks to her as any person is talked to, says YES to
//! her BULBASAUR, NO to the nickname, and has a level 12 BULBASAUR in the team, the POKeDEX marked, her flag set, FireRed's
//! fanfare asked for; talked to again she gives nothing. Pictures own-*.png next to the exe; the result to
//! own-smoke-result.json; exit 1 on failure.
use super::{Preferences, Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::{OtId, Play, Pokemon};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Start,
    /// The first talk: the gift.
    Gift,
    /// The second talk: only her words.
    Again,
    Done,
}

/// The cell below the girl, and the way up to her.
const BELOW: Cell = Cell(25, 20);
const UP: Cell = Cell(0, -1);

#[derive(Resource, Default)]
pub(super) struct OwnSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    /// Frames in this stage.
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    talked: bool,
    /// The questions answered in this talk, and the frame the last was answered on.
    answered: u32,
    answered_t: u32,
    /// The picture each marker takes (once), and the frame its marker was first seen on.
    taken: [bool; 3],
    seen_t: [Option<u32>; 3],
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
}

impl OwnSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[own-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.talked = false;
        self.answered = 0;
        self.taken = [false; 3];
        self.seen_t = [None; 3];
        self.lines.clear();
    }
}

/// The pictures of a talk, by what the screen shows: the offer with its question, the "obtained" line, the nickname question.
const SHOTS: [&str; 3] = ["own-1-offer", "own-2-obtained", "own-3-nickname"];
/// Frames a marker stands before its picture (the text has been written out by then).
const SETTLE: u32 = 70;

/// Plays the keys and checks each stage (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<OwnSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    p: Res<Preferences>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    sound: Res<super::sound_device::SoundPlayer>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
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
    for k in [KeyCode::Space, KeyCode::Digit1, KeyCode::ShiftLeft] {
        keys.release(k);
    }
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).cloned().unwrap_or_default().replace('\n', " ");
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut OwnSmoke, c: &mut Commands, name: &str| {
        crate::flat_check::shoot(c, path.with_file_name(format!("{name}.png")));
        sm.shots.push(format!("{name}.png"));
    };
    if sm.frames > 20_000 {
        let stage = sm.stage;
        sm.check("finishes in time", false, format!("stopped in {stage:?}; lines {:?}", sm.lines));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    let starter = session.data.ids["SPECIES_SQUIRTLE"];
    let bulbasaur = session.data.ids["SPECIES_BULBASAUR"];
    match sm.stage {
        Stage::Start => {
            if sm.t < 30 {
                return;
            }
            // A Story game of a player who chose SQUIRTLE at OAK's (VAR_STARTER_MON 1), holds the CASCADEBADGE (FLAG_BADGE02_GET)
            // and has that SQUIRTLE; below the girl's cell, facing her.
            let st = &mut *session;
            st.state.play = Some(Play::Story);
            st.state.events.flag_set(0x821);
            let _ = st.state.events.var_set(0x4031, 1);
            if st.state.party.is_empty() {
                let mon = Pokemon::create(&st.data, &mut st.state.rng, starter, 12, 31, Some(0), OtId::Player, st.state.trainer_id).expect("a SQUIRTLE");
                st.state.party.push(mon);
            }
            s.place("cerulean", BELOW, Some(UP));
            sm.check("scripts and map scenes are on (a Story game)", p.field_scripts && p.actor_scenes, format!("{} {}", p.field_scripts, p.actor_scenes));
            sm.next(Stage::Gift);
        }
        Stage::Gift | Stage::Again => {
            // The people's models are brought in as the map is entered; a player takes seconds to walk up.
            if sm.t < 300 {
                return;
            }
            if !sm.talked {
                if sm.stage == Stage::Gift {
                    let there = s.world.map("cerulean").npcs.iter().any(|n| n.script == "OwnScene_CeruleanCity_GirlBulbasaur" && n.at == Cell(25, 19));
                    sm.check("the girl stands beside the Pokemon Center once the badge is held", there, format!("{:?}", s.world.map("cerulean").npcs.iter().map(|n| (n.at, n.script.as_str())).collect::<Vec<_>>()));
                    shot(sm, &mut c, "own-0-stand");
                }
                keys.press(KeyCode::Space);
                sm.talked = true;
                sm.t = 301;
                return;
            }
            let talking = field.active() || s.game.dialogue.is_some() || s.game.script_locked;
            if sm.t < 340 || talking {
                // The markers: what the screen shows that the strip pictures.
                let last = sm.lines.last().cloned().unwrap_or_default();
                let shown = [field.wants_choice() && sm.answered == 0, last.contains("obtained a BULBASAUR"), field.wants_choice() && sm.answered == 1];
                let mut hold = false;
                if sm.stage == Stage::Gift {
                    for (i, on) in shown.into_iter().enumerate() {
                        if on && !sm.taken[i] {
                            let since = *sm.seen_t[i].get_or_insert(sm.t);
                            hold = true;
                            if sm.t >= since + SETTLE {
                                shot(sm, &mut c, SHOTS[i]);
                                sm.taken[i] = true;
                            }
                        }
                    }
                }
                if hold {
                    return;
                }
                if field.wants_choice() {
                    // YES to the gift, NO (B) to the nickname.
                    if sm.t >= sm.answered_t + 40 {
                        keys.press(if sm.answered == 0 { if field.choice().is_some_and(|l| l.direct_keys()) { KeyCode::Digit1 } else { KeyCode::Space } } else { KeyCode::ShiftLeft });
                        sm.answered += 1;
                        sm.answered_t = sm.t;
                    }
                } else if sm.t % 20 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            if sm.t < 400 {
                return;
            }
            let all = sm.lines.join(" | ");
            let team: Vec<(u16, u8)> = session.state.party.iter().map(|m| (m.species, m.level)).collect();
            if sm.stage == Stage::Gift {
                sm.check("her offer, FireRed's fanfare and 'obtained' line and the nickname question are said", all.contains("You beat MISTY? Wow!") && all.contains("obtained a BULBASAUR!") && all.contains("give a nickname"), all.clone());
                sm.check("a level 12 BULBASAUR is in the team after the SQUIRTLE", team == [(starter, 12), (bulbasaur, 12)], format!("{team:?}"));
                sm.check("the POKeDEX has marked BULBASAUR", session.state.pokedex.caught_national(1), String::new());
                sm.check("her own flag is set (once)", session.state.events.flag_get(0x4AA), String::new());
                {
                    use firered_native_prototype::sound::{Request, song_number};
                    let fanfare = song_number("MUS_LEVEL_UP").unwrap_or(0);
                    let asked = sound.sounds.requests().iter().filter(|r| **r == Request::Fanfare(fanfare)).count();
                    sm.check("FireRed's fanfare was asked for once", asked == 1, format!("{asked}"));
                }
                sm.check("both questions were answered", sm.answered == 2, format!("{}", sm.answered));
                s.place("cerulean", BELOW, Some(UP));
                sm.next(Stage::Again);
            } else {
                sm.check("talked to again she only talks", all.contains("Please be kind to BULBASAUR!") && !all.contains("Wow"), all.clone());
                sm.check("and gives nothing more", team.len() == 2, format!("{team:?}"));
                finish(sm, &path, &session, &mut exit);
            }
        }
        Stage::Done => {}
    }
}

fn finish(sm: &mut OwnSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 9;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("own smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.stage = Stage::Done;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
