//! A battle's start over the field's picture (BL-3233), as Let's Go starts one (the owner's reference video, 1:18 to 1:22):
//! three POKe BALL rings stand over the picture in fire colours, the picture is pulled sideways into streaks, the screen goes to white, and the
//! white is drawn off to the right (or fades). The director (`battle_director::Fx`) says which piece is playing and how far
//! into it; this is one full-window node over the whole screen, drawn by a small shader that reads the scene's picture the way
//! the field poison's mosaic does (mosaic.rs), spawned only while a piece plays. It is the game's own drawing, no picture
//! file, and its colours are FireRed's fire colours from ui_tokens.rs, the same ones as the versus shot's speed lines.
use super::battle_director::{Director, Fx, FxParams};
use super::mosaic::MosaicMaterial;
use super::display::SceneTarget;
use super::ui_tokens;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::window::PrimaryWindow;

const SHADER: Handle<Shader> = uuid_handle!("2b7e5a91-4c3d-4e08-8f16-d95a0c7b3e24");

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

// grow, smear, white, wipe
@group(1) @binding(0) var<uniform> p: vec4<f32>;
// on the field's picture (1) or not, the window's aspect, seconds, how far the field has gone into the fire ramp
@group(1) @binding(1) var<uniform> f: vec4<f32>;
@group(1) @binding(2) var<uniform> deep: vec4<f32>;
@group(1) @binding(3) var<uniform> fire: vec4<f32>;
@group(1) @binding(4) var<uniform> orange: vec4<f32>;
@group(1) @binding(5) var<uniform> warm: vec4<f32>;
// the cream the screen fills with in place of pure white
@group(1) @binding(6) var<uniform> cream: vec4<f32>;
@group(1) @binding(7) var scene: texture_2d<f32>;
@group(1) @binding(8) var scene_sampler: sampler;

fn hash(n: f32) -> f32 {
    return fract(sin(n * 127.1) * 43758.5453);
}

// One POKe BALL drawn as lines: the ring, the band across its middle and the button on the band. `at` is in units of the
// window's height, so a ring is round at any shape of window.
fn ball(q: vec2<f32>, at: vec2<f32>, r: f32) -> f32 {
    let d = q - at;
    let dist = length(d);
    let w = max(r * 0.07, 0.004);
    let edge = w * 0.5;
    var a = 1.0 - smoothstep(edge, w, abs(dist - r));
    a = max(a, (1.0 - smoothstep(edge, w, abs(d.y))) * (1.0 - smoothstep(r - w, r, dist)));
    a = max(a, 1.0 - smoothstep(edge, w, abs(dist - r * 0.27)));
    return a;
}

// The three rings: one large at the left edge, one smaller above the middle, one smaller still below it; each grows a little.
fn rings(uv: vec2<f32>) -> f32 {
    let q = vec2<f32>(uv.x * f.y, uv.y);
    let g = 0.9 + 0.2 * p.x;
    var a = ball(q, vec2<f32>(0.03 * f.y, 0.52), 0.42 * g);
    a = max(a, ball(q, vec2<f32>(0.52 * f.y, 0.27), 0.21 * g));
    a = max(a, ball(q, vec2<f32>(0.60 * f.y, 0.74), 0.14 * g));
    return a * smoothstep(0.0, 0.1, p.x);
}

// The fire ramp of the opening, by how bright the picture is there: deep red, fire red, orange (the versus shot's colours).
fn fire_ramp(c: vec3<f32>) -> vec3<f32> {
    let lum = dot(c, vec3<f32>(0.30, 0.59, 0.11));
    var heat = mix(deep.rgb, fire.rgb, smoothstep(0.0, 0.45, lum));
    heat = mix(heat, orange.rgb, smoothstep(0.35, 0.8, lum));
    return heat * (0.55 + 0.75 * lum);
}

