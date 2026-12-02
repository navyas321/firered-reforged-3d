//! Going through a door or a stair is seen (BL-2859 V-6, V-12, step W2): the screen goes dark at the
//! moment the player arrives, stays dark while the new place is built (the scenery hitch of BL-2940 is
//! paid here, unseen), then lifts over a quarter of a second. It lifts as soon as two frames have drawn
//! at a normal pace, or after 0.6 s at most. The player can move at once; the fade only draws.
use bevy::prelude::*;

/// The longest the screen stays dark waiting for the new place (s).
pub const HOLD_MAX: f32 = 0.6;
/// How long the lift takes (s), at game speed 1x.
pub const LIFT: f32 = 0.25;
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
}

impl Fade {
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
pub(super) fn update(mut c: Commands, mut fade: ResMut<Fade>, mut s: ResMut<super::Simulation>, mut field: ResMut<super::field_screen::Field>, time: Res<Time<Real>>, p: Res<super::Preferences>, mut fills: Query<&mut BackgroundColor>) {
    let dt = time.delta_secs();
    if std::mem::take(&mut s.went_through) {
        fade.count += 1;
        fade.dark = 0.;
        fade.lift = None;
        fade.calm = 0;
        fade.white = field.fade.take_white();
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
            if fade.calm >= CALM_FRAMES || fade.dark >= HOLD_MAX {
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
