//! C17 (common issue "a line or plane in the sky", owner photo route3-green-sky-line; row c17-sky-band-picture-check): every outdoor picture a test
//! run takes is checked for ground drawn in the sky, from the game's own camera and meshes, not from the picture's colours.
//!
//! What counts as ground is what the field import counts (tools/letsgo/scenery_kinds.py over letsgo_kinds.json, the same table, read here):
//! the parts of a map's Let's Go scene whose material (its Let's Go name: gf2glb names a material "<name>|<texture>", and the import's
//! tools read the part before the "|") is of the kind ground or paving (R-15b's kinds; the importer's own drop rule,
//! area_rules.in_the_sky). The bound is the map's own height grid: the highest ground the game stands people on (`Scenery::ground` over
//! every sample of `<map>_height.json`). No number is chosen.
//!
//! * When a scenery mesh gets its box (`Added<Aabb>`, the frame its bytes are still in the main world: `cpu_copies` lets them go the frame
//!   after), `note` reads its triangles in the map's own frame (the scene's place, `Scenery::scene_transform`, and the glTF nodes above the
//!   part) and keeps those that lie wholly above the map's highest ground. A map's `_fills` file is left out: the fills stand between maps,
//!   beyond the map's grid. A mesh is read once and its result kept by mesh and place, so a scene made again (its bytes gone) is checked too;
//!   a ground part whose bytes are gone and that was never read is a fault, named.
//! * When a field picture is taken (`flat_check::shoot`, the moment the still is released) on a map that is not indoor, with the scene
//!   camera on, `check` takes each kept triangle of a drawn part to the world and fails the picture when one is in view (clipped against the
//!   camera's frustum, its far plane included: a battle's stage stands thousands of units from the field, so the field is not in its view)
//!   and wholly above the horizon (every corner above the eye). The fault names the picture, the map, the part and its material, the
//!   triangle's height and its map's highest ground.
//! * A smoke's result is judged by its pictures (`flat_check::judge` calls `judge`): `passed` false and `sky_band` names the faults; a
//!   picture checked after the result was written judges the file again (`flat_check::late`).
//!
//! Only in test runs (`SkyBand::on`): a player's game reads no mesh for it. Not in the stutter smoke either: it times every frame of the
//! crossings, and reading a map's ground as it lands would be timed with them.
use super::*;
use bevy::camera::primitives::Aabb;
use bevy::camera::CameraProjection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The field import's table of material kinds, the same file `scenery_kinds.py` reads.
const KINDS: &str = include_str!("../tools/letsgo/letsgo_kinds.json");

/// The kinds whose parts are the ground (R-15b, `area_rules.in_the_sky`).
const GROUND_KINDS: [&str; 2] = ["ground", "paving"];

/// One piece of a pattern of the kinds table.
#[derive(Clone, Debug, PartialEq)]
enum Atom {
    Lit(char),
    Digit,
    Class(Vec<char>),
}

/// A pattern of the kinds table, as Python's `re.search` reads it. The table uses only: a leading `^`, a trailing `$`, literal letters,
/// `\d`, a class `[..]` of literal letters, `+` after one of those, and a negative look-ahead `(?!...)` of literal letters at the end. Any other
/// form is refused by name (`parse`), so a new pattern the reading here does not cover stops the game's tests, never a silent miss.
#[derive(Clone, Debug)]
struct Pattern {
    start: bool,
    end: bool,
    atoms: Vec<(Atom, bool)>,
    not_followed_by: Option<String>,
}

fn parse(p: &str) -> Result<Pattern, String> {
    let err = |why: &str| format!("the kinds pattern {p:?} {why}: tools/letsgo/letsgo_kinds.json uses a form sky_band.rs does not read");
    let refuse = |why: &str| -> Result<Pattern, String> { Err(err(why)) };
    let cs: Vec<char> = p.chars().collect();
    let mut i = 0;
    let start = cs.first() == Some(&'^');
    if start {
        i = 1;
    }
    let mut atoms: Vec<(Atom, bool)> = Vec::new();
    let mut not_followed_by = None;
    let mut end = false;
    while i < cs.len() {
        let c = cs[i];
        match c {
            '\\' => {
                if cs.get(i + 1) != Some(&'d') {
                    return refuse("has an escape other than \\d");
                }
                atoms.push((Atom::Digit, false));
                i += 2;
            }
            '[' => {
                let close = cs[i..].iter().position(|&x| x == ']').ok_or_else(|| err("has an unclosed class"))?;
                let inside: Vec<char> = cs[i + 1..i + close].to_vec();
                if inside.is_empty() || inside.iter().any(|x| !x.is_ascii_alphanumeric()) {
                    return refuse("has a class that is not of letters and digits");
                }
                atoms.push((Atom::Class(inside), false));
                i += close + 1;
            }
            '+' => {
                let Some(last) = atoms.last_mut().filter(|a| !a.1) else { return refuse("has a + with nothing to repeat") };
                last.1 = true;
                i += 1;
            }
            '(' => {
                let close = cs[i..].iter().position(|&x| x == ')').ok_or_else(|| err("has an unclosed group"))?;
                let inside: String = cs[i + 1..i + close].iter().collect();
                let Some(text) = inside.strip_prefix("?!") else { return refuse("has a group that is not a negative look-ahead") };
                if text.is_empty() || !text.chars().all(|x| x.is_ascii_alphanumeric() || x == '_') || i + close + 1 != cs.len() {
                    return refuse("has a look-ahead that is not plain letters at its end");
                }
                not_followed_by = Some(text.to_string());
                i += close + 1;
            }
            '$' => {
                if i + 1 != cs.len() {
                    return refuse("has a $ before its end");
                }
                end = true;
                i += 1;
            }
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => {
                atoms.push((Atom::Lit(c), false));
                i += 1;
            }
            _ => return refuse("has a character sky_band.rs does not read"),
        }
    }
    Ok(Pattern { start, end, atoms, not_followed_by })
}

