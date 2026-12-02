//! Dense particles (0.11.0 "a look for every move", ML-9, step L7): fire, smoke, water spray and sparks as thousands
//! of small camera-facing quads simulated on the GPU, by the particle library the owner allowed (D-458: `bevy_hanabi`,
//! the one version built for Bevy 0.17, 3D side only).
//!
//! One small seam for the effect kit (move_look and the kit's parts): a [`DenseSpec`] says what to emit, and
//! [`spawn_dense`] attaches an emitter to a given entity (a joint, a projectile) and answers `None` when the OPTION
//! row DENSE PARTICLES is off or this GPU cannot run the library (compute shaders: one log line, once). The caller
//! despawns the entity like any other part; the emitter goes with it (it is a child).
//!
//! Drawn after the stage: the library renders its quads in Bevy's transparent pass, which runs after the opaque
//! models and the ground, and its quads take no light from the stage's light (their colour is the colour ramp
//! alone). The scene camera is the only one that sees them (the emitter stays on render layer 0).
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::{RenderAdapter, RenderDevice};
use bevy::render::RenderApp;
use bevy_hanabi::prelude::*;

/// The four kinds the kit asks for. They differ in how particles start (a cone or a burst), in drag, and in where the
/// colour ramp sits by default; everything else comes from the spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DenseKind {
    Fire,
    Smoke,
    Spray,
    Sparks,
}

/// What one emitter does.
#[derive(Clone, Debug)]
pub struct DenseSpec {
    pub kind: DenseKind,
    /// The colour over a particle's life: (time 0 to 1, RGBA). Values above 1 glow when the screen has bloom.
    pub colors: Vec<(f32, Vec4)>,
    /// A particle's size in metres at birth and at death.
    pub size: (f32, f32),
    /// Particles a second.
    pub rate: f32,
    /// A particle's life in seconds.
    pub life: f32,
    /// Metres a second at birth.
    pub speed: f32,
    /// Half the opening of the cone the particles leave in, in radians (a burst of sparks ignores it: every way).
    pub spread: f32,
    /// Metres a second squared, downward (negative: the particles rise).
    pub gravity: f32,
    /// Added to the picture behind (flames, sparks) or laid over it (smoke, spray).
    pub additive: bool,
    /// The particle's picture (its red, green, blue and alpha multiply the colour); `None`: a soft round dot.
    pub picture: Option<Handle<Image>>,
    /// The way the particles leave, in the emitter's own space (up by default).
    pub direction: Vec3,
    /// Where on the entity the emitter sits, in its own space.
    pub offset: Vec3,
}

impl DenseSpec {
    /// A starting point for a kind: sensible numbers the kit changes where a move needs it.
    pub fn of(kind: DenseKind) -> Self {
        let v = |r: f32, g: f32, b: f32, a: f32| Vec4::new(r, g, b, a);
        match kind {
            DenseKind::Fire => Self {
                kind,
                colors: vec![(0., v(3.0, 1.6, 0.4, 0.9)), (0.4, v(2.4, 0.7, 0.1, 0.7)), (1., v(0.4, 0.05, 0.0, 0.0))],
                size: (0.22, 0.05),
                rate: 90.,
                life: 0.8,
                speed: 1.6,
                spread: 0.35,
                gravity: -1.2,
                additive: true,
                picture: None,
                direction: Vec3::Y,
                offset: Vec3::ZERO,
            },
            DenseKind::Smoke => Self {
                kind,
                colors: vec![(0., v(0.35, 0.35, 0.37, 0.0)), (0.2, v(0.35, 0.35, 0.37, 0.55)), (1., v(0.5, 0.5, 0.52, 0.0))],
                size: (0.2, 0.7),
                rate: 40.,
                life: 1.6,
                speed: 0.7,
                spread: 0.5,
                gravity: -0.4,
                additive: false,
                picture: None,
                direction: Vec3::Y,
                offset: Vec3::ZERO,
            },
            DenseKind::Spray => Self {
                kind,
                colors: vec![(0., v(0.55, 0.8, 1.0, 0.85)), (1., v(0.7, 0.9, 1.0, 0.0))],
                size: (0.07, 0.03),
                rate: 160.,
                life: 0.9,
                speed: 3.2,
                spread: 0.22,
                gravity: 9.8,
                additive: false,
                picture: None,
                direction: Vec3::Y,
                offset: Vec3::ZERO,
            },
            DenseKind::Sparks => Self {
                kind,
                colors: vec![(0., v(4.0, 3.0, 1.2, 1.0)), (0.6, v(3.0, 1.2, 0.3, 1.0)), (1., v(1.0, 0.2, 0.0, 0.0))],
                size: (0.045, 0.015),
                rate: 110.,
                life: 0.55,
                speed: 3.0,
                spread: std::f32::consts::PI,
                gravity: 6.,
                additive: true,
                picture: None,
                direction: Vec3::Y,
                offset: Vec3::ZERO,
            },
        }
    }
}

