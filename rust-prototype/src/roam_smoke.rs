//! `--roam-smoke [route1|route22|steps|baseline|mtmoon|mtmoon-baseline]` (BL-2866), hidden and silent:
//! - route1 / route22: picks a starter, stands in the grass and waits for roaming Pokémon; checks
//!   they appear within 5 s, move, and only ever stand on eligible ground; then steps onto one and
//!   checks the battle is with that kind and level and the music switches; runs away and checks the
//!   Pokémon is gone and no other battle starts within the grace time. Route 22 has kinds without a
//!   Let's Go model, so its roaming Pokémon are drawn as markers.
//! - steps: walks Route 1's grass for 500 steps with roaming on: no battle may start from a hidden
//!   step roll (only from touching a roaming Pokémon, which is run from).
//! - mtmoon: the route1 checks on Mt. Moon 1F (a cave floor instead of tall grass). Roaming applies
//!   there only once the battles have every move its wild Pokémon know (Astonish, Encore, Mud Sport,
//!   Stun Spore are missing today), so this mode fails until then.
//! - baseline / mtmoon-baseline: the same watch with roaming off, for the frame-time comparison.
//! - hitch: the felt-hitch walk (D-34), cold: walks Route 1's grass for 15 s, stands in Viridian City
//!   for 5 s, walks Route 22's grass for 15 s (battles run from), and counts frames over 25 ms while
//!   walking (not in a battle, nor in the half second after a map cut or a battle). Add `--no-warm` for
//!   the same walk without model warming. A measurement: it passes when the walk completes.
//! Writes roam-smoke-result.json next to the exe; exit 1 on failure. Add `--roam-seed N` to vary.
use super::{Simulation, battle_screen, music, persistence, roaming};
use bevy::prelude::*;
use firered_native_prototype::{Cell, roam};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Route1,
    Route22,
    Steps,
    /// Route 1 with roaming off: the frame-time baseline (design test 16).
    Baseline,
    /// The Route 1 checks on Mt. Moon 1F.
    MtMoon,
    /// Mt. Moon 1F with roaming off.
    MtMoonBaseline,
    /// The felt-hitch walk, Route 1 to Route 22 (D-34).
    Hitch,
    /// Moving pictures of a walk (walk_stills.rs): its own driver and result.
    Stills,
    /// Pictures of a scene that walks the player (script_stills.rs): its own driver and result.
    ScriptWalk,
    /// Pictures of a person talked to, through the game's own path (talk_stills.rs): its own driver and result.
    Talk,
}

/// The felt-hitch walk: map and seconds on it.
const HITCH_LEGS: [(&str, f32); 3] = [("route1", 15.), ("viridian", 5.), ("route22", 15.)];
/// A frame this long while walking is felt.
const HITCH_MS: f32 = 25.;

impl Mode {
    pub fn parse(arg: Option<&str>) -> Self {
        match arg {
            Some("route22") => Self::Route22,
            Some("steps") => Self::Steps,
            Some("baseline") => Self::Baseline,
            Some("mtmoon") => Self::MtMoon,
            Some("mtmoon-baseline") => Self::MtMoonBaseline,
            Some("hitch") => Self::Hitch,
            Some("stills") => Self::Stills,
            Some("script-walk") => Self::ScriptWalk,
            Some("talk") => Self::Talk,
            _ => Self::Route1,
        }
    }
    fn map(self) -> &'static str {
        match self {
            Self::Route22 => "route22",
            Self::MtMoon | Self::MtMoonBaseline => "mt_moon_1f",
            _ => "route1",
        }
    }
    /// Roaming is off in this mode (a frame-time baseline).
    pub fn baseline(self) -> bool {
        matches!(self, Self::Baseline | Self::MtMoonBaseline)
    }
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
enum Stage {
    #[default]
    Starter,
    Watch,
    Touch,
    Battle,
    After,
    Walk,
}

