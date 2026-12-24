//! Darkness in the 3D picture (0.15.0, R-1): in a dark map (flash.rs) everything is black but a pool of light round RED, and the
//! map's exits stay marked (the story's note, `STORY-rainbow-and-soul-badges.md`: "a pool of light, everything else near black,
//! exits still marked"). FireRed draws a circle of `sFlashLevelToRadius` pixels round the player on its 240 x 160 picture and
//! hides the rest; here the circle is a pool on the ground, a fraction of the picture's height as FireRed's is (24 of 160
//! pixels at the darkest), so it keeps its look whatever the camera.
//!
//! The scene is one image shown full-window behind the HUD (presentation.rs), as for the field poison's mosaic (mosaic.rs): the
//! darkness is one full-window node over that picture and under the HUD and the text box, drawn by a small shader (a handful
//! of circle tests a pixel, no texture read, no light or shadow touched), so it costs no noticeable frame time and works with
//! every camera the field has: where RED and the exits stand on the picture is found by projecting them through the scene's
//! camera, and the pool's shape (a circle on the ground seen from the camera's side) from how one cell along the camera's
//! right and forward lands on the picture. Nothing is drawn, and the node is hidden, in a lit map.
use super::battle_screen;
use super::field_screen::Field;
use super::persistence::Session;
use super::{SceneCamera, Simulation};
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::window::PrimaryWindow;
use firered_native_prototype::flash;

const SHADER: Handle<Shader> = uuid_handle!("c41e7a2d-5b93-4f0e-a8d6-17f3b2e90c5d");

/// How many exits the shader marks (a dark map has up to six or so).
const EXITS: usize = 8;
/// An exit's mark: the radius of its small pool, in the picture's heights (about a cell), and how soft the edge of every pool is.
const EXIT_RADIUS: f32 = 0.045;
const EDGE: f32 = 0.012;

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

// centre (picture coordinates), radius (picture heights), squash (how much lower than wide a pool on the ground is drawn)
@group(1) @binding(0) var<uniform> disc: vec4<f32>;
// the window's aspect, an exit's radius, on (1) or not, the edge's softness
@group(1) @binding(1) var<uniform> shape: vec4<f32>;
// each exit: centre (picture coordinates), marked (1) or not
@group(1) @binding(2) var<uniform> exit0: vec4<f32>;
@group(1) @binding(3) var<uniform> exit1: vec4<f32>;
@group(1) @binding(4) var<uniform> exit2: vec4<f32>;
@group(1) @binding(5) var<uniform> exit3: vec4<f32>;
@group(1) @binding(6) var<uniform> exit4: vec4<f32>;
@group(1) @binding(7) var<uniform> exit5: vec4<f32>;
@group(1) @binding(8) var<uniform> exit6: vec4<f32>;
@group(1) @binding(9) var<uniform> exit7: vec4<f32>;

// 1 inside the pool, 0 outside, a soft edge between: the point's distance from the centre on the ground (a circle on the
// ground is an ellipse lower than wide on the picture).
fn glow(uv: vec2<f32>, centre: vec2<f32>, radius: f32, squash: f32) -> f32 {
    let d = (uv - centre) * vec2<f32>(shape.x, 1.0);
    let e = length(vec2<f32>(d.x, d.y / squash));
    return 1.0 - smoothstep(radius - shape.w, radius, e);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // A material made only to be drawn once, unseen (the warm-up): nothing.
    if (shape.z <= 0.0) {
        return vec4<f32>(0.0);
    }
    var seen = glow(in.uv, disc.xy, disc.z, disc.w);
    var exits = array<vec4<f32>, 8>(exit0, exit1, exit2, exit3, exit4, exit5, exit6, exit7);
    for (var i = 0; i < 8; i = i + 1) {
        if (exits[i].z > 0.0) {
            seen = max(seen, glow(in.uv, exits[i].xy, shape.y, disc.w));
        }
    }
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - seen);
}
"#;

/// The dark over the picture: the pool, the window's shape and the marked exits.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct DarkMaterial {
    #[uniform(0)]
    pool: Vec4,
    #[uniform(1)]
    view: Vec4,
    #[uniform(2)]
    exit0: Vec4,
    #[uniform(3)]
    exit1: Vec4,
    #[uniform(4)]
    exit2: Vec4,
    #[uniform(5)]
    exit3: Vec4,
    #[uniform(6)]
    exit4: Vec4,
    #[uniform(7)]
    exit5: Vec4,
    #[uniform(8)]
    exit6: Vec4,
    #[uniform(9)]
    exit7: Vec4,
}

