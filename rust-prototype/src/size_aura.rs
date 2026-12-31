//! 0.18.0 part B (SZ-4): the aura of a wild Pokemon of class XL (red) or XS (blue) walking in the grass, drawn: a soft see-through shell
//! round the model that breathes slowly, a glow on the ground under it and sparks rising round it and fading (the numbers are
//! `firered_native_prototype::size`: the colour, the sparks' places and the breathing). Let's Go's own aura particle is not among the files the
//! importer reads (its effects import takes the move timelines under bin/battle/waza; the field's `ef_encount_*` particles, the boss aura
//! among them, are not read), so the shell and the sparks are drawn here from the kit's own shapes and pictures, all lit by nothing.
use super::move_kit;
use super::*;
use super::{battle_screen, models, roaming};
use firered_native_prototype::size;
use std::collections::HashSet;

/// One part of the aura of roaming Pokemon `id`: `SHELL`, `GLOW`, or a spark (`FIRST_SPARK` and on).
#[derive(Component)]
pub(super) struct AuraPart {
    id: u32,
    part: u8,
}

const SHELL: u8 = 0;
const GLOW: u8 = 1;
const FIRST_SPARK: u8 = 2;

/// The three materials of one colour's aura.
#[derive(Clone)]
struct Set {
    shell: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    spark: Handle<StandardMaterial>,
}

/// The sets of both colours, made the first time one is wanted.
#[derive(Default)]
pub(super) struct Looks {
    /// The rim picture: clear in the middle, bright at the edge (made once).
    rim: Option<Handle<Image>>,
    red: Option<Set>,
    blue: Option<Set>,
}

/// A lit-by-nothing additive material of `rgb` with `opacity`, wearing `picture` when it has one (no fog but the black haze's,
/// shiny_sparkle::hazed_in_the_dark; seen from both sides).
fn glow(rgb: [f32; 3], opacity: f32, picture: Option<Handle<Image>>, both_sides: bool) -> StandardMaterial {
    let mut material = StandardMaterial {
        base_color: Color::srgba(rgb[0], rgb[1], rgb[2], opacity),
        base_color_texture: picture,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: both_sides,
        fog_enabled: false,
        ..default()
    };
    if both_sides {
        material.cull_mode = None;
    }
    material
}

/// The rim picture (a fresnel-style edge glow, drawn as a picture facing the camera): nothing in the middle, so the Pokemon inside reads
/// fully, rising smoothly to its brightest near the edge and falling to nothing at it.
fn rim_picture() -> Image {
    const N: usize = 128;
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let mut px = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let (u, v) = ((x as f32 + 0.5) / N as f32 * 2. - 1., (y as f32 + 0.5) / N as f32 * 2. - 1.);
            let d = (u * u + v * v).sqrt();
            let a = smooth(0.5, 0.9, d) * (1. - smooth(0.9, 1., d));
            px.extend_from_slice(&[255, 255, 255, (a * 255.) as u8]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    )
}

impl Looks {
    fn of(&mut self, aura: size::Aura, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, kit: &move_kit::Kit) -> Set {
        let rim = self.rim.get_or_insert_with(|| images.add(rim_picture())).clone();
        let slot = if aura == size::Aura::Red { &mut self.red } else { &mut self.blue };
        slot.get_or_insert_with(|| Set {
            shell: materials.add(glow(aura.rgb(), 1., Some(rim.clone()), true)),
            glow: materials.add(glow(aura.rgb(), 0.9, Some(rim), true)),
            spark: materials.add(glow(aura.spark_rgb(), 1., Some(kit.picture("spark")), true)),
        })
        .clone()
    }
}

/// Draws the aura of each roaming Pokemon that has one (SZ-4): its parts follow the Pokemon as it walks, grow in as it appears and are gone
/// with it (or hidden while a battle runs).
#[allow(clippy::too_many_arguments)]
pub(super) fn field_auras(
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
    mut images: ResMut<Assets<Image>>,
    mut looks: Local<Looks>,
    camera: Query<&GlobalTransform, With<SceneCamera>>,
    mut parts: Query<(Entity, &AuraPart, &mut Transform, &mut Visibility)>,
    fog: Option<Res<super::zone_scene::ZoneFog>>,
) {
    let black = fog.as_ref().is_some_and(|f| f.black());
    for set in [&looks.red, &looks.blue].into_iter().flatten() {
        for material in [&set.shell, &set.glow, &set.spark] {
            super::shiny_sparkle::hazed_in_the_dark(&mut materials, material, black);
        }
    }
    let auras = roamers.auras();
    let have: HashSet<(u32, u8)> = parts.iter().map(|(_, a, ..)| (a.id, a.part)).collect();
    for (id, aura) in &auras {
        let set = looks.of(*aura, &mut materials, &mut images, &kit);
        for part in 0..FIRST_SPARK + size::SPARKS as u8 {
            if have.contains(&(*id, part)) {
                continue;
            }
            let (mesh, material) = match part {
                SHELL => (kit.quad.clone(), set.shell.clone()),
                GLOW => (kit.quad.clone(), set.glow.clone()),
                _ => (kit.quad.clone(), set.spark.clone()),
            };
            c.spawn((AuraPart { id: *id, part }, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
        }
    }
    let rotation = camera.single().map_or(Quat::IDENTITY, |cam| cam.compute_transform().rotation);
    let t = time.elapsed_secs();
    for (entity, part, mut at, mut visibility) in &mut parts {
        let drawn = roamers.drawn(part.id).filter(|_| auras.iter().any(|(id, _)| *id == part.id));
        let Some(([x, z], r)) = drawn else {
            c.entity(entity).despawn();
            continue;
        };
        if roamers.shown(part.id) < roaming::MIN_SHOWN || roamers.entity(part.id).is_none() {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        }
        // The Pokemon's drawn height: its model's, larger or smaller by its scalar (a kind drawn as a tuft of grass has none: half a metre).
        let shiny = roamers.made.get(&part.id).is_some_and(|m| m.is_shiny());
        let key = models::worn_key(roaming::model_key(&r.species), shiny);
        let own = if catalog.has(&key) { catalog.height(&key).max(0.2) } else { 0.5 };
        let h = own * size::factor(roamers.size_of(part.id));
        let ground = scenery.ground(p.letsgo_scenery, &s.game.map, x, z) + 0.025;
        let grow = r.scale().clamp(0., 1.);
        let breathe = size::breathe(t, part.id);
        *at = match part.part {
            // The rim glow: a ring picture facing the camera round the Pokemon's middle, clear inside so the model reads fully.
            SHELL => Transform::from_translation(Vec3::new(x, ground + h * 0.5, z)).with_rotation(rotation).with_scale(Vec3::splat((h.max(0.6) * 2.0 * breathe * grow).max(0.001))),
            GLOW => Transform::from_translation(Vec3::new(x, ground + 0.55, z))
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat((h.max(0.6) * 2.8 * breathe * grow).max(0.001))),
            k => {
                let spark = size::sparks(t, part.id)[usize::from(k - FIRST_SPARK)];
                let place = Vec3::new(x, ground, z) + Vec3::new(spark.offset[0], spark.offset[1], spark.offset[2]) * h;
                // The kit's four-point picture has clear margins: drawn larger than its size, never smaller than a finger's width, fading by its opacity.
                Transform::from_translation(place).with_rotation(rotation).with_scale(Vec3::splat(((spark.size * h * 3.2).max(0.12) * spark.alpha * grow).max(0.001)))
            }
        };
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }
}
