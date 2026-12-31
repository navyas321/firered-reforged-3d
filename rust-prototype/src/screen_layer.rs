//! Brilliant Diamond blends its parts in screen values; our picture keeps light. A third camera on the scene picture (made as
//! bend_layer.rs makes its second, ordered between the two) turns the whole picture into screen values, draws the Diamond parts
//! alone onto it by the scene's own depth, with their own blend pairs, and turns it back into light. The screen's glow is lent to
//! it for that time, so that it still lies over those parts.
use super::display::SceneTarget;
use super::SceneCamera;
use bevy::anti_alias::fxaa::Fxaa;
use bevy::asset::uuid_handle;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Camera3dDepthLoadOp, RenderTarget};
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::core_pipeline::FullscreenShader;
use bevy::ecs::query::QueryItem;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphContext, RenderGraphExt, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::texture_2d;
use bevy::render::render_resource::{BindGroupEntries, BindGroupLayout, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, FragmentState, Operations, PipelineCache,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages, TextureSampleType};
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::{Hdr, ViewTarget};
use bevy::render::{RenderApp, RenderStartup};
use std::sync::atomic::{AtomicBool, Ordering};

/// The mirror of the standing glow's passes (stand-in).
#[cfg(test)]
pub(super) mod glow_mirror {
    use bevy::prelude::Vec3;

    #[derive(Clone)]
    pub(crate) struct Picture {
        pub width: usize,
        pub height: usize,
        pub at: Vec<Vec3>,
    }

    pub(crate) fn standing_glow(_before: &Picture, after: &Picture) -> Picture {
        after.clone()
    }
}

/// The layer the Diamond parts are on: only the third camera sees it, and it sees nothing else.
pub(super) const SCREEN_LAYER: usize = 41;

/// The third camera.
#[derive(Component, Clone, Copy, ExtractComponent)]
pub(super) struct DrawsScreenValues;

/// A part whose colours are screen values and whose blend is the game's own on them.
#[derive(Component, Clone, Copy)]
pub(super) struct MadeScreen;

/// The third camera on the scene picture `target`: after the scene's, ahead of what bends it (`bend_layer::second_camera`),
/// nothing cleared, the scene's depth, asleep while no Diamond part shows.
pub(super) fn third_camera(target: Handle<Image>) -> impl Bundle {
    (
        DrawsScreenValues,
        Camera3d { depth_load_op: Camera3dDepthLoadOp::Load, ..default() },
        Camera { target: RenderTarget::Image(target.into()), order: super::bend_layer::SCENE_ORDER + 1, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        Projection::default(),
        Msaa::Off,
        Tonemapping::None,
        Hdr,
        RenderLayers::layer(SCREEN_LAYER),
        Transform::default(),
    )
}

/// A value of light as its screen value (as `made_material` raises screen values by 2.2): what the first pass does.
#[cfg(test)]
pub(super) fn to_screen(light: f32) -> f32 {
    light.max(0.).powf(1. / 2.2)
}

/// And back: what the last pass does.
#[cfg(test)]
pub(super) fn to_light(screen: f32) -> f32 {
    screen.max(0.).powf(2.2)
}

pub(crate) const TO_SCREEN_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c.a);
}
"#;

pub(crate) const TO_LIGHT_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), c.a);
}
"#;

const TO_SCREEN_SHADER: Handle<Shader> = uuid_handle!("7a0c3b52-1d94-4e68-b0af-2c6d9e81f4a3");
const TO_LIGHT_SHADER: Handle<Shader> = uuid_handle!("e1f74d09-8b36-4a2c-95d1-3a0b7c5e62f8");

fn shaders(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(TO_SCREEN_SHADER.id(), Shader::from_wgsl(TO_SCREEN_WGSL, "made_to_screen.wgsl"));
    let _ = shaders.insert(TO_LIGHT_SHADER.id(), Shader::from_wgsl(TO_LIGHT_WGSL, "made_to_light.wgsl"));
}

/// The two passes' pipelines, both asked for at startup.
#[derive(Resource)]
struct ScreenPipelines {
    layout: BindGroupLayout,
    to_screen: CachedRenderPipelineId,
    to_light: CachedRenderPipelineId,
}

