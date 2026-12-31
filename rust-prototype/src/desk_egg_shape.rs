//! The shapes and the painted shell of the desk's POKeMON EGG and its case (BUG-5e1a7c79), as pure rules: nothing here draws.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};

/// The egg: 0.47 m tall, narrower at the top.
pub(crate) const EGG_TALL: f32 = 0.47;
/// Its widest half: three quarters as wide as tall.
pub(crate) const EGG_HALF_WIDE: f32 = 0.175;
/// The shell's cream.
pub(crate) const CREAM: [u8; 3] = [255, 232, 174];
/// The bright spot colours: green (the games' own), orange, pink, blue, violet.
pub(crate) const SPOT_COLOURS: [[u8; 3]; 5] = [[74, 186, 84], [245, 137, 36], [236, 82, 150], [52, 150, 232], [152, 92, 214]];
/// (height as a share of the egg's, turn as a share of a whole one, half-width in metres, colour).
const SPOTS: [(f32, f32, f32, usize); 18] = [
    (0.42, 0.25, 0.082, 0), (0.70, 0.13, 0.052, 1), (0.64, 0.38, 0.046, 2), (0.20, 0.10, 0.050, 3),
    (0.17, 0.39, 0.042, 4), (0.45, 0.52, 0.062, 1), (0.78, 0.62, 0.044, 3), (0.28, 0.69, 0.070, 2),
    (0.58, 0.82, 0.075, 4), (0.20, 0.90, 0.040, 0), (0.45, 0.00, 0.048, 2), (0.90, 0.30, 0.030, 3),
    (0.58, 0.20, 0.040, 4), (0.32, 0.17, 0.034, 1), (0.82, 0.90, 0.032, 0), (0.36, 0.80, 0.036, 3), (0.66, 0.70, 0.038, 1), (0.12, 0.62, 0.032, 0),
];
/// The painted picture's size.
pub(crate) const PICTURE: (u32, u32) = (256, 256);

/// The egg's half-width at height share `t` (0 its foot, 1 its tip) by the rule used where Let's Go's mesh is not there.
pub(crate) fn egg_radius(t: f32) -> f32 {
    // An ellipse drawn in toward the top, so the top is narrower than the foot.
    let c = 2. * t.clamp(0., 1.) - 1.;
    EGG_HALF_WIDE * (1. - c * c).max(0.).sqrt() * (1. - 0.14 * c) / 1.0099
}

