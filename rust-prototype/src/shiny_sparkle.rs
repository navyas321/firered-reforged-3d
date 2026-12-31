//! 0.18.0 part A (SH-4, SH-5): the stars of a shiny Pokemon drawn. In battle, the sparkle FireRed plays when a shiny Pokemon comes out
//! (the director's `Beat::Sparkle`, `Player::sparkle`; the schedule is `firered_native_prototype::shiny`, from battle_anim_special.c
//! 2040-2200): a ring of five stars circling the Pokemon and a line of five rising from its lower left to its upper right, each star a
//! billboard of the kit's own four-point "spark" picture in gold, lit by nothing. In the field, a short twinkle over the head of a
//! shiny wild Pokemon walking in the grass every few seconds (Let's Go shows its shiny wild Pokemon this way). Let's Go's own star
//! picture is not among the files the effects import makes (its `ef_encount_rare` particle is not read), so the kit's picture is the star.
use super::move_kit;
use super::*;
use super::{battle_director, battle_screen, battle_stage, models, roaming};
use firered_native_prototype::shiny;

/// A star of a battle's sparkle.
#[derive(Component)]
pub(super) struct BattleStar;

/// The twinkle over shiny roaming Pokemon `id`.
#[derive(Component)]
pub(super) struct FieldStar(u32);

/// The gold star's material, made the first time a star is wanted (a lit-by-nothing additive picture, no fog, seen from both sides).
fn star_material(slot: &mut Option<Handle<StandardMaterial>>, materials: &mut Assets<StandardMaterial>, kit: &move_kit::Kit) -> Handle<StandardMaterial> {
    slot.get_or_insert_with(|| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(1., 0.86, 0.36),
            base_color_texture: Some(kit.picture("spark")),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    })
    .clone()
}

/// A field mark's additive material is hazed in the black alone (BUG-5e1a7c86): there the haze takes it to nothing, as it takes what
/// stands beside it; a coloured haze would add its own colour to it.
pub(super) fn hazed_in_the_dark(materials: &mut Assets<StandardMaterial>, material: &Handle<StandardMaterial>, black: bool) {
    if materials.get(material).is_some_and(|m| m.fog_enabled != black) {
        if let Some(m) = materials.get_mut(material) {
            m.fog_enabled = black;
        }
    }
}

/// The stars of the sparkle playing, for this frame: each place and size, the Pokemon's own height the unit (`shiny::stars_at`).
fn battle_places(screen: &battle_screen::Screen, director: &battle_director::Director, catalog: &models::Catalog, right: Vec3) -> Vec<(Vec3, f32)> {
    let Some((mask, frame)) = director.player.sparkle else { return Vec::new() };
    let layout = battle_stage::Layout::of(screen);
    let mut out = Vec::new();
    for b in 0..layout.count() {
        if mask & (1u8 << b) == 0 {
            continue;
        }
        let key = director.player.kind_on(b, director.directing(), &screen.battle);
        let height = if catalog.has(&key) { catalog.height(&key).max(0.2) } else { 0.7 };
        let centre = layout.battler(b) + director.player.body[b] + Vec3::Y * (height * 0.5);
        for star in shiny::stars_at(frame) {
            let at = centre + right * (star.offset[0] * height) + Vec3::Y * (star.offset[1] * height);
            // The picture has clear margins: drawn larger than the art's size, never smaller than a hand's width, flickering with its opacity.
            out.push((at, (star.size * height * 1.8).max(0.1) * star.alpha));
        }
    }
    out
}

/// Draws the battle's sparkle (SH-4): the entities follow the places the schedule gives, and are gone the frame it ends.
pub(super) fn battle_stars(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    catalog: Res<models::Catalog>,
    kit: Res<move_kit::Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut stars: Query<(Entity, &mut Transform), With<BattleStar>>,
) {
    let places = match camera.single() {
        Ok(cam) if screen.active => battle_places(&screen, &director, &catalog, *cam.right()),
        _ => Vec::new(),
    };
    let rotation = camera.single().map_or(Quat::IDENTITY, |cam| cam.compute_transform().rotation);
    let mut free = places.into_iter();
    for (entity, mut at) in &mut stars {
        match free.next() {
            Some((place, size)) => *at = Transform::from_translation(place).with_rotation(rotation).with_scale(Vec3::splat(size)),
            None => c.entity(entity).despawn(),
        }
    }
    for (place, size) in free {
        let handle = star_material(&mut material, &mut materials, &kit);
        c.spawn((BattleStar, Mesh3d(kit.quad.clone()), MeshMaterial3d(handle), Transform::from_translation(place).with_rotation(rotation).with_scale(Vec3::splat(size)), Visibility::Inherited));
    }
}

