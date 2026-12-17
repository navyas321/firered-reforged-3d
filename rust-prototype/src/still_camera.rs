//! The camera line beside each field still (row sky-band-check, receipts 12-06 #15: the Route 3 green line in the sky).
//!
//! The moment a field still is released (`flat_check::shoot`, `shoot_then`), the scene camera that draws that frame is written to `<still>.camera.json`
//! (the still's own name with `.camera.json` for `.png`): its eye, forward, up and right (the camera's GlobalTransform, the one the renderer reads),
//! its projection (kind, vertical fov and aspect, near and far; an orthographic view says its kind and scale) and the picture's size (the camera's
//! viewport, the size of the picture it draws). Nothing is recomputed from the still's spec: the pitch of a test still is eased and lifted by the
//! view (presentation.rs `eased_view`) and is not the camera's tilt.
//!
//! Read by `tools/letsgo/sky_band_pixels.py` (the pixel check of the sky band: the horizon row of each column comes from this line, and only the pixels above
//! it are judged). A still with no camera line there is "not checked", never passed. Only test runs write it.
use super::*;
use std::path::Path;

/// The camera line of one frame (an `Err` names why none could be made). A projection the check cannot read a horizon from (an orthographic or custom
/// one) still gets its line, which says its kind.
pub(super) fn line(cam: &Camera, projection: &Projection, at: &GlobalTransform) -> Result<serde_json::Value, String> {
    let size = cam.physical_viewport_size().ok_or("the camera has no picture size yet")?;
    let v = |d: Vec3| serde_json::json!([d.x, d.y, d.z]);
    let mut out = serde_json::json!({
        "eye": v(at.translation()),
        "forward": v(*at.forward()),
        "up": v(*at.up()),
        "right": v(*at.right()),
        "size": [size.x, size.y],
    });
    let extra = match projection {
        Projection::Perspective(p) => serde_json::json!({"kind": "perspective", "fov_y": p.fov, "aspect": p.aspect_ratio, "near": p.near, "far": p.far}),
        Projection::Orthographic(o) => serde_json::json!({"kind": "orthographic", "scale": o.scale, "near": o.near, "far": o.far}),
        Projection::Custom(_) => serde_json::json!({"kind": "custom"}),
    };
    out.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Ok(out)
}

/// Writes the camera line beside `file` (queued by `flat_check::shoot` the frame the still is taken). An old line of that name is removed first, so
/// a still never reads another picture's camera; a still with no active scene camera (a menu) gets none, and is "not checked" for it.
pub(super) fn write(world: &mut bevy::ecs::world::World, file: &Path) {
    let to = file.with_extension("camera.json");
    match std::fs::remove_file(&to) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("still camera: the old camera line {} could not be removed: {e}", to.display()),
    }
    let mut cams = world.query_filtered::<(&Camera, &Projection, &GlobalTransform), With<SceneCamera>>();
    let mut active = cams.iter(world).filter(|(c, _, _)| c.is_active);
    let Some((cam, projection, at)) = active.next() else { return };
    if active.next().is_some() {
        panic!("still camera: more than one active scene camera draws the frame of {}: the camera line would be a guess", file.display());
    }
    let text = match line(cam, projection, at) {
        Ok(l) => l.to_string(),
        Err(why) => panic!("still camera: the camera line of {} could not be made: {why}", file.display()),
    };
    if let Err(e) = std::fs::write(&to, text) {
        panic!("still camera: the camera line {} could not be written: {e}", to.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::Viewport;

    fn world_with(projection: Projection, at: Transform) -> bevy::ecs::world::World {
        let mut w = bevy::ecs::world::World::new();
        let camera = Camera { viewport: Some(Viewport { physical_size: UVec2::new(1600, 900), ..default() }), ..default() };
        w.spawn((camera, projection, GlobalTransform::from(at), SceneCamera));
        w
    }

    fn read(file: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(file.with_extension("camera.json")).unwrap()).unwrap()
    }

    fn dir(name: &str) -> firered_native_prototype::TestPath {
        let d = firered_native_prototype::TestPath::new(format!("fr3d-still-camera-{name}-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The line written beside a still holds the values of the camera that draws the frame (the GlobalTransform and Projection the renderer reads), exactly.
    #[test]
    fn the_written_line_is_the_frames_own_camera() {
        let at = Transform::from_xyz(5., 3., 9.).looking_at(Vec3::new(5., 0.4, 2.), Vec3::Y);
        let projection = Projection::Perspective(PerspectiveProjection { fov: 60_f32.to_radians(), aspect_ratio: 16. / 9., near: 0.05, far: 700., ..default() });
        let mut w = world_with(projection.clone(), at);
        let folder = dir("perspective");
        let still = folder.join("tour-route3-n.png");
        write(&mut w, &still);
        let got = read(&still);
        let g = GlobalTransform::from(at);
        // The file holds each f32 as its shortest decimal; read back as f32 it is the camera's own value, bit for bit.
        let v3 = |k: &str| got[k].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect::<Vec<f32>>();
        let one = |k: &str| got[k].as_f64().unwrap() as f32;
        assert_eq!(got["kind"], "perspective");
        assert_eq!(v3("eye"), g.translation().to_array().to_vec());
        assert_eq!(v3("forward"), (*g.forward()).to_array().to_vec());
        assert_eq!(v3("up"), (*g.up()).to_array().to_vec());
        assert_eq!(v3("right"), (*g.right()).to_array().to_vec());
        assert_eq!(got["size"], serde_json::json!([1600, 900]));
        let Projection::Perspective(p) = projection else { unreachable!() };
        assert_eq!((one("fov_y"), one("aspect"), one("near"), one("far")), (p.fov, p.aspect_ratio, p.near, p.far));
    }

    #[test]
    fn an_orthographic_view_says_its_kind_and_its_scale_near_and_far() {
        let folder = dir("ortho");
        let still = folder.join("a.png");
        let ortho = OrthographicProjection::default_3d();
        let mut w = world_with(Projection::Orthographic(ortho.clone()), Transform::from_xyz(0., 24., 22.).looking_at(Vec3::ZERO, Vec3::Y));
        write(&mut w, &still);
        let got = read(&still);
        assert_eq!(got["kind"], "orthographic");
        let one = |k: &str| got[k].as_f64().unwrap() as f32;
        assert_eq!((one("scale"), one("near"), one("far")), (ortho.scale, ortho.near, ortho.far));
    }

    #[test]
    fn a_still_with_no_active_scene_camera_removes_the_old_line_of_that_name() {
        let folder = dir("ortho_gone");
        let still = folder.join("a.png");
        let mut w = world_with(Projection::Orthographic(OrthographicProjection::default_3d()), Transform::from_xyz(0., 24., 22.).looking_at(Vec3::ZERO, Vec3::Y));
        write(&mut w, &still);
        assert!(still.with_extension("camera.json").exists());
        // No active scene camera (a menu): the old line is gone, not left for the next picture of that name.
        let mut none = bevy::ecs::world::World::new();
        write(&mut none, &still);
        assert!(!still.with_extension("camera.json").exists());
    }
}
