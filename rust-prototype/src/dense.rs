//! Dense particles (0.11.0 "a look for every move", ML-9, step L7): fire, smoke, water spray and sparks as thousands
//! of small camera-facing quads simulated on the GPU, by the particle library the owner allowed (D-458: `bevy_hanabi`,
//! the one version built for Bevy 0.17, 3D side only).
//!
//! One small seam for the effect kit (move_look and the kit's parts): a [`DenseSpec`] says what to emit, and
//! [`spawn_dense`] attaches an emitter to a given entity (a joint, a projectile) and answers `None` when the OPTION
//! row DENSE PARTICLES is off or this GPU cannot run the library (compute shaders: one log line, once). The emitter is a
//! child of the entity while the look runs. When the look ENDS the caller calls [`end_dense`] and may then despawn the part
//! at once: the emitter leaves its parent first (keeping its place in the world) and lets its particles finish; when the
//! look is CUT the caller despawns the part (or calls [`cut_dense`]) and the emitter goes with it, and the battle's end
//! takes every emitter that is still finishing.
//!
//! Nothing is built for the first time in the middle of a look: the library compiles a shader and a pipeline for each
//! distinct effect description, and a frame stalls while it does. So there are only FOUR effect descriptions (a cone or a
//! burst of particles, each added or laid over the picture), shared by every emitter, and everything a spec says (the way,
//! the speed, the spread, the gravity, the drag, the life, the colour ramp, the size) is a RUNTIME PROPERTY of the emitter,
//! read by the shader each frame: a new look never compiles anything. The four are drawn once, unseen, behind the battle's
//! start screen ([`warm_up`], called by battle_start.rs), so even the first look of a run finds them built.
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

/// The four kinds the kit asks for. They differ in how particles start (a cone or a burst), in drag and radius, and in
/// where the colour ramp sits by default; everything else comes from the spec.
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
    /// The colour over a particle's life: (time 0 to 1, RGBA). Values above 1 glow when the screen has bloom. At most
    /// three keys are used (the first, the middle one and the last).
    pub colors: Vec<(f32, Vec4)>,
    /// A particle's size in metres at birth and at death.
    pub size: (f32, f32),
    /// Particles a second (at most what fits: [`MOST_LIVE`] over the life).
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

/// Probes drawn of each of the four descriptions by the warm-up.
const PROBES_PER_DESCRIPTION: usize = 4;

/// Room for live particles in each emitter: a spec whose rate times life is more is slowed down to fit.
pub const MOST_LIVE: f32 = 512.;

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
    /// Sparks leave every way; the other kinds in a cone.
    fn burst(&self) -> bool {
        self.kind == DenseKind::Sparks
    }
}

/// Whether DENSE PARTICLES is on for a player who has no saved choice: decided by the frame-time counts (dense_smoke.rs,
/// 0.11.0 L7 point 2): on only if no frame costs more than 8 ms over the plain run on this PC (see dense_smoke.rs for the
/// numbers and what still stalls).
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

/// What this run may do with dense particles.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct DenseSettings {
    /// The OPTION row DENSE PARTICLES (kept equal to the saved setting every frame).
    pub enabled: bool,
    /// This GPU can run the library (decided once, when the render device is known).
    pub usable: bool,
}

/// What the module keeps between emitters: the soft round dot every emitter without a picture of its own is drawn with,
/// and the four shared effect assets (made the first time one is asked for, normally by the warm-up).
#[derive(Resource, Default)]
pub struct DenseKit {
    dot: Handle<Image>,
    assets: [Option<Handle<EffectAsset>>; 4],
}

/// The unseen drawing of the four descriptions behind the battle's start (see [`warm_up`]).
#[derive(Resource, Default)]
pub struct DenseWarm {
    probes: Vec<(Entity, f32)>,
    done: bool,
}

/// Bevy's plugin for the library plus this module's settings. Add it after the default plugins.
pub struct DensePlugin;

