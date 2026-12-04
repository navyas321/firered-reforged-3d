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

const WGSL: &str = r#"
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

/// The pool for a circle of `radius_px` of FireRed's picture round a point seen at `centre`, given where one cell along the
/// camera's right and along its forward (on the ground) lands relative to the point (picture coordinates) on a window of
/// `aspect` (width over height).
pub(super) fn pool(centre: Vec2, one_cell_right: Vec2, one_cell_forward: Vec2, aspect: f32, radius_px: i32) -> Pool {
    let in_heights = |v: Vec2| Vec2::new(v.x * aspect, v.y).length();
    let (wide, high) = (in_heights(one_cell_right), in_heights(one_cell_forward));
    let squash = if wide > 1e-6 { (high / wide).clamp(0.2, 1.5) } else { 1. };
    Pool { centre, radius: radius_px as f32 / flash::PICTURE_HEIGHT, squash }
}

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
    let ground = |d: Vec3| Vec3::new(d.x, 0., d.z).try_normalize();
    let red = s.displayed;
    let Some(mut material) = materials.get_mut(&dark.material) else { return };
    let drawn = to_uv(red).zip(ground(*gt.right())).zip(ground(*gt.forward())).and_then(|((centre, right), forward)| {
        let (r, f) = to_uv(red + right).zip(to_uv(red + forward))?;
        Some(pool(centre, r - centre, f - centre, aspect, radius_px))
    });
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

    /// The pool's size is FireRed's: 24 of the 160 pixels of the picture at the darkest level; and a camera looking down from
    /// the side draws a circle on the ground lower than wide.
    #[test]
    fn the_pool_is_the_size_firered_draws_and_lower_than_wide_from_a_tilted_camera() {
        // One cell along the right is 0.05 of the picture's width (0.1 of its height on a 2:1 window); one cell forward is 0.04 of
        // its height: a tilt that draws the ground at 0.4 of its width.
        let p = pool(Vec2::new(0.5, 0.5), Vec2::new(0.05, 0.), Vec2::new(0., -0.04), 2., flash::radius_of(flash::MAX_LEVEL));
        assert!((p.radius - 0.15).abs() < 1e-6, "24 of 160");
        assert!((p.squash - 0.4).abs() < 1e-6, "{p:?}");
        let level = pool(Vec2::splat(0.5), Vec2::new(0.05, 0.), Vec2::new(0., -0.1), 2., 200);
        assert!((level.squash - 1.).abs() < 1e-6 && level.radius > 1.2, "straight down: round, and 200 covers the whole picture");
    }
}