impl Atom {
    fn takes(&self, c: char) -> bool {
        match self {
            Atom::Lit(x) => *x == c,
            Atom::Digit => c.is_ascii_digit(),
            Atom::Class(set) => set.contains(&c),
        }
    }
}

impl Pattern {
    /// Matches the atoms from `k` at `i`; `tail` decides at each place the atoms could end.
    fn from(&self, k: usize, s: &[char], i: usize, tail: &dyn Fn(usize) -> bool) -> bool {
        let Some((atom, plus)) = self.atoms.get(k) else { return tail(i) };
        if !s.get(i).is_some_and(|&c| atom.takes(c)) {
            return false;
        }
        if !*plus {
            return self.from(k + 1, s, i + 1, tail);
        }
        let mut j = i + 1;
        while s.get(j).is_some_and(|&c| atom.takes(c)) {
            j += 1;
        }
        (i + 1..=j).rev().any(|e| self.from(k + 1, s, e, tail))
    }
    /// `re.search(pattern, name)`.
    fn search(&self, name: &str) -> bool {
        let s: Vec<char> = name.chars().collect();
        let tail = |e: usize| {
            (!self.end || e == s.len()) && self.not_followed_by.as_ref().is_none_or(|t| !s[e..].iter().collect::<String>().starts_with(t.as_str()))
        };
        let starts = if self.start { 0..=0 } else { 0..=s.len() };
        starts.into_iter().any(|i| self.from(0, &s, i, &tail))
    }
}

/// The kinds table, in its order: a material's kind is that of the first row with a pattern found in its lower-case name (`scenery_kinds.kind`).
pub(super) struct Kinds(Vec<(String, Vec<Pattern>)>);

impl Kinds {
    pub fn load() -> Result<Self, String> {
        let t: serde_json::Value = serde_json::from_str(KINDS).map_err(|e| format!("letsgo_kinds.json does not read: {e}"))?;
        let rows = t["materials"].as_array().ok_or("letsgo_kinds.json has no materials list")?;
        let mut out = Vec::new();
        for r in rows {
            let kind = r["kind"].as_str().ok_or_else(|| format!("a materials row without a kind: {r}"))?;
            let pats = r["patterns"].as_array().ok_or_else(|| format!("the {kind} row has no patterns"))?;
            let mut row = Vec::new();
            for p in pats {
                row.push(parse(p.as_str().ok_or_else(|| format!("the {kind} row has a pattern that is not a string: {p}"))?)?);
            }
            out.push((kind.to_string(), row));
        }
        Ok(Kinds(out))
    }
    pub fn kind(&self, material: &str) -> Option<&str> {
        let n = material.to_lowercase();
        self.0.iter().find(|(_, pats)| pats.iter().any(|p| p.search(&n))).map(|(k, _)| k.as_str())
    }
    pub fn is_ground(&self, material: &str) -> bool {
        self.kind(material).is_some_and(|k| GROUND_KINDS.contains(&k))
    }
}

/// The Let's Go name of a field material: gf2glb names it "<name>|<texture>" (gf2glb.py), and the import's tools read the part before the
/// "|" (harbour_rules.py, world_fit.py), so a texture's name never decides the kind.
pub(super) fn letsgo_name(material: &str) -> &str {
    material.split('|').next().unwrap_or("")
}

/// A ground triangle that lies wholly above its map's highest ground, in its mesh's own frame.
#[derive(Clone, Debug)]
pub(super) struct HighTriangle {
    pub corners: [Vec3; 3],
    /// Its lowest corner in its map's frame.
    pub low: f32,
    /// Where it is: the middle of its corners in its map's frame, (x, z) (C12: the fault line names it, so a picture is not needed to find the part).
    pub at: (f32, f32),
}