impl Plugin for DensePlugin {
    fn build(&self, app: &mut App) {
        // The library tolerates a GPU it cannot use (its `finish` then registers no render systems), so it is always added.
        app.add_plugins(HanabiPlugin)
            .init_resource::<DenseSettings>()
            .init_resource::<DenseKit>()
            .init_resource::<DenseWarm>()
            .add_systems(Startup, make_dot)
            .init_resource::<DenseBattle>()
            .add_systems(Update, debug_dense)
            .add_systems(Update, (follow_clock, follow_battle, ending_tick, cut_when_battle_ends.after(follow_battle), warm_tick, warm_when_wanted));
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

/// THE GAME'S CLOCK FOR THE PARTICLES. The game's speed (1x, 2x, 4x) multiplies the battle director's own step and never Bevy's
/// virtual time, and the director stands still while OPTION is open. The library has one clock for all its effects,
/// `Time<EffectSimulation>` (it follows the virtual time scaled by its own `relative_speed`, and `pause` stops it): so the
/// emitters of a look run at the look's own rate when that clock's speed is the game's speed, and stand still while the battle does.
/// Returns (speed, paused).
pub fn clock_for(game_speed: u8, menu_open: bool) -> (f32, bool) {
    (f32::from(game_speed.max(1)), menu_open)
}

/// Sets the library's clock from the game's (`Time<EffectSimulation>::set_relative_speed`, `pause`, `unpause`).
pub fn follow_clock(prefs: Res<super::Preferences>, mut time: ResMut<Time<EffectSimulation>>) {
    let (speed, paused) = clock_for(prefs.game_speed, prefs.menu);
    if (time.relative_speed() - speed).abs() > f32::EPSILON {
        time.set_relative_speed(speed);
    }
    if paused && !time.is_paused() {
        time.pause();
    } else if !paused && time.is_paused() {
        time.unpause();
    }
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
    /// The row is on and this GPU can run the library: the kit leaves its `dense` emitters to it.
    pub fn on(&self) -> bool {
        self.settings.enabled && self.settings.usable
    }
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
/// are off or cannot run on this GPU. The emitter is a child of `on` (it goes when `on` is despawned: a look that is cut);
/// a look that ENDS calls [`end_dense`] and then may despawn `on` at once. Never builds a shader: the effect is one of the four shared descriptions and the spec's numbers
/// are the emitter's own properties.
pub fn spawn_dense(commands: &mut Commands, effects: &mut Assets<EffectAsset>, settings: &DenseSettings, kit: &mut DenseKit, spec: &DenseSpec, on: Entity) -> Option<Entity> {
    if !settings.enabled || !settings.usable {
        return None;
    }
    Some(spawn_emitter(commands, effects, kit, spec, Some(on), spec.offset))
}

/// The emitter itself: the shared asset, its properties, its own spawner.
fn spawn_emitter(commands: &mut Commands, effects: &mut Assets<EffectAsset>, kit: &mut DenseKit, spec: &DenseSpec, on: Option<Entity>, at: Vec3) -> Entity {
    let picture = spec.picture.clone().unwrap_or_else(|| kit.dot.clone());
    let effect = shared_asset(effects, kit, spec.burst(), spec.additive);
    // The rate is the emitter's own (the library lets a spawner be overridden); never more than fits.
    let rate = spec.rate.max(0.).min(MOST_LIVE / spec.life.max(0.05));
    let mut e = commands.spawn((
        Name::new(format!("dense {:?}", spec.kind)),
        ParticleEffect::new(effect),
        EffectMaterial { images: vec![picture] },
        properties_of(spec),
        DenseEmitter { life: spec.life.max(0.05) },
        EffectSpawner::new(&SpawnerSettings::rate(rate.into())),
        Transform::from_translation(at),
    ));
    if let Some(on) = on {
        e.insert(ChildOf(on));
    }
    e.id()
}

/// The shared description for (burst, additive), made on first use.
fn shared_asset(effects: &mut Assets<EffectAsset>, kit: &mut DenseKit, burst: bool, additive: bool) -> Handle<EffectAsset> {
    let i = usize::from(burst) * 2 + usize::from(additive);
    kit.assets[i].get_or_insert_with(|| effects.add(effect_asset(burst, additive))).clone()
}

/// A spec's numbers as the emitter's properties (the names `effect_asset` reads).
fn properties_of(spec: &DenseSpec) -> EffectProperties {
    let (c, mid) = ramp3(&spec.colors);
    let drag = match spec.kind {
        DenseKind::Smoke => 0.8,
        DenseKind::Sparks => 1.5,
        _ => 0.3,
    };
    let radius = match spec.kind {
        DenseKind::Smoke => 0.12,
        DenseKind::Fire => 0.08,
        _ => 0.02,
    };
    let f = |x: f32| Value::Scalar(x.into());
    let v3 = |x: Vec3| Value::Vector(x.into());
    let v4 = |x: Vec4| Value::Vector(x.into());
    EffectProperties::default().with_properties([
        ("dir".to_string(), v3(spec.direction.normalize_or(Vec3::Y))),
        ("spread".to_string(), f(spec.spread.clamp(0., 1.5).tan())),
        ("speed".to_string(), f(spec.speed)),
        ("life".to_string(), f(spec.life.max(0.05))),
        ("grav".to_string(), v3(Vec3::new(0., -spec.gravity, 0.))),
        ("drag".to_string(), f(drag)),
        ("radius".to_string(), f(radius)),
        ("size0".to_string(), f(spec.size.0)),
        ("size1".to_string(), f(spec.size.1)),
        ("c0".to_string(), v4(c[0])),
        ("c1".to_string(), v4(c[1])),
        ("c2".to_string(), v4(c[2])),
        ("mid".to_string(), f(mid)),
    ])
}

/// A colour ramp of any length as three keys (the first, the middle one, the last) and where the middle one stands.
fn ramp3(colors: &[(f32, Vec4)]) -> ([Vec4; 3], f32) {
    match colors {
        [] => ([Vec4::ONE; 3], 0.5),
        [(_, a)] => ([*a; 3], 0.5),
        [(_, a), (_, b)] => ([*a, (*a + *b) / 2., *b], 0.5),
        _ => {
            let m = colors.len() / 2;
            ([colors[0].1, colors[m].1, colors[colors.len() - 1].1], colors[m].0.clamp(0.05, 0.95))
        }
    }
}

/// One of the four shared descriptions. Every number comes from the emitter's properties; only the shape of the start (a cone
/// around a direction, or a burst every way) and the blending are fixed here.
fn effect_asset(burst: bool, additive: bool) -> EffectAsset {
    let writer = ExprWriter::new();
    let p_dir = writer.add_property("dir", Value::Vector(Vec3::Y.into()));
    let p_spread = writer.add_property("spread", Value::Scalar(0.3.into()));
    let p_speed = writer.add_property("speed", Value::Scalar(1.0.into()));
    let p_life = writer.add_property("life", Value::Scalar(1.0.into()));
    let p_grav = writer.add_property("grav", Value::Vector(Vec3::ZERO.into()));
    let p_drag = writer.add_property("drag", Value::Scalar(0.3.into()));
    let p_radius = writer.add_property("radius", Value::Scalar(0.05.into()));
    let p_size0 = writer.add_property("size0", Value::Scalar(0.1.into()));
    let p_size1 = writer.add_property("size1", Value::Scalar(0.1.into()));
    let p_c0 = writer.add_property("c0", Value::Vector(Vec4::ONE.into()));
    let p_c1 = writer.add_property("c1", Value::Vector(Vec4::ONE.into()));
    let p_c2 = writer.add_property("c2", Value::Vector(Vec4::ONE.into()));
    let p_mid = writer.add_property("mid", Value::Scalar(0.5.into()));

    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.prop(p_radius).expr(),
        dimension: ShapeDimension::Volume,
    };
    // Which way: a cone around the direction (every way for a burst), at a speed that varies a little.
    let random_unit = (writer.rand(VectorType::VEC3F) * writer.lit(2.) - writer.lit(1.)).normalized();
    let way = if burst {
        random_unit
    } else {
        let jitter = (writer.rand(VectorType::VEC3F) * writer.lit(2.) - writer.lit(1.)) * writer.prop(p_spread);
        (writer.prop(p_dir) + jitter).normalized()
    };
    let speed = writer.prop(p_speed) * writer.lit(0.7).uniform(writer.lit(1.0));
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, (way * speed).expr());
    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.).expr());
    let init_life = SetAttributeModifier::new(Attribute::LIFETIME, (writer.prop(p_life) * writer.lit(0.8).uniform(writer.lit(1.1))).expr());
    let accel = AccelModifier::new(writer.prop(p_grav).expr());
    let drag = LinearDragModifier::new(writer.prop(p_drag).expr());

    // Size and colour over the life, worked out each frame from the particle's age: a ramp of three keys (the middle one at `mid`).
    let t = writer.attr(Attribute::AGE).div(writer.attr(Attribute::LIFETIME)).saturate();
    let size = writer.prop(p_size0).add((writer.prop(p_size1).sub(writer.prop(p_size0))).mul(t.clone()));
    let update_size = SetAttributeModifier::new(Attribute::SIZE, size.expr());
    let w1 = t.clone().div(writer.prop(p_mid)).saturate();
    let w2 = t.sub(writer.prop(p_mid)).div(writer.lit(1.).sub(writer.prop(p_mid))).saturate();
    let color = writer
        .prop(p_c0)
        .add(writer.prop(p_c1).sub(writer.prop(p_c0)).mul(w1))
        .add(writer.prop(p_c2).sub(writer.prop(p_c1)).mul(w2));
    let update_color = SetAttributeModifier::new(Attribute::HDR_COLOR, color.expr());
    let texture_slot = writer.lit(0u32).expr();

    let mut module = writer.finish();
    module.add_texture_slot("shape");

    EffectAsset::new(MOST_LIVE as u32, SpawnerSettings::rate(30.0.into()), module)
        .with_name(format!("dense {}{}", if burst { "burst" } else { "cone" }, if additive { " add" } else { " blend" }))
        .with_simulation_space(SimulationSpace::Global)
        .with_alpha_mode(if additive { bevy_hanabi::AlphaMode::Add } else { bevy_hanabi::AlphaMode::Blend })
        .init(init_pos)
        .init(init_vel)
        .init(init_age)
        .init(init_life)
        .update(accel)
        .update(drag)
        .update(update_size)
        .update(update_color)
        .render(ParticleTextureModifier { texture_slot, sample_mapping: ImageSampleMapping::Modulate })
}

