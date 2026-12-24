//! The scene camera's depth, copied after the solid things are drawn and ahead of the see-through ones into a picture a material
//! can read: a soft particle (Let's Go's mist) thins where the solid scene comes up close behind it. The copy holds exactly what was
//! drawn, so a wall the cutaway cleared hides nothing.
use bevy::prelude::*;

/// The copy of the scene camera's depth.
#[derive(Resource, Clone)]
pub(super) struct SceneDepth(pub Handle<Image>);

/// The camera whose depth is copied.
#[derive(Component, Clone, Copy)]
pub(super) struct CopiesDepth;

/// The scene camera's own `Camera3d`, its depth open to the copy.
pub(super) fn lender() -> (Camera3d, CopiesDepth) {
    (Camera3d::default(), CopiesDepth)
}

/// The picture the depth is copied into, `width` by `height` as the scene's own.
pub(super) fn new_depth_picture(width: u32, height: u32) -> Image {
    let mut image = Image::default();
    image.resize(bevy::render::render_resource::Extent3d { width, height, depth_or_array_layers: 1 });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{TextureFormat, TextureUsages};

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
