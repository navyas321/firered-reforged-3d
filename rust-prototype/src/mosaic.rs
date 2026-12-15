//! The field poison's mosaic (BL-3217): fldeff_poison.c Task_FieldPoisonEffect drives the background mosaic register up
//! and back on ten frames (`core::field_poison_mosaic`: 1 2 3 4 5 4 3 2 1 0), a block being the register's value plus one
//! pixels of FireRed's 240 x 160 picture, each block showing the colour of its first pixel (the hardware's rule).
//! The scene is rendered into one image shown full-window behind the HUD (presentation.rs), so the pulse is a full-window
//! node over that picture, drawn by a small shader that reads the same image with the block's first pixel; the HUD and the
//! text box above it are not touched. The frames are FireRed's 60 a second, at the game's speed.
use super::display::SceneTarget;
use super::field_screen::Field;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::window::PrimaryWindow;
use firered_native_prototype::core::field_poison_mosaic;

const SHADER: Handle<Shader> = uuid_handle!("6d0f3c2a-8e1b-4f57-9a62-3b7c1e0d54a8");

pub(crate) const WGSL: &str = r#"
#import bevy_ui::ui_vertex_output::UiVertexOutput

@group(1) @binding(0) var<uniform> blocks: vec2<f32>;
@group(1) @binding(1) var scene: texture_2d<f32>;
@group(1) @binding(2) var scene_sampler: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // A material made only to be drawn once, unseen (battle_start.rs warm): nothing.
    if (blocks.x <= 0.0) {
        return vec4<f32>(0.0);
    }
    let size = vec2<f32>(textureDimensions(scene));
    // The first pixel of the block the point is in (the mosaic's rule), read at the middle of that source pixel.
    let first = floor(in.uv * blocks) / blocks + 0.5 / size;
    return textureSampleLevel(scene, scene_sampler, first, 0.0);
}
"#;

/// The picture the field's scene is, seen in blocks: `blocks` is how many there are across and down the whole picture.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct MosaicMaterial {
    #[uniform(0)]
    blocks: Vec2,
    #[texture(1)]
    #[sampler(2)]
    scene: Handle<Image>,
}

impl UiMaterial for MosaicMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

impl MosaicMaterial {
    /// The material that shows nothing, for the warm-up that builds its pipeline before the first pulse.
    pub(super) fn dormant(scene: Handle<Image>) -> Self {
        Self { blocks: Vec2::ZERO, scene }
    }
    /// A picture of the scene in `blocks` blocks across and down (`blocks_for`).
    pub(super) fn of(blocks: Vec2, scene: Handle<Image>) -> Self {
        Self { blocks, scene }
    }
    /// Changes the blocks of a picture that is on screen.
    pub(super) fn set_blocks(&mut self, blocks: Vec2) {
        self.blocks = blocks;
    }
}

/// FireRed's picture is 160 pixels high: a block of `level + 1` of them is this many blocks down the picture, and as many
/// across as keeps the block square on a window of this shape (a block's value is FireRed's, its size follows the window).
pub(super) fn blocks_for(level: u8, aspect: f32) -> Vec2 {
    let down = 160. / f32::from(level.max(1) + 1);
    Vec2::new(down * aspect.max(0.1), down)
}

/// A pulse under way: the seconds since FldEffPoison_Start, and the node showing it.
#[derive(Resource, Default)]
pub(super) struct Mosaic {
    running: Option<(f64, Entity, Handle<MosaicMaterial>)>,
    /// Pulses begun so far (for the smokes' reports).
    pub started: u32,
    /// The block value shown on the last frame (0 when none is).
    pub level: u8,
}
impl Mosaic {
    /// FireRed's FldEffPoison_IsActive: a pulse is asked for (`Field::poison_fx`, taken on the next frame) or still playing.
    pub(super) fn active(&self, field: &Field) -> bool {
        field.poison_fx || self.running.is_some()
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "mosaic.wgsl"));
}

pub(super) fn update(
    mut c: Commands,
    mut field: ResMut<Field>,
    mut mosaic: ResMut<Mosaic>,
    time: Res<Time<Real>>,
    p: Res<super::Preferences>,
    scene: Res<SceneTarget>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut materials: ResMut<Assets<MosaicMaterial>>,
) {
    // A battle's start does not end the pulse (BUG-e4ce410a): FireRed's Task_BattleStart waits for it (battle_setup.c 192,
    // `!FldEffPoison_IsActive()`) before the transition begins, so a pulse asked for on the battle's own step plays to its end
    // over the field's picture, and the battle's opening waits for it (`battle_director::opening_may_begin`). No pulse is asked
    // for while a battle is on screen (the field takes no steps then).
    let aspect = window.map_or(16. / 9., |w| w.width() / w.height().max(1.));
    // A new pulse starts the task over (FldEffPoison_Start creates another task; one picture shows the latest).
    if std::mem::take(&mut field.poison_fx) {
        mosaic.started += 1;
        if let Some((_, node, _)) = mosaic.running.take() {
            c.entity(node).despawn();
        }
        let material = materials.add(MosaicMaterial { blocks: blocks_for(1, aspect), scene: scene.0.clone() });
        let node = c
            .spawn((
                MaterialNode(material.clone()),
                Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
                // Over the scene, under the field's HUD and every menu (the scene is at -100).
                GlobalZIndex(-99),
            ))
            .id();
        mosaic.running = Some((0., node, material));
    }
    let Some((elapsed, node, material)) = mosaic.running.take() else {
        mosaic.level = 0;
        return;
    };
    let frame = (elapsed * 60. * f64::from(p.game_speed.max(1))) as u32;
    match field_poison_mosaic(frame) {
        Some(level) if level > 0 => {
            if let Some(m) = materials.get_mut(&material) {
                m.blocks = blocks_for(level, aspect);
            }
            mosaic.level = level;
            mosaic.running = Some((elapsed + f64::from(time.delta_secs()), node, material));
        }
        _ => {
            c.entity(node).despawn();
            mosaic.level = 0;
        }
    }
}