/// How long an emitter's particles live: what its last ones need after its spawner stops.
#[derive(Component)]
pub struct DenseEmitter {
    life: f32,
}

/// An emitter whose look has ended: its spawner is stopped and it goes when its live particles have finished, in the game's
/// clock seconds ([`clock_for`]), so a look that ends at 4x lets its sparks die at 4x.
#[derive(Component)]
pub struct DenseEnding {
    left: f32,
}

/// A look ENDS: the emitter's spawner stops (`EffectSpawner::active = false`: an inactive spawner emits nothing, the particles
/// already born finish their life), the emitter LEAVES ITS PARENT keeping the place it has in the world (its effect simulates in
/// global space, so its live particles go on from where they are) and it is removed once its particles have finished, in the
/// game's clock. So the caller may despawn the part the look hung it on in the same moment and the particles still finish. A
/// battle that ends first takes it at once ([`cut_when_battle_ends`]).
pub fn end_dense(commands: &mut Commands, emitter: Entity) {
    commands.queue(move |world: &mut World| {
        let Ok(mut e) = world.get_entity_mut(emitter) else { return };
        let life = e.get::<DenseEmitter>().map_or(1., |d| d.life);
        let at = e.get::<GlobalTransform>().map(|g| g.compute_transform());
        if let Some(mut spawner) = e.get_mut::<EffectSpawner>() {
            spawner.active = false;
        }
        e.remove::<ChildOf>();
        if let Some(at) = at {
            e.insert(at);
        }
        e.insert(DenseEnding { left: life * 1.1 + 0.1 });
    });
}

