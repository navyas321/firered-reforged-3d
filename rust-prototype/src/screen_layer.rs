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
use bevy::render::render_resource::binding_types::sampler;
use bevy::render::render_resource::{BindGroupEntries, BindGroupEntry, BindGroupLayout, BindGroupLayoutEntries, BindingResource, CachedRenderPipelineId, ColorTargetState, ColorWrites,
    Extent3d, FilterMode, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderStages, TextureDescriptor, TextureDimension, TextureSampleType, TextureUsages, TextureView};
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{Hdr, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use std::sync::atomic::{AtomicBool, Ordering};

/// The standing glow of a Brilliant Diamond battle (D-2335): what passes this screen value, each colour alone.
pub(crate) const GLOW_OVER: f32 = 0.95;
/// Its four taps each way, in the level's own pixels, and what each weighs (the game's own; the inner weight a reading).
pub(crate) const GLOW_TAPS: [(f32, f32); 2] = [(0.6078, 0.3672), (2.2183, 0.1328)];
/// What each of the five levels weighs when it is added back.
pub(crate) const GLOW_LEVELS: [f32; 5] = [0.25, 0.5, 1., 2., 4.];

/// The mirror of the standing glow's passes: the same sum on the CPU.
#[cfg(test)]
pub(super) mod glow_mirror {
    use super::{GLOW_LEVELS, GLOW_OVER, GLOW_TAPS};
    use bevy::prelude::Vec3;

    #[derive(Clone)]
    pub(crate) struct Picture {
        pub width: usize,
        pub height: usize,
        pub at: Vec<Vec3>,
    }

    impl Picture {
        /// A linear sample at `uv`, the edge held.
        fn sample(&self, u: f32, v: f32) -> Vec3 {
            let (x, y) = (u * self.width as f32 - 0.5, v * self.height as f32 - 0.5);
            let (x0, y0) = (x.floor(), y.floor());
            let held = |x: f32, y: f32| self.at[(y.max(0.) as usize).min(self.height - 1) * self.width + (x.max(0.) as usize).min(self.width - 1)];
            let (fx, fy) = (x - x0, y - y0);
            held(x0, y0).lerp(held(x0 + 1., y0), fx).lerp(held(x0, y0 + 1.).lerp(held(x0 + 1., y0 + 1.), fx), fy)
        }

        fn draw(width: usize, height: usize, f: impl Fn(f32, f32) -> Vec3) -> Picture {
            let at = (0..width * height).map(|i| f(((i % width) as f32 + 0.5) / width as f32, ((i / width) as f32 + 0.5) / height as f32)).collect();
            Picture { width, height, at }
        }

        /// A quarter of the size each way, four taps a pixel of the picture apart.
        fn quarter(&self) -> Picture {
            let (dx, dy) = (1. / self.width as f32, 1. / self.height as f32);
            Picture::draw(self.width.div_ceil(4), self.height.div_ceil(4), |u, v| {
                [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].iter().map(|(a, b)| self.sample(u + a * dx, v + b * dy)).sum::<Vec3>() * 0.25
            })
        }

        fn blurred(&self, dx: f32, dy: f32) -> Picture {
            let (dx, dy) = (dx / self.width as f32, dy / self.height as f32);
            Picture::draw(self.width, self.height, |u, v| {
                GLOW_TAPS.iter().map(|(at, share)| (self.sample(u + dx * at, v + dy * at) + self.sample(u - dx * at, v - dy * at)) * *share).sum()
            })
        }
    }

    /// `after` (with the parts) and what the standing glow adds to it; only what the parts bring past the threshold glows.
    pub(crate) fn standing_glow(before: &Picture, after: &Picture) -> Picture {
        let (was, is) = (before.quarter(), after.quarter());
        let over = |v: Vec3| (v - Vec3::splat(GLOW_OVER)).max(Vec3::ZERO);
        let mut level = Picture { width: is.width, height: is.height, at: is.at.iter().zip(&was.at).map(|(a, b)| (over(*a) - over(*b)).max(Vec3::ZERO)).collect() };
        let mut levels = Vec::new();
        for k in 0..GLOW_LEVELS.len() {
            if k > 0 {
                let from = level;
                level = Picture::draw((from.width / 2).max(1), (from.height / 2).max(1), |u, v| from.sample(u, v));
            }
            level = level.blurred(1., 0.).blurred(0., 1.);
            levels.push(level.clone());
        }
        let mut out = after.clone();
        for (i, at) in out.at.iter_mut().enumerate() {
            let (u, v) = (((i % after.width) as f32 + 0.5) / after.width as f32, ((i / after.width) as f32 + 0.5) / after.height as f32);
            *at += levels.iter().zip(GLOW_LEVELS).map(|(l, share)| l.sample(u, v) * share).sum::<Vec3>();
        }
        out
    }
}

/// The layer the Diamond parts are on: only the third camera sees it, and it sees nothing else.
pub(super) const SCREEN_LAYER: usize = 41;

/// The layer of the cards that lie over the Pokemon (draw type 1): a camera after the glow sees it, so they do not feed it.
pub(super) const FRONT_LAYER: usize = 42;

/// The layer a Diamond part is drawn on: a card of the screen that is not behind the Pokemon lies over everything.
pub(super) fn layer_of(view: bool, behind: bool) -> usize {
    if view && !behind { FRONT_LAYER } else { SCREEN_LAYER }
}

/// The third camera and the fourth (`front`); `glow`: whether its parts take the battle's standing glow (the third's, not while
/// Settings K is off).
#[derive(Component, Clone, Copy, ExtractComponent)]
pub(super) struct DrawsScreenValues {
    glow: bool,
    front: bool,
}

/// A part whose colours are screen values and whose blend is the game's own on them.
#[derive(Component, Clone, Copy)]
pub(super) struct MadeScreen;

/// The third camera on the scene picture `target`: after the scene's, ahead of what bends it (`bend_layer::second_camera`),
/// nothing cleared, the scene's depth, asleep while no Diamond part shows.
pub(super) fn third_camera(target: Handle<Image>) -> impl Bundle {
    (
        DrawsScreenValues { glow: true, front: false },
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

/// The fourth camera: as the third, after it, seeing the cards over the Pokemon alone, with no glow of theirs.
pub(super) fn front_camera(target: Handle<Image>) -> impl Bundle {
    (
        DrawsScreenValues { glow: false, front: true },
        Camera3d { depth_load_op: Camera3dDepthLoadOp::Load, ..default() },
        Camera { target: RenderTarget::Image(target.into()), order: super::bend_layer::SCENE_ORDER + 2, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        Projection::default(),
        Msaa::Off,
        Tonemapping::None,
        Hdr,
        RenderLayers::layer(FRONT_LAYER),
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

/// A quarter of the size, four taps.
pub(crate) const GLOW_QUARTER_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = 1.0 / vec2<f32>(textureDimensions(picture));
    var c = textureSampleLevel(picture, soft, in.uv + vec2<f32>(-d.x, -d.y), 0.0);
    c += textureSampleLevel(picture, soft, in.uv + vec2<f32>(d.x, -d.y), 0.0);
    c += textureSampleLevel(picture, soft, in.uv + vec2<f32>(-d.x, d.y), 0.0);
    c += textureSampleLevel(picture, soft, in.uv + vec2<f32>(d.x, d.y), 0.0);
    return c * 0.25;
}
"#;

/// What the parts bring past 0.95: the quarter with them (`picture`) less the quarter without (`without`).
pub(crate) const GLOW_OVER_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var without: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let is = max(textureSampleLevel(picture, soft, in.uv, 0.0).rgb - vec3<f32>(0.95), vec3<f32>(0.0));
    let was = max(textureSampleLevel(without, soft, in.uv, 0.0).rgb - vec3<f32>(0.95), vec3<f32>(0.0));
    return vec4<f32>(max(is - was, vec3<f32>(0.0)), 1.0);
}
"#;

/// Half the size: one linear sample.
pub(crate) const GLOW_HALF_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(picture, soft, in.uv, 0.0);
}
"#;

pub(crate) const GLOW_ACROSS_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = vec2<f32>(1.0 / f32(textureDimensions(picture).x), 0.0);
    var c = (textureSampleLevel(picture, soft, in.uv + d * 0.6078, 0.0) + textureSampleLevel(picture, soft, in.uv - d * 0.6078, 0.0)) * 0.3672;
    c += (textureSampleLevel(picture, soft, in.uv + d * 2.2183, 0.0) + textureSampleLevel(picture, soft, in.uv - d * 2.2183, 0.0)) * 0.1328;
    return c;
}
"#;

pub(crate) const GLOW_DOWN_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = vec2<f32>(0.0, 1.0 / f32(textureDimensions(picture).y));
    var c = (textureSampleLevel(picture, soft, in.uv + d * 0.6078, 0.0) + textureSampleLevel(picture, soft, in.uv - d * 0.6078, 0.0)) * 0.3672;
    c += (textureSampleLevel(picture, soft, in.uv + d * 2.2183, 0.0) + textureSampleLevel(picture, soft, in.uv - d * 2.2183, 0.0)) * 0.1328;
    return c;
}
"#;

/// The picture with the five levels added back.
pub(crate) const GLOW_ADD_WGSL: &str = r#"
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
@group(0) @binding(0) var soft: sampler;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var level1: texture_2d<f32>;
@group(0) @binding(3) var level2: texture_2d<f32>;
@group(0) @binding(4) var level3: texture_2d<f32>;
@group(0) @binding(5) var level4: texture_2d<f32>;
@group(0) @binding(6) var level5: texture_2d<f32>;
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(picture, soft, in.uv, 0.0);
    var glow = textureSampleLevel(level1, soft, in.uv, 0.0).rgb * 0.25;
    glow += textureSampleLevel(level2, soft, in.uv, 0.0).rgb * 0.5;
    glow += textureSampleLevel(level3, soft, in.uv, 0.0).rgb;
    glow += textureSampleLevel(level4, soft, in.uv, 0.0).rgb * 2.0;
    glow += textureSampleLevel(level5, soft, in.uv, 0.0).rgb * 4.0;
    return vec4<f32>(c.rgb + glow, c.a);
}
"#;

