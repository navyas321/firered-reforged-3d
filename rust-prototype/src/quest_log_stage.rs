//! The game-side pieces of the recap's stage (slice 6d, part 2) that need no screen: the story of the real game as a `Store` (FireRed's numbered flags and vars in
//! `Events`, and the named flags of `Game`), the way the real story is kept aside while a scene's own is in force and put back for the final scene (QL_CopySaveState
//! and the real save loaded again), and the recorded movement ids turned into the keys the field takes. The bin's `Stage` is thin glue over these.
use crate::core::Events;
use crate::quest_log_snapshot::{Snapshot, Store};
use crate::quest_log_tap::Dir;
use std::collections::HashSet;

/// The flags (1 to 0x8FF) and vars (0x4000 to 0x40FF) of a game, as the snapshot reads them.
pub struct Story<'a> {
    pub events: &'a mut Events,
    pub named: &'a mut HashSet<String>,
}

const FLAGS: u16 = 0x900;
const VARS: u16 = 0x4000;
const VAR_COUNT: u16 = 256;

impl Store for Story<'_> {
    fn flags_on(&self) -> Vec<u16> {
        (1..FLAGS).filter(|&id| self.events.flag_get(id)).collect()
    }
    fn vars_set(&self) -> Vec<(u16, u16)> {
        (VARS..VARS + VAR_COUNT).filter_map(|id| self.events.var_get(id).ok().map(|v| (id, v))).filter(|&(_, v)| v != 0).collect()
    }
    fn set_flag(&mut self, id: u16, on: bool) {
        if on {
            self.events.flag_set(id);
        } else {
            self.events.flag_clear(id);
        }
    }
    fn set_var(&mut self, id: u16, value: u16) {
        let _ = self.events.var_set(id, value);
    }
    fn named_on(&self) -> Vec<String> {
        self.named.iter().cloned().collect()
    }
    fn set_named(&mut self, name: &str, on: bool) {
        if on {
            self.named.insert(name.to_string());
        } else {
            self.named.remove(name);
        }
    }
}

/// The real game's story, kept aside while the scenes play.
#[derive(Clone, Debug, Default)]
pub struct Rig {
    real: Option<Snapshot>,
}

impl Rig {
    /// A scene begins: the story as that scene saw it is put in force (the real one is kept aside first, once). A scene with no snapshot (one recorded before they
    /// were kept) changes nothing.
    pub fn enter_scene(&mut self, story: &mut dyn Store, scene: &Snapshot) {
        if scene.is_empty() {
            return;
        }
        if self.real.is_none() {
            self.real = Some(Snapshot::take(story));
        }
        scene.restore(story);
    }

    /// The final scene: the real story is back exactly.
    pub fn back(&mut self, story: &mut dyn Store) {
        if let Some(real) = self.real.take() {
            real.restore(story);
        }
    }

    /// Whether the story is a scene's own now.
    pub fn is_away(&self) -> bool {
        self.real.is_some()
    }
}

/// What a recorded movement id makes the field do: face a way, or take a step in a way at a pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Face(Dir),
    Walk(Dir),
    Run(Dir),
    Bike(Dir),
}

/// The inverse of `Step::movement`: 0 to 3 face down, up, left, right; 0x10 to 0x13 walk; 0x35 to 0x38 bike (WALK_FASTER); 0x3D to 0x40 run. None for any other id.
pub fn move_of(id: u8) -> Option<Move> {
    let dir = |o: u8| match o {
        0 => Dir::South,
        1 => Dir::North,
        2 => Dir::West,
        _ => Dir::East,
    };
    match id {
        0..=3 => Some(Move::Face(dir(id))),
        0x10..=0x13 => Some(Move::Walk(dir(id - 0x10))),
        0x35..=0x38 => Some(Move::Bike(dir(id - 0x35))),
        0x3D..=0x40 => Some(Move::Run(dir(id - 0x3D))),
        _ => None,
    }
}

/// The cell offset of a way (the game's own: south is +1 in z).
pub fn offset(d: Dir) -> (i32, i32) {
    match d {
        Dir::South => (0, 1),
        Dir::North => (0, -1),
        Dir::West => (-1, 0),
        Dir::East => (1, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log_hook::dir_of;
    use crate::quest_log_tap::Step;

    #[test]
    fn every_movement_the_tap_records_turns_back_into_the_same_step() {
        for d in [Dir::South, Dir::North, Dir::West, Dir::East] {
            assert_eq!(move_of(Step::Turn(d).movement()), Some(Move::Face(d)));
            assert_eq!(move_of(Step::Walk(d).movement()), Some(Move::Walk(d)));
            assert_eq!(move_of(Step::Run(d).movement()), Some(Move::Run(d)));
            assert_eq!(move_of(Step::Bike(d).movement()), Some(Move::Bike(d)));
            let (dx, dz) = offset(d);
            assert_eq!(dir_of(dx, dz), Some(d), "the offset is the one the hook reads");
        }
        assert_eq!(move_of(0x20), None);
        assert_eq!(move_of(0xFF), None);
    }

    fn story_with(events: &mut Events, named: &mut HashSet<String>) -> Vec<u16> {
        events.flag_set(0x264);
        events.flag_set(0x820);
        let _ = events.var_set(0x4010, 3);
        named.insert("met_oak".to_string());
        Story { events, named }.flags_on()
    }

    #[test]
    fn the_story_of_the_game_is_read_and_written_through_events_and_named_flags() {
        let (mut events, mut named) = (Events::default(), HashSet::new());
        assert_eq!(story_with(&mut events, &mut named), [0x264, 0x820]);
        let story = Story { events: &mut events, named: &mut named };
        assert_eq!(story.vars_set(), [(0x4010, 3)]);
        assert_eq!(story.named_on(), ["met_oak"]);
        let snap = Snapshot::take(&story);
        assert_eq!((snap.flags.len(), snap.vars.len(), snap.named.len()), (2, 1, 1));
    }

    #[test]
    fn a_scenes_story_is_in_force_until_the_final_scene_puts_the_real_one_back() {
        let (mut events, mut named) = (Events::default(), HashSet::new());
        story_with(&mut events, &mut named);
        let scene = {
            let (mut e, mut n) = (Events::default(), HashSet::new());
            e.flag_set(0x264);
            n.insert("rival_named".to_string());
            Snapshot::take(&Story { events: &mut e, named: &mut n })
        };
        let mut rig = Rig::default();
        let mut story = Story { events: &mut events, named: &mut named };
        rig.enter_scene(&mut story, &scene);
        assert!(rig.is_away());
        assert_eq!((story.flags_on(), story.vars_set(), story.named_on()), (vec![0x264], vec![], vec!["rival_named".to_string()]));
        rig.enter_scene(&mut story, &scene);
        rig.back(&mut story);
        assert!(!rig.is_away());
        assert_eq!((story.flags_on(), story.vars_set(), story.named_on()), (vec![0x264, 0x820], vec![(0x4010, 3)], vec!["met_oak".to_string()]));
    }

    #[test]
    fn a_scene_with_no_snapshot_leaves_the_story_alone() {
        let (mut events, mut named) = (Events::default(), HashSet::new());
        story_with(&mut events, &mut named);
        let mut story = Story { events: &mut events, named: &mut named };
        let mut rig = Rig::default();
        rig.enter_scene(&mut story, &Snapshot::default());
        assert!(!rig.is_away());
        assert_eq!(story.flags_on(), [0x264, 0x820]);
    }
}