impl UiMaterial for DarkMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

impl DarkMaterial {
    /// Draws nothing: the warm-up that builds the shader's pipeline before the first dark map.
    fn dormant() -> Self {
        Self { pool: Vec4::ZERO, view: Vec4::ZERO, exit0: Vec4::ZERO, exit1: Vec4::ZERO, exit2: Vec4::ZERO, exit3: Vec4::ZERO, exit4: Vec4::ZERO, exit5: Vec4::ZERO, exit6: Vec4::ZERO, exit7: Vec4::ZERO }
    }
    fn exits_mut(&mut self) -> [&mut Vec4; EXITS] {
        [&mut self.exit0, &mut self.exit1, &mut self.exit2, &mut self.exit3, &mut self.exit4, &mut self.exit5, &mut self.exit6, &mut self.exit7]
    }
}

pub(super) fn setup(mut c: Commands, mut shaders: ResMut<Assets<Shader>>, mut materials: ResMut<Assets<DarkMaterial>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "darkness.wgsl"));
    let material = materials.add(DarkMaterial::dormant());
    let node = c
        .spawn((
            MaterialNode(material.clone()),
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            // Over the scene (-100) and the poison's mosaic, under the field's HUD and every menu.
            GlobalZIndex(-98),
            Visibility::Inherited,
        ))
        .id();
    c.insert_resource(Darkness { node: Some(node), material, warm: WARM_FRAMES });
}

/// Frames the dormant node is shown first, so the pipeline is built before a dark map needs it.
const WARM_FRAMES: u8 = 3;

#[derive(Resource, Default)]
pub(super) struct Darkness {
    node: Option<Entity>,
    material: Handle<DarkMaterial>,
    warm: u8,
}

/// The pool as the shader takes it, in picture coordinates (0 to 1 across and down) and heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pool {
    pub centre: Vec2,
    /// The radius in pictures' heights: FireRed's radius of `px` of its 160-pixel-high picture.
    pub radius: f32,
    /// How much lower than wide a circle on the ground is drawn from where the camera is (1 looking straight down).
    pub squash: f32,
}

/// RED's height (cells) the pool is centred on: from his feet to the top of his head.
const BODY_HEIGHT: f32 = 1.3;