/// A drawn ground part and what `note` kept of it.
#[derive(Clone, Debug)]
pub(super) struct Noted {
    pub map: String,
    /// "<node>/<material>".
    pub part: String,
    /// The map's highest ground (its frame).
    pub top: f32,
    pub high: Vec<HighTriangle>,
}

#[derive(Resource, Default)]
pub(super) struct SkyBand {
    /// On in test runs only.
    pub on: bool,
    kinds: Option<Kinds>,
    /// The ground parts drawn now, by entity.
    pub parts: HashMap<Entity, Noted>,
    /// A mesh's high triangles, by mesh and its place in its map's frame (a scene made again reads none: its bytes are gone).
    read: HashMap<(AssetId<Mesh>, [u32; 12]), Vec<HighTriangle>>,
    /// The highest ground of each map, in its frame.
    tops: HashMap<String, f32>,
    /// Ground parts that could not be read (no bytes and never read, no positions, not a triangle list), named: each fails every picture.
    pub unread: Vec<String>,
}

impl SkyBand {
    pub fn new(on: bool) -> Self {
        let kinds = on.then(|| Kinds::load().unwrap_or_else(|e| panic!("C17 sky band: {e}")));
        Self { on, kinds, ..default() }
    }
}

/// Whether a point of a map's frame lies over its own height grid (a sample's cell spans half a cell either side of its middle).
pub(super) fn inside(h: &models::Heights, x: f32, z: f32) -> bool {
    let (w, d) = (h.columns() as f32 / h.res(), h.rows() as f32 / h.res());
    x >= -0.5 && x <= w - 0.5 && z >= -0.5 && z <= d - 0.5
}

/// The highest ground of a map's height grid: the ground the game stands people on (`Scenery::ground`) at every sample.
pub(super) fn top_ground(scenery: &models::Scenery, map: &str) -> Option<f32> {
    let h = scenery.heights.get(map)?;
    let mut top = f32::NEG_INFINITY;
    for j in 0..h.rows() {
        for i in 0..h.columns() {
            let (x, z) = h.sample_point(i, j);
            top = top.max(scenery.ground(true, map, x, z));
        }
    }
    top.is_finite().then_some(top)
}

/// The triangles of a mesh (a triangle list) that lie wholly above `top` once taken to the map's frame by `to_map`.
///
/// C12: a triangle is high only where it is over the ground UNDER it: `ground(x, z)` is the map's ground at a point of the map's frame, None where
/// the map has none (beyond its own grid: a neighbour's rise is the neighbour's, as its `_fills` are). A triangle is high when its lowest corner is
/// above the ground under its middle and each of its corners; the map's highest ground (`top`) only skips the triangles that cannot be.
pub(super) fn high_triangles(mesh: &Mesh, to_map: bevy::math::Affine3A, top: f32, ground: &dyn Fn(f32, f32) -> Option<f32>) -> Result<Vec<HighTriangle>, String> {
    if mesh.primitive_topology() != bevy::mesh::PrimitiveTopology::TriangleList {
        return Err(format!("a {:?}, not a triangle list", mesh.primitive_topology()));
    }
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return Err("no Float32x3 positions".into());
    };
    let order: Vec<usize> = match mesh.indices() {
        Some(ix) => ix.iter().collect(),
        None => (0..positions.len()).collect(),
    };
    let mut out = Vec::new();
    for t in order.chunks_exact(3) {
        let mut corners = [Vec3::ZERO; 3];
        for (k, &i) in t.iter().enumerate() {
            corners[k] = Vec3::from(*positions.get(i).ok_or_else(|| format!("index {i} past its {} positions", positions.len()))?);
        }
        let in_map = corners.map(|p| to_map.transform_point3(p));
        let low = in_map.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let at = ((in_map[0].x + in_map[1].x + in_map[2].x) / 3., (in_map[0].z + in_map[1].z + in_map[2].z) / 3.);
        // Judged only where its middle is over the map's own ground; a corner that overhangs the grid takes the middle's ground.
        let under = ground(at.0, at.1).map(|mid| in_map.iter().map(|p| ground(p.x, p.z).unwrap_or(mid)).fold(mid, f32::max));
        if low > top && under.is_some_and(|g| low > g) {
            out.push(HighTriangle { corners, low, at });
        }
    }
    Ok(out)
}

fn place_key(a: bevy::math::Affine3A) -> [u32; 12] {
    let c = a.to_cols_array();
    std::array::from_fn(|k| c[k].to_bits())
}

