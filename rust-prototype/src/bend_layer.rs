//! What bends the scene behind it (made_move.rs, `bend`) is drawn after everything else of the scene, the move's own lights
//! included: by a second camera on the scene picture, over the colour and the depth the scene camera left, from a copy of the
//! colour made in that same frame. Bent parts that overlap read the same copy. Never a picture of an earlier frame.
use super::display::SceneTarget;
use super::made_material::Bend;
use super::made_play::MadeBend;
use super::SceneCamera;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Camera3dDepthLoadOp, RenderTarget};
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_graph::{NodeRunError, RenderGraphContext, RenderGraphExt, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::RenderContext;
use bevy::render::texture::GpuImage;
use bevy::render::view::{Hdr, ViewTarget};
use bevy::render::RenderApp;

/// The copy of the scene's colour that a bent part reads.
pub(super) const SCENE_COLOUR: Handle<Image> = uuid_handle!("9d4a1c70-2b6e-4f19-a3d5-7e08c6b41a92");

/// The layer the bent parts are on: the scene camera does not see it, the second camera sees nothing else.
pub(super) const BENT_LAYER: usize = 40;

/// The scene camera's order; the Diamond parts' camera (screen_layer.rs) comes next and the second camera after it, ahead of the feedback's composing camera (0, feedback.rs).
pub(super) const SCENE_ORDER: isize = -4;

/// The second camera.
#[derive(Component, Clone, Copy, ExtractComponent)]
pub(super) struct BendsScene;

/// The second camera on the scene picture `target`: nothing cleared, the same kind of picture as the scene camera's (so the two
/// share it and its depth), asleep while nothing bends.
pub(super) fn second_camera(target: Handle<Image>) -> impl Bundle {
    (
        BendsScene,
        Camera3d { depth_load_op: Camera3dDepthLoadOp::Load, ..default() },
        Camera { target: RenderTarget::Image(target.into()), order: SCENE_ORDER + 3, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        Projection::default(),
        Msaa::Off,
        Tonemapping::None,
        Hdr,
        RenderLayers::layer(BENT_LAYER),
        Transform::default(),
    )
}

/// The picture the colour is copied into, as the scene's own.
pub(super) fn new_colour_picture(width: u32, height: u32) -> Image {
    Image::new_uninit(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2, ViewTarget::TEXTURE_FORMAT_HDR, RenderAssetUsages::default())
}

fn make(target: Res<SceneTarget>, scene: Query<Entity, With<SceneCamera>>, made: Query<(), With<BendsScene>>, mut images: ResMut<Assets<Image>>, mut c: Commands) {
    if !made.is_empty() {
        return;
    }
    let (Some(size), Ok(scene)) = (images.get(&target.0).map(Image::size), scene.single()) else { return };
    let _ = images.insert(SCENE_COLOUR.id(), new_colour_picture(size.x, size.y));
    c.entity(scene).with_child(second_camera(target.0.clone()));
}

/// The second camera looks as the scene camera does (it is its child: only the lens is copied), and is awake while a bent part
/// is shown. The copy follows the scene picture's size; a material keeps the picture it was bound to, so each is bound again.
fn follow(
    target: Res<SceneTarget>,
    lens: Query<&Projection, (With<SceneCamera>, Without<BendsScene>)>,
    mut second: Query<(&mut Projection, &mut Camera), With<BendsScene>>,
    bent: Query<&Visibility, With<MadeBend>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Bend>>,
) {
    let (Ok(lens), Ok((mut projection, mut camera))) = (lens.single(), second.single_mut()) else { return };
    let awake = bent.iter().any(|v| *v != Visibility::Hidden);
    if camera.is_active != awake {
        camera.is_active = awake;
    }
    if !awake {
        return;
    }
    *projection = lens.clone();
    let Some(size) = images.get(&target.0).map(Image::size) else { return };
    if images.get(&SCENE_COLOUR).is_none_or(|image| image.size() == size) {
        return;
    }
    if let Some(image) = images.get_mut(&SCENE_COLOUR) {
        image.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
    for id in materials.ids().collect::<Vec<_>>() {
        materials.get_mut(id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct CopyColour;

#[derive(Default)]
struct BendLayerNode;

/// The copy is taken in the second camera's own pass, ahead of anything it draws.
const COPY_BETWEEN: (Node3d, Node3d) = (Node3d::StartMainPass, Node3d::MainOpaquePass);

impl ViewNode for BendLayerNode {
    type ViewQuery = (&'static ViewTarget, &'static BendsScene);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (view, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let Some(picture) = world.resource::<RenderAssets<GpuImage>>().get(&SCENE_COLOUR) else { return Ok(()) };
        let colour = view.main_texture();
        let size = colour.size();
        // (the frame the window changes size, the two may differ)
        if (size.width, size.height) == (picture.size.width, picture.size.height) && colour.format() == TextureFormat::Rgba16Float {
            context.command_encoder().copy_texture_to_texture(colour.as_image_copy(), picture.texture.as_image_copy(), size);
        }
        Ok(())
    }
}

pub(super) struct BendLayerPlugin;

impl Plugin for BendLayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<BendsScene>::default())
            .add_systems(PostUpdate, (make.run_if(resource_exists::<SceneTarget>), follow.run_if(resource_exists::<SceneTarget>)).chain());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_render_graph_node::<ViewNodeRunner<BendLayerNode>>(Core3d, CopyColour)
                .add_render_graph_edges(Core3d, (COPY_BETWEEN.0, CopyColour, COPY_BETWEEN.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bent_part_is_drawn_after_the_scene_over_what_it_left() {
        let mut world = World::new();
        let e = world.spawn(second_camera(Handle::default())).id();
        let camera = world.get::<Camera>(e).expect("a camera");
        assert!(camera.order > SCENE_ORDER && camera.order < 0, "after the scene, ahead of what is composed of it");
        assert!(matches!(camera.clear_color, ClearColorConfig::None) && !camera.is_active, "nothing cleared; asleep until something bends");
        assert!(matches!(world.get::<Camera3d>(e).expect("3d").depth_load_op, Camera3dDepthLoadOp::Load), "the scene's depth hides what is behind a wall");
        assert_eq!(world.get::<RenderLayers>(e), Some(&RenderLayers::layer(BENT_LAYER)));
        assert!(world.get::<Hdr>(e).is_some() && *world.get::<Msaa>(e).expect("msaa") == Msaa::Off, "the same kind of picture as the scene's, so shared");
    }

    #[test]
    fn the_copy_is_taken_ahead_of_anything_the_second_camera_draws() {
        assert_eq!(COPY_BETWEEN, (Node3d::StartMainPass, Node3d::MainOpaquePass));
        let picture = new_colour_picture(64, 36);
        assert_eq!((picture.texture_descriptor.format, picture.size().x, picture.size().y), (TextureFormat::Rgba16Float, 64, 36));
        assert!(picture.data.is_none());
    }
}
