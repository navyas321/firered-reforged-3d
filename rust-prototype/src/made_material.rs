//! A particle whose picture is a mask between two colours (made_move.rs, `second`): the first where the picture is light, the
//! second where it is dark, see-through by its own alpha, laid over the scene or added to it. Brilliant Diamond's materials
//! name this mix (first times the picture plus second times one less the picture); for Let's Go's it is what their two-channel
//! masks suggest, not read.
use bevy::asset::uuid_handle;
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};

const SHADER: Handle<Shader> = uuid_handle!("2f8a6d51-7c34-4b0e-9d18-5a63c2e91b47");

const WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput

struct Particle { first: vec4<f32>, second: vec4<f32>, cell: vec4<f32>, added: vec4<f32> };
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: Particle;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = textureSample(picture, picture_sampler, in.uv * p.cell.zw + p.cell.xy);
    let colour = mix(p.second.rgb, p.first.rgb, t.rgb);
    let alpha = clamp(t.a * p.first.a, 0.0, 1.0);
    // An added picture is given multiplied by its own alpha, with none to cover what is behind.
    if (p.added.x > 0.5) {
        return vec4<f32>(colour * alpha, 0.0);
    }
    return vec4<f32>(colour, alpha);
}
"#;

#[derive(Clone, Debug, ShaderType)]
pub(super) struct Particle {
    pub first: Vec4,
    pub second: Vec4,
    /// The cell's corner and size in the picture.
    pub cell: Vec4,
    /// x above a half: added.
    pub added: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct TwoColour {
    #[uniform(0)]
    pub particle: Particle,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl Material for TwoColour {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.particle.added.x > 0.5 { AlphaMode::Add } else { AlphaMode::Blend }
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "made_two_colour.wgsl"));
}

pub(super) fn plugin() -> MaterialPlugin<TwoColour> {
    MaterialPlugin::<TwoColour>::default()
}