/// Whether a battle is on, as the dense module sees it (kept equal to the battle screen's own flag): the owner of every emitter
/// that is finishing after its part has gone.
#[derive(Resource, Default)]
pub struct DenseBattle {
    pub active: bool,
}

fn debug_dense(q: Query<(&GlobalTransform, &InheritedVisibility, &ViewVisibility, &EffectSpawner, Option<&ChildOf>), With<DenseEmitter>>, t: Res<Time<EffectSimulation>>, real: Res<Time<Real>>, mut n: Local<u32>) {
    if q.is_empty() {
        return;
    }
    *n += 1;
    if *n % 15 == 1 {
        for (g, iv, vv, sp, p) in &q {
            eprintln!("dense-dbg t {:.2} real {:.2} speed {:.2} paused {} at {:?} inh {} view {} active {} child {}", t.elapsed_secs(), real.elapsed_secs(), t.relative_speed(), t.is_paused(), g.translation(), iv.get(), vv.get(), sp.active, p.is_some());
        }
    }
}

fn follow_battle(screen: Res<super::battle_screen::Screen>, mut battle: ResMut<DenseBattle>) {
    if battle.active != screen.active {
        battle.active = screen.active;
    }
}

/// The battle ends: every emitter that is still finishing goes at once, with its particles (nothing outlives the battle).
pub fn cut_when_battle_ends(mut c: Commands, battle: Res<DenseBattle>, mut was: Local<bool>, finishing: Query<Entity, With<DenseEnding>>) {
    if *was && !battle.active {
        for e in &finishing {
            c.entity(e).despawn();
        }
    }
    *was = battle.active;
}

