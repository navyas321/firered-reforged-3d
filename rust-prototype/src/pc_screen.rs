//! The PC's screen drawn on and off (B-17): FireRed swaps the PC's metatile for its lit and dark pictures (field_specials.c
//! AnimatePcTurnOn flickers it on over 35 frames, AnimatePcTurnOff puts it off). The game lights the drawn monitor's own screen:
//! the mesh of the model that wears its screen picture, drawn again in a glow while the field's `pc` screen (pc_menu.rs) says it
//! is lit, so that it has the model's place, size, tilt and shape. The cell is the one FireRed changes
//! (PcTurnOnUpdateMetatileId); a PC whose model has no screen piece lights nothing.
use super::field_screen::Field;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::GltfMaterialName;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

const GLOW: [f32; 3] = [0.55, 0.9, 1.0];
/// How far from the PC's cell its screen may stand (the desk is wider than a cell).
const REACH: f32 = 2.;

/// How good a material's name is for a screen: the screen's own picture (`pc02_`), else the light the model lays on its screen.
fn screen_rank(material: &str) -> Option<u8> {
    let name = material.strip_prefix("bm_").unwrap_or(material);
    if name.starts_with("pc02_") {
        Some(0)
    } else if name.starts_with("screen01_") {
        Some(1)
    } else {
        None
    }
}

/// Of the screens `(rank, its middle, it)`, the nearest of the best rank within `REACH` cells of `cell`.
fn screen_for<T>(cell: Vec2, screens: impl Iterator<Item = (u8, Vec3, T)>) -> Option<T> {
    screens
        .map(|(rank, at, it)| (rank, Vec2::new(at.x, at.z).distance(cell), it))
        .filter(|s| s.1 <= REACH)
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|s| s.2)
}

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
    mut materials: ResMut<Assets<StandardMaterial>>,
    screens: Query<(&GltfMaterialName, &Mesh3d, &Aabb, &GlobalTransform), Without<PcPart>>,
    mut placed: Query<(&mut Transform, &mut Visibility, Option<&mut Mesh3d>), With<PcPart>>,
    mut lights: Query<&mut PointLight, With<PcPart>>,
) {
    let found = field.pc.cell.filter(|_| field.pc.lit()).and_then(|(cell, player)| {
        let at = Vec2::new(cell.0 as f32, cell.1 as f32);
        let seen = screens.iter().filter_map(|(name, mesh, aabb, place)| Some((screen_rank(&name.0)?, place.transform_point(Vec3::from(aabb.center)), (mesh, place, aabb))));
        let (mesh, place, aabb) = screen_for(at, seen)?;
        // The side of the PC the player is on (his direction from it, as a cell step): the glow stands a hair toward it.
        let toward = Vec3::new((player.0 - cell.0).signum() as f32, 0., (player.1 - cell.1).signum() as f32);
        let mut transform = place.compute_transform();
        transform.translation += toward * 0.012;
        Some((mesh.0.clone(), transform, place.transform_point(Vec3::from(aabb.center)) + toward * 0.3))
    });
    let Some((mesh, transform, before)) = found else {
        if let Some((panel, light, _)) = &draw.panel {
            if let Ok((_, mut v, _)) = placed.get_mut(*panel) {
                *v = Visibility::Hidden;
            }
            if let Ok(mut l) = lights.get_mut(*light) {
                l.intensity = 0.;
            }
        }
        return;
    };
    let Some((panel, light, _)) = &draw.panel else {
        // (spawned hidden and shown the next frame)
        let material = materials.add(StandardMaterial { base_color: Color::srgba(GLOW[0], GLOW[1], GLOW[2], 0.9), unlit: true, alpha_mode: AlphaMode::Add, double_sided: true, cull_mode: None, ..default() });
        let panel = c.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), transform, Visibility::Hidden, PcPart, NotShadowCaster, NotShadowReceiver, NoFrustumCulling)).id();
        let light = c.spawn((PointLight { color: Color::srgb(GLOW[0], GLOW[1], GLOW[2]), intensity: 0., range: 3., shadows_enabled: false, ..default() }, Transform::from_translation(before), Visibility::Inherited, PcPart)).id();
        draw.panel = Some((panel, light, material));
        return;
    };
    if let Ok((mut t, mut v, worn)) = placed.get_mut(*panel) {
        *t = transform;
        if let Some(mut worn) = worn {
            worn.0 = mesh;
        }
        *v = Visibility::Inherited;
    }
    if let Ok((mut t, _, _)) = placed.get_mut(*light) {
        t.translation = before;
    }
    if let Ok(mut l) = lights.get_mut(*light) {
        l.intensity = 60_000.;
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
