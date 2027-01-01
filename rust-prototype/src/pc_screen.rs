//! The PC's screen drawn on and off (B-17): FireRed swaps the PC's metatile for its lit and dark pictures (field_specials.c
//! AnimatePcTurnOn flickers it on over 35 frames, AnimatePcTurnOff puts it off). The game draws a lit panel on the side of the
//! PC the player stands on, with a soft light, while the field's `pc` screen (pc_menu.rs) says it is lit. The cell is the
//! one FireRed changes (PcTurnOnUpdateMetatileId), so any room's PC gets the same.
use super::{field_screen::Field, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

/// How high the panel sits and how large it is (a PC's screen, in cells).
const HEIGHT: f32 = 0.8;
const SIZE: Vec2 = Vec2::new(0.55, 0.4);
const GLOW: [f32; 3] = [0.55, 0.9, 1.0];

#[derive(Component)]
pub(super) struct PcPart;

#[derive(Resource, Default)]
pub(super) struct PcDraw {
    panel: Option<(Entity, Entity, Handle<StandardMaterial>)>,
}

pub(super) fn update(
    mut c: Commands,
    mut draw: ResMut<PcDraw>,
    field: Res<Field>,
    s: Res<Simulation>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut placed: Query<(&mut Transform, &mut Visibility), With<PcPart>>,
    mut lights: Query<&mut PointLight, With<PcPart>>,
) {
    let Some((cell, player)) = field.pc.cell else {
        if let Some((panel, light, _)) = &draw.panel {
            if let Ok((_, mut v)) = placed.get_mut(*panel) {
                *v = Visibility::Hidden;
            }
            if let Ok(mut l) = lights.get_mut(*light) {
                l.intensity = 0.;
            }
        }
        return;
    };
    let _ = &s;
    if draw.panel.is_none() {
        let material = materials.add(StandardMaterial { base_color: Color::srgba(GLOW[0], GLOW[1], GLOW[2], 0.9), unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, ..default() });
        let panel = c
            .spawn((Mesh3d(meshes.add(Cuboid::new(1., 1., 1.))), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden, PcPart, NotShadowCaster, NotShadowReceiver))
            .id();
        let light = c.spawn((PointLight { color: Color::srgb(GLOW[0], GLOW[1], GLOW[2]), intensity: 0., range: 3., shadows_enabled: false, ..default() }, Transform::default(), PcPart)).id();
        draw.panel = Some((panel, light, material));
    }
    let Some((panel, light, _)) = &draw.panel else { return };
    // The panel stands on the side of the PC the player is on (his direction from it, as a cell step) and faces him.
    let (dx, dz) = ((player.0 - cell.0).signum() as f32, (player.1 - cell.1).signum() as f32);
    let toward = Vec3::new(dx, 0., dz);
    let at = Vec3::new(cell.0 as f32, HEIGHT, cell.1 as f32) + toward * 0.46;
    let lit = field.pc.lit();
    if let Ok((mut t, mut v)) = placed.get_mut(*panel) {
        t.translation = at;
        t.scale = if dx != 0. && dz == 0. { Vec3::new(0.02, SIZE.y, SIZE.x) } else { Vec3::new(SIZE.x, SIZE.y, 0.02) };
        *v = if lit { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut t, _)) = placed.get_mut(*light) {
        t.translation = at + toward * 0.3;
    }
    if let Ok(mut l) = lights.get_mut(*light) {
        l.intensity = if lit { 60_000. } else { 0. };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PC's light stood left of and below Pewter's monitor, by FireRed's cell (card pc-light-square). It is the monitor's
    /// own screen: the model's screen picture first, else its screen's light, the nearest of the best kind within two cells.
    #[test]
    fn the_pcs_light_is_on_the_models_own_screen() {
        let names = ["pc02_r025r01", "bm_pc02_01", "screen01_t009r01", "pc01_r025r01", "bm_pc01_01", "bm_desk02_01"];
        assert_eq!(names.map(screen_rank), [Some(0), Some(0), Some(1), None, None, None]);
        let at = |x: f32, z: f32| Vec3::new(x, 1.05, z);
        let cell = Vec2::new(12., 4.);
        // Pewter's: the screen at 12.37 by the model, its small light beside it, another desk far off.
        let found = screen_for(cell, [(1, at(12.4, 3.89), "light"), (0, at(12.37, 3.89), "screen"), (0, at(18., 4.), "far")].into_iter());
        assert_eq!(found, Some("screen"));
        assert_eq!(screen_for(cell, [(1, at(12.4, 3.89), "light")].into_iter()), Some("light"));
        assert_eq!(screen_for(cell, [(0, at(15., 4.), "far")].into_iter()), None, "no screen piece, no light");
    }
}
