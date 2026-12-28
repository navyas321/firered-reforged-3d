//! The screen's feedback of a move played as Brilliant Diamond made it (made_move.rs `feedback`; tools/letsgo/moves/FEEDBACK.md): the
//! last composed picture of the scene is laid back over the new one, a little turned, zoomed and tinted. A second UI camera composes
//! scene and last picture into one of two images, used in turn (a pass cannot read what it writes), and a node shows that image over the
//! scene and under the HUD. Nothing is made until a move asks, and all of it goes when the move's feedback ends.
use super::display::SceneTarget;
use bevy::asset::uuid_handle;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d};
use bevy::shader::{Shader, ShaderRef};
use bevy::ui::UiTargetCamera;
use firered_native_prototype::made_move::{self, Feedback};

const SHADER: Handle<Shader> = uuid_handle!("8a1b7c2e-4d3f-4a19-9c55-0f6e2b7d91c4");

/// Frames drawn before the last picture is trusted: the first ones of a new camera may still be building.
const SETTLE: u32 = 2;

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

struct Params {
    // weight, zoom, turn in radians, the picture's width over its height.
    place: vec4<f32>,
    // bright, contrast, saturation, hue in radians.
    colour: vec4<f32>,
    // The radial blur: the point across and down, how strongly, how many takes.
    blur: vec4<f32>,
    // The colour correction: how far the colours are turned over.
    correct: vec4<f32>,
};

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var scene: texture_2d<f32>;
@group(1) @binding(2) var scene_sampler: sampler;
@group(1) @binding(3) var last: texture_2d<f32>;
@group(1) @binding(4) var last_sampler: sampler;

fn turned_over(light: vec3<f32>) -> vec3<f32> {
    let c = clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
    let shown = select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
    let over = 1.0 - shown;
    return select(pow((over + 0.055) / 1.055, vec3<f32>(2.4)), over / 12.92, over <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var now = textureSampleLevel(scene, scene_sampler, in.uv, 0.0).rgb;
    let takes = i32(params.blur.w);
    if (params.blur.z > 0.0 && takes > 0) {
        for (var i = 1; i <= takes; i = i + 1) {
            let near = 1.0 - params.blur.z * f32(i) / f32(takes);
            now = now + textureSampleLevel(scene, scene_sampler, params.blur.xy + (in.uv - params.blur.xy) * near, 0.0).rgb;
        }
        now = now / f32(takes + 1);
    }
    // Turned over as the screen stores them, not as light (a reading).
    now = mix(now, turned_over(now), params.correct.x);
    let wide = vec2<f32>(params.place.w, 1.0);
    let off = (in.uv - 0.5) * wide;
    let s = sin(-params.place.z);
    let c = cos(-params.place.z);
    let turned = vec2<f32>(off.x * c - off.y * s, off.x * s + off.y * c);
    let at = turned / wide / max(params.place.y, 0.01) + 0.5;
    // A picture nobody composed is blank, alpha 0: it weighs nothing.
    let kept = textureSampleLevel(last, last_sampler, at, 0.0);
    var old = kept.rgb;
    let grey = vec3<f32>(dot(old, vec3<f32>(0.2126, 0.7152, 0.0722)));
    old = mix(grey, old, params.colour.z);
    old = (old - 0.5) * params.colour.y + 0.5;
    old = old * params.colour.x;
    // The hue turns about the grey axis.
    let axis = vec3<f32>(0.57735);
    let hc = cos(params.colour.w);
    old = old * hc + cross(axis, old) * sin(params.colour.w) + axis * dot(axis, old) * (1.0 - hc);
    return vec4<f32>(mix(now, clamp(old, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(params.place.x, 0.0, 1.0) * kept.a), 1.0);
}
"#;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct FeedbackMaterial {
    #[uniform(0)]
    place: Vec4,
    #[uniform(0)]
    colour: Vec4,
    #[uniform(0)]
    blur: Vec4,
    #[uniform(0)]
    correct: Vec4,
    #[texture(1)]
    #[sampler(2)]
    scene: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    last: Handle<Image>,
}

impl UiMaterial for FeedbackMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The node that composes (it is drawn into an image, not onto the window: `--no-hud` leaves it alone).
#[derive(Component)]
pub(super) struct FeedbackPass;

struct Run {
    images: [Handle<Image>; 2],
    material: Handle<FeedbackMaterial>,
    camera: Entity,
    pass: Entity,
    show: Entity,
    size: UVec2,
    /// Which image this frame is composed into.
    into: usize,
    drawn: u32,
    /// The move's frame at the last draw.
    at: f32,
}

#[derive(Resource, Default)]
pub(super) struct Kept {
    run: Option<Run>,
}

/// The two vectors the shader takes for a picture drawn `frames` of the game's after the last one.
fn params(fb: Feedback, frames: f32, drawn: u32, aspect: f32) -> (Vec4, Vec4) {
    let fb = fb.over(frames);
    let weight = if drawn < SETTLE { 0. } else { fb.weight };
    (Vec4::new(weight, fb.zoom, fb.turn.to_radians(), aspect), Vec4::new(fb.bright, fb.contrast, fb.saturation, fb.hue.to_radians()))
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "feedback.wgsl"));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut kept: ResMut<Kept>,
    screen: Res<super::battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    scene: Res<SceneTarget>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FeedbackMaterial>>,
    mut cameras: Query<&mut Camera>,
    mut shows: Query<&mut ImageNode>,
) {
    let playing = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.);
    // The pass runs for the kept picture, the blur, or both.
    let wanted = playing.and_then(|l| made_move::plays(&l.move_id, l.charging).map(|m| (m, m.frame(l.turn, l.t)))).and_then(|(m, frame)| {
        let (fb, blur) = (m.feedback(frame), m.blur(frame));
        let turned = m.inversion(frame);
        (fb.is_some() || blur.is_some() || turned > 0.).then(|| (fb.unwrap_or(Feedback::NEUTRAL), Vec4::from_array(blur.unwrap_or_default()), turned, frame))
    });
    let size = images.get(&scene.0).map(|i| i.size());
    let (Some((fb, blur, turned, frame)), Some(size)) = (wanted, size) else {
        if let Some(run) = kept.run.take() {
            end(&mut c, &run);
        }
        return;
    };
    if let Some(run) = kept.run.take_if(|r| r.size != size) {
        end(&mut c, &run);
    }
    let aspect = size.x as f32 / size.y.max(1) as f32;
    if kept.run.is_none() {
        kept.run = Some(start(&mut c, &mut images, &mut materials, scene.0.clone(), size, frame, params(fb, 1., 0, aspect), blur));
        if let Some(m) = kept.run.as_ref().and_then(|r| materials.get_mut(&r.material)) {
            m.correct.x = turned;
        }
        return;
    }
    let Some(run) = kept.run.as_mut() else { return };
    run.into ^= 1;
    run.drawn = run.drawn.saturating_add(1);
    // A frame in which the move has not moved on takes the values of one game frame.
    let frames = if frame > run.at { (frame - run.at).min(4.) } else { 1. };
    run.at = frame;
    if let Ok(mut camera) = cameras.get_mut(run.camera) {
        camera.target = RenderTarget::Image(run.images[run.into].clone().into());
    }
    if let Some(m) = materials.get_mut(&run.material) {
        (m.place, m.colour) = params(fb, frames, run.drawn, aspect);
        m.blur = blur;
        m.correct.x = turned;
        m.last = run.images[run.into ^ 1].clone();
    }
    if let Ok(mut show) = shows.get_mut(run.show) {
        show.image = run.images[run.into].clone();
    }
}

