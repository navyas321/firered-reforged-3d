//! `--scene <list>#<id>,<id>,...` or `<list>#@<file of ids>`: story scenes played one after another in one game start. A scene is PLAYED
//! when a script of it has run, ended, and the screen has stayed still; its picture is written (`<id>.png`) and a line logged, and PAGE
//! DOWN builds the next (also at any time, to leave a scene). One in which nothing moves for `QUIET` frames (or past `CAP`) is named with the command it
//! stands at, pictured and left by itself. Both go to `scenes-played` beside the list.

/// The frames in which nothing of a scene moves before it is stuck: a minute at 60 a second. FireRed's longest wait of a script (a delay,
/// a long walk) is some seconds; the rest of the minute is for who presses the keys.
pub(super) const QUIET: u32 = 3_600;
/// The frames a scene has at the most, a battle and all.
pub(super) const CAP: u32 = 36_000;
/// The frames with no script, battle or line before a scene that ran is over.
const STILL: u32 = 90;
/// The frames between a scene's picture and the next one's building: the picture is of the scene left.
const LEAVE: u32 = 10;

use super::{Preferences, Simulation, battle_screen, field_screen, persistence, state_maker, welcome_screen};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

/// What one frame of the game shows the chain.
#[derive(Clone, Copy, Default)]
pub(super) struct Frame<'a> {
    /// The place is taken in: a script that runs before is its way in, not the scene.
    pub ready: bool,
    /// A script, a battle or a trainer's sighting is under way.
    pub script: bool,
    /// Something is still on screen (a line, a held player).
    pub busy: bool,
    /// PAGE DOWN.
    pub next: bool,
    /// The script and command the game stands at.
    pub at: &'a str,
    /// Where the player stands: the map, the cell and the way he faces.
    pub stands: &'a str,
    /// A battle is under way.
    pub battle: bool,
    /// A mark of what moves in the scene (the command, the line up, where the player and its people stand): the same while nothing does.
    pub mark: u64,
}

/// What the chain asks of the game this frame.
#[derive(Default, PartialEq, Debug)]
pub(super) struct Asked {
    /// A line for the log; the picture `<id>.png` is taken with it.
    pub ended: Option<(String, String)>,
    /// The scene to build now.
    pub build: Option<String>,
}

#[derive(Default)]
pub(super) struct Chain {
    ids: Vec<String>,
    at: usize,
    limit: u32,
    frames: u32,
    quiet: u32,
    mark: u64,
    still: u32,
    started: bool,
    /// The scene is over and waits for PAGE DOWN.
    over: bool,
    /// Frames until the next scene is built.
    leaving: u32,
    played: usize,
    stuck: usize,
}

/// The list file and the scene ids of `--scene`'s value.
pub(super) fn spec(value: &str) -> Result<(String, Vec<String>), String> {
    let (file, ids) = value.rsplit_once('#').ok_or("the form is --scene <list file>#<scene id>[,<id>...]")?;
    let ids = match ids.strip_prefix('@') {
        Some(list) => std::fs::read_to_string(list).map_err(|e| format!("the id list {list} could not be read: {e}"))?,
        None => ids.to_owned(),
    };
    let ids: Vec<String> = ids.split(|c: char| c == ',' || c.is_whitespace()).filter(|i| !i.is_empty()).map(str::to_owned).collect();
    if ids.is_empty() {
        return Err(format!("{value} names no scene"));
    }
    Ok((file.to_owned(), ids))
}

impl Chain {
    pub fn new(ids: Vec<String>, limit: u32) -> Self {
        Self { ids, limit, ..Default::default() }
    }

    /// How the list went.
    pub fn tally(&self) -> String {
        format!("{} scenes: {} played, {} stuck", self.ids.len(), self.played, self.stuck)
    }

    pub fn frame(&mut self, f: Frame) -> Asked {
        let mut asked = Asked::default();
        if self.leaving > 0 {
            self.leaving -= 1;
            if self.leaving == 0 {
                asked.build = self.ids.get(self.at).cloned();
            }
            return asked;
        }
        let Some(id) = self.ids.get(self.at).cloned() else { return asked };
        if self.over {
            if f.next {
                self.leave();
            }
            return asked;
        }
        self.frames += 1;
        self.quiet = if f.battle || f.mark != self.mark { 0 } else { self.quiet + 1 };
        self.mark = f.mark;
        self.started |= f.ready && f.script;
        self.still = if self.started && f.ready && !f.script && !f.busy { self.still + 1 } else { 0 };
        if self.still >= STILL {
            self.over = true;
            self.played += 1;
            asked.ended = Some((id.clone(), format!("{id}: played")));
        } else if f.next || self.quiet >= self.limit || self.frames >= CAP {
            let how = if f.next { "left" } else { "stuck" };
            let at = if f.at.is_empty() { "no script" } else { f.at };
            self.stuck += 1;
            let line = if self.started { format!("{id}: {how} at {at}") } else { format!("{id}: {how}, never started: waited for a script at {}", f.stands) };
            asked.ended = Some((id.clone(), line));
            self.leave();
        }
        asked
    }

