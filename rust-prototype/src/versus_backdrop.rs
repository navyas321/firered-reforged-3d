//! The versus shot's backdrop (design TRAINER-INTRO-REDESIGN, 0.17.2): Let's Go shows the two trainers against thin, straight, horizontal
//! streaks with one band of light behind the challenger, in FireRed's fire colours here. It is one rectangle in front of the stage's
//! camera, drawn by a small shader (no picture file, no sphere, nothing turns). Three layers of streaks drift toward the player at their
//! rest speeds; for the first half second they run faster and longer and ease out (`speeds`, `stretch`): that is the whoosh.
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

const SHADER: Handle<Shader> = uuid_handle!("6d1f3b84-92e7-4a0c-b5d8-3e71c04a9f12");

/// The rest speeds of the far, middle and near streaks, in picture widths a second.
pub const REST: [f32; 3] = [0.03, 0.06, 0.125];
/// How long the entry's rush takes to ease out (seconds): the speeds are `1 + 4 exp(-t / this)` times the rest speeds.
const EASE: f32 = 0.12;
/// How far up the picture the band of light stands (the challenger's knees; fraction of the height from the bottom).
pub const BAND: f32 = 0.5;

/// The streaks' speeds `t` seconds after the shot begins, in picture widths a second: five times the rest speed at the cut, the rest
/// speed once the rush has eased out (within a tenth of it from half a second on).
pub fn speeds(t: f32) -> [f32; 3] {
    let k = 1. + 4. * (-t.max(0.) / EASE).exp();
    REST.map(|s| s * k)
}

/// How far each layer has drifted `t` seconds after the shot begins, in picture widths: the integral of `speeds`.
pub fn offsets(t: f32) -> [f32; 3] {
    let t = t.max(0.);
    let extra = 4. * EASE * (1. - (-t / EASE).exp());
    REST.map(|s| s * (t + extra))
}

/// How much longer the streaks are `t` seconds after the shot begins (2.6 at the cut, 1 at rest).
pub fn stretch(t: f32) -> f32 {
    1. + 1.6 * (-t.max(0.) / EASE).exp()
}

const WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput

// the far, middle and near layers' drift (picture widths) and the streaks' stretch
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: vec4<f32>;
// the picture's aspect, the band's height from the bottom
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
    return fract(sin(a * 127.1 + b * 311.7) * 43758.5453);
}

// One layer of straight streaks: rows (lanes) of the picture's height, each row cut into streaks of its own lengths that
// drift sideways. x: how much of the pixel the streak covers, y: how hot (0 to 1) it is.
fn layer(q: vec2<f32>, lane: f32, cell: f32, travel: f32, fill: f32, seed: f32, stretch: f32) -> vec2<f32> {
    let row = floor(q.y / lane);
    let r = hash(row + seed);
    let x = (q.x + travel) / (cell * (0.6 + 0.8 * r)) + r * 17.0;
    let id = floor(x);
    let k = hash2(row + seed, id);
    let len = min((0.35 + 0.6 * k) * stretch, 0.97);
    let along = pow(max(sin(clamp(fract(x) / len, 0.0, 1.0) * 3.14159), 0.0), 0.6);
    let thick = 0.12 + 0.3 * hash2(id, row + seed);
    let aa = fwidth(q.y / lane);
    let across = 1.0 - smoothstep(thick - aa, thick + aa, abs(fract(q.y / lane) - 0.5));
    return vec2<f32>(along * across * step(1.0 - fill, hash2(id + 3.0, row + seed)), k);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let aspect = f.x;
    let up = 1.0 - in.uv.y;
    let q = vec2<f32>(in.uv.x * aspect, up);
    let dist = abs(up - f.y);
    // Brightest behind the challenger (the right), falling to a third at the player (the left).
    let lit = mix(0.33, 1.0, smoothstep(0.1, 0.75, in.uv.x));
    // The ground: dark ember at the top and the bottom, deep red near the band.
    var col = mix(deep.rgb * 1.25, ember.rgb, clamp(dist / 0.5, 0.0, 1.0));
    // The orange halo round the band.
    let halo = exp(-pow(dist / 0.16, 2.0)) * lit;
    col = mix(col, mix(fire.rgb, orange.rgb, 0.5), halo * 0.55);
    // Denser near the band.
    let near_band = 1.0 - smoothstep(0.0, 0.5, dist);
    let a1 = layer(q, 1.0 / 110.0, 0.35, p.x * aspect, mix(0.25, 0.7, near_band), 1.0, p.w);
    col = mix(col, fire.rgb, a1.x * (0.22 + 0.23 * a1.y));
    let a2 = layer(q, 1.0 / 80.0, 0.6, p.y * aspect, mix(0.25, 0.8, near_band), 2.0, p.w);
    col = mix(col, mix(fire.rgb, orange.rgb, a2.y), a2.x * (0.40 + 0.35 * a2.y));
    let a3 = layer(q, 1.0 / 48.0, 1.1, p.z * aspect, mix(0.2, 0.85, near_band), 3.0, p.w);
    col = mix(col, mix(orange.rgb, warm.rgb, a3.y), a3.x * (0.60 + 0.35 * a3.y));
    // The cream core of the band: 0.028 of the height thick.
    let aa = fwidth(dist) + 0.0005;
    let core = 1.0 - smoothstep(0.014, 0.014 + aa * 2.0, dist);
    col = mix(col, cream.rgb, core * lit);
    return vec4<f32>(col, 1.0);
}
"#;