fn start(c: &mut Commands, images: &mut Assets<Image>, materials: &mut Assets<FeedbackMaterial>, scene: Handle<Image>, size: UVec2, frame: f32, (place, colour): (Vec4, Vec4), blur: Vec4) -> Run {
    let mut picture = || {
        let mut image = super::display::new_scene_image();
        image.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
        images.add(image)
    };
    let pictures = [picture(), picture()];
    let material = materials.add(FeedbackMaterial { place, colour, blur, correct: Vec4::ZERO, scene, last: pictures[1].clone() });
    // After the scene's camera (order -1), before the window's (order 1).
    let camera = c.spawn((Camera2d, Camera { target: RenderTarget::Image(pictures[0].clone().into()), order: 0, clear_color: bevy::camera::ClearColorConfig::Custom(Color::NONE), ..default() }, Msaa::Off)).id();
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    let pass = c.spawn((FeedbackPass, MaterialNode(material.clone()), full.clone(), UiTargetCamera(camera))).id();
    // Over the scene (-100), under the HUD and every menu.
    let show = c.spawn((ImageNode::new(pictures[0].clone()), full, GlobalZIndex(-99))).id();
    Run { images: pictures, material, camera, pass, show, size, into: 0, drawn: 0, at: frame }
}

/// The camera and both nodes go; the images and the material go with their last handles.
fn end(c: &mut Commands, run: &Run) {
    for e in [run.pass, run.show, run.camera] {
        c.entity(e).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The pass is a render pipeline of its own, built on the first move that uses it, and until then it draws nothing: a camera that cleared its
    /// picture to the window's colour showed that colour over the whole battle for those frames.
    #[test]
    fn the_trail_pass_clears_to_nothing_until_it_draws() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().init_resource::<Assets<FeedbackMaterial>>();
        let camera = app
            .world_mut()
            .run_system_once(|mut c: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<FeedbackMaterial>>| {
                super::start(&mut c, &mut images, &mut materials, Handle::default(), UVec2::new(16, 9), 0., (Vec4::ZERO, Vec4::ZERO), Vec4::ZERO).camera
            })
            .unwrap();
        let clear = &app.world().get::<Camera>(camera).unwrap().clear_color;
        assert!(matches!(clear, bevy::camera::ClearColorConfig::Custom(colour) if colour.alpha() == 0.), "{clear:?}");
    }

    /// A picture nobody has composed yet is blank (alpha 0): the pass's pipeline may take longer than `SETTLE` to build, and the blank mixed
    /// in showed the whole view a fifth darker for one frame as RAIN DANCE and SANDSTORM ended (BUG-5e1a7ba7). Its alpha says so.
    #[test]
    fn a_picture_nobody_composed_takes_no_weight() {
        assert!(WGSL.contains("let kept = textureSampleLevel(last, last_sampler, at, 0.0);"), "the last picture is read with its alpha");
        assert!(WGSL.contains("clamp(params.place.x, 0.0, 1.0) * kept.a"), "and weighs as much as it was composed");
    }

    /// The first pictures of a run take nothing of the last one; after them the game's weight, the turn in radians.
    #[test]
    fn a_new_run_shows_only_this_frame_until_it_has_settled() {
        let fb = Feedback { weight: 0.5, zoom: 0.95, turn: 90., ..Feedback::NEUTRAL };
        assert_eq!(params(fb, 1., 0, 2.).0.x, 0.);
        assert_eq!(params(fb, 1., SETTLE - 1, 2.).0.x, 0.);
        let (place, colour) = params(fb, 1., SETTLE, 2.);
        assert_eq!((place.x, place.y, place.w), (0.5, 0.95, 2.));
        assert!((place.z - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(colour, Vec4::new(1., 1., 1., 0.));
    }
}