// The picture going from its own colours into the fire ramp (f.w) over the rings' part, one colour language from there on;
// the rings over it in the ramp's brightest colour from their first frame.
fn field_with_rings(uv: vec2<f32>) -> vec3<f32> {
    let own = textureSampleLevel(scene, scene_sampler, clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb;
    let base = mix(own, fire_ramp(own), f.w);
    // About 55 per cent opaque.
    let ring = fire_ramp(vec3<f32>(1.0));
    return mix(base, ring, rings(uv) * 0.55);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    if (f.x < 0.5) {
        // The stage is under it: cream (never pure white), drawn off to the right from its left edge when a wipe plays (a soft edge).
        var a = smoothstep(0.0, 1.0, p.z);
        if (p.w >= 0.0) {
            let e = mix(-0.15, 1.15, p.w);
            a = smoothstep(e - 0.15, e + 0.15, uv.x);
        }
        return vec4<f32>(cream.rgb, a);
    }
    // The smear: each row of the picture is averaged along its own stretch, so the field turns to horizontal streaks.
    let row = floor(uv.y * 64.0);
    let span = (p.y * p.y * 0.85 + p.y * 0.08) * (0.35 + 0.65 * hash(row));
    var sum = vec3<f32>(0.0);
    let taps = 28;
    for (var i = 0; i < taps; i = i + 1) {
        let k = f32(i) / f32(taps - 1) - 0.5;
        sum = sum + field_with_rings(vec2<f32>(uv.x + k * 2.0 * span, uv.y));
    }
    let avg = sum / f32(taps);
    // Fire red and orange already (field_with_rings), brightening to the warm light before the white.
    // (Each row has its own brightness, steady: it never re-rolls, so nothing flickers.)
    let streak = hash(row);
    var fired = mix(avg, warm.rgb * (0.7 + 0.5 * streak), pow(p.y, 2.5) * (0.35 + 0.65 * streak));
    // A band of cream light grows at 0.56 of the height (the versus shot's band at the challenger's knees), then swells to fill the screen.
    let band = exp(-pow((uv.y - 0.56) / (0.03 + 0.10 * p.y), 2.0) / 2.0);
    fired = mix(fired, cream.rgb, band * smoothstep(0.0, 0.6, p.y) * 0.9);
    return vec4<f32>(mix(fired, cream.rgb, smoothstep(0.0, 1.0, p.z)), 1.0);
}
"#;

/// The opening's picture: the field's scene with the rings and the smear, or the white over the stage.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct StartMaterial {
    #[uniform(0)]
    params: Vec4,
    #[uniform(1)]
    flags: Vec4,
    #[uniform(2)]
    deep: Vec4,
    #[uniform(3)]
    fire: Vec4,
    #[uniform(4)]
    orange: Vec4,
    #[uniform(5)]
    warm: Vec4,
    #[uniform(6)]
    cream: Vec4,
    #[texture(7)]
    #[sampler(8)]
    scene: Handle<Image>,
}

impl UiMaterial for StartMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// A fire colour as the shader takes it (linear, the way the scene's picture is read).
fn linear(c: Color) -> Vec4 {
    let l = LinearRgba::from(c);
    Vec4::new(l.red, l.green, l.blue, 1.)
}

impl StartMaterial {
    fn new(scene: Handle<Image>) -> Self {
        Self {
            params: Vec4::ZERO,
            flags: Vec4::ZERO,
            deep: linear(ui_tokens::START_DEEP_RED),
            fire: linear(ui_tokens::START_FIRE_RED),
            orange: linear(ui_tokens::START_ORANGE),
            warm: linear(ui_tokens::START_WARM_LIGHT),
            cream: linear(ui_tokens::START_CREAM),
            scene,
        }
    }
    /// The same material with values that draw nothing (no wipe playing, no white): for the warm-up only.
    fn dormant(scene: Handle<Image>) -> Self {
        Self { params: Vec4::new(0., 0., 0., -1.), ..Self::new(scene) }
    }
    fn show(&mut self, p: FxParams, aspect: f32, secs: f32) {
        self.params = Vec4::new(p.grow, p.smear, p.white, p.wipe);
        // (The rings' part runs `grow` from 0 to a half.)
        self.flags = Vec4::new(if p.field { 1. } else { 0. }, aspect, secs, (p.grow * 2.).clamp(0., 1.));
    }
}

/// Real seconds the warm-up nodes stay (the pipeline of a UI material is built the first time one is drawn, which can take
/// longer than a few frames).
const WARM_SECS: f32 = 5.;

/// Prepares the opening's material and the field poison's mosaic before they are needed (BL-3233): each is drawn once, in a
/// one-pixel node that shows nothing (the shaders return nothing for it), so Bevy has built their pipelines when the first
/// battle's rings should be showing.
pub(super) fn warm(
    mut c: Commands,
    mut nodes: Local<Vec<Entity>>,
    mut began: Local<Option<f32>>,
    scene: Option<Res<SceneTarget>>,
    time: Res<Time<Real>>,
    mut start: ResMut<Assets<StartMaterial>>,
    mut mosaic: ResMut<Assets<MosaicMaterial>>,
) {
    let now = time.elapsed_secs();
    let began = *began.get_or_insert(now);
    // The nodes go after their time whatever else is missing.
    if now - began > WARM_SECS {
        for e in nodes.drain(..) {
            c.entity(e).despawn();
        }
        return;
    }
    let Some(scene) = scene else { return };
    if nodes.is_empty() && now - began < WARM_SECS {
        let one = Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(1), height: px(1), ..default() };
        nodes.push(c.spawn((MaterialNode(start.add(StartMaterial::dormant(scene.0.clone()))), one.clone(), GlobalZIndex(-99))).id());
        nodes.push(c.spawn((MaterialNode(mosaic.add(MosaicMaterial::dormant(scene.0.clone()))), one, GlobalZIndex(-99))).id());
    }
}