#[derive(Resource, Default)]
pub(super) struct RoamSmoke {
    result: Option<PathBuf>,
    mode: Mode,
    stage: Stage,
    frame: u32,
    stage_frames: u32,
    seconds: f32,
    first_seen: Option<f32>,
    moved: bool,
    bad_ground: Vec<String>,
    target: Option<(u32, String, u8)>,
    fought: Option<(String, u16)>,
    music: Option<&'static str>,
    gone_after: bool,
    second_battle: bool,
    strip: Option<(Cell, Cell)>,
    steps: u32,
    last: Option<Cell>,
    roaming_battles: u32,
    step_battles: u32,
    markers_used: bool,
    battle_seen: bool,
    /// Frames a roaming Pokémon was out of the grass before its model was ready (must stay 0).
    wandered_unready: u32,
    /// Design test 16: frame time and roaming cost while watching.
    watch_frames: u32,
    frame_ms_sum: f32,
    roamers_sum: u32,
    cost_us_sum: f32,
    /// Design test 17: frames a walking roaming Pokémon was drawn where it was the frame before.
    drawn_last: std::collections::HashMap<u32, [f32; 2]>,
    wander_frames: u32,
    wander_still: u32,
    done: Option<bool>,
    notes: Vec<String>,
    /// The felt-hitch walk: leg, seconds on it, seconds since a cut or a battle, frame counts.
    leg: usize,
    leg_time: f32,
    calm: f32,
    hitch_frames: u32,
    hitch_over: u32,
    hitch_worst: f32,
    all_over: u32,
    was_battle: bool,
}

/// Two grass tiles one above the other on the map, for walking up and down.
fn strip_on(map: &firered_native_prototype::Map) -> Option<(Cell, Cell)> {
    for y in 2..map.height() as i32 - 3 {
        for x in 2..map.width() as i32 - 2 {
            let (a, b) = (Cell(x, y), Cell(x, y + 1));
            if roam::eligible(map, a) && roam::eligible(map, b) {
                return Some((a, b));
            }
        }
    }
    None
}

impl RoamSmoke {
    pub fn new(enabled: bool, mode: Mode, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), mode, ..default() }
    }
}

fn set_stage(sm: &mut RoamSmoke, stage: Stage) {
    sm.stage = stage;
    sm.stage_frames = 0;
}

/// Plays the keyboard and moves the player for each stage.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut sm: ResMut<RoamSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    roamers: Res<roaming::Roamers>,
    time: Res<Time>,
) {
    if sm.result.is_none() || sm.done.is_some() || matches!(sm.mode, Mode::Stills | Mode::ScriptWalk | Mode::Talk) {
        return;
    }
    sm.frame += 1;
    sm.stage_frames += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::Space, KeyCode::ArrowUp, KeyCode::ArrowDown] {
        keys.release(k);
    }
    // In any battle: run away, then leave the battle screen.
    if battle.active {
        // The opening's and the ending's lines wait for the button as a player gives it (A, Space): pressed
        // the way the battle-flow smoke does, whenever the buttons are not up.
        if director.directing() && !director.choosing() {
            if sm.stage_frames % 8 == 0 {
                keys.press(KeyCode::Space);
            }
            return;
        }
        if battle.battle.fled || battle.battle.winner.is_some() {
            if sm.stage_frames % 6 == 0 {
                keys.press(KeyCode::Escape);
            }
        } else if sm.stage_frames % 10 == 0 {
            keys.press(KeyCode::Digit5);
        }
        return;
    }
    match sm.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sm.frame > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            let map = sm.mode.map();
            let strip = {
                let m = s.world.map(map);
                let mut found = None;
                for y in 2..m.height() as i32 - 3 {
                    for x in 2..m.width() as i32 - 2 {
                        let (a, b) = (Cell(x, y), Cell(x, y + 1));
                        if roam::eligible(m, a) && roam::eligible(m, b) && found.is_none() {
                            found = Some((a, b));
                        }
                    }
                }
                found
            };
            let Some(strip) = strip else { return };
            sm.strip = Some(strip);
            s.game.map = map.into();
            s.game.position = strip.0;
            s.game.motion = None;
            s.dirty = true;
            let next = if matches!(sm.mode, Mode::Steps | Mode::Hitch) { Stage::Walk } else { Stage::Watch };
            set_stage(&mut sm, next);
            sm.calm = 0.;
        }
        Stage::Watch => {
            sm.seconds += time.delta_secs();
            if sm.seconds > 8. {
                set_stage(&mut sm, Stage::Touch);
            }
        }
        Stage::Touch => {
            // Step onto a roaming Pokémon that can be touched (not emerging or leaving).
            if sm.target.is_none() {
                if let Some(r) = roamers.state.roamers.iter().find(|r| matches!(r.phase, roam::Phase::Pause | roam::Phase::Notice)) {
                    sm.target = Some((r.id, r.species.clone(), r.level));
                    s.game.position = r.cell;
                    s.game.motion = None;
                }
            }
        }
        Stage::Walk => {
            if sm.mode == Mode::Hitch {
                sm.leg_time += time.delta_secs();
                if sm.leg_time > HITCH_LEGS[sm.leg.min(HITCH_LEGS.len() - 1)].1 {
                    sm.leg += 1;
                    sm.leg_time = 0.;
                    sm.calm = 0.;
                    let Some(&(map, _)) = HITCH_LEGS.get(sm.leg) else { return };
                    sm.strip = strip_on(s.world.map(map));
                    let cell = sm.strip.map_or_else(|| s.world.map(map).spawn, |st| st.0);
                    s.place(map, cell, None);
                    sm.last = None;
                    return;
                }
            }
            let Some((top, _)) = sm.strip else { return };
            let here = s.game.position;
            if sm.last.is_some_and(|l| l != here) {
                sm.steps += 1;
            }
            sm.last = Some(here);
            if !s.game.busy() {
                keys.press(if here == top { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
            }
        }
        Stage::Battle | Stage::After => {}
    }
}