/// What this run may do with dense particles.
#[derive(Resource, Clone, Copy, Debug)]
pub struct DenseSettings {
    /// The OPTION row DENSE PARTICLES (kept equal to the saved setting every frame).
    pub enabled: bool,
    /// This GPU can run the library (decided once, when the render device is known).
    pub usable: bool,
}

impl Default for DenseSettings {
    fn default() -> Self {
        Self { enabled: false, usable: false }
    }
}

/// What the module keeps between emitters: the soft round dot every emitter without a picture of its own is drawn with,
/// and the effect assets already made (the library compiles a shader for each distinct description, a hitch the first time
/// it is drawn: the same spec twice reuses its asset, and so its shader).
#[derive(Resource, Default)]
pub struct DenseKit {
    dot: Handle<Image>,
    cache: std::collections::HashMap<u64, Handle<EffectAsset>>,
}

/// A key for a spec: everything that makes the asset different (not where the emitter sits).
fn key_of(spec: &DenseSpec) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (spec.kind as u8).hash(&mut h);
    for (t, c) in &spec.colors {
        t.to_bits().hash(&mut h);
        for v in c.to_array() {
            v.to_bits().hash(&mut h);
        }
    }
    for v in [spec.size.0, spec.size.1, spec.rate, spec.life, spec.speed, spec.spread, spec.gravity, spec.direction.x, spec.direction.y, spec.direction.z] {
        v.to_bits().hash(&mut h);
    }
    spec.additive.hash(&mut h);
    h.finish()
}

/// Whether DENSE PARTICLES is on for a player who has no saved choice: decided by the frame-time counts (dense_smoke.rs,
/// 0.11.0 L7 point 2): on only if no frame costs more than 8 ms over the plain run on this PC. The counts (RTX 5070, five
/// runs): the steady frames cost nothing (mean +0.14 and -0.03 ms, worst frames below the plain run's own), but the first
/// second after a kind's first emitter holds one stall while the library builds its pipelines (20 ms, 94 ms and, before the
/// assets were shared by spec, 146 ms), which is over the 8 ms: so OFF until the kit warms the four kinds behind a screen
/// (battle start) and the rule holds in two runs in a row.
pub const DENSE_DEFAULT: bool = false;

/// The row's value from config.ini: the saved line, else [`DENSE_DEFAULT`].
pub fn from_ini(ini: &str) -> bool {
    if ini.contains("dense_particles=1") {
        true
    } else if ini.contains("dense_particles=0") {
        false
    } else {
        DENSE_DEFAULT
    }
}

/// Bevy's plugin for the library plus this module's settings. Add it after the default plugins.
pub struct DensePlugin;

impl Plugin for DensePlugin {
    fn build(&self, app: &mut App) {
        // The library tolerates a GPU it cannot use (its `finish` then registers no render systems), so it is always added.
        app.add_plugins(HanabiPlugin).init_resource::<DenseSettings>().init_resource::<DenseKit>().add_systems(Startup, make_dot);
    }
    fn finish(&self, app: &mut App) {
        let usable = app.get_sub_app(RenderApp).is_some_and(|r| gpu_can_run(r.world()));
        if !usable {
            // ONE line, here, once: spawn_dense answers None from now on.
            eprintln!("dense particles: this GPU cannot run compute shaders with four bind groups; DENSE PARTICLES stays off");
        }
        app.world_mut().resource_mut::<DenseSettings>().usable = usable;
    }
}

