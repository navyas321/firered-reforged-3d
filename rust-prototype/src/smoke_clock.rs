//! The frame count of a smoke that drives the game (D-946). A frame count is a real bound where it counts the game's own logic (the game
//! counts its own time in frames). It is a timeout where it runs while the smoke waits on wall-clock work (an asset load, a file read, a
//! shader build): frames pass at the PC's pace there, and on a loaded PC a load of 16 s used up a 600-frame bound (ci762-stills, 12-08).
//! So the count starts only when the view's files and people are over (`title_gate::snapshot`, the title cover's own done signal: loaded,
//! or failed, since nothing waits for a file that is not coming), and no frame in which something is still loading is counted. A true
//! hang is the runner's to end; the smoke writes "waiting for <what>" to its log when a wait starts, so the end names it.
use bevy::prelude::*;

/// Counts the frames in which nothing is loading.
#[derive(Default, Clone, Debug)]
pub(super) struct Frames {
    /// The frames that count: the ones with nothing loading.
    pub counted: u32,
    waiting: bool,
}

impl Frames {
    /// One frame, with `pending` files and people still loading (`what` names them for the log when a wait starts). True when the frame
    /// counts (the smoke goes on); false while it waits.
    pub fn counts(&mut self, pending: usize, what: &str) -> bool {
        if pending > 0 {
            if !self.waiting {
                self.waiting = true;
                eprintln!("[smoke] waiting for {pending} {what} to load");
            }
            return false;
        }
        self.waiting = false;
        self.counted += 1;
        true
    }
}

/// The view's files and people not over yet, as a system parameter: 0 where none of the loading machinery is there (a test's small app).
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Loading<'w, 's> {
    server: Option<Res<'w, AssetServer>>,
    residency: Option<Res<'w, super::models::SceneResidency>>,
    roots: Query<'w, 's, &'static SceneRoot>,
    people: Query<'w, 's, &'static super::models::Character>,
}

impl Loading<'_, '_> {
    pub fn pending(&self) -> usize {
        pending(self.server.as_deref(), self.residency.as_deref(), &self.roots, &self.people)
    }
}

/// The view's files and people not over yet: 0 where none of the loading machinery is there (a test's small app).
pub(super) fn pending(
    server: Option<&AssetServer>,
    residency: Option<&super::models::SceneResidency>,
    roots: &Query<&SceneRoot>,
    people: &Query<&super::models::Character>,
) -> usize {
    match (server, residency) {
        (Some(server), Some(residency)) => super::title_gate::snapshot(server, residency, roots, people).pending(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A load of any length does not use up the count: no frame of it counts, and the frames after it count from 1.
    #[test]
    fn a_load_of_any_length_does_not_use_up_the_count() {
        for load in [0u32, 1, 599, 600, 601, 30_000, 1_000_000] {
            let mut frames = Frames::default();
            for _ in 0..load {
                assert!(!frames.counts(3, "scene files and people"), "a frame with files still loading does not count");
            }
            assert_eq!(frames.counted, 0, "after a load of {load} frames nothing is counted");
            for n in 1..=600 {
                assert!(frames.counts(0, "scene files and people"));
                assert_eq!(frames.counted, n, "after a load of {load} frames the count starts at 1");
            }
        }
    }

    /// A load in the middle (a door's map) stops the count and it goes on from where it stood.
    #[test]
    fn a_load_in_the_middle_stops_the_count_and_it_goes_on() {
        let mut frames = Frames::default();
        for _ in 0..100 {
            frames.counts(0, "x");
        }
        for _ in 0..50_000 {
            frames.counts(2, "x");
        }
        assert_eq!(frames.counted, 100);
        frames.counts(0, "x");
        assert_eq!(frames.counted, 101);
    }

    /// A menu smoke's parameter (`Loading`) in an app that has no loading machinery (a test's small app) reads 0 loading, so every frame counts.
    #[test]
    fn the_loading_parameter_reads_nothing_loading_where_the_machinery_is_absent() {
        #[derive(Resource, Default)]
        struct Clock(Frames);
        let mut app = App::new();
        app.init_resource::<Clock>();
        app.add_systems(Update, |mut clock: ResMut<Clock>, loading: Loading| {
            clock.0.counts(loading.pending(), "scene files and people");
        });
        for n in 1..=5 {
            app.update();
            assert_eq!(app.world().resource::<Clock>().0.counted, n);
        }
    }
}
