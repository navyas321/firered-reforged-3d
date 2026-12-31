//! 2.0.0, a made zone drawn as the world made it (FORM.md; world_zone.rs): its whole model and its pieces, and those of the zones that meet
//! it, in place of everything the game builds from FireRed's cells. Only a zone has heights of its own: world.json's places are untouched.
use super::Simulation;
use bevy::gltf::GltfAssetLabel;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::camera::visibility::RenderLayers;
use firered_native_prototype::world_zone::{Heard, drawing, gate_pieces, leaves, removable, Side, When};
use std::path::{Path, PathBuf};

/// Where the made world lies: on disk, and as the asset server names it. None with the zones off, or the folder outside the assets.
#[derive(Resource, Default)]
pub(super) struct ZoneScenes(pub Option<(PathBuf, String)>);

impl ZoneScenes {
    pub fn new(folder: Option<&Path>, asset_root: &Path) -> Self {
        let Some(folder) = folder else { return Self::default() };
        let found = asset_path(folder, asset_root);
        if found.is_none() {
            eprintln!("[zones] {} is not under {}: the zones are walked but not drawn", folder.display(), asset_root.display());
        }
        Self(found.map(|name| (folder.to_owned(), name)))
    }
}

/// `folder` as a path under the asset folder, with forward slashes; None for a folder elsewhere.
pub(super) fn asset_path(folder: &Path, asset_root: &Path) -> Option<String> {
    let (folder, root) = (folder.canonicalize().ok()?, asset_root.canonicalize().ok()?);
    let rest = folder.strip_prefix(&root).ok()?;
    Some(rest.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

/// The heights the game stands people and the camera on, for every zone.
pub(super) fn heights(s: Res<Simulation>, mut scenery: ResMut<super::models::Scenery>, folder: Option<Res<ZoneScenes>>) {
    scenery.zones = s.world.maps.iter().filter(|m| !m.heights.is_empty()).map(|m| (m.id.clone(), m.clone())).collect();
    if let Some((folder, _)) = folder.as_ref().and_then(|z| z.0.as_ref()) {
        let zones: Vec<_> = scenery.zones.values().map(|m| (m.id.clone(), firered_native_prototype::world_zone::origin(folder, &m.id), m.joined.clone())).collect();
        scenery.sea_frame = sea_frames(&zones);
    }
}

/// What moves each zone's cells into one frame with the zones joined to it, so that the sea's picture runs on over their edges: taken
/// by name, a zone with no frame yet keeps its own origin in its area, and what is joined to it (where it lies in its cells) is moved
/// from that. `zones`: each zone's id, origin and joined zones.
pub(super) fn sea_frames(zones: &[(String, [i32; 2], Vec<(String, Cell)>)]) -> std::collections::HashMap<String, [i32; 2]> {
    let mut by_name: Vec<_> = zones.iter().collect();
    by_name.sort_by(|a, b| a.0.cmp(&b.0));
    let joined: std::collections::HashMap<&str, &[(String, Cell)]> = by_name.iter().map(|z| (z.0.as_str(), z.2.as_slice())).collect();
    let mut frames = std::collections::HashMap::new();
    for (name, origin, _) in by_name {
        if frames.contains_key(name) {
            continue;
        }
        frames.insert(name.clone(), *origin);
        let mut next = std::collections::VecDeque::from([name.as_str()]);
        while let Some(zone) = next.pop_front() {
            let from: [i32; 2] = frames[zone];
            for (other, at) in joined.get(zone).copied().unwrap_or_default() {
                if joined.contains_key(other.as_str()) && !frames.contains_key(other) {
                    frames.insert(other.clone(), [from[0] + at.0, from[1] + at.1]);
                    next.push_back(other);
                }
            }
        }
    }
    frames
}

/// A zone's water cells by their height (`height_at` is what a surfer stands on): the game lays a sheet over those of a zone whose model
/// does not hold its water (FORM.md's `water`).
pub(super) fn water(m: &firered_native_prototype::Map) -> Vec<(f32, Vec<(i32, i32)>)> {
    let mut sheets: Vec<(f32, Vec<(i32, i32)>)> = Vec::new();
    for (z, row) in m.tiles.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, c)| *c == b'W') {
            let level = m.heights.get(z * m.width() + x).copied().unwrap_or(0.);
            match sheets.iter_mut().find(|(at, _)| *at == level) {
                Some((_, cells)) => cells.push((x as i32, z as i32)),
                None => sheets.push((level, vec![(x as i32, z as i32)])),
            }
        }
    }
    sheets
}

/// How far the water is carried past a side that ends in sea, in cells: well past what the camera sees of it.
const SEA_OUT: i32 = 48;

/// The water past the sides `sides` of the made zone `m` (FORM.md's `sea`), at the height of the sea on those sides: a strip the
/// whole width of each, and the corner where two of them meet. The ground the maker carries out and down lies over it.
pub(super) fn sea_out(m: &firered_native_prototype::Map, sides: &[Side], around: [i32; 4]) -> Option<(f32, Vec<(i32, i32)>)> {
    let (w, h) = (m.width() as i32, m.height() as i32);
    let has = |side| sides.contains(&side);
    let water = water(m);
    // A side's sea is the water furthest out toward it: a shut row or blank cells may lie between it and the grid's edge (Route 13).
    let out = |key: fn((i32, i32)) -> i32| water.iter().flat_map(|(_, cells)| cells.iter().map(|&c| key(c))).max();
    let (west, east, north, south) = (out(|(x, _)| -x), out(|(x, _)| x), out(|(_, z)| -z), out(|(_, z)| z));
    let on = |x: i32, z: i32| {
        (has(Side::West) && Some(-x) == west) || (has(Side::East) && Some(x) == east) || (has(Side::North) && Some(-z) == north) || (has(Side::South) && Some(z) == south)
    };
    let level = water.iter().filter(|(_, cells)| cells.iter().any(|&(x, z)| on(x, z))).map(|(level, _)| *level).reduce(f32::min)?;
    let mut cells = past((w, h), around, sides);
    cells.extend(bare(m, sides));
    Some((level, cells))
}

/// The `size` cells of `m` from `by`, as a map of their own (tiles and heights): one part of a place stood apart, for its sea.
pub(super) fn part(m: &firered_native_prototype::Map, by: Cell, size: (i32, i32)) -> firered_native_prototype::Map {
    let mut out = m.clone();
    let at = |x: i32, y: i32| (by.1 + y) as usize * m.width() + (by.0 + x) as usize;
    out.tiles = (0..size.1).map(|y| {
        let row = m.tiles.get((by.1 + y) as usize).map(|r| r.as_bytes());
        (0..size.0).map(|x| row.and_then(|r| r.get((by.0 + x) as usize)).map_or(' ', |&c| c as char)).collect()
    }).collect();
    out.heights = if m.heights.is_empty() { Vec::new() } else {
        (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| m.heights.get(at(x, y)).copied().unwrap_or(0.)).collect()
    };
    out
}

/// The blank cells of the grid between a sea side's edge and the place: nothing is drawn on them, so the sea past that side goes on
/// over them too (Route 13's south: eight blank rows west of its water).
pub(super) fn bare(m: &firered_native_prototype::Map, sides: &[Side]) -> Vec<(i32, i32)> {
    let (w, h) = (m.width() as i32, m.height() as i32);
    let blank = |x: i32, z: i32| m.tiles.get(z as usize).and_then(|row| row.as_bytes().get(x as usize)) == Some(&b' ');
    let mut out = std::collections::BTreeSet::new();
    for side in sides {
        let (lines, long) = if matches!(side, Side::North | Side::South) { (w, h) } else { (h, w) };
        for i in 0..lines {
            let at = |d: i32| match side {
                Side::North => (i, d),
                Side::South => (i, h - 1 - d),
                Side::West => (d, i),
                Side::East => (w - 1 - d, i),
            };
            out.extend((0..long).map(at).take_while(|&(x, z)| blank(x, z)));
        }
    }
    out.into_iter().collect()
}

/// The cells a `size` zone's sea is carried over, in its own cells. `around` [x0, z0, x1, z1]: the box of all the drawn zones, in
/// the same cells: the sea goes on past every one of them, not past this zone alone (BUG-5e1a7b36).
pub(super) fn past(size: (i32, i32), around: [i32; 4], sides: &[Side]) -> Vec<(i32, i32)> {
    let (w, h) = size;
    let [x0, z0, x1, z1] = [around[0].min(0), around[1].min(0), around[2].max(w), around[3].max(h)];
    let has = |side| sides.contains(&side);
    let reaches = |v: i32, from: i32, to: i32, low: Side, high: Side| if v < from { has(low) } else if v >= to { has(high) } else { true };
    (z0 - SEA_OUT..z1 + SEA_OUT).flat_map(|z| (x0 - SEA_OUT..x1 + SEA_OUT).map(move |x| (x, z)))
        .filter(|&(x, z)| !(0..w).contains(&x) || !(0..h).contains(&z))
        .filter(|&(x, z)| reaches(x, x0, x1, Side::West, Side::East) && reaches(z, z0, z1, Side::North, Side::South))
        .collect()
}

/// A drawn zone as the far sea knows it: where it lies in the place's frame, its size, the sea carried past its sides (`sea_out`, its
/// own cells) and the water cells of its own at that height.
pub(super) struct SeaZone {
    pub at: Cell,
    pub width: i32,
    pub height: i32,
    pub out: Option<(f32, Vec<(i32, i32)>)>,
    pub own: Vec<(i32, i32)>,
    /// Its blank cells on a sea side (`bare`, its own cells): the far sea lies on them although they are inside its grid.
    pub bare: std::collections::HashSet<(i32, i32)>,
}

/// Cells of the place's frame by their height, each cell once: the first to name it gives its height.
fn once_each(cells: impl Iterator<Item = (f32, (i32, i32))>) -> Vec<(f32, Vec<(i32, i32)>)> {
    let mut seen = std::collections::HashSet::new();
    let mut sheets: Vec<(f32, Vec<(i32, i32)>)> = Vec::new();
    for (level, cell) in cells {
        if !seen.insert(cell) {
            continue;
        }
        match sheets.iter_mut().find(|(at, _)| *at == level) {
            Some((_, cells)) => cells.push(cell),
            None => sheets.push((level, vec![cell])),
        }
    }
    sheets
}

fn moved(at: Cell, level: f32, cells: &[(i32, i32)]) -> impl Iterator<Item = (f32, (i32, i32))> + '_ {
    cells.iter().map(move |&(x, z)| (level, (x + at.0, z + at.1)))
}

/// The sea past the edges of the drawn zones, as one: every zone's carried cells in the place's frame, none inside a drawn zone, none
/// twice. Two zones' strips laid over each other were two see-through sheets, darker where they crossed (BUG-5e1a7bcd).
pub(super) fn far_sea(zones: &[SeaZone]) -> Vec<(f32, Vec<(i32, i32)>)> {
    let inside = |(x, z): (i32, i32)| {
        zones.iter().any(|a| x >= a.at.0 && z >= a.at.1 && x < a.at.0 + a.width && z < a.at.1 + a.height && !a.bare.contains(&(x - a.at.0, z - a.at.1)))
    };
    once_each(zones.iter().filter_map(|a| a.out.as_ref().map(|(level, cells)| moved(a.at, *level, cells))).flatten().filter(|&(_, cell)| !inside(cell)))
}

/// The bed under the far sea and under the drawn zones' own sea, as one: seen through open water the ground is the same on both sides
/// of a zone's edge.
pub(super) fn sea_bed(zones: &[SeaZone]) -> Vec<(f32, Vec<(i32, i32)>)> {
    let far = far_sea(zones);
    let far = far.iter().flat_map(|(level, cells)| cells.iter().map(move |&cell| (*level, cell)));
    let own = zones.iter().filter_map(|a| a.out.as_ref().map(|(level, _)| moved(a.at, *level, &a.own))).flatten();
    once_each(far.chain(own))
}

/// Cell corners by their height (corner (x, z) is the north-west corner of cell (x, z)).
pub(super) type Corners = std::collections::HashMap<(i32, i32), f32>;

fn corners_of((x, z): (i32, i32)) -> [(i32, i32); 4] {
    [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
}

/// The corners of the carried cells that own water of any drawn zone reaches: the carried sea lies at the own water's height there
/// (BUG-5e1a7c5e).
pub(super) fn sea_pins(carried: &[(i32, i32)], own: &Corners) -> Corners {
    carried.iter().flat_map(|&cell| corners_of(cell)).filter_map(|c| own.get(&c).map(|h| (c, *h))).collect()
}

/// The carried sea at every corner of `cells`: a pinned corner's own height; a free one between the pinned heights around it, each
/// weighted by one over the squared distance to its nearest corner (Let's Go's own seas slope from one height to another, Route 13).
/// One pinned height: exactly that; no pin: `laid`.
pub(super) fn sea_heights(cells: &[(i32, i32)], pins: &Corners, laid: f32) -> Corners {
    let hundredth = |h: f32| (h * 100.).round() as i32;
    // the heights apart to a hundredth, each with its pins at its edge (the nearest of them is always one of those)
    let mut heights: std::collections::BTreeMap<i32, (f32, Vec<(i32, i32)>)> = Default::default();
    for (&(x, z), &h) in pins {
        let (_, edge) = heights.entry(hundredth(h)).or_insert((h, Vec::new()));
        if [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)].iter().any(|c| pins.get(c).is_none_or(|other| hundredth(*other) != hundredth(h))) {
            edge.push((x, z));
        }
    }
    let mut out = Corners::new();
    for c in cells.iter().flat_map(|&cell| corners_of(cell)) {
        if out.contains_key(&c) {
            continue;
        }
        let h = pins.get(&c).copied().unwrap_or_else(|| match heights.len() {
            0 => laid,
            1 => heights.values().next().map_or(laid, |(h, _)| *h),
            _ => {
                let (sum, weights) = heights.values().fold((0., 0.), |(sum, weights), (h, edge)| {
                    let near = edge.iter().map(|&(x, z)| ((x - c.0) as f32).powi(2) + ((z - c.1) as f32).powi(2)).fold(f32::MAX, f32::min);
                    (sum + h / near, weights + 1. / near)
                });
                sum / weights
            }
        });
        out.insert(c, h);
    }
    out
}

/// The bed at every corner of `cells`: `SEA_FLOOR_UNDER` under the lowest of the sea there (the own water's where it reaches the
/// corner, else `sea`) and the own water over the four cells that meet at the corner (`low`): over no cell that holds water does the
/// bed lie over it.
pub(super) fn bed_heights(cells: &[(i32, i32)], sea: &Corners, own: &Corners, low: &std::collections::HashMap<(i32, i32), f32>) -> Corners {
    cells
        .iter()
        .flat_map(|&cell| corners_of(cell))
        .filter_map(|(x, z)| {
            let at = *own.get(&(x, z)).or_else(|| sea.get(&(x, z)))?;
            let lowest = [(x - 1, z - 1), (x, z - 1), (x - 1, z), (x, z)].iter().filter_map(|c| low.get(c)).copied().fold(at, f32::min);
            Some(((x, z), lowest - crate::presentation::SEA_FLOOR_UNDER))
        })
        .collect()
}

/// A made zone's model or piece, with the tag of the place it was drawn for (`presentation::map_tag`): the place's scenery
/// (scenery_loaded.rs). Its `MapPiece` stays the one of no map, so that every rebuild makes the zones anew.
#[derive(Component)]
pub(super) struct ZonePiece(pub u64);
/// A made zone's own model: its ground, banks and walls, one mesh over wide ground, that no rule for things in a lens may hide.
#[derive(Component)]
pub(super) struct ZoneModel;

/// Which of the made world's drawn things a root is (its zone, file and place in the zone, not where the zone lies from the player's):
/// a redraw keeps the root that is already standing.
#[derive(Component)]
pub(super) struct Stood(pub String);

/// A new piece of a zone that only meets the place stood on, not given its scene yet: its file and whether it is that zone's own model.
#[derive(Component)]
pub(super) struct ZoneLater(Handle<Scene>, bool);

type Clips = std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, u64, Option<std::sync::Arc<super::scene_anim::SceneAnimData>>)>;

/// The zone's own moving materials, read once and kept while the file stays as it is.
fn clip_of(folder: &std::path::Path, zone: &str) -> Option<std::sync::Arc<super::scene_anim::SceneAnimData>> {
    static KEPT: std::sync::LazyLock<std::sync::Mutex<Clips>> = std::sync::LazyLock::new(Default::default);
    let path = folder.join("models").join(format!("{zone}.anim.json"));
    let now = std::fs::metadata(&path).and_then(|m| Ok((m.modified()?, m.len()))).ok()?;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, long, clip)) = kept.get(&path) && (*when, *long) == now {
        return clip.clone();
    }
    let clip = std::fs::read_to_string(&path).ok().and_then(|text| {
        super::scene_anim::parse(&text).map_err(|e| error!("zone {zone}: its animation: {e}")).ok().map(std::sync::Arc::new)
    });
    kept.insert(path, (now.0, now.1, clip.clone()));
    clip
}

/// A piece still waiting for its scene, as a test needs one.
#[cfg(test)]
pub(super) fn held_back() -> ZoneLater {
    ZoneLater(Handle::default(), false)
}

/// A thing of a view he has walked out of: hidden, no zone's any longer, despawned a budget a frame (`let_leaving_go`).
#[derive(Component)]
pub(super) struct Leaving;

/// The nodes one frame despawns of what was left behind (the first thing always goes).
const LEAVING_NODES_A_FRAME: usize = 500;

/// Takes a thing out of the picture and out of every system that reads zones, for `let_leaving_go` to despawn (BUG-24511ded: a
/// walk over a border despawned some four thousand nodes in its own frame).
pub(super) fn leave(c: &mut Commands, e: Entity) {
    c.entity(e).try_insert((Leaving, Visibility::Hidden))
        .remove::<(Stood, ZonePiece, MadeAhead, ZoneLater, ZoneThing, ZoneAppears, ZoneGate, ZoneLeaf, ZoneHeal, ZoneShip)>();
}

pub(super) fn let_leaving_go(mut c: Commands, leaving: Query<Entity, With<Leaving>>, children: Query<&Children>) {
    let mut nodes = 0;
    for e in &leaving {
        nodes += 1 + children.iter_descendants(e).count();
        c.entity(e).despawn();
        if nodes >= LEAVING_NODES_A_FRAME {
            break;
        }
    }
}

/// The pieces one frame gives their scenes; a zone's own model is the only thing in its frame.
const ROOTS_A_FRAME: usize = 8;

/// The frame's share of the waiting pieces (design crossing-pause, card C): a walk over a border asks no frame for a whole map's scenes.
/// The zones' own models first (the ground), then what stands nearest him.
/// Under the full darkness nobody sees a long frame: every waiting piece is given at once.
pub(super) fn give_zone_scenes(mut c: Commands, waiting: Query<(Entity, &ZoneLater, &Transform)>, s: Res<Simulation>, fade: Option<Res<super::fade::Fade>>) {
    let him = Vec2::new(s.game.position.0 as f32 + 0.5, s.game.position.1 as f32 + 0.5);
    let mut order: Vec<_> = waiting.iter().map(|(e, later, at)| (!later.1, at.translation.xz().distance(him), e, later)).collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let share = if fade.is_some_and(|f| f.alpha() >= 1.) {
        order.len()
    } else if order.first().is_some_and(|first| !first.0) {
        1
    } else {
        ROOTS_A_FRAME
    };
    for (_, _, e, later) in order.into_iter().take(share) {
        c.entity(e).try_insert(SceneRoot(later.0.clone())).remove::<ZoneLater>();
    }
}

/// The piece that is the room's own model (its walls, beams and ceiling), not one of the things that stand in it.
#[derive(Component)]
pub(super) struct ZoneShell;

/// A zone's model or piece whose file would not load after every try: nothing waits for it any longer.
#[derive(Component)]
pub(super) struct GivenUp;