/// The library's own requirement (four bind groups) and compute shaders.
fn gpu_can_run(render: &World) -> bool {
    let Some(device) = render.get_resource::<RenderDevice>() else { return false };
    if device.limits().max_bind_groups < 4 {
        return false;
    }
    render.get_resource::<RenderAdapter>().is_some_and(|a| a.get_downlevel_capabilities().flags.contains(bevy::render::render_resource::DownlevelFlags::COMPUTE_SHADERS))
}

fn make_dot(mut images: ResMut<Assets<Image>>, mut kit: ResMut<DenseKit>) {
    const N: u32 = 32;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 + 0.5) / N as f32 * 2. - 1., (y as f32 + 0.5) / N as f32 * 2. - 1.);
            let r = (dx * dx + dy * dy).sqrt();
            // White, with an alpha that is 1 in the middle and 0 at the rim (a soft round dot).
            let a = (1. - r).clamp(0., 1.);
            let a = a * a * (3. - 2. * a);
            data.extend_from_slice(&[255, 255, 255, (a * 255.) as u8]);
        }
    }
    kit.dot = images.add(Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
}

/// Keeps the setting equal to the OPTION row.
pub fn follow_option(prefs: Res<super::Preferences>, mut settings: ResMut<DenseSettings>) {
    if settings.enabled != prefs.dense_particles {
        settings.enabled = prefs.dense_particles;
    }
}

/// What the kit passes in: the pieces `spawn_dense` needs, in one parameter.
#[derive(SystemParam)]
pub struct Dense<'w> {
    settings: Res<'w, DenseSettings>,
    effects: ResMut<'w, Assets<EffectAsset>>,
    kit: ResMut<'w, DenseKit>,
}

impl Dense<'_> {
    /// This GPU can run the library (whatever the row says).
    pub fn usable(&self) -> bool {
        self.settings.usable
    }
    /// `spawn_dense` with this parameter's own pieces.
    pub fn spawn(&mut self, commands: &mut Commands, spec: &DenseSpec, on: Entity) -> Option<Entity> {
        spawn_dense(commands, &mut self.effects, &self.settings, &mut self.kit, spec, on)
    }
}

/// Attaches an emitter described by `spec` to `on` (a joint, a projectile) and returns it, or `None` when dense particles
/// are off or cannot run on this GPU. The caller despawns the returned entity like any other part (and it goes when
/// `on` goes: it is a child).
pub fn spawn_dense(commands: &mut Commands, effects: &mut Assets<EffectAsset>, settings: &DenseSettings, kit: &mut DenseKit, spec: &DenseSpec, on: Entity) -> Option<Entity> {
    if !settings.enabled || !settings.usable {
        return None;
    }
    let picture = spec.picture.clone().unwrap_or_else(|| kit.dot.clone());
    let effect = kit.cache.entry(key_of(spec)).or_insert_with(|| effects.add(effect_asset(spec))).clone();
    let e = commands
        .spawn((
            Name::new(format!("dense {:?}", spec.kind)),
            ParticleEffect::new(effect),
            EffectMaterial { images: vec![picture] },
            Transform::from_translation(spec.offset),
            ChildOf(on),
        ))
        .id();
    Some(e)
}