/// The pool: a round circle on the picture centred on RED's body (FireRed's circle is centred on the player), of FireRed's
/// radius for the level (`radius_px` of its 160-pixel-high picture), and never smaller than RED himself seen from this camera,
/// so that he and whoever stands in the pool are whole. `feet` and `head` are where those two points land (picture coordinates)
/// on a window of `aspect` (width over height).
pub(super) fn pool(feet: Vec2, head: Vec2, aspect: f32, radius_px: i32) -> Pool {
    let body = head - feet;
    let half_body = Vec2::new(body.x * aspect, body.y).length() / 2. * BODY_MARGIN;
    Pool { centre: (feet + head) / 2., radius: (radius_px as f32 / flash::PICTURE_HEIGHT).max(half_body), squash: 1. }
}
/// A little more than RED's own half height, so the edge's softness does not touch him.
const BODY_MARGIN: f32 = 1.3;

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut dark: ResMut<Darkness>,
    s: Res<Simulation>,
    session: Res<Session>,
    field: Res<Field>,
    battle: Res<battle_screen::Screen>,
    camera: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut materials: ResMut<Assets<DarkMaterial>>,
    mut visibility: Query<&mut Visibility>,
) {
    let Some(node) = dark.node else { return };
    let Some(mut shown) = visibility.get_mut(node).ok() else { return };
    // The first frames: the dormant material, drawn once, unseen.
    if dark.warm > 0 {
        dark.warm -= 1;
        *shown = Visibility::Inherited;
        return;
    }
    let map = s.world.map(&s.game.map);
    let level = flash::level_here(map, &session.state);
    let radius = if battle.active { None } else { flash::shown_radius(level, field.flash_open.as_ref()) };
    let Some(radius_px) = radius else {
        *shown = Visibility::Hidden;
        return;
    };
    let Ok((cam, gt)) = camera.single() else { return };
    let aspect = window.map_or(16. / 9., |w| w.width() / w.height().max(1.));
    let to_uv = |world: Vec3| cam.world_to_ndc(gt, world).map(|n| Vec2::new((n.x + 1.) * 0.5, (1. - n.y) * 0.5));
    let red = s.displayed;
    let Some(mut material) = materials.get_mut(&dark.material) else { return };
    let drawn = to_uv(red).zip(to_uv(red + Vec3::Y * BODY_HEIGHT)).map(|(feet, head)| pool(feet, head, aspect, radius_px));
    // The pool round RED; if the camera cannot say where he is this frame, all is dark (never a lit cave by a failed frame).
    let p = drawn.unwrap_or(Pool { centre: Vec2::splat(0.5), radius: 0., squash: 1. });
    material.pool = Vec4::new(p.centre.x, p.centre.y, p.radius, p.squash);
    material.view = Vec4::new(aspect, EXIT_RADIUS, 1., EDGE);
    // The exits, marked as long as the map is dark (a circle grown to the whole picture needs none).
    let marks = flash::exits(&s.world, map);
    let on_picture: Vec<Vec4> = marks
        .iter()
        .filter_map(|cell| to_uv(super::cell_position(*cell) + Vec3::new(0., red.y, 0.)))
        .filter(|uv| (-0.05..=1.05).contains(&uv.x) && (-0.05..=1.05).contains(&uv.y))
        .map(|uv| Vec4::new(uv.x, uv.y, 1., 0.))
        .collect();
    for (slot, at) in material.exits_mut().into_iter().zip(on_picture.iter().map(Some).chain(std::iter::repeat(None))) {
        *slot = at.copied().unwrap_or(Vec4::ZERO);
    }
    *shown = Visibility::Inherited;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a point lands on the picture (0 to 1 across and down) for a camera's view and projection.
    fn land(view: Mat4, proj: Mat4, p: Vec3) -> Vec2 {
        let n = proj * view * p.extend(1.);
        Vec2::new((n.x / n.w + 1.) * 0.5, (1. - n.y / n.w) * 0.5)
    }

    /// RED is whole in the pool, from both cameras the field has, at every level of the circle: his feet, his head and his
    /// middle all land inside it (the pool is centred on his body, not on the ground under him), and its radius is FireRed's
    /// 24 of 160 pixels at the darkest wherever that is larger than he is.
    #[test]
    fn red_is_whole_in_the_pool_from_both_cameras() {
        let aspect = 16. / 9.;
        let red = Vec3::new(10., 0., 10.);
        // The field's top-down camera (presentation.rs animate): 19 cells high, from (0, 24, 22) above and behind.
        let target = red + Vec3::Y * 0.4;
        let top = Mat4::look_at_rh(target + Vec3::new(0., 24., 22.), target, Vec3::Y);
        let ortho = Mat4::orthographic_rh(-9.5 * aspect, 9.5 * aspect, -9.5, 9.5, 0.1, 200.);
        // The third-person camera: 60 degrees, 4.6 cells behind and above (pitch 0.42), looking at RED's middle.
        let look = red + Vec3::Y * 1.1;
        let eye = look + Vec3::new(0., 0.42_f32.sin(), 0.42_f32.cos()) * 4.6;
        let third = Mat4::look_at_rh(eye, look, Vec3::Y);
        let persp = Mat4::perspective_rh(60_f32.to_radians(), aspect, 0.05, 200.);
        for (view, proj) in [(top, ortho), (third, persp)] {
            let (feet, head) = (land(view, proj, red), land(view, proj, red + Vec3::Y * BODY_HEIGHT));
            for px in flash::RADII {
                let p = pool(feet, head, aspect, px);
                assert!(p.radius >= px as f32 / flash::PICTURE_HEIGHT, "never smaller than FireRed's");
                for y in [0., BODY_HEIGHT / 2., BODY_HEIGHT] {
                    let at = land(view, proj, red + Vec3::Y * y);
                    let d = Vec2::new((at.x - p.centre.x) * aspect, at.y - p.centre.y).length();
                    assert!(d <= p.radius, "level radius {px}: the point at height {y} is {d} from the centre, the radius {}", p.radius);
                }
            }
            assert!((pool(feet, head, aspect, flash::radius_of(flash::MAX_LEVEL)).radius - 0.15).abs() < 0.1, "about FireRed's 24 of 160");
        }
    }
}

#[cfg(test)]
mod cave_light_tests {
    /// FireRed's dark caves (FLASH) are a sheet over the finished picture: the cave's own dim light does not reach into them.
    #[test]
    fn the_cave_s_light_does_not_touch_flash() {
        let source = include_str!("darkness.rs");
        let own = source.split("#[cfg(test)]\nmod cave_light_tests").next().unwrap().split("#[cfg(test)]\r\nmod cave_light_tests").next().unwrap();
        assert!(!own.contains("light_level") && !own.contains("place_level"));
    }
}