/// A turned shape: `profile` is (radius, height) from the foot up, turned about y in `sides` steps. `u` runs once round, `v` is the
/// height's share of the profile's run from its lowest to its highest.
pub(crate) fn lathe(profile: &[(f32, f32)], sides: usize) -> Mesh {
    let low = profile.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let high = profile.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let tall = (high - low).max(1e-6);
    let (mut at, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, &(r, y)) in profile.iter().enumerate() {
        let before = profile[i.saturating_sub(1)];
        let after = profile[(i + 1).min(profile.len() - 1)];
        let (dr, dy) = (after.0 - before.0, after.1 - before.1);
        let n = Vec2::new(dy, -dr).normalize_or_zero();
        for s in 0..=sides {
            let u = s as f32 / sides as f32;
            let (sin, cos) = (u * TAU).sin_cos();
            at.push([r * sin, y, r * cos]);
            normals.push([n.x * sin, n.y, n.x * cos]);
            uvs.push([u, (y - low) / tall]);
        }
    }
    let ring = sides as u32 + 1;
    for i in 0..profile.len() as u32 - 1 {
        for s in 0..sides as u32 {
            let a = i * ring + s;
            indices.extend([a, a + 1, a + ring + 1, a, a + ring + 1, a + ring]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// A round rod of `radius` along `path`, `sides` round it, its faces outward and smooth. Its ends are open: each stands in another part.
pub(crate) fn tube(path: &[Vec3], radius: f32, sides: usize) -> Mesh {
    let (mut at, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut out = Vec3::ZERO;
    for (i, &p) in path.iter().enumerate() {
        let along = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize_or_zero();
        // (the way out is carried from the ring before, so the rod does not twist)
        out = (out - along * out.dot(along)).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector());
        let other = along.cross(out);
        for s in 0..=sides {
            let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
            let n = out * cos + other * sin;
            at.push((p + n * radius).to_array());
            normals.push(n.to_array());
            uvs.push([s as f32 / sides as f32, i as f32 / (path.len() - 1).max(1) as f32]);
        }
    }
    let ring = sides as u32 + 1;
    for i in 0..path.len() as u32 - 1 {
        for s in 0..sides as u32 {
            let a = i * ring + s;
            indices.extend([a, a + 1, a + ring + 1, a, a + ring + 1, a + ring]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// `lathe`'s rows over part of a turn: from `from` to `to` (radians round y, 0 toward +z) in `steps`.
pub(crate) fn patch(profile: &[(f32, f32)], from: f32, to: f32, steps: usize) -> Mesh {
    let (mut at, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, &(r, y)) in profile.iter().enumerate() {
        let before = profile[i.saturating_sub(1)];
        let after = profile[(i + 1).min(profile.len() - 1)];
        let n = Vec2::new(after.1 - before.1, before.0 - after.0).normalize_or_zero();
        for s in 0..=steps {
            let u = s as f32 / steps as f32;
            let (sin, cos) = (from + (to - from) * u).sin_cos();
            at.push([r * sin, y, r * cos]);
            normals.push([n.x * sin, n.y, n.x * cos]);
            uvs.push([u, i as f32 / (profile.len() - 1).max(1) as f32]);
        }
    }
    let ring = steps as u32 + 1;
    for i in 0..profile.len() as u32 - 1 {
        for s in 0..steps as u32 {
            let a = i * ring + s;
            indices.extend([a, a + 1, a + ring + 1, a, a + ring + 1, a + ring]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// A flat slab on the outline `corners` (x, z; round in either direction, no dent), from y 0 up to `tall`: its top and its sides.
pub(crate) fn slab(corners: &[Vec2], tall: f32) -> Mesh {
    let middle = corners.iter().sum::<Vec2>() / corners.len() as f32;
    let (mut at, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut face = |points: &[Vec3], out: Vec3| {
        let first = at.len() as u32;
        for p in points {
            at.push(p.to_array());
            normals.push(out.to_array());
            uvs.push([0.0f32; 2]);
        }
        for i in 1..points.len() as u32 - 1 {
            // (outward winding, whichever way round the outline is given)
            let turned = (points[i as usize] - points[0]).cross(points[i as usize + 1] - points[0]).dot(out) < 0.;
            let (a, b) = if turned { (i + 1, i) } else { (i, i + 1) };
            indices.extend([first, first + a, first + b]);
        }
    };
    let up = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    face(&corners.iter().map(|&p| up(p, tall)).collect::<Vec<_>>(), Vec3::Y);
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let mut out = (b - a).perp().normalize_or_zero();
        if out.dot((a + b) / 2. - middle) < 0. {
            out = -out;
        }
        face(&[up(a, 0.), up(b, 0.), up(b, tall), up(a, tall)], Vec3::new(out.x, 0., out.y));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// The egg by rule: its foot at y 0, its tip at `EGG_TALL`.
pub(crate) fn rule_egg() -> (Vec<[f32; 3]>, Vec<u32>) {
    const RINGS: usize = 32;
    let profile: Vec<(f32, f32)> = (0..=RINGS).map(|i| {
        // Rings close together at the two ends, where the outline turns fastest.
        let t = (1. - (PI * i as f32 / RINGS as f32).cos()) / 2.;
        (egg_radius(t), t * EGG_TALL)
    }).collect();
    let mesh = lathe(&profile, 48);
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { unreachable!() };
    let indices = mesh.indices().map(|i| i.iter().map(|i| i as u32).collect()).unwrap_or_default();
    (at.clone(), indices)
}

/// The points and triangles of a model's mesh (Let's Go's egg is in its own units, its middle off its foot): stood with its foot at y 0,
/// its axis on y, `EGG_TALL` tall, no wider than `EGG_HALF_WIDE` each side. None where the mesh is not a solid to read.
pub(crate) fn stood(mesh: &Mesh) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    let VertexAttributeValues::Float32x3(at) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)? else { return None };
    let indices: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
    let low = at.iter().fold([f32::MAX; 3], |m, p| [m[0].min(p[0]), m[1].min(p[1]), m[2].min(p[2])]);
    let high = at.iter().fold([f32::MIN; 3], |m, p| [m[0].max(p[0]), m[1].max(p[1]), m[2].max(p[2])]);
    let (tall, wide) = (high[1] - low[1], (high[0] - low[0]).max(high[2] - low[2]));
    if !(tall > 0. && wide > 0.) || indices.len() < 3 {
        return None;
    }
    let up = EGG_TALL / tall;
    let out = (up).min(2. * EGG_HALF_WIDE / wide);
    let at = at.iter().map(|p| [(p[0] - (low[0] + high[0]) / 2.) * out, (p[1] - low[1]) * up, (p[2] - (low[2] + high[2]) / 2.) * out]).collect();
    Some((at, indices))
}

/// The egg's mesh with the painted picture's own coordinates: `u` once round the axis, `v` from the tip (0) to the foot (1). Every
/// triangle gets its own three points, so the one seam never stretches the whole picture across a triangle; normals are smooth.
pub(crate) fn shell_mesh(at: &[[f32; 3]], indices: &[u32]) -> Mesh {
    // Smooth normals by place: points that lie together (a model's seam) share one.
    let key = |p: [f32; 3]| [(p[0] * 2000.).round() as i32, (p[1] * 2000.).round() as i32, (p[2] * 2000.).round() as i32];
    let mut sums: std::collections::HashMap<[i32; 3], Vec3> = std::collections::HashMap::new();
    let middle = Vec3::new(0., EGG_TALL / 2., 0.);
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[t[k] as usize]));
        let mut n = (b - a).cross(c - a);
        if n.dot((a + b + c) / 3. - middle) < 0. {
            n = -n;
        }
        for k in 0..3 {
            *sums.entry(key(at[t[k] as usize])).or_default() += n;
        }
    }
    let (mut points, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for t in indices.chunks_exact(3) {
        let mut tri = [0, 1, 2].map(|k| Vec3::from(at[t[k] as usize]));
        // Outward winding, so the shell's back is not what is drawn.
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot((tri[0] + tri[1] + tri[2]) / 3. - middle) < 0. {
            tri.swap(1, 2);
        }
        let mut u = tri.map(|p| (p.x.atan2(p.z) / TAU).rem_euclid(1.));
        let on_axis = tri.map(|p| p.x.hypot(p.z) < 1e-4);
        let top = u.iter().zip(on_axis).filter(|(_, a)| !a).fold(0f32, |m, (u, _)| m.max(*u));
        for (u, a) in u.iter_mut().zip(on_axis) {
            if !a && top - *u > 0.5 {
                *u += 1.;
            }
        }
        // A tip has no turn of its own: the two others' middle.
        let others: Vec<f32> = u.iter().zip(on_axis).filter(|(_, a)| !a).map(|(u, _)| *u).collect();
        for (u, a) in u.iter_mut().zip(on_axis) {
            if a && !others.is_empty() {
                *u = others.iter().sum::<f32>() / others.len() as f32;
            }
        }
        for k in 0..3 {
            points.push(tri[k].to_array());
            normals.push(sums.get(&key(tri[k].to_array())).copied().unwrap_or(Vec3::Y).normalize_or(Vec3::Y).to_array());
            uvs.push([u[k], 1. - tri[k].y / EGG_TALL]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// The colour the shell has at point `p` of an egg stood with its foot at the origin: cream, or one of the bright spots, its edge soft
/// and uneven.
pub(crate) fn shell_colour(p: Vec3) -> [u8; 3] {
    let mut colour = CREAM.map(f32::from);
    for (i, &(height, turn, size, which)) in SPOTS.iter().enumerate() {
        let r = egg_radius(height);
        let (sin, cos) = (turn * TAU).sin_cos();
        let d = p - Vec3::new(r * sin, height * EGG_TALL, r * cos);
        // The edge wanders in and out, each spot its own way.
        let wander = 1. + 0.16 * ((d.x * 90. + i as f32).sin() + (d.y * 110. + 2. * i as f32).sin() + (d.z * 70.).sin()) / 1.5;
        let cover = ((size * 1.15 * wander - d.length()) / 0.008 + 0.5).clamp(0., 1.);
        for (c, s) in colour.iter_mut().zip(SPOT_COLOURS[which]) {
            *c += (f32::from(s) - *c) * cover;
        }
    }
    colour.map(|c| c.round() as u8)
}

/// The shell's picture, painted on the egg's own outline (`radius` per row of the picture, from the tip down).
pub(crate) fn shell_picture() -> Image {
    let (w, h) = PICTURE;
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for j in 0..h {
        let t = 1. - (j as f32 + 0.5) / h as f32;
        let r = egg_radius(t);
        for i in 0..w {
            let (sin, cos) = ((i as f32 + 0.5) / w as f32 * TAU).sin_cos();
            let [red, green, blue] = shell_colour(Vec3::new(r * sin, t * EGG_TALL, r * cos));
            data.extend([red, green, blue, 255]);
        }
    }
    let mut image = Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    image
}

/// The egg's lean at `secs`: every few seconds three short rocks, as the hatching scene's, each smaller than the one before; else still.
pub(crate) fn rock(secs: f32) -> f32 {
    const EVERY: f32 = 5.;
    const ONE: f32 = 0.32;
    let t = secs.rem_euclid(EVERY);
    if t >= 3. * ONE {
        return 0.;
    }
    let k = (t / ONE).floor();
    0.16 * (1. - 0.25 * k) * (TAU * (t / ONE - k)).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(m: &Mesh) -> &Vec<[f32; 3]> {
        match m.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v,
            _ => panic!("no points"),
        }
    }

    #[test]
    fn the_egg_is_an_egg_narrower_at_the_top_and_stands_on_its_foot() {
        let (at, indices) = rule_egg();
        let widest = |a: f32, b: f32| at.iter().filter(|p| p[1] >= a * EGG_TALL && p[1] <= b * EGG_TALL).map(|p| p[0].hypot(p[2])).fold(0., f32::max);
        assert!(widest(0.70, 0.80) < widest(0.20, 0.30) - 0.01, "narrower at the top");
        assert!((widest(0., 1.) - EGG_HALF_WIDE).abs() < 0.01);
        assert!(at.iter().any(|p| p[1].abs() < 1e-5) && at.iter().any(|p| (p[1] - EGG_TALL).abs() < 1e-5));
        let shell = shell_mesh(&at, &indices);
        let Some(VertexAttributeValues::Float32x2(uvs)) = shell.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!("no picture coordinates") };
        assert!(uvs.chunks_exact(3).all(|t| t.iter().all(|a| t.iter().all(|b| (a[0] - b[0]).abs() < 0.5))), "no triangle spans the picture");
        for t in positions(&shell).chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(t[k]));
            assert!((b - a).cross(c - a).dot((a + b + c) / 3. - Vec3::Y * EGG_TALL / 2.) >= -1e-9, "every face looks out");
        }
    }

    #[test]
    fn a_models_mesh_is_stood_to_the_eggs_size() {
        let (at, indices) = rule_egg();
        let big: Vec<[f32; 3]> = at.iter().map(|p| [p[0] * 150. + 3., p[1] * 150. - 37., p[2] * 150.]).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, big).with_inserted_indices(Indices::U32(indices));
        let (back, _) = stood(&mesh).unwrap();
        for (a, b) in at.iter().zip(&back) {
            assert!(Vec3::from(*a).distance(Vec3::from(*b)) < 1e-3);
        }
    }

    /// The owner's "more colorful": several bright colours, painted on the shell itself, much cream left between.
    #[test]
    fn the_shell_is_cream_with_spots_of_many_bright_colours() {
        let image = shell_picture();
        let pixels: Vec<[u8; 3]> = image.data.as_ref().unwrap().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect();
        let share = |c: [u8; 3]| pixels.iter().filter(|p| **p == c).count() as f32 / pixels.len() as f32;
        for c in SPOT_COLOURS {
            assert!(share(c) > 0.015, "{c:?} {}", share(c));
        }
        assert!((0.35..0.75).contains(&share(CREAM)), "{}", share(CREAM));
    }

    #[test]
    fn it_rocks_three_times_and_then_stands_still() {
        let leans: Vec<f32> = (0..500).map(|i| rock(i as f32 * 0.01)).collect();
        assert!(leans.iter().all(|a| a.abs() <= 0.16));
        assert!(leans[100..].iter().all(|a| *a == 0.), "still after the rocks");
        let turns = leans[..100].windows(2).filter(|w| w[0] >= 0. && w[1] < 0.).count();
        assert_eq!(turns, 3);
    }
}
