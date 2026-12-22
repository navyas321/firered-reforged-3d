//! A tour still's `name_at` (or `pick`; shots.json `"name_at": [[px, py], ...]`, pixels of the picture, 0,0 its top left): the ray of each pixel from the scene camera
//! against every mesh drawn in the scene, the hits nearest first, written into the still's `<name>.camera.json` as `"picks"`. Each hit names the piece:
//! the scene file (the `LetsGoScene` its entity stands under), the node's own name and the names above it, the mesh and material assets, the triangle's
//! number in the mesh and the distance along the ray; for a piece the game draws itself, the line of the code that spawned it (`made_at`). The run's log gets one line a hit. Two pieces that fight for a pixel (a decal laid on the ground) are the first two hits, a
//! hair apart. A tool for naming what draws a faulty pixel (BUG-37debd39): it changes nothing the game draws. Only tour runs ask for it.
use super::*;
use std::path::Path;

/// The ray of the pixel (`px`, `py`) of a picture, from the camera line of `still_camera::line`: (origin, unit direction).
pub(super) fn pixel_ray(line: &serde_json::Value, px: f32, py: f32) -> Option<(Vec3, Vec3)> {
    let v3 = |k: &str| {
        let a = line[k].as_array()?;
        Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))
    };
    let (eye, forward, up, right) = (v3("eye")?, v3("forward")?, v3("up")?, v3("right")?);
    let (w, h) = (line["size"][0].as_f64()? as f32, line["size"][1].as_f64()? as f32);
    let (fov, aspect) = (line["fov_y"].as_f64()? as f32, line["aspect"].as_f64()? as f32);
    let (x, y) = ((px + 0.5) / w * 2. - 1., 1. - (py + 0.5) / h * 2.);
    let t = (fov / 2.).tan();
    Some((eye, (forward + right * (x * t * aspect) + up * (y * t)).normalize()))
}

/// Every hit of the ray (`origin`, `dir`, in the mesh's own space; the same parameter in any space the mesh is moved by an affine map to) on the triangles of
/// `mesh`: (triangle number, distance in units of `dir`). Both faces count: a decal seen from below is a hit too.
pub(super) fn ray_hits(origin: Vec3, dir: Vec3, mesh: &Mesh) -> Vec<(usize, f32)> {
    let Ok(tris) = mesh.triangles() else { return Vec::new() };
    let mut out = Vec::new();
    for (i, t) in tris.enumerate() {
        let [a, b, c] = t.vertices;
        let (e1, e2) = (b - a, c - a);
        let p = dir.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-12 {
            continue;
        }
        let inv = 1. / det;
        let s = origin - a;
        let u = s.dot(p) * inv;
        if !(0. ..=1.).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = dir.dot(q) * inv;
        if v < 0. || u + v > 1. {
            continue;
        }
        let d = e2.dot(q) * inv;
        if d > 0. {
            out.push((i, d));
        }
    }
    out
}