/// A zone's file that failed to load is asked for again.
pub(super) fn retry_failed_zone_files(mut c: Commands, time: Res<Time<bevy::time::Real>>, server: Res<AssetServer>,
    roots: Query<(Entity, &SceneRoot, &Stood), Without<GivenUp>>, mut tried: Local<std::collections::HashMap<String, (u8, f32)>>,
    mut failures: MessageReader<bevy::asset::UntypedAssetLoadFailedEvent>, mut broken: Local<std::collections::HashSet<String>>,
    mut asked: Local<std::collections::HashMap<String, Handle<bevy::asset::LoadedUntypedAsset>>>) {
    // (a root holds a part of a file, `#Scene0`, whose own state never says it failed: the failure's message names the file)
    broken.extend(failures.read().map(|f| f.path.without_label().to_string()));
    // Pieces share a file: each file is counted and asked once, whoever stands of it.
    let mut failed: std::collections::HashMap<String, Vec<(Entity, &str)>> = Default::default();
    let mut labelled: std::collections::HashMap<String, bevy::asset::AssetPath<'static>> = Default::default();
    for (e, root, thing) in &roots {
        let Some(path) = root.0.path() else { continue };
        let file = path.without_label().to_string();
        if matches!(server.load_state(&root.0), bevy::asset::LoadState::Loaded) {
            tried.remove(&file);
            broken.remove(&file);
            asked.remove(&file);
        } else if broken.contains(&file) {
            labelled.entry(file.clone()).or_insert_with(|| path.clone_owned());
            failed.entry(file).or_default().push((e, thing.0.split(' ').next().unwrap_or_default()));
        }
    }
    for (file, standing) in failed {
        let (tries, since) = tried.entry(file.clone()).or_default();
        *since += time.delta_secs();
        if *since < 1. {
            continue;
        }
        *since = 0.;
        let place = standing[0].1;
        if *tries < TRIES {
            *tries += 1;
            broken.remove(&file);
            error!("zone {place}: {file} failed to load: asked for again ({tries} of {TRIES})");
            // (the whole file is asked for, which fills the part's handle the root holds: asking for the part does nothing while
            // that handle still says it is loading, and `reload` nothing unless the server watches its files)
            asked.insert(file.clone(), server.load_untyped(labelled[&file].without_label().into_owned()));
        } else {
            error!("zone {place}: {file} failed to load: given up, its part of the room is not drawn");
            tried.remove(&file);
            for (e, _) in standing {
                c.entity(e).try_insert(GivenUp);
            }
        }
    }
}
const TRIES: u8 = 3;

/// A model or piece of a zone that only meets the place stood on: its meshes are not drawn until they are dressed.
#[derive(Component)]
pub(super) struct Neighbour;

#[derive(Component)]
pub(super) struct HeldPlain;

/// A neighbour's mesh that still wears the file's plain material is on no camera's layer until `letsgo_material::swap` has
/// dressed it (walked toward over an edge, with no darkness to wait behind, it stood there as a flat plain thing). One
/// that has become the place stood on is drawn as it is: ground walked on is never missing.
pub(super) fn hold_plain_neighbours(mut c: Commands, plain: super::scenery_loaded::UnswappedMeshes, held: Query<(Entity, Has<super::letsgo_material::LgSeen>, Has<super::letsgo_material::LgUnswappable>), With<HeldPlain>>,
    parents: Query<&ChildOf>, near: Query<(), With<Neighbour>>) {
    let beside = |e: Entity| std::iter::successors(Some(e), |e| parents.get(*e).ok().map(ChildOf::parent)).take(65).any(|e| near.contains(e));
    for (entity, dressed, never) in &held {
        if dressed || never || !beside(entity) {
            c.entity(entity).try_remove::<(HeldPlain, RenderLayers)>();
        }
    }
    for (entity, ..) in &plain {
        if !held.contains(entity) && beside(entity) {
            c.entity(entity).try_insert((HeldPlain, RenderLayers::none()));
        }
    }
}

/// Whether `entity` is (under) a zone's model or piece drawn for the place tagged `tag`.
pub(super) fn in_zone(entity: Entity, parents: &Query<&ChildOf>, pieces: &Query<(&ZonePiece, Option<&bevy::scene::SceneInstance>, Has<GivenUp>)>, tag: u64) -> bool {
    std::iter::successors(Some(entity), |e| parents.get(*e).ok().map(ChildOf::parent)).take(65).any(|e| pieces.get(e).is_ok_and(|(piece, _, given_up)| piece.0 == tag && !given_up))
}

/// How many of the zones' models and pieces drawn for the place tagged `tag` are not yet placed in the world, one where none is
/// spawned yet, and how many of their meshes still wear the file's plain material (`letsgo_material::swap` leaves a mesh so while its
/// pictures are on their way: a hedge without its leaves). The door's darkness waits for them (fade.rs).
pub(super) fn not_placed(pieces: &Query<(&ZonePiece, Option<&bevy::scene::SceneInstance>, Has<GivenUp>)>, plain: &super::scenery_loaded::UnswappedMeshes, parents: &Query<&ChildOf>, spawner: &bevy::scene::SceneSpawner, tag: u64) -> usize {
    let mut mine = pieces.iter().filter(|(piece, ..)| piece.0 == tag).peekable();
    if mine.peek().is_none() {
        return 1;
    }
    mine.filter(|(_, instance, given_up)| !given_up && !instance.is_some_and(|i| spawner.instance_is_ready(**i))).count()
        + plain.iter().filter(|(entity, ..)| in_zone(*entity, parents, pieces, tag)).count()
}

/// The made harbour's own ship, and where she stands along x at her berth: the departure slides her from there (ss_anne_screen).
#[derive(Component)]
pub(super) struct ZoneShip(pub f32, pub Option<Vec3>);

/// Whether the player stands in a made room that lies under the open sky (world_zone.rs `open_air`), read once for each place.
pub(super) fn open_sky(seen: &mut (String, bool), zones: Option<&ZoneScenes>, world: &firered_native_prototype::World, map: &str, at: Cell) -> bool {
    let Some((folder, _)) = zones.and_then(|z| z.0.as_ref()) else { return false };
    if seen.0 != map {
        let here = shown(world.map(map), world.laid.as_deref(), at);
        *seen = (map.to_owned(), here.first().is_some_and(|(zone, _)| firered_native_prototype::world_zone::open_air(folder, zone)));
    }
    seen.1
}

/// Whether the player stands on a ship's deck (world_zone.rs `on_deck`).
pub(super) fn on_deck(zones: Option<&ZoneScenes>, world: &firered_native_prototype::World, map: &str, at: Cell) -> bool {
    let Some((folder, _)) = zones.and_then(|z| z.0.as_ref()) else { return false };
    shown(world.map(map), world.laid.as_deref(), at).first().is_some_and(|(zone, _)| firered_native_prototype::world_zone::on_deck(folder, zone))
}

/// The zones that are drawn where the player stands in `m`, each with where it lies from it.
pub(super) fn shown(m: &firered_native_prototype::Map, laid: Option<&firered_native_prototype::world_layer::Laid>, at: Cell) -> Vec<(String, Cell)> {
    // A laid place goes by FireRed's id in the game, its files by its zones' names; one Let's Go cuts in two has both, each where it lies.
    match laid {
        // (of two grids stood apart only the one stood on; a neighbour of a place cut in two draws only the zone it meets)
        Some(laid) => laid.about(&m.id, at, &m.joined, (m.width() as i32, m.height() as i32)),
        None => std::iter::once((m.id.clone(), Cell::default())).chain(m.joined.iter().cloned()).collect(),
    }
}

/// A zone's own drawing: its model and pieces, and those of the zones that meet it. `presentation::rebuild` asks for it in place of
/// everything it builds from FireRed's cells, after it has cleared what stood before.
/// What `spawn` reads of one zone lying at one offset.
pub(super) struct ZoneRead {
    model: String,
    placed: Vec<firered_native_prototype::world_zone::Placed>,
    clip: Option<std::sync::Arc<super::scene_anim::SceneAnimData>>,
    doors: Vec<([f32; 3], Vec<Cell>, bool)>,
    healers: Vec<[f32; 3]>,
    heals: Vec<firered_native_prototype::world_zone::Heal>,
    taken: Vec<([f32; 3], Cell)>,
    sky: bool,
    /// Its file says sky: its own sheet of water is noted as its sea (`OpenWater`).
    open: bool,
    barred: Vec<(String, Vec3, Vec<Cell>)>,
}

/// The reads of the zones of the next view, by (zone, offset, shown layout), done on the walk up.
type Reads = std::collections::HashMap<(String, Cell, Option<String>), ZoneRead>;

fn read_zone(folder: &std::path::Path, zone: &str, offset: Cell, form: Option<&str>) -> Option<ZoneRead> {
    let mut placed = match drawing(folder, zone, offset) {
        Err(e) => {
            error!("zone {zone}: {e}");
            return None;
        }
        Ok(placed) => placed,
    };
    // The zone's own moving materials (FORM.md), for its model.
    let mut model = format!("models/{zone}.glb");
    // A place showing another of its layouts is drawn by that layout's own model, where the maker made one.
    if let Some(shaped) = form.map(|form| format!("models/{zone}@{form}.glb")).filter(|f| folder.join(f).is_file()) {
        placed.iter_mut().filter(|p| p.file == model).for_each(|p| p.file = shaped.clone());
        model = shaped;
    }
    let clip = clip_of(folder, zone);
    let doors = leaves(folder, zone, offset).unwrap_or_else(|e| {
        error!("zone {zone}: its doors' leaves: {e}");
        Vec::new()
    });
    let healers = firered_native_prototype::world_zone::machines(folder, zone, offset);
    let heals = firered_native_prototype::world_zone::heals(folder, zone, offset).unwrap_or_else(|e| {
        error!("zone {zone}: its healing machine's heal: {e}");
        Vec::new()
    });
    let taken = removable(folder, zone, offset).unwrap_or_else(|e| {
        error!("zone {zone}: its removable things: {e}");
        Vec::new()
    });
    let sky = firered_native_prototype::world_zone::light(folder, zone).as_deref() == Some("default");
    let barred = gate_pieces(folder, zone, offset).unwrap_or_else(|e| {
        error!("zone {zone}: its gates: {e}");
        Vec::new()
    }).into_iter().map(|(file, at, cells)| (file, Vec3::from(at), cells)).collect();
    let open = firered_native_prototype::world_zone::says_sky(folder, zone);
    Some(ZoneRead { model, placed, clip, doors, healers, heals, taken, sky, open, barred })
}

/// The read of a zone: the one done on the walk up, else done now.
fn take_read(reads: &mut Reads, folder: &std::path::Path, zone: &str, offset: Cell, form: Option<&str>) -> Option<ZoneRead> {
    reads.remove(&(zone.to_string(), offset, form.map(str::to_owned))).or_else(|| read_zone(folder, zone, offset, form))
}

pub(super) fn spawn(c: &mut Commands, server: &AssetServer, zones: &ZoneScenes, m: &firered_native_prototype::Map, laid: Option<&firered_native_prototype::world_layer::Laid>,
    standing: &mut std::collections::HashMap<String, Vec<Entity>>, ahead: &std::collections::HashSet<Entity>, at: Cell, ready: Option<&mut ZonesAhead>) {
    let Some((folder, name)) = &zones.0 else { return };
    let mut slow = super::presentation::Slow::new("zone_spawn");
    // (card black-between-places: what of the call is the zones' reads and the asks of the pieces' files' heads)
    let mut heads = std::time::Duration::ZERO;
    // ... and the asks of the asset server for files (it takes a lock the loading threads hold)
    let mut loads = std::time::Duration::ZERO;
    // A gate with a model is the zone's own object, which stands there as a piece.
    let gates: Vec<_> = laid.into_iter().flat_map(|l| l.gates(&m.id)).filter(|g| g.model.is_some())
        .map(|g| (Vec3::from(firered_native_prototype::world_zone::placed(g.at)), g.cells.clone())).collect();
    let shown = shown(m, laid, at);
    // (card crossing-spans: the files read for each zone, apart from the pieces made of them; one [SLOW] zone_reads line a call)
    let mut reads = std::time::Duration::ZERO;
    let mut none = Reads::default();
    let reads_ahead = ready.map_or(&mut none, |ahead| &mut ahead.reads);
    // Two places of one zone are drawn by the same model: once.
    let mut seen = std::collections::HashSet::new();
    for (zone, offset) in shown.into_iter().filter(|s| seen.insert(s.clone())) {
        let from = std::time::Instant::now();
        match take_read(reads_ahead, folder, &zone, offset, m.layout_showing()) {
            None => {}
            Some(ZoneRead { model, placed, clip, doors, healers, heals, taken, sky, open, barred }) => {
                // A zone that only meets the place stood on (`hold_plain_neighbours`); a place's own two halves are not.
                let beside = laid.map_or(zone.as_str(), |l| l.place_of(&zone)) != m.id;
                let pieces = placed.iter().filter(|p| p.file != model).count();
                let missing = if pieces == placed.len() { " (no such file)" } else { "" };
                eprintln!("[zones] {zone}: {model}{missing}, {pieces} pieces placed");
                let ship = laid.is_some_and(|l| l.place_of(&zone) == "ssanne_exterior")
                    .then(|| firered_native_prototype::world_zone::ship(folder, &zone, offset)).flatten().map(|s| (s.file, s.funnel.map(Vec3::from)));
                reads += from.elapsed();
                for p in placed {
                    let key = stood_key(&zone, &p, offset);
                    let gate = barred.iter().filter(|(file, ..)| *file == p.file).map(|(_, stand, cells)| (stand, cells))
                        .chain(gates.iter().map(|(stand, cells)| (stand, cells)))
                        .find(|(stand, _)| p.file != model && stand.distance(Vec3::from(p.at)) < 0.01);
                    let door = doors.iter().find(|(stand, ..)| *stand == p.at);
                    let thing = taken.iter().find(|(stand, _)| p.file != model && Vec3::from(*stand).distance(Vec3::from(p.at)) < 0.01)
                        .map(|(_, cell)| ZoneThing { cell: *cell, at: Vec3::from(p.at) });
                    let appears = (!p.shown_when.is_empty()).then(|| ZoneAppears(p.shown_when.clone()));
                    // One made ahead of the border (`make_zones_ahead`) has its scene already and is dressed below as a new one.
                    let mut made = standing.get_mut(&key).and_then(Vec::pop);
                    let waited = made.is_some_and(|e| ahead.contains(&e));
                    if let Some(e) = made.take_if(|_| !waited) {
                        // It stands already: only where it lies from the player's place, and the cells named from there, are new.
                        let at = Transform::from_translation(Vec3::from(p.at)).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::from(p.scale));
                        let mut root = c.entity(e);
                        root.insert((at, ZonePiece(super::presentation::map_tag(&m.id))));
                        if beside {
                            root.insert(Neighbour);
                        } else {
                            root.remove::<Neighbour>();
                        }
                        if let Some(thing) = thing {
                            root.insert(thing);
                        }
                        if let Some(appears) = appears {
                            root.insert(appears);
                        }
                        if let Some(heal) = heals.iter().find(|h| p.file != model && Vec3::from(h.at).distance(Vec3::from(p.at)) < 0.01) {
                            root.insert(ZoneHeal(heal.clone()));
                        }
                        if let Some((_, funnel)) = ship.as_ref().filter(|(file, _)| *file == p.file) {
                            root.insert(ZoneShip(p.at[0], *funnel));
                        }
                        if let Some((_, cells)) = gate {
                            // (the cells alone: its motion, if it has one, goes on as it was)
                            root.insert(ZoneGate(cells.clone()));
                        }
                        if let Some((_, cells, _)) = door {
                            let cells = cells.clone();
                            root.entry::<ZoneLeaf>().and_modify(move |mut leaf| leaf.cells = cells);
                        }
                        continue;
                    }
                    let at = Transform::from_translation(Vec3::from(p.at)).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::from(p.scale));
                    let tag = ZonePiece(super::presentation::map_tag(&m.id));
                    let mut root = match made {
                        Some(e) => {
                            let mut root = c.entity(e);
                            root.remove::<MadeAhead>().insert((super::presentation::geo(), tag, at, Visibility::Inherited));
                            root
                        }
                        None => {
                            let from = std::time::Instant::now();
                            let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(format!("{name}/{}", p.file)));
                            loads += from.elapsed();
                            let mut root = c.spawn((super::presentation::geo(), tag, Stood(key), at, Visibility::default()));
                            // What stands on his own place is given at once; a neighbour's waits its turn (`give_zone_scenes`).
                            if beside {
                                root.insert(ZoneLater(scene, p.file == model));
                            } else {
                                root.insert(SceneRoot(scene));
                            }
                            root
                        }
                    };
                    if p.file == model {
                        root.insert(ZoneShell);
                    }
                    if beside {
                        root.insert(Neighbour);
                    }
                    if p.file == model {
                        root.insert(ZoneModel);
                    }
                    if let Some(thing) = thing {
                        root.insert(thing);
                    }
                    if let Some(appears) = appears {
                        // (hidden until `show_appearing` reads its conditions)
                        root.insert((appears, Visibility::Hidden));
                    }
                    if let Some((_, funnel)) = ship.as_ref().filter(|(file, _)| *file == p.file) {
                        root.insert((ZoneShip(p.at[0], *funnel), Visibility::default()));
                    }
                    if sky {
                        root.insert(UnderSky);
                    }
                    if open {
                        root.insert(OpenWater);
                    }
                    if let Some((_, cells)) = gate {
                        root.insert(ZoneGate(cells.clone()));
                        // A gym's gate moves (FORM.md: its clip `start` opens it); the others are there or not.
                        let from = std::time::Instant::now();
                        let motions = firered_native_prototype::world_zone::motions(&folder.join(&p.file));
                        heads += from.elapsed();
                        if let Some(i) = motions.iter().position(|m| m == "start") {
                            let from = std::time::Instant::now();
                            let clip = server.load(GltfAssetLabel::Animation(i).from_asset(format!("{name}/{}", p.file)));
                            loads += from.elapsed();
                            root.insert(GateMotion(clip)).observe(gate_ready);
                        }
                    }
                    if p.file != model && healers.iter().any(|at| Vec3::from(*at).distance(Vec3::from(p.at)) < 0.01) {
                        let from = std::time::Instant::now();
                        let steps = firered_native_prototype::world_zone::motions(&folder.join(&p.file));
                        heads += from.elapsed();
                        let from = std::time::Instant::now();
                        let steps = (0..steps.len()).map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(format!("{name}/{}", p.file)))).collect();
                        loads += from.elapsed();
                        root.insert(ZoneMachine(steps)).observe(machine_ready);
                    }
                    if let Some(heal) = heals.iter().find(|h| p.file != model && Vec3::from(h.at).distance(Vec3::from(p.at)) < 0.01) {
                        root.insert(ZoneHeal(heal.clone()));
                        // The screen's clip is bound with the piece; heal_screen.rs holds it at rest and runs it from the jingle.
                        let screen = heal.screen.as_ref().and_then(|text| {
                            super::scene_anim::parse(text).map_err(|e| error!("zone {zone}: the heal's screen: {e}")).ok()
                        });
                        if let Some(data) = screen.filter(|d| !d.materials.is_empty()) {
                            root.insert(super::scene_anim::SceneAnimRoot { data: std::sync::Arc::new(data), bound: None, clock_start: None }).observe(super::scene_anim::ready);
                        }
                    }
                    if let Some(data) = clip.as_ref().filter(|_| p.file == model) {
                        root.insert(super::scene_anim::SceneAnimRoot { data: data.clone(), bound: None, clock_start: None }).observe(super::scene_anim::ready);
                    }
                    if let Some((_, cells, stands)) = door {
                        let from = std::time::Instant::now();
                        let animated = firered_native_prototype::world_zone::animated(&folder.join(&p.file));
                        heads += from.elapsed();
                        let from = std::time::Instant::now();
                        let motion = animated.then(|| server.load(GltfAssetLabel::Animation(0).from_asset(format!("{name}/{}", p.file))));
                        loads += from.elapsed();
                        root.insert(ZoneLeaf { cells: cells.clone(), motion, stands: *stands }).observe(leaf_ready);
                    }
                }
            }
        }
    }
    let ms = reads.as_secs_f32() * 1000.;
    if ms > 3. {
        eprintln!("[SLOW] t={:.3} zone_reads {ms:.1} ms", super::stutter_smoke::seconds());
    }
    let heads = heads.as_secs_f32() * 1000.;
    let loads = loads.as_secs_f32() * 1000.;
    slow.parts(format!(" (zones' reads {ms:.1}, pieces' heads {heads:.1}, file asks {loads:.1}, rest {:.1})", (slow.so_far() - ms - heads - loads).max(0.)));
}

