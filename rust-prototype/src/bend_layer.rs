//! What bends the scene behind it (made_move.rs, `bend`) is drawn after everything else of the scene, the move's own lights
//! included: by a second camera on the scene picture, over the colour and the depth the scene camera left, from a copy of the
//! colour made in that same frame. Bent parts that overlap read the same copy. Never a picture of an earlier frame.
use bevy::camera::visibility::RenderLayers;
use bevy::camera::Camera3dDepthLoadOp;
use bevy::core_pipeline::core_3d::graph::Node3d;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::Hdr;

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