/// Reads each scenery ground part as it gets its box (see the module). Runs in PostUpdate after the boxes are made and before
/// `cpu_copies::release`.
#[allow(clippy::too_many_arguments)]
pub(super) fn note(
    mut sky: ResMut<SkyBand>,
    new: Query<(Entity, &Mesh3d, Option<&bevy::gltf::GltfMaterialName>, Option<&Name>), Added<Aabb>>,
    up: Query<(&Transform, Option<&ChildOf>)>,
    names: Query<&Name>,
    roots: Query<&presentation::LetsGoScene>,
    scenery: Res<models::Scenery>,
    meshes: Res<Assets<Mesh>>,
) {
    if !sky.on {
        return;
    }
    let sky = &mut *sky;
    sky.parts.retain(|e, _| up.contains(*e));
    let Some(kinds) = sky.kinds.as_ref() else { return };
    for (e, mesh, material, name) in &new {
        let Some(material) = material.filter(|m| kinds.is_ground(letsgo_name(&m.0))) else { continue };
        if name.is_some_and(|n| is_decoration(n.as_str())) || is_decoration(&material.0) {
            continue;
        }
        // The scene it is part of, and its place in the scene (its transform and those of the nodes above it, up to the root).
        let (mut rel, mut at) = (bevy::math::Affine3A::IDENTITY, e);
        let scene = loop {
            if let Ok(s) = roots.get(at) {
                break Some(s);
            }
            let Ok((t, parent)) = up.get(at) else { break None };
            rel = t.compute_affine() * rel;
            match parent {
                Some(p) => at = p.parent(),
                None => break None,
            }
        };
        // A part under no Let's Go scene is not the field import's ground (a person's, an item's or a battle's glTF): not this check's.
        let Some(scene) = scene else { continue };
        let Some(file) = scenery.scenes.get(&scene.0).and_then(|v| v.get(scene.1)).cloned() else {
            sky.unread.push(format!("{} scene {}: not among its map's scene files, so its part is not known", scene.0, scene.1));
            continue;
        };
        if file.ends_with("_fills.glb") {
            continue;
        }
        // The glTF node above the drawn part (the part's own name is "<mesh>.<material>"), else the part's.
        let node = up.get(e).ok().and_then(|(_, p)| p).and_then(|p| names.get(p.parent()).ok()).or(name).map_or_else(|| format!("{e:?}"), |n| n.as_str().to_string());
        let part = format!("{node}/{}", material.0);
        let Some(top) = sky.tops.get(&scene.0).copied().or_else(|| top_ground(&scenery, &scene.0)) else {
            sky.unread.push(format!("{} {part}: its map has no height grid to bound it", scene.0));
            continue;
        };
        sky.tops.insert(scene.0.clone(), top);
        let to_map = scenery.scene_transform(&scene.0, Vec3::ZERO).compute_affine() * rel;
        let key = (mesh.0.id(), place_key(to_map));
        let cached = sky.read.get(&key).cloned();
        let high = match (cached, meshes.get(&mesh.0)) {
            (Some(h), _) => h,
            (None, Some(m)) => match high_triangles(m, to_map, top, &|x, z| scenery.heights.get(&scene.0).filter(|h| inside(h, x, z)).map(|_| scenery.ground(true, &scene.0, x, z))) {
                Ok(h) => {
                    sky.read.insert(key, h.clone());
                    h
                }
                Err(why) => {
                    sky.unread.push(format!("{} {part} (from {file}): {why}", scene.0));
                    continue;
                }
            },
            (None, None) => {
                sky.unread.push(format!("{} {part} (from {file}): its bytes left the main world before it was read", scene.0));
                continue;
            }
        };
        sky.parts.insert(e, Noted { map: scene.0.clone(), part, top, high });
    }
}

/// Whether any of a triangle (corners in clip space) is inside the view: what is left after clipping it against the planes of the frustum
/// (Bevy's reverse-z: -w <= x, y <= w and 0 <= z <= w) and its far plane `far` (Bevy's perspective has none in its matrix, but culls at it:
/// w is the depth there; an orthographic w is 1 and its z planes bound the depth).
pub(super) fn in_view(clip: [Vec4; 3], far: f32) -> bool {
    let planes: [&dyn Fn(Vec4) -> f32; 7] = [&|v| v.w + v.x, &|v| v.w - v.x, &|v| v.w + v.y, &|v| v.w - v.y, &|v| v.z, &|v| v.w - v.z, &|v| far - v.w];
    let mut poly: Vec<Vec4> = clip.to_vec();
    for d in planes {
        let mut out = Vec::new();
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            let (da, db) = (d(a), d(b));
            if da >= 0. {
                out.push(a);
            }
            if (da >= 0.) != (db >= 0.) {
                out.push(a + (b - a) * (da / (da - db)));
            }
        }
        poly = out;
        if poly.is_empty() {
            return false;
        }
    }
    true
}