/// The library's description of one emitter.
fn effect_asset(spec: &DenseSpec) -> EffectAsset {
    let writer = ExprWriter::new();
    let dir = spec.direction.normalize_or(Vec3::Y);
    let burst = spec.kind == DenseKind::Sparks;

    // Where a particle starts: a point (a small ball for the broad kinds).
    let radius = match spec.kind {
        DenseKind::Smoke => 0.12,
        DenseKind::Fire => 0.08,
        _ => 0.02,
    };
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(radius).expr(),
        dimension: ShapeDimension::Volume,
    };

    // Which way: a cone around the direction (every way for a burst of sparks), at a speed that varies a little.
    let random_unit = (writer.rand(VectorType::VEC3F) * writer.lit(2.) - writer.lit(1.)).normalized();
    let way = if burst {
        random_unit
    } else {
        let jitter = (writer.rand(VectorType::VEC3F) * writer.lit(2.) - writer.lit(1.)) * writer.lit(spec.spread.clamp(0., 1.5).tan());
        (writer.lit(dir) + jitter).normalized()
    };
    let speed = writer.lit(spec.speed * 0.7).uniform(writer.lit(spec.speed * 1.0));
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, (way * speed).expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.).expr());
    let init_life = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(spec.life * 0.8).uniform(writer.lit(spec.life * 1.1)).expr(),
    );
    let accel = AccelModifier::new(writer.lit(Vec3::new(0., -spec.gravity, 0.)).expr());
    let drag = LinearDragModifier::new(writer.lit(match spec.kind {
        DenseKind::Smoke => 0.8,
        DenseKind::Sparks => 1.5,
        _ => 0.3,
    }).expr());
    let texture_slot = writer.lit(0u32).expr();

    let mut module = writer.finish();
    module.add_texture_slot("shape");

    let mut ramp = bevy_hanabi::Gradient::new();
    for (t, c) in &spec.colors {
        ramp.add_key(t.clamp(0., 1.), *c);
    }
    if spec.colors.is_empty() {
        ramp.add_key(0., Vec4::ONE);
    }
    let mut size = bevy_hanabi::Gradient::new();
    size.add_key(0., Vec3::splat(spec.size.0));
    size.add_key(1., Vec3::splat(spec.size.1));

    // Room for every live particle with some spare (the rate times the life, one and a half times, at least sixteen).
    let capacity = ((spec.rate * spec.life * 1.5).ceil() as u32).max(16);
    EffectAsset::new(capacity, SpawnerSettings::rate(spec.rate.max(0.).into()), module)
        .with_name(format!("dense {:?}", spec.kind))
        .with_simulation_space(SimulationSpace::Global)
        .with_alpha_mode(if spec.additive { bevy_hanabi::AlphaMode::Add } else { bevy_hanabi::AlphaMode::Blend })
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_life)
        .update(accel)
        .update(drag)
        .render(ParticleTextureModifier { texture_slot, sample_mapping: ImageSampleMapping::Modulate })
        .render(ColorOverLifetimeModifier { gradient: ramp, blend: ColorBlendMode::Modulate, mask: ColorBlendMask::RGBA })
        .render(SizeOverLifetimeModifier { gradient: size, screen_space_size: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the row off, `spawn_dense` answers `None` and puts nothing in the world; with it on but a GPU that cannot run the
    /// library, also `None`; only with both does it return an emitter (the asset is made without a GPU).
    #[test]
    fn spawn_dense_answers_none_unless_the_row_is_on_and_the_gpu_can() {
        let mut world = World::new();
        let on = world.spawn_empty().id();
        let mut effects = Assets::<EffectAsset>::default();
        let mut kit = DenseKit::default();
        let spec = DenseSpec::of(DenseKind::Fire);
        let before = world.entities().len();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        assert!(spawn_dense(&mut c, &mut effects, &DenseSettings { enabled: false, usable: true }, &mut kit, &spec, on).is_none());
        assert!(spawn_dense(&mut c, &mut effects, &DenseSettings { enabled: true, usable: false }, &mut kit, &spec, on).is_none());
        queue.apply(&mut world);
        assert_eq!(world.entities().len(), before, "nothing was spawned");
        assert_eq!(effects.len(), 0, "and no effect asset was made");
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        let e = spawn_dense(&mut c, &mut effects, &DenseSettings { enabled: true, usable: true }, &mut kit, &spec, on);
        queue.apply(&mut world);
        assert!(e.is_some_and(|e| world.get::<ChildOf>(e).is_some_and(|p| p.parent() == on)), "an emitter child of the entity");
        assert_eq!(effects.len(), 1);
    }
}
