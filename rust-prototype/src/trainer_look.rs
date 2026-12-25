//! `--trainer-look <id> --trainer-look-at MAP:X:Y` (a tool, tools/look-battle.sh): ONE trainer battle begun on a made map, hidden, with
//! stills of it. `--trainer-look-times 4.5,9` takes a still at each of those game seconds after the battle began;
//! `--trainer-look-every N` takes every Nth counted frame of the opening, from the first ring until the buttons are up (the cards have
//! arrived), and one there. `--trainer-look-status own2:poison,foe1:sleep` gives a party member (1 the first) a status; a side short of
//! the named member gets a twin of its first. `--trainer-look-person N` names the map's person who is the foe (else the nearest shown one
//! within 6 cells). Which stage the battle stands on is the game's own switch, FR3D_BATTLE_STAGE. Pictures: looks-trainer-<n>.png beside
//! the exe.

use bevy::prelude::*;
use firered_native_prototype::Cell;

use super::{battle_director, battle_screen, field_screen, persistence, smoke_clock, Simulation};

/// Frames a picture run may take before it gives up (the opening is about 500 frames at 60).
const LIMIT: u32 = 60 * 90;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Status {
    /// 0 the player's side, 1 the foe's.
    pub side: usize,
    /// The party's member, 0 the first.
    pub slot: usize,
    pub bits: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ask {
    pub trainer: u16,
    pub map: String,
    pub cell: (i32, i32),
    pub person: Option<u16>,
    pub times: Vec<f32>,
    pub every: Option<u32>,
    pub statuses: Vec<Status>,
}

/// The status word's bits, as FireRed's `status1` holds them (sleep's low bits are its turns).
fn bits(word: &str) -> Option<u32> {
    Some(match word {
        "sleep" => 3,
        "poison" => 1 << 3,
        "burn" => 1 << 4,
        "freeze" => 1 << 5,
        "paralysis" => 1 << 6,
        _ => return None,
    })
}

fn statuses(list: &str) -> Result<Vec<Status>, String> {
    list.split(',')
        .map(|one| {
            let bad = || format!("--trainer-look-status {one}: as own2:poison or foe1:sleep");
            let (who, word) = one.split_once(':').ok_or_else(bad)?;
            let (side, slot) = who.strip_prefix("own").map(|s| (0, s)).or_else(|| who.strip_prefix("foe").map(|s| (1, s))).ok_or_else(bad)?;
            let slot = slot.parse::<usize>().ok().filter(|n| (1..=6).contains(n)).ok_or_else(bad)?;
            Ok(Status { side, slot: slot - 1, bits: bits(word).ok_or_else(bad)? })
        })
        .collect()
}

/// The run asked for on the command line, None without `--trainer-look`; a wrong one is an error naming the argument.
pub(super) fn asked(args: &[String]) -> Result<Option<Ask>, String> {
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
    let Some(trainer) = after("--trainer-look") else { return Ok(None) };
    let trainer = trainer.parse().map_err(|_| format!("--trainer-look {trainer}: a trainer's number"))?;
    let at = after("--trainer-look-at").ok_or("--trainer-look-at MAP:X:Y is needed")?;
    let mut parts = at.split(':');
    let (map, x, y) = (parts.next().unwrap_or_default(), parts.next().and_then(|v| v.parse().ok()), parts.next().and_then(|v| v.parse().ok()));
    let (Some(x), Some(y)) = (x, y) else { return Err(format!("--trainer-look-at {at}: as MAP:X:Y")) };
    let times: Vec<f32> = match after("--trainer-look-times") {
        Some(list) => list.split(',').map(|t| t.parse().map_err(|_| format!("--trainer-look-times {list}: seconds"))).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let every = after("--trainer-look-every").map(|n| n.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("--trainer-look-every {n}: frames"))).transpose()?;
    if times.is_empty() == every.is_none() {
        return Err("--trainer-look needs one of --trainer-look-times or --trainer-look-every".into());
    }
    let person = after("--trainer-look-person").map(|n| n.parse().map_err(|_| format!("--trainer-look-person {n}: a map object's number"))).transpose()?;
    let statuses = after("--trainer-look-status").map(statuses).transpose()?.unwrap_or_default();
    Ok(Some(Ask { trainer, map: map.to_string(), cell: (x, y), person, times, every, statuses }))
}

/// The foe's person: of the map's shown people (`(local id, x, z)`), the nearest to the battle's cell within 6 cells; 0 none.
fn nearest(people: impl Iterator<Item = (u16, i32, i32)>, cell: (i32, i32)) -> u16 {
    people.map(|(id, x, z)| ((x - cell.0).abs() + (z - cell.1).abs(), id)).filter(|p| p.0 <= 6).min().map_or(0, |p| p.1)
}

#[derive(Resource)]
pub(super) struct TrainerLook {
    ask: Option<Ask>,
    pictures: std::path::PathBuf,
    clock: smoke_clock::Frames,
    phase_frames: u32,
    placed: bool,
    begun: Option<f32>,
    taken: usize,
    ended: bool,
}

impl TrainerLook {
    pub fn new(ask: Option<Ask>, pictures: std::path::PathBuf) -> Self {
        Self { ask, pictures, clock: default(), phase_frames: 0, placed: false, begun: None, taken: 0, ended: false }
    }
}

fn twins(party: &mut Vec<firered_native_prototype::core::Pokemon>, to: usize) {
    while party.len() < to && !party.is_empty() {
        party.push(party[0].clone());
    }
}

pub(super) fn drive(
    mut c: Commands,
    mut run: ResMut<TrainerLook>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    time: Res<Time<Virtual>>,
    asked: Query<(), With<crate::flat_check::PendingShot>>,
    mut exit: MessageWriter<AppExit>,
    loading: smoke_clock::Loading,
) {
    let run = &mut *run;
    let Some(ask) = run.ask.clone() else { return };
    // A still being taken holds the script, and so does anything still loading.
    if !asked.is_empty() || !run.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    if run.ended {
        exit.write(AppExit::Success);
        return;
    }
    run.phase_frames += 1;
    if run.clock.counted > LIMIT {
        eprintln!("[trainer-look] gave up: {} stills taken", run.taken);
        exit.write(AppExit::error());
        return;
    }
    if session.state.party.is_empty() {
        if run.clock.counted > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    if !run.placed {
        s.place(&ask.map, Cell(ask.cell.0, ask.cell.1), None);
        // (a cell of water: he surfs there, as the battle's ground asks)
        if firered_native_prototype::surfable_behavior(s.world.map(&ask.map).behavior(Cell(ask.cell.0, ask.cell.1))) {
            s.game.surf = Some(firered_native_prototype::surf::Surfer { species: 9, slot: 0, pid: 0 });
        }
        run.placed = true;
        run.phase_frames = 0;
        return;
    }
    let Some(begun) = run.begun else {
        // (the place's people stand a little after the player does)
        if run.phase_frames < 30 {
            return;
        }
        let shown = field.actors.actors.iter().filter(|a| a.present && a.visible && !firered_native_prototype::actors::Data::is_inanimate(&a.object.graphics));
        let person = ask.person.unwrap_or_else(|| nearest(shown.map(|a| (a.object.local_id, a.at.0, a.at.1)), ask.cell));
        for st in ask.statuses.iter().filter(|st| st.side == 0) {
            twins(&mut session.state.party, st.slot + 1);
            if let Some(m) = session.state.party.get_mut(st.slot) {
                m.status = st.bits;
            }
        }
        if let Err(e) = field_screen::begin_trainer_battle_from_person_for_smoke(ask.trainer, person, false, &mut field, &mut s, &mut session, &mut battle) {
            eprintln!("[trainer-look] the battle did not start: {e}");
            exit.write(AppExit::error());
            return;
        }
        for st in ask.statuses.iter().filter(|st| st.side == 1) {
            if !field_screen::set_foe_status_for_smoke(st.slot, st.bits, &mut field, &mut battle) {
                eprintln!("[trainer-look] the foe has no member {}", st.slot + 1);
            }
        }
        eprintln!("[trainer-look] trainer {} at {}:{}:{}, person {person}", ask.trainer, ask.map, ask.cell.0, ask.cell.1);
        run.begun = Some(time.elapsed_secs());
        run.phase_frames = 0;
        return;
    };
    let since = time.elapsed_secs() - begun;
    let still = |run: &mut TrainerLook, c: &mut Commands| {
        run.taken += 1;
        crate::flat_check::shoot(c, run.pictures.join(format!("looks-trainer-{:04}.png", run.taken)));
    };
    if let Some(every) = ask.every {
        let arrived = director.choosing();
        if arrived || (run.phase_frames - 1) % every == 0 {
            still(run, &mut c);
        }
        run.ended = arrived;
    } else {
        // (the opening waits for nothing, but a line of the battle's does: the button is pressed as a player would)
        if director.waiting_for_button() && run.phase_frames % 30 == 0 {
            keys.press(KeyCode::KeyZ);
        }
        if ask.times.get(run.taken).is_some_and(|t| since >= *t) {
            still(run, &mut c);
        }
        run.ended = run.taken >= ask.times.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: &str) -> Vec<String> {
        a.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn the_arguments_name_the_trainer_the_place_and_the_stills() {
        assert_eq!(asked(&line("game --grass-smoke")), Ok(None));
        let ask = asked(&line("game --trainer-look 415 --trainer-look-at cerulean_gym:14:6 --trainer-look-times 4.5,9 --trainer-look-status own2:poison,foe1:sleep"))
            .unwrap()
            .unwrap();
        assert_eq!((ask.trainer, ask.map.as_str(), ask.cell, ask.person, ask.times.clone(), ask.every), (415, "cerulean_gym", (14, 6), None, vec![4.5, 9.], None));
        assert_eq!(ask.statuses, [Status { side: 0, slot: 1, bits: 8 }, Status { side: 1, slot: 0, bits: 3 }]);
        let ask = asked(&line("game --trainer-look 102 --trainer-look-at route3:15:3 --trainer-look-every 10 --trainer-look-person 4")).unwrap().unwrap();
        assert_eq!((ask.every, ask.person), (Some(10), Some(4)));
    }

    #[test]
    fn a_wrong_argument_is_named() {
        for wrong in [
            "--trainer-look MISTY --trainer-look-at a:1:2 --trainer-look-times 1",
            "--trainer-look 1 --trainer-look-times 1",
            "--trainer-look 1 --trainer-look-at a:1 --trainer-look-times 1",
            "--trainer-look 1 --trainer-look-at a:1:2",
            "--trainer-look 1 --trainer-look-at a:1:2 --trainer-look-times 1 --trainer-look-every 2",
            "--trainer-look 1 --trainer-look-at a:1:2 --trainer-look-times 1 --trainer-look-status own0:poison",
            "--trainer-look 1 --trainer-look-at a:1:2 --trainer-look-times 1 --trainer-look-status foe1:tired",
        ] {
            assert!(asked(&line(wrong)).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_foe_is_the_nearest_shown_person_within_six_cells() {
        assert_eq!(nearest([(3, 9, 9), (7, 2, 1), (9, 2, 5)].into_iter(), (2, 2)), 7);
        assert_eq!(nearest([(3, 9, 9)].into_iter(), (2, 2)), 0);
    }
}
