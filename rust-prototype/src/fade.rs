//! Going through a door or a stair is seen (BL-2859 V-6, V-12, step W2): the screen goes dark at the
//! moment the player arrives, stays dark while the new place is built (the scenery hitch of BL-2940 is
//! paid here, unseen), then lifts over a quarter of a second. It lifts as soon as two frames have drawn
//! at a normal pace, or after 0.6 s at most. The player can move at once; the fade only draws.
use bevy::prelude::*;

/// The longest the screen stays dark waiting for the new place (s).
pub const HOLD_MAX: f32 = 0.6;
/// How long the lift takes (s), at game speed 1x.
pub const LIFT: f32 = 0.25;
/// The longest the screen stays dark for the arriving people's models and the arriving map's Let's Go scenes (s, from the arrival). The code cannot tell a disk's speed:
/// what it knows is that the place itself is held 0.6 s at most, that a model of a person is one small file, and that a model that
/// cannot load is marked failed (`models::watch_loads`) so nothing waits for it. Two seconds covers a cold disk, and a slow
/// one never traps the player: the lift starts, and the person appears when ready (no block stands in for it).
pub const MODELS_HOLD_MAX: f32 = 2.0;
/// Outdoors, the people this near the player (cells) are in the picture and held for; indoors every person is.
const VIEW_CELLS: f32 = 14.;
/// A frame slower than this is still the new place being built.
const SLOW_FRAME: f32 = 0.025;
/// Frames drawn at a normal pace before the lift starts.
const CALM_FRAMES: u32 = 2;

#[derive(Resource, Default)]
pub(super) struct Fade {
    root: Option<Entity>,
    /// Seconds since the arrival, and since the lift began.
    dark: f32,
    lift: Option<f32>,
    calm: u32,
    /// The way through comes from a screen a script held white: the new place lifts from white.
    white: bool,
    /// Ways through seen so far (for the smokes).
    pub count: u32,
    /// The darkness was started this frame and has not been drawn yet: the new place is not built before it has been (`drawn`).
    pub fresh: bool,
}

impl Fade {
    /// No fade is on the screen (its darkness was removed).
    pub fn lifted(&self) -> bool {
        self.root.is_none()
    }
    /// The darkness now, 0 to 1 (0 when no fade is running).
    pub fn alpha(&self) -> f32 {
        match (self.root, self.lift) {
            (None, _) => 0.,
            (Some(_), None) => 1.,
            (Some(_), Some(t)) => (1. - t / LIFT).clamp(0., 1.),
        }
    }
}

/// The darkness over everything: started by a way through (`Simulation::went_through`), held while the
/// new place is built, lifted, removed.
pub(super) fn update(mut c: Commands, mut fade: ResMut<Fade>, mut s: ResMut<super::Simulation>, mut field: ResMut<super::field_screen::Field>, time: Res<Time<Real>>, p: Res<super::Preferences>, mut fills: Query<&mut BackgroundColor>, people: Query<(&super::models::Character, &Transform)>, (residency, server, hand, uploads): (Res<super::models::SceneResidency>, Res<AssetServer>, Res<super::models::MeshHandover>, Res<super::gpu_uploads::GpuUploads>)) {
    let dt = time.delta_secs();
    if std::mem::take(&mut s.went_through) {
        fade.count += 1;
        fade.dark = 0.;
        fade.lift = None;
        fade.calm = 0;
        fade.white = field.fade.take_white();
        fade.fresh = true;
        if fade.root.is_none() {
            let root = c
                .spawn((
                    Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
                    BackgroundColor(if fade.white { Color::WHITE } else { Color::BLACK }),
                    // Over the scene and the field's HUD, under the menus and the text box's question.
                    GlobalZIndex(super::ui_tokens::MENU_Z - 1),
                ))
                .id();
            fade.root = Some(root);
        }
        return;
    }
    let Some(root) = fade.root else { return };
    match fade.lift {
        None => {
            fade.dark += dt;
            fade.calm = if dt < SLOW_FRAME { fade.calm + 1 } else { 0 };
            // The arriving map's Let's Go scenes count like a person's model: waited for, no longer than the same hold.
            let scenes = if p.letsgo_scenery && !s.world.map(&s.game.map).indoor { residency.pending(&s.game.map, &|h| server.is_loaded_with_dependencies(h)) } else { 0 };
            // ... and so do their meshes, handed to the render world all at once in the dark (`models::hand_over_meshes`), until they are on
            // the GPU: a map file that landed as the darkness lifted made a 514 ms frame in the light (hms-stutter4, Route 2's door, 12-09).
            let meshes = usize::from(p.letsgo_scenery && hand.on_the_way(&uploads));
            let waiting = people_waiting(&people, &s, VIEW_CELLS) + scenes + meshes;
            if lifts(fade.calm, fade.dark, waiting) {
                fade.lift = Some(0.);
            }
        }
        Some(t) => {
            // Faster at a higher game speed, as everything else is.
            let t = t + dt * f32::from(p.game_speed.max(1));
            fade.lift = Some(t);
            if t >= LIFT {
                c.entity(root).despawn();
                fade.root = None;
                fade.lift = None;
                return;
            }
        }
    }
    let a = fade.alpha();
    if let Ok(mut fill) = fills.get_mut(root) {
        fill.0 = (if fade.white { Color::WHITE } else { Color::BLACK }).with_alpha(a);
    }
}

/// The end of the frame that started the darkness: it has been drawn, the new place may be built in the next frame.
pub(super) fn drawn(mut fade: ResMut<Fade>) {
    fade.fresh = false;
}

/// The people of the arriving map in the picture whose models are still loading: indoors all of them, outdoors those within
/// `view` cells of the player.
fn people_waiting(people: &Query<(&super::models::Character, &Transform)>, s: &super::Simulation, view: f32) -> usize {
    let indoors = s.world.map(&s.game.map).indoor;
    people
        .iter()
        .filter(|(c, t)| c.person_pending() && (indoors || t.translation.xz().distance(s.displayed.xz()) <= view))
        .count()
}
/// When the dark lifts: the place has drawn two frames at a normal pace, or it was held its longest; and the people in the
/// picture are loaded (`waiting` 0), or the people's own longest hold has passed.
pub(super) fn lifts(calm: u32, dark: f32, waiting: usize) -> bool {
    (calm >= CALM_FRAMES || dark >= HOLD_MAX) && (waiting == 0 || dark >= MODELS_HOLD_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_is_dark_then_lifts_within_its_times() {
        let mut f = Fade { root: Some(Entity::PLACEHOLDER), ..default() };
        assert_eq!(f.alpha(), 1., "dark while the new place is built");
        f.lift = Some(LIFT / 2.);
        assert!((f.alpha() - 0.5).abs() < 1e-6);
        f.lift = Some(LIFT * 2.);
        assert_eq!(f.alpha(), 0.);
        assert!(HOLD_MAX + LIFT <= 0.85, "never a wait: dark at most 0.6 s, then a quarter-second lift");
    }
}