const TO_SCREEN_SHADER: Handle<Shader> = uuid_handle!("7a0c3b52-1d94-4e68-b0af-2c6d9e81f4a3");
const TO_LIGHT_SHADER: Handle<Shader> = uuid_handle!("e1f74d09-8b36-4a2c-95d1-3a0b7c5e62f8");
/// The standing glow's passes, in their pipelines' order: (shader, its source, its name, how many pictures it reads).
const GLOW_SHADERS: [(Handle<Shader>, &str, &str, u32); 6] = [
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a1"), GLOW_QUARTER_WGSL, "made_standing_quarter.wgsl", 1),
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a2"), GLOW_OVER_WGSL, "made_standing_over.wgsl", 2),
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a3"), GLOW_HALF_WGSL, "made_standing_half.wgsl", 1),
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a4"), GLOW_ACROSS_WGSL, "made_standing_across.wgsl", 1),
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a5"), GLOW_DOWN_WGSL, "made_standing_down.wgsl", 1),
    (uuid_handle!("5b1f0a9e-2c47-4f0d-9a86-1e3c7d20b4a6"), GLOW_ADD_WGSL, "made_standing_add.wgsl", 6),
];

fn shaders(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(TO_SCREEN_SHADER.id(), Shader::from_wgsl(TO_SCREEN_WGSL, "made_to_screen.wgsl"));
    let _ = shaders.insert(TO_LIGHT_SHADER.id(), Shader::from_wgsl(TO_LIGHT_WGSL, "made_to_light.wgsl"));
    for (handle, source, name, _) in GLOW_SHADERS {
        let _ = shaders.insert(handle.id(), Shader::from_wgsl(source, name));
    }
}

