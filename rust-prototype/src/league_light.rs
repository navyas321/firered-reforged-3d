//! The Pokemon League's room lighting, drawn (0.21.0, field_specials.c DoPokemonLeagueLightingEffect): FireRed cycles a palette of the room's
//! light panels; the 3D game has no palette, so the scene's own lights follow the same timeline (league.rs `Lighting`): the sun and the
//! ambient light are dimmed and tinted by `Lighting::light` while the room's effect runs, and given back as they were when it ends.
use super::field_screen::Field;
use super::presentation::SceneSun;
use bevy::prelude::*;

/// The scene's lights as presentation.rs makes them (its `AmbientLight` and `SceneSun`).
const AMBIENT: f32 = 350.;
const SUN: f32 = 3400.;

pub(super) fn apply(field: Res<Field>, mut ambient: ResMut<AmbientLight>, mut suns: Query<&mut DirectionalLight, With<SceneSun>>, mut applied: Local<bool>) {
    match field.league_light.as_ref() {
        Some(light) => {
            let tint = light.light();
            ambient.color = Color::srgb(tint.rgb[0], tint.rgb[1], tint.rgb[2]);
            ambient.brightness = AMBIENT * tint.dim;
            for mut sun in &mut suns {
                sun.illuminance = SUN * tint.dim;
            }
            *applied = true;
        }
        None if *applied => {
            ambient.color = Color::WHITE;
            ambient.brightness = AMBIENT;
            for mut sun in &mut suns {
                sun.illuminance = SUN;
            }
            *applied = false;
        }
        None => {}
    }
}
