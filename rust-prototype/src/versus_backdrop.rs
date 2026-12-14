//! The versus shot's backdrop ("would like to battle!"): Let's Go's composition in FireRed's fire colours (design/TRAINER-INTRO-REDESIGN.md).
//! Three layers of straight horizontal streaks drift left, nothing turns; one still band of light at the challenger's knees, a cream core in an
//! orange halo, brightest behind the challenger; dark ember above and below, deep red near the band. Drawn per pixel by a shader on one
//! rectangle that stands in front of the stage camera (so it has no resolution to run out of): no picture file, no texture.
//! The first half second is a whoosh (the streaks five times as fast and 2.6 times as long, easing out); then it is calm, because the line waits
//! for a button.
use super::ui_tokens;
use bevy::asset::uuid_handle;
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

const SHADER: Handle<Shader> = uuid_handle!("7c1d3e52-9a46-4f0b-b8d2-3e65a1f40c97");

/// The rest speeds of the three layers, in picture widths a second, far, mid and near.
pub(super) const REST_SPEED: [f32; 3] = [0.03, 0.06, 0.125];
/// How long the entry's whoosh takes to ease out (seconds): the speeds are `1 + 4 exp(-t / EASE)` times the rest speed.
const EASE: f32 = 0.12;

/// How far the three layers have travelled `t` seconds into the shot, in picture widths: the integral of the speeds
/// (`REST_SPEED * (1 + 4 exp(-t / EASE))`), so the streaks never jump.
pub(super) fn travel(t: f32) -> [f32; 3] {
    let t = t.max(0.);
    let extra = 4. * EASE * (1. - (-t / EASE).exp());
    REST_SPEED.map(|s| s * (t + extra))
}

/// How much longer the streaks are `t` seconds into the shot (2.6 at the start, 1 at rest).
pub(super) fn stretch(t: f32) -> f32 {
    1. + 1.6 * (-t.max(0.) / EASE).exp()
}

pub(crate) const WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput

// far, mid, near travel (in picture heights), the entry's stretch
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: vec4<f32>;
// the challenger's knees x and y in the picture, the aspect, the glow
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> f: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> ember: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> deep: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> fire: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> orange: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> warm: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> cream: vec4<f32>;

fn hash(n: f32) -> f32 {
    return fract(sin(n * 127.1) * 43758.5453);
}

fn hash2(a: f32, b: f32) -> f32 {
    return hash(a * 1.0 + b * 57.0 + 3.1);
}

// One layer of straight streaks in lanes `lane` of the height tall; returns (opacity, heat). Cells `cell` heights long, each a streak
// that tapers at both ends; `fill` is how many cells hold one.
fn layer(q: vec2<f32>, lane: f32, cell: f32, travel: f32, fill: f32, seed: f32) -> vec2<f32> {
    let row = floor(q.y / lane);
    let r = hash(row + seed);
    let x = (q.x + travel) / (cell * (0.6 + 0.8 * r)) + r * 17.0;
    let id = floor(x);
    let k = hash2(row + seed, id);
    let len = min((0.35 + 0.6 * k) * p.w, 0.97);
    let along = pow(max(sin(clamp(fract(x) / len, 0.0, 1.0) * 3.14159), 0.0), 0.6);
    let half = 0.12 + 0.3 * hash2(id, row + seed);
    let aa = fwidth(q.y / lane);
    let across = 1.0 - smoothstep(half - aa, half + aa, abs(fract(q.y / lane) - 0.5));
    return vec2<f32>(along * across * step(1.0 - fill, hash2(id + 3.0, row + seed)), k);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let q = vec2<f32>(uv.x * f.z, uv.y);
    let dist = abs(uv.y - f.y);
    // Brightest behind the challenger, about a third of it at RED.
    let side = exp(-pow((uv.x - f.x) / 0.55, 2.0));
    let near = exp(-dist * 4.0);
    // The ground: dark ember at the top and the bottom, deep red near the band.
    var col = mix(deep.rgb * 1.25, ember.rgb, clamp(dist / 0.5, 0.0, 1.0));
    // The halo of the band.
    let halo = exp(-pow(dist / 0.16, 2.0)) * (0.35 + 0.65 * side) * f.w;
    col = mix(col, orange.rgb, clamp(halo * 0.85, 0.0, 1.0));
    // Far, mid and near streaks, denser near the band.
    let far = layer(q, 1.0 / 110.0, 0.35, p.x, 0.35 + 0.45 * near, 11.0);
    col = mix(col, fire.rgb, far.x * (0.22 + 0.23 * far.y));
    let mid = layer(q, 1.0 / 80.0, 0.6, p.y, 0.35 + 0.45 * near, 37.0);
    col = mix(col, mix(fire.rgb, orange.rgb, mid.y), mid.x * (0.40 + 0.35 * mid.y));
    let nr = layer(q, 1.0 / 48.0, 1.1, p.z, 0.35 + 0.45 * near, 71.0);
    col = mix(col, mix(orange.rgb, warm.rgb, nr.y), nr.x * (0.60 + 0.35 * nr.y));
    // The cream core of the band.
    let core = exp(-pow(dist / 0.028, 2.0)) * (0.3 + 0.7 * side);
    col = mix(col, cream.rgb, clamp(core, 0.0, 1.0) * f.w);
    return vec4<f32>(col, 1.0);
}
"#;