/// The hits of one pixel's ray on every mesh of the world, nearest first, at most `limit`.
fn hits_of(world: &mut bevy::ecs::world::World, origin: Vec3, dir: Vec3, limit: usize) -> Vec<serde_json::Value> {
    let mut found: Vec<(f32, serde_json::Value)> = Vec::new();
    let mut q = world.query::<(Entity, &Mesh3d, &GlobalTransform, Option<&InheritedVisibility>)>();
    let rows: Vec<(Entity, Handle<Mesh>, GlobalTransform, bool)> = q.iter(world).map(|(e, m, g, v)| (e, m.0.clone(), *g, v.is_none_or(|v| v.get()))).collect();
    for (entity, handle, at, visible) in rows {
        let Some(mesh) = world.resource::<Assets<Mesh>>().get(&handle) else { continue };
        let inverse = at.affine().inverse();
        let (o, d) = (inverse.transform_point3(origin), inverse.transform_vector3(dir));
        for (tri, t) in ray_hits(o, d, mesh) {
            // `d` is not unit when the mesh is scaled, and t is then the same parameter along the unit world direction.
            let material = world.get::<MeshMaterial3d<StandardMaterial>>(entity).map(|m| format!("{:?}", m.0.id()));
            let (names, scene, made_at) = lineage(world, entity);
            found.push((t, serde_json::json!({
                "made_at": made_at,
                "distance": t, "visible": visible, "triangle": tri, "node": names.first(), "above": names.iter().skip(1).collect::<Vec<_>>(),
                "scene": scene, "mesh": format!("{:?}", handle.id()), "material": material,
                "point": (origin + dir * t).to_array(),
            })));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().take(limit).map(|(_, v)| v).collect()
}

/// The entity's own name and its ancestors' (nearest first), the scene file of the `LetsGoScene` above it, and the line that spawned it (`SpawnedAt`,
/// its own or the nearest ancestor's).
fn lineage(world: &bevy::ecs::world::World, entity: Entity) -> (Vec<String>, Option<String>, Option<String>) {
    let (mut names, mut scene, mut at) = (Vec::new(), None, Some(entity));
    let mut made = None;
    while let Some(e) = at {
        if let Some(n) = world.get::<Name>(e) {
            names.push(n.as_str().to_string());
        }
        if scene.is_none() {
            scene = world.get::<super::presentation::LetsGoScene>(e).map(|s| s.0.clone());
        }
        if made.is_none() {
            made = world.get::<super::presentation::SpawnedAt>(e).map(|s| format!("{}:{}", s.0.file().replace('\\', "/"), s.0.line()));
        }
        at = world.get::<ChildOf>(e).map(|c| c.parent());
    }
    (names, scene, made)
}

/// The log's line of one hit.
fn hit_line(file: &Path, pixel: [f32; 2], n: usize, hit: &serde_json::Value) -> String {
    let s = |k: &str| hit[k].as_str().unwrap_or("-");
    let shot = file.file_name().map_or_else(String::new, |f| f.to_string_lossy().replace(".camera.json", ""));
    format!(
        "name_at: {shot} ({}, {}) #{n}: {:.2} away, name {}, scene {}, made at {}, mesh {}, material {}{}",
        pixel[0], pixel[1], hit["distance"].as_f64().unwrap_or(0.), s("node"), s("scene"), s("made_at"), s("mesh"), s("material"),
        if hit["visible"] == false { ", hidden" } else { "" }
    )
}

/// Adds `"picks"` to the still's camera line `file` (`<name>.camera.json`, already written): for each pixel, the hits of its ray, nearest first.
pub(super) fn append(world: &mut bevy::ecs::world::World, file: &Path, pixels: &[[f32; 2]]) {
    let Ok(text) = std::fs::read(file) else { return eprintln!("pick: no camera line {} to add to", file.display()) };
    let Ok(mut record) = serde_json::from_slice::<serde_json::Value>(&text) else { return eprintln!("pick: {} is not json", file.display()) };
    let mut cams = world.query_filtered::<(&Camera, &Projection, &GlobalTransform), With<SceneCamera>>();
    let Some(line) = cams.iter(world).find(|(c, _, _)| c.is_active).and_then(|(c, p, g)| super::still_camera::line(c, p, g).ok()) else {
        return eprintln!("pick: no active scene camera for {}", file.display());
    };
    let mut picks = Vec::new();
    for [px, py] in pixels {
        let hits = match pixel_ray(&line, *px, *py) {
            Some((o, d)) => hits_of(world, o, d, 12),
            None => Vec::new(),
        };
        for (n, h) in hits.iter().enumerate() {
            eprintln!("{}", hit_line(file, [*px, *py], n, h));
        }
        picks.push(serde_json::json!({ "pixel": [px, py], "hits": hits }));
    }
    record["picks"] = serde_json::Value::Array(picks);
    if let Err(e) = std::fs::write(file, serde_json::to_string_pretty(&record).unwrap_or_default()) {
        eprintln!("pick: {} not written: {e}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::Viewport;
    use bevy::mesh::{Indices, PrimitiveTopology};

    /// A flat square of side 2 centred on (0, y, 0), facing up.
    fn quad(y: f32) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1., y, -1.], [1., y, -1.], [1., y, 1.], [-1., y, 1.]])
            .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]))
    }

    #[test]
    fn a_pixels_ray_looks_along_the_camera_at_the_middle_and_to_the_side_at_the_edge() {
        let line = serde_json::json!({"eye": [0., 5., 0.], "forward": [0., -1., 0.], "up": [0., 0., -1.], "right": [1., 0., 0.], "size": [100, 100], "fov_y": std::f32::consts::FRAC_PI_2, "aspect": 1.0});
        let (o, d) = pixel_ray(&line, 49.5, 49.5).unwrap();
        assert_eq!(o, Vec3::new(0., 5., 0.));
        assert!((d - Vec3::NEG_Y).length() < 1e-5, "the middle pixel looks straight down: {d:?}");
        let (_, right) = pixel_ray(&line, 99.5, 49.5).unwrap();
        assert!(right.x > 0.6 && right.y < 0. && right.z.abs() < 1e-5, "the right edge looks to the camera's right: {right:?}");
        let (_, top) = pixel_ray(&line, 49.5, 0.5).unwrap();
        assert!(top.z < -0.6, "the top row looks along the camera's up: {top:?}");
    }

    #[test]
    fn a_ray_hits_each_triangle_it_crosses_and_misses_the_rest() {
        let m = quad(0.);
        let hits = ray_hits(Vec3::new(0.5, 3., 0.25), Vec3::NEG_Y, &m);
        assert_eq!(hits.len(), 1);
        assert!((hits[0].1 - 3.).abs() < 1e-6);
        assert!(ray_hits(Vec3::new(2., 3., 0.), Vec3::NEG_Y, &m).is_empty(), "beside the square");
        assert!(ray_hits(Vec3::new(0., -3., 0.), Vec3::NEG_Y, &m).is_empty(), "behind the origin");
    }

    /// The decal 2 cm over the ground and the ground under it are the first two hits of a pixel, in that order, each with its own node, the names above
    /// it and the scene file; a piece off the ray is not there.
    #[test]
    fn a_decal_over_the_ground_names_both_pieces_nearest_first() {
        let mut w = bevy::ecs::world::World::new();
        let mut meshes = Assets::<Mesh>::default();
        let (ground, decal, aside) = (meshes.add(quad(0.)), meshes.add(quad(0.02)), meshes.add(quad(1.)));
        w.insert_resource(meshes);
        let scene = w.spawn((super::super::presentation::LetsGoScene("saffron_connection_fills.glb".into(), 0), Name::new("scene root"))).id();
        let at = |x: f32| GlobalTransform::from(Transform::from_xyz(x, 0., 0.));
        w.spawn((Mesh3d(ground), at(0.), Name::new("ground_1"), ChildOf(scene)));
        w.spawn((Mesh3d(decal), at(0.), Name::new("shadow_1"), ChildOf(scene)));
        w.spawn((Mesh3d(aside), at(10.), Name::new("far_away"), ChildOf(scene)));
        // a piece the game draws itself: no name, no scene file, only where it was spawned
        let own = w.resource_mut::<Assets<Mesh>>().add(quad(-0.5));
        let here = std::panic::Location::caller();
        w.spawn((Mesh3d(own), at(0.), super::super::presentation::SpawnedAt(here)));
        let camera = Camera { viewport: Some(Viewport { physical_size: UVec2::new(100, 100), ..default() }), ..default() };
        let projection = Projection::Perspective(PerspectiveProjection { fov: std::f32::consts::FRAC_PI_2, aspect_ratio: 1.0, near: 0.05, far: 100., ..default() });
        w.spawn((camera, projection, GlobalTransform::from(Transform::from_xyz(0., 5., 0.).looking_at(Vec3::ZERO, Vec3::NEG_Z)), SceneCamera));
        let folder = firered_native_prototype::TestPath::new(format!("fr3d-pick-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.camera.json");
        std::fs::write(&file, "{\"shot\": \"a\"}").unwrap();
        append(&mut w, &file, &[[49., 49.], [0., 0.]]);
        let got: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(got["shot"], "a", "the line's own record stays");
        let hits = got["picks"][0]["hits"].as_array().unwrap();
        assert_eq!(hits.len(), 3, "the decal, the ground and the game's own piece, nothing else: {hits:?}");
        let made = hits[2]["made_at"].as_str().unwrap();
        assert!(made.ends_with(&format!("pick.rs:{}", here.line())) && hits[2]["node"].is_null() && hits[2]["scene"].is_null(), "{made}");
        assert!(hits[0]["made_at"].is_null(), "a scene file's piece was not spawned by a line of the game's");
        let line = hit_line(&file, [49., 49.], 2, &hits[2]);
        assert!(line.starts_with("name_at: a (49, 49) #2: ") && line.contains(made), "{line}");
        assert_eq!((hits[0]["node"].as_str(), hits[1]["node"].as_str()), (Some("shadow_1"), Some("ground_1")));
        assert_eq!(hits[0]["scene"], "saffron_connection_fills.glb");
        assert_eq!(hits[0]["above"][0], "scene root");
        let gap = hits[1]["distance"].as_f64().unwrap() - hits[0]["distance"].as_f64().unwrap();
        assert!((gap - 0.02).abs() < 1e-4, "the two pieces lie 2 cm apart along the ray: {gap}");
        assert!(got["picks"][1]["hits"].as_array().unwrap().is_empty(), "a corner pixel that crosses nothing has no hits");
    }
}