/// A look is CUT (a faint, a switch): the emitter goes at once with its particles, with everything else the look owns (it is
/// a child of the look's part: despawning the part despawns it too; this does the same for one emitter).
pub fn cut_dense(commands: &mut Commands, emitter: Entity) {
    commands.entity(emitter).despawn();
}

fn ending_tick(mut c: Commands, time: Res<Time<EffectSimulation>>, mut ending: Query<(Entity, &mut DenseEnding)>) {
    let dt = time.delta_secs();
    for (e, mut end) in &mut ending {
        end.left -= dt;
        if end.left <= 0. {
            c.entity(e).despawn();
        }
    }
}

/// Warms the four descriptions as soon as they are wanted: a game that starts with the row already on (as soon as the scene
/// camera exists), and the row turned on in the middle of a battle (the same frame), as well as the battle's own start
/// (battle_start.rs calls [`warm_up`] too). It does nothing after the first time.
fn warm_when_wanted(mut c: Commands, mut warm: WarmUp) {
    warm_up(&mut c, &mut warm);
}

/// What battle_start.rs passes in to warm the four descriptions: the dense pieces, the scene camera and the warm-up's state.
#[derive(SystemParam)]
pub struct WarmUp<'w, 's> {
    settings: Res<'w, DenseSettings>,
    effects: ResMut<'w, Assets<EffectAsset>>,
    kit: ResMut<'w, DenseKit>,
    state: ResMut<'w, DenseWarm>,
    cameras: Query<'w, 's, &'static GlobalTransform, With<super::SceneCamera>>,
    time: Res<'w, Time<Real>>,
}

/// THE WARM-UP: called by the battle's start (battle_start::update, when its first piece begins, so the opening's own screen
/// is over the scene). Draws each of the four shared descriptions once, unseen (tiny and all but clear, a few metres in front
/// of the scene camera, for about a second and a half), so Bevy has built their shaders and pipelines before any look needs
/// them. Does nothing when the row is off or the GPU cannot run the library, or when it has been done in this run.
pub fn warm_up(commands: &mut Commands, warm: &mut WarmUp) {
    if warm.state.done || !warm.settings.enabled || !warm.settings.usable {
        return;
    }
    let Some(eye) = warm.cameras.iter().next() else { return };
    let at = eye.translation() + eye.forward().as_vec3() * 3.;
    let now = warm.time.elapsed_secs();
    // The four descriptions: a cone or a burst, each added or laid over the picture.
    // Four of each, so the library's buffers for a look's worth of emitters are made here too, not at the look's first frame.
    for _ in 0..PROBES_PER_DESCRIPTION {
        for (burst, additive) in [(false, true), (false, false), (true, true), (true, false)] {
            let mut spec = DenseSpec::of(if burst { DenseKind::Sparks } else { DenseKind::Fire });
            spec.additive = additive;
            spec.size = (0.002, 0.002);
            spec.colors = vec![(0., Vec4::new(1., 1., 1., 0.02))];
            spec.rate = 8.;
            spec.life = 0.5;
            spec.speed = 0.1;
            spec.gravity = 0.;
            let e = spawn_emitter(commands, &mut warm.effects, &mut warm.kit, &spec, None, at);
            warm.state.probes.push((e, now + 1.5));
        }
    }
    warm.state.done = true;
}