/// Grass decoration (a card or a tuft stands up from the ground by design, C12) is not ground for this check: parts named `__cards` or `__tufts`.
pub(super) fn is_decoration(part: &str) -> bool {
    part.contains("__cards") || part.contains("__tufts")
}

/// What a picture found: (map, part, the highest of its triangles in the sky, how many, its map's highest ground). Pure: the parts drawn,
/// each with its world transform; the camera's clip-from-world, its far plane and the eye's height.
pub(super) fn in_the_sky<'a>(drawn: impl Iterator<Item = (&'a Noted, &'a GlobalTransform)>, clip_from_world: Mat4, far: f32, eye: f32) -> Vec<String> {
    let mut out = Vec::new();
    for (n, g) in drawn {
        let seen: Vec<&HighTriangle> = n
            .high
            .iter()
            .filter(|t| {
                let world = t.corners.map(|p| g.transform_point(p));
                world.iter().all(|p| p.y > eye) && in_view(world.map(|p| clip_from_world * p.extend(1.)), far)
            })
            .collect();
        if let Some(highest) = seen.iter().copied().reduce(|a, b| if b.low > a.low { b } else { a }) {
            out.push(format!(
                "{} {}: {} triangle(s) in view above the horizon, the highest with its lowest corner at {:.2} (at x {:.1}, z {:.1} of the map), over its map's highest ground {:.2}",
                n.map,
                n.part,
                seen.len(),
                highest.low,
                highest.at.0,
                highest.at.1,
                n.top
            ));
        }
    }
    out
}

/// The faults of each field picture checked, by its file.
static FAULTS: Mutex<Vec<(PathBuf, Vec<String>)>> = Mutex::new(Vec::new());

/// The check of one field picture, the frame it is taken (queued by `flat_check::shoot`). A picture of a room, or one with the scene camera
/// off, is not a picture of the sky: nothing is checked. (`World` here is Bevy's: the crate root's `World` is the game's map data.)
pub(super) fn check(world: &mut bevy::ecs::world::World, file: &Path) {
    let mut cams = world.query_filtered::<(&Camera, &Projection, &GlobalTransform), With<SceneCamera>>();
    let camera = cams
        .iter(world)
        .find(|(c, _, _)| c.is_active)
        .map(|(_, p, g)| (p.get_clip_from_view() * Mat4::from(g.affine().inverse()), p.far(), g.translation().y));
    let Some(sky) = world.get_resource::<SkyBand>().filter(|s| s.on) else { return };
    let name = file.file_name().map_or(String::new(), |f| f.to_string_lossy().to_string());
    let Some(s) = world.get_resource::<Simulation>() else {
        eprintln!("[sky-band] {name}: not checked: no game is running (no Simulation), so no map to judge");
        return;
    };
    if s.world.map(&s.game.map).indoor {
        return;
    }
    let Some((clip_from_world, far, eye)) = camera else {
        eprintln!("[sky-band] {name}: not checked: the scene camera is off (a menu or battle picture), so no field view");
        return;
    };
    let mut drawn = Vec::new();
    let mut faults = Vec::new();
    for (e, n) in &sky.parts {
        let Ok(r) = world.get_entity(*e) else { continue };
        if r.get::<InheritedVisibility>().is_some_and(|v| !v.get()) {
            continue;
        }
        match r.get::<GlobalTransform>() {
            Some(g) => drawn.push((n, g)),
            None => faults.push(format!("{} {}: drawn with no place in the world (no GlobalTransform), so not checked", n.map, n.part)),
        }
    }
    let count = drawn.len();
    faults.extend(in_the_sky(drawn.into_iter(), clip_from_world, far, eye));
    faults.extend(sky.unread.iter().map(|u| format!("not read, so not checked: {u}")));
    if faults.is_empty() {
        eprintln!("[sky-band] {name}: no ground in the sky ({count} ground part(s) drawn)");
    } else {
        eprintln!("[sky-band] FAIL {name}: {}", faults.join("; "));
    }
    record(file, faults);
}

pub(super) fn record(file: &Path, faults: Vec<String>) {
    let any = !faults.is_empty();
    FAULTS.lock().expect("the sky-band fault store: a panic while it was held lost its faults").push((file.to_path_buf(), faults));
    // A smoke that wrote its result before this picture was checked: the file is judged again.
    if any {
        super::flat_check::late();
    }
}

/// The faults of the pictures saved in the folder of a result file (or below it), each "<picture>: <fault>".
pub(super) fn faults_of(report: &Path) -> Vec<String> {
    let Some(dir) = report.parent() else { return Vec::new() };
    let name = |f: &PathBuf| f.file_name().map_or(String::new(), |f| f.to_string_lossy().to_string());
    let v = FAULTS.lock().expect("the sky-band fault store: a panic while it was held lost its faults");
    v.iter().filter(|(f, _)| f.starts_with(dir)).flat_map(|(f, x)| x.iter().map(move |x| format!("{}: {x}", name(f)))).collect()
}