/// The two passes' pipelines, both asked for at startup.
#[derive(Resource)]
struct ScreenPipelines {
    layout: BindGroupLayout,
    to_screen: CachedRenderPipelineId,
    to_light: CachedRenderPipelineId,
    soft: Sampler,
    glow: Vec<(BindGroupLayout, CachedRenderPipelineId)>,
}

/// The standing glow's own pictures for a view: the quarter without the parts, the quarter with them, and each level with the
/// picture its blur passes through.
#[derive(Component)]
struct GlowPictures {
    without: CachedTexture,
    with: CachedTexture,
    levels: Vec<[CachedTexture; 2]>,
}

fn glow_pictures(mut commands: Commands, mut cache: ResMut<TextureCache>, device: Res<RenderDevice>, views: Query<(Entity, &ViewTarget, &DrawsScreenValues)>) {
    for (entity, view, third) in &views {
        if !third.glow {
            commands.entity(entity).remove::<GlowPictures>();
            continue;
        }
        let whole = view.main_texture().size();
        let mut make = |label: &'static str, width: u32, height: u32| {
            cache.get(&device, TextureDescriptor {
                label: Some(label),
                size: Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: ViewTarget::TEXTURE_FORMAT_HDR,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let quarter = (whole.width.div_ceil(4), whole.height.div_ceil(4));
        let without = make("made_standing_without", quarter.0, quarter.1);
        let with = make("made_standing_with", quarter.0, quarter.1);
        let mut size = quarter;
        let levels = (0..GLOW_LEVELS.len())
            .map(|k| {
                if k > 0 {
                    size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
                }
                [make("made_standing_level", size.0, size.1), make("made_standing_blur", size.0, size.1)]
            })
            .collect();
        commands.entity(entity).try_insert(GlowPictures { without, with, levels });
    }
}

/// One pass of the glow: `from` read by the pipeline `which`, drawn over the whole of `to`.
fn glow_pass(context: &mut RenderContext, cache: &PipelineCache, pipelines: &ScreenPipelines, which: usize, from: &[&TextureView], to: &TextureView) {
    let (layout, id) = &pipelines.glow[which];
    let Some(pipeline) = cache.get_render_pipeline(*id) else { return };
    let mut entries = vec![BindGroupEntry { binding: 0, resource: BindingResource::Sampler(&pipelines.soft) }];
    entries.extend(from.iter().enumerate().map(|(i, view)| BindGroupEntry { binding: i as u32 + 1, resource: BindingResource::TextureView(view) }));
    let bind = context.render_device().create_bind_group("made_standing", layout, &entries);
    let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("made_standing"),
        color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.draw(0..3, 0..1);
}

/// Whether the first pass drew in this frame: the last one draws only then, so a picture is never left half turned.
#[derive(Resource, Default)]
struct Turned(AtomicBool);

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, fullscreen: Res<FullscreenShader>, cache: Res<PipelineCache>) {
    let layout = device.create_bind_group_layout("made_screen_layout", &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_2d(TextureSampleType::Float { filterable: false })));
    let queue = |layout: &BindGroupLayout, shader: Handle<Shader>, label: &'static str| {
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
    let (to_screen, to_light) = (queue(&layout, TO_SCREEN_SHADER, "made_to_screen"), queue(&layout, TO_LIGHT_SHADER, "made_to_light"));
    let glow = GLOW_SHADERS
        .map(|(shader, _, name, reads)| {
            let mut entries = vec![sampler(SamplerBindingType::Filtering).build(0, ShaderStages::FRAGMENT)];
            entries.extend((0..reads).map(|i| texture_2d(TextureSampleType::Float { filterable: true }).build(i + 1, ShaderStages::FRAGMENT)));
            let own = device.create_bind_group_layout(name, &entries);
            let id = queue(&own, shader, name);
            (own, id)
        })
        .into_iter()
        .collect();
    let soft = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
    commands.insert_resource(ScreenPipelines { layout, to_screen, to_light, soft, glow });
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

/// The standing glow, between the parts and the turn back.
#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct Glow;

/// Where the two passes stand in the third camera's frame.
const TO_SCREEN_BETWEEN: (Node3d, Node3d) = (Node3d::StartMainPass, Node3d::MainOpaquePass);
const TO_LIGHT_BETWEEN: (Node3d, Node3d) = (Node3d::MainTransparentPass, Node3d::EndMainPass);

#[derive(Default)]
struct ToScreenNode;

impl ViewNode for ToScreenNode {
    type ViewQuery = (&'static ViewTarget, &'static DrawsScreenValues, Option<&'static GlowPictures>);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (view, _, glow): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let (pipelines, cache) = (world.resource::<ScreenPipelines>(), world.resource::<PipelineCache>());
        // Both, or neither: the picture is turned only where it can be turned back.
        let (Some(first), Some(_)) = (cache.get_render_pipeline(pipelines.to_screen), cache.get_render_pipeline(pipelines.to_light)) else { return Ok(()) };
        turn(context, view, pipelines, first, "made_to_screen");
        if let Some(glow) = glow {
            glow_pass(context, cache, pipelines, 0, &[view.main_texture_view()], &glow.without.default_view);
        }
        world.resource::<Turned>().0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Default)]
struct GlowNode;

impl ViewNode for GlowNode {
    type ViewQuery = (&'static ViewTarget, &'static GlowPictures);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (view, glow): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let (pipelines, cache) = (world.resource::<ScreenPipelines>(), world.resource::<PipelineCache>());
        // Only over a picture in screen values, and only with every pass ready.
        if !world.resource::<Turned>().0.load(Ordering::SeqCst) || pipelines.glow.iter().any(|(_, id)| cache.get_render_pipeline(*id).is_none()) {
            return Ok(());
        }
        glow_pass(context, cache, pipelines, 0, &[view.main_texture_view()], &glow.with.default_view);
        glow_pass(context, cache, pipelines, 1, &[&glow.with.default_view, &glow.without.default_view], &glow.levels[0][0].default_view);
        for (k, [level, blur]) in glow.levels.iter().enumerate() {
            if k > 0 {
                glow_pass(context, cache, pipelines, 2, &[&glow.levels[k - 1][0].default_view], &level.default_view);
            }
            glow_pass(context, cache, pipelines, 3, &[&level.default_view], &blur.default_view);
            glow_pass(context, cache, pipelines, 4, &[&blur.default_view], &level.default_view);
        }
        let over = view.post_process_write();
        let mut from = vec![over.source];
        from.extend(glow.levels.iter().map(|[level, _]| &level.default_view));
        glow_pass(context, cache, pipelines, 5, &from, over.destination);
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
    c.entity(scene).with_child(front_camera(target.0.clone()));
}

/// The third and fourth cameras look as the scene camera does (its children: only the lens is copied); each is awake while a
/// Diamond part of its layer shows.
fn follow(
    lens: Query<&Projection, (With<SceneCamera>, Without<DrawsScreenValues>)>,
    mut own: Query<(&mut Projection, &mut Camera, &RenderLayers), With<DrawsScreenValues>>,
    parts: Query<(&Visibility, &RenderLayers), With<MadeScreen>>,
) {
    let Ok(lens) = lens.single() else { return };
    for (mut projection, mut camera, layer) in &mut own {
        let awake = parts.iter().any(|(v, on)| *v != Visibility::Hidden && on == layer);
        if camera.is_active != awake {
            camera.is_active = awake;
        }
        if awake {
            *projection = lens.clone();
        }
    }
}

/// The screen's glow, edge smoothing and tone curve stand on the last camera to draw the parts: the fourth while it is awake, else
/// the third, else the scene camera; on none of the Diamond cameras while Settings K is off.
fn lend(
    In(effects): In<bool>,
    scene: Query<(Entity, Option<&Bloom>, Option<&Fxaa>, &Tonemapping), (With<SceneCamera>, Without<DrawsScreenValues>)>,
    own: Query<(Entity, &Camera, Option<&Bloom>, Option<&Fxaa>, &Tonemapping, &DrawsScreenValues)>,
    mut c: Commands,
) {
    let Ok((scene, scene_bloom, scene_fxaa, scene_tone)) = scene.single() else { return };
    let mut holders = vec![(scene, scene_bloom, scene_fxaa, *scene_tone)];
    // (the last awake of them by its place in the frame)
    let mut last = (scene, 0);
    for (entity, camera, bloom, fxaa, tone, draws) in &own {
        holders.push((entity, bloom, fxaa, *tone));
        let place = 1 + u8::from(draws.front);
        if camera.is_active && place > last.1 {
            last = (entity, place);
        }
        if !draws.front && draws.glow != effects {
            c.entity(entity).try_insert(DrawsScreenValues { glow: effects, front: false });
        }
    }
    if !effects {
        for (entity, ..) in &own {
            c.entity(entity).remove::<(Bloom, Fxaa)>().try_insert(Tonemapping::None);
        }
        return;
    }
    let to = last.0;
    let there = holders.iter().find(|h| h.0 == to).map_or(Tonemapping::None, |h| h.3);
    for (from, bloom, fxaa, tone) in holders {
        if from == to {
            continue;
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
                .add_systems(Render, glow_pictures.in_set(RenderSystems::PrepareResources))
                .add_render_graph_node::<ViewNodeRunner<ToScreenNode>>(Core3d, ToScreen)
                .add_render_graph_node::<ViewNodeRunner<GlowNode>>(Core3d, Glow)
                .add_render_graph_node::<ViewNodeRunner<ToLightNode>>(Core3d, ToLight)
                .add_render_graph_edges(Core3d, (TO_SCREEN_BETWEEN.0, ToScreen, TO_SCREEN_BETWEEN.1))
                .add_render_graph_edges(Core3d, (TO_LIGHT_BETWEEN.0, Glow, ToLight, TO_LIGHT_BETWEEN.1));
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

    /// D-2340: a card of draw type 1 is drawn by a camera of its own after the standing glow, so it takes and gives none of it.
    #[test]
    fn a_card_over_the_pokemon_is_drawn_after_the_glow() {
        assert_eq!((layer_of(true, false), layer_of(true, true), layer_of(false, false)), (FRONT_LAYER, SCREEN_LAYER, SCREEN_LAYER));
        let mut world = World::new();
        let third = world.spawn(third_camera(Handle::default())).id();
        let front = world.spawn(front_camera(Handle::default())).id();
        let bent = world.spawn(crate::bend_layer::second_camera(Handle::default())).id();
        let order = |e: Entity| world.get::<Camera>(e).expect("a camera").order;
        assert!(order(third) < order(front) && order(front) < order(bent) && order(bent) < 0);
        assert!(!world.get::<DrawsScreenValues>(front).expect("screen values").glow);
        assert_eq!(world.get::<RenderLayers>(front), Some(&RenderLayers::layer(FRONT_LAYER)));
        // (the screen's own glow and tone curve go with the last camera to draw)
        use bevy::ecs::system::RunSystemOnce;
        world.spawn((SceneCamera, Tonemapping::None, Bloom { intensity: 0.08, ..Bloom::NATURAL }, Fxaa::default()));
        for camera in [third, front] {
            world.get_mut::<Camera>(camera).expect("a camera").is_active = true;
        }
        world.run_system_once_with(lend, true).expect("runs");
        assert!(world.get::<Bloom>(front).is_some() && world.get::<Fxaa>(front).is_some() && world.get::<Bloom>(third).is_none());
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