/// Watches the outcome and writes the result.
#[allow(clippy::too_many_arguments)]
pub(super) fn check(
    mut sm: ResMut<RoamSmoke>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    roamers: Res<roaming::Roamers>,
    music: Res<music::Music>,
    session: Res<persistence::Session>,
    markers: Query<&roaming::Marker>,
    characters: Query<&super::models::Character>,
    time: Res<Time>,
    warmer: Res<super::models::Warmer>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    if sm.done.is_some() || matches!(sm.mode, Mode::Stills | Mode::ScriptWalk | Mode::Talk) {
        return;
    }
    let map = s.world.map(&s.game.map);
    if sm.mode == Mode::Hitch && sm.stage == Stage::Walk {
        // Felt hitches: frames over 25 ms while walking, not in a battle nor just after a cut or one.
        let ms = time.delta_secs() * 1000.;
        sm.calm += time.delta_secs();
        if battle.active || sm.was_battle != battle.active {
            sm.calm = 0.;
        }
        sm.was_battle = battle.active;
        if ms > HITCH_MS {
            sm.all_over += 1;
        }
        if sm.calm > 0.5 {
            sm.hitch_frames += 1;
            if ms > HITCH_MS {
                sm.hitch_over += 1;
                if sm.notes.len() < 40 {
                    let note = format!("{:.0} ms on {} after {:.1} s", ms, s.game.map, sm.leg_time);
                    sm.notes.push(note);
                }
            }
            sm.hitch_worst = sm.hitch_worst.max(ms);
        }
    }
    if sm.stage == Stage::Watch && s.game.map == sm.mode.map() {
        sm.watch_frames += 1;
        sm.frame_ms_sum += time.delta_secs() * 1000.;
        sm.roamers_sum += roamers.state.roamers.len() as u32;
        sm.cost_us_sum += roamers.cost_us;
        let mut now = std::collections::HashMap::new();
        for r in &roamers.state.roamers {
            if let Some((pos, _)) = roamers.drawn(r.id) {
                if r.moving() && r.progress > 0.05 && r.progress < 0.95 {
                    if let Some(&last) = sm.drawn_last.get(&r.id) {
                        sm.wander_frames += 1;
                        if (pos[0] - last[0]).abs() < 1e-5 && (pos[1] - last[1]).abs() < 1e-5 {
                            sm.wander_still += 1;
                        }
                    }
                }
                now.insert(r.id, pos);
            }
        }
        sm.drawn_last = now;
    }
    if s.game.map == sm.mode.map() {
        for r in &roamers.state.roamers {
            // D-14: a roaming Pokémon stays in the grass until its model is ready.
            if !matches!(r.phase, roam::Phase::Emerging)
                && roamers.entity(r.id).and_then(|e| characters.get(e).ok()).is_some_and(|ch| !ch.ready)
            {
                sm.wandered_unready += 1;
            }
            let ok = |c| roamers.state.outside_ok(map, r, c); // grass, or plain ground within 2 steps of its patch (BL-3216)
            if !ok(r.cell) || !ok(r.from) {
                sm.bad_ground.push(format!("{} at {:?}", r.species, r.cell));
            }
            if r.moving() {
                sm.moved = true;
            }
        }
        if !roamers.state.roamers.is_empty() && sm.first_seen.is_none() && sm.stage != Stage::Starter {
            sm.first_seen = Some(sm.seconds);
        }
        if !markers.is_empty() {
            sm.markers_used = true;
        }
    }
    if battle.active && battle.integrated {
        if !sm.battle_seen {
            sm.battle_seen = true;
            // A battle with no roaming Pokémon behind it came from a hidden step roll.
            if roamers.in_battle.is_none() {
                sm.step_battles += 1;
            }
        }
        if roamers.in_battle.is_some() {
            if sm.stage == Stage::Touch || sm.stage == Stage::Watch {
                sm.fought = Some((battle.battle.mons[1].name.clone(), battle.battle.mons[1].level));
                set_stage(&mut sm, Stage::Battle);
            }
            if sm.music.is_none() && music.wanted == Some("battle_wild") {
                sm.music = music.wanted;
            }
        }
    } else {
        sm.battle_seen = false;
    }
    sm.roaming_battles = roamers.battles;
    let error = (!session.error.is_empty()).then(|| session.error.clone());
    let mut finish: Option<bool> = None;
    match sm.mode {
        Mode::Baseline | Mode::MtMoonBaseline => {
            if sm.stage == Stage::Touch {
                finish = Some(roamers.state.roamers.is_empty() && error.is_none());
            }
        }
        Mode::Hitch => {
            if sm.leg >= HITCH_LEGS.len() || sm.frame > 60_000 || error.is_some() {
                finish = Some(sm.leg >= HITCH_LEGS.len() && error.is_none() && sm.bad_ground.is_empty());
            }
        }
        Mode::Steps => {
            if sm.steps >= 500 || sm.frame > 60_000 || error.is_some() {
                finish = Some(sm.steps >= 500 && sm.step_battles == 0 && error.is_none() && sm.bad_ground.is_empty());
            }
        }
        _ => {
            if sm.stage == Stage::Battle && !battle.active && roamers.in_battle.is_none() {
                set_stage(&mut sm, Stage::After);
            }
            if sm.stage == Stage::After {
                if let Some((id, _, _)) = &sm.target {
                    sm.gone_after = roamers.state.get(*id).is_none();
                }
                if battle.active {
                    sm.second_battle = true;
                }
                if sm.stage_frames as f32 * (1. / 60.) > 1.5 || sm.second_battle {
                    let target_ok = match (&sm.target, &sm.fought) {
                        (Some((_, species, level)), Some((name, fought_level))) => {
                            name.eq_ignore_ascii_case(species) && u16::from(*level) == *fought_level
                        }
                        _ => false,
                    };
                    finish = Some(
                        sm.first_seen.is_some_and(|t| t <= 5.)
                            && sm.moved
                            && sm.bad_ground.is_empty()
                            && sm.wandered_unready == 0
                            && target_ok
                            && sm.music == Some("battle_wild")
                            && sm.gone_after
                            && !sm.second_battle
                            && error.is_none()
                            && (sm.mode != Mode::Route22 || sm.markers_used),
                    );
                }
            }
            if sm.frame > 60_000 || error.is_some() {
                finish = Some(false);
            }
        }
    }
    let Some(passed) = finish else { return };
    sm.done = Some(passed);
    let json = serde_json::json!({
        "passed": passed,
        "mode": format!("{:?}", sm.mode),
        "first_seen_s": sm.first_seen,
        "moved": sm.moved,
        "bad_ground": sm.bad_ground.iter().take(5).collect::<Vec<_>>(),
        "target": sm.target.as_ref().map(|(_, s, l)| format!("{s} Lv{l}")),
        "fought": sm.fought.as_ref().map(|(s, l)| format!("{s} Lv{l}")),
        "music": sm.music,
        "gone_after_battle": sm.gone_after,
        "second_battle_in_grace": sm.second_battle,
        "markers_used": sm.markers_used,
        "steps": sm.steps,
        "step_battles": sm.step_battles,
        "roaming_battles": sm.roaming_battles,
        "frames": sm.frame,
        "frames_wandering_before_model_ready": sm.wandered_unready,
        "watch_frame_ms_mean": sm.frame_ms_sum / sm.watch_frames.max(1) as f32,
        "watch_roamers_mean": sm.roamers_sum as f32 / sm.watch_frames.max(1) as f32,
        "roaming_update_us_mean": sm.cost_us_sum / sm.watch_frames.max(1) as f32,
        "wander_frames": sm.wander_frames,
        "wander_frames_not_moved": sm.wander_still,
        "hitch": (sm.mode == Mode::Hitch).then(|| serde_json::json!({
            "walking_frames": sm.hitch_frames,
            "walking_frames_over_25ms": sm.hitch_over,
            "walking_worst_ms": sm.hitch_worst,
            "all_frames_over_25ms": sm.all_over,
            "warming": warmer.enabled,
            "warming_draws": warmer.drawn,
            "warming_draws_while_walking": warmer.drawn_outdoors,
        })),
        "error": error,
        "notes": sm.notes,
    });
    let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("roam smoke: {}", if passed { "PASS" } else { "FAIL" });
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}
