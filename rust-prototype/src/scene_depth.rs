//! The scene camera's depth, in a picture a soft particle (Let's Go's mist) reads: it thins where the scene comes up close behind
//! it. Three layers. NOW: this frame's solid things, copied ahead of the see-through pass, so that a mover thins the mist where it
//! stands. AFTER: the depth at the end of that pass of the frame before, which alone holds the sea (it writes its depth there).
//! BEFORE: the solid things of that same frame, so that AFTER is heeded only where the see-through pass itself drew depth, and not
//! where a mover stood. The copies hold exactly what was drawn, so a wall the cutaway cleared hides nothing.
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
use bevy::render::render_resource::{Extent3d, Origin3d, TexelCopyTextureInfo, Texture, TextureDimension, TextureFormat, TextureUsages};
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

/// The picture's layers (the module's note).
pub(super) const NOW: u32 = 0;
pub(super) const BEFORE: u32 = 1;
pub(super) const AFTER: u32 = 2;
const LAYERS: u32 = 3;

/// The depth of the scene behind a soft particle, from the three layers at its pixel; a nearer thing has the larger number.
/// (The shader's twin.)
#[cfg(test)]
pub(super) fn behind_it(now: f32, before: f32, after: f32) -> f32 {
    if after > before { now.max(after) } else { now }
}

fn extent(width: u32, height: u32) -> Extent3d {
    Extent3d { width, height, depth_or_array_layers: LAYERS }
}

/// The picture the depth is copied into, `width` by `height` as the scene's own. It holds no bytes of ours: until the first copy
/// it reads "far" everywhere, and nothing thins.
pub(super) fn new_depth_picture(width: u32, height: u32) -> Image {
    Image::new_uninit(extent(width, height), TextureDimension::D2, TextureFormat::Depth32Float, RenderAssetUsages::default())
}

/// The picture follows the scene picture's size. A material keeps the picture it was bound to, so each is bound again.
pub(super) fn follow(target: Option<Res<SceneTarget>>, depth: Option<Res<SceneDepth>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<TwoColour>>) {
    let (Some(target), Some(depth)) = (target, depth) else { return };
    let Some(size) = images.get(&target.0).map(Image::size) else { return };
    if images.get(&depth.0).is_none_or(|image| image.size() == size) {
        return;
    }
    if let Some(image) = images.get_mut(&depth.0) {
        image.resize(extent(size.x, size.y));
    }
    for id in materials.ids().collect::<Vec<_>>() {
        materials.get_mut(id);
    }
}

/// The passes each copy is taken between.
const SOLID_BETWEEN: (Node3d, Node3d) = (Node3d::MainTransmissivePass, Node3d::MainTransparentPass);
const AFTER_BETWEEN: (Node3d, Node3d) = (Node3d::MainTransparentPass, Node3d::EndMainPass);

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct CopySolid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, RenderLabel)]
struct CopyAfter;

/// The picture on the graphics card, when it is of the scene depth's size (the frame the window changes size, the two may differ).
fn picture_of<'w>(world: &'w World, depth: &ViewDepthTexture) -> Option<&'w GpuImage> {
    let picture = world.get_resource::<SceneDepth>().and_then(|d| world.resource::<RenderAssets<GpuImage>>().get(&d.0))?;
    let size = depth.texture.size();
    ((size.width, size.height) == (picture.size.width, picture.size.height)).then_some(picture)
}

fn layer(texture: &Texture, z: u32) -> TexelCopyTextureInfo<'_> {
    TexelCopyTextureInfo { origin: Origin3d { x: 0, y: 0, z }, ..texture.as_image_copy() }
}

/// Ahead of the see-through pass: the last frame's solid things are kept as BEFORE, then this frame's are written as NOW.
#[derive(Default)]
struct CopySolidNode;

impl ViewNode for CopySolidNode {
    type ViewQuery = (&'static ViewDepthTexture, &'static CopiesDepth);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (depth, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let Some(picture) = picture_of(world, depth) else { return Ok(()) };
        let size = depth.texture.size();
        context.command_encoder().copy_texture_to_texture(layer(&picture.texture, NOW), layer(&picture.texture, BEFORE), size);
        context.command_encoder().copy_texture_to_texture(depth.texture.as_image_copy(), layer(&picture.texture, NOW), size);
        Ok(())
    }
}

/// After the see-through pass: everything drawn, the sea with it.
#[derive(Default)]
struct CopyAfterNode;

impl ViewNode for CopyAfterNode {
    type ViewQuery = (&'static ViewDepthTexture, &'static CopiesDepth);

    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, (depth, _): QueryItem<'w, '_, Self::ViewQuery>, world: &'w World) -> Result<(), NodeRunError> {
        let Some(picture) = picture_of(world, depth) else { return Ok(()) };
        context.command_encoder().copy_texture_to_texture(depth.texture.as_image_copy(), layer(&picture.texture, AFTER), depth.texture.size());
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
                .add_render_graph_node::<ViewNodeRunner<CopySolidNode>>(Core3d, CopySolid)
                .add_render_graph_node::<ViewNodeRunner<CopyAfterNode>>(Core3d, CopyAfter)
                .add_render_graph_edges(Core3d, (SOLID_BETWEEN.0, CopySolid, SOLID_BETWEEN.1))
                .add_render_graph_edges(Core3d, (AFTER_BETWEEN.0, CopyAfter, AFTER_BETWEEN.1));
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
        assert_eq!(AFTER_BETWEEN, (Node3d::MainTransparentPass, Node3d::EndMainPass));
    }

    #[test]
    fn a_mover_thins_the_mist_where_it_stands_in_this_frame() {
        // The one copy was read the frame after: BILL's smoke was cut out along the outline CLEFAIRY had a frame before, and a
        // clean strip of the room stood sharp beside her. This frame's solid things are copied ahead of the see-through pass.
        assert_eq!(SOLID_BETWEEN, (Node3d::MainTransmissivePass, Node3d::MainTransparentPass));
        let (far, sea, mover) = (0.01, 0.02, 0.05);
        assert_eq!(behind_it(far, mover, mover), far, "where the mover stood a frame ago, nothing of it is left");
        assert_eq!(behind_it(mover, far, far), mover, "where it has come, it is there at once");
        assert_eq!(behind_it(far, far, sea), sea, "the sea, which draws its depth in the see-through pass");
        assert_eq!(behind_it(mover, far, sea), mover, "a mover ahead of the sea");
        assert_eq!(behind_it(sea, mover, mover), sea, "a mover that has left the water");
    }

    #[test]
    fn the_scene_camera_lends_its_depth() {
        let (camera, CopiesDepth) = lender();
        let usages = TextureUsages::from(camera.depth_texture_usages);
        assert!(usages.contains(TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC), "{usages:?}");
        let picture = new_depth_picture(64, 36);
        let d = &picture.texture_descriptor;
        assert_eq!((d.format, d.size.width, d.size.height, d.size.depth_or_array_layers), (TextureFormat::Depth32Float, 64, 36, 3));
        assert!(d.usage.contains(TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC), "{:?}", d.usage);
        assert!(picture.data.is_none() && !picture.copy_on_resize, "a depth picture takes no bytes of ours");
    }
}
