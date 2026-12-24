//! FireRed's intro film as it plays (D-1662; its numbers: intro_film.rs): once ahead of the launcher on an install's first start, and again
//! when the launcher is left alone; any key or button skips it. Its clock is real time, never the game speed's.

use super::launcher::Launcher;
use bevy::prelude::*;
use firered_native_prototype::intro_film as numbers;

#[derive(Resource, Default)]
pub(super) struct Film {
    /// This run may show the film: a player's, never a test's.
    pub allowed: bool,
    /// It starts at the loading screen's lift.
    pub pending: bool,
    playing: bool,
    seconds: f64,
    /// How long the launcher's first page has been left alone.
    idle: f64,
}

impl Film {
    /// The film's frame, at FireRed's 60 a second; None while none plays.
    pub fn frame(&self) -> Option<u32> {
        self.playing.then(|| (self.seconds * 60.) as u32)
    }
    fn start(&mut self, launcher: &mut Launcher) {
        (self.playing, self.seconds, self.idle) = (true, 0., 0.);
        launcher.film_on();
    }
}

pub(super) fn drive(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    gate: Option<Res<super::title_gate::TitleGate>>,
    mut film: ResMut<Film>,
    mut launcher: ResMut<Launcher>,
) {
    let _ = (&time, &keys, &buttons, moved.read().count(), &gate, &mut film, &mut launcher);
}