/// The backdrop's material: numbers and the fire colours, no texture.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct VersusMaterial {
    #[uniform(0)]
    p: Vec4,
    #[uniform(1)]
    f: Vec4,
    #[uniform(2)]
    ember: Vec4,
    #[uniform(3)]
    deep: Vec4,
    #[uniform(4)]
    fire: Vec4,
    #[uniform(5)]
    orange: Vec4,
    #[uniform(6)]
    warm: Vec4,
    #[uniform(7)]
    cream: Vec4,
}

impl Material for VersusMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// A colour as the shader takes it (linear).
fn linear(c: Color) -> Vec4 {
    let l = LinearRgba::from(c);
    Vec4::new(l.red, l.green, l.blue, 1.)
}

impl VersusMaterial {
    pub(super) fn new() -> Self {
        Self {
            p: Vec4::new(0., 0., 0., 1.),
            f: Vec4::new(0.74, 0.56, 16. / 9., 1.),
            ember: linear(ui_tokens::START_EMBER),
            deep: linear(ui_tokens::START_DEEP_RED),
            fire: linear(ui_tokens::START_FIRE_RED),
            orange: linear(ui_tokens::START_ORANGE),
            warm: linear(ui_tokens::START_WARM_LIGHT),
            cream: linear(ui_tokens::START_CREAM),
        }
    }
    /// The picture `t` seconds into the versus shot, for a picture `aspect` wide to its height, the challenger's knees at (`knees_x`, `knees_y`).
    pub(super) fn show(&mut self, t: f32, aspect: f32, knees: (f32, f32)) {
        let d = travel(t);
        // (Travel is in picture widths; the shader's x runs in picture heights.)
        self.p = Vec4::new(d[0] * aspect, d[1] * aspect, d[2] * aspect, stretch(t));
        self.f = Vec4::new(knees.0, knees.1, aspect, 1.);
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "versus_backdrop.wgsl"));
}

pub(super) fn plugin() -> MaterialPlugin<VersusMaterial> {
    MaterialPlugin::<VersusMaterial>::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The design's one test: after the entry's half second the three layers drift at 0.03, 0.06 and 0.125 picture widths a second (within a
    /// tenth), and never faster than 0.65 at any moment; and the streaks are 2.6 times as long at the start and plain at rest.
    #[test]
    fn the_streaks_drift_at_the_designs_speeds_and_the_entry_is_the_only_whoosh() {
        let speed = |t: f32, i: usize| (travel(t + 0.005)[i] - travel(t - 0.005)[i]) / 0.01;
        for i in 0..3 {
            for t in [0.5_f32, 1., 2., 5.] {
                let s = speed(t, i);
                assert!((s - REST_SPEED[i]).abs() <= 0.10 * REST_SPEED[i], "layer {i} at {t}s: {s}");
            }
            let mut t = 0.01;
            while t < 6. {
                assert!(speed(t, i) <= 0.65, "layer {i} at {t}s: {}", speed(t, i));
                t += 0.01;
            }
        }
        assert!((stretch(0.) - 2.6).abs() < 1e-4 && (stretch(3.) - 1.).abs() < 0.001);
        assert!(travel(0.).iter().all(|d| *d == 0.), "it starts where it is");
    }
}