    /// The scene could not be built: on to the next.
    fn refused(&mut self) {
        self.stuck += 1;
        self.leave();
    }

    fn leave(&mut self) {
        self.at += 1;
        (self.frames, self.quiet, self.still, self.started, self.over) = (0, 0, 0, false, false);
        if self.at < self.ids.len() {
            self.leaving = LEAVE;
        }
    }
}

/// The scenes of this game start, where `--scene` asked for some.
#[derive(Resource)]
pub(super) struct Running(pub Option<Scenes>);

pub(super) struct Scenes {
    chain: Chain,
    file: String,
    out: PathBuf,
    /// The scene built last begins with a step into its trigger line, not yet made.
    walks: bool,
    /// The scene built last begins with this wild battle, not yet started.
    wild: Option<state_maker::Wild>,
}

impl Scenes {
    /// The scenes `--scene`'s value names, and the first one's own spec (the game starts on it).
    pub fn new(value: &str) -> Result<(Self, String), String> {
        let (file, ids) = spec(value)?;
        let out = std::path::Path::new(&file).parent().unwrap_or(std::path::Path::new(".")).join("scenes-played");
        std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let first = format!("{file}#{}", ids[0]);
        let walks = state_maker::walks_into_line(&first);
        let wild = state_maker::wild_of(&first);
        Ok((Self { chain: Chain::new(ids, QUIET), file, out, walks, wild }, first))
    }

