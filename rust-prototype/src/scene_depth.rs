//! The scene camera's depth, copied after the see-through pass into a picture a material can read the frame after: a soft particle
//! (Let's Go's mist) thins where the scene comes up close behind it. The sea writes its depth in that pass, so it is in the copy
//! too. The copy holds exactly what was drawn, so a wall the cutaway cleared hides nothing.
use super::display::SceneTarget;
use super::made_material::TwoColour;
use bevy::asset::RenderAssetUsages;
use bevy::camera::Camera3dDepthTextureUsage;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_graph::{NodeRunError, RenderGraphContext, RenderGraphExt, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::renderer::RenderContext;
use bevy::render::texture::GpuImage;
use bevy::render::view::ViewDepthTexture;
use bevy::render::RenderApp;

/// The copy of the scene camera's depth.
#[derive(Resource, Clone, ExtractResource)]
pub(super) struct SceneDepth(pub Handle<Image>);

/// The camera whose depth is copied.
#[derive(Component, Clone, Copy, ExtractComponent)]
pub(super) struct CopiesDepth;

/// The scene camera's own `Camera3d`, its depth open to the copy.
pub(super) fn lender() -> (Camera3d, CopiesDepth) {
    let depth_texture_usages = Camera3dDepthTextureUsage::from(TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    (Camera3d { depth_texture_usages, ..default() }, CopiesDepth)
}

/// The picture the depth is copied into, `width` by `height` as the scene's own. It holds no bytes of ours: until the first copy
/// it reads "far" everywhere, and nothing thins.
pub(super) fn new_depth_picture(width: u32, height: u32) -> Image {
    Image::new_uninit(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Depth32Float, RenderAssetUsages::default())
}

/// The picture follows the scene picture's size. A material keeps the picture it was bound to, so each is bound again.
pub(super) fn follow(target: Option<Res<SceneTarget>>, depth: Option<Res<SceneDepth>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<TwoColour>>) {
    let (Some(target), Some(depth)) = (target, depth) else { return };
    let Some(size) = images.get(&target.0).map(Image::size) else { return };
    if images.get(&depth.0).is_none_or(|image| image.size() == size) {
        return;
    }
    if let Some(image) = images.get_mut(&depth.0) {
        image.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
    for id in materials.ids().collect::<Vec<_>>() {
        materials.get_mut(id);
    }
}

/// The pass the copy is taken after and the one it is taken ahead of.
const COPY_BETWEEN: (Node3d, Node3d) = (Node3d::MainTransparentPass, Node3d::EndMainPass);

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct CopyDepth;

#[derive(Default)]
struct SceneDepthNode;

impl ViewNode for SceneDepthNode {
    type ViewQuery = (&'static ViewDepthTexture, &'static CopiesDepth);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (depth, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let Some(picture) = world.get_resource::<SceneDepth>().and_then(|d| world.resource::<RenderAssets<GpuImage>>().get(&d.0)) else { return Ok(()) };
        let size = depth.texture.size();
        // (the frame the window changes size, the two may differ)
        if (size.width, size.height) == (picture.size.width, picture.size.height) {
            context.command_encoder().copy_texture_to_texture(depth.texture.as_image_copy(), picture.texture.as_image_copy(), size);
        }
        Ok(())
    }
}

pub(super) struct SceneDepthPlugin;

impl Plugin for SceneDepthPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ExtractComponentPlugin::<CopiesDepth>::default(), ExtractResourcePlugin::<SceneDepth>::default()))
            .add_systems(PostUpdate, follow);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_render_graph_node::<ViewNodeRunner<SceneDepthNode>>(Core3d, CopyDepth)
                .add_render_graph_edges(Core3d, (COPY_BETWEEN.0, CopyDepth, COPY_BETWEEN.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{TextureFormat, TextureUsages};

    #[test]
    fn the_copy_holds_the_sea_so_a_mist_card_over_water_thins_into_it() {
        // The sea writes its depth in the see-through pass. A copy taken ahead of that pass held only the floor under the water:
        // the mist did not thin, and the sea cut each card in a hard straight line.
        assert_eq!(COPY_BETWEEN, (Node3d::MainTransparentPass, Node3d::EndMainPass));
    }

    #[test]
    fn the_scene_camera_lends_its_depth() {
        let (camera, CopiesDepth) = lender();
        let usages = TextureUsages::from(camera.depth_texture_usages);
        assert!(usages.contains(TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC), "{usages:?}");
        let picture = new_depth_picture(64, 36);
        let d = &picture.texture_descriptor;
        assert_eq!((d.format, d.size.width, d.size.height), (TextureFormat::Depth32Float, 64, 36));
        assert!(d.usage.contains(TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST), "{:?}", d.usage);
        assert!(picture.data.is_none() && !picture.copy_on_resize, "a depth picture takes no bytes of ours");
    }
}