use firered_native_prototype::Cell;

/// The people of `m` whose thing a removable piece of its zones stands for: the game draws the piece, so not the object's own.
pub(super) fn stood_for(zones: &ZoneScenes, m: &firered_native_prototype::Map, laid: Option<&firered_native_prototype::world_layer::Laid>,
    data: Option<&firered_native_prototype::actors::Map>, at: Cell) -> std::collections::HashSet<u16> {
    let (Some((folder, _)), Some(data)) = (&zones.0, data) else { return Default::default() };
    let drawn = match laid {
        Some(laid) => laid.about(&m.id, at, &[], (0, 0)),
        None => vec![(m.id.clone(), Cell::default())],
    };
    let cells: Vec<Cell> = drawn.iter().flat_map(|(zone, offset)| removable(folder, zone, *offset).unwrap_or_default()).map(|(_, cell)| cell).collect();
    data.objects.iter().filter(|o| cells.contains(&o.at)).map(|o| o.local_id).collect()
}

/// A piece that stands for a thing FireRed takes away: the cell of FireRed's object, in the drawn place's frame, and where the
/// piece stands.
#[derive(Component)]
pub(super) struct ZoneThing {
    cell: Cell,
    at: Vec3,
}

/// A removable piece is shown while FireRed's object on its cell is, and goes where that object is pushed.
pub(super) fn show_things(s: Res<Simulation>, field: Res<super::field_screen::Field>, session: Res<super::persistence::Session>,
    mut things: Query<(&ZoneThing, &mut Transform, &mut Visibility)>) {
    let m = s.world.map(&s.game.map);
    for (thing, mut at, mut visible) in &mut things {
        let found = std::iter::once((m.id.as_str(), Cell::default())).chain(m.joined.iter().map(|(place, off)| (place.as_str(), *off))).find_map(|(place, off)| {
            let live = (place == m.id && field.actors.map == m.id).then_some(&field.actors);
            firered_native_prototype::actors::thing_on(field.line_map(place)?, off, live, thing.cell, &session.state)
        });
        let (shown, by) = found.map_or((true, [0.; 2]), |(_, shown, by)| (shown, by));
        visible.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let want = thing.at + Vec3::new(by[0], 0., by[1]);
        if at.translation != want {
            at.translation = want;
        }
    }
}

/// A piece a script makes appear: what must hold for it to be shown.
#[derive(Component)]
pub(super) struct ZoneAppears(Vec<When>);

pub(super) fn show_appearing(session: Res<super::persistence::Session>, s: Res<Simulation>, mut pieces: Query<(&ZoneAppears, &mut Visibility)>) {
    use firered_native_prototype::specials_rest::{CRACKED_ICE, ICE_HOLE};
    let events = &session.state.events;
    let map = s.world.map(&s.game.map);
    // What an ice cell is now: a cell no script has changed is whole.
    let ice = |cell: Cell| match map.cell(cell) & 0x3ff {
        CRACKED_ICE => "cracked",
        ICE_HOLE => "broken",
        _ => "whole",
    };
    for (appears, mut visible) in &mut pieces {
        let on = appears.0.iter().all(|w| match (w.cell, w.ice.as_deref()) {
            (Some(cell), Some(state)) => ice(cell) == state,
            _ => w.holds(&|flag| events.flag_get(flag), &|var| events.var_get(var).ok()),
        });
        visible.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// A model or piece of a zone under the open sky: Let's Go's cloud shadows fall on it (letsgo_material::swap).
#[derive(Component)]
pub(super) struct UnderSky;

/// A model or piece of a zone whose file says it lies under the sky: its own sheet is noted as the zone's sea even where the zone is
/// lit as a room (a harbour: the SEAGALLOP's crossing wears it, BUG-5e1a7c7d).
#[derive(Component)]
pub(super) struct OpenWater;

/// A gate's model as it stands: the cells it shuts, in the drawn place's frame.
#[derive(Component)]
pub(super) struct ZoneGate(Vec<Cell>);

/// A gate stands while a cell of it is shut: a script's setmetatile shuts and opens them.
pub(super) fn show_gates(s: Res<Simulation>, mut gates: Query<(Entity, &ZoneGate, Option<&GateMotion>, &mut Visibility)>, children: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, &LeafNode)>, clips: Option<Res<Assets<AnimationClip>>>) {
    let map = s.world.map(&s.game.map);
    for (e, gate, motion, mut visibility) in &mut gates {
        let shut = gate.0.iter().any(|c| !map.terrain_walkable(*c));
        let Some(GateMotion(motion)) = motion else {
            visibility.set_if_neq(if shut { Visibility::Inherited } else { Visibility::Hidden });
            continue;
        };
        // Its clip opens it, and backwards shuts it: it is in the picture either way.
        visibility.set_if_neq(Visibility::Inherited);
        let end = clips.as_ref().and_then(|all| all.get(motion)).map_or(f32::INFINITY, |clip| clip.duration());
        for part in children.iter_descendants(e) {
            if let Ok((mut player, node)) = players.get_mut(part) {
                swing(&mut player, node.0, !shut, end);
            }
        }
    }
}

#[derive(Component)]
pub(super) struct GateMotion(Handle<AnimationClip>);

fn gate_ready(event: On<bevy::scene::SceneInstanceReady>, gates: Query<&GateMotion>, children: Query<&Children>, players: Query<(), With<AnimationPlayer>>,
    graphs: Option<ResMut<Assets<AnimationGraph>>>, mut c: Commands) {
    let (Ok(GateMotion(clip)), Some(mut graphs)) = (gates.get(event.entity), graphs) else { return };
    for part in children.iter_descendants(event.entity).filter(|e| players.contains(*e)) {
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        c.entity(part).try_insert((AnimationGraphHandle(graphs.add(graph)), LeafNode(node)));
    }
}

/// A door's leaf as it stands in the doorway: the cells of its door, in the drawn zone's frame.
#[derive(Component)]
pub(super) struct ZoneLeaf {
    cells: Vec<Cell>,
    /// The model's `open`, where Let's Go's files hold the leaf's motion.
    motion: Option<Handle<AnimationClip>>,
    /// He stands before this door as it opens (D-2310).
    stands: bool,
}

/// A swinging leaf's model has loaded: its motion is put on the player the model came with.
fn leaf_ready(event: On<bevy::scene::SceneInstanceReady>, leaves: Query<&ZoneLeaf>, children: Query<&Children>, players: Query<(), With<AnimationPlayer>>,
    graphs: Option<ResMut<Assets<AnimationGraph>>>, mut c: Commands) {
    let (Ok(ZoneLeaf { motion: Some(clip), .. }), Some(mut graphs)) = (leaves.get(event.entity), graphs) else { return };
    for part in children.iter_descendants(event.entity).filter(|e| players.contains(*e)) {
        let (graph, node) = AnimationGraph::from_clip(clip.clone());
        c.entity(part).try_insert((AnimationGraphHandle(graphs.add(graph)), LeafNode(node)));
    }
}

/// A swinging leaf's motion on the player its model came with.
#[derive(Component)]
pub(super) struct LeafNode(AnimationNodeIndex);

/// How high each cell of the drawn place is solid (D-1561, the camera's rule), measured from what is drawn when the place changes.
#[derive(Resource, Default)]
pub(super) struct ZoneSolid {
    pub tops: std::collections::HashMap<Cell, f32>,
    /// `tops` with the joined neighbours' too: a battle's camera looks past the map's own edge.
    pub beside: std::collections::HashMap<Cell, f32>,
    /// A made room's one angle (presentation::room_pitch), worked out when the room is come into.
    pub room: Option<f32>,
    read: Option<(String, Option<String>, Option<String>)>,
}

/// The one angle of the made room `map`, from what is drawn in it and the cells he can stand on (presentation::room_pitch).
/// -> (pitch, the cells still hidden at it, how many cells he can stand on).
pub(super) fn room_view(folder: &std::path::Path, world: &firered_native_prototype::World, map: &firered_native_prototype::Map) -> (f32, Vec<Cell>, usize) {
    let drawn = world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.drawn(&map.id, Cell::default()));
    let cells: Vec<(Cell, f32)> = (0..map.height() as i32)
        .flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y)))
        .filter(|c| map.terrain_walkable(*c))
        .map(|c| (c, map.heights[c.1 as usize * map.width() + c.0 as usize]))
        .collect();
    let (pitch, hidden) = super::presentation::room_pitch(&firered_native_prototype::world_zone::solid_triangles(folder, &drawn), &cells, firered_native_prototype::riding::view_of(&map.id, Some(true)).expect("a room has a view"));
    (pitch, hidden, cells.len())
}

/// The crossing log's count of the pieces' instances: how many are made in a frame, and their nodes.
pub(super) fn count_piece(event: On<bevy::scene::SceneInstanceReady>, pieces: Query<(), With<ZonePiece>>, children: Query<&Children>) {
    if pieces.contains(event.entity) {
        super::crossing_log::note_scene_ready(children.iter_descendants(event.entity).count() + 1);
    }
}

pub(super) fn zone_solid(s: Res<Simulation>, zones: Option<Res<ZoneScenes>>, mut solid: ResMut<ZoneSolid>, near: Option<ResMut<super::letsgo_material::InRoom>>) {
    let _slow = super::presentation::Slow::new("zone_solid");
    let map = s.world.map(&s.game.map);
    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path()).filter(|_| !map.heights.is_empty());
    let part = s.world.laid.as_deref().and_then(|laid| laid.part_on(&map.id, s.game.position)).map(|(zone, _)| zone);
    let place = folder.map(|_| (map.id.clone(), map.layout_showing().map(str::to_owned), part));
    if solid.read == place {
        return;
    }
    solid.tops = folder.map_or_else(Default::default, |folder| {
        let drawn = s.world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.about(&map.id, s.game.position, &[], (0, 0)));
        firered_native_prototype::world_zone::solid(folder, &drawn, map.layout_showing())
    });
    solid.beside = folder.map_or_else(Default::default, |folder| {
        let own = (map.width() as i32, map.height() as i32);
        let drawn = s.world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.about(&map.id, s.game.position, &map.joined, own));
        firered_native_prototype::world_zone::solid(folder, &drawn, map.layout_showing())
    });
    // indoors, what hangs is no column from the floor (the field camera, the talk camera and the battle's stage all ask these)
    if let Some(folder) = folder.filter(|_| map.indoor) {
        // (a neighbouring part's cell stands off this map: against the floor of the nearest cell of it)
        let floor = |c: Cell| map.heights.get(c.1.clamp(0, map.height() as i32 - 1) as usize * map.width() + c.0.clamp(0, map.width() as i32 - 1) as usize).copied();
        let own = (map.width() as i32, map.height() as i32);
        let about = |joined: &[(String, Cell)], size: (i32, i32)| s.world.laid.as_deref().map_or_else(|| vec![(map.id.clone(), Cell::default())], |laid| laid.about(&map.id, s.game.position, joined, size));
        firered_native_prototype::world_zone::unhang(&mut solid.tops, &firered_native_prototype::world_zone::solid_triangles(folder, &about(&[], (0, 0))), floor);
        firered_native_prototype::world_zone::unhang(&mut solid.beside, &firered_native_prototype::world_zone::solid_triangles(folder, &about(&map.joined, own)), floor);
    }
    solid.room = folder.filter(|_| map.indoor).map(|folder| room_view(folder, &s.world, map).0);
    if let Some(mut near) = near {
        near.0 = folder.is_some() && (map.indoor && !map.on_the_sea() || map.closed_over());
    }
    solid.read = place;
}

/// The way the drawn zone's light travels, where the player stands on a made zone.
#[derive(Resource, Default)]
pub(super) struct ZoneSun(pub Option<Vec3>, pub bool, pub Option<f32>);

/// Reads the zone's light when the zone the player stands in changes.
pub(super) fn zone_sun(s: Res<Simulation>, zones: Option<Res<ZoneScenes>>, mut sun: ResMut<ZoneSun>, mut read: Local<Option<String>>,
    mut fog: ResMut<ZoneFog>, mut said_fog: Local<Option<firered_native_prototype::world_zone::Fog>>) {
    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path());
    let map = s.world.map(&s.game.map);
    let zone = folder.filter(|_| !map.heights.is_empty()).map(|_| {
        let cell = Cell(s.displayed.x.round() as i32, s.displayed.z.round() as i32);
        s.world.laid.as_deref().map_or(map.id.as_str(), |laid| laid.file_at(&map.id, cell).0).to_owned()
    });
    let about = said_fog_at(&s, *said_fog);
    if *read == zone {
        fog.set_if_neq_fog(about);
        return;
    }
    *said_fog = zone.as_deref().zip(folder).and_then(|(zone, folder)| firered_native_prototype::world_zone::fog(folder, zone));
    fog.set_if_neq_fog(said_fog_at(&s, *said_fog));
    let said = zone.as_deref().zip(folder).and_then(|(zone, folder)| firered_native_prototype::world_zone::sun(folder, zone));
    sun.0 = said.map(Vec3::from);
    // (under a roof of rock too: a cave or a Tanoby chamber kept the open day's split, strong sun and little even light)
    sun.1 = zone.is_some() && (map.indoor && !map.on_the_sea() || map.closed_over());
    sun.2 = zone.as_deref().zip(folder).filter(|(zone, folder)| !firered_native_prototype::world_zone::lit_whole(folder, zone)).and_then(|(zone, folder)| firered_native_prototype::world_zone::light_level(folder, zone).map(|said| if said < 1. { firered_native_prototype::daynight::cave_level(zone) } else { said }));
    *read = zone;
}

/// The fog about the player, where he stands in a zone's fog box.
#[derive(Resource, Default)]
pub(super) struct ZoneFog(pub Option<firered_native_prototype::world_zone::Fog>);

impl ZoneFog {
    /// The haze about him is the dark caves' black one.
    pub(super) fn black(&self) -> bool {
        self.0.is_some_and(|f| f.colour == [0.; 3])
    }

    fn set_if_neq_fog(&mut self, fog: Option<firered_native_prototype::world_zone::Fog>) {
        if self.0 != fog {
            self.0 = fog;
        }
    }
}

/// `fog` where the player stands in its box, in the zone's own grid.
fn said_fog_at(s: &Simulation, fog: Option<firered_native_prototype::world_zone::Fog>) -> Option<firered_native_prototype::world_zone::Fog> {
    fog.filter(|fog| {
        let map = s.world.map(&s.game.map);
        let cell = Cell(s.displayed.x.round() as i32, s.displayed.z.round() as i32);
        let own = s.world.laid.as_deref().map_or(cell, |laid| laid.file_at(&map.id, cell).1);
        fog.holds(s.displayed.x + (own.0 - cell.0) as f32, s.displayed.z + (own.1 - cell.1) as f32)
    })
}

/// What marks a fog that is asked by depth along the view and not by distance from the eye: the number Bevy reads for the glow of
/// a directional light in the fog alone, which no fog of ours has.
const BY_DEPTH: f32 = -1.;

/// Bevy's fog shader with a marked fog asked by depth: Let's Go's fog is a pass over its depth picture, and by distance the
/// picture's corners went black first (BUG-5e1a7c86, D-2354). None where the line is not Bevy's.
pub(crate) fn by_depth(source: &str) -> Option<String> {
    const THEIRS: &str = "let distance = length(view_to_world);";
    const OURS: &str = "let distance = select(length(view_to_world), abs(dot(view_to_world, view_bindings::view.world_from_view[2].xyz)), fog_params.directional_light_exponent < 0.0);";
    source.contains(THEIRS).then(|| source.replacen(THEIRS, OURS, 1))
}

/// Writes `by_depth` over Bevy's fog shader once it is loaded; its pipelines are made again by Bevy.
pub(super) fn fog_by_depth(mut shaders: ResMut<Assets<Shader>>, mut done: Local<bool>) {
    use bevy::shader::{ShaderImport, Source};
    if *done {
        return;
    }
    let Some(id) = shaders.iter().find(|(_, s)| matches!(&s.import_path, ShaderImport::Custom(p) if p == "bevy_pbr::pbr_functions")).map(|(id, _)| id) else { return };
    *done = true;
    let Some(shader) = shaders.get_mut(id) else { return };
    let Source::Wgsl(source) = &shader.source else { return };
    match by_depth(source) {
        Some(changed) => shader.source = Source::Wgsl(changed.into()),
        None => eprintln!("[zones] Bevy's fog shader has no line to read by depth: fog goes by distance"),
    }
}

/// Puts the zone's fog on the camera while the player stands in it, and what was there back afterwards.
pub(super) fn zone_fog(mut c: Commands, fog: Res<ZoneFog>, camera: Query<(Entity, Option<&DistanceFog>), With<super::SceneCamera>>,
    battle: Option<Res<super::battle_screen::Screen>>, mut before: Local<std::collections::HashMap<Entity, Option<DistanceFog>>>,
    (sun, indoors): (Option<Res<ZoneSun>>, Option<Res<super::daynight_scene::Indoors>>)) {
    // A black haze belongs to the dark: on no place that is not dimmed (a summit under the sky keeps its view).
    let dim = || firered_native_prototype::daynight::place_level(sun.as_ref().and_then(|s| s.2), indoors.as_ref().is_some_and(|i| i.0), false, false) < 1.;
    // (a battle's own stage has its own distances: battle_stage sets them)
    let fog = fog.0.filter(|_| !battle.is_some_and(|b| b.active)).filter(|f| f.colour != [0.; 3] || dim());
    for (e, now) in &camera {
        match fog {
            Some(f) => {
                let want = DistanceFog { color: Color::srgb(f.colour[0], f.colour[1], f.colour[2]), falloff: FogFalloff::Linear { start: f.near, end: f.far }, directional_light_exponent: BY_DEPTH, ..default() };
                before.entry(e).or_insert_with(|| now.cloned());
                // (the hour's haze writes its colour every frame: the zone's is written after it)
                if now.is_none_or(|n| n.color != want.color || n.directional_light_exponent != BY_DEPTH || format!("{:?}", n.falloff) != format!("{:?}", want.falloff)) {
                    c.entity(e).try_insert(want);
                }
            }
            None => {
                if let Some(was) = before.remove(&e) {
                    match was {
                        Some(was) => c.entity(e).try_insert(was),
                        None => c.entity(e).remove::<DistanceFog>(),
                    };
                }
            }
        }
    }
}

/// The sounds of the zone the player stands in, each as loud as it is where the player is; none in a battle.
pub(super) fn zone_sounds(s: Res<Simulation>, zones: Option<Res<ZoneScenes>>, battle: Res<super::battle_screen::Screen>, mut sound: ResMut<super::sound_device::SoundPlayer>,
    mut read: Local<Option<(String, Vec<Heard>)>>) {
    let folder = zones.as_ref().and_then(|z| z.0.as_ref()).map(|(folder, _)| folder.as_path());
    let map = s.world.map(&s.game.map);
    let heard: Vec<(PathBuf, f32)> = folder.filter(|_| !map.heights.is_empty() && !battle.active).map(|folder| {
        let cell = Cell(s.displayed.x.round() as i32, s.displayed.z.round() as i32);
        let (zone, own) = s.world.laid.as_deref().map_or((map.id.as_str(), cell), |laid| laid.file_at(&map.id, cell));
        if read.as_ref().is_none_or(|r| r.0 != zone) {
            *read = Some((zone.to_owned(), firered_native_prototype::world_zone::sounds(folder, zone)));
        }
        let by = Cell(cell.0 - own.0, cell.1 - own.1);
        let (x, z) = (s.displayed.x - by.0 as f32, s.displayed.z - by.1 as f32);
        read.iter().flat_map(|r| &r.1).map(|h| (h.wave.clone(), h.gain(x, z))).collect()
    }).unwrap_or_default();
    sound.sounds.ambient(&heard);
}