/// The backdrop's picture: unlit, drawn by the shader above.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct VersusMaterial {
    #[uniform(0)]
    drift: Vec4,
    #[uniform(1)]
    frame: Vec4,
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

fn linear(c: Color) -> Vec4 {
    let l = LinearRgba::from(c);
    Vec4::new(l.red, l.green, l.blue, 1.)
}

impl VersusMaterial {
    pub(super) fn new() -> Self {
        use super::ui_tokens as t;
        Self {
            drift: Vec4::new(0., 0., 0., 1.),
            frame: Vec4::new(16. / 9., BAND, 0., 0.),
            ember: linear(t::START_EMBER),
            deep: linear(t::START_DEEP_RED),
            fire: linear(t::START_FIRE_RED),
            orange: linear(t::START_ORANGE),
            warm: linear(t::START_WARM_LIGHT),
            cream: linear(t::START_CREAM),
        }
    }
    /// The picture `t` seconds after the shot began, for a picture of this aspect.
    pub(super) fn show(&mut self, t: f32, aspect: f32) {
        let o = offsets(t);
        self.drift = Vec4::new(o[0], o[1], o[2], stretch(t));
        self.frame.x = aspect;
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "versus_backdrop.wgsl"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The streaks' speeds: at the cut a rush no faster than 0.65 of the width a second, and from half a second on the rest speeds
    /// (0.03, 0.06 and 0.125 of the width a second, within a tenth); the drift is their sum over the time.
    #[test]
    fn the_streaks_rush_in_and_settle_to_their_rest_speeds() {
        for s in speeds(0.) {
            assert!(s <= 0.65, "{s}");
        }
        for t in [0.5, 0.8, 1.5, 4.] {
            for (s, r) in speeds(t).iter().zip(REST) {
                assert!((s / r - 1.).abs() < 0.1, "at {t} s: {s} against {r}");
            }
        }
        let dt = 0.001;
        let mut sum = [0f32; 3];
        let mut t = 0.;
        while t < 2. {
            for (a, s) in sum.iter_mut().zip(speeds(t + dt / 2.)) {
                *a += s * dt;
            }
            t += dt;
        }
        for (a, b) in sum.iter().zip(offsets(2.)) {
            assert!((a - b).abs() < 0.002, "{a} against {b}");
        }
        assert!(stretch(0.) > 2.5 && (stretch(1.) - 1.).abs() < 0.01);
    }
}