/// The node showing the opening, while a piece plays.
#[derive(Resource, Default)]
pub(super) struct StartFx {
    running: Option<(Entity, Handle<StartMaterial>)>,
    /// Pieces of the opening seen so far (for the smokes' reports).
    pub seen: u32,
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "battle_start.wgsl"));
}

pub(super) fn update(
    mut c: Commands,
    mut fx: ResMut<StartFx>,
    director: Res<Director>,
    scene: Res<SceneTarget>,
    time: Res<Time<Real>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut materials: ResMut<Assets<StartMaterial>>,
    prefs: Res<super::Preferences>,
    mut layers: Query<&mut GlobalZIndex>,
    mut dense_warm: super::dense::WarmUp,
) {
    // Never frozen over the settings panel (it cannot open during an opening, main.rs; this is the second guard).
    let want = if director.directing() && !prefs.menu { director.player.fx_params() } else { None };
    // The rings and the smear are the FIELD's picture: under the HUD like the mosaic; the white, the wipe and the fade cover all.
    let z = if matches!(director.player.fx, Some((Fx::Rings | Fx::Smear, _))) { -99 } else { 249 };
    if let Some((node, _)) = &fx.running {
        if let Ok(mut layer) = layers.get_mut(*node) {
            if layer.0 != z {
                layer.0 = z;
            }
        }
    }
    let Some(params) = want else {
        if let Some((node, _)) = fx.running.take() {
            c.entity(node).despawn();
        }
        return;
    };
    let aspect = window.map_or(16. / 9., |w| w.width() / w.height().max(1.));
    let secs = time.elapsed_secs() % 1000.;
    if let Some((_, material)) = &fx.running {
        if let Some(m) = materials.get_mut(material) {
            m.show(params, aspect, secs);
        }
        return;
    }
    fx.seen += 1;
    // The dense particles' four shared descriptions are drawn once, unseen, under this opening's screen (dense.rs).
    super::dense::warm_up(&mut c, &mut dense_warm);
    let mut m = StartMaterial::new(scene.0.clone());
    m.show(params, aspect, secs);
    let material = materials.add(m);
    let node = c
        .spawn((
            MaterialNode(material.clone()),
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(z),
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    fx.running = Some((node, material));
}

#[cfg(test)]
mod tests {
    use super::WGSL;

    /// The body of the shader function `name`.
    fn body(name: &str) -> &'static str {
        let from = WGSL.split(&format!("fn {name}(")).nth(1).unwrap_or_else(|| panic!("the shader has no {name}"));
        from.split("\n}").next().unwrap()
    }

    // The owner, 12-24: the opening showed two colour languages, sky blue with the balls and then red fire. One: what stands
    // under the rings goes through the fire ramp of the streaks, from the first frame.
    // No sudden turn: the field goes from its own colours into the ramp over the rings' part (the director's `grow` 0 to a
    // half), and is all of it from the smear's first frame on. Wild and trainer openings play the same parts.
    #[test]
    fn the_field_goes_into_the_fire_ramp_over_the_rings_part() {
        let turned = |grow: f32| {
            let mut m = super::StartMaterial::new(Default::default());
            m.show(super::FxParams { field: true, grow, smear: 0., white: 0., wipe: -1. }, 16. / 9., 0.);
            m.flags.w
        };
        assert_eq!([turned(0.), turned(0.25), turned(0.5), turned(1.)], [0., 0.5, 1., 1.]);
    }

    #[test]
    fn the_rings_stand_over_the_picture_in_the_fire_ramp() {
        assert!(body("field_with_rings").contains("mix(own, fire_ramp(own), f.w)"), "the picture under the rings keeps its own colours");
        assert!(body("field_with_rings").contains("fire_ramp(vec3<f32>(1.0))"), "the rings are not drawn in the ramp's colour");
        let ramp = body("fire_ramp");
        for colour in ["deep.rgb", "fire.rgb", "orange.rgb"] {
            assert!(ramp.contains(colour), "{colour} is not on the ramp");
        }
    }
}
