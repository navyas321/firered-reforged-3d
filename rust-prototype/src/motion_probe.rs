//! `--motion-probe <csv>` (BL-2867): walk forward for a few seconds with the window hidden and no
//! sound, and record, for every rendered frame, the frame time, where the player is drawn and where
//! the camera is. It shows whether movement is drawn smoothly at the display's rate or only changes
//! on the 59.7 Hz game ticks (a step every few frames on a 120-240 Hz screen, seen as doubled edges).
//! Add `--grid` to probe grid movement instead of free movement, `--fps 60` to simulate a steady
//! 60 Hz screen, and `--no-blend` to draw the last tick as the game did before BL-2867.

use super::{SceneCamera, Simulation};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(super) struct MotionProbe {
    pub path: Option<String>,
    frame: u32,
    rows: Vec<String>,
    /// Simulated screen rate for the probe run (`--fps`).
    fps: Option<f64>,
}

impl MotionProbe {
    pub fn new(path: Option<String>, fps: Option<f64>) -> Self {
        Self { path, fps, ..default() }
    }
}

/// `--fps N`: every frame advances the game clock by exactly 1/N s, as on a steady N Hz screen
/// (independent of how fast the hidden window really renders).
pub(super) fn fixed_frame_time(probe: Res<MotionProbe>, mut commands: Commands) {
    if let Some(fps) = probe.fps.filter(|f| *f > 0.) {
        commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / fps),
        ));
    }
}

/// Frames while forward is held; recording stops a little after.
const WALK: std::ops::Range<u32> = 60..360;
const END: u32 = 380;

/// Holds W (forward) during the walk, as a player would.
pub(super) fn hold_keys(probe: Res<MotionProbe>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if probe.path.is_none() {
        return;
    }
    if WALK.contains(&probe.frame) {
        keys.press(KeyCode::KeyW);
    } else if probe.frame == WALK.end {
        keys.release(KeyCode::KeyW);
    }
}

/// One CSV row per rendered frame; writes the file and exits at the end.
pub(super) fn record(
    mut probe: ResMut<MotionProbe>,
    s: Res<Simulation>,
    time: Res<Time>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = probe.path.clone() else { return };
    probe.frame += 1;
    let c = camera.iter().next().map(|t| t.translation).unwrap_or_default();
    let d = s.displayed;
    let row = format!(
        "{},{:.7},{:.5},{:.5},{:.5},{:.5},{}",
        probe.frame,
        time.delta_secs_f64(),
        d.x,
        d.z,
        c.x,
        c.z,
        u8::from(WALK.contains(&probe.frame))
    );
    probe.rows.push(row);
    if probe.frame >= END {
        let out = format!("frame,dt,player_x,player_z,camera_x,camera_z,walking\n{}\n", probe.rows.join("\n"));
        if let Err(e) = std::fs::write(&path, out) {
            eprintln!("motion probe: could not write {path}: {e}");
        }
        exit.write(AppExit::Success);
    }
}