/// The healing machine's steps on the player its model came with.
#[derive(Component)]
pub(super) struct MachineNodes(Vec<AnimationNodeIndex>);

/// The machine's model has loaded: its steps are put on the player the model came with.
fn machine_ready(event: On<bevy::scene::SceneInstanceReady>, machines: Query<&ZoneMachine>, children: Query<&Children>, players: Query<(), With<AnimationPlayer>>,
    graphs: Option<ResMut<Assets<AnimationGraph>>>, mut c: Commands) {
    let (Ok(machine), Some(mut graphs)) = (machines.get(event.entity), graphs) else { return };
    for part in children.iter_descendants(event.entity).filter(|e| players.contains(*e)) {
        let (graph, nodes) = AnimationGraph::from_clips(machine.0.iter().cloned());
        c.entity(part).try_insert((AnimationGraphHandle(graphs.add(graph)), MachineNodes(nodes)));
    }
}

/// A healing machine's piece with what it says of the heal (world_zone.rs `Heal`): where the balls and the team's cards stand.
#[derive(Component)]
pub(super) struct ZoneHeal(pub firered_native_prototype::world_zone::Heal);

/// A healing machine as it stands: its steps.
#[derive(Component)]
pub(super) struct ZoneMachine(Vec<Handle<AnimationClip>>);

/// The nurse's heal starts every step of the machine, once.
pub(super) fn play_machines(field: Option<Res<super::field_screen::Field>>, mut machines: Query<(&MachineNodes, &mut AnimationPlayer)>, mut was: Local<bool>) {
    let heals = field.is_some_and(|f| f.healing());
    if heals && !*was {
        for (nodes, mut player) in &mut machines {
            player.stop_all();
            for &node in &nodes.0 {
                player.play(node);
            }
        }
    }
    *was = heals;
}

/// A door's leaf shuts the doorway but while the player walks in or out through it, as FireRed's door: one with a motion swings or
/// slides open and back, one without is taken out of the way.
pub(super) fn open_doors(mut s: ResMut<Simulation>, mut leaves: Query<(Entity, &ZoneLeaf, &mut Visibility)>, children: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, &LeafNode)>, clips: Option<Res<Assets<AnimationClip>>>) {
    use firered_native_prototype::door_anim::Door;
    // (the engine is told before he presses: the leaves stand with the place; written only when they change)
    let stands: Vec<Cell> = leaves.iter().filter(|(_, leaf, _)| leaf.stands).flat_map(|(_, leaf, _)| leaf.cells.iter().copied()).collect();
    if s.game.door_stands != stands {
        s.game.door_stands = stands;
    }
    for (e, leaf, mut visibility) in &mut leaves {
        let door = s.game.door_moving(&|c| leaf.cells.contains(&c));
        let opening = matches!(door, Door::Opening(_) | Door::Open);
        let Some(motion) = &leaf.motion else {
            visibility.set_if_neq(if door != Door::Closed { Visibility::Hidden } else { Visibility::Inherited });
            continue;
        };
        let end = clips.as_ref().and_then(|all| all.get(motion)).map_or(f32::INFINITY, |clip| clip.duration());
        for part in children.iter_descendants(e) {
            if let Ok((mut player, node)) = players.get_mut(part) {
                swing(&mut player, node.0, opening, end);
            }
        }
    }
}

/// Plays the motion forward to open and backward from where it stands to shut.
fn swing(player: &mut AnimationPlayer, node: AnimationNodeIndex, open: bool, end: f32) {
    let speed = if open { 1. } else { -1. };
    match player.animation_mut(node) {
        None if open => {
            player.play(node);
        }
        Some(a) if a.speed() != speed => {
            // A motion that has run out stands past its end; turned round from there it would start over.
            let at = a.seek_time().clamp(0., (end - 0.001).max(0.));
            a.replay();
            a.seek_to(at);
            a.set_speed(speed);
        }
        _ => {}
    }
}

/// The next zones' files, asked before the player is across and held until they are drawn or he turns away.
#[derive(Resource, Default)]
pub(super) struct ZonesAhead {
    of: Option<(String, String)>,
    held: Vec<Handle<Scene>>,
    /// The models of the people behind the door he walks up to: the darkness waited for them.
    people: Vec<Handle<Scene>>,
    /// The reads of the next view's zones, for the crossing's `spawn`.
    pub(super) reads: Reads,
    /// The next view's pieces that can be made before they are seen, nearest first.
    waiting: Vec<Waiting>,
    /// The next view's files being read on a background task: what stands made ahead is left as it is until they are.
    reading: Option<bevy::tasks::Task<NextView>>,
}

/// What the task has read of the next view: the model files of the zones new to it, and its pieces that can be made ahead as
/// (`Stood` key, asset file, where, how far).
struct NextView {
    reads: Reads,
    files: std::collections::BTreeSet<String>,
    pieces: Vec<(String, String, Transform, f32)>,
}

/// A piece of the next view: its `Stood` key, its scene and where it would stand seen from the next place.
pub(super) struct Waiting {
    key: String,
    scene: Handle<Scene>,
    at: Transform,
    far: f32,
}

/// A piece made ahead of a border: hidden, of no place's tag, until the crossing takes it (`spawn`).
#[derive(Component)]
pub(super) struct MadeAhead;

/// The `ZonePiece` tag of a piece made ahead: no place's, so no door's fade waits for it.
pub(super) const AHEAD_TAG: u64 = u64::MAX;

/// Which of a zone's drawn things this is, wherever the zone lies from the player's place (`Stood`).
pub(super) fn stood_key(zone: &str, p: &firered_native_prototype::world_zone::Placed, offset: Cell) -> String {
    // (what a piece waits for is part of what it is, its cells aside: they move with the offset)
    let waits: Vec<_> = p.shown_when.iter().map(|w| (&w.ice, w.flag, w.set, w.var, &w.op, w.value)).collect();
    format!("{zone} {} {:.3} {:.3} {:.3} {:.3} {:?} {waits:?}", p.file, p.at[0] - offset.0 as f32, p.at[1], p.at[2] - offset.1 as f32, p.turn, p.scale)
}

/// Which of `wanted` (key and node count, nearest first) get made in this frame: those not made yet, as many of them as stay within
/// `budget` nodes (the first always). `made` counts what stands made ahead by key; a count of `None` is a scene not loaded yet,
/// which waits: a root given before its file has landed would be made with all the others in the frame they land.
fn to_make(wanted: &[(&str, Option<usize>)], made: &std::collections::HashMap<&str, usize>, budget: usize) -> Vec<usize> {
    let mut have = made.clone();
    let open: Vec<(usize, usize)> = wanted.iter().enumerate().filter_map(|(i, (key, nodes))| {
        if let Some(n) = have.get_mut(key).filter(|n| **n > 0) {
            *n -= 1;
            return None;
        }
        nodes.map(|nodes| (i, nodes))
    }).collect();
    let count = super::presentation::pieces_within_budget(open.iter().map(|(_, nodes)| *nodes), budget);
    open.into_iter().take(count).map(|(i, _)| i).collect()
}

/// Makes the next view's pieces, hidden, a node budget a frame, and takes away those of a view he has turned from.
pub(super) fn make_zones_ahead(mut c: Commands, ahead: Res<ZonesAhead>, scenes: Res<Assets<Scene>>, made: Query<(Entity, &Stood), With<MadeAhead>>) {
    if ahead.reading.is_some() || ahead.waiting.is_empty() && made.is_empty() {
        return;
    }
    let _slow = super::presentation::Slow::new("zones_ahead");
    let mut wanted: std::collections::HashMap<&str, usize> = Default::default();
    for w in &ahead.waiting {
        *wanted.entry(w.key.as_str()).or_default() += 1;
    }
    let mut kept: std::collections::HashMap<&str, usize> = Default::default();
    for (e, stood) in &made {
        match wanted.get_mut(stood.0.as_str()).filter(|n| **n > 0) {
            Some(n) => {
                *n -= 1;
                *kept.entry(stood.0.as_str()).or_default() += 1;
            }
            None => c.entity(e).despawn(),
        }
    }
    let list: Vec<(&str, Option<usize>)> = ahead.waiting.iter()
        .map(|w| (w.key.as_str(), scenes.get(&w.scene).map(|s| s.world.iter_entities().count().max(1)))).collect();
    for i in to_make(&list, &kept, super::presentation::PIECE_NODES_PER_FRAME) {
        let w = &ahead.waiting[i];
        c.spawn((ZonePiece(AHEAD_TAG), MadeAhead, Stood(w.key.clone()), SceneRoot(w.scene.clone()), w.at, Visibility::Hidden));
    }
}

/// The pieces of `zone` (lying at `offset`) that can be made before they are seen: not the ones something is done to when their
/// scene is ready (a door's leaf, a gate, the healing machine, a model that moves), which the crossing makes as before.
fn can_wait(folder: &std::path::Path, zone: &str, offset: Cell, gates: &[Vec3]) -> Vec<firered_native_prototype::world_zone::Placed> {
    let model = format!("models/{zone}.glb");
    // (read now, on the way to the border, so that the crossing finds it kept)
    clip_of(folder, zone);
    let moves = folder.join("models").join(format!("{zone}.anim.json")).is_file();
    let mut stands: Vec<Vec3> = gates.to_vec();
    stands.extend(leaves(folder, zone, offset).unwrap_or_default().into_iter().map(|(at, ..)| Vec3::from(at)));
    stands.extend(gate_pieces(folder, zone, offset).unwrap_or_default().into_iter().map(|(_, at, _)| Vec3::from(at)));
    stands.extend(firered_native_prototype::world_zone::machines(folder, zone, offset).into_iter().map(Vec3::from));
    stands.extend(firered_native_prototype::world_zone::heals(folder, zone, offset).unwrap_or_default().into_iter().map(|h| Vec3::from(h.at)));
    drawing(folder, zone, offset).unwrap_or_default().into_iter()
        .filter(|p| {
            let waits = if p.file == model { !moves } else { !stands.iter().any(|at| at.distance(Vec3::from(p.at)) < 0.01) };
            if !waits {
                // (the crossing makes this one and asks its motions: read now, so that its frame opens no file, BUG-24511ded)
                firered_native_prototype::world_zone::motions(&folder.join(&p.file));
            }
            waits
        })
        .collect()
}

/// The model keys of the people of `id`, each once.
fn people_keys(world: &firered_native_prototype::World, id: &str) -> Vec<&'static str> {
    let table = firered_native_prototype::people_models::table();
    let mut out: Vec<&'static str> = Vec::new();
    for n in world.map(id).npcs.iter().filter(|n| table.is_person(&n.graphics)) {
        if let Some(key) = super::models::npc_key(&n.graphics).filter(|k| !out.contains(k)) {
            out.push(key);
        }
    }
    out
}

/// How near a door is (cells, the longer way) before the map behind it is asked for.
const DOOR_AHEAD: i32 = 4;

/// The map behind the nearest door within `DOOR_AHEAD` cells of `cell`: a room from the open, or the way out of one. A door is a way
/// into the next map as a border is, and its files were first asked under the fade's black (BUG-24511ded).
fn door_ahead(world: &firered_native_prototype::World, map: &firered_native_prototype::Map, cell: Cell) -> Option<String> {
    let far = |at: Cell| (at.0 - cell.0).abs().max((at.1 - cell.1).abs());
    map.warps.iter().filter(|w| far(w.at) <= DOOR_AHEAD && w.to_indoor.is_some() && w.map != map.id && !world.map(&w.map).heights.is_empty())
        .min_by_key(|w| far(w.at)).map(|w| w.map.clone())
}

/// Asks for the models and pieces of the zones a walk through a door near by, or over the nearest border, would bring into view.
pub(super) fn ask_zones_ahead(s: Res<Simulation>, zones: Option<Res<ZoneScenes>>, server: Res<AssetServer>, mut ahead: ResMut<ZonesAhead>,
    catalog: Option<Res<super::models::Catalog>>, mut at: Local<Option<(String, i32, i32, u8)>>) {
    // (the place has changed and is not drawn yet: what was asked for it stands until the rebuild has taken it)
    if s.dirty {
        return;
    }
    let Some((folder, name)) = zones.as_ref().and_then(|z| z.0.as_ref()) else { return };
    // What the task has read is taken up first, also while he stands: only the asking of the files is left for the frame.
    if let Some(read) = ahead.reading.as_mut().and_then(|task| bevy::tasks::block_on(bevy::tasks::futures_lite::future::poll_once(task))) {
        ahead.reading = None;
        // (the same paths `spawn` asks, so what has landed is what it draws)
        ahead.reads = read.reads;
        ahead.held = read.files.into_iter().map(|file| server.load(GltfAssetLabel::Scene(0).from_asset(file))).collect();
        let mut waiting: Vec<Waiting> = read.pieces.into_iter()
            .map(|(key, file, at, far)| Waiting { key, scene: server.load(GltfAssetLabel::Scene(0).from_asset(file)), at, far }).collect();
        waiting.sort_by(|a, b| a.far.total_cmp(&b.far));
        ahead.waiting = waiting;
    }
    let cell = s.game.position;
    let pace = super::presentation::ticks_a_tile(s.free_active.then_some(s.free.pace), s.game.motion.as_ref().map(|m| m.duration)).unwrap_or(16);
    let state = (s.game.map.clone(), cell.0, cell.1, pace);
    if at.as_ref() == Some(&state) {
        return;
    }
    *at = Some(state);
    let map = s.world.map(&s.game.map);
    let held_via = ahead.of.as_ref().map(|of| of.1.as_str());
    let made = !map.heights.is_empty();
    let door = made.then(|| door_ahead(&s.world, map, cell)).flatten();
    let through = door.is_some();
    let via = door.or_else(|| (made && !map.indoor).then(|| super::presentation::border_ahead(&s.world, &map.id, (cell.0, cell.1), held_via, pace)).flatten());
    let of = via.map(|via| (map.id.clone(), via));
    if of == ahead.of {
        return;
    }
    ahead.of = of;
    let Some((here, via)) = ahead.of.clone() else {
        (ahead.reading, ahead.held, ahead.waiting, ahead.reads, ahead.people) = Default::default();
        return;
    };
    ahead.people = match &catalog {
        Some(catalog) if through => people_keys(&s.world, &via).into_iter().filter(|k| catalog.has(k)).map(|k| catalog.scene(k)).collect(),
        _ => Vec::new(),
    };
    // Only what the game itself knows is gathered here; every file of the next view is read and parsed on the task.
    let laid = s.world.laid.as_deref();
    let drawn = |id: &str, from: Cell| shown(s.world.map(id), laid, from).into_iter().map(|(zone, _)| zone).collect::<std::collections::BTreeSet<_>>();
    let fresh: Vec<String> = drawn(&via, Cell::default()).difference(&drawn(&here, cell)).cloned().collect();
    let next = s.world.map(&via);
    let off = map.joined.iter().find(|(id, _)| *id == via).map_or(Vec3::ZERO, |(_, o)| Vec3::new(o.0 as f32, 0., o.1 as f32));
    let player = Vec3::new(cell.0 as f32, 0., cell.1 as f32);
    let gates: Vec<Vec3> = laid.into_iter().flat_map(|l| l.gates(&via)).filter(|g| g.model.is_some())
        .map(|g| Vec3::from(firered_native_prototype::world_zone::placed(g.at))).collect();
    let stands = drawn(&here, cell);
    let mut seen = std::collections::HashSet::new();
    let beyond: Vec<(String, Cell)> = shown(next, laid, Cell::default()).into_iter().filter(|s| !stands.contains(&s.0) && seen.insert(s.clone())).collect();
    let form = next.layout_showing().map(str::to_owned);      // (the task outlives the borrow of the game)
    // (every zone of the view he walks to, the standing ones too: its things rest on their faces, which the crossing must not read)
    let things: Vec<String> = shown(next, laid, Cell::default()).into_iter().map(|(zone, _)| zone).collect();
    let view: Vec<(String, Cell)> = shown(next, laid, Cell::default());
    let (folder, name) = (folder.clone(), name.clone());
    ahead.reading = Some(bevy::tasks::AsyncComputeTaskPool::get().spawn(async move {
        for zone in &things {
            firered_native_prototype::world_zone::warm_faces(&folder, zone);
        }
        let files = fresh.iter().flat_map(|zone| drawing(&folder, zone, Cell::default()).unwrap_or_default()).map(|p| format!("{name}/{}", p.file)).collect();
        let mut pieces = Vec::new();
        for (zone, offset) in beyond {
            let model = format!("models/{zone}.glb");
            let shaped = form.as_ref().map(|form| format!("models/{zone}@{form}.glb")).filter(|f| folder.join(f).is_file());
            // (what else `spawn` reads of a zone, so that the crossing frame finds it parsed)
            let _ = (removable(&folder, &zone, offset), firered_native_prototype::world_zone::light(&folder, &zone));
            for mut p in can_wait(&folder, &zone, offset, &gates) {
                if let Some(shaped) = shaped.as_ref().filter(|_| p.file == model) {
                    p.file = shaped.clone();
                }
                let at = Transform::from_translation(Vec3::from(p.at)).with_rotation(Quat::from_rotation_y(p.turn)).with_scale(Vec3::from(p.scale));
                pieces.push((stood_key(&zone, &p, offset), format!("{name}/{}", p.file), at, (at.translation + off).distance_squared(player)));
            }
        }
        // (through a door the place is made anew under the black: its files are held, and none of its pieces stands ahead)
        if through {
            pieces.clear();
        }
        let reads = view.into_iter().filter_map(|(zone, offset)| {
            let read = read_zone(&folder, &zone, offset, form.as_deref())?;
            Some(((zone, offset, form.clone()), read))
        }).collect();
        NextView { files, pieces, reads }
    }));
}

#[cfg(test)]
#[path = "zones_ahead_test.rs"]
mod zones_ahead_test;

#[cfg(test)]
mod tests {
    #[test]
    fn the_next_view_is_made_a_budget_a_frame_and_nothing_twice() {
        let wanted = [("a", Some(900)), ("b", Some(900)), ("c", Some(900)), ("d", None), ("a", Some(900))];
        let none = Default::default();
        assert_eq!(super::to_make(&wanted, &none, 2000), [0, 1]);
        let two = std::collections::HashMap::from([("a", 1), ("b", 1)]);
        // (`c` and the second `a`; `d` waits for its file)
        assert_eq!(super::to_make(&wanted, &two, 2000), [2, 4]);
        let all = std::collections::HashMap::from([("a", 2), ("b", 1), ("c", 1)]);
        assert_eq!(super::to_make(&wanted, &all, 2000), Vec::<usize>::new());
        // (a scene over the whole budget still goes, alone)
        assert_eq!(super::to_make(&[("e", Some(5000)), ("f", Some(1))], &none, 2000), [0]);
    }