/// Every fault so far (a capture run's exit).
pub(super) fn all_faults() -> Vec<String> {
    FAULTS.lock().expect("the sky-band fault store: a panic while it was held lost its faults").iter().flat_map(|(_, x)| x.clone()).collect()
}

/// A smoke's result as the sky band judges it: with ground in the sky in one of its pictures, `passed` is false and `sky_band` names it.
pub(super) fn judge(m: &mut serde_json::Map<String, serde_json::Value>, report: &Path) {
    let faults = faults_of(report);
    if faults.is_empty() {
        return;
    }
    m.insert("passed".into(), false.into());
    m.insert("sky_band".into(), faults.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds read here are the field import's (`scenery_kinds.kind` over the same table): the names below and their kinds are what
    /// Python's reading of letsgo_kinds.json gives (run on 12-09), the look-ahead, the end anchor, the digit and the class included.
    #[test]
    fn the_kinds_are_the_field_imports() {
        let k = Kinds::load().expect("every pattern of letsgo_kinds.json is of a form sky_band.rs reads");
        for (name, kind) in [
            ("grass01", Some("ground")),
            ("Grass_area04", Some("ground")),
            ("soil", Some("ground")),
            ("greenblend2", Some("ground")),
            ("grd_01", Some("ground")),
            ("grassflower", Some("ground")),
            ("tile3", Some("paving")),
            ("roadtile", Some("paving")),
            ("stairs01", Some("paving")),
            ("shadow01", Some("walk")),
            ("shadowtable", Some("tree")),
            ("t12_house", Some("building")),
            ("signboard01_03_area04", Some("building")),
            ("signboard01_03_area04x", Some("sign")),
            ("tower3", Some("building")),
            ("obj01_area09", Some("prop")),
            ("obj03_area09", None),
            ("road12_door", Some("building")),
            ("rock01", Some("rock")),
            ("tree01", Some("tree")),
        ] {
            assert_eq!(k.kind(name), kind, "{name}");
        }
        assert!(k.is_ground("grass01") && k.is_ground("tile3") && !k.is_ground("rock01") && !k.is_ground("tree01"));
        // A field material is "<name>|<texture>" (gf2glb): its Let's Go name decides, never its texture's.
        assert_eq!(k.kind("grass01|route3_tree_edge"), Some("tree"), "the whole name would be read as a tree");
        assert!(k.is_ground(letsgo_name("grass01|route3_tree_edge")) && !k.is_ground(letsgo_name("tree01|grass01")));
        for bad in ["a.b", "x*", "(ab)", "\\w", "a$b"] {
            assert!(parse(bad).is_err(), "{bad} is refused by name, not read wrongly");
        }
    }

    /// Through the real path: a Let's Go scene of Route 3 (an outdoor map of the shipped data) with a ground part whose mesh has a triangle
    /// on the ground and one far above the map's highest ground (the green line of the owner's photo), and a tree part as high. `note` reads
    /// the parts as they get their box, `check` judges a field picture from the field camera, and the smoke's result file is failed by name.
    ///   - looking at it from below: the ground part is named, with its map, material and heights; the tree and the low triangle are not;
    ///   - the camera turned away, or the eye above it: the same triangle is not in the sky of that picture;
    ///   - a ground part whose bytes are gone and that was never read fails the picture, named.
    #[test]
    fn ground_above_the_horizon_fails_the_picture_by_name() {
        // The picture stores are the process's: the flat check's test reads every fault (a capture run's exit), so the two do not overlap.
        let _store = crate::flat_check::STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        assert!(!world.map("route3").indoor);
        let game = firered_native_prototype::Game::new(&world, "route3");
        let mut scenery = models::Scenery::default();
        scenery.scenes.insert("route3".into(), vec!["fx/route3_0.glb".into()]);
        // Its height grid: 4 x 4 cells, one sample each, the highest ground 2.
        let mut grid = vec![0.5f32; 16];
        grid[5] = 2.;
        scenery.heights.insert("route3".into(), models::Heights::new(1, 4, 4, grid));
        assert_eq!(top_ground(&scenery, "route3"), Some(2.));

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(scenery)
            .insert_resource(SkyBand::new(true))
            // In the slot main.rs gives it: after the boxes are made, before the CPU copies of the meshes are let go.
            .add_systems(PostUpdate, note.after(bevy::camera::visibility::VisibilitySystems::CalculateBounds).before(crate::cpu_copies::release));
        let tri = |y: f32| vec![[-2., y, 0.], [2., y, 0.], [0., y + 1., 0.]];
        let mesh = |positions: Vec<[f32; 3]>| {
            Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        };
        let ground = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh([tri(1.), tri(10.)].concat()));
        let tree = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh(tri(10.)));
        let root = app.world_mut().spawn((presentation::LetsGoScene("route3".into(), 0), Transform::IDENTITY, GlobalTransform::IDENTITY)).id();
        let part = |app: &mut App, parent: Entity, m: &Handle<Mesh>, material: &str, node: &str| {
            app.world_mut()
                .spawn((
                    Mesh3d(m.clone()),
                    bevy::gltf::GltfMaterialName(material.into()),
                    Name::new(format!("{node}_mesh.{material}")),
                    Transform::IDENTITY,
                    GlobalTransform::IDENTITY,
                    InheritedVisibility::VISIBLE,
                    Aabb::from_min_max(Vec3::ZERO, Vec3::ONE),
                    ChildOf(parent),
                ))
                .id()
        };
        // A node above each part, as glTF spawns them (the part's own name is "<mesh>.<material>").
        let node = |app: &mut App, name: &str| app.world_mut().spawn((Name::new(name.to_string()), Transform::IDENTITY, GlobalTransform::IDENTITY, ChildOf(root))).id();
        let (ground_node, tree_node) = (node(&mut app, "area_ground"), node(&mut app, "area_tree"));
        part(&mut app, ground_node, &ground, "grass01|route3_tree_edge", "area_ground");
        part(&mut app, tree_node, &tree, "tree01|tree01", "area_tree");
        app.update();
        {
            let sky = app.world().resource::<SkyBand>();
            assert_eq!(sky.parts.len(), 1, "only the ground part is kept");
            let n = sky.parts.values().next().unwrap();
            assert_eq!((n.map.as_str(), n.part.as_str(), n.top, n.high.len()), ("route3", "area_ground/grass01|route3_tree_edge", 2., 1), "only its high triangle");
            assert!(sky.unread.is_empty(), "{:?}", sky.unread);
        }
        let camera = |app: &mut App, at: Vec3, toward: Vec3| {
            let mut q = app.world_mut().query_filtered::<Entity, With<SceneCamera>>();
            let old: Vec<Entity> = q.iter(app.world()).collect();
            for e in old {
                app.world_mut().despawn(e);
            }
            let projection = Projection::Perspective(PerspectiveProjection { aspect_ratio: 16. / 9., ..default() });
            app.world_mut().spawn((Camera::default(), projection, GlobalTransform::from(Transform::from_translation(at).looking_at(toward, Vec3::Y)), SceneCamera));
        };
        let dir = |name: &str| {
            let d = firered_native_prototype::TestPath::new(format!("fr3d-sky-band-test-{name}-{}", firered_native_prototype::test_run_id()));
            std::fs::create_dir_all(&d).unwrap();
            d
        };

        // Looking at it from below, as the route's camera does: the picture fails and names the part.
        let seen = dir("seen");
        camera(&mut app, Vec3::new(0., 5., 30.), Vec3::new(0., 5., 0.));
        check(app.world_mut(), &seen.join("tour-route3-n.png"));
        let faults = faults_of(&seen.join("result.json"));
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].starts_with("tour-route3-n.png: route3 area_ground/grass01|route3_tree_edge: 1 triangle(s)") && faults[0].contains("at 10.00") && faults[0].contains("ground 2.00"), "{faults:?}");
        crate::smoke_report::write(seen.join("result.json"), serde_json::json!({ "passed": true, "checks": [] }).to_string()).unwrap();
        let out: serde_json::Value = serde_json::from_slice(&std::fs::read(seen.join("result.json")).unwrap()).unwrap();
        assert_eq!(out["passed"], false, "a smoke that said it passed fails on ground in the sky");
        assert!(out["sky_band"].to_string().contains("area_ground/grass01") && !out["sky_band"].to_string().contains("area_tree"), "{out}");

        // Turned away, then from above it: not in this picture's sky.
        let away = dir("away");
        camera(&mut app, Vec3::new(0., 5., 30.), Vec3::new(0., 5., 60.));
        check(app.world_mut(), &away.join("tour-route3-s.png"));
        camera(&mut app, Vec3::new(0., 30., 30.), Vec3::new(0., 10., 0.));
        check(app.world_mut(), &away.join("tour-route3-top.png"));
        assert!(faults_of(&away.join("result.json")).is_empty(), "{:?}", faults_of(&away.join("result.json")));

        // A ground part whose bytes left before it was ever read: every picture after names it.
        let gone = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh(tri(1.)));
        app.world_mut().resource_mut::<Assets<Mesh>>().remove(gone.id());
        let soil_node = node(&mut app, "area_soil");
        part(&mut app, soil_node, &gone, "soil|soil01", "area_soil");
        app.update();
        let unread = dir("unread");
        check(app.world_mut(), &unread.join("tour-route3-w.png"));
        let faults = faults_of(&unread.join("result.json"));
        assert!(faults.iter().any(|f| f.contains("not read, so not checked: route3 area_soil/soil|soil01")), "{faults:?}");
        FAULTS.lock().unwrap().retain(|(f, _)| ![&seen, &away, &unread].iter().any(|d| f.starts_with(d)));
    }

    fn plain_mesh(positions: Vec<[f32; 3]>) -> Mesh {
        Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    }

    /// C12: a ground triangle is in the sky only when it is over the ground UNDER it (not over its map's highest sample), and only where its map
    /// has ground: a scene's parts that lie over a rise (the neighbour's, or its own) are not in the sky. The fault line names where.
    #[test]
    fn a_triangle_is_high_over_the_ground_under_it_and_names_where() {
        // A map 4 x 4 whose ground is 1 on the west half and 6 on the east half (x >= 2): its highest ground (top) is 6.
        let ground = |x: f32, z: f32| if (-0.5..=3.5).contains(&x) && (-0.5..=3.5).contains(&z) { Some(if x >= 2. { 6. } else { 1. }) } else { None };
        let tri = |x: f32, y: f32, z: f32| vec![[x, y, z], [x + 1., y, z], [x, y + 0.5, z + 1.]];
        let mesh = plain_mesh([tri(0.5, 3., 1.), tri(2.5, 6.5, 1.), tri(2.5, 7.5, 1.), tri(5., 9., 1.)].concat());
        let got = high_triangles(&mesh, bevy::math::Affine3A::IDENTITY, 6., &ground).unwrap();
        // 1: y 3 over ground 1 (west half), but under the map's highest 6: not listed by the old bound; it IS over its own ground.
        // 2: y 6.5 over ground 6 under it: over the highest ground, and over its own too.
        // 3: y 7.5 likewise. 4: x 5, beyond the grid (ground None): a neighbour's, not judged.
        let lows: Vec<f32> = got.iter().map(|t| t.low).collect();
        assert_eq!(lows, vec![6.5, 7.5], "only triangles over the highest ground reach the check (the map's top skips the rest), and none beyond the grid: {lows:?}");
        // A triangle over its own ground at a hump the highest sample does not name: the ground under it is above it.
        let hump = |x: f32, z: f32| if (-0.5..=3.5).contains(&x) && (-0.5..=3.5).contains(&z) { Some(if x >= 2. { 7. } else { 1. }) } else { None };
        let under = high_triangles(&plain_mesh(tri(2.5, 6.5, 1.)), bevy::math::Affine3A::IDENTITY, 6., &hump).unwrap();
        assert!(under.is_empty(), "6.5 is under the ground 7 beneath it: not in the sky");
        let place = got.first().unwrap();
        assert!((place.at.0 - 8.5 / 3.).abs() < 1e-5 && (place.at.1 - 4. / 3.).abs() < 1e-5, "its middle in the map's frame: {:?}", place.at);
    }

    /// C12: grass decoration stands up from the ground by design and is not ground for the check.
    #[test]
    fn cards_and_tufts_are_not_ground_for_the_sky_band() {
        assert!(is_decoration("grass01_com__cards/grass01|route3_tree_edge"));
        assert!(is_decoration("area_ground__tufts/grass01|x"));
        assert!(!is_decoration("area_ground/grass01|route3_tree_edge"));
        assert!(!is_decoration("road005_00_step_001/road|x"));
    }

    /// The frustum test clips: a triangle wider than the view whose corners are all outside it is in view; one wholly behind the eye is not.
    #[test]
    fn a_triangle_is_in_view_when_any_of_it_is() {
        let clip = Projection::Perspective(PerspectiveProjection { aspect_ratio: 1., ..default() }).get_clip_from_view();
        let at = |p: [f32; 3]| clip * Vec3::from(p).extend(1.);
        let far = 1000.;
        // About +-4.14 of the view at depth 10: every corner is outside, and the triangle covers the middle of the view.
        assert!(in_view([at([-100., -1., -10.]), at([100., -1., -10.]), at([0., 100., -10.])], far), "spans the view, corners outside");
        assert!(in_view([at([-1., 1., -10.]), at([1., 1., -10.]), at([0., 2., -10.])], far), "wholly inside");
        assert!(!in_view([at([-1., 1., 10.]), at([1., 1., 10.]), at([0., 2., 10.])], far), "behind the eye");
        assert!(!in_view([at([50., 1., -10.]), at([60., 1., -10.]), at([55., 2., -10.])], far), "off to the side");
        assert!(!in_view([at([-1., 1., -2000.]), at([1., 1., -2000.]), at([0., 2., -2000.])], far), "past the far plane (a battle's stage looking at the field)");
        assert!(in_view([at([-1., 1., -900.]), at([1., 1., -2000.]), at([0., 2., -2000.])], far), "partly before the far plane");
    }
}
