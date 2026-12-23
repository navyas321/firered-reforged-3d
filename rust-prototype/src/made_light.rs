//! An effect model under the move's own light (`model_light`): the move gives the way a light travels, for that model alone, which
//! the scene's one sun cannot do. So its meshes wear a material of their own while the light is on: the model's picture and
//! colour, lit from the move's one or two sides. How bright each part is, is a reading (the files give no strength).
use crate::{battle_director, battle_screen, models};
use bevy::asset::uuid_handle;
use bevy::light::NotShadowCaster;
use firered_native_prototype::made_move;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::{Shader, ShaderRef};

const SHADER: Handle<Shader> = uuid_handle!("7c1e4f28-9b36-4a52-8d0f-3e6a1b95c274");

pub(crate) const WGSL: &str = r#"
#import bevy_pbr::forward_io::VertexOutput

struct Lit {
    // The way each light travels; w above a half: it is on.
    first: vec4<f32>,
    second: vec4<f32>,
    // The model's own colour.
    colour: vec4<f32>,
    // x: the alpha under which nothing is drawn.
    cut: vec4<f32>,
};
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> p: Lit;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var colour = p.colour;
#ifdef VERTEX_UVS_A
    colour = colour * textureSample(picture, picture_sampler, in.uv);
#endif
#ifdef VERTEX_COLORS
    colour = colour * in.color;
#endif
    if (colour.a < p.cut.x) {
        discard;
    }
    let normal = normalize(in.world_normal) * select(-1.0, 1.0, front);
    let lit = 0.55 + 0.65 * max(dot(normal, -p.first.xyz), 0.0) * p.first.w + 0.3 * max(dot(normal, -p.second.xyz), 0.0) * p.second.w;
    return vec4<f32>(colour.rgb * lit, colour.a);
}
"#;

#[derive(Clone, Debug, PartialEq, ShaderType)]
pub(super) struct Lights {
    first: Vec4,
    second: Vec4,
    colour: Vec4,
    cut: Vec4,
}

impl Lights {
    fn new(base: &StandardMaterial, [first, second]: [[f32; 3]; 2]) -> Lights {
        let way = |v: [f32; 3]| Vec3::from(v).extend(if v == [0.; 3] { 0. } else { 1. });
        let c = base.base_color.to_linear();
        let cut = if let AlphaMode::Mask(at) = base.alpha_mode { at } else { 0. };
        Lights { first: way(first), second: way(second), colour: Vec4::new(c.red, c.green, c.blue, c.alpha), cut: Vec4::new(cut, 0., 0., 0.) }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct LitFrom {
    #[uniform(0)]
    lights: Lights,
    #[texture(1)]
    #[sampler(2)]
    picture: Handle<Image>,
    mode: AlphaMode,
}

impl Material for LitFrom {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.mode
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        // Both sides are drawn, as the models' flat parts want.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// On a made model's root: the light the move has on it now.
#[derive(Component)]
pub(super) struct Lit(pub Option<[[f32; 3]; 2]>);

/// The material a mesh wore before the move's light took it.
#[derive(Component)]
pub(super) struct Was(Handle<StandardMaterial>);

/// Gives the meshes under each lit model their own material, keeps it at the move's light, and gives theirs back when it ends.
/// The meshes come with the scene, a few frames after the model.
pub(super) fn apply(
    mut c: Commands,
    models: Query<(Entity, &Lit)>,
    children: Query<&Children>,
    plain: Query<&MeshMaterial3d<StandardMaterial>>,
    worn: Query<(&MeshMaterial3d<LitFrom>, &Was)>,
    standard: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<LitFrom>>,
) {
    for (root, lit) in &models {
        for part in children.iter_descendants(root) {
            match (lit.0, worn.get(part)) {
                (Some(light), Err(_)) => {
                    let Ok(was) = plain.get(part) else { continue };
                    let Some(base) = standard.get(&was.0) else { continue };
                    let made = materials.add(LitFrom { lights: Lights::new(base, light), picture: base.base_color_texture.clone().unwrap_or_default(), mode: base.alpha_mode });
                    c.entity(part).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(made), Was(was.0.clone())));
                }
                (Some(light), Ok((now, was))) => {
                    let Some(base) = standard.get(&was.0) else { continue };
                    let wanted = Lights::new(base, light);
                    if materials.get(&now.0).is_some_and(|m| m.lights != wanted) {
                        if let Some(m) = materials.get_mut(&now.0) {
                            m.lights = wanted;
                        }
                    }
                }
                (None, Ok((_, was))) => {
                    let back = MeshMaterial3d(was.0.clone());
                    c.entity(part).try_remove::<(MeshMaterial3d<LitFrom>, Was)>().try_insert(back);
                }
                (None, Err(_)) => {}
            }
        }
    }
}

/// On a Pokemon's mesh whose shadow a move has taken away.
#[derive(Component)]
pub(super) struct ShadowOff;

/// Puts each battler's meshes under or out of the shadow pass, as the made move playing says (`shadow_visible`). A mesh that
/// casts none of its own accord is left as it is.
pub(super) fn shadows(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    characters: Query<(Entity, &models::Character)>,
    children: Query<&Children>,
    meshes: Query<(Has<NotShadowCaster>, Has<ShadowOff>), With<Mesh3d>>,
) {
    let mut off = [false; 2];
    if let Some(look) = director.player.look.as_ref().filter(|l| screen.active && l.delay <= 0.) {
        if let Some(m) = made_move::plays(&look.move_id, look.charging) {
            let sides = [look.side, if look.at_self { look.side } else { look.target }];
            for (who, gone) in m.shadows_off(m.frame(look.turn, look.t)).into_iter().enumerate() {
                off[sides[who].min(1)] |= gone;
            }
        }
    }
    for (root, character) in &characters {
        let Some(side) = character.battle_side() else { continue };
        for part in children.iter_descendants(root) {
            match (off[side.min(1)], meshes.get(part)) {
                (true, Ok((false, false))) => {
                    c.entity(part).try_insert((NotShadowCaster, ShadowOff));
                }
                (false, Ok((_, true))) => {
                    c.entity(part).try_remove::<(NotShadowCaster, ShadowOff)>();
                }
                _ => {}
            }
        }
    }
}

pub(super) fn setup(mut shaders: ResMut<Assets<Shader>>) {
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(WGSL, "made_light.wgsl"));
}

pub(super) fn plugin() -> MaterialPlugin<LitFrom> {
    MaterialPlugin::<LitFrom>::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lit model's mesh wears the move's light and gets its own material back when the light ends.
    #[test]
    fn the_moves_light_is_worn_and_taken_off_again() {
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<LitFrom>>().add_systems(Update, apply);
        let own = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let root = app.world_mut().spawn(Lit(Some([[0., -1., 0.], [0.; 3]]))).id();
        let part = app.world_mut().spawn((MeshMaterial3d(own.clone()), ChildOf(root))).id();
        app.update();
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(part).is_none());
        let made = app.world().get::<MeshMaterial3d<LitFrom>>(part).expect("lit").0.clone();
        let lights = app.world().resource::<Assets<LitFrom>>().get(&made).expect("made").lights.clone();
        assert_eq!((lights.first, lights.second.w), (Vec4::new(0., -1., 0., 1.), 0.));
        app.world_mut().get_mut::<Lit>(root).expect("the model").0 = None;
        app.update();
        assert_eq!(app.world().get::<MeshMaterial3d<StandardMaterial>>(part).expect("its own").0, own);
        assert!(app.world().get::<MeshMaterial3d<LitFrom>>(part).is_none());
    }
}