/// Draws the twinkle over each shiny roaming Pokemon (SH-5): one star entity for each, hidden between twinkles, rising and fading as it goes.
pub(super) fn field_stars(
    mut c: Commands,
    time: Res<Time>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    roamers: Res<roaming::Roamers>,
    catalog: Res<models::Catalog>,
    scenery: Res<models::Scenery>,
    battle: Res<battle_screen::Screen>,
    kit: Res<move_kit::Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut stars: Query<(Entity, &FieldStar, &mut Transform, &mut Visibility)>,
    fog: Option<Res<super::zone_scene::ZoneFog>>,
) {
    if let Some(handle) = material.as_ref() {
        hazed_in_the_dark(&mut materials, handle, fog.as_ref().is_some_and(|f| f.black()));
    }
    let shiny_ids = roamers.shiny_ids();
    let have: Vec<u32> = stars.iter().map(|(_, star, ..)| star.0).collect();
    for id in &shiny_ids {
        if !have.contains(id) {
            let handle = star_material(&mut material, &mut materials, &kit);
            c.spawn((FieldStar(*id), Mesh3d(kit.quad.clone()), MeshMaterial3d(handle), Transform::default(), Visibility::Hidden));
        }
    }
    let rotation = camera.single().map_or(Quat::IDENTITY, |cam| cam.compute_transform().rotation);
    let t = time.elapsed_secs();
    for (entity, star, mut at, mut visibility) in &mut stars {
        let drawn = roamers.drawn(star.0).filter(|_| shiny_ids.contains(&star.0));
        let Some(([x, z], r)) = drawn else {
            c.entity(entity).despawn();
            continue;
        };
        let twinkle = shiny::field_twinkle(t, star.0).filter(|_| roamers.shown(star.0) >= roaming::MIN_SHOWN && roamers.entity(star.0).is_some() && r.scale() >= 1.);
        let Some(k) = twinkle else {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        };
        let key = models::worn_key(roaming::model_key(&r.species), true);
        // SZ-3: as tall as the Pokemon is drawn (its height scalar's factor; average: 1).
        let height = (if catalog.has(&key) { catalog.height(&key).max(0.2) } else { 0.5 }) * firered_native_prototype::size::factor(roamers.size_of(star.0));
        let ground = scenery.ground(p.letsgo_scenery, &s.game.map, x, z);
        // It rises a little over the head as it twinkles, and grows and shrinks again (sin over the twinkle's length).
        let swell = (k * std::f32::consts::PI).sin().max(0.05);
        *at = Transform::from_translation(Vec3::new(x, ground + height + 0.25 + 0.2 * k, z)).with_rotation(rotation).with_scale(Vec3::splat((0.18 + 0.1 * height).min(0.5) * swell));
        *visibility = Visibility::Inherited;
    }
}

#[cfg(test)]
mod haze_tests {
    use super::*;

    /// BUG-5e1a7c86: what stands 15 cells off in the black does not glow through it. Under the dark caves' haze (black from 8 cells,
    /// whole at 17) a field mark takes the fog, so at 17 cells its colour is the haze's; in the light it takes none, as before.
    #[test]
    fn a_field_mark_is_hazed_in_the_black_alone() {
        let mut materials = Assets::<StandardMaterial>::default();
        let star = materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() });
        for black in [true, true, false] {
            hazed_in_the_dark(&mut materials, &star, black);
            assert_eq!(materials.get(&star).unwrap().fog_enabled, black);
        }
        let fog: firered_native_prototype::world_zone::Fog = serde_json::from_str(r#"{"colour":[0,0,0],"near":8,"far":17,"box":{"at":[0,0,0],"half":[1,1,1]}}"#).unwrap();
        assert!(super::super::zone_scene::ZoneFog(Some(fog)).black() && ((17. - fog.near) / (fog.far - fog.near) - 1.).abs() < 1e-6);
    }
}