    #[test]
    fn a_frame_makes_its_budget_of_the_next_view_and_a_view_turned_from_goes() {
        use bevy::prelude::*;
        let mut app = App::new();
        app.init_resource::<Assets<Scene>>().init_resource::<super::ZonesAhead>().add_systems(Update, super::make_zones_ahead);
        let scene = |app: &mut App, nodes: usize| {
            let mut world = World::new();
            (0..nodes).for_each(|_| {
                world.spawn_empty();
            });
            app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(world))
        };
        let waiting = [("a", 1200), ("b", 1200), ("c", 300)].map(|(key, nodes)| {
            super::Waiting { key: key.to_string(), scene: scene(&mut app, nodes), at: Transform::default(), far: 0. }
        });
        app.world_mut().resource_mut::<super::ZonesAhead>().waiting = waiting.into();
        let made = |app: &mut App| {
            app.update();
            app.world_mut().query_filtered::<(), With<super::MadeAhead>>().iter(app.world()).count()
        };
        // (1200 alone; then 1200 and 300; then nothing)
        assert_eq!([made(&mut app), made(&mut app), made(&mut app)], [1, 3, 3]);
        app.world_mut().resource_mut::<super::ZonesAhead>().waiting.clear();
        assert_eq!(made(&mut app), 0);
    }

    use super::*;
    use std::path::Path;

    /// A test that keeps hold of one drawn thing (its player, its motion) asks for no further redraw: each would make the zone anew.
    #[test]
    fn a_thing_a_removable_piece_stands_for_is_not_drawn_twice() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-stood-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models").join("pallet.json"), r#"{"pieces":[{"model":"pieces/tree.glb","at":[3.5,0,4.5],"removable":[3,4]}]}"#).unwrap();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let data: firered_native_prototype::actors::Map = serde_json::from_value(serde_json::json!({"number": [0, 0], "script": "s", "coords": [],
            "objects": [{"local_id": 7, "at": [3, 4], "elevation": 3, "flag": 0, "movement": 0, "graphics": "g", "script": "s", "trainer_type": 0, "trainer_sight": 0},
                {"local_id": 8, "at": [5, 4], "elevation": 3, "flag": 0, "movement": 0, "graphics": "g", "script": "s", "trainer_type": 0, "trainer_sight": 0}]})).unwrap();
        let zones = ZoneScenes(Some((dir.to_path_buf(), "w".into())));
        assert_eq!(stood_for(&zones, world.map("pallet"), None, Some(&data), Cell::default()), [7].into_iter().collect());
        let _ = std::fs::remove_dir_all(dir.to_path_buf());
    }

    /// The camera takes the zone's fog while the player is in it and gets its own back when he has left.
    #[test]
    fn a_zone_s_fog_is_on_the_camera_while_he_stands_in_it() {
        use bevy::pbr::{DistanceFog, FogFalloff};
        let mut app = App::new();
        app.init_resource::<ZoneFog>().add_systems(Update, zone_fog);
        let own = DistanceFog { color: Color::WHITE, falloff: FogFalloff::Linear { start: 28., end: 120. }, ..default() };
        let camera = app.world_mut().spawn((super::super::SceneCamera, own)).id();
        let bare = app.world_mut().spawn(super::super::SceneCamera).id();
        let seen = |app: &App, e: Entity| app.world().get::<DistanceFog>(e).map(|f| (f.color, format!("{:?}", f.falloff)));
        let before = seen(&app, camera);
        app.world_mut().resource_mut::<ZoneFog>().0 = Some(firered_native_prototype::world_zone::Fog {
            colour: [0.5, 0.25, 0.75], near: 9.5, far: 100., space: firered_native_prototype::world_zone::FogBox { at: [0.; 3], half: [1.; 3] } });
        app.update();
        app.update();
        let want = Some((Color::srgb(0.5, 0.25, 0.75), format!("{:?}", FogFalloff::Linear { start: 9.5, end: 100. })));
        assert_eq!((seen(&app, camera), seen(&app, bare)), (want.clone(), want));
        // (D-2354: a zone's fog is asked by depth along the view; the field's own haze stays by distance)
        let by = |app: &App, e: Entity| app.world().get::<DistanceFog>(e).unwrap().directional_light_exponent;
        assert!(by(&app, camera) < 0. && by(&app, bare) < 0.);
        app.world_mut().resource_mut::<ZoneFog>().0 = None;
        app.update();
        app.update();
        assert_eq!((seen(&app, camera), seen(&app, bare)), (before, None));
        assert!(app.world().get::<DistanceFog>(camera).unwrap().directional_light_exponent > 0.);
    }

    /// BUG-5e1a7c86, D-2354: Bevy's fog goes by distance from the eye, so the picture's corners went black first; a marked fog is
    /// asked by depth along the view, as Let's Go's pass over its depth picture is.
    #[test]
    fn a_marked_fog_is_asked_by_depth_along_the_view() {
        let bevy = "fn apply_fog() {\n    let distance = length(view_to_world);\n}\n";
        let got = by_depth(bevy).expect("Bevy's line is found");
        assert!(got.contains("fog_params.directional_light_exponent < 0.0") && got.contains("abs(dot(view_to_world, view_bindings::view.world_from_view[2].xyz))"), "{got}");
        assert!(by_depth("fn other() {}").is_none());
    }

    #[derive(Resource)]
    struct HeldStill;

    /// BUG-5e1a7c5d: a room come into has the table its rim gives way by; out of doors there is none.
    #[test]
    fn a_room_come_into_has_its_table_and_a_route_has_none() {
        for indoor in [true, false] {
            // Pallet's sea taken out: indoors with FireRed's ocean water a map lies on the sea, under the open sky (`Map::on_the_sea`)
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |map, _| {
                map.indoor = indoor;
                map.behaviors.iter_mut().filter(|b| **b == 0x15).for_each(|b| *b = 0);
            });
            app.init_resource::<super::ZoneSolid>().init_resource::<crate::letsgo_material::InRoom>().add_systems(Update, super::zone_solid);
            app.update();
            let near = app.world().resource::<crate::letsgo_material::InRoom>();
            assert_eq!(near.0, indoor, "indoor {indoor}");
        }
    }

    /// The game's own drawing systems on Pallet as a zone, run five frames with a redraw asked for in each.
    fn five_frames_of_pallet_as_a_zone(scenery: super::super::models::Scenery) -> (App, firered_native_prototype::TestPath) {
        five_frames_of_pallet_shaped(scenery, |_, _| {})
    }

    /// The same, after `shape` has had the made-up Pallet and the made world's folder.
    pub(super) fn five_frames_of_pallet_shaped(scenery: super::super::models::Scenery, shape: impl FnOnce(&mut firered_native_prototype::Map, &Path)) -> (App, firered_native_prototype::TestPath) {
        use crate::{Preferences, Simulation, daynight_scene, fade, field_screen, models, persistence, presentation};
        use bevy::scene::ScenePlugin;
        let dir = firered_native_prototype::TestPath::new(format!("zone-draw-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        std::fs::write(dir.join("world").join("models").join("pallet.glb"), b"fixture").unwrap();
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        // Pallet as a zone: heights of its own, and no FireRed neighbour.
        let pallet = world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        pallet.heights = vec![0.; pallet.width() * pallet.height()];
        pallet.connections.clear();
        shape(pallet, &dir.join("world"));
        five_frames_of(world, "pallet", scenery, dir)
    }

    /// The game's own drawing systems on `place` of `world`, its made world in `dir`'s "world".
    pub(super) fn five_frames_of(world: firered_native_prototype::World, place: &str, scenery: super::super::models::Scenery, dir: firered_native_prototype::TestPath) -> (App, firered_native_prototype::TestPath) {
        use crate::{Preferences, Simulation, daynight_scene, fade, field_screen, models, persistence, presentation};
        use bevy::scene::ScenePlugin;
        let mut game = firered_native_prototype::Game::new(&world, place);
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let mut prefs = Preferences::load(Default::default());
        prefs.letsgo_scenery = true;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin, bevy::transform::TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            // A leaf with a motion loads its clip (the game's own AnimationPlugin knows the asset).
            .init_asset::<AnimationClip>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world,
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: true,
            })
            .insert_resource(session)
            .insert_resource(prefs)
            .insert_resource(ZoneScenes(Some((dir.join("world"), "world".into()))))
            .insert_resource(scenery)
            .insert_resource(models::Kit { ready: true })
            .insert_resource(field_screen::Field::new(0))
            .init_resource::<Time<Real>>()
            .init_resource::<ClearColor>()
            .init_resource::<models::SceneResidency>()
            .init_resource::<presentation::WorldShift>()
            .init_resource::<presentation::SettledMeshes>()
            .init_resource::<presentation::BorderTrees>()
            .init_resource::<presentation::TerrainAhead>()
            .init_resource::<presentation::SceneAhead>()
            .init_resource::<presentation::BorderAhead>()
            .init_resource::<daynight_scene::DayLook>()
            .init_resource::<fade::Fade>()
            .add_systems(Startup, presentation::setup)
            // the field's own updates stand before the rebuild and ask for a redraw
            .add_systems(Update, (presentation::keep_scenes, |mut s: ResMut<Simulation>, still: Option<Res<HeldStill>>| s.dirty |= still.is_none(), presentation::rebuild, give_zone_scenes).chain());
        let server = app.world().resource::<AssetServer>().clone();
        app.insert_resource(models::Catalog::empty(server));
        for _ in 0..5 {
            app.update();
        }
        (app, dir)
    }

    /// The crossing's pause (BUG-24511ded): what left view is hidden in the crossing's picture and goes a node budget a frame after it.
    #[test]
    fn what_a_walk_leaves_behind_goes_a_budget_a_frame_after_it() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-leave-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        for zone in ["pallet", "route1"] {
            std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
        }
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for map in world.maps.iter_mut().filter(|m| m.id == "pallet" || m.id == "route1") {
            map.heights = vec![0.; map.width() * map.height()];
        }
        let height = world.map("route1").height() as i32;
        let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
        app.add_systems(Update, let_leaving_go.before(crate::presentation::rebuild));
        // forty things of a view he walks away from, a hundred nodes each
        let left: Vec<Entity> = (0..40).map(|i| {
            let e = app.world_mut().spawn((crate::presentation::geo(), ZonePiece(0), Stood(format!("gone {i}")), Transform::default(), Visibility::default())).id();
            for _ in 0..99 {
                app.world_mut().spawn(ChildOf(e));
            }
            e
        }).collect();
        let mut sim = app.world_mut().resource_mut::<crate::Simulation>();
        sim.game.map = "route1".to_string();
        sim.game.position = firered_native_prototype::Cell(12, height - 1);
        app.update();
        let alive = |app: &App| left.iter().filter(|e| app.world().get_entity(**e).is_ok()).count();
        assert_eq!(alive(&app), 40, "the crossing's own picture despawns none of them");
        assert!(left.iter().all(|e| app.world().get::<Visibility>(*e) == Some(&Visibility::Hidden)), "they are gone from the picture");
        app.update();
        assert_eq!(alive(&app), 35, "500 nodes a frame: five of a hundred");
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(alive(&app), 0, "and all of them in the end");
    }

    /// The crossing's pause: the next zone's model is not first asked on the frame he steps over.
    #[test]
    fn the_next_zones_model_is_asked_before_he_is_across() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-ahead-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        for zone in ["pallet", "route1"] {
            std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
        }
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for map in world.maps.iter_mut().filter(|m| m.id == "pallet" || m.id == "route1") {
            map.heights = vec![0.; map.width() * map.height()];
        }
        let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
        app.init_resource::<ZonesAhead>().add_systems(Update, ask_zones_ahead);
        let mut held_at = |x: i32, y: i32| {
            app.world_mut().resource_mut::<crate::Simulation>().game.position = firered_native_prototype::Cell(x, y);
            app.update();
            // (the next view's files are read on a task)
            while app.world().resource::<ZonesAhead>().reading.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(2));
                app.update();
            }
            let server = app.world().resource::<AssetServer>();
            app.world().resource::<ZonesAhead>().held.iter().filter_map(|h| server.get_path(h.id()).map(|p| p.path().to_string_lossy().replace('\\', "/"))).collect::<Vec<_>>()
        };
        assert_eq!(held_at(12, 19), Vec::<String>::new(), "no border within sixteen cells: nothing is asked");
        assert_eq!(held_at(12, 2), ["world/models/route1.glb"], "Route 1 lies two cells north");
    }

    /// Thin ice is seen: a `shown` row may name the state of an ice cell, and the piece of the live state alone is drawn.
    #[test]
    fn a_cracked_cell_shows_its_cracked_piece_and_a_broken_one_its_hole() {
        use firered_native_prototype::specials_rest::{CRACKED_ICE, ICE_HOLE};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            let row = |name: &str, state: &str, x: f32| format!(r#"{{"model": "pieces/{name}.glb", "at": [{x}, 0, 3.5], "shown_when": [{{"cell": [3, 3], "ice": "{state}"}}]}}"#);
            let rows = [row("whole", "whole", 3.5), row("cracked", "cracked", 3.5), row("hole", "broken", 3.5)].join(",");
            std::fs::write(world.join("models").join("pallet.json"), format!(r#"{{"pieces": [], "shown": [{rows}]}}"#)).unwrap();
        });
        app.add_systems(PostUpdate, show_appearing).insert_resource(HeldStill);
        let shown = |app: &mut App, ice: Option<u16>| {
            if let Some(metatile) = ice {
                app.world_mut().resource_mut::<Simulation>().world.maps.iter_mut().find(|m| m.id == "pallet").unwrap().set_metatile(Cell(3, 3), metatile, false);
            }
            app.update();
            let w = app.world_mut();
            let mut pieces = w.query_filtered::<(&Stood, &Visibility), With<ZoneAppears>>();
            let mut out: Vec<String> = pieces.iter(w).filter(|(_, v)| **v != Visibility::Hidden).map(|(s, _)| s.0.split(' ').nth(1).unwrap().to_owned()).collect();
            out.sort();
            out
        };
        assert_eq!(shown(&mut app, None), ["pieces/whole.glb"]);
        assert_eq!(shown(&mut app, Some(CRACKED_ICE)), ["pieces/cracked.glb"]);
        assert_eq!(shown(&mut app, Some(ICE_HOLE)), ["pieces/hole.glb"]);
    }

    /// Walked toward over an edge there is no darkness: a zone that meets the place is not drawn in the file's plain material
    /// while its pictures are on their way. The place stood on is drawn as ever.
    #[test]
    fn a_neighbour_s_plain_meshes_are_not_drawn_until_dressed() {
        use bevy::camera::visibility::RenderLayers;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            pallet.joined = vec![("route1".into(), Cell(0, pallet.height() as i32))];
            std::fs::write(world.join("models").join("route1.glb"), b"fixture").unwrap();
        });
        app.add_systems(PostUpdate, hold_plain_neighbours);
        let mut roots = app.world_mut().query_filtered::<(Entity, &Stood, Has<Neighbour>), With<ZonePiece>>();
        let roots: Vec<(Entity, String, bool)> = roots.iter(app.world()).map(|(e, s, n)| (e, s.0.split(' ').next().unwrap().to_owned(), n)).collect();
        let mut marked: Vec<(&str, bool)> = roots.iter().map(|(_, z, n)| (z.as_str(), *n)).collect();
        marked.sort();
        assert_eq!(marked, [("pallet", false), ("route1", true)]);
        let mesh = |app: &mut App, zone: &str| {
            let root = roots.iter().find(|r| r.1 == zone).unwrap().0;
            app.world_mut().spawn((ChildOf(root), MeshMaterial3d(Handle::<StandardMaterial>::default()), bevy::gltf::GltfMaterialExtras { value: "{}".into() })).id()
        };
        let (near, own) = (mesh(&mut app, "route1"), mesh(&mut app, "pallet"));
        app.update();
        let held = |app: &App, e: Entity| app.world().get::<RenderLayers>(e) == Some(&RenderLayers::none());
        assert!(held(&app, near), "a neighbour's plain mesh is drawn");
        assert!(!held(&app, own), "the place stood on is held back");
        app.world_mut().entity_mut(near).insert(crate::letsgo_material::LgSeen);
        app.update();
        assert!(app.world().get::<RenderLayers>(near).is_none(), "dressed, it is drawn");
    }

    /// The maker stands Let's Go's door leaf as a piece that names its door (FORM.md); its own clip moves bones no made model has, so the
    /// game takes it out of the doorway while the player is at the door.
    /// BUG-5e1a7c7d: the harbour rooms are lit as rooms and their files say the sky is over them. Their water was noted nowhere, and the
    /// crossing lay on a flat grey-blue.
    #[test]
    fn a_room_whose_file_says_sky_marks_its_model_and_pieces_for_their_water() {
        for (says, marked) in [(r#""light": "room", "sky": true"#, 2), (r#""light": "room""#, 0), (r#""light": "default", "sky": true"#, 2)] {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), format!("{{{says}}}")).unwrap();
                std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/tree.glb", "at": [8.5, 0, 4.5]}]}"#).unwrap();
            });
            let w = app.world_mut();
            assert_eq!(w.query_filtered::<(), (With<SceneRoot>, With<OpenWater>)>().iter(w).count(), marked, "{says}");
        }
    }

    #[test]
    fn only_a_zone_under_the_open_sky_marks_its_model_and_pieces_for_the_clouds() {
        for (light, marked) in [("default", 2), ("room", 0), ("dungeon", 0)] {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), format!(r#"{{"light": "{light}"}}"#)).unwrap();
                std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/tree.glb", "at": [8.5, 0, 4.5]}]}"#).unwrap();
            });
            let w = app.world_mut();
            assert_eq!(w.query_filtered::<(), (With<SceneRoot>, With<UnderSky>)>().iter(w).count(), marked, "{light}");
        }
    }

    /// Puts the door at (3, 4) of the drawn map where FireRed's door sequence would have it; None: no sequence is under way.
    fn walking_through(app: &mut App, door: Option<firered_native_prototype::door_anim::Door>) {
        use firered_native_prototype::{Cell, DoorWarp, door_anim};
        let game = &mut app.world_mut().resource_mut::<crate::Simulation>().game;
        game.door_warp = door.map(|door| {
            let mut entering = door_anim::Entering::new();
            entering.door = door;
            DoorWarp { cell: Cell(3, 4), entering, walked: false }
        });
    }

    #[test]
    fn a_doors_leaf_is_out_of_the_way_only_while_he_walks_through() {
        use crate::{Simulation, presentation};
        use firered_native_prototype::door_anim;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::create_dir_all(world.join("zones")).unwrap();
            std::fs::write(world.join("zones").join("pallet.json"), r#"{"doors": [{"id": "pallet:door:0", "cells": [[3, 4]]}]}"#).unwrap();
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/leaf.glb", "at": [3.5, 0, 4.0], "door": "pallet:door:0"}, {"model": "pieces/tree.glb", "at": [8.5, 0, 4.5]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, open_doors);
        let mut hidden_with_him_at = |app: &mut App, at: Vec3, door: Option<door_anim::Door>| {
            app.world_mut().resource_mut::<Simulation>().displayed = at;
            walking_through(app, door);
            app.update();
            let w = app.world_mut();
            let mut out: Vec<(String, bool)> = w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
                .filter_map(|(r, v)| Some((r.0.path()?.to_string(), *v == Visibility::Hidden)))
                .filter(|(path, _)| path.contains("pieces/")).collect();
            out.sort();
            out.into_iter().map(|(_, hidden)| hidden).collect::<Vec<_>>()
        };
        use door_anim::Door::{Closing, Open, Opening};
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 8.), None), [false, false], "four cells off: the door is shut");
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 5.), None), [false, false], "standing before it: still shut");
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 5.), Some(Opening(0))), [true, false], "walking in: the leaf is out of the way, the tree stands");
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 4.), Some(Open)), [true, false], "in it");
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 4.), Some(Closing(0))), [true, false], "not yet shut");
        assert_eq!(hidden_with_him_at(&mut app, Vec3::new(3., 0., 5.), None), [false, false], "out and past it: shut");
    }

    /// FORM.md: where Let's Go's files hold the leaf's motion, its model has one animation, `open`: the game plays it as the player comes
    /// to the door and back as he goes, and the leaf stays in the picture.
    #[test]
    fn a_leaf_with_a_motion_swings_open_and_shut() {
        use firered_native_prototype::door_anim;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::create_dir_all(world.join("zones")).unwrap();
            std::fs::create_dir_all(world.join("pieces")).unwrap();
            let json = r#"{"asset":{"version":"2.0"},"animations":[{"name":"open"}]}  "#;
            let json = &json[..json.len() / 4 * 4];
            let mut glb = b"glTF".to_vec();
            for n in [2, 20 + json.len() as u32, json.len() as u32, 0x4E4F_534A] {
                glb.extend(n.to_le_bytes());
            }
            glb.extend(json.as_bytes());
            std::fs::write(world.join("pieces").join("swing.glb"), glb).unwrap();
            std::fs::write(world.join("zones").join("pallet.json"), r#"{"doors": [{"id": "pallet:door:0", "cells": [[3, 4]]}]}"#).unwrap();
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/swing.glb", "at": [3.5, 0, 4.0], "door": "pallet:door:0"}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, open_doors).insert_resource(HeldStill);
        let w = app.world_mut();
        let leaf = w.query_filtered::<Entity, With<ZoneLeaf>>().single(w).unwrap();
        // The player and its motion are what the loaded model brings (no model loads in a test).
        let node = AnimationNodeIndex::new(1);
        let moving = w.spawn((AnimationPlayer::default(), LeafNode(node), ChildOf(leaf))).id();
        let mut with_the_door = |app: &mut App, door: Option<door_anim::Door>| {
            walking_through(app, door);
            app.update();
            let w = app.world();
            (w.get::<AnimationPlayer>(moving).unwrap().animation(node).map(|a| a.speed()), *w.get::<Visibility>(leaf).unwrap() == Visibility::Hidden)
        };
        use door_anim::Door::{Closing, Opening};
        assert_eq!(with_the_door(&mut app, None), (None, false), "nobody going through: nothing has moved");
        assert_eq!(with_the_door(&mut app, Some(Opening(0))), (Some(1.), false), "he walks in: it opens, and is seen to");
        assert_eq!(with_the_door(&mut app, Some(Closing(0))), (Some(-1.), false), "behind him: it shuts");
        assert_eq!(with_the_door(&mut app, Some(Opening(0))), (Some(1.), false), "out again: it opens again");
        // Run out past its end, then turned round: it goes back from the end.
        let mut run_out = AnimationPlayer::default();
        run_out.play(node).set_seek_time(1.02);
        swing(&mut run_out, node, false, 1.0);
        let turned = run_out.animation(node).unwrap();
        assert!(turned.speed() == -1. && turned.seek_time() < 1.0 && turned.seek_time() > 0.99, "{}", turned.seek_time());
    }

    /// FORM.md's `toward.shadow`: the game has one sun, and on a made zone its light travels the way the zone's file says, the light
    /// Let's Go casts its shadows with. A zone that says none keeps the hour's sun.
    #[test]
    fn the_sun_on_a_made_zone_travels_the_way_the_zone_says() {
        use crate::{daynight_scene, presentation};
        let travels = |zone: &'static str| {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), zone).unwrap();
            });
            app.init_resource::<ZoneSun>().init_resource::<ZoneFog>().init_resource::<daynight_scene::LightDim>().init_resource::<daynight_scene::Indoors>().add_systems(PostUpdate, (zone_sun, daynight_scene::shine).chain());
            app.update();
            let w = app.world_mut();
            w.query_filtered::<&Transform, With<presentation::SceneSun>>().single(w).unwrap().forward().as_vec3()
        };
        let says = travels(r#"{"toward": {"shadow": [0.39, -0.82, -0.42]}}"#);
        assert!(says.distance(Vec3::new(0.39, -0.82, -0.42).normalize()) < 0.01, "as the file says: {says}");
        let down = travels(r#"{"toward": {"shadow": [0, -1, 0]}}"#);
        assert!(down.distance(Vec3::NEG_Y) < 0.01, "a room's is straight down: {down}");
        let silent = travels("{}");
        assert!(silent.distance(says) > 0.05 && silent.distance(down) > 0.05 && silent.y < 0., "none said: the hour's: {silent}");
    }

    /// FORM.md's `light_level`: a made zone says how much of full daylight its place has (a cave 0.3); the sun and the ambient light
    /// are drawn that much.
    /// Let's Go draws the ice cave at full light (its pictures beside ours: at the cave's 0.3 Seafoam was a dim navy), and its
    /// own battle ground is how a zone file says it is that cave. Every other cave keeps the cave's share.
    #[test]
    fn an_ice_cave_is_lit_whole_and_every_other_cave_is_not() {
        use crate::{daynight_scene, presentation};
        let lights = |zone: &'static str| {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), zone).unwrap();
            });
            app.insert_resource(daynight_scene::Indoors(true));
            app.init_resource::<ZoneSun>().init_resource::<ZoneFog>().init_resource::<daynight_scene::LightDim>().init_resource::<daynight_scene::Indoors>().add_systems(PostUpdate, (zone_sun, daynight_scene::shine).chain());
            app.update();
            let w = app.world_mut();
            let sun = w.query_filtered::<&DirectionalLight, With<presentation::SceneSun>>().single(w).unwrap().illuminance;
            (sun, w.resource::<AmbientLight>().brightness)
        };
        let full = lights("{}");
        assert_eq!(lights(r#"{"light_level": 0.3, "arena": "btl_N_caveI"}"#), full, "the ice cave");
        let level = firered_native_prototype::daynight::CAVE_LEVEL;
        for other in [r#"{"light_level": 0.3, "arena": "btl_N_cave"}"#, r#"{"light_level": 0.3, "arena": "btl_N_caveH"}"#] {
            let dim = lights(other);
            assert!((dim.0 - full.0 * level).abs() < 0.5 && (dim.1 - full.1 * level).abs() < 0.5, "{other}: {dim:?} against {full:?}");
        }
    }

    #[test]
    fn a_made_zone_s_lights_are_as_strong_as_the_zone_says() {
        use crate::{daynight_scene, presentation};
        let lights = |zone: &'static str, inside: bool| {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), zone).unwrap();
            });
            app.insert_resource(daynight_scene::Indoors(inside));
            app.init_resource::<ZoneSun>().init_resource::<ZoneFog>().init_resource::<daynight_scene::LightDim>().init_resource::<daynight_scene::Indoors>().add_systems(PostUpdate, (zone_sun, daynight_scene::shine).chain());
            app.update();
            let w = app.world_mut();
            let sun = w.query_filtered::<&DirectionalLight, With<presentation::SceneSun>>().single(w).unwrap().illuminance;
            (sun, w.resource::<AmbientLight>().brightness)
        };
        // (The zone file's level is a mark now, the amount is the game's (CAVE_LEVEL), and only under a roof: design-cave-light-1223.)
        let full = lights("{}", false);
        assert_eq!(lights(r#"{"light_level": 0.3}"#, false), full, "a marked place under the sky keeps full light");
        let full = lights("{}", true);
        let cave = lights(r#"{"light_level": 0.05}"#, true);
        let level = firered_native_prototype::daynight::CAVE_LEVEL;
        assert!(full.0 > 0. && (cave.0 - full.0 * level).abs() < 0.5, "the sun: {cave:?} against {full:?}");
        assert!(full.1 > 0. && (cave.1 - full.1 * level).abs() < 0.5, "the ambient light: {cave:?} against {full:?}");
    }

    /// BUG-5e1a7c86: a dim cave under a black haze is lit at CAVE_CLEAR and wears the haze, the two in the same picture; the haze
    /// goes on no place that is not dimmed, and in a battle it is off.
    #[test]
    fn a_dim_cave_under_a_black_haze_is_lit_clear_and_wears_it() {
        use crate::{battle_screen, daynight_scene, presentation};
        use bevy::pbr::{DistanceFog, FogFalloff};
        const BLACK: &str = r#"{"light_level": 0.3, "fog": {"colour": [0,0,0], "near": 8, "far": 17, "box": {"at": [0,0,0], "half": [1000,1000,1000]}}}"#;
        const PALE: &str = r#"{"light_level": 0.3, "fog": {"colour": [0.5,0.4,0.3], "near": 8, "far": 17, "box": {"at": [0,0,0], "half": [1000,1000,1000]}}}"#;
        let seen = |zone: &'static str, inside: bool, battle: bool| {
            let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |_, world| {
                std::fs::create_dir_all(world.join("zones")).unwrap();
                std::fs::write(world.join("zones").join("pallet.json"), zone).unwrap();
            });
            app.insert_resource(daynight_scene::Indoors(inside));
            let mut screen = battle_screen::Screen::new(true);
            screen.active = battle;
            app.insert_resource(screen);
            app.init_resource::<ZoneSun>().init_resource::<ZoneFog>().init_resource::<daynight_scene::LightDim>().add_systems(PostUpdate, (zone_sun, daynight_scene::shine, zone_fog).chain());
            let camera = app.world_mut().spawn(super::super::SceneCamera).id();
            app.update();
            let w = app.world_mut();
            let sun = w.query_filtered::<&DirectionalLight, With<presentation::SceneSun>>().single(w).unwrap().illuminance;
            (sun, w.get::<DistanceFog>(camera).map(|f| format!("{:?}", f.falloff)))
        };
        let (clear, level) = (firered_native_prototype::daynight::CAVE_CLEAR, firered_native_prototype::daynight::CAVE_LEVEL);
        let want = Some(format!("{:?}", FogFalloff::Linear { start: 8., end: 17. }));
        let full = seen("{}", true, false).0;
        let cave = seen(BLACK, true, false);
        assert!((cave.0 - full * clear).abs() < 0.5 && cave.1 == want, "{cave:?} against {full}");
        let pale = seen(PALE, true, false);
        assert!((pale.0 - full * level).abs() < 0.5 && pale.1 == want, "a pale haze leaves the level: {pale:?}");
        let out = seen(BLACK, false, false);
        assert!(out.1.is_none() && (out.0 - seen("{}", false, false).0).abs() < 0.5, "under the sky: {out:?}");
        assert!(seen(BLACK, true, true).1.is_none(), "a battle");
    }

    /// FORM.md's `also`: a zone that holds two places. The second is drawn by the zone's one model, once, and a thing on its table
    /// stands at the zone file's top there.
    #[test]
    fn a_room_of_a_zone_that_holds_two_places_is_drawn() {
        use crate::presentation;
        use firered_native_prototype::{World, world_layer, world_zone::{PlaceSource, Zone, ZonePlaces}};
        let dir = firered_native_prototype::TestPath::new(format!("zone-two-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        std::fs::write(dir.join("world").join("models").join("mr.glb"), b"fixture").unwrap();
        std::fs::write(dir.join("world").join("models").join("mr.json"), r#"{"pieces": [], "tops": [[1, 2, 49]]}"#).unwrap();
        let rows = ["....", "....", ".#..", "...."];
        let zone = Zone { zone: "mr".into(), kind: "room".into(), cells: rows.iter().map(|r| r.to_string()).collect(), heights: rows.iter().map(|r| vec![0; r.len()]).collect(), ..Default::default() };
        let zones = ZonePlaces(vec![zone]).world(&|_, _| true).unwrap();
        let layers: Vec<world_layer::Layer> = serde_json::from_str(r#"[{"zone": "mr", "firered": "north", "part": [0, 0, 4, 2],
            "also": [{"zone": "mr", "firered": "south", "part": [0, 2, 4, 4], "cells": {"npc:1": [1, 2]}}]}]"#).unwrap();
        let place = |id: &str, npcs: serde_json::Value| serde_json::json!({"id": id, "name": id, "spawn": [0, 0], "tiles": [".........."], "cells": [0,0,0,0,0,0,0,0,0,0],
            "behaviors": [0,0,0,0,0,0,0,0,0,0], "encounter_types": [0,0,0,0,0,0,0,0,0,0], "indoor": true, "allow_running": false, "music": 7, "props": [], "npcs": npcs, "signs": [],
            "warps": [], "connections": [], "source": format!("MAP_{id}"), "bush_metatiles": [], "fence_metatiles": [], "stone_metatiles": []});
        let ball = serde_json::json!({"local_id": 1, "at": [3, 0], "name": "", "lines": [], "script": "S", "elevation": 3, "movement": "", "graphics": "OBJ_EVENT_GFX_ITEM_BALL"});
        let present: World = serde_json::from_value(serde_json::json!({"maps": [place("north", serde_json::json!([])), place("south", serde_json::json!([ball]))],
            "respawns": [{"map": "south", "x": 0, "y": 0}]})).unwrap();
        let world = world_layer::lay(zones, layers, &present, &std::collections::HashMap::from([("mr".to_owned(), Cell(2, 3))]), &Default::default()).unwrap();
        let (mut app, _dir) = five_frames_of(world, "south", Default::default(), dir);
        let w = app.world_mut();
        let standing: Vec<String> = w.query::<&SceneRoot>().iter(w).filter_map(|r| r.0.path().map(|p| p.to_string())).filter(|p| p.starts_with("world/")).collect();
        assert_eq!(standing, ["world/models/mr.glb#Scene0"]);
        let heights: Vec<f32> = w.query::<(&presentation::NpcPart, &Transform)>().iter(w).filter(|(p, _)| p.id == 1).map(|(_, t)| t.translation.y).collect();
        assert_eq!(heights.len(), 1, "the ball is drawn once");
        assert!((heights[0] - (0.49 + 0.25)).abs() < 0.01, "on the table: {}", heights[0]);
    }

    /// A keeper stands where her layer says, off her cell's middle: a Center's counter has its middle on the line between two cells.
    #[test]
    fn a_keeper_is_drawn_off_her_cell_s_middle_where_her_layer_says() {
        use bevy::prelude::*;
        use crate::presentation;
        use firered_native_prototype::world_zone::{PlaceSource, Zone, ZonePlaces};
        use firered_native_prototype::{world_layer, Cell, World};
        let dir = firered_native_prototype::TestPath::new(format!("zone-keeper-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        std::fs::write(dir.join("world").join("models").join("mr.glb"), b"fixture").unwrap();
        let rows = ["....", "....", "....", "...."];
        let zone = Zone { zone: "mr".into(), kind: "room".into(), cells: rows.iter().map(|r| r.to_string()).collect(), heights: rows.iter().map(|r| vec![0; r.len()]).collect(), ..Default::default() };
        let zones = ZonePlaces(vec![zone]).world(&|_, _| true).unwrap();
        let layers: Vec<world_layer::Layer> = serde_json::from_str(r#"[{"zone": "mr", "firered": "viridian_center", "cells": {"npc:1": [2, 1]}, "off": {"npc:1": [-0.5, 0]}}]"#).unwrap();
        let nurse = serde_json::json!({"local_id": 1, "at": [3, 0], "name": "", "lines": [], "script": "S", "elevation": 3, "movement": "", "graphics": "OBJ_EVENT_GFX_NURSE"});
        let present: World = serde_json::from_value(serde_json::json!({"maps": [{"id": "viridian_center", "name": "viridian_center", "spawn": [0, 0], "tiles": [".........."], "cells": [0,0,0,0,0,0,0,0,0,0],
            "behaviors": [0,0,0,0,0,0,0,0,0,0], "encounter_types": [0,0,0,0,0,0,0,0,0,0], "indoor": true, "allow_running": false, "music": 7, "props": [], "npcs": [nurse], "signs": [],
            "warps": [], "connections": [], "source": "MAP_town", "bush_metatiles": [], "fence_metatiles": [], "stone_metatiles": []}],
            "respawns": [{"map": "viridian_center", "x": 0, "y": 0}]})).unwrap();
        let mut world = world_layer::lay(zones, layers, &present, &Default::default(), &Default::default()).unwrap();
        // A story game rebuilds the place's people from its actors; she must stand off her cell's middle after that too.
        let mut data = firered_native_prototype::actors::Data::source();
        world.laid.as_deref().expect("laid").lay_actors(&mut data);
        let state = firered_native_prototype::core::State::new(&firered_native_prototype::core::Data::source(), 1, 2);
        let mut people = firered_native_prototype::actors::Actors::default();
        people.load(&data, "viridian_center", &state, &[]).unwrap();
        people.sync(&mut world, &state);
        let nurse = world.map("viridian_center").npcs.iter().find(|n| n.local_id == 1).expect("rebuilt");
        assert_eq!((nurse.at, nurse.graphics.as_str()), (Cell(2, 1), "OBJ_EVENT_GFX_NURSE"), "FireRed's nurse, on the layer's cell");
        let (mut app, _dir) = five_frames_of(world, "viridian_center", Default::default(), dir);
        let w = app.world_mut();
        let parts: Vec<Vec3> = w.query::<(&presentation::NpcPart, &Transform)>().iter(w).filter(|(p, _)| p.id == 1).map(|(_, t)| t.translation).collect();
        // Her stand-in's parts are placed evenly about her.
        let (low, high) = parts.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.x), h.max(p.x)));
        let middle = crate::cell_position(Cell(2, 1)).x;
        assert!(((low + high) / 2. - (middle - 0.5)).abs() < 0.01, "half a cell west of her cell's middle {middle}: {low} to {high}");
    }

    /// The nurse's heal plays the machine's steps (`l`, `r`, `s`) once each time; nothing else moves them.
    #[test]
    fn the_nurses_heal_plays_the_machines_steps() {
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        app.add_systems(PostUpdate, play_machines);
        let nodes: Vec<AnimationNodeIndex> = (1..4).map(AnimationNodeIndex::new).collect();
        let machine = app.world_mut().spawn((AnimationPlayer::default(), MachineNodes(nodes.clone()))).id();
        let mut playing = |app: &mut App, heals: bool| {
            app.world_mut().resource_mut::<crate::field_screen::Field>().wait_for_heal(heals);
            app.update();
            let p = app.world().get::<AnimationPlayer>(machine).unwrap();
            nodes.iter().filter_map(|&n| p.animation(n)).map(|a| a.seek_time()).collect::<Vec<_>>()
        };
        assert_eq!(playing(&mut app, false), [0f32; 0], "no heal: nothing");
        assert_eq!(playing(&mut app, true), [0., 0., 0.], "the heal: all three");
        for &n in &nodes {
            app.world_mut().get_mut::<AnimationPlayer>(machine).unwrap().animation_mut(n).unwrap().set_seek_time(0.5);
        }
        assert_eq!(playing(&mut app, true), [0.5, 0.5, 0.5], "while it lasts they run on");
        playing(&mut app, false);
        assert_eq!(playing(&mut app, true), [0., 0., 0.], "a second heal starts them over");
    }

    /// A script shuts and opens cells (setmetatile); on a made zone what stands there is the layer's gate, stood while a cell of it is shut.
    #[test]
    fn a_gate_stands_while_its_cells_are_shut() {
        use crate::{Simulation, presentation};
        // The gate is a thing of the zone, stood by the maker as a piece; the layer names it by the zone's model name and the same spot, or
        // names no model at all.
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/gate.glb", "at": [3.5, 0, 4.5]}]}"#).unwrap();
        });
        let layer = r#"{"zone": "pallet", "firered": "pallet", "gates": [{"cells": [[3, 4], [4, 4]], "model": "gate.gfbmdl", "spot": "pallet:object:0", "at": [3.5, 0, 4.5]},
            {"cells": [[6, 4]], "model": null, "spot": null, "at": [6.5, 0, 4.5]}]}"#;
        let layer = serde_json::from_str(layer).unwrap();
        app.world_mut().resource_mut::<Simulation>().world.laid = Some(std::sync::Arc::new(firered_native_prototype::world_layer::Laid::of(vec![layer])));
        app.add_systems(PostUpdate, show_gates);
        let stood = |app: &mut App| {
            app.update();
            let w = app.world_mut();
            w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
                .filter(|(r, _)| r.0.path().is_some_and(|p| p.to_string().contains("gate")))
                .map(|(_, v)| *v != Visibility::Hidden).collect::<Vec<_>>()
        };
        let set = |app: &mut App, shut: bool| {
            let mut s = app.world_mut().resource_mut::<Simulation>();
            let map = s.world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
            for x in [3, 4] {
                map.set_metatile(Cell(x, 4), 1, shut);
            }
        };
        set(&mut app, true);
        assert_eq!(stood(&mut app), [true], "shut: the gate stands, once");
        set(&mut app, false);
        assert_eq!(stood(&mut app), [false], "opened: it is gone");
    }

    /// A piece of the zone's model that carries `"gate": [[x, z], ...]` is a gate by itself, with no layer: it stands while one of those
    /// cells is shut.
    #[test]
    fn a_piece_that_names_its_gate_cells_stands_while_one_is_shut() {
        use crate::{Simulation, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/bars.glb", "at": [3.5, 0, 4.5], "gate": [[3, 4], [4, 4]]},
                {"model": "pieces/post.glb", "at": [8.5, 0, 4.5], "gate": []}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, show_gates);
        let stood = |app: &mut App, name: &str| {
            app.update();
            let w = app.world_mut();
            w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
                .filter(|(r, _)| r.0.path().is_some_and(|p| p.to_string().contains(name)))
                .map(|(_, v)| *v != Visibility::Hidden).collect::<Vec<_>>()
        };
        let set = |app: &mut App, shut: [bool; 2]| {
            let mut s = app.world_mut().resource_mut::<Simulation>();
            let map = s.world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
            for (x, shut) in [3, 4].into_iter().zip(shut) {
                map.set_metatile(Cell(x, 4), 1, shut);
            }
        };
        set(&mut app, [true, true]);
        assert_eq!(stood(&mut app, "bars"), [true], "shut: it stands");
        set(&mut app, [false, true]);
        assert_eq!(stood(&mut app, "bars"), [true], "one cell still shut");
        set(&mut app, [false, false]);
        assert_eq!(stood(&mut app, "bars"), [false], "open: it is gone");
        assert_eq!(stood(&mut app, "post"), [true], "a gate that names no cell is an ordinary piece");
    }

    /// The arrows, stones and screens a script makes appear: not there before their flag, there after it.
    #[test]
    fn a_piece_a_script_makes_appear_is_shown_once_its_flag_is_set() {
        use crate::{persistence, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "shown": [{"model": "pieces/arrow.glb", "at": [3.5, 0, 4.5], "shown_when": [{"flag": 1823, "set": true}]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, show_appearing);
        let shown = |app: &mut App| {
            app.update();
            let w = app.world_mut();
            w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
                .filter(|(r, _)| r.0.path().is_some_and(|p| p.to_string().contains("arrow")))
                .map(|(_, v)| *v != Visibility::Hidden).collect::<Vec<_>>()
        };
        assert_eq!(shown(&mut app), [false]);
        app.world_mut().resource_mut::<persistence::Session>().state.events.flag_set(1823);
        assert_eq!(shown(&mut app), [true]);
    }

    /// BUG-5e1a7c4d (Rocket Warehouse): a floor arrow the switch turns is two rows of one model on one cell, one for each side of
    /// the flag. Each row goes by its own condition: exactly one shows, turned as its row says.
    #[test]
    fn two_rows_of_one_model_on_one_cell_each_go_by_their_own_condition() {
        use crate::{persistence, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "shown": [
                {"model": "pieces/arrow.glb", "at": [3.5, 0, 4.5], "turn": 180, "shown_when": [{"flag": 1823, "set": false}]},
                {"model": "pieces/arrow.glb", "at": [3.5, 0, 4.5], "turn": 0, "shown_when": [{"flag": 1823, "set": true}]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, show_appearing);
        let turns = |app: &mut App| {
            app.update();
            let w = app.world_mut();
            w.query_filtered::<(&SceneRoot, &Visibility, &Transform), With<presentation::Geometry>>().iter(w)
                .filter(|(r, v, _)| r.0.path().is_some_and(|p| p.to_string().contains("arrow")) && **v != Visibility::Hidden)
                .map(|(_, _, t)| (t.rotation * Vec3::Z).z.round()).collect::<Vec<_>>()
        };
        assert_eq!(turns(&mut app), [-1.], "ahead of the flag: the one turned about");
        app.world_mut().resource_mut::<persistence::Session>().state.events.flag_set(1823);
        assert_eq!(turns(&mut app), [1.], "once it is set: the one that is not");
    }

    /// BUG-5e1a7bc1 (Mt. Ember's shut cave way): the shut ground's pieces carry the gate's cells and the open ground's the gate's flag.
    /// When a script sets the flag and opens the cell, both change in one frame: no frame shows both grounds, or neither.
    #[test]
    fn a_gate_s_pieces_and_its_flag_s_pieces_switch_in_the_same_frame() {
        use crate::{Simulation, persistence, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/shutrock.glb", "at": [3.5, 0, 4.5], "gate": [[3, 4]]}],
                "shown": [{"model": "pieces/openrock.glb", "at": [3.5, 0, 4.5], "shown_when": [{"flag": 1823, "set": true}]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, (show_gates, show_appearing));
        let stands = |app: &mut App| {
            app.update();
            let w = app.world_mut();
            let found: Vec<(String, bool)> = w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
                .filter_map(|(r, v)| r.0.path().map(|p| (p.to_string(), *v != Visibility::Hidden))).collect();
            ["shutrock", "openrock"].map(|name| found.iter().any(|(p, v)| p.contains(name) && *v))
        };
        let shut = |app: &mut App, shut: bool| {
            let mut s = app.world_mut().resource_mut::<Simulation>();
            s.world.maps.iter_mut().find(|m| m.id == "pallet").unwrap().set_metatile(Cell(3, 4), 1, shut);
        };
        shut(&mut app, true);
        assert_eq!(stands(&mut app), [true, false], "shut: the shut ground alone");
        app.world_mut().resource_mut::<persistence::Session>().state.events.flag_set(1823);
        shut(&mut app, false);
        assert_eq!(stands(&mut app), [false, true], "opened: the open ground alone, in the same frame");
    }

    /// A floor showing another of its layouts is drawn by that layout's model.
    #[test]
    fn a_place_in_another_layout_is_drawn_by_that_layouts_model() {
        use crate::presentation;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            std::fs::write(world.join("models").join("pallet@doubles.glb"), b"fixture").unwrap();
            let mut cells = pallet.cells.clone();
            cells[0] ^= 0x0400;
            pallet.alt_layouts.push(firered_native_prototype::AltLayout { name: "doubles".into(), id: 1, tiles: pallet.tiles.clone(), cells,
                behaviors: pallet.behaviors.clone(), terrains: Vec::new(), encounter_types: pallet.encounter_types.clone() });
            assert!(pallet.set_layout_named(Some("doubles")));
        });
        let w = app.world_mut();
        let models: Vec<String> = w.query_filtered::<&SceneRoot, With<presentation::Geometry>>().iter(w)
            .filter_map(|r| r.0.path().map(|p| p.to_string())).filter(|p| p.contains("models/")).collect();
        assert!(models.len() == 1 && models[0].contains("pallet@doubles.glb"), "{models:?}");
    }

    /// A script changes the layout while one stands on the floor: the floor is drawn again by that layout's model, and back.
    #[test]
    fn a_floor_is_drawn_again_when_its_layout_changes() {
        use crate::{Simulation, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            std::fs::write(world.join("models").join("pallet@doubles.glb"), b"fixture").unwrap();
            let mut cells = pallet.cells.clone();
            cells[0] ^= 0x0400;
            pallet.alt_layouts.push(firered_native_prototype::AltLayout { name: "doubles".into(), id: 1, tiles: pallet.tiles.clone(), cells,
                behaviors: pallet.behaviors.clone(), terrains: Vec::new(), encounter_types: pallet.encounter_types.clone() });
        });
        let drawn = |app: &mut App, layout: Option<&str>| {
            {
                let mut s = app.world_mut().resource_mut::<Simulation>();
                assert!(s.world.maps.iter_mut().find(|m| m.id == "pallet").unwrap().set_layout_named(layout));
                s.dirty = true;
            }
            app.update();
            app.update();
            let w = app.world_mut();
            w.query_filtered::<&SceneRoot, With<presentation::Geometry>>().iter(w)
                .filter_map(|r| r.0.path().map(|p| p.to_string())).filter(|p| p.contains("models/")).collect::<Vec<_>>()
        };
        let doubles = drawn(&mut app, Some("doubles"));
        assert!(doubles.len() == 1 && doubles[0].contains("pallet@doubles.glb"), "{doubles:?}");
        let first = drawn(&mut app, None);
        assert!(first.len() == 1 && first[0].contains("pallet.glb"), "{first:?}");
    }

    /// D-1539: a thing on a cell that holds furniture stands on the model's top there, not inside it on the floor; what hangs well above
    /// (a shelf, a lamp) is not the top.
    #[test]
    fn a_ball_on_a_table_cell_stands_on_the_tables_top() {
        use crate::presentation;
        let table = Cell(3, 4);
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "tops": [[3, 4, 49]]}"#).unwrap();
            let width = pallet.width();
            let mut ball = pallet.npcs[0].clone();
            (ball.graphics, ball.local_id, ball.at, ball.invisible) = ("OBJ_EVENT_GFX_ITEM_BALL".into(), 90, table, false);
            pallet.npcs = vec![ball];
            let row = &mut pallet.tiles[table.1 as usize];
            row.replace_range(table.0 as usize..=table.0 as usize, "X");
            pallet.cells[table.1 as usize * width + table.0 as usize] |= 0x400;
        });
        assert!(!app.world().resource::<crate::Simulation>().world.map("pallet").terrain_walkable(table), "the table's cell is shut");
        let w = app.world_mut();
        let heights: Vec<f32> = w.query::<(&presentation::NpcPart, &Transform)>().iter(w).filter(|(p, _)| p.id == 90).map(|(_, t)| t.translation.y).collect();
        assert_eq!(heights.len(), 1, "the ball is drawn once");
        assert!((heights[0] - (0.49 + 0.25)).abs() < 0.01, "a post stands a quarter tile above what it rests on: {}", heights[0]);
    }

    /// #1798's tests of the drawing passed while the game drew FireRed's blocks: they asked the helpers for names and places, and no
    /// system ran. A test of the drawing runs the game's own systems together, over frames in which the field asks for a redraw.
    #[test]
    fn a_zone_stays_drawn_by_its_model_however_often_the_field_asks_for_a_redraw() {
        use crate::{PlayerPart, presentation};
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let w = app.world_mut();
        let models = w.query_filtered::<&SceneRoot, With<presentation::Geometry>>().iter(w).filter(|r| r.0.path().is_some_and(|p| p.to_string().contains("pallet.glb"))).count();
        assert_eq!(models, 1, "the zone's model stands, once");
        // (the water and its shore line are no blocks of the cells: the game lays them because the models hold no water surface)
        let blocks = w.query_filtered::<(), (With<presentation::Geometry>, With<Mesh3d>, Without<PlayerPart>, Without<presentation::NpcPart>, Without<presentation::OuterWater>, Without<presentation::OuterFoam>)>().iter(w).count();
        assert_eq!(blocks, 0, "nothing is built from FireRed's cells on a zone");
        assert!(w.query::<&presentation::OuterFoam>().iter(w).next().is_some(), "the pond has its shore line");
        assert!(w.query::<&PlayerPart>().iter(w).next().is_some(), "the player stands in it");
    }

    /// A player's folder holds the old map files beside the made world: for a place both hold, the made zone is drawn and none of the old.
    #[test]
    fn the_made_zone_is_drawn_where_the_old_map_files_hold_the_place_too() {
        let mut scenery = super::super::models::Scenery::default();
        scenery.scenes.insert("pallet".into(), vec!["old/pallet.glb".into()]);
        scenery.own_ground.insert("pallet".into());
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(scenery);
        let w = app.world_mut();
        let standing: Vec<String> = w.query::<&SceneRoot>().iter(w).filter_map(|r| r.0.path().map(|p| p.to_string())).collect();
        // A scene's path carries the label it was loaded by (the first value here had none and no run could have passed it).
        assert_eq!(standing, ["world/models/pallet.glb#Scene0"]);
    }

    /// The made models hold no water surface: the game lays one over a zone's water cells, at the height one surfs on there.
    #[test]
    fn a_zone_s_water_has_a_sheet_at_the_height_one_surfs_on() {
        use crate::presentation::OuterWater;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut pallet = world.map("pallet").clone();
        let width = pallet.width();
        let wet: Vec<usize> = (0..pallet.height()).flat_map(|z| pallet.tiles[z].bytes().enumerate().filter(|(_, c)| *c == b'W').map(move |(x, _)| z * width + x)).collect();
        pallet.heights = vec![0.; width * pallet.height()];
        for &i in &wet {
            pallet.heights[i] = -0.5;
        }
        let sheets = water(&pallet);
        assert!(!wet.is_empty() && sheets.len() == 1, "one height, one sheet");
        assert_eq!((sheets[0].0, sheets[0].1.len()), (-0.5, wet.len()));
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let w = app.world_mut();
        assert_eq!(w.query::<&OuterWater>().iter(w).count(), 2, "the sheet and its bed, once");
        // The bed laid under the sea past the edge is sand, as the made bed inside the zone: in the lawn's green the sea turned along a
        // straight line at the zone's edge (BUG-5e1a7bcd).
        let beds: Vec<_> = w.query::<(&OuterWater, &MeshMaterial3d<StandardMaterial>)>().iter(w).filter(|(o, _)| o.bed).map(|(_, m)| m.0.clone()).collect();
        let c = w.resource::<Assets<StandardMaterial>>().get(&beds[0]).unwrap().base_color.to_srgba();
        assert!(c.red > c.green && c.green > c.blue, "sand, not lawn: {c:?}");
    }

    /// FORM.md's `water`: a zone whose model holds its water gets neither sheet nor shore ring from the game.
    #[test]
    fn a_zone_that_holds_its_water_gets_no_sheet_from_the_game() {
        use crate::presentation::{OuterFoam, OuterWater};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "water": 1}"#).unwrap();
        });
        let w = app.world_mut();
        assert_eq!((w.query::<&OuterWater>().iter(w).count(), w.query::<&OuterFoam>().iter(w).count()), (0, 0));
    }

    #[test]
    fn a_zone_without_the_key_keeps_the_game_s_sheet() {
        use crate::presentation::OuterWater;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": []}"#).unwrap();
        });
        let w = app.world_mut();
        assert_eq!(w.query::<&OuterWater>().iter(w).count(), 2, "the sheet and its bed");
    }

    /// FORM.md's `water` says who draws the water, nothing else: surfing, fishing and the water's wild Pokemon answer the same on a zone
    /// that holds its water as on one that does not.
    #[test]
    fn a_zone_that_holds_its_water_is_surfed_and_fished_as_before() {
        use firered_native_prototype::{Cell, fishing, surfable_behavior};
        let readers = |json: &'static str| {
            let (app, _dir) = five_frames_of_pallet_shaped(Default::default(), move |_, world| {
                std::fs::write(world.join("models").join("pallet.json"), json).unwrap();
            });
            let world = &app.world().resource::<crate::Simulation>().world;
            let map = world.map("pallet");
            let mut said = Vec::new();
            for y in 0..map.height() as i32 {
                for x in 0..map.width() as i32 {
                    let at = Cell(x, y);
                    let fished = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].map(|way| fishing::can_fish(world, "pallet", at, way, 3));
                    said.push((map.water(at), surfable_behavior(map.behavior(at)), map.encounter_type(at), fished));
                }
            }
            said
        };
        let (held, laid) = (readers(r#"{"pieces": [], "water": 1}"#), readers(r#"{"pieces": []}"#));
        assert!(held.iter().any(|c| c.0 && c.1 && c.2 != 0) && held.iter().any(|c| c.3.contains(&true)), "the made-up Pallet has water to surf, fish and meet on");
        assert_eq!(held, laid);
    }

    /// FORM.md's `sea` of `models/<zone>.json`: the sides that end in water with nothing past them; the game carries its water sheet
    /// on there, and over the corner where two of them meet.
    #[test]
    fn a_side_that_ends_in_sea_carries_the_water_out_past_it() {
        use crate::presentation::OuterWater;
        let mut size = (0.0_f32, 0.0_f32);
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            size = (pallet.width() as f32, pallet.height() as f32);
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [], "sea": ["south", "west"]}"#).unwrap();
        });
        let w = app.world_mut();
        let sheets: Vec<(Handle<Mesh>, Vec3)> = w.query_filtered::<(&Mesh3d, &Transform), With<OuterWater>>().iter(w).map(|(m, t)| (m.0.clone(), t.translation)).collect();
        let meshes = w.resource::<Assets<Mesh>>();
        let points: Vec<Vec3> = sheets.iter().flat_map(|(mesh, at)| {
            let p = meshes.get(mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            p.iter().map(move |p| Vec3::from(*p) + *at)
        }).collect();
        let far = |f: &dyn Fn(&Vec3) -> bool| points.iter().any(f);
        assert!(far(&|p| p.z > size.1 + 30.), "out past the south side");
        assert!(far(&|p| p.x < -30.), "out past the west side");
        assert!(far(&|p| p.x < -30. && p.z > size.1 + 30.), "and over the corner between them");
        assert!(!far(&|p| p.z < -1. || p.x > size.0), "not past a side that is not named");
    }

    /// BUG-5e1a7b36: a zone that meets the place has its own sea carried out past its own end, however far past the place it runs.
    #[test]
    fn the_sea_carried_past_a_joined_zone_reaches_beyond_that_zone_s_own_end() {
        use crate::presentation::OuterWater;
        let mut end = 0.0_f32;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |pallet, world| {
            let south = pallet.height() as i32;
            end = south as f32;
            pallet.joined = vec![("route21_north".into(), Cell(0, south))];
            std::fs::write(world.join("models").join("route21_north.glb"), b"fixture").unwrap();
            std::fs::write(world.join("models").join("route21_north.json"), r#"{"pieces": [], "sea": ["south"]}"#).unwrap();
        });
        end += app.world().resource::<crate::Simulation>().world.map("route21_north").height() as f32;
        let w = app.world_mut();
        let sheets: Vec<(Handle<Mesh>, Vec3)> = w.query_filtered::<(&Mesh3d, &Transform), With<OuterWater>>().iter(w).map(|(m, t)| (m.0.clone(), t.translation)).collect();
        let meshes = w.resource::<Assets<Mesh>>();
        let reaches = sheets.iter().any(|(mesh, at)| {
            meshes.get(mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().any(|p| p[2] + at.z > end + 30.)
        });
        assert!(reaches, "the joined zone's sea stops short of {} cells past its own end", 30);
    }

    /// FORM.md's `models/<zone>.anim.json`: the zone's moving materials play on its model, as a scenery file's do.
    #[test]
    fn a_zone_s_model_plays_its_material_animation() {
        use crate::scene_anim::SceneAnimRoot;
        // (written before the zone is drawn: a redraw keeps what stands, and no file of a made world appears during play)
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            let clip = r#"{"frames":100,"fps":30,"materials":{"wave":{"Tex01_Translate_U":{"kind":3,"keys":[[0,0.0],[99,1.0]]}}}}"#;
            std::fs::write(world.join("models").join("pallet.anim.json"), clip).unwrap();
        });
        let w = app.world_mut();
        let playing: Vec<usize> = w.query::<(&SceneRoot, &SceneAnimRoot)>().iter(w).map(|(_, a)| a.data.materials.len()).collect();
        assert_eq!(playing, [1], "the model, once, with its one moving material");
    }

    /// BUG-7a1f75ef: a zone's file that fails to load is asked for again, three times a second apart; then it is given up and not waited for.
    #[test]
    fn a_zone_s_file_that_fails_to_load_is_asked_for_again() {
        use bevy::asset::{AssetLoader, LoadContext, LoadState, io::Reader};
        use bevy::reflect::TypePath;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::scene::ScenePlugin;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

        #[derive(Asset, TypePath)]
        struct Flaky;
        /// Fails its first `bad` reads, then holds a scene.
        #[derive(TypePath)]
        struct Loader {
            reads: Arc<AtomicUsize>,
            bad: usize,
        }
        impl AssetLoader for Loader {
            type Asset = Flaky;
            type Settings = ();
            type Error = std::io::Error;
            async fn load(&self, _: &mut dyn Reader, _: &(), context: &mut LoadContext<'_>) -> Result<Flaky, std::io::Error> {
                if self.reads.fetch_add(1, SeqCst) < self.bad {
                    return Err(std::io::Error::other("a slow disk"));
                }
                context.add_labeled_asset("Scene0".into(), Scene::new(World::new()));
                Ok(Flaky)
            }
            fn extensions(&self) -> &[&str] {
                &["flaky"]
            }
        }
        for (bad, reads_wanted) in [(2, 3), (99, 4)] {
            let dir = firered_native_prototype::TestPath::new(format!("zone-retry-{}-{bad}", firered_native_prototype::test_run_id()));
            std::fs::create_dir_all(&*dir).unwrap();
            std::fs::write(dir.join("x.flaky"), b"x").unwrap();
            let reads = Arc::new(AtomicUsize::new(0));
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin { file_path: dir.to_string_lossy().into(), ..default() }, ScenePlugin))
                .init_asset::<Flaky>()
                .register_asset_loader(Loader { reads: reads.clone(), bad })
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(20)))
                .add_systems(Update, retry_failed_zone_files);
            let scene: Handle<Scene> = app.world().resource::<AssetServer>().load("x.flaky#Scene0");
            let root = app.world_mut().spawn((SceneRoot(scene.clone()), ZonePiece(7), Stood("pallet x".into()))).id();
            // (20 ms of the manual clock an update, so a retry's second is some 50 updates of 5 ms of real sleep: at 250 ms it was 20 ms
            // of real time, and on a loaded machine a late report of one failure counted as the next try: 3 reads for 4, red twice.)
            // The retries are counted on the manual clock, the reads run on the asset server's own threads: the test waits for
            // what it looks for, however late a loaded machine brings it, then goes on a while to see that nothing more follows.
            let mut after = 0;
            for _ in 0..6000 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(5));
                let settled = if bad == 2 { matches!(app.world().resource::<AssetServer>().load_state(&scene), LoadState::Loaded) } else { app.world().get::<GivenUp>(root).is_some() };
                if settled {
                    after += 1;
                    if after > 40 {
                        break;
                    }
                }
            }
            assert_eq!(reads.load(SeqCst), reads_wanted, "bad reads: {bad}");
            let state = app.world().resource::<AssetServer>().load_state(&scene);
            assert_eq!(matches!(state, LoadState::Loaded), bad == 2, "bad reads: {bad}: {state:?}");
            assert_eq!(app.world().get::<GivenUp>(root).is_some(), bad == 99, "given up only when every try failed");
            if bad == 99 {
                let left = app.world_mut()
                    .run_system_once(|pieces: Query<(&ZonePiece, Option<&bevy::scene::SceneInstance>, Has<GivenUp>)>, plain: crate::scenery_loaded::UnswappedMeshes, parents: Query<&ChildOf>, spawner: Res<bevy::scene::SceneSpawner>| not_placed(&pieces, &plain, &parents, &spawner, 7))
                    .unwrap();
                assert_eq!(left, 0, "nothing waits for what was given up");
            }
        }
    }

    /// Under the full darkness nobody sees a long frame: every piece that waits gets its scene at once. In the light the ground's model
    /// goes alone, then eight a frame.
    #[test]
    fn under_the_darkness_every_waiting_piece_gets_its_scene_at_once() {
        use crate::fade::Fade;
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let waiting = |app: &mut App| app.world_mut().query::<&ZoneLater>().iter(app.world()).count();
        let stand = |app: &mut App| {
            let old: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<ZoneLater>>().iter(app.world()).collect();
            old.into_iter().for_each(|e| {
                app.world_mut().despawn(e);
            });
            let scene = app.world_mut().resource_mut::<Assets<Scene>>().reserve_handle();
            for i in 0..21 {
                app.world_mut().spawn((ZoneLater(scene.clone(), i == 0), Transform::from_xyz(i as f32, 0., 0.)));
            }
        };
        stand(&mut app);
        app.insert_resource(Fade::full());
        app.world_mut().run_system_once(give_zone_scenes).unwrap();
        assert_eq!(waiting(&mut app), 0, "in the dark every piece is given at once");
        stand(&mut app);
        app.insert_resource(Fade::default());
        app.world_mut().run_system_once(give_zone_scenes).unwrap();
        assert_eq!(waiting(&mut app), 20, "in the light the ground's model is alone in its frame");
        app.world_mut().run_system_once(give_zone_scenes).unwrap();
        assert_eq!(waiting(&mut app), 12, "then eight a frame");
    }

    /// A made zone that is drawn lifts at once: it is not asked for two frames at a normal pace, which a busy PC never gives.
    #[test]
    fn a_made_zone_lifts_when_it_is_drawn_without_calm_frames() {
        use crate::{Simulation, fade, gpu_uploads, models};
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        app.insert_resource(HeldStill).init_resource::<models::MeshHandover>().init_resource::<gpu_uploads::GpuUploads>();
        let stood: Vec<Entity> = app.world_mut().query_filtered::<Entity, Or<(With<ZonePiece>, With<models::Character>)>>().iter(app.world()).collect();
        for e in stood {
            app.world_mut().despawn(e);
        }
        let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(World::new()));
        app.world_mut().spawn((SceneRoot(ready), ZonePiece(crate::presentation::map_tag("pallet"))));
        for _ in 0..3 {
            app.update();
        }
        app.add_systems(Update, fade::update).insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)));
        app.world_mut().resource_mut::<Simulation>().went_through = true;
        for _ in 0..4 {
            app.update();
        }
        let dark = app.world().resource::<fade::Fade>().alpha();
        assert!(dark < 1., "the room is drawn and the screen stays dark: {dark}");
    }

    /// The door's darkness counts a made zone's model and pieces as the arriving place's scenery: it holds while they are not placed (the
    /// made-up model never is) and, the pieces being placed, no longer counts them.
    #[test]
    fn the_darkness_waits_for_a_made_zone_s_model() {
        use crate::{Simulation, fade, gpu_uploads, models};
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        app.init_resource::<models::MeshHandover>().init_resource::<gpu_uploads::GpuUploads>().add_systems(Update, fade::update);
        app.world_mut().resource_mut::<Simulation>().went_through = true;
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
        }
        assert_eq!(app.world().resource::<fade::Fade>().alpha(), 1., "lifted with the zone's model not placed");
        let tag = crate::presentation::map_tag("pallet");
        let left = |app: &mut App, tag: u64| {
            app.world_mut()
                .run_system_once(move |pieces: Query<(&ZonePiece, Option<&bevy::scene::SceneInstance>, Has<GivenUp>)>, plain: crate::scenery_loaded::UnswappedMeshes, parents: Query<&ChildOf>, spawner: Res<bevy::scene::SceneSpawner>| not_placed(&pieces, &plain, &parents, &spawner, tag))
                .unwrap()
        };
        assert_eq!((left(&mut app, tag), left(&mut app, tag ^ 1)), (1, 1), "the model on its way; a place with nothing spawned");
        let ready = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(World::new()));
        app.world_mut().spawn((SceneRoot(ready), ZonePiece(7)));
        app.update();
        app.update();
        assert_eq!(left(&mut app, 7), 0, "a placed piece is not waited for");
        // One whose mesh still wears the file's plain material is (a hedge without its leaves, a tree torn): until the swap has dressed it.
        let piece = app.world_mut().spawn(ZonePiece(8)).id();
        let placed = app.world_mut().resource_mut::<Assets<Scene>>().add(Scene::new(World::new()));
        app.world_mut().entity_mut(piece).insert(SceneRoot(placed));
        let mesh = app.world_mut().spawn((ChildOf(piece), MeshMaterial3d(Handle::<StandardMaterial>::default()), bevy::gltf::GltfMaterialExtras { value: "{}".into() })).id();
        app.update();
        app.update();
        assert_eq!(left(&mut app, 8), 1, "its mesh is still plain");
        app.world_mut().entity_mut(mesh).insert(crate::letsgo_material::LgSeen);
        assert_eq!(left(&mut app, 8), 0, "dressed");
    }

    /// The word on a long darkness is in the game's own type, as every other word on the screen.
    #[test]
    fn a_long_darkness_says_loading_in_the_games_type() {
        use crate::{Simulation, fade, gpu_uploads, models, ui_tokens::Fonts};
        let (mut app, _dir) = five_frames_of_pallet_as_a_zone(Default::default());
        let fonts = Fonts::load(&mut app.init_asset::<Font>().world_mut().resource_mut::<Assets<Font>>());
        let bold = fonts.bold.clone();
        app.insert_resource(fonts).init_resource::<models::MeshHandover>().init_resource::<gpu_uploads::GpuUploads>().add_systems(Update, fade::update)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(200)));
        app.world_mut().resource_mut::<Simulation>().went_through = true;
        for _ in 0..20 {
            app.update();
        }
        let world = app.world_mut();
        let said: Vec<(String, Handle<Font>)> = world.query::<(&Text, &TextFont)>().iter(world).map(|(t, f)| (t.0.clone(), f.font.clone())).filter(|(t, _)| t == "Loading").collect();
        assert_eq!(said, [("Loading".to_string(), bold)]);
    }

    /// A part cut out of the zone's model keeps its points where they lay, so every such piece stands at the zone's origin (Silph Co.'s
    /// door posts): each one still goes by its own cells.
    #[test]
    fn gate_pieces_standing_at_one_point_each_go_by_their_own_cells() {
        use crate::{Simulation, presentation};
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/first.glb", "at": [0, 0, 0], "gate": [[3, 4]]},
                {"model": "pieces/second.glb", "at": [0, 0, 0], "gate": [[6, 4]]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, show_gates);
        let mut map = app.world_mut().resource_mut::<Simulation>();
        let map = map.world.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        map.set_metatile(Cell(3, 4), 1, false);
        map.set_metatile(Cell(6, 4), 1, true);
        app.update();
        let w = app.world_mut();
        let mut stood = w.query_filtered::<(&SceneRoot, &Visibility), With<presentation::Geometry>>().iter(w)
            .filter_map(|(r, v)| {
                let p = r.0.path()?.to_string();
                let name = ["first", "second"].into_iter().find(|n| p.contains(n))?;
                Some((name, *v != Visibility::Hidden))
            }).collect::<Vec<_>>();
        stood.sort();
        assert_eq!(stood, [("first", false), ("second", true)], "the open one is gone, the shut one stands");
    }

    /// A gym's gate: its model has the clips `start` and `end`, and `start` moves its leaves apart. It opens with `start`, shuts with
    /// `start` backwards, and stays in the picture.
    #[test]
    fn a_gate_with_a_start_clip_opens_and_shuts_by_it() {
        use crate::Simulation;
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::create_dir_all(world.join("pieces")).unwrap();
            let json = r#"{"asset":{"version":"2.0"},"animations":[{"name":"end"},{"name":"start"}]}   "#;
            let json = &json[..json.len() / 4 * 4];
            let mut glb = b"glTF".to_vec();
            for n in [2, 20 + json.len() as u32, json.len() as u32, 0x4E4F_534A] {
                glb.extend(n.to_le_bytes());
            }
            glb.extend(json.as_bytes());
            std::fs::write(world.join("pieces").join("gym.glb"), glb).unwrap();
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/gym.glb", "at": [3.5, 0, 4.5], "gate": [[3, 4]]}]}"#).unwrap();
        });
        app.add_systems(PostUpdate, show_gates).insert_resource(HeldStill);
        let w = app.world_mut();
        let gate = w.query_filtered::<Entity, With<ZoneGate>>().single(w).unwrap();
        // The player and its motion are what the loaded model brings (no model loads in a test).
        let node = AnimationNodeIndex::new(1);
        let moving = w.spawn((AnimationPlayer::default(), LeafNode(node), ChildOf(gate))).id();
        let with_it = |app: &mut App, shut: bool| {
            app.world_mut().resource_mut::<Simulation>().world.maps.iter_mut().find(|m| m.id == "pallet").unwrap().set_metatile(Cell(3, 4), 1, shut);
            app.update();
            let w = app.world();
            (w.get::<AnimationPlayer>(moving).unwrap().animation(node).map(|a| a.speed()), *w.get::<Visibility>(gate).unwrap() == Visibility::Hidden)
        };
        assert_eq!(with_it(&mut app, true), (None, false), "shut as the clip's start: nothing moves");
        assert_eq!(with_it(&mut app, false), (Some(1.), false), "opened: the clip plays, the gate stays");
        assert_eq!(with_it(&mut app, true), (Some(-1.), false), "shut again: backwards");
    }

    /// What stands of the made zones: each drawn root by its file, with where it stands.
    fn standing(app: &mut App) -> Vec<(String, Entity, Vec3)> {
        let w = app.world_mut();
        let mut out: Vec<(String, Entity, Vec3)> = w.query_filtered::<(Entity, &SceneRoot, &Transform), With<ZonePiece>>().iter(w)
            .map(|(e, r, t)| (r.0.path().map(|p| p.to_string()).unwrap_or_default(), e, t.translation)).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// A redraw of the zone one stands in (a script moved or turned somebody, shut or opened a cell, a person came or went) keeps its
    /// model and pieces: they are not spawned again, and what moves on them goes on from where it stood.
    #[test]
    fn a_redraw_of_the_same_zone_keeps_its_model_and_pieces() {
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/tree.glb", "at": [8.5, 0, 4.5]}, {"model": "pieces/tree.glb", "at": [9.5, 0, 4.5]}]}"#).unwrap();
        });
        let first = standing(&mut app);
        assert_eq!(first.len(), 3, "the model and two pieces of one file");
        app.update();
        app.update();
        assert_eq!(standing(&mut app), first);
    }

    /// What the game does at a script's event (a cell's tile changed, a person gone: it asks for a redraw) spawns nothing of the
    /// zone's model or pieces anew.
    #[test]
    fn a_script_event_keeps_the_zone_and_spawns_nothing_of_its_model() {
        use crate::Simulation;
        #[derive(Resource, Default)]
        struct Spawned(usize);
        let (mut app, _dir) = five_frames_of_pallet_shaped(Default::default(), |_, world| {
            std::fs::write(world.join("models").join("pallet.json"), r#"{"pieces": [{"model": "pieces/tree.glb", "at": [8.5, 0, 4.5]}]}"#).unwrap();
        });
        app.init_resource::<Spawned>().add_observer(|_: On<Add, Stood>, mut spawned: ResMut<Spawned>| spawned.0 += 1);
        let event = |app: &mut App, change: &dyn Fn(&mut firered_native_prototype::Map)| {
            {
                let mut s = app.world_mut().resource_mut::<Simulation>();
                let here = s.game.map.clone();
                change(s.world.maps.iter_mut().find(|m| m.id == here).unwrap());
                s.dirty = true;
            }
            app.update();
        };
        event(&mut app, &|m| m.set_metatile(Cell(3, 3), 1, true));
        event(&mut app, &|m| drop(m.npcs.pop()));
        assert_eq!(app.world().resource::<Spawned>().0, 0);
        assert_eq!(standing(&mut app).len(), 2, "and the model and its piece still stand");
    }

    /// The step over a seam: what was standing for both sides stays, moved to the new origin; nothing of the two is spawned again.
    #[test]
    fn a_step_over_a_seam_keeps_both_zones_standing() {
        use crate::Simulation;
        let dir = firered_native_prototype::TestPath::new(format!("zone-seam-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        for zone in ["pallet", "route1"] {
            std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
        }
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (id, other, by) in [("pallet", "route1", Cell(0, -40)), ("route1", "pallet", Cell(0, 40))] {
            let map = world.maps.iter_mut().find(|m| m.id == id).unwrap();
            map.heights = vec![0.; map.width() * map.height()];
            map.connections.clear();
            map.joined = vec![(other.to_string(), by)];
        }
        let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
        let before = standing(&mut app);
        assert_eq!(before.len(), 2);
        app.world_mut().resource_mut::<Simulation>().game.map = "route1".into();
        app.update();
        let after = standing(&mut app);
        assert_eq!(after.iter().map(|s| (&s.0, s.1)).collect::<Vec<_>>(), before.iter().map(|s| (&s.0, s.1)).collect::<Vec<_>>(), "the same roots");
        for (now, was) in after.iter().zip(&before) {
            assert_eq!(now.2 - was.2, Vec3::new(0., 0., 40.), "{}: moved with the origin", now.0);
        }
    }

    /// A walk over a border asks no frame for a whole map's scenes: a zone's model alone, then a frame's share of pieces, nearest him first.
    #[test]
    fn a_frame_gives_no_more_zone_scenes_than_its_share_and_the_nearest_first() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-share-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
        let him = app.world().resource::<crate::Simulation>().game.position;
        let at = |far: usize| Transform::from_xyz(him.0 as f32 + 0.5 + far as f32, 0., him.1 as f32 + 0.5);
        let w = app.world_mut();
        let pieces: Vec<_> = (0..ROOTS_A_FRAME * 2 + 1).rev().map(|far| w.spawn((ZoneLater(Handle::default(), false), at(far))).id()).collect();
        let model = w.spawn((ZoneLater(Handle::default(), true), at(500))).id();
        let given = |app: &App| pieces.iter().filter(|e| app.world().get::<SceneRoot>(**e).is_some()).count();
        app.update();
        assert!(app.world().get::<SceneRoot>(model).is_some(), "the ground comes first");
        assert_eq!(given(&app), 0, "a zone's model is the only thing in its frame");
        app.update();
        assert_eq!(given(&app), ROOTS_A_FRAME);
        assert!(app.world().get::<SceneRoot>(*pieces.last().unwrap()).is_some(), "the piece beside him is among the first");
        assert!(app.world().get::<SceneRoot>(pieces[0]).is_none(), "the farthest waits");
        app.update();
        app.update();
        assert_eq!(given(&app), pieces.len(), "and all stand in the end");
    }

    /// The files of the next map are asked at a line that lies farther the faster he goes.
    #[test]
    fn the_files_line_grows_with_speed() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = world.map("route17");
        // 30 cells short of Route 17's south end: past a walk's line of 16, inside the Cycling Road's of 64.
        let at = (map.width() as i32 / 2, map.height() as i32 - 30);
        let asked = |duration| super::super::presentation::border_ahead(&world, "route17", at, None, duration);
        assert_eq!(asked(16), None);
        assert_eq!(asked(4).as_deref(), Some("route18"));
    }

    /// A crossing whose next view was made ahead takes what was made: that zone's root is the one made, shown, and no new one is given.
    #[test]
    fn a_crossing_takes_the_pieces_made_ahead() {
        use crate::Simulation;
        #[derive(Resource, Default)]
        struct Spawned(usize);
        let dir = firered_native_prototype::TestPath::new(format!("zone-ahead-{}", firered_native_prototype::test_run_id()));
        std::fs::create_dir_all(dir.join("world").join("models")).unwrap();
        for zone in ["pallet", "route1"] {
            std::fs::write(dir.join("world").join("models").join(format!("{zone}.glb")), b"fixture").unwrap();
        }
        let folder = dir.join("world");
        let mut world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (id, joined) in [("pallet", vec![]), ("route1", vec![("pallet".to_string(), Cell(0, 40))])] {
            let map = world.maps.iter_mut().find(|m| m.id == id).unwrap();
            map.heights = vec![0.; map.width() * map.height()];
            map.connections.clear();
            map.joined = joined;
        }
        let (mut app, _dir) = five_frames_of(world, "pallet", Default::default(), dir);
        assert_eq!(standing(&mut app).len(), 1, "route1 is not in view");
        let piece = super::drawing(&folder, "route1", Cell::default()).unwrap().remove(0);
        let made = app.world_mut().spawn((super::Stood(super::stood_key("route1", &piece, Cell::default())), SceneRoot(Default::default()),
            ZonePiece(super::AHEAD_TAG), super::MadeAhead, Transform::default(), Visibility::Hidden)).id();
        app.init_resource::<Spawned>().add_observer(|_: On<Add, Stood>, mut spawned: ResMut<Spawned>| spawned.0 += 1);
        app.world_mut().resource_mut::<Simulation>().game.map = "route1".into();
        app.update();
        assert_eq!((app.world().resource::<Spawned>().0, standing(&mut app).len()), (0, 2));
        let w = app.world();
        assert_eq!((w.get::<super::MadeAhead>(made).is_some(), *w.get::<Visibility>(made).unwrap()), (false, Visibility::Inherited));
    }

    #[test]
    fn the_made_world_is_named_from_the_asset_folder() {
        let dir = firered_native_prototype::TestPath::new(format!("zone-scene-{}", firered_native_prototype::test_run_id()));
        let world = dir.join("assets").join("letsgo").join("world");
        std::fs::create_dir_all(&world).unwrap();
        assert_eq!(asset_path(&world, &dir.join("assets")), Some("letsgo/world".into()));
        assert_eq!(asset_path(&dir, &dir.join("assets")), None, "outside the assets");
        assert_eq!(ZoneScenes::new(None, &dir.join("assets")).0, None, "the zones off: nothing is drawn by this");
    }
}

#[cfg(test)]
#[path = "zone_scene_far_sea_tests.rs"]
mod far_sea_tests;

#[cfg(test)]
#[path = "zone_scene_roof_tests.rs"]
mod roof_tests;