    fn log(&self, line: &str) {
        use std::io::Write;
        eprintln!("[scene] {line}");
        if let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open(self.out.join("scenes.log")) {
            let _ = writeln!(log, "{line}");
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut running: ResMut<Running>,
    keys: Res<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    mut p: ResMut<Preferences>,
    welcome: Res<welcome_screen::WelcomeScreen>,
    mut commands: Commands,
) {
    let Some(scenes) = running.0.as_mut() else { return };
    let at = field.standing_at();
    // What moves in the scene: its people are asked about only while its script holds them (a place's wanderers would never be still).
    let mark = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&at, format!("{:?}", s.game.dialogue), s.game.position.0, s.game.position.1).hash(&mut h);
        if field.active() {
            for a in &field.actors.actors {
                let id = a.object.local_id;
                field.actors.displayed(id).map(|(p, _)| (id, (p[0] * 4.) as i32, (p[1] * 4.) as i32)).hash(&mut h);
            }
        }
        h.finish()
    };
    // A trigger line's scene: its first step is made here, once the place is taken in and while nothing else runs.
    if scenes.walks && !field.entering() && !s.dirty && !field.active() && !s.game.script_locked && s.game.motion.is_none() {
        scenes.walks = false;
        let game = &s.game;
        let map = s.world.map(&game.map);
        match field.line_map(&game.map).map(|m| m.line_step(game.position, game.facing, game.elevation, &session.state, &|c| map.terrain_walkable(c))) {
            Some(Ok(Some((stand, way)))) => {
                let world = s.world.clone();
                s.game.elevation = world.map(&s.game.map).elevation(stand);
                (s.game.position, s.game.facing) = (stand, way);
                s.game.tick(&world, firered_native_prototype::Input { direction: Some(way), ..Default::default() });
            }
            _ => scenes.log(&format!("{}: no trigger line to step into", game.map)),
        }
    }
    // A wild battle by recipe: started here, once the place is taken in.
    if !field.entering() && !s.dirty && !field.active() && !s.game.script_locked && !battle.active {
        if let Some(wild) = scenes.wild.take() {
            if let Err(e) = field_screen::begin_wild_battle(&wild.species, wild.level, 0, &mut field, &mut s, &mut session, &mut battle) {
                scenes.log(&format!("the wild {} did not start: {e}", wild.species));
            }
        }
    }
    let stands = format!("{} ({}, {}) facing ({}, {})", s.game.map, s.game.position.0, s.game.position.1, s.game.facing.0, s.game.facing.1);
    let asked = scenes.chain.frame(Frame {
        ready: !field.entering() && !s.dirty,
        script: field.active() || field.sighting() || battle.active,
        busy: field.entering() || s.game.script_locked || s.game.dialogue.is_some(),
        next: keys.just_pressed(KeyCode::PageDown),
        at: &at,
        stands: &stands,
        battle: battle.active,
        mark,
    });
    if let Some((id, line)) = asked.ended {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(scenes.out.join(format!("{id}.png"))));
        scenes.log(&line);
        scenes.log(&scenes.chain.tally());
    }
    let Some(id) = asked.build else { return };
    let world = s.world.clone();
    let spec = format!("{}#{id}", scenes.file);
    match state_maker::scene(&spec, &mut s.game, &world, welcome.intro()) {
        Ok(made) => {
            scenes.walks = state_maker::walks_into_line(&spec);
            scenes.wild = state_maker::wild_of(&spec);
            *session = made;
            super::swap_in(&mut p, &mut s, &mut field, &mut battle, &mut session);
        }
        Err(e) => {
            scenes.log(&format!("{id}: refused: {e}"));
            scenes.chain.refused();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `frames` frames of the same picture; what was asked, in order.
    fn run(chain: &mut Chain, frames: u32, f: Frame) -> Vec<Asked> {
        (0..frames).map(|_| chain.frame(f)).filter(|a| *a != Asked::default()).collect()
    }
    fn ended(id: &str, line: &str) -> Asked {
        Asked { ended: Some((id.into(), line.into())), build: None }
    }
    fn build(id: &str) -> Asked {
        Asked { ended: None, build: Some(id.into()) }
    }

    /// A scene that never starts is told with the cell it stands at and what it waited for.
    #[test]
    fn a_scene_that_never_starts_is_stuck_with_its_cell() {
        let mut chain = Chain::new(vec!["lab-3".into()], 100);
        let idle = Frame { ready: true, stands: "lab (6, 9) facing north", ..Default::default() };
        assert_eq!(run(&mut chain, 200, idle), [ended("lab-3", "lab-3: stuck, never started: waited for a script at lab (6, 9) facing north")]);
    }

    /// Three made-up scenes in one game start: one plays and waits for PAGE DOWN, one never ends and is named and left by itself, one
    /// plays; a script of the way in is not the scene.
    #[test]
    fn three_scenes_play_in_one_start_and_the_stuck_one_is_named_and_left() {
        let mut chain = Chain::new(vec!["a".into(), "b".into(), "c".into()], 1000);
        let idle = Frame { ready: true, ..Default::default() };
        let script = Frame { ready: true, script: true, at: "Lab_Scene+0x12", ..Default::default() };
        let next = Frame { next: true, ..idle };
        assert_eq!(run(&mut chain, 50, Frame { ready: false, script: true, ..Default::default() }), []);
        assert_eq!(run(&mut chain, 200, idle), [], "nothing of the scene has run");
        assert_eq!(run(&mut chain, 100, script), []);
        assert_eq!(run(&mut chain, 100, Frame { busy: true, ..idle }), [], "a line is still up");
        assert_eq!(run(&mut chain, 200, idle), [ended("a", "a: played")]);
        assert_eq!(run(&mut chain, 1, next), []);
        assert_eq!(run(&mut chain, 20, idle), [build("b")]);
        assert_eq!(run(&mut chain, 1100, script), [ended("b", "b: stuck at Lab_Scene+0x12"), build("c")]);
        assert_eq!(run(&mut chain, 100, script), []);
        assert_eq!(run(&mut chain, 200, idle), [ended("c", "c: played")]);
        assert_eq!(run(&mut chain, 1, next), []);
        assert_eq!(run(&mut chain, 2000, idle), [], "no more scenes, and nothing is stuck");
        assert_eq!(chain.tally(), "3 scenes: 2 played, 1 stuck");
    }

    /// A scene is stuck when nothing of it has moved for the quiet frames, not for being long: one that goes on (another command, a line,
    /// a person walking) and a battle are waited for, to the cap.
    #[test]
    fn a_long_scene_that_goes_on_is_not_stuck_and_a_still_one_is() {
        let mut chain = Chain::new(vec!["a".into(), "b".into()], 100);
        let moving = |chain: &mut Chain, frames: u64| (0..frames).map(|n| chain.frame(Frame { ready: true, script: true, mark: n / 60, at: "S+0x1", ..Default::default() })).filter(|a| *a != Asked::default()).count();
        assert_eq!(moving(&mut chain, 3000), 0, "thirty quiet limits long, and going on");
        let fight = Frame { ready: true, script: true, battle: true, mark: 7, at: "S+0x9", ..Default::default() };
        assert_eq!(run(&mut chain, 3000, fight), [], "a battle is the player's own time");
        assert_eq!(run(&mut chain, 100, Frame { battle: false, ..fight }), [ended("a", "a: stuck at S+0x9")]);
        assert_eq!(run(&mut chain, 20, Frame { ready: true, ..Default::default() }), [build("b")]);
        let got = run(&mut chain, CAP, Frame { ready: true, script: true, battle: true, at: "S+0x9", ..Default::default() });
        assert_eq!(got, [ended("b", "b: stuck at S+0x9")], "a battle that never ends is left at the cap");
    }

    #[test]
    fn the_ids_are_a_comma_list_or_a_file_of_them() {
        assert_eq!(spec("x/y.json#a,b").unwrap(), ("x/y.json".into(), vec!["a".into(), "b".into()]));
        let list = std::env::temp_dir().join(format!("fr3d-scene-ids-{}.txt", std::process::id()));
        std::fs::write(&list, "a\nb, c\n").unwrap();
        let got = spec(&format!("y.json#@{}", list.display()));
        std::fs::remove_file(&list).unwrap();
        assert_eq!(got.unwrap().1, ["a", "b", "c"]);
        assert!(spec("y.json#").is_err() && spec("y.json").is_err());
    }
}