/// Takes the warm-up's emitters away after their time.
fn warm_tick(mut c: Commands, mut state: ResMut<DenseWarm>, time: Res<Time<Real>>) {
    let now = time.elapsed_secs();
    state.probes.retain(|(e, until)| {
        let keep = now < *until;
        if !keep {
            c.entity(*e).despawn();
        }
        keep
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the row off, `spawn_dense` answers `None` and puts nothing in the world; with it on but a GPU that cannot run the
    /// library, also `None`; only with both does it return an emitter (the asset is made without a GPU), and a second look
    /// of another kind reuses the shared description instead of making a new one.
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
        let both = DenseSettings { enabled: true, usable: true };
        let e = spawn_dense(&mut c, &mut effects, &both, &mut kit, &spec, on);
        let mut other = DenseSpec::of(DenseKind::Fire);
        other.speed = 9.;
        other.life = 2.;
        other.colors = vec![(0., Vec4::ONE)];
        spawn_dense(&mut c, &mut effects, &both, &mut kit, &other, on);
        queue.apply(&mut world);
        assert!(e.is_some_and(|e| world.get::<ChildOf>(e).is_some_and(|p| p.parent() == on)), "an emitter child of the entity");
        assert_eq!(effects.len(), 1, "a new look of the same shape makes no new description (nothing to build in its middle)");
    }

    /// The game's clock, run for real: `follow_clock` in a small app against a real `Time<EffectSimulation>`: the game's speed 4
    /// gives relative speed 4, OPTION open pauses it, leaving OPTION unpauses it (the director's own rule).
    #[test]
    fn the_particles_follow_the_games_clock() {
        let mut app = App::new();
        let path = std::env::temp_dir().join("fr3d-dense-clock-test-config.ini");
        let _ = std::fs::remove_file(&path);
        app.insert_resource(super::super::Preferences::load(path)).insert_resource(Time::<EffectSimulation>::default()).add_systems(Update, follow_clock);
        app.update();
        assert_eq!(app.world().resource::<Time<EffectSimulation>>().relative_speed(), 1.);
        app.world_mut().resource_mut::<super::super::Preferences>().game_speed = 4;
        app.update();
        let t = app.world().resource::<Time<EffectSimulation>>();
        assert_eq!((t.relative_speed(), t.is_paused()), (4., false), "4x: the particles run at 4x");
        app.world_mut().resource_mut::<super::super::Preferences>().menu = true;
        app.update();
        assert!(app.world().resource::<Time<EffectSimulation>>().is_paused(), "OPTION open: still, as the director is");
        app.world_mut().resource_mut::<super::super::Preferences>().menu = false;
        app.update();
        let t = app.world().resource::<Time<EffectSimulation>>();
        assert_eq!((t.relative_speed(), t.is_paused()), (4., false), "leaving OPTION: running again");
    }

    /// A look that ENDS: spawn on a part, end, despawn the part in the same moment; the emitter is still there (off its parent)
    /// until its particles' life has run on the effect clock, then gone. And a battle that ends first takes it at once.
    #[test]
    fn an_ended_look_outlives_its_part_and_a_battle_that_ends_takes_it() {
        let mut world = World::new();
        let mut effects = Assets::<EffectAsset>::default();
        let mut kit = DenseKit::default();
        let both = DenseSettings { enabled: true, usable: true };
        let mut spec = DenseSpec::of(DenseKind::Spray);
        spec.life = 2.;
        world.insert_resource(Time::<EffectSimulation>::default());
        world.insert_resource(DenseBattle { active: true });
        let mut schedule = Schedule::default();
        schedule.add_systems((ending_tick, cut_when_battle_ends));
        let tick = |world: &mut World, schedule: &mut Schedule, secs: f32| {
            world.resource_mut::<Time<EffectSimulation>>().advance_by(std::time::Duration::from_secs_f32(secs));
            schedule.run(world);
        };
        schedule.run(&mut world); // the battle is on
        // 1. The look ends first, then its part goes: the emitter stays and finishes.
        let part = world.spawn(Transform::from_xyz(3., 1., -2.)).id();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        let ended = spawn_dense(&mut c, &mut effects, &both, &mut kit, &spec, part).unwrap();
        let cut = spawn_dense(&mut c, &mut effects, &both, &mut kit, &spec, part).unwrap();
        queue.apply(&mut world);
        assert!(world.get::<EffectSpawner>(ended).is_some_and(|s| s.active), "emitting");
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        end_dense(&mut c, ended);
        queue.apply(&mut world);
        world.entity_mut(part).despawn(); // the look's end takes its part
        assert!(world.get_entity(cut).is_err(), "a cut look: the part's despawn took its emitter at once");
        assert!(world.get_entity(ended).is_ok(), "an ended look: the emitter outlived its part");
        assert!(world.get::<ChildOf>(ended).is_none());
        assert!(world.get::<EffectSpawner>(ended).is_some_and(|s| !s.active), "its spawner stopped");
        for _ in 0..4 {
            tick(&mut world, &mut schedule, 0.5);
        }
        assert!(world.get_entity(ended).is_ok(), "2 s into its 2.3 s (life 2 s times 1.1, and 0.1): its particles still finishing");
        tick(&mut world, &mut schedule, 0.5);
        assert!(world.get_entity(ended).is_err(), "gone once its particles have finished");
        // 2. A battle that ends while an emitter finishes takes it at once.
        let part = world.spawn_empty().id();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        let last = spawn_dense(&mut c, &mut effects, &both, &mut kit, &spec, part).unwrap();
        queue.apply(&mut world);
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        end_dense(&mut c, last);
        queue.apply(&mut world);
        world.entity_mut(part).despawn();
        tick(&mut world, &mut schedule, 0.5);
        assert!(world.get_entity(last).is_ok(), "still finishing while the battle goes on");
        world.resource_mut::<DenseBattle>().active = false;
        tick(&mut world, &mut schedule, 0.1);
        assert!(world.get_entity(last).is_err(), "the battle ended: nothing outlives it");
    }

    /// The draw rules (ML-9), as far as a test can say them: the four descriptions are added or laid over the picture (the
    /// library writes depth only for alpha-masked or opaque particles, tests it always, GreaterEqual in Bevy's reversed depth,
    /// and has no lighting in its render shader), and an emitter has no render layers of its own: layer 0, the scene camera's and
    /// the close catch view's (the same camera, placed nearer), never the portrait and model previews' (layers 1 and up). The
    /// library's pass runs inside the camera's own 3D passes, before the UI camera's pass, so the UI is over it.
    #[test]
    fn the_draw_rules_hold_for_every_description_and_emitter() {
        for (burst, additive) in [(false, true), (false, false), (true, true), (true, false)] {
            let asset = effect_asset(burst, additive);
            let mode = if additive { bevy_hanabi::AlphaMode::Add } else { bevy_hanabi::AlphaMode::Blend };
            assert_eq!(asset.alpha_mode, mode, "no alpha mask, no opaque: no depth write");
        }
        let mut world = World::new();
        let on = world.spawn_empty().id();
        let mut effects = Assets::<EffectAsset>::default();
        let mut kit = DenseKit::default();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut c = Commands::new(&mut queue, &world);
        let e = spawn_dense(&mut c, &mut effects, &DenseSettings { enabled: true, usable: true }, &mut kit, &DenseSpec::of(DenseKind::Fire), on).unwrap();
        queue.apply(&mut world);
        assert!(world.get::<bevy::camera::visibility::RenderLayers>(e).is_none(), "layer 0 by default");
    }
}