/// Whether the first pass drew in this frame: the last one draws only then, so a picture is never left half turned.
#[derive(Resource, Default)]
struct Turned(AtomicBool);

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, fullscreen: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let layout = device.create_bind_group_layout("made_screen_layout", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_2d(TextureSampleType::Float { filterable: false })));
    let queue = |shader: Handle<Shader>, label: &'static str| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader,
                targets: vec![Some(ColorTargetState { format: ViewTarget::TEXTURE_FORMAT_HDR, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        })
    };
    let (to_screen, to_light) = (queue(TO_SCREEN_SHADER, "made_to_screen"), queue(TO_LIGHT_SHADER, "made_to_light"));
    commands.insert_resource(ScreenPipelines { layout, to_screen, to_light });
}

/// One full-screen pass over the whole picture: the current one read, the other written.
fn turn(context: &mut RenderContext, view: &ViewTarget, pipelines: &ScreenPipelines, pipeline: &bevy::render::render_resource::RenderPipeline, label: &'static str) {
    let pass = view.post_process_write();
    let bind = context.render_device().create_bind_group(label, &pipelines.layout, &BindGroupEntries::single(pass.source));
    let mut render_pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(RenderPassColorAttachment { view: pass.destination, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    render_pass.set_pipeline(pipeline);
    render_pass.set_bind_group(0, &bind, &[]);
    render_pass.draw(0..3, 0..1);
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct ToScreen;

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct ToLight;

/// Where the two passes stand in the third camera's frame.
const TO_SCREEN_BETWEEN: (Node3d, Node3d) = (Node3d::StartMainPass, Node3d::MainOpaquePass);
const TO_LIGHT_BETWEEN: (Node3d, Node3d) = (Node3d::MainTransparentPass, Node3d::EndMainPass);

#[derive(Default)]
struct ToScreenNode;

impl ViewNode for ToScreenNode {
    type ViewQuery = (&'static ViewTarget, &'static DrawsScreenValues);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (view, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let (pipelines, cache) = (world.resource::<ScreenPipelines>(), world.resource::<PipelineCache>());
        // Both, or neither: the picture is turned only where it can be turned back.
        let (Some(first), Some(_)) = (cache.get_render_pipeline(pipelines.to_screen), cache.get_render_pipeline(pipelines.to_light)) else { return Ok(()) };
        turn(context, view, pipelines, first, "made_to_screen");
        world.resource::<Turned>().0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Default)]
struct ToLightNode;

impl ViewNode for ToLightNode {
    type ViewQuery = (&'static ViewTarget, &'static DrawsScreenValues);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (view, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        if !world.resource::<Turned>().0.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let pipelines = world.resource::<ScreenPipelines>();
        if let Some(last) = world.resource::<PipelineCache>().get_render_pipeline(pipelines.to_light) {
            turn(context, view, pipelines, last, "made_to_light");
        }
        Ok(())
    }
}

fn make(target: Res<SceneTarget>, scene: Query<Entity, With<SceneCamera>>, made: Query<(), With<DrawsScreenValues>>, mut c: Commands) {
    if !made.is_empty() {
        return;
    }
    let Ok(scene) = scene.single() else { return };
    c.entity(scene).with_child(third_camera(target.0.clone()));
}

/// The third camera looks as the scene camera does (its child: only the lens is copied) and is awake while a Diamond part shows.
fn follow(
    lens: Query<&Projection, (With<SceneCamera>, Without<DrawsScreenValues>)>,
    mut third: Query<(&mut Projection, &mut Camera), With<DrawsScreenValues>>,
    parts: Query<&Visibility, With<MadeScreen>>,
) {
    let (Ok(lens), Ok((mut projection, mut camera))) = (lens.single(), third.single_mut()) else { return };
    let awake = parts.iter().any(|v| *v != Visibility::Hidden);
    if camera.is_active != awake {
        camera.is_active = awake;
    }
    if awake {
        *projection = lens.clone();
    }
}

/// The screen's glow, edge smoothing and tone curve stand on the last camera to draw the parts: the third while it is awake, the
/// scene camera otherwise; on neither while Settings K is off.
fn lend(
    In(effects): In<bool>,
    scene: Query<(Entity, Option<&Bloom>, Option<&Fxaa>, &Tonemapping), (With<SceneCamera>, Without<DrawsScreenValues>)>,
    third: Query<(Entity, &Camera, Option<&Bloom>, Option<&Fxaa>, &Tonemapping), With<DrawsScreenValues>>,
    mut c: Commands,
) {
    let (Ok((scene, scene_bloom, scene_fxaa, scene_tone)), Ok((third, camera, third_bloom, third_fxaa, third_tone))) = (scene.single(), third.single()) else { return };
    let (from, to, bloom, fxaa, tone, there) = if camera.is_active {
        (scene, third, scene_bloom, scene_fxaa, *scene_tone, *third_tone)
    } else {
        (third, scene, third_bloom, third_fxaa, *third_tone, *scene_tone)
    };
    if !effects {
        c.entity(third).remove::<(Bloom, Fxaa)>().try_insert(Tonemapping::None);
        return;
    }
    if let Some(bloom) = bloom {
        c.entity(to).try_insert(bloom.clone());
        c.entity(from).remove::<Bloom>();
    }
    if let Some(fxaa) = fxaa {
        c.entity(to).try_insert(fxaa.clone());
        c.entity(from).remove::<Fxaa>();
    }
    if tone != Tonemapping::None && there == Tonemapping::None {
        c.entity(to).try_insert(tone);
        c.entity(from).try_insert(Tonemapping::None);
    }
}

pub(super) struct ScreenLayerPlugin;

impl Plugin for ScreenLayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<DrawsScreenValues>::default())
            .add_systems(Startup, shaders)
            .add_systems(PostUpdate, (make.run_if(resource_exists::<SceneTarget>), follow, (|p: Res<super::Preferences>| p.effects).pipe(lend).run_if(resource_exists::<super::Preferences>)).chain());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Turned>()
                .add_systems(RenderStartup, init_pipelines)
                .add_render_graph_node::<ViewNodeRunner<ToScreenNode>>(Core3d, ToScreen)
                .add_render_graph_node::<ViewNodeRunner<ToLightNode>>(Core3d, ToLight)
                .add_render_graph_edges(Core3d, (TO_SCREEN_BETWEEN.0, ToScreen, TO_SCREEN_BETWEEN.1))
                .add_render_graph_edges(Core3d, (TO_LIGHT_BETWEEN.0, ToLight, TO_LIGHT_BETWEEN.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_under_a_diamond_move_comes_back_as_it_was() {
        for x in [0.0f32, 0.02, 0.18, 1., 4.] {
            assert!((to_light(to_screen(x)) - x).abs() < 1e-4 * x.max(1.), "{x}");
        }
        assert_eq!(to_screen(-0.3), 0., "below nothing is nothing, never a number that is none");
        assert!(TO_SCREEN_WGSL.contains("vec3<f32>(1.0 / 2.2)") && TO_LIGHT_WGSL.contains("vec3<f32>(2.2)"));
        assert!(TO_SCREEN_WGSL.contains("max(c.rgb") && TO_LIGHT_WGSL.contains("max(c.rgb"));
    }

    /// What each pixel gains, in screen values, by the standing glow: `before` the picture ahead of the parts, `after` with them.
    fn gain(before: impl Fn(usize, usize) -> Vec3, after: impl Fn(usize, usize) -> Vec3) -> (Vec<Vec3>, usize) {
        use glow_mirror::{standing_glow, Picture};
        let (width, height) = (1280, 720);
        let of = |f: &dyn Fn(usize, usize) -> Vec3| Picture { width, height, at: (0..width * height).map(|i| f(i % width, i / width)).collect() };
        let (before, after) = (of(&before), of(&after));
        (standing_glow(&before, &after).at.iter().zip(&after.at).map(|(g, a)| *g - *a).collect(), width)
    }

    /// D-2335, design/giga-impact-hit-design-1231.md section 2: a Diamond battle's one standing glow. Over 0.95 of a screen value, each
    /// colour alone, five levels added back as 1, 2, 4, 8 and 16 quarters: a wide field takes 7.75 times its excess.
    #[test]
    fn a_diamond_move_s_parts_glow_by_what_passes_the_battle_s_threshold() {
        let field = |v: Vec3| {
            let (gain, width) = gain(|_, _| Vec3::ZERO, move |_, _| v);
            gain[360 * width + 640]
        };
        for low in [0.502_f32, 0.93] {
            assert_eq!(field(Vec3::splat(low)), Vec3::ZERO, "{low}");
        }
        assert!((field(Vec3::ONE) - Vec3::splat(0.3875)).abs().max_element() < 1e-3, "99 levels: {}", field(Vec3::ONE));
        let red = field(Vec3::new(1.14, 0.93, 0.47));
        assert!(red.x > 0.5 && red.y == 0. && red.z == 0., "red alone: {red}");
    }

    /// A small part takes a small share of that; a white arena with no part takes none (only what the parts bring glows).
    #[test]
    fn a_small_part_glows_little_and_the_arena_s_own_white_not_at_all() {
        for (radius, least, most) in [(12.0_f32, 5.0_f32, 7.0_f32), (100., 58., 64.)] {
            let disc = move |x: usize, y: usize| if (x as f32 + 0.5 - 640.).hypot(y as f32 + 0.5 - 360.) <= radius { Vec3::ONE } else { Vec3::splat(0.502) };
            let (gain, width) = gain(|_, _| Vec3::splat(0.502), disc);
            let levels = gain[360 * width + 640].x * 255.;
            assert!((least..=most).contains(&levels), "radius {radius}: {levels} levels");
        }
        let (gain, _) = gain(|_, _| Vec3::ONE, |_, _| Vec3::ONE);
        assert!(gain.iter().all(|g| *g == Vec3::ZERO), "a white arena flared as the move began");
    }

    #[test]
    fn the_third_camera_draws_between_the_scene_and_what_bends_it() {
        let mut world = World::new();
        let third = world.spawn(third_camera(Handle::default())).id();
        let bent = world.spawn(crate::bend_layer::second_camera(Handle::default())).id();
        let camera = world.get::<Camera>(third).expect("a camera");
        assert!(camera.order > crate::bend_layer::SCENE_ORDER && camera.order < world.get::<Camera>(bent).expect("a camera").order);
        assert!(matches!(camera.clear_color, ClearColorConfig::None) && !camera.is_active, "nothing cleared; asleep");
        assert!(matches!(world.get::<Camera3d>(third).expect("3d").depth_load_op, Camera3dDepthLoadOp::Load));
        assert_eq!(world.get::<RenderLayers>(third), Some(&RenderLayers::layer(SCREEN_LAYER)));
        assert!(world.get::<Hdr>(third).is_some() && *world.get::<Msaa>(third).expect("msaa") == Msaa::Off);
        assert_eq!(TO_SCREEN_BETWEEN, (Node3d::StartMainPass, Node3d::MainOpaquePass));
        assert_eq!(TO_LIGHT_BETWEEN, (Node3d::MainTransparentPass, Node3d::EndMainPass));
    }

    #[test]
    fn the_screens_glow_is_the_last_cameras_while_diamond_parts_show() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let scene = world.spawn((SceneCamera, Tonemapping::None, Bloom { intensity: 0.08, ..Bloom::NATURAL }, Fxaa::default())).id();
        let third = world.spawn(third_camera(Handle::default())).id();
        let awake = |world: &mut World, awake: bool, effects: bool| {
            world.get_mut::<Camera>(third).expect("a camera").is_active = awake;
            world.run_system_once_with(lend, effects).expect("runs");
        };
        let glow = |world: &World, e: Entity| (world.get::<Bloom>(e).map(|b| b.intensity), world.get::<Fxaa>(e).is_some());
        awake(&mut world, true, true);
        assert_eq!((glow(&world, scene), glow(&world, third)), ((None, false), (Some(0.08), true)));
        awake(&mut world, false, true);
        assert_eq!((glow(&world, scene), glow(&world, third)), ((Some(0.08), true), (None, false)));
        awake(&mut world, true, true);
        world.entity_mut(scene).remove::<(Bloom, Fxaa)>(); // (what Settings K does: presentation::effects)
        awake(&mut world, true, false);
        assert_eq!((glow(&world, scene), glow(&world, third)), ((None, false), (None, false)));
    }
}
